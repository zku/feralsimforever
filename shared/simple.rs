//! Makes a rotation easier to play: fewer rules, and fewer conditions in them, for as little DPS as possible.
//!
//! The rotation is first read as this character sees it, with talents, costs and weapons filled in, so that lines and conditions
//! that say nothing here are gone. Then, step by step, whatever costs the least for its weight is left out: a line, a
//! condition, or one of two ways to meet it. Every step is played in the same fights. What remains is a rotation for each
//! number of rules, from which the player chooses.
use crate::apl::*;
use crate::presets::LEVELS;
use crate::search::{Point, Row, Search};
use crate::stats::*;
use std::sync::Arc;

/// The share of the DPS that a condition has to add to be worth remembering.
const WORTH: f64 = 0.0007;
/// Names that are either true or not.
const FLAGS: [&str; 9] = ["clearcasting", "stealth", "cold_blood", "seal.command", "seal.righteousness", "seal.crusader", "seal.fury", "seal.any", "favor.up"];
#[derive(Clone)]
struct Rule { name: String, act: Action, when: Vec<Range> }
#[derive(Clone)]
struct List(Vec<Rule>);
/// A side of a range: the feature, and whether it is the lower end.
type Side = (usize, bool);

fn get(r: &Range, s: Side) -> f32 { if s.1 { r.lo[s.0] } else { r.hi[s.0] } }
fn set(r: &mut Range, s: Side, v: f32) { if s.1 { r.lo[s.0] = v } else { r.hi[s.0] = v } }
fn open(s: Side) -> f32 { if s.1 { -INF } else { INF } }
fn sides(r: &Range) -> Vec<Side> { (0..NF).flat_map(|f| [(f, true), (f, false)]).filter(|s| get(r, *s) != open(*s)).collect() }
fn covers(a: &Range, b: &Range) -> bool { (0..NF).all(|i| a.lo[i] <= b.lo[i] && a.hi[i] >= b.hi[i]) }

/// A limit taken apart: its round number, and whether the number itself is left out.
fn number(f: usize, lower: bool, v: f32) -> (f64, bool) {
    let (v, st) = (v as f64, step(f) as f64);
    let grid = if st >= 0.01 { 0.1 } else if st >= 1e-3 { 0.01 } else { 1e-3 };
    let r = (v / grid).round() * grid;
    let d = if lower { v - r } else { r - v };
    if (d - st).abs() < st * 0.6 { (r, true) } else if d.abs() < st * 0.4 { (r, false) } else { (v, false) }
}
fn show(v: f64) -> String { let s = format!("{v:.3}"); s.trim_end_matches('0').trim_end_matches('.').to_string() }
fn say(s: Side, v: f32) -> String {
    let (n, _, mul) = FEATURES.iter().find(|x| x.1 == s.0).copied().unwrap_or(("?", 0, 1.0));
    if FLAGS.contains(&n) { let t = if s.1 { n.into() } else { format!("not {n}") }; return SHORT.iter().find(|q| q.1.trim_matches(['(', ')']) == t).map_or(t, |q| q.0.into()) }
    let (x, strict) = number(s.0, s.1, v);
    let (x, lower) = if mul < 0.0 { (0.0 - x, !s.1) } else { (x, s.1) };
    // of whole things, more than 4 is at least 5
    let (x, strict) = if counted(s.0).is_some() && strict { (if lower { x + 1.0 } else { x - 1.0 }, false) } else { (x, strict) };
    let t = format!("{n} {}{} {}", if lower { '>' } else { '<' }, if strict { "" } else { "=" }, show(x));
    SHORT.iter().find(|q| q.1.trim_matches(['(', ')']) == t).map_or(t, |q| q.0.into())
}
impl Rule {
    /// The limits that all ways to meet the condition share, and what is left of each way.
    fn split(&self) -> (Vec<(Side, f32)>, Vec<Vec<(Side, f32)>>) {
        let all: Vec<(Side, f32)> = sides(&self.when[0]).into_iter().map(|s| (s, get(&self.when[0], s))).filter(|(s, v)| self.when.iter().all(|r| get(r, *s) == *v)).collect();
        let rest: Vec<Vec<(Side, f32)>> = self.when.iter().map(|r| sides(r).into_iter().map(|s| (s, get(r, s))).filter(|x| !all.contains(x)).collect()).collect();
        if rest.iter().any(|r| r.is_empty()) { (all, vec![]) } else { (all, rest) }
    }
    fn conditions(&self) -> usize { let (a, r) = self.split(); a.len() + r.iter().map(|x| x.len()).sum::<usize>() }
    fn text(&self) -> String {
        let (all, rest) = self.split();
        let join = |v: &[(Side, f32)]| v.iter().map(|(s, x)| say(*s, *x)).collect::<Vec<_>>().join(" and ");
        let mut o = join(&all);
        if !rest.is_empty() {
            let r = rest.iter().map(|x| join(x)).collect::<Vec<_>>().join(" or ");
            o = if o.is_empty() { r } else { format!("{o} and ({r})") };
        }
        if o.is_empty() { self.name.clone() } else { format!("{} if {o}", self.name) }
    }
    /// Ways that another way includes are left out.
    fn tidy(&mut self) {
        let mut k = 0;
        while k < self.when.len() { if (0..self.when.len()).any(|j| j != k && covers(&self.when[j], &self.when[k]) && (j < k || !covers(&self.when[k], &self.when[j]))) { self.when.remove(k); } else { k += 1 } }
    }
}
/// A rotation as this character sees it, written down again.
#[cfg(test)]
pub fn again(src: &str, env: &Env) -> Result<String, String> { List::read(src, env).map(|l| l.text()) }
/// A number that is easy to keep in mind, near `x`: energy in fives, seconds whole.
fn round(f: usize, x: f64) -> f64 { if counted(f).is_some() || f < NT { x.round() } else if x > 200.0 { (x / 100.0).round() * 100.0 } else { (x / 5.0).round() * 5.0 } }

impl List {
    fn read(src: &str, env: &Env) -> Result<List, String> {
        let mut o: Vec<Rule> = vec![];
        for l in read(src, env)? {
            let Some(i) = implicit(l.act, env) else { continue };
            // no way can be met that contradicts what the action needs, or that an earlier line for the same action has
            let when: Vec<Range> = l.when.into_iter().filter(|r| r.and(&i).is_some_and(|x| !o.iter().any(|p| p.act == l.act && p.when.iter().any(|q| q.and(&i).is_some_and(|y| covers(&y, &x)))))).collect();
            if when.is_empty() { continue }
            let mut r = Rule { name: l.name, act: l.act, when };
            // what the action needs anyway is no condition
            for s in sides(&i) { for w in &mut r.when { let v = get(w, s); if v != open(s) && (if s.1 { v <= get(&i, s) } else { v >= get(&i, s) }) { set(w, s, open(s)) } } }
            // of something that is there or not, only one side says anything
            for w in &mut r.when { for s in sides(w) { let v = get(w, s); if FEATURES.iter().any(|q| q.1 == s.0 && FLAGS.contains(&q.0)) && (if s.1 { v <= 0.0 } else { v >= 1.0 }) { set(w, s, open(s)) } } }
            r.tidy();
            o.push(r);
        }
        Ok(List(o))
    }
    fn text(&self) -> String { self.0.iter().map(|r| r.text()).collect::<Vec<_>>().join("\n") }
    fn odd(&self) -> usize { self.numbers().iter().filter(|(_, s, v)| { let x = number(s.0, s.1, *v).0; (round(s.0, x) - x).abs() > 1e-4 }).count() }
    /// A rule counts as much as two conditions, and a number like 48 is a little harder than 50.
    fn weight(&self) -> f64 { self.0.iter().map(|r| 2.0 + r.conditions() as f64).sum::<f64>() + 0.2 * self.odd() as f64 }
    fn numbers(&self) -> Vec<(usize, Side, f32)> {
        let mut o: Vec<(usize, Side, f32)> = vec![];
        for (k, r) in self.0.iter().enumerate() { for w in &r.when { for s in sides(w) { let x = (k, s, get(w, s)); if !o.contains(&x) && !FEATURES.iter().any(|q| q.1 == s.0 && FLAGS.contains(&q.0)) { o.push(x) } } } }
        o
    }
    fn change(&self, k: usize, f: impl FnOnce(&mut Rule)) -> List { let mut l = self.clone(); f(&mut l.0[k]); l.0[k].tidy(); l }
    /// The same number at another value, wherever the rule has it.
    fn with(&self, (k, s, v): (usize, Side, f32), x: f64) -> List {
        let strict = number(s.0, s.1, v).1;
        let y = x as f32 + if !strict { 0.0 } else if s.1 { step(s.0) } else { -step(s.0) };
        self.change(k, |r| for w in &mut r.when { if get(w, s) == v { set(w, s, y) } })
    }
    /// Everything that makes the list one step easier.
    fn easier(&self) -> Vec<List> {
        let mut o = vec![];
        for (k, r) in self.0.iter().enumerate() {
            if self.0.len() > 1 { let mut l = self.clone(); l.0.remove(k); o.push(l) }
            let (all, rest) = r.split();
            for (s, _) in &all { o.push(self.change(k, |r| for w in &mut r.when { set(w, *s, open(*s)) })) }
            for (j, x) in rest.iter().enumerate() {
                o.push(self.change(k, |r| { r.when.remove(j); }));
                for (s, _) in x { o.push(self.change(k, |r| set(&mut r.when[j], *s, open(*s)))) }
            }
        }
        for n in self.numbers() { let x = number(n.1.0, n.1.1, n.2).0; let y = round(n.1.0, x); if (y - x).abs() > 1e-4 { o.push(self.with(n, y)) } }
        o
    }
    /// The same rules with one number a step higher or lower.
    fn near(&self) -> Vec<List> {
        let mut o = vec![];
        for n in self.numbers() {
            let (f, x) = (n.1.0, number(n.1.0, n.1.1, n.2).0);
            let by: &[f64] = if counted(f).is_some() { &[-1.0, 1.0] } else if f < NT { if x == 0.0 { &[] } else { &[-2.0, -1.0, 1.0, 2.0] } } else if x > 200.0 { &[-500.0, 500.0] } else { &[-15.0, -10.0, -5.0, 5.0, 10.0, 15.0] };
            for d in by { let y = round(f, x + d); if f < NT || y > 0.0 { if !counted(f).is_some_and(|n| !(1.0..=n).contains(&y)) { o.push(self.with(n, y)) } } }
        }
        o
    }
}

impl Search<'_> {
    /// Plays all of these in the same fights, the first of them always to the end; returns the DPS of each that took part.
    async fn play(&self, v: &[List], last: u32) -> Vec<Option<Row>> {
        let base = Point::of(self.base);
        let p: Vec<Point> = v.iter().map(|l| Point { apl: Arc::from(l.text()), ..base.clone() }).collect();
        let rows = self.race(p.len() as u64, &|i| Some(p[i as usize].clone()), p.len(), last).await.0;
        p.iter().map(|x| rows.iter().find(|r| r.p == *x).cloned()).collect()
    }
    /// Of the changes in `v` the one that is worth most by `gain` (its number, the DPS it adds, the gain); the first of `v` is the
    /// list as it is. All of them play a little, the best eight play on.
    async fn pick(&self, v: Vec<List>, gain: impl Fn(&List, f64, f64) -> f64) -> Option<(List, f64, f64)> {
        let mut v = v;
        for (some, last) in [(8, 32), (1, 256)] {
            let r = self.play(&v, last).await;
            let z = r[0].as_ref()?;
            let mut o: Vec<(usize, f64, f64)> = (1..v.len()).filter_map(|i| r[i].as_ref().map(|x| { let d = x.a.diff(&z.a).0; (i, d, gain(&v[i], d, z.a.mean())) })).collect();
            o.sort_by(|a, b| b.2.total_cmp(&a.2).then(v[a.0].weight().total_cmp(&v[b.0].weight())));
            if some == 1 { return o.first().map(|b| (v[b.0].clone(), b.1, b.2)) }
            o.truncate(some);
            v = std::iter::once(v[0].clone()).chain(o.iter().map(|b| v[b.0].clone())).collect();
        }
        None
    }
    /// The same number of rules with better numbers, and without conditions that are not worth remembering.
    async fn polish(&self, mut l: List) -> List {
        // 55 energy instead of 53, whole seconds: all at once, as long as that costs next to nothing
        let mut easy = l.clone();
        while let Some((n, y)) = easy.numbers().into_iter().find_map(|n| { let x = number(n.1.0, n.1.1, n.2).0; let y = round(n.1.0, x); ((y - x).abs() > 1e-4).then_some((n, y)) }) { easy = easy.with(n, y) }
        if easy.text() != l.text() { if let [Some(a), Some(b)] = &self.play(&[l.clone(), easy.clone()], 256).await[..] { if b.a.diff(&a.a).0 > -2.0 * WORTH * a.a.mean() { l = easy } } }
        for _ in 0..10 {
            if self.stopped() { break }
            let mut v = vec![l.clone()];
            for x in l.near().into_iter().chain(l.easier().into_iter().filter(|x| x.0.len() == l.0.len())) { if !v.iter().any(|y| y.text() == x.text()) { v.push(x) } }
            let w = l.weight();
            let Some((x, d, g)) = self.pick(v, |x, d, dps| d + dps * WORTH * (w - x.weight())).await else { break };
            // what luck alone could be is no reason to go on
            if g < 0.4 && !(g > 0.0 && d > -0.3 && x.weight() < w - 0.9) { break }
            l = x;
        }
        l
    }
    /// For each number of rules the best rotation that was found, the most rules first.
    ///
    /// Who asks for easy rules is no machine, and some short lists only work for one. So the search plays like
    /// somebody good, with a few mistakes, unless the character has some of its own. The rows are then played as the character
    /// is set, and `also` tells what an average player makes of them: the rotation as it was first, then every row.
    pub async fn simple(&self, starts: &[String], last: u32) -> Result<(Vec<Row>, Row), String> {
        use std::sync::atomic::Ordering::Relaxed;
        self.job.quiet.store(true, Relaxed);
        let e = &self.base.encounter;
        let clean = e.slips == Slips::default() && e.react_max_ms <= LEVELS[0].2;
        let player = |l: usize| { let mut s = self.base.clone(); if clean { let e = &mut s.encounter; (_, e.react_min_ms, e.react_max_ms, e.slips) = LEVELS[l] } s };
        let (good, average) = (player(1), player(2));
        let by = |base| Search { base, job: self.job, seed: self.seed, keep: self.keep, goal: self.goal, t0: self.t0, rules: None };
        let pick = by(&good).down(starts).await?;
        // stopped: what there is by now gets a short last look
        let last = if self.job.stop.swap(false, Relaxed) { 64 } else { last };
        self.view(|w| w.phase = "settling the numbers".into());
        let p: Vec<Point> = pick.iter().map(|l| Point { apl: Arc::from(l.text()), ..Point::of(self.base) }).collect();
        let (rows, was) = self.race(p.len() as u64, &|i| Some(p[i as usize].clone()), p.len(), last).await;
        let (two, was2) = if clean { by(&average).race(p.len() as u64, &|i| Some(p[i as usize].clone()), p.len(), last).await } else { (vec![], was.clone()) };
        let mut both: Vec<(Row, f64)> = rows.into_iter().filter_map(|r| { let m = if clean { two.iter().find(|x| x.p == r.p)?.a.mean() } else { r.a.mean() }; Some((r, m)) }).collect();
        both.sort_by_key(|r| r.0.p.apl.lines().count());
        // more rules have to do more
        let mut top = 0.0;
        both.retain(|(r, m)| { let m = r.a.mean() + m; let ok = m > top + 0.4; if ok { top = m } ok });
        both.reverse();
        let also: Vec<f64> = std::iter::once(was2.a.mean()).chain(both.iter().map(|x| x.1)).collect();
        let rows = both.into_iter().map(|x| x.0).collect();
        self.view(|w| w.also = if clean { also } else { vec![] });
        self.job.quiet.store(false, Relaxed);
        Ok((rows, was))
    }
    async fn down(&self, starts: &[String]) -> Result<Vec<List>, String> {
        let env = Fighter::new(self.base)?.env;
        self.view(|w| w.phase = "comparing the rotations".into());
        let mut all: Vec<List> = vec![];
        for t in std::iter::once(&self.base.apl).chain(starts) { let l = List::read(t, &env)?; if !l.0.is_empty() && !all.iter().any(|x| x.text() == l.text()) { all.push(l) } }
        let first = self.play(&all, 256).await;
        let dps = |k: &usize| first[*k].as_ref().map_or(0.0, |r| r.a.mean());
        let mut order: Vec<usize> = (0..all.len()).collect();
        order.sort_by(|a, b| dps(b).total_cmp(&dps(a)));
        // one that starts far behind rarely ends ahead
        let best = order.first().map_or(0.0, |k| dps(k));
        order.retain(|k| dps(k) > 0.985 * best);
        order.truncate(3);
        // down from the best rotations, always leaving out what costs the least for its weight
        let mut seen: Vec<(List, f64)> = vec![];
        let n = order.len();
        for (turn, k) in order.iter().enumerate() {
            let mut now = all[*k].clone();
            let (mut at, from) = (dps(k), now.0.len());
            let end = 0.85 * at;
            seen.push((now.clone(), at));
            while now.0.len() > 2 && at > end && !self.stopped() {
                self.view(|w| { w.phase = format!("rotation {} of {n}, down to {} rules", turn + 1, now.0.len()); w.progress = 0.5 * (turn as f64 + 1.0 - (now.0.len() - 2) as f64 / (from - 2).max(1) as f64) / n as f64 });
                let mut v = vec![now.clone()];
                for l in now.easier() { if !v.iter().any(|x| x.text() == l.text()) { v.push(l) } }
                let w = now.weight();
                let Some((l, d, _)) = self.pick(v, |l, d, _| d.min(0.0) / (w - l.weight()).max(0.1)).await else { break };
                now = l;
                at += d;
                seen.push((now.clone(), at));
            }
        }
        // for each number of rules the best of these with its numbers adjusted, or the one before it with a rule less
        let most = seen.iter().map(|x| x.0.0.len()).max().unwrap_or(0);
        let sizes: Vec<usize> = (2..=most).rev().filter(|n| seen.iter().any(|x| x.0.0.len() == *n)).collect();
        let mut pick: Vec<List> = vec![];
        for (k, n) in sizes.iter().enumerate() {
            self.view(|w| { w.phase = format!("the best {n} rules"); w.progress = 0.5 + 0.45 * k as f64 / sizes.len() as f64 });
            let mut v: Vec<&(List, f64)> = seen.iter().filter(|x| x.0.0.len() == *n).collect();
            let best = v.iter().map(|x| x.1).fold(0.0, f64::max);
            v.retain(|x| x.1 >= best * 0.999);
            v.sort_by(|a, b| a.0.weight().total_cmp(&b.0.weight()));
            if self.stopped() { pick.push(v[0].0.clone()); continue }
            let mut two = vec![self.polish(v[0].0.clone()).await];
            if let Some(p) = pick.last().filter(|p| p.0.len() == n + 1) {
                let less = std::iter::once(p.clone()).chain((0..p.0.len()).map(|k| { let mut l = p.clone(); l.0.remove(k); l })).collect();
                if let Some((l, ..)) = self.pick(less, |_, d, _| d).await { if l.text() != two[0].text() { two.push(self.polish(l).await) } }
            }
            let r = self.play(&two, 256).await;
            let worth = |k: usize| r[k].as_ref().map_or(0.0, |x| x.a.mean() * (1.0 - WORTH * two[k].weight()));
            pick.push(two[if two.len() > 1 && worth(1) > worth(0) { 1 } else { 0 }].clone());
        }
        Ok(pick)
    }
}
