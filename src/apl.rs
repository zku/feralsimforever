//! Text priority lists compiled to "box" programs.
//!
//! Every line is an action plus a boolean condition over a small set of numeric features. The condition is
//! turned into disjunctive normal form, and each conjunction becomes a box: a [lo, hi] range per feature.
//! "Which line fires?" is then a handful of SIMD range compares over all boxes at once, and "when could a line
//! fire next?" is the same loop with the features' slopes. No interpreter, no JIT, and a custom rotation runs
//! exactly as fast as a built-in one.
use crate::lanes::LaneProgram;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};

pub const NF: usize = 20;
// timers: seconds until the event, negative once it is past
pub const F_RIP: usize = 0;
pub const F_RAKE: usize = 1;
pub const F_RIPDOWN: usize = 2; // the same timers plus a reaction time: when the player notices the bleed is gone
pub const F_RAKEDOWN: usize = 3;
pub const F_SHIFT: usize = 4;
pub const F_LEFT: usize = 5;
pub const F_FF: usize = 6;
pub const F_FFCD: usize = 7;
pub const F_INN: usize = 8;
pub const F_BUFF: usize = 9;
pub const F_TEA: usize = 10;
pub const F_POT: usize = 11;
pub const F_RUNE: usize = 12;
pub const F_TIME: usize = 13; // stored negated, so that it falls like the rest
pub const NT: usize = 14;
pub const F_ENERGY: usize = 14;
pub const F_MANA: usize = 15;
// discrete: compiled away, one program per combination
pub const F_CP: usize = 16;
pub const F_CC: usize = 17;
pub const F_STEALTH: usize = 18;
pub const F_EPAY: usize = 19; // energy usable for a cost: free under Clearcasting, +10 while Poised
pub const NX: usize = 16;
pub const FEATURES: [(&str, usize, f32); 20] = [
    ("energy", F_ENERGY, 1.0), ("cp", F_CP, 1.0), ("rip.remains", F_RIP, 1.0), ("rake.remains", F_RAKE, 1.0), ("rip.down", F_RIPDOWN, -1.0),
    ("rake.down", F_RAKEDOWN, -1.0), ("clearcasting", F_CC, 1.0), ("shift.cd", F_SHIFT, 1.0), ("time", F_TIME, -1.0), ("fight.left", F_LEFT, 1.0), ("left", F_LEFT, 1.0),
    ("mana", F_MANA, 1.0), ("ff.remains", F_FF, 1.0), ("innervate.cd", F_INN, 1.0), ("stealth", F_STEALTH, 1.0), ("buff.remains", F_BUFF, 1.0),
    ("tea.cd", F_TEA, 1.0), ("potion.cd", F_POT, 1.0), ("rune.cd", F_RUNE, 1.0), ("ff.cd", F_FFCD, 1.0),
];

/// Names for the comparisons nearly every rotation makes.
pub const SHORT: [(&str, &str); 4] = [("rip.missing", "(rip.down >= 0)"), ("rake.missing", "(rake.down >= 0)"), ("ff.missing", "(ff.remains <= 0)"), ("mana.missing", "(mana.max - mana)")];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub enum Action { Pool, Shred, Claw, Rake, Rip, Bite, Shift, Ff, Ravage, Innervate, Tea, Potion, Rune }
/// v * c + b, rounded once where the CPU can do that. In software it would take longer than all the rest.
#[inline(always)] fn fused(v: f32, c: f32, b: f32) -> f32 { if cfg!(target_feature = "fma") { v.mul_add(c, b) } else { v * c + b } }

impl Action {
    fn parse(s: &str) -> Option<Action> {
        use Action::*;
        Some(match s {
            "pool" | "wait" => Pool, "shred" => Shred, "claw" => Claw, "rake" => Rake, "rip" => Rip,
            "bite" | "ferocious_bite" => Bite, "shift" | "shifting_power" => Shift, "ff" | "faerie_fire" => Ff,
            "ravage" => Ravage, "innervate" => Innervate, "tea" | "thistle_tea" => Tea, "potion" | "mana_potion" => Potion,
            "rune" => Rune, _ => return None,
        })
    }
}

/// The spell queue window: a spell this close to coming off cooldown can already be pressed, and waits.
const QUEUE: f32 = 0.4;

/// Costs and talent facts a condition can read as constants; also the implicit requirements of each action.
#[derive(Clone, Copy, Debug, Default)]
pub struct Env {
    pub shred: f32, pub claw: f32, pub rake: f32, pub rip: f32, pub bite: f32, pub ravage: f32, pub shift_mana: f32,
    pub innervate_mana: f32, pub has_shift: bool, pub behind: bool, pub shift_cd: f32, pub blood_frenzy: f32,
    pub pred_disc: bool, pub shredding: f32, pub duration: f32, pub tea: bool, pub potion: bool, pub rune: bool,
    pub ff_external: bool, pub max_mana: f32, pub idol_ferocity: bool, pub ferocity: f32, pub bleed_immune: bool,
}
impl Env {
    fn key(&self, mana_max: bool) -> [u32; 24] {
        let b = |x: bool| x as u32;
        let f = |x: f32| x.to_bits();
        [f(self.shred), f(self.claw), f(self.rake), f(self.rip), f(self.bite), f(self.ravage), f(self.shift_mana), f(self.innervate_mana), b(self.has_shift), b(self.behind), f(self.shift_cd), f(self.blood_frenzy), b(self.pred_disc),
            f(self.shredding), f(self.duration), b(self.tea), b(self.potion), b(self.rune), b(self.ff_external), if mana_max { f(self.max_mana) } else { 0 }, b(self.idol_ferocity), f(self.ferocity), b(self.bleed_immune), 0]
    }
    /// Every constant with its value here, for the plain wording on the page.
    pub fn constants(&self) -> Vec<(&'static str, f32)> {
        ["cost.shred", "cost.claw", "cost.rake", "cost.rip", "cost.bite", "cost.shift", "talent.shifting_power", "talent.blood_frenzy", "talent.predatory_discipline", "talent.shredding_attacks", "talent.ferocity", "behind", "bleed_immune",
            "shift.full_cd", "fight.length", "fight", "mana.max", "idol_of_ferocity", "true", "false"].iter().map(|n| (*n, self.constant(n).unwrap())).collect()
    }
    fn constant(&self, n: &str) -> Option<f32> {
        let b = |x: bool| if x { 1.0 } else { 0.0 };
        Some(match n {
            "cost.shred" => self.shred, "cost.claw" => self.claw, "cost.rake" => self.rake, "cost.rip" => self.rip,
            "cost.bite" => self.bite, "cost.shift" => self.shift_mana, "talent.shifting_power" => b(self.has_shift),
            "talent.blood_frenzy" => self.blood_frenzy, "talent.predatory_discipline" => b(self.pred_disc),
            "talent.shredding_attacks" => self.shredding, "talent.ferocity" => self.ferocity, "behind" => b(self.behind), "bleed_immune" => b(self.bleed_immune),
            "shift.full_cd" => self.shift_cd, "fight" | "fight.length" => self.duration, "mana.max" => self.max_mana,
            "idol_of_ferocity" => b(self.idol_ferocity), "true" => 1.0, "false" => 0.0,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Range { pub lo: [f32; NF], pub hi: [f32; NF] }
const INF: f32 = f32::INFINITY;
impl Range {
    fn any() -> Range { Range { lo: [-INF; NF], hi: [INF; NF] } }
    fn and(&self, o: &Range) -> Option<Range> {
        let mut r = *self;
        for i in 0..NF { r.lo[i] = r.lo[i].max(o.lo[i]); r.hi[i] = r.hi[i].min(o.hi[i]); if r.lo[i] > r.hi[i] { return None } }
        Some(r)
    }
}

/// Lanes per SIMD block.
pub const NB: usize = 8;
const MAXR: usize = 32;
/// Up to 8 boxes over the continuous features. Each row is one side of one feature: `b + c * x` is how many seconds
/// from now the feature needs to come into range (0 or less when it is), and a box opens when its slowest row does.
#[derive(Clone, Debug)]
#[repr(C, align(64))]
pub struct Block { b: [[f32; NB]; MAXR], c: [f32; MAXR], f: [u8; MAXR], nr: usize, act: [Action; NB], next: bool }
#[derive(Clone, Debug)]
pub struct Program {
    /// the lines in order, as boxes
    pub boxes: Vec<(Action, Range)>,
    /// the highest mana any line compares against
    pub mana_top: f32,
    /// the same for sixteen fights at a time
    pub lanes: LaneProgram,
    /// split by discrete state, for the engine that runs one fight at a time; built when that is first asked for
    one: OnceLock<Split>,
}
#[derive(Clone, Debug)]
pub struct Split { blocks: Vec<Block>, start: [u16; STATES] }
/// combo points 0..=5, Clearcasting, Poised, Prowl
pub const STATES: usize = 48;
#[inline(always)]
pub fn state(cp: u32, cc: bool, poised: bool, stealth: bool) -> usize { cp as usize + 6 * (cc as usize + 2 * (poised as usize + 2 * stealth as usize)) }
pub const EPS: f32 = 1e-5;

impl Program {
    pub fn split(&self) -> &Split { self.one.get_or_init(|| split(&self.boxes)) }
}
impl Split {
    /// The first line that holds, or how many seconds until one can (never late; early only costs another look).
    #[inline(always)]
    pub fn look(&self, st: usize, x: &[f32; NX]) -> Result<Action, f32> {
        let mut k = self.start[st] as usize;
        let mut best = 1e9f32;
        loop {
            let p = &self.blocks[k];
            let mut need = [0f32; NB];
            for r in 0..p.nr.min(MAXR) {
                let v = x[(p.f[r] as usize) & (NX - 1)];
                let c = p.c[r];
                let b = &p.b[r];
                for i in 0..NB { let t = fused(v, c, b[i]); need[i] = if t > need[i] { t } else { need[i] } }
            }
            let mut m = 0u32;
            for i in 0..NB { m |= ((need[i] <= EPS) as u32) << i }
            if m != 0 { return Ok(p.act[m.trailing_zeros() as usize & (NB - 1)]) }
            for i in 0..NB { best = if need[i] < best { need[i] } else { best } }
            if !p.next { return Err(best) }
            k += 1;
        }
    }
    pub fn size(&self) -> (usize, usize) { (self.blocks.len(), self.blocks.iter().map(|b| b.nr).sum::<usize>()) }
}

/// Specialise the ordered boxes for one discrete state, folding `pool` lines into the lines under them.
fn specialise(boxes: &[(Action, Range)], st: usize) -> Vec<(Action, Range)> {
    let (cp, cc, poised, stealth) = ((st % 6) as f32, (st / 6) & 1 == 1, (st / 12) & 1 == 1, (st / 24) & 1 == 1);
    let mut out: Vec<(Action, Range)> = vec![];
    let mut pools: Vec<Range> = vec![];
    for (a, r) in boxes {
        let mut r = *r;
        let holds = |f: usize, x: f32| r.lo[f] <= x && x <= r.hi[f];
        if !holds(F_CP, cp) || !holds(F_CC, cc as u32 as f32) || !holds(F_STEALTH, stealth as u32 as f32) { continue }
        for f in [F_CP, F_CC, F_STEALTH] { r.lo[f] = -INF; r.hi[f] = INF }
        if !cc { r.lo[F_ENERGY] = r.lo[F_ENERGY].max(r.lo[F_EPAY] - if poised { 10.0 } else { 0.0 }) }
        r.lo[F_EPAY] = -INF;
        // energy never leaves 0..=100
        if r.lo[F_ENERGY] <= 0.0 { r.lo[F_ENERGY] = -INF }
        if r.hi[F_ENERGY] >= 100.0 { r.hi[F_ENERGY] = INF }
        if r.lo[F_ENERGY] > r.hi[F_ENERGY] || r.lo[F_ENERGY] > 100.0 { continue }
        if *a == Action::Pool { pools.push(r); continue }
        let mut parts = vec![r];
        for p in &pools {
            parts = parts.iter().flat_map(|q| {
                // the part of q outside p, one slab per side of p
                let mut rest = *q;
                let mut v = vec![];
                if q.and(p).is_none() { return vec![*q] }
                for f in 0..NF {
                    if p.lo[f] > rest.lo[f] { let mut s = rest; s.hi[f] = s.hi[f].min(below(f, p.lo[f])); if s.lo[f] <= s.hi[f] { v.push(s) } rest.lo[f] = p.lo[f] }
                    if p.hi[f] < rest.hi[f] { let mut s = rest; s.lo[f] = s.lo[f].max(above(f, p.hi[f])); if s.lo[f] <= s.hi[f] { v.push(s) } rest.hi[f] = p.hi[f] }
                }
                v
            }).collect();
        }
        for q in parts { if !out.iter().any(|(_, k)| (0..NF).all(|i| k.lo[i] <= q.lo[i] && k.hi[i] >= q.hi[i])) { out.push((*a, q)) } }
    }
    out
}
/// The step that turns `>=` into `>`: big enough to survive EPS, too small to matter in play.
fn step(f: usize) -> f32 { match f { F_MANA => 0.01, F_ENERGY | F_EPAY | F_CP => 1e-3, _ => 5e-5 } }
fn below(f: usize, v: f32) -> f32 { v - step(f) }
fn above(f: usize, v: f32) -> f32 { v + step(f) }

fn split(boxes: &[(Action, Range)]) -> Split {
    let mut p = Split { blocks: vec![], start: [0; STATES] };
    let mut seen: Vec<(Vec<(Action, Range)>, u16)> = vec![];
    for st in 0..STATES {
        let v = specialise(boxes, st);
        let same = |a: &Vec<(Action, Range)>| a.len() == v.len() && a.iter().zip(&v).all(|(x, y)| x.0 == y.0 && x.1.lo == y.1.lo && x.1.hi == y.1.hi);
        if let Some((_, k)) = seen.iter().find(|s| same(&s.0)) { p.start[st] = *k; continue }
        p.start[st] = p.blocks.len() as u16;
        seen.push((v.clone(), p.blocks.len() as u16));
        let chunks: Vec<&[(Action, Range)]> = if v.is_empty() { vec![&[]] } else { v.chunks(NB).collect() };
        let nc = chunks.len();
        for (k, ch) in chunks.into_iter().enumerate() {
            let mut b = Block { b: [[-INF; NB]; MAXR], c: [0.0; MAXR], f: [0; MAXR], nr: 0, act: [Action::Pool; NB], next: k + 1 < nc };
            for (i, (a, _)) in ch.iter().enumerate() { b.act[i] = *a }
            for f in 0..NX {
                // seconds per unit: timers fall 1 per second, energy rises 10, mana at most 256
                let (up, dn) = if f < NT { (1024.0, 1.0) } else if f == F_ENERGY { (0.1, 1024.0) } else { (1.0 / 256.0, 1024.0) };
                if ch.iter().any(|(_, r)| r.lo[f] > -INF) { let n = b.nr; b.f[n] = f as u8; b.c[n] = -up; for (i, (_, r)) in ch.iter().enumerate() { b.b[n][i] = r.lo[f] * up } b.nr += 1 }
                if ch.iter().any(|(_, r)| r.hi[f] < INF) { let n = b.nr; b.f[n] = f as u8; b.c[n] = dn; for (i, (_, r)) in ch.iter().enumerate() { b.b[n][i] = -r.hi[f] * dn } b.nr += 1 }
            }
            // unused lanes never open
            if ch.len() < NB { if b.nr == 0 { b.nr = 1 } for i in ch.len()..NB { b.b[0][i] = 1e9 } }
            p.blocks.push(b);
        }
    }
    p
}

// ------------------------------------------------------------------------------------------------ parser
#[derive(Clone, Debug, PartialEq)]
enum Tok { Num(f32), Id(String), Op(&'static str) }
fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out = vec![];
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() { i += 1; continue }
        if ch.is_ascii_digit() || (ch == '.' && i + 1 < c.len() && c[i + 1].is_ascii_digit()) {
            let s0 = i;
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') { i += 1 }
            let v = c[s0..i].iter().collect::<String>().parse::<f32>().map_err(|e| e.to_string())?;
            if i < c.len() && c[i] == 's' { i += 1 }
            out.push(Tok::Num(v));
        } else if ch.is_alphabetic() || ch == '_' || ch == '$' {
            let s0 = i;
            while i < c.len() && (c[i].is_alphanumeric() || matches!(c[i], '_' | '.' | '$')) { i += 1 }
            let id: String = c[s0..i].iter().collect();
            // names that stand for a longer expression
            match SHORT.iter().find(|x| x.0 == id) { Some(x) => out.extend(lex(x.1)?), None => out.push(Tok::Id(id)) }
        } else {
            let two: String = c[i..(i + 2).min(c.len())].iter().collect();
            let op = match two.as_str() { ">=" => ">=", "<=" => "<=", "==" => "=", "!=" => "!=", "&&" => "and", "||" => "or", _ => "" };
            if !op.is_empty() { out.push(Tok::Op(op)); i += 2; continue }
            out.push(Tok::Op(match ch { '>' => ">", '<' => "<", '=' => "=", '(' => "(", ')' => ")", '+' => "+", '-' => "-", '*' => "*", '/' => "/", '!' => "not", _ => return Err(format!("unexpected '{ch}'")) }));
            i += 1;
        }
    }
    for t in out.iter_mut() { if let Tok::Id(s) = t { match s.as_str() { "and" => *t = Tok::Op("and"), "or" => *t = Tok::Op("or"), "not" => *t = Tok::Op("not"), _ => {} } } }
    Ok(out)
}
/// a*feature + b
#[derive(Clone, Copy, Debug)]
struct Lin { f: Option<usize>, a: f32, b: f32 }
type Dnf = Vec<Range>;
struct P<'a> { t: &'a [Tok], i: usize, env: &'a Env, vars: &'a [(String, Vec<Tok>)], depth: u32 }
fn and(a: &Dnf, b: &Dnf) -> Dnf { a.iter().flat_map(|x| b.iter().filter_map(move |y| x.and(y))).collect() }
impl<'a> P<'a> {
    fn eat(&mut self, o: &str) -> bool { if matches!(self.t.get(self.i), Some(Tok::Op(x)) if *x == o) { self.i += 1; true } else { false } }
    fn or(&mut self, neg: bool) -> Result<Dnf, String> {
        let mut l = self.and(neg)?;
        while self.eat("or") { let r = self.and(neg)?; if neg { l = and(&l, &r) } else { l.extend(r) } }
        Ok(l)
    }
    fn and(&mut self, neg: bool) -> Result<Dnf, String> {
        let mut l = self.not(neg)?;
        while self.eat("and") { let r = self.not(neg)?; if neg { l.extend(r) } else { l = and(&l, &r) } }
        if l.len() > 512 { return Err("condition too complex".into()) }
        Ok(l)
    }
    fn not(&mut self, neg: bool) -> Result<Dnf, String> {
        if self.eat("not") { return self.not(!neg) }
        // a parenthesis can open a boolean or an arithmetic group: try boolean first
        let save = self.i;
        if self.eat("(") {
            if let Ok(d) = self.or(neg) { if self.eat(")") && !matches!(self.t.get(self.i), Some(Tok::Op(">" | "<" | ">=" | "<=" | "=" | "!=" | "+" | "-" | "*" | "/"))) { return Ok(d) } }
            self.i = save;
        }
        if let Some(Tok::Id(n)) = self.t.get(self.i) {
            if let Some((_, body)) = self.vars.iter().find(|v| v.0 == *n) {
                if self.depth > 20 { return Err(format!("'{n}' refers to itself")) }
                // a boolean variable, unless it parses as a number
                let mut q = P { t: body, i: 0, env: self.env, vars: self.vars, depth: self.depth + 1 };
                let num = q.sum().is_ok() && q.i == body.len();
                if !num {
                    let mut q = P { t: body, i: 0, env: self.env, vars: self.vars, depth: self.depth + 1 };
                    let d = q.or(neg)?;
                    if q.i != body.len() { return Err(format!("cannot read the end of '{n}'")) }
                    self.i += 1;
                    return Ok(d);
                }
            }
        }
        let l = self.sum()?;
        let op = match self.t.get(self.i) { Some(Tok::Op(o @ (">" | "<" | ">=" | "<=" | "=" | "!="))) => { self.i += 1; *o } _ => "" };
        // a bare feature or constant means "is not 0"
        let (op, r) = if op.is_empty() { (">", Lin { f: None, a: 0.0, b: 0.0 }) } else { (op, self.sum()?) };
        let mut l = l;
        let mut r = r;
        let mut op = op;
        if l.f.is_none() && r.f.is_some() { std::mem::swap(&mut l, &mut r); op = match op { ">" => "<", "<" => ">", ">=" => "<=", "<=" => ">=", o => o } }
        if l.f.is_some() && l.f == r.f { l.a -= r.a; r.a = 0.0; r.f = None; if l.a == 0.0 { l.f = None } }
        if r.f.is_some() { return Err("a comparison can read one changing value; the other side must be a number".into()) }
        if neg { op = match op { ">" => "<=", "<" => ">=", ">=" => "<", "<=" => ">", "=" => "!=", _ => "=" } }
        let mut v = r.b - l.b;
        let f = match l.f { None => { let ok = match op { ">" => 0.0 > v, "<" => 0.0 < v, ">=" => 0.0 >= v, "<=" => 0.0 <= v, "=" => v == 0.0, _ => v != 0.0 }; return Ok(if ok { vec![Range::any()] } else { vec![] }) } Some(f) => f };
        v /= l.a;
        // a timer that has run out reads 0 to the author but goes on falling here
        if v == 0.0 && f < NT && f != F_RIPDOWN && f != F_RAKEDOWN && f != F_TIME { if op == "=" { op = "<=" } else if op == "!=" { op = ">" } }
        if l.a < 0.0 { op = match op { ">" => "<", "<" => ">", ">=" => "<=", "<=" => ">=", o => o } }
        let up = |x: f32| above(f, x);
        let dn = |x: f32| below(f, x);
        let mk = |lo: f32, hi: f32| { let mut r = Range::any(); r.lo[f] = lo; r.hi[f] = hi; r };
        Ok(match op { ">" => vec![mk(up(v), INF)], ">=" => vec![mk(v, INF)], "<" => vec![mk(-INF, dn(v))], "<=" => vec![mk(-INF, v)], "=" => vec![mk(v, v)], _ => vec![mk(-INF, dn(v)), mk(up(v), INF)] })
    }
    fn sum(&mut self) -> Result<Lin, String> {
        let mut l = self.prod()?;
        loop {
            let s = if self.eat("+") { 1.0 } else if self.eat("-") { -1.0 } else { return Ok(l) };
            let r = self.prod()?;
            l = match (l.f, r.f) {
                (Some(a), Some(b)) if a != b => return Err("one comparison can read only one changing value".into()),
                (a, b) => Lin { f: a.or(b), a: l.a + s * r.a, b: l.b + s * r.b },
            };
        }
    }
    fn prod(&mut self) -> Result<Lin, String> {
        let mut l = self.atom()?;
        loop {
            let mul = if self.eat("*") { true } else if self.eat("/") { false } else { return Ok(l) };
            let r = self.atom()?;
            if mul { let (x, k) = if r.f.is_none() { (l, r.b) } else if l.f.is_none() { (r, l.b) } else { return Err("cannot multiply two changing values".into()) }; l = Lin { f: x.f, a: x.a * k, b: x.b * k } }
            else { if r.f.is_some() { return Err("cannot divide by a changing value".into()) } l = Lin { f: l.f, a: l.a / r.b, b: l.b / r.b } }
        }
    }
    fn atom(&mut self) -> Result<Lin, String> {
        if self.eat("-") { let l = self.atom()?; return Ok(Lin { f: l.f, a: -l.a, b: -l.b }) }
        if self.eat("(") { let l = self.sum()?; if !self.eat(")") { return Err("missing )".into()) } return Ok(l) }
        match self.t.get(self.i).cloned() {
            Some(Tok::Num(n)) => { self.i += 1; Ok(Lin { f: None, a: 0.0, b: n }) }
            Some(Tok::Id(n)) => {
                if let Some((_, body)) = self.vars.iter().find(|v| v.0 == n) {
                    if self.depth > 20 { return Err(format!("'{n}' refers to itself")) }
                    let mut q = P { t: body, i: 0, env: self.env, vars: self.vars, depth: self.depth + 1 };
                    let l = q.sum()?;
                    if q.i != body.len() { return Err(format!("'{n}' is a condition, not a number")) }
                    self.i += 1;
                    return Ok(l);
                }
                if let Some(v) = self.env.constant(&n) { self.i += 1; return Ok(Lin { f: None, a: 0.0, b: v }) }
                let f = FEATURES.iter().find(|x| x.0 == n).ok_or_else(|| format!("unknown name '{n}'"))?;
                self.i += 1;
                Ok(Lin { f: Some(f.1), a: f.2, b: 0.0 })
            }
            _ => Err("expected a value".into()),
        }
    }
}

/// What an action needs whatever the line says.
fn implicit(a: Action, e: &Env) -> Option<Range> {
    let mut r = Range::any();
    match a {
        Action::Pool => {}
        Action::Shred => { if !e.behind { return None } r.lo[F_EPAY] = e.shred }
        Action::Claw => r.lo[F_EPAY] = e.claw,
        Action::Rake => { if e.bleed_immune { return None } r.lo[F_EPAY] = e.rake }
        Action::Rip => { if e.bleed_immune { return None } r.lo[F_EPAY] = e.rip; r.lo[F_CP] = 1.0 }
        Action::Bite => { r.lo[F_EPAY] = e.bite; r.lo[F_CP] = 1.0 }
        Action::Ravage => { if !e.behind { return None } r.lo[F_EPAY] = e.ravage; r.lo[F_STEALTH] = 1.0 }
        Action::Shift => { if !e.has_shift { return None } r.hi[F_SHIFT] = QUEUE; r.hi[F_ENERGY] = 99.99; r.lo[F_MANA] = e.shift_mana }
        Action::Ff => { if e.ff_external { return None } r.hi[F_FFCD] = QUEUE }
        Action::Innervate => { r.hi[F_INN] = 0.0; r.lo[F_MANA] = e.innervate_mana }
        Action::Tea => { if !e.tea { return None } r.hi[F_TEA] = 0.0; r.hi[F_ENERGY] = 99.99 }
        Action::Potion => { if !e.potion { return None } r.hi[F_POT] = 0.0 }
        Action::Rune => { if !e.rune { return None } r.hi[F_RUNE] = 0.0 }
    }
    Some(r)
}

/// Actions this character can never press, whatever a line says.
pub fn idle(e: &Env) -> Vec<Action> {
    use Action::*;
    [Shred, Rake, Rip, Ravage, Shift, Ff, Tea, Potion, Rune].into_iter().filter(|a| implicit(*a, e).is_none()).collect()
}

/// `let name = expr` definitions and `action [if condition]` lines, `#` comments. Errors name the line.
pub fn compile(src: &str, env: &Env) -> Result<Arc<Program>, String> {
    // a bulk run asks for the same few programs again and again
    type Key = (u64, [u32; 24]);
    static CACHE: OnceLock<RwLock<HashMap<Key, Arc<Program>>>> = OnceLock::new();
    let key: Key = (src.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)), env.key(src.contains("mana.max") || src.contains("mana.missing")));
    let cache = CACHE.get_or_init(Default::default);
    if let Some(p) = cache.read().unwrap().get(&key) { return Ok(p.clone()) }
    let p = Arc::new(parse(src, env)?);
    let mut w = cache.write().unwrap();
    if w.len() > 10_000 { w.clear() }
    w.insert(key, p.clone());
    Ok(p)
}
fn parse(src: &str, env: &Env) -> Result<Program, String> {
    let mut vars: Vec<(String, Vec<Tok>)> = vec![];
    let mut boxes: Vec<(Action, Range)> = vec![];
    // a line indented under another continues it
    let mut lines: Vec<(usize, String)> = vec![];
    for (n, l) in src.lines().enumerate() {
        let l = l.split('#').next().unwrap();
        if l.trim().is_empty() { continue }
        if l.starts_with([' ', '\t']) && !lines.is_empty() { let last = lines.last_mut().unwrap(); last.1.push(' '); last.1.push_str(l.trim()) } else { lines.push((n + 1, l.trim().to_string())) }
    }
    for (n, l) in &lines {
        let fail = |e: String| format!("line {n}: {e}");
        if let Some(d) = l.strip_prefix("let ") {
            let (name, body) = d.split_once('=').ok_or_else(|| fail("expected let name = value".into()))?;
            vars.push((name.trim().to_string(), lex(body).map_err(fail)?));
            continue;
        }
        let (a, c) = match l.split_once(" if ") { Some((a, c)) => (a.trim(), Some(c)), None => (l.as_str(), None) };
        let act = Action::parse(a).ok_or_else(|| fail(format!("unknown action '{a}'")))?;
        let cond = match c {
            None => vec![Range::any()],
            Some(c) => { let t = lex(c).map_err(fail)?; let mut p = P { t: &t, i: 0, env, vars: &vars, depth: 0 }; let d = p.or(false).map_err(fail)?; if p.i != t.len() { return Err(fail(format!("cannot read past token {}", p.i + 1))) } d }
        };
        if let Some(i) = implicit(act, env) { for r in and(&cond, &vec![i]) { boxes.push((act, r)) } }
    }
    if boxes.len() > 256 { return Err("the rotation needs more than 256 condition boxes".into()) }
    // drop boxes that an earlier box with the same action already covers
    let covered = |a: &Range, b: &Range| (0..NF).all(|i| b.lo[i] <= a.lo[i] && b.hi[i] >= a.hi[i]);
    let mut keep: Vec<(Action, Range)> = vec![];
    for (a, r) in boxes { if !keep.iter().any(|(_, k)| covered(&r, k)) { keep.push((a, r)) } }
    let mut mana_top = 0f32;
    for (_, r) in &keep { for v in [r.lo[F_MANA], r.hi[F_MANA]] { if v.is_finite() { mana_top = mana_top.max(v + 1.0) } } }
    Ok(Program { lanes: LaneProgram::new(&keep), boxes: keep, mana_top, one: OnceLock::new() })
}
