//! The rogue's fight. One iteration is a single pass over a few integer timers (microseconds): the next swing of each
//! hand, the next look at the rotation, and the edges of temporary effects.
//!
//! Two modes share this code, as in the druid's engine:
//! * `EXACT` rolls every hit, for the DPS distribution, the breakdown and the log.
//! * otherwise only what changes the course of the fight is rolled (did the builder land, did it crit, did a proc go off)
//!   and every hit adds its expected damage. While Death Mark counts the damage done up to a limit, hits are rolled in
//!   both modes: the expected value of a limited sum is not the limited sum of the expected values.
use crate::apl::*;
use crate::stats::{us, BuffDelta, Fighter, Hand, PAct, CAT_POT, DEADLY_AP32, EVIS_AP, GARROTE_AP, INSTANT_AP, MARK, RUPTURE_AP};

pub const A_MH: usize = 0;
pub const A_OH: usize = 1;
pub const A_WF: usize = 2;
pub const A_SS: usize = 3;
pub const A_BS: usize = 4;
pub const A_HEMO: usize = 5;
pub const A_MUTI: usize = 6;
pub const A_MUTI2: usize = 7;
pub const A_GHOSTLY: usize = 8;
pub const A_SHANK: usize = 9;
pub const A_AMBUSH: usize = 10;
pub const A_GARROTE: usize = 11;
pub const A_EVIS: usize = 12;
pub const A_RUPTURE: usize = 13;
pub const A_MARK: usize = 14;
pub const A_INSTANT: usize = 15;
pub const A_DEADLY: usize = 16;
pub const A_PROC: usize = 17;
pub const A_EXTRA: usize = 18;
pub const A_BOMB: usize = 19;
pub const NA: usize = 20;
pub const ANAME: [&str; NA] = ["Main hand", "Off hand", "Windfury Totem", "Sinister Strike", "Backstab", "Hemorrhage", "Mutilate (main hand)", "Mutilate (off hand)", "Ghostly Strike", "Shank", "Ambush", "Garrote", "Eviscerate", "Rupture", "Death Mark", "Instant Poison", "Deadly Poison", "Item procs", "Extra attacks", "Explosives"];

pub const S1: i32 = 1_000_000;
pub const NEVER: i32 = i32::MAX / 2;
/// A queued cast lands a hair after the cooldown ends, never at the same instant.
pub const GCD: i32 = S1 + 1;
pub const T20: f32 = 1048576.0;
pub const T16: f32 = 65536.0;
/// White swing, ability, Windfury strike: what a hit counts as for item effects.
const W: u32 = 1;
const SP: u32 = 2;
const WF: u32 = 4;
/// Abilities that land without damage of their own: Garrote and Rupture, Death Mark. Few items answer.
const DRY: u32 = 32;
const MARKED: u32 = 64;

/// wyrand, one stream per purpose so that two gear sets see the same luck for the same swing or cast number
#[derive(Clone, Copy)]
pub struct Rng(pub u64);
impl Rng {
    #[inline(always)]
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0xa076_1d64_78bd_642f);
        let t = (self.0 as u128).wrapping_mul((self.0 ^ 0xe703_7ed1_a0b4_28db) as u128);
        (t >> 64) as u64 ^ t as u64
    }
    #[inline(always)]
    pub fn f(&mut self) -> f32 { (self.next() >> 40) as f32 * (1.0 / (1u64 << 24) as f32) }
    /// Yes with a chance of `p` out of 65536.
    #[inline(always)]
    fn yes(&mut self, p: u32) -> bool { p > 0 && ((self.next() >> 48) as u32) < p }
}
pub fn mix(mut z: u64) -> u64 { z = z.wrapping_add(0x9e37_79b9_7f4a_7c15); z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9); z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb); z ^ (z >> 31) }

/// The rolls of one hand: 20-bit thresholds on the attack roll, 16-bit on crit.
#[derive(Clone, Copy, Default)]
pub struct Table { pub w_miss: u32, pub w_avoid: u32, pub w_glance: u32, pub w_crit: u32, pub s_miss: u32, pub s_avoid: u32, /// share of white damage that lands, with glancing blows and crits
    pub white: f32, pub s_land: f32, pub crit: f32, pub glance: (f32, f32), pub block: f32 }
/// One kind of hit: its damage before the crit roll (middle and half the spread), its crit chance and what a crit does.
#[derive(Clone, Copy, Default)]
pub struct Hit { pub mid: f32, pub half: f32, pub crit: f32, pub by: f32 }
impl Hit { #[inline(always)] pub fn mean(&self) -> f32 { self.mid * (1.0 + (self.by - 1.0) * self.crit) } }

/// Everything a hit needs, for one combination of armor and temporary effects.
#[derive(Clone, Copy, Default)]
pub struct Derived { /// avoided on the attack roll of Mutilate, which neither weapon skill nor Precision helps
    pub muti_avoid: u32, pub ap: f32, pub mh: Table, pub oh: Table, pub white: [Hit; 2], pub wf: Hit, pub hit: [Hit; NA], pub evis: [f32; 2], pub tick_crit: f32, pub instant: f32, pub deadly: f32, pub phys_proc: f32, pub sheet_crit: f32, pub spell_crit: f32, pub spell_miss: f32 }

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Dyn { pub ap: f32, pub apx: f32, pub crit: f32, pub aura: f32, pub hit: f32, pub exp: f32, pub arp: f32, pub phys: f32, pub armor: f32, pub poison: f32 }
impl Dyn {
    /// `n` stacks of an effect, all but its attack speed.
    #[inline(always)]
    pub fn count(&mut self, b: &BuffDelta, n: u32) {
        if n == 0 { return }
        let k = n as f32;
        self.ap += b.ap * k; self.apx += b.apx * k; self.crit += b.crit * k; self.aura += b.aura * k; self.hit += b.hit * k; self.exp += b.exp * k; self.arp += b.arp * k; self.phys += b.phys * k; self.armor += b.armor * k; self.poison += b.poison * k;
    }
}

fn table(f: &Fighter, d: &Dyn, h: &Hand) -> Table {
    let sk = 15.0 - h.skill; // the boss's defense above the weapon skill
    let base = 15.0 - h.skill.min(0.0); // parry and glancing blows count no skill above the usual
    let hit = f.hit + d.hit;
    let miss = |more: f32| ((if sk > 10.0 { 0.05 + sk * 0.002 } else { 0.05 + sk * 0.001 }) + more - hit).max(0.0);
    let exp = f.exp + d.exp;
    let dodge = (0.05 + sk * 0.001 - exp).max(0.0);
    let parry = if f.behind { 0.0 } else { (0.05 + base * if base > 10.0 { 0.006 } else { 0.001 } - exp).max(0.0) };
    let block = if f.behind { 0.0 } else { 0.05 };
    let crit = (f.crit + d.crit + h.crit - 0.03 - (f.crit_aura + d.crit + h.crit).clamp(0.0, 0.018)).clamp(0.0, 1.0);
    let (wm, sm) = (miss(if f.dual { 0.19 } else { 0.0 }), miss(0.0));
    let (wa, sa) = (wm + dodge + parry, sm + dodge + parry);
    let glance = 0.4;
    let g = ((1.3 - 0.05 * sk).clamp(0.01, 0.91), (1.2 - 0.03 * sk).clamp(0.2, 0.99));
    let wc = crit.min((1.0 - wa - glance - block).max(0.0));
    Table {
        w_miss: (wm * T20) as u32, w_avoid: (wa * T20) as u32, w_glance: ((wa + glance) * T20) as u32, w_crit: ((wa + glance + wc) * T20) as u32,
        s_miss: (sm * T20) as u32, s_avoid: (sa * T20) as u32, white: 1.0 - wa - glance - wc + glance * (g.0 + g.1) * 0.5 + 2.0 * wc, s_land: 1.0 - sa, crit, glance: g, block: block / (1.0 - sa),
    }
}

pub fn derive(f: &Fighter, d: &Dyn, boss_armor: f32) -> Derived {
    let ap = (f.ap + d.ap) * (1.0 + d.apx);
    let a = ((boss_armor - d.armor - f.arp - d.arp) * f.ignore).max(0.0);
    let arm = (1.0 - a / (a + 5500.0)).max(0.25);
    let phys = f.phys + d.phys;
    let (mh, oh) = (table(f, d, &f.mh), table(f, d, &f.oh));
    let k = &f.k;
    let whole = |h: &Hand, s: f32| ((h.min + h.max) * 0.5 + s * ap / 14.0, (h.max - h.min) * 0.5);
    // (weapon * share + flat + the character's flat damage) * factor + the boss's flat damage taken, then armor
    let hit = |w: (f32, f32), share: f32, add: f32, x: f32, crit: f32, by: f32| Hit { mid: ((w.0 * share + add + phys) * x * f.dmg + f.goa) * arm, half: w.1 * share * x * f.dmg * arm, crit: crit.clamp(0.0, 1.0), by };
    let (m, o) = (whole(&f.mh, f.mh.speed), whole(&f.oh, f.oh.speed));
    let (mn, on) = (whole(&f.mh, f.mh.norm), whole(&f.oh, f.oh.norm));
    let mut t = [Hit::default(); NA];
    // from the front a blocked weapon hit cannot crit
    let (mc, oc) = (mh.crit * (1.0 - mh.block), oh.crit * (1.0 - oh.block));
    t[A_SS] = hit(mn, 1.0, k.ss_add as f32, f.ss, mc, f.lethal);
    if f.mh.dagger {
        t[A_BS] = hit(mn, 1.0, f.bs_add, f.bs, mc + f.bs_crit, f.lethal);
        t[A_AMBUSH] = hit(mn, 1.0, k.ambush_add as f32, f.ambush, mh.crit + f.ambush_crit, 2.0);
        t[A_MUTI] = hit(mn, 1.0, k.muti_add as f32, f.muti, mc + f.muti_crit, f.lethal);
        t[A_MUTI2] = hit(on, 0.5, k.muti_add as f32, f.muti * f.off, oc + f.muti_crit, f.lethal);
    }
    t[A_HEMO] = hit(mn, 1.0, 0.0, f.hemo, mc, f.lethal);
    t[A_GHOSTLY] = hit(mn, 1.0, 0.0, f.ghostly, mc, f.lethal);
    t[A_SHANK] = hit(o, 0.5, 0.0, f.shank, oh.crit, 2.0);
    // Eviscerate rolls its own number, and a block does not stop its crit
    t[A_EVIS] = Hit { mid: (((f.evis_lo + f.evis_hi) * 0.5 + phys) * f.evis * f.dmg + f.goa) * arm, half: (f.evis_hi - f.evis_lo) * 0.5 * f.evis * f.dmg * arm, crit: mh.crit, by: 2.0 };
    Derived {
        muti_avoid: if f.mutilates { table(f, &Dyn { hit: d.hit - f.precision, ..*d }, &Hand { skill: 0.0, ..f.mh }).s_avoid } else { 0 }, ap, mh, oh, white: [hit(m, 1.0, 0.0, 1.0, mh.crit, 2.0), hit(o, 0.5, 0.0, f.off, oh.crit, 2.0)],
        wf: hit((m.0 + k.windfury_ap as f32 * f.mh.speed / 14.0, m.1), 1.0, 0.0, 1.0, mc, 2.0), hit: t, evis: [f.evis_cp * f.evis * f.dmg * arm, EVIS_AP * ap * f.evis * f.dmg * arm],
        tick_crit: mh.crit, instant: (k.instant_dmg as f32 + INSTANT_AP * ap) * f.instant * f.dmg, deadly: (f.deadly_tick + DEADLY_AP32 * ap) * f.deadly * f.dmg, phys_proc: f.dmg * arm, sheet_crit: f.crit_sheet + d.crit, spell_crit: (f.spell_crit + d.aura).min(1.0), spell_miss: (f.spell_miss - d.hit).max(0.0),
    }
}

#[derive(Clone, Default)]
pub struct Detail {
    pub casts: [u64; NA], pub hits: [u64; NA], pub crits: [u64; NA], pub avoided: [u64; NA], pub glances: [u64; NA],
    pub acts: [u64; NACT], pub looks: u64, pub idles: u64, pub shorts: u64, pub polls: u64,
    pub energy_spent: f64, pub energy_wasted: f64, pub cp_wasted: u64, pub cp_made: u64,
    pub slice_up: f64, pub rupture_up: f64, pub garrote_up: f64, pub hemo_up: f64, pub mark_full: u64, pub deadly_stacks: f64,
    pub buff_up: Vec<f64>, pub proc_n: Vec<u64>, pub proc_dmg: Vec<f64>, pub use_n: Vec<u64>,
    pub evis_cp: [u64; 6], pub rupture_cp: [u64; 6], pub slice_cp: [u64; 6],
}
macro_rules! parts { ($arr:ident $vecs:ident $num:ident) => {
    $arr!(casts hits crits avoided glances acts evis_cp rupture_cp slice_cp);
    $vecs!(buff_up proc_n proc_dmg use_n);
    $num!(looks idles shorts polls energy_spent energy_wasted cp_wasted cp_made slice_up rupture_up garrote_up hemo_up mark_full deadly_stacks);
} }
impl crate::work::Part for Detail {
    fn put(&self, o: &mut Vec<f64>) {
        macro_rules! arr { ($($f:ident)*) => { $( o.extend(self.$f.iter().map(|x| *x as f64)); )* } }
        macro_rules! vecs { ($($f:ident)*) => { $( o.push(self.$f.len() as f64); o.extend(self.$f.iter().map(|x| *x as f64)); )* } }
        macro_rules! num { ($($f:ident)*) => { $( o.push(self.$f as f64); )* } }
        parts!(arr vecs num);
    }
    fn get(i: &mut std::slice::Iter<f64>) -> Detail {
        let mut d = Detail::default();
        let mut one = || *i.next().unwrap_or(&0.0);
        macro_rules! arr { ($($f:ident)*) => { $( for x in d.$f.iter_mut() { *x = one() as _ } )* } }
        macro_rules! vecs { ($($f:ident)*) => { $( let n = one() as usize; d.$f = (0..n).map(|_| one() as _).collect(); )* } }
        macro_rules! num { ($($f:ident)*) => { $( d.$f = one() as _; )* } }
        parts!(arr vecs num);
        d
    }
}
impl Detail {
    fn new(f: &Fighter) -> Detail { Detail { buff_up: vec![0.0; f.buffs.len()], proc_n: vec![0; f.procs.len()], proc_dmg: vec![0.0; f.procs.len()], use_n: vec![0; f.uses.len()], ..Default::default() } }
    pub fn add(&mut self, o: &Detail) {
        macro_rules! arr { ($($f:ident)*) => { $( for (a, b) in self.$f.iter_mut().zip(&o.$f) { *a += *b } )* } }
        macro_rules! vecs { ($($f:ident)*) => { $( if self.$f.is_empty() { self.$f = o.$f.clone() } else { for (a, b) in self.$f.iter_mut().zip(&o.$f) { *a += *b } } )* } }
        macro_rules! num { ($($f:ident)*) => { $( self.$f += o.$f; )* } }
        parts!(arr vecs num);
    }
    /// Per fight, for the page.
    pub fn info(&self, nf: f64, dur: f64) -> serde_json::Value {
        let n = |a: Action| self.acts[a as usize] as f64 / nf;
        serde_json::json!({"wasted_energy": self.energy_wasted / nf, "wasted_cp": self.cp_wasted as f64 / nf, "cp": self.cp_made as f64 / nf, "slice_up": self.slice_up / nf / dur, "rupture_up": self.rupture_up / nf / dur, "garrote_up": self.garrote_up / nf / dur, "hemo_up": self.hemo_up / nf / dur,
            "slices": n(Action::Slice), "flurries": n(Action::Flurry), "rushes": n(Action::Rush), "colds": n(Action::Cold), "vanishes": n(Action::Vanish), "teas": n(Action::Tea), "exposes": n(Action::Expose), "premeditations": n(Action::Premeditation), "preparations": n(Action::Preparation),
            "mark_full": self.mark_full as f64 / nf, "duration": dur})
    }
}

/// A fighter with its derived tables ready; cheap to build, shared by all threads.
pub struct Ready<'a> { pub f: &'a Fighter, /// the average damage of all plain spell effects off a hit, by kind of hit (bit number) and hand, before miss and crit; health leeches, which cannot crit, apart
    pub flat: [[[f32; 2]; 2]; 8], /// the effects that have to be rolled one by one
    pub list: Vec<usize>, /// by stacks of Sunder Armor
    pub table: [Derived; 6] }
pub const NBUF: usize = 24;
pub const NBOMB: usize = 3;
pub struct LogLine { pub t: f32, pub msg: String }

impl<'a> Ready<'a> {
    pub fn new(f: &'a Fighter) -> Ready<'a> {
        let mut table = [Derived::default(); 6];
        let from = if f.sunder { 1 } else { 0 };
        for s in from..if f.sunder || f.env.can[Action::Expose as usize] { 6 } else { 1 } { table[s] = derive(f, &Dyn::default(), f.armor - f.armor_static - f.k.sunder as f32 * s as f32) }
        let (mut flat, mut list) = ([[[0f32; 2]; 2]; 8], vec![]);
        for (i, p) in f.procs.iter().enumerate() {
            match p.act[..] {
                [PAct::Dmg { min, max, phys: false, leech, .. }] if p.icd == 0 => for k in 0..8 { if p.mask >> k & 1 == 1 { for h in 0..2 { flat[k][h][leech as usize] += p.p[h].min(1.0) * (min + max) * 0.5 } } },
                _ => list.push(i),
            }
        }
        Ready { f, table, flat, list }
    }
    /// Expected-damage iterations `from..to` of the seed; returns the per-iteration DPS through `out`.
    pub fn fast(&self, seed: u64, from: u64, to: u64, mut out: impl FnMut(u64, f32)) {
        let mut d = Detail::default();
        let mut l = vec![];
        for i in from..to { let (dmg, t) = self.run::<false, false>(seed, i, &mut d, &mut l); out(i, dmg.iter().sum::<f32>() / t) }
    }
    /// Expected-damage iterations with the split by ability.
    pub fn fast_split(&self, seed: u64, from: u64, to: u64, by: &mut [f64; NA]) {
        let mut d = Detail::default();
        let mut l = vec![];
        for i in from..to { let (dmg, t) = self.run::<false, false>(seed, i, &mut d, &mut l); for k in 0..NA { by[k] += (dmg[k] / t) as f64 } }
    }
    /// Fully rolled iterations with every counter.
    pub fn exact(&self, seed: u64, from: u64, to: u64, d: &mut Detail, by: &mut [f64; NA], mut out: impl FnMut(f32)) {
        if d.buff_up.is_empty() { *d = Detail::new(self.f) }
        let mut l = vec![];
        for i in from..to { let (dmg, t) = self.run::<true, false>(seed, i, d, &mut l); let mut s = 0.0; for k in 0..NA { by[k] += (dmg[k] / t) as f64; s += dmg[k] } out(s / t) }
    }
    /// Expected-damage iterations, in batches of 16 fights. Calls `out` with the mean DPS of each batch.
    pub fn batches(&self, seed: u64, from: u64, to: u64, mut out: impl FnMut(u64, f32)) {
        let mut l = crate::lanes::Lanes::new(self, to - from);
        for b in from..to { let d = l.run(seed, b); out(b, d.iter().sum::<f32>() / 16.0) }
    }
    pub fn log(&self, seed: u64, i: u64) -> (f32, Vec<LogLine>) {
        let mut d = Detail::new(self.f);
        let mut l = vec![];
        let (dmg, t) = self.run::<true, true>(seed, i, &mut d, &mut l);
        (dmg.iter().sum::<f32>() / t, l)
    }
    #[inline(always)]
    fn run<const EXACT: bool, const LOG: bool>(&self, seed: u64, iter: u64, det: &mut Detail, log: &mut Vec<LogLine>) -> ([f32; NA], f32) {
        let mut s = Sim::<EXACT, LOG>::new(self, seed, iter, det, log);
        s.fight();
        (s.dmg, s.end as f32 * 1e-6)
    }
}

struct Sim<'a, 'b, const EXACT: bool, const LOG: bool> {
    f: &'a Fighter, r: &'a Ready<'a>, det: &'b mut Detail, log: &'b mut Vec<LogLine>,
    dv: Derived,
    end: i32, now: i32,
    /// next swing of each hand, how long one takes now, and the haste behind that
    swing: [i32; 2], every: [i32; 2], haste: f32,
    look: i32,
    energy: f32, e_tick: i32, e_phase: i32,
    cp: u32,
    /// auras and cooldowns by absolute time, indexed by the rotation's timer features
    t: [i32; NT],
    // bleeds: next tick, combo points of the Rupture
    rupture_next: i32, rupture_cp: usize, garrote_next: i32,
    // poison: until when, next tick, stacks
    deadly: i32, deadly_next: i32, stacks: u32,
    // Death Mark: what it holds, its combo points
    held: f32, mark_cp: f32,
    hack: i32, again: i32, wf: i32, seal: i32, rushed: i32, grave: i32,
    poised: bool, knife: bool, cold: bool, stealth: bool, flaw: bool, exposed: bool,
    /// when each explosive can be used again, and the first of them
    bomb: [i32; NBOMB], bomb_at: i32,
    react: i32, gcd: i32, queued: Action, queued_at: i32,
    // mistakes: how late the end of Slice and Dice and of each bleed is noticed, and whether it is put up again too early
    late: [i32; 3], early: [bool; 3],
    sunders: usize, armor_next: i32,
    aux: i32, b_exp: [i32; NBUF], b_n: [u32; NBUF], b_from: [i32; NBUF],
    p_ready: [i32; NBUF], u_ready: [i32; NBUF], stack_next: i32,
    pdot: [(i32, i32, f32, usize, i32, bool); 8], // next tick, ticks left, damage, proc, time between ticks, physical
    dy: Dyn, bh: f32,
    rw: Rng, rs: Rng, rr: Rng, rx: Rng,
    dmg: [f32; NA],
}

/// Slice and Dice, Rupture and Garrote: their timer, and the timer with the player's reaction.
const DOWN: [(usize, usize); 3] = [(F_SLICE, F_SLICEDOWN), (F_RUPTURE, F_RUPTUREDOWN), (F_GARROTE, F_GARROTEDOWN)];

impl<'a, 'b, const EXACT: bool, const LOG: bool> Sim<'a, 'b, EXACT, LOG> {
    #[inline(always)]
    fn new(r: &'a Ready<'a>, seed: u64, i: u64, det: &'b mut Detail, log: &'b mut Vec<LogLine>) -> Self {
        let f = r.f;
        let h = mix(seed ^ i.wrapping_mul(0xd134_2543_de82_ef95));
        // the fight lengths and tick phases are spread evenly over the iterations rather than rolled
        let u = (i as f64 * 0.618_033_988_749_894_9 + (seed >> 12) as f64 * (1.0 / (1u64 << 52) as f64)).fract();
        let end = us(f.dur + f.var * (2.0 * u - 1.0)).max(S1);
        let mut rr = Rng(mix(h ^ 3));
        let ph = (rr.next() >> 48) as i32 * 100 / 65536 * 1000;
        let start = if f.sunder { 1 } else { 0 };
        let mut t = [-NEVER / 2; NT];
        for k in F_SHANK..NT { t[k] = 0 }
        t[F_LEFT] = end;
        let mut s = Sim {
            f, r, det, log, dv: r.table[start], end, now: 0, swing: [0, if f.dual { (f.oh.speed * 5e5) as i32 } else { NEVER }], every: [0; 2], haste: 1.0, look: 0, energy: f.max_energy, e_tick: 0, e_phase: ph, cp: 0, t,
            rupture_next: NEVER, rupture_cp: 0, garrote_next: NEVER, deadly: -1, deadly_next: NEVER, stacks: 0, held: 0.0, mark_cp: 0.0, hack: 0, again: 0, wf: 0, seal: 0, rushed: -1, grave: 0,
            poised: true, knife: false, cold: false, stealth: f.stealth, flaw: false, exposed: false, bomb: [0; NBOMB], bomb_at: if f.bombs.is_empty() { NEVER } else { 0 }, react: 250_000, gcd: 0, queued: Action::Pool, queued_at: NEVER, late: [0; 3], early: [false; 3],
            sunders: start, armor_next: if f.sunder { 1_500_000 } else { NEVER },
            aux: NEVER, b_exp: [NEVER; NBUF], b_n: [0; NBUF], b_from: [0; NBUF], p_ready: [0; NBUF], u_ready: [0; NBUF], stack_next: NEVER, pdot: [(NEVER, 0, 0.0, 0, S1, false); 8], dy: Dyn::default(), bh: 1.0,
            rw: Rng(mix(h ^ 1)), rs: Rng(mix(h ^ 2)), rr, rx: Rng(mix(h ^ 4)), dmg: [0.0; NA],
        };
        if f.prepull {
            // pressed 3 and 2 seconds before the pull; the energy for it is back by then
            if f.env.can[Action::Flurry as usize] { s.t[F_FLURRY] = us(f.k.flurry_dur) - 3 * S1; s.t[F_FLURRYCD] = f.cd[Action::Flurry as usize] - 3 * S1; s.aux = s.t[F_FLURRY]; if EXACT { s.det.acts[Action::Flurry as usize] += 1 } }
            if f.env.can[Action::Premeditation as usize] { s.cp = f.k.premed_cp as u32; s.t[F_PREMED] = f.cd[Action::Premeditation as usize] - 2 * S1; if EXACT { s.det.acts[Action::Premeditation as usize] += 1 } }
        }
        s.speed();
        s
    }
    #[cold]
    fn tell(&mut self, msg: String) { self.log.push(LogLine { t: self.now as f32 * 1e-6, msg }) }

    // ---- resources
    #[inline(always)]
    fn credit(&mut self) {
        let idx = (self.now + self.e_phase) / 100_000;
        let mut n = (idx - self.e_tick) as f32;
        // Adrenaline Rush: twice as much for the ticks inside it
        if self.rushed > 0 { let to = ((self.rushed + self.e_phase) / 100_000).min(idx); n += (to - self.e_tick).max(0) as f32 * (self.f.regen_rush - 1.0); if self.now >= self.rushed { self.rushed = -1 } }
        self.e_tick = idx;
        self.gain_energy(n);
    }
    #[inline(always)]
    fn gain_energy(&mut self, n: f32) { let e = self.energy + n; self.energy = e.min(self.f.max_energy); if EXACT { self.det.energy_wasted += (e - self.energy) as f64 } }
    #[inline(always)]
    fn points(&mut self, n: u32) { let c = self.cp + n; if EXACT { self.det.cp_made += n as u64; if c > 5 { self.det.cp_wasted += (c - 5) as u64 } } self.cp = c.min(5) }

    // ---- speed and armor
    /// Works the swing times out again; a swing in progress keeps its share.
    fn speed(&mut self) {
        let h = self.f.haste * self.bh * if self.t[F_SLICE] > self.now { 1.0 + self.f.k.slice_haste as f32 } else { 1.0 } * if self.t[F_FLURRY] > self.now { 1.0 + self.f.k.flurry_haste as f32 } else { 1.0 };
        let old = self.haste;
        self.haste = h;
        self.every = [(self.f.mh.speed / h * 1e6) as i32, (self.f.oh.speed / h * 1e6) as i32];
        if self.now > 0 || old != 1.0 { for s in &mut self.swing { if *s > self.now && *s < NEVER { *s = self.now + ((*s - self.now) as f32 * (old / h)) as i32 } } }
    }
    fn refresh(&mut self) {
        let armor = self.f.armor - self.f.armor_static - self.f.k.sunder as f32 * self.sunders as f32;
        self.dv = if self.dy == Dyn::default() { self.r.table[self.sunders] } else { derive(self.f, &self.dy, armor) };
    }
    #[inline(always)]
    fn sync(&mut self) {
        if self.now >= self.armor_next { while self.now >= self.armor_next { self.sunders += 1; self.armor_next = if self.sunders >= 5 { NEVER } else { self.armor_next + 1_500_000 } } self.refresh() }
    }

    // ---- temporary effects
    fn gain(&mut self, i: usize) {
        let b: &BuffDelta = &self.f.buffs[i];
        let n0 = self.b_n[i];
        if n0 == 0 { self.b_from[i] = self.now; if LOG { let n = self.f.buff_names[i].clone(); self.tell(format!("{n} gained")) } }
        self.b_exp[i] = self.now + b.dur;
        self.aux = self.aux.min(self.b_exp[i]);
        if (n0 + 1).min(b.max) != n0 { self.settle(); self.b_n[i] = (n0 + 1).min(b.max); self.recalc() }
        self.poke();
    }
    fn recalc(&mut self) {
        let mut d = Dyn::default();
        let mut h = 1.0;
        for (i, b) in self.f.buffs.iter().enumerate() {
            let n = self.b_n[i];
            d.count(b, n);
            for _ in 0..n { h *= b.haste }
        }
        if d != self.dy { self.dy = d; self.refresh() }
        if h != self.bh { self.bh = h; self.speed() }
    }
    fn add_stack(&mut self, i: usize, exp: i32) { if self.b_n[i] == 0 { self.b_from[i] = self.now } self.b_n[i] = (self.b_n[i] + 1).min(self.f.buffs[i].max); self.b_exp[i] = exp; self.aux = self.aux.min(exp) }
    fn expire(&mut self) {
        let mut next = NEVER;
        let mut ch = false;
        // the end of Slice and Dice and of Blade Flurry slows the swings down
        let slow = [F_SLICE, F_FLURRY].iter().any(|&k| self.t[k] == self.now);
        if slow { if LOG { let n = if self.t[F_SLICE] == self.now { "Slice and Dice" } else { "Blade Flurry" }; self.tell(format!("{n} faded")) } self.speed() }
        for k in [F_SLICE, F_FLURRY] { if self.t[k] > self.now { next = next.min(self.t[k]) } }
        if self.mark_cp > 0.0 { if self.t[F_MARK] <= self.now { self.pay_mark() } else { next = next.min(self.t[F_MARK]) } }
        for i in 0..self.f.buffs.len() {
            if self.b_n[i] > 0 && self.b_exp[i] <= self.now {
                if EXACT { self.det.buff_up[i] += (self.now.min(self.end) - self.b_from[i]) as f64 * 1e-6 }
                if !ch { self.settle() }
                self.b_n[i] = 0; self.b_exp[i] = NEVER; ch = true;
                if LOG { let n = self.f.buff_names[i].clone(); self.tell(format!("{n} faded")) }
            }
            next = next.min(self.b_exp[i]);
        }
        if self.stack_next <= self.now {
            self.stack_next = NEVER;
            for k in 0..self.f.uses.len() { if let (Some(st), Some(b)) = (self.f.uses[k].stack, self.f.uses[k].buff) { if st.every > 0 && self.b_n[b] > 0 {
                if !ch { self.settle() }
                self.add_stack(st.buff, self.b_exp[b]);
                self.stack_next = self.now + st.every;
                ch = true;
            } } }
        }
        next = next.min(self.stack_next);
        for p in 0..self.pdot.len() {
            let (t, n, d, src, per, phys) = self.pdot[p];
            if n > 0 && t <= self.now {
                self.dmg[A_PROC] += d;
                if phys { self.store(d, 1.0) }
                if EXACT && src < self.det.proc_dmg.len() { self.det.proc_dmg[src] += d as f64 }
                if LOG { let n = self.f.proc_names.get(src).cloned().unwrap_or("Item".into()); self.tell(format!("{n} tick {d:.0}")) }
                self.pdot[p] = if n > 1 { (t + per, n - 1, d, src, per, phys) } else { (NEVER, 0, 0.0, 0, S1, false) };
            }
            next = next.min(self.pdot[p].0);
        }
        self.aux = next;
        if ch { self.recalc() }
    }

    /// Item effects off a landed hit of hand `h`.
    #[inline(always)]
    fn procs(&mut self, kind: u32, h: usize, extra: bool) {
        let f = self.f;
        for u in 0..f.uses.len() { if let (Some(st), Some(b)) = (f.uses[u].stack, f.uses[u].buff) { if st.p > 0.0 && self.b_n[b] > 0 && self.rx.f() < st.p * if h == 0 { f.mh.speed } else { f.oh.speed } { let e = self.b_exp[b]; self.settle(); self.add_stack(st.buff, e); self.recalc() } } }
        if f.grave > 0.0 && self.now >= self.grave && self.rx.f() < f.k.grave_chance as f32 {
            self.grave = self.now + us(f.k.grave_icd);
            let d = if EXACT { if self.rx.f() < self.dv.spell_miss { 0.0 } else { f.grave } } else { f.grave * (1.0 - self.dv.spell_miss) };
            self.dmg[A_PROC] += d;
            if LOG { self.tell(format!("Touch of the Grave {d:.0}")) }
        }
        if EXACT { if !f.procs.is_empty() { self.proc_list(kind, h, extra) } return }
        let [a, b] = self.r.flat[kind.trailing_zeros() as usize & 7][h];
        self.dmg[A_PROC] += (a * (1.0 + 0.5 * self.dv.spell_crit) + b) * (1.0 - self.dv.spell_miss);
        if !self.r.list.is_empty() { self.proc_list(kind, h, extra) }
    }
    #[inline(never)]
    fn proc_list(&mut self, kind: u32, h: usize, extra: bool) {
        let (f, r) = (self.f, self.r);
        for k in 0..if EXACT { f.procs.len() } else { r.list.len() } {
            let i = if EXACT { k } else { r.list[k] };
            let p = &f.procs[i];
            if p.mask & kind == 0 || p.p[h] == 0.0 { continue }
            // plain damage with no cooldown needs no roll in expected mode
            if !EXACT && p.icd == 0 && self.mark_cp == 0.0 && matches!(p.act[..], [PAct::Dmg { .. }]) {
                if let PAct::Dmg { min, max, apc, phys, leech } = p.act[0] { self.dmg[A_PROC] += p.p[h] * if phys { self.phys_hit(min, max, apc) } else { self.spell_hit(min, max, leech) } }
                continue;
            }
            if self.now < self.p_ready[i] || self.rx.f() >= p.p[h] { continue }
            if p.icd > 0 { self.p_ready[i] = self.now + p.icd }
            if EXACT { self.det.proc_n[i] += 1 }
            for a in &p.act { self.act(a, i, extra) }
        }
    }
    fn phys_hit(&self, min: f32, max: f32, apc: f32) -> f32 { ((min + max) * 0.5 + apc * self.dv.ap + self.f.phys + self.dy.phys) * self.dv.phys_proc * self.dv.mh.s_land * (1.0 + self.dv.mh.crit) }
    fn spell_hit(&self, min: f32, max: f32, leech: bool) -> f32 { (min + max) * 0.5 * (1.0 - self.dv.spell_miss) * if leech { 1.0 } else { 1.0 + 0.5 * self.dv.spell_crit } }
    fn act(&mut self, a: &PAct, src: usize, extra: bool) {
        match *a {
            PAct::Dmg { min, max, apc, phys, leech } => {
                let d = if !EXACT && !(phys && self.mark_cp > 0.0) { if phys { self.phys_hit(min, max, apc) } else { self.spell_hit(min, max, leech) } } else {
                    let base = min + (max - min) * self.rx.f();
                    let r = self.rx.f();
                    let c = self.rx.f();
                    if phys { if r >= self.dv.mh.s_land { 0.0 } else { (base + apc * self.dv.ap + self.f.phys + self.dy.phys) * self.dv.phys_proc * if c < self.dv.mh.crit { 2.0 } else { 1.0 } } }
                    else if r < self.dv.spell_miss { 0.0 } else { base * if !leech && c < self.dv.spell_crit { 1.5 } else { 1.0 } }
                };
                self.dmg[A_PROC] += d;
                if phys { self.store(d, 1.0) }
                if EXACT && src < self.det.proc_dmg.len() { self.det.proc_dmg[src] += d as f64 }
                if LOG { let n = self.f.proc_names.get(self.f.procs.get(src).map_or(0, |p| p.src)).cloned().unwrap_or("Item".into()); self.tell(format!("{n} {d:.0}")) }
            }
            PAct::Dot { tick, n, per, phys } => {
                // a second proc of the same effect restarts it
                let slot = (0..self.pdot.len()).find(|&k| self.pdot[k].1 > 0 && self.pdot[k].3 == src).or_else(|| (0..self.pdot.len()).find(|&k| self.pdot[k].1 == 0));
                if let Some(k) = slot { self.pdot[k] = (self.now + per, n, tick, src, per, phys); self.aux = self.aux.min(self.now + per) }
            }
            PAct::Buff(b) => self.gain(b),
            PAct::Extra(n) => if !extra { for _ in 0..n { self.white(0, A_EXTRA) } },
            PAct::Energy(e) => { self.credit(); self.gain_energy(e); self.poke() }
        }
    }

    // ---- hits
    /// Something the rotation reads changed while the player waits: the next look comes a reaction later at most.
    #[inline(always)]
    fn poke(&mut self) { if self.gcd <= self.now { let k = self.residual(); self.look = self.look.min(self.now + k) } }
    /// Are hits rolled one by one now?
    #[inline(always)]
    fn rolled(&self) -> bool { EXACT || self.mark_cp > 0.0 }
    /// Physical damage done while Death Mark is on the target goes into it, up to a limit.
    #[inline(always)]
    fn store(&mut self, d: f32, x: f32) {
        if self.mark_cp == 0.0 || d == 0.0 { return }
        let (rate, base, per, apc, all) = MARK;
        let c = self.mark_cp;
        let most = (base + per * c + apc * c * self.dv.ap) * (1.0 + self.dv.sheet_crit) * self.f.mark * all;
        if self.held < most { self.held = (self.held + d * rate * c * self.f.mark * x).min(most); if EXACT && self.held == most { self.det.mark_full += 1 } }
    }
    #[cold]
    fn pay_mark(&mut self) {
        self.settle();
        self.mark_cp = 0.0;
        if self.now <= self.end { self.dmg[A_MARK] += self.held; if EXACT { self.det.hits[A_MARK] += 1 } if LOG { let h = self.held; self.tell(format!("Death Mark {h:.0}")) } }
        self.held = 0.0;
    }
    /// The damage of a landed hit, rolled: weapon and crit.
    #[inline(always)]
    fn roll(&mut self, h: Hit, crit: bool) -> f32 { (h.mid + h.half * (2.0 * self.rx.f() - 1.0)) * if crit { h.by } else { 1.0 } }

    /// What every landed melee hit can set off: the totem, poison, an extra attack, item effects. `h` is the hand.
    #[inline(always)]
    fn on_hit(&mut self, h: usize, kind: u32, totem: bool, r: u64, extra: bool, venom: bool) {
        let hand = if h == 0 { &self.f.mh } else { &self.f.oh };
        if totem && self.f.wf && self.now >= self.wf && ((r >> 48) & 0xFFFF) < 13107 { self.wf = self.now + 100_000; self.windfury() }
        if venom && hand.poison > 0.0 { self.poison(hand, (r >> 32) as u32 & 0xFFFF) }
        if hand.extra && self.now >= self.hack && self.rx.yes(self.f.hack) { self.hack = self.now + 200_000; if LOG { self.tell("Hack and Slash".into()) } self.white(0, A_EXTRA) }
        self.procs(kind, h, extra)
    }
    #[inline(never)]
    fn windfury(&mut self) {
        let r = self.rx.next();
        let roll = (r & 0xFFFFF) as u32;
        let landed = roll >= self.dv.mh.s_avoid;
        if !EXACT { self.dmg[A_WF] += self.dv.wf.mean() * self.dv.mh.s_land } else {
            self.det.casts[A_WF] += 1;
            if landed {
                let crit = ((r >> 20) & 0xFFFF) as f32 / T16 < self.dv.wf.crit;
                let d = self.roll(self.dv.wf, crit);
                self.dmg[A_WF] += d;
                if crit { self.det.crits[A_WF] += 1 } else { self.det.hits[A_WF] += 1 }
                if LOG { self.tell(format!("Windfury strike {}{d:.0}", if crit { "crit " } else { "" })) }
            } else { self.det.avoided[A_WF] += 1 }
        }
        // a Windfury strike can set off the rest, but no second one
        if landed { self.on_hit(0, WF, false, self.rs.0 ^ r, false, true) }
    }
    /// The poison of a hand rolls: `bits` are 16 fresh random ones.
    #[inline(always)]
    fn poison(&mut self, hand: &Hand, bits: u32) {
        let v = self.t[F_VENOM] > self.now;
        let p = hand.poison + self.dy.poison + if v { self.f.k.venom_chance as f32 } else { 0.0 };
        if !hand.deadly {
            let x = if v { 1.0 + self.f.k.venom_instant as f32 } else { 1.0 };
            if !EXACT { self.dmg[A_INSTANT] += p * self.dv.instant * x * (1.0 - self.dv.spell_miss) * (1.0 + 0.5 * self.dv.spell_crit); return }
            if bits as f32 >= p * T16 { return }
            self.det.casts[A_INSTANT] += 1;
            if self.rx.f() < self.dv.spell_miss { self.det.avoided[A_INSTANT] += 1; return }
            let crit = self.rx.f() < self.dv.spell_crit;
            let d = self.dv.instant * x * (1.0 + self.f.k.instant_var as f32 * (self.rx.f() - 0.5)) * if crit { 1.5 } else { 1.0 };
            self.dmg[A_INSTANT] += d;
            if crit { self.det.crits[A_INSTANT] += 1 } else { self.det.hits[A_INSTANT] += 1 }
            if LOG { self.tell(format!("Instant Poison {}{d:.0}", if crit { "crit " } else { "" })) }
        } else {
            if bits as f32 >= p * T16 { return }
            if EXACT { self.det.casts[A_DEADLY] += 1 }
            if self.rx.f() < self.dv.spell_miss { if EXACT { self.det.avoided[A_DEADLY] += 1 } return }
            self.settle();
            if self.deadly <= self.now { self.stacks = 1; self.deadly_next = self.now + 3 * S1 } else { self.stacks = (self.stacks + 1).min(5) }
            self.deadly = self.now + us(self.f.k.deadly_dur);
            if LOG { let n = self.stacks; self.tell(format!("Deadly Poison, stack {n}")) }
        }
    }
    /// An auto attack of hand `h`, counted under `slot`.
    #[inline(always)]
    fn white(&mut self, h: usize, slot: usize) {
        let r = self.rw.next();
        let roll = (r & 0xFFFFF) as u32;
        let t = if h == 0 { self.dv.mh } else { self.dv.oh };
        let landed = roll >= t.w_avoid;
        let hit = self.dv.white[h];
        if !self.rolled() { self.dmg[slot] += hit.mid * t.white } else {
            if EXACT { self.det.casts[slot] += 1 }
            if landed {
                let mut d = self.roll(hit, false);
                let kind = if roll < t.w_glance { d *= t.glance.0 + (t.glance.1 - t.glance.0) * self.rx.f(); if EXACT { self.det.glances[slot] += 1 } "glance " } else if roll < t.w_crit { d *= 2.0; if EXACT { self.det.crits[slot] += 1 } "crit " } else { if EXACT { self.det.hits[slot] += 1 } "" };
                self.dmg[slot] += d;
                self.store(d, 1.0);
                if LOG { self.tell(format!("{} {kind}{d:.0}", ANAME[slot])) }
            } else { if EXACT { self.det.avoided[slot] += 1 } if LOG { self.tell(format!("{} {}", ANAME[slot], if roll < t.w_miss { "missed" } else { "dodged" })) } }
        }
        if landed { self.on_hit(h, W, h == 0, r, slot == A_EXTRA, true) }
        else if roll < t.w_miss { self.missed(h) }
    }
    /// A white swing missed: Rumination strikes again at times, with a hit that counts as an ability's.
    #[inline(always)]
    fn missed(&mut self, h: usize) {
        let again = if h == 0 { self.f.mh.again } else { self.f.oh.again };
        if self.now < self.again || !self.rx.yes(again) { return }
        self.again = self.now + self.f.again_icd;
        let t = if h == 0 { self.dv.mh } else { self.dv.oh };
        let mut hit = self.dv.white[h];
        hit.crit *= 1.0 - t.block;
        let r = self.rx.next();
        let landed = (r & 0xFFFFF) as u32 >= t.s_avoid;
        if !self.rolled() { self.dmg[A_EXTRA] += hit.mean() * t.s_land } else {
            if EXACT { self.det.casts[A_EXTRA] += 1 }
            if landed {
                let crit = ((r >> 20) & 0xFFFF) as f32 / T16 < hit.crit;
                let d = self.roll(hit, crit);
                self.dmg[A_EXTRA] += d;
                self.store(d, 1.0);
                if EXACT { if crit { self.det.crits[A_EXTRA] += 1 } else { self.det.hits[A_EXTRA] += 1 } }
                if LOG { self.tell(format!("Rumination {}{d:.0}", if crit { "crit " } else { "" })) }
            } else if EXACT { self.det.avoided[A_EXTRA] += 1 }
        }
        if landed { let bits = self.rs.0 ^ r; self.on_hit(h, SP, h == 0, bits, false, true) }
    }
    /// The energy an ability takes, with every discount that it uses up.
    #[inline(always)]
    fn pay(&mut self, a: Action) -> f32 {
        let f = self.f;
        let mut c = f.cost[a as usize];
        let finisher = matches!(a, Action::Eviscerate | Action::Rupture | Action::Slice | Action::Expose | Action::Mark);
        if self.poised && !matches!(a, Action::Shank | Action::Mark) { c -= f.poised; self.poised = false }
        if finisher && self.knife { if self.t[F_KNIFE] > self.now { c -= f.knife_off } self.knife = false; self.t[F_KNIFE] = -NEVER / 2 }
        c = c.max(0.0);
        if f.eureka && self.t[F_RACE] > self.now && cheaper(a) { c *= 0.9 }
        self.energy -= c;
        if EXACT { self.det.energy_spent += c as f64 }
        c
    }
    /// One strike of hand `h` with an ability: whether it landed and whether it crit.
    #[inline(always)]
    fn strike(&mut self, slot: usize, h: usize, x: f32, bonus: f32, sure: bool, totem: bool) -> (bool, bool) {
        let mut hit = self.dv.hit[slot];
        hit.mid *= x; hit.half *= x;
        hit.crit = (hit.crit + bonus).min(1.0);
        let r = self.rs.next();
        let t = if h == 0 { self.dv.mh } else { self.dv.oh };
        let (avoid, lands) = if sure { (0, 1.0) } else if slot == A_AMBUSH { (t.s_miss, 1.0 - t.s_miss as f32 / T20) } else { (t.s_avoid, t.s_land) };
        let landed = (r & 0xFFFFF) as u32 >= avoid;
        let crit = landed && (((r >> 20) & 0xFFFF) as f32) < hit.crit * T16;
        if !self.rolled() { self.dmg[slot] += hit.mean() * lands } else {
            if EXACT { self.det.casts[slot] += 1 }
            if landed {
                let d = self.roll(hit, crit);
                self.dmg[slot] += d;
                self.store(d, 1.0);
                if EXACT { if crit { self.det.crits[slot] += 1 } else { self.det.hits[slot] += 1 } }
                if LOG { let (e, c) = (self.energy, self.cp); self.tell(format!("{} {}{d:.0}  [energy {e:.0}, cp {c}]", ANAME[slot], if crit { "crit " } else { "" })) }
            } else { if EXACT { self.det.avoided[slot] += 1 } if LOG { self.tell(format!("{} avoided", ANAME[slot])) } }
        }
        if landed { let bits = self.rs.next(); self.on_hit(h, SP, totem, bits, false, true) }
        (landed, crit)
    }
    #[inline(always)]
    fn eureka(&self) -> f32 { if self.f.eureka && self.t[F_RACE] > self.now { 1.1 } else { 1.0 } }
    fn unhide(&mut self) { if self.stealth { self.stealth = false; self.swing[0] = self.swing[0].max(self.now); if self.f.dual { self.swing[1] = self.swing[1].max(self.now) } } }

    /// An ability that gives combo points.
    #[inline(always)]
    fn builder(&mut self, a: Action) {
        let f = self.f;
        let paid = self.pay(a);
        self.unhide();
        let x = self.eureka();
        let cold = if self.cold && !matches!(a, Action::Hemorrhage | Action::Ghostly) { f.k.cold_crit as f32 } else { 0.0 };
        let flaw = self.flaw && matches!(a, Action::Sinister | Action::Backstab | Action::Hemorrhage);
        let bonus = cold + if flaw { 1.0 } else { 0.0 };
        let (landed, crit) = match a {
            Action::Mutilate => {
                // one roll to land for both blades
                let roll = (self.rs.next() & 0xFFFFF) as u32;
                if roll < self.dv.muti_avoid {
                    if EXACT { self.det.casts[A_MUTI] += 1; self.det.avoided[A_MUTI] += 1 }
                    if LOG { self.tell("Mutilate avoided".into()) }
                    (false, false)
                } else {
                    self.points(f.k.muti_cp as u32);
                    let x = x * if self.deadly > self.now { 1.0 + f.k.muti_poison as f32 } else { 1.0 };
                    let a = self.strike(A_MUTI, 0, x, bonus, true, true);
                    let b = self.strike(A_MUTI2, 1, x, bonus, true, false);
                    (true, a.1 || b.1)
                }
            }
            Action::Sinister => self.strike(A_SS, 0, x, bonus, false, true),
            Action::Backstab => self.strike(A_BS, 0, x, bonus, false, true),
            Action::Hemorrhage => self.strike(A_HEMO, 0, x, bonus, false, true),
            Action::Ghostly => self.strike(A_GHOSTLY, 0, x, bonus, false, true),
            _ => self.strike(A_AMBUSH, 0, x, bonus, false, true),
        };
        if flaw { self.flaw = false }
        if !landed { self.gain_energy(paid * 0.8); return }
        if cold > 0.0 { self.cold = false }
        if a != Action::Mutilate { self.points(1) }
        if crit && self.now >= self.seal && self.rs.yes(f.seal) { self.seal = self.now + 500_000; self.points(1) }
        if crit && f.head_rush && matches!(a, Action::Sinister | Action::Backstab | Action::Hemorrhage) { self.gain_energy(f.k.head_rush as f32) }
        match a {
            Action::Backstab => if self.rs.yes(f.wounds) { self.points(1) },
            Action::Hemorrhage => { self.settle(); if EXACT { let u = self.now + us(f.k.hemo_dur); self.det.hemo_up += (u.min(self.end) - self.t[F_HEMO].max(self.now).min(self.end)) as f64 * 1e-6 } self.t[F_HEMO] = self.now + us(f.k.hemo_dur) }
            Action::Ghostly => self.t[F_WINDOW] = self.now + us(f.k.ghostly_window),
            Action::Ambush => { self.t[F_WINDOW] = -NEVER / 2; if self.rs.yes(f.initiative) { self.points(1) } }
            _ => {}
        }
    }
    #[inline(always)]
    fn garrote(&mut self) {
        let f = self.f;
        let paid = self.pay(Action::Garrote);
        self.unhide();
        self.t[F_WINDOW] = -NEVER / 2;
        let r = self.rs.next();
        // Garrote and Ambush cannot be dodged, parried or blocked
        let landed = (r & 0xFFFFF) as u32 >= self.dv.mh.s_miss;
        if EXACT { self.det.casts[A_GARROTE] += 1 }
        if LOG { let e = self.energy; self.tell(format!("Garrote {}  [energy {e:.0}]", if landed { "applied" } else { "avoided" })) }
        if !landed { if EXACT { self.det.avoided[A_GARROTE] += 1 } self.gain_energy(paid * 0.8); return }
        self.settle();
        let until = self.now + 3 * S1 * f.garrote_ticks;
        if EXACT { self.det.garrote_up += (until.min(self.end) - self.t[F_GARROTE].max(self.now).min(self.end)) as f64 * 1e-6 }
        self.t[F_GARROTE] = until;
        self.garrote_next = self.now + 3 * S1;
        if f.slips { self.notice(2) }
        self.points(1);
        if self.rs.yes(f.initiative) { self.points(1) }
        let bits = self.rs.next();
        self.on_hit(0, DRY, true, bits, false, true);
    }
    /// The combo points are spent; what the talents give back.
    #[inline(always)]
    fn spent(&mut self) {
        let f = self.f;
        let n = self.cp as f32;
        self.cp = 0;
        if f.relentless > 0.0 && self.rs.f() < f.relentless * n { self.gain_energy(f.k.relentless_energy as f32) }
        if self.rs.yes(f.ruthless) { self.points(1) }
    }
    #[inline(always)]
    fn finisher(&mut self, a: Action) {
        let f = self.f;
        let paid = self.pay(a);
        self.unhide();
        let cp = self.cp;
        let n = cp as f32;
        if a == Action::Slice {
            let until = self.now + (((f.k.slice_dur as f32 + 3.0 * n) * f.slice) * 1e6) as i32;
            if EXACT { self.det.slice_cp[cp as usize] += 1; self.det.slice_up += (until.min(self.end) - self.t[F_SLICE].max(self.now).min(self.end)) as f64 * 1e-6 }
            let on = self.t[F_SLICE] > self.now;
            self.t[F_SLICE] = until;
            self.aux = self.aux.min(until);
            if !on { self.speed() }
            if f.slips { self.notice(0) }
            if LOG { let e = self.energy; self.tell(format!("Slice and Dice  [{cp} cp, energy {e:.0}]")) }
            return self.spent();
        }
        let r = self.rs.next();
        if a == Action::Mark { self.t[F_MARKCD] = self.now + f.cd[a as usize] + self.delay(f.late_cd) }
        // Death Mark can miss, but cannot be dodged or parried
        let landed = (r & 0xFFFFF) as u32 >= if a == Action::Mark { self.dv.mh.s_miss } else { self.dv.mh.s_avoid };
        let slot = match a { Action::Eviscerate => A_EVIS, Action::Rupture => A_RUPTURE, _ => A_MARK };
        if EXACT && a != Action::Expose { self.det.casts[slot] += 1; if !landed { self.det.avoided[slot] += 1 } }
        if a == Action::Eviscerate {
            let mut h = self.dv.hit[A_EVIS];
            let x = self.eureka();
            h.mid = (h.mid + n * (self.dv.evis[0] + self.dv.evis[1])) * x; h.half *= x;
            if self.cold { h.crit = 1.0 }
            if !self.rolled() { self.dmg[A_EVIS] += h.mean() * self.dv.mh.s_land } else if landed {
                let crit = ((r >> 20) & 0xFFFF) as f32 / T16 < h.crit;
                let d = self.roll(h, crit);
                self.dmg[A_EVIS] += d;
                self.store(d, 1.0);
                if EXACT { self.det.evis_cp[cp as usize] += 1; if crit { self.det.crits[A_EVIS] += 1 } else { self.det.hits[A_EVIS] += 1 } }
                if LOG { let e = self.energy; self.tell(format!("Eviscerate {}{d:.0}  [{cp} cp, energy {e:.0}]", if crit { "crit " } else { "" })) }
            }
            if landed { self.cold = false; if f.flaw > 0.0 && self.rs.f() < f.flaw * n { self.flaw = true } }
        }
        if LOG && (a != Action::Eviscerate || !landed) { let e = self.energy; let name = match a { Action::Eviscerate => "Eviscerate", Action::Rupture => "Rupture", Action::Expose => "Expose Armor", _ => "Death Mark" }; self.tell(format!("{name} {}  [{cp} cp, energy {e:.0}]", if landed { "applied" } else { "avoided" })) }
        if !landed { self.gain_energy(paid * 0.8); return }
        match a {
            Action::Rupture => {
                self.settle();
                let until = self.now + 2 * S1 * (f.rupture_ticks + cp as i32);
                if EXACT { self.det.rupture_cp[cp as usize] += 1; self.det.rupture_up += (until.min(self.end) - self.t[F_RUPTURE].max(self.now).min(self.end)) as f64 * 1e-6 }
                self.t[F_RUPTURE] = until;
                self.rupture_next = self.now + 2 * S1;
                self.rupture_cp = cp as usize;
                if f.slips { self.notice(1) }
            }
            Action::Mark => {
                if self.mark_cp > 0.0 { self.pay_mark() }
                self.settle();
                self.mark_cp = n; self.held = 0.0;
                self.t[F_MARK] = self.now + us(f.k.mark_dur);
                self.aux = self.aux.min(self.t[F_MARK]);
            }
            Action::Expose => {
                // takes the place of the warriors' five Sunder Armors
                self.t[F_EXPOSE] = self.now + us(f.k.expose_dur);
                if !f.sunder { self.sunders = ((f.k.expose_cp * n as f64 / f.k.sunder).round() as usize).min(5); self.exposed = true; self.refresh() }
            }
            _ => {}
        }
        self.spent();
        let bits = self.rs.next();
        // Death Mark carries no poison
        self.on_hit(0, match a { Action::Eviscerate => SP, Action::Rupture => DRY, _ => MARKED }, true, bits, false, a != Action::Mark);
    }

    // ---- damage over time
    /// Pays out the ticks up to now. Between two of these calls nothing that a tick depends on has changed, except that
    /// Hemorrhage and Venom may have run out.
    #[inline(always)]
    fn settle(&mut self) {
        if self.rupture_next <= self.now {
            let last = self.t[F_RUPTURE].min(self.now);
            while self.rupture_next <= last {
                let c = self.rupture_cp;
                let d = (self.f.k.rupture_tick as f32 + self.f.k.rupture_cp as f32 * c as f32 + self.dv.ap * RUPTURE_AP[c]) * self.f.rupture;
                self.tick(A_RUPTURE, d, self.rupture_next);
                self.rupture_next += 2 * S1;
            }
        }
        if self.garrote_next <= self.now {
            let last = self.t[F_GARROTE].min(self.now);
            while self.garrote_next <= last {
                let d = (self.f.k.garrote_tick as f32 + self.dv.ap * GARROTE_AP) * self.f.garrote;
                self.tick(A_GARROTE, d, self.garrote_next);
                self.garrote_next += 3 * S1;
            }
        }
        if self.deadly_next <= self.now {
            let last = self.deadly.min(self.now);
            while self.deadly_next <= last {
                let d = self.dv.deadly * self.stacks as f32 * if self.deadly_next < self.t[F_VENOM] { 1.0 + self.f.k.venom_deadly as f32 } else { 1.0 };
                let c = self.dv.spell_crit;
                if !EXACT { self.dmg[A_DEADLY] += d * (1.0 + 0.5 * c) } else {
                    let crit = self.rx.f() < c;
                    let d = if crit { d * 1.5 } else { d };
                    self.dmg[A_DEADLY] += d;
                    if crit { self.det.crits[A_DEADLY] += 1 } else { self.det.hits[A_DEADLY] += 1 }
                    if LOG { self.log.push(LogLine { t: self.deadly_next as f32 * 1e-6, msg: format!("Deadly Poison tick {}{d:.0}", if crit { "crit " } else { "" }) }) }
                }
                self.deadly_next += 3 * S1;
            }
            if self.deadly <= self.now { self.deadly_next = NEVER; self.stacks = 0 }
        }
    }
    #[inline(always)]
    fn tick(&mut self, slot: usize, d: f32, at: i32) {
        let d = d * self.f.dmg * if at < self.t[F_HEMO] { 1.0 + self.f.k.hemo_bleed as f32 } else { 1.0 };
        let c = self.dv.tick_crit;
        if !self.rolled() { self.dmg[slot] += d * (1.0 + c); return }
        let crit = self.rx.f() < c;
        let d = if crit { d * 2.0 } else { d };
        self.dmg[slot] += d;
        // Death Mark takes twice as much from a rogue's bleeds
        self.store(d, 2.0);
        if EXACT { if crit { self.det.crits[slot] += 1 } else { self.det.hits[slot] += 1 } }
        if LOG { self.log.push(LogLine { t: at as f32 * 1e-6, msg: format!("{} tick {}{d:.0}", ANAME[slot], if crit { "crit " } else { "" }) }) }
    }

    // ---- mistakes
    /// A delay of up to `most`.
    #[inline(always)]
    fn delay(&mut self, most: i32) -> i32 { if most == 0 { 0 } else { ((self.rr.next() >> 32) * most as u64 >> 32) as i32 } }
    /// How the end of what was just put up will be noticed.
    fn notice(&mut self, k: usize) { self.late[k] = self.delay(self.f.late_down); let p = self.f.early; self.early[k] = self.rr.yes(p) }
    /// The button the player hits when the rotation says `a`.
    #[inline(never)]
    fn slip(&mut self, a: Action) -> Action {
        let f = self.f;
        let can = |s: &Self, b: Action| s.f.env.can[b as usize] && s.energy >= s.f.cost[b as usize] - if s.poised { s.f.poised } else { 0.0 };
        let soon = |t: i32| t > self.now && t - self.now <= 3 * S1;
        if a == Action::Eviscerate {
            if self.early[0] && soon(self.t[F_SLICE]) && can(self, Action::Slice) { return Action::Slice }
            if self.early[1] && soon(self.t[F_RUPTURE]) && can(self, Action::Rupture) { return Action::Rupture }
        }
        let b = match a { Action::Eviscerate => Action::Slice, Action::Slice | Action::Rupture | Action::Mark => Action::Eviscerate, Action::Backstab => Action::Sinister, _ => return a };
        if self.rr.yes(f.wrong) && can(self, b) { b } else { a }
    }

    // ---- the player
    #[inline(always)]
    fn reaction(&mut self) -> i32 { let r = (self.rr.next() >> 32) as u32; self.f.react_lo + ((r as u64 * self.f.react_span as u64) >> 32) as i32 }
    #[inline(always)]
    fn features(&self) -> [f32; NX] {
        let mut x = [0f32; NX];
        for i in 0..NT { x[i] = (self.t[i] - self.now) as f32 * 1e-6 }
        // the player notices that something is gone a reaction time after it fell off
        for (k, (a, b)) in DOWN.iter().enumerate() { x[*b] = x[*a] + (self.react + self.late[k]) as f32 * 1e-6 }
        x[F_ENERGY] = self.energy;
        let mut m = -NEVER / 2;
        for i in 0..self.f.buffs.len() { if self.b_n[i] > 0 { m = m.max(self.b_exp[i]) } }
        x[F_BUFF] = (m - self.now) as f32 * 1e-6;
        x
    }
    #[cold]
    #[inline(never)]
    fn use_items(&mut self, only: Option<usize>) {
        let f = self.f;
        let mut next = NEVER;
        for i in 0..f.uses.len() {
            let u = &f.uses[i];
            if only.map_or(u.cat == CAT_POT, |o| o != i) { continue }
            // the rotation sees times as fractions of a second, which can round up to a hair before the moment
            if self.u_ready[i] <= self.now + 1000 {
                self.u_ready[i] = self.now + u.cd;
                if u.cat == CAT_POT { self.t[F_POT] = self.now + u.catcd.max(u.cd) } else if u.cat != 0 { for k in 0..f.uses.len() { if k != i && f.uses[k].cat == u.cat { self.u_ready[k] = self.u_ready[k].max(self.now + u.catcd) } } }
                if EXACT { self.det.use_n[i] += 1 }
                if LOG { self.tell(format!("Used {}", u.name)) }
                if let Some(b) = u.buff { self.gain(b) }
                if let Some(st) = u.stack { if st.every > 0 { let e = self.b_exp[u.buff.unwrap()]; self.settle(); self.add_stack(st.buff, e); self.recalc(); self.stack_next = self.now + st.every; self.aux = self.aux.min(self.stack_next) } }
                for a in &u.act { self.act(a, usize::MAX, false) }
            }
        }
        for i in 0..f.uses.len() { if f.uses[i].cat != CAT_POT { next = next.min(self.u_ready[i]) } }
        self.t[F_USE] = next;
    }
    /// Nothing to press for the next `n` seconds: time for an explosive. True if the throw takes a moment.
    #[cold]
    #[inline(never)]
    fn throw(&mut self, n: f32) -> bool {
        let f = self.f;
        let Some(k) = (0..f.bombs.len()).find(|&k| self.bomb[k] <= self.now) else { return false };
        let b = f.bombs[k];
        // at least half of the throw has to fit (a little more, as waiting times come in tenths of a second)
        if n < b.cast as f32 * 0.55e-6 { return false }
        for j in 0..f.bombs.len() { self.bomb[j] = if j == k { self.now + b.cd } else { self.bomb[j].max(self.now + b.wait) } }
        self.bomb_at = (0..f.bombs.len()).map(|j| self.bomb[j]).min().unwrap();
        let mean = (b.min + b.max) * 0.5;
        let d = if !EXACT { self.spell_hit(b.min, b.max, false) } else {
            self.det.casts[A_BOMB] += 1;
            if self.rx.f() < self.dv.spell_miss { self.det.avoided[A_BOMB] += 1; 0.0 } else {
                let crit = self.rx.f() < self.dv.spell_crit;
                if crit { self.det.crits[A_BOMB] += 1 } else { self.det.hits[A_BOMB] += 1 }
                (mean + (b.max - b.min) * (self.rx.f() - 0.5)) * if crit { 1.5 } else { 1.0 }
            }
        };
        self.dmg[A_BOMB] += d;
        if LOG { self.tell(format!("Explosive {d:.0}")) }
        if b.cast == 0 { return false }
        self.gcd = self.now + b.cast;
        self.look = self.gcd;
        true
    }
    /// The rotation's turn, with the global cooldown ready.
    #[inline(always)]
    fn act_now(&mut self) {
        self.react = self.reaction();
        loop {
            self.sync();
            self.credit();
            let x = self.features();
            let knife = self.knife && self.t[F_KNIFE] > self.now;
            let st = state(self.cp, self.stealth, self.t[F_WINDOW] > self.now, self.poised, knife, self.cold, self.f.eureka && self.t[F_RACE] > self.now);
            let a = if self.queued_at <= self.now { self.queued } else {
                if EXACT { self.det.looks += 1 }
                match self.r.f.prog.split().look(st, &x) { Ok(a) => a, Err(n) => { if self.now >= self.bomb_at && !self.stealth && self.throw(n) { return } return self.idle(n) } }
            };
            let f = self.f;
            let a = if f.slips { self.slip(a) } else { a };
            // pressed inside the queue window: it goes off as its cooldown ends, unless a look before then finds better
            let wait = match a { Action::Shank => self.t[F_SHANK], Action::Ghostly => self.t[F_GHOSTLY], Action::Mark => self.t[F_MARKCD], _ => 0 };
            if wait > self.now { self.queued = a; self.queued_at = wait; self.look = wait.min(self.now + self.react); return }
            if EXACT && a != Action::Pool { self.det.acts[a as usize] += 1 }
            let cd = f.cd[a as usize];
            match a {
                Action::Pool => return self.idle(0.0),
                Action::Ghostly => { self.t[F_GHOSTLY] = self.now + cd + self.delay(f.late_cd); self.builder(a) }
                Action::Sinister | Action::Backstab | Action::Hemorrhage | Action::Mutilate | Action::Ambush => self.builder(a),
                Action::Garrote => self.garrote(),
                Action::Shank => {
                    self.pay(a);
                    self.unhide();
                    self.t[F_SHANK] = self.now + cd + self.delay(f.late_cd);
                    if f.venom { self.settle(); self.t[F_VENOM] = self.now + us(f.k.venom_dur) }
                    self.strike(A_SHANK, 1, 1.0, 0.0, true, true);
                    self.gain_energy(f.shank_energy);
                    if self.rs.yes(f.knife) { self.points(f.k.knife_cp as u32); self.knife = true; self.t[F_KNIFE] = self.now + us(f.k.knife_dur) }
                }
                Action::Eviscerate | Action::Rupture | Action::Slice | Action::Expose | Action::Mark => self.finisher(a),
                Action::Flurry => { self.pay(a); let on = self.t[F_FLURRY] > self.now; self.t[F_FLURRY] = self.now + us(f.k.flurry_dur); self.t[F_FLURRYCD] = self.now + cd + self.delay(f.late_cd); self.aux = self.aux.min(self.t[F_FLURRY]); if !on { self.speed() } if LOG { self.tell("Blade Flurry".into()) } }
                Action::Rush => { self.rushed = self.now + us(f.k.rush_dur); self.t[F_RUSH] = self.rushed; self.t[F_RUSHCD] = self.now + cd + self.delay(f.late_cd); if LOG { self.tell("Adrenaline Rush".into()) } }
                Action::Preparation => { self.t[F_PREP] = self.now + cd; for k in [F_COLD, F_PREMED, F_VANISH, F_GHOSTLY, F_FLURRYCD, F_RUSHCD, F_SHANK] { self.t[k] = self.now } if LOG { self.tell("Preparation".into()) } }
                // the rest is off the global cooldown
                Action::Cold => { self.t[F_COLD] = self.now + cd + self.delay(f.late_cd); self.cold = true; if LOG { self.tell("Cold Blood".into()) } continue }
                Action::Premeditation => { self.t[F_PREMED] = self.now + cd; self.points(f.k.premed_cp as u32); if LOG { self.tell("Premeditation".into()) } continue }
                Action::Vanish => { self.t[F_VANISH] = self.now + cd; self.stealth = true; if LOG { self.tell("Vanish".into()) } continue }
                Action::Items => { self.use_items(None); continue }
                Action::Potion => { self.use_items(f.potion); continue }
                Action::Racial => { let b = f.racial.unwrap(); self.t[F_RACECD] = self.now + f.racial_cd; self.gain(b); self.t[F_RACE] = self.b_exp[b]; continue }
                Action::Tea => { self.t[F_TEA] = self.now + 300 * S1; self.energy = f.max_energy; if LOG { self.tell("Thistle Tea".into()) } continue }
            }
            self.queued_at = NEVER;
            self.gcd = self.now + GCD + self.delay(f.gap);
            self.look = self.gcd;
            return;
        }
    }
    /// A player who looks every `react` (150 to 350 ms) looks this long after a random moment: the residual life of
    /// that renewal process, drawn by inverting its distribution.
    #[inline(always)]
    fn residual(&mut self) -> i32 {
        let u = self.rr.f();
        let (lo, w) = (self.f.react_lo as f32, self.f.react_span as f32);
        let mean = lo + 0.5 * w;
        let a = u * mean;
        if a <= lo { a as i32 } else { (lo + w - (w * w - 2.0 * w * (a - lo)).max(0.0).sqrt()) as i32 }
    }
    /// Nothing to press: sleep until a line can open. The looks in between find nothing, so only the first one after
    /// the opening is simulated.
    #[inline(always)]
    fn idle(&mut self, n: f32) {
        if EXACT { self.det.idles += 1 }
        // energy comes in 0.1 s ticks, so the straight-line estimate can be up to one tick late
        let open = self.now.saturating_add(((n - 0.11).max(0.0) * 1e6).min(9e8) as i32);
        let next = self.now + self.react;
        self.look = if next >= open { next } else { let k = self.residual(); open.saturating_add(k) };
        if self.queued_at < NEVER { self.look = next.min(self.queued_at) }
    }

    #[inline(always)]
    fn fight(&mut self) {
        loop {
            // swings up to the player's next look; none from Stealth
            loop {
                let h = (self.swing[1] < self.swing[0]) as usize;
                let at = self.swing[h];
                if self.stealth || at >= self.look { break }
                if at > self.end { return self.finish() }
                if self.aux <= at { self.now = self.aux; self.expire(); continue }
                self.now = at;
                self.sync();
                self.swing[h] = self.now + self.every[h];
                self.white(h, h);
            }
            if self.look > self.end { return self.finish() }
            if self.aux <= self.look { self.now = self.aux; self.expire(); continue }
            self.now = self.look;
            self.act_now();
        }
    }
    #[inline(always)]
    fn finish(&mut self) {
        while self.aux <= self.end { self.now = self.aux; self.expire() }
        self.now = self.end;
        self.settle();
        if EXACT { for i in 0..self.f.buffs.len() { if self.b_n[i] > 0 { self.det.buff_up[i] += (self.end - self.b_from[i]) as f64 * 1e-6 } } }
        if LOG { self.log.sort_by(|a, b| a.t.total_cmp(&b.t)) }
    }
}
