//! Finding the best character: many setups, one ranking.
//!
//! * `race` ranks any number of candidates. All of them play the same fights with the same luck, so two sets are
//!   compared by their paired difference, which is far less noisy than either DPS. Everyone gets a short look, whoever
//!   is out of reach drops out, the rest get four times as many fights, and so on until the ranking is settled.
//! * `all` races every combination of the options given.
//! * `best` climbs instead: from the current character it tries every single change, keeps the few best characters,
//!   and repeats; then it races every combination of the options that came close. For spaces too big to enumerate.
pub use crate::class::USEFUL;
use crate::class;
use crate::must::Rules;
use crate::data::{db, Item};
use crate::engine::Ready;
use crate::stats::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use crate::work::Instant;

/// Raises a shared maximum, kept as the bits of an f64.
fn raise(a: &AtomicU64, m: f64) { let mut b = a.load(Relaxed); while m > f64::from_bits(b) { match a.compare_exchange_weak(b, m.to_bits(), Relaxed, Relaxed) { Ok(_) => break, Err(x) => b = x } } }

/// What a candidate changes about the base setup.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Point { pub gear: [Gear; NSLOT], pub tal: Arc<str>, pub apl: Arc<str> }
impl Point {
    pub fn of(s: &Setup) -> Point {
        let mut g = [Gear::default(); NSLOT];
        for (a, b) in g.iter_mut().zip(&s.gear) { *a = *b }
        Point { gear: g, tal: s.talents.as_str().into(), apl: s.apl.as_str().into() }.canon()
    }
    pub fn put(&self, s: &mut Setup) {
        s.gear.clear();
        s.gear.extend_from_slice(&self.gear);
        if s.talents.as_str() != &*self.tal { s.talents.clear(); s.talents.push_str(&self.tal) }
        if s.apl.as_str() != &*self.apl { s.apl.clear(); s.apl.push_str(&self.apl) }
    }
    /// Rings and trinkets have no order.
    fn canon(mut self) -> Point {
        for k in [10, 12] { let key = |g: &Gear| (std::cmp::Reverse(g.id), g.ench, g.sfx); if key(&self.gear[k + 1]) < key(&self.gear[k]) { self.gear.swap(k, k + 1) } }
        self
    }
    /// Can these be worn together?
    pub fn wearable(&self) -> bool {
        let g = &self.gear;
        for k in [10, 12] { if g[k].id != 0 && g[k].id == g[k + 1].id { return false } }
        let d = db();
        if g[15].id != 0 && (g[14].id == g[15].id && !(class::DUAL && d.item(g[14].id).map_or(false, |i| i.u == 0)) || d.item(g[14].id).map_or(false, |i| i.hand.as_deref() == Some("2h"))) { return false }
        let mut lim: Vec<(u32, u32, u32)> = vec![];
        for x in g { if let Some(Some((c, n))) = d.item(x.id).map(|i| i.lc) { match lim.iter_mut().find(|l| l.0 == c) { Some(l) => { l.2 += 1; if l.2 > n { return false } } None => lim.push((c, n, 1)) } } }
        true
    }
}

// ------------------------------------------------------------------------------------------------- progress
#[derive(Default)]
pub struct Job {
    pub stop: AtomicBool, pub fights: AtomicU64, pub built: AtomicU64,
    pub view: Mutex<View>,
    pub show: Show,
    /// races say nothing about their rows: they are steps on the way to something else
    pub quiet: std::sync::atomic::AtomicBool,
}
/// What someone who watches the search gets to see. Nothing is recorded, beyond the list of new leaders, unless somebody
/// asked within the last second and a half.
#[derive(Default)]
pub struct Show { until: AtomicU64, room: AtomicU64, dots: Mutex<Vec<(f32, [u32; NSLOT + 2])>>, path: Mutex<Vec<(f64, RowView)>> }
impl Show {
    /// Takes what came in since the last time, and the leaders from number `from` on.
    pub fn take(&self, from: usize) -> (Vec<(f32, [u32; NSLOT + 2])>, Vec<(f64, RowView)>) {
        self.until.store(clock() + 1500, Relaxed);
        self.room.store(700, Relaxed);
        (std::mem::take(&mut *self.dots.lock().unwrap()), self.path.lock().unwrap().iter().skip(from).cloned().collect())
    }
}
/// Milliseconds since this was first asked.
fn clock() -> u64 { static T: std::sync::OnceLock<Instant> = std::sync::OnceLock::new(); T.get_or_init(Instant::now).elapsed().as_millis() as u64 }
fn small(s: &[u8]) -> u32 { s.iter().fold(0x811c_9dc5, |h, b| (h ^ *b as u32).wrapping_mul(0x0100_0193)) }
/// One number for every choice of a character.
pub fn keys(gear: &[Gear], tal: &str, apl: &str) -> [u32; NSLOT + 2] {
    let mut k = [0; NSLOT + 2];
    for (k, g) in k.iter_mut().zip(gear) { *k = g.id.wrapping_mul(31).wrapping_add(g.ench).wrapping_mul(65_599).wrapping_add(g.sfx) }
    k[NSLOT] = small(tal.as_bytes()); k[NSLOT + 1] = small(apl.as_bytes());
    k
}
#[derive(Clone, Default, Serialize)]
pub struct View {
    pub phase: String, pub total: u64, pub alive: u64, pub round: u32, pub done: bool, pub error: String, pub seconds: f64, pub fights: u64, pub built: u64,
    /// 0..1 within the phase
    pub progress: f64,
    pub rows: Vec<RowView>, pub base: Option<RowView>,
    /// which rules the base setup does not keep itself
    pub missing: Vec<String>,
    /// a second DPS for the base and every row, where there is one (`simple.rs`)
    pub also: Vec<f64>,
}
#[derive(Clone, Serialize)]
pub struct RowView { pub gear: Vec<Gear>, pub talents: String, pub apl: String, pub dps: f64, pub se: f64, /// to the base setup and to the top row, with their paired errors
    pub vs_base: f64, pub vs_base_se: f64, pub vs_top: f64, pub vs_top_se: f64, pub fights: u64 }

/// Results in eight groups of batches; the spread of paired group differences gives the error of a comparison.
const G: usize = 8;
#[derive(Clone, Copy, Default, Debug)]
pub struct Acc { sum: [f64; G], n: u32, /// taken off for what the character is short of (`must.rs`)
    pub short: f64 }
impl Acc {
    pub fn mean(&self) -> f64 { self.dps() - self.short }
    fn dps(&self) -> f64 { self.sum.iter().sum::<f64>() / self.n.max(1) as f64 }
    fn groups(&self) -> usize { (self.n as usize).min(G) }
    /// Paired difference to another accumulator over the same batches: mean and variance of the mean.
    pub fn diff(&self, o: &Acc) -> (f64, f64) {
        let g = self.groups();
        if g < 2 { return (self.mean() - o.mean(), 1e3) }
        let per = self.n as f64 / g as f64;
        let d: Vec<f64> = (0..g).map(|k| (self.sum[k] - o.sum[k]) / per).collect();
        let m = d.iter().sum::<f64>() / g as f64;
        (m - self.short + o.short, d.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (g - 1) as f64 / g as f64)
    }
    fn se(&self) -> f64 { self.diff(&Acc { sum: [0.0; G], n: self.n, short: 0.0 }).1.sqrt() }
}
#[derive(Clone, Debug)]
pub struct Row { pub p: Point, pub a: Acc }

/// batches of the first look
const FIRST: u32 = 4;
#[cfg(target_family = "wasm")]
const AHEAD: usize = 40;
#[cfg(target_family = "wasm")]
type Asked = (Vec<(u32, u32, u32)>, usize, usize);
/// A piece of a search, worked on by another copy of the program: for every point the number of batches it played and
/// their sums. No batches: it cannot be simulated. One instead of four: hopeless already.
#[cfg(target_family = "wasm")]
pub fn piece(what: &str) -> Result<Vec<f64>, String> {
    #[derive(Deserialize)] struct Q { base: Setup, seed: u64, from: u32, to: u32, best: Option<f64>, must: Option<crate::must::Must>, price: Option<f64>, texts: Vec<String>, points: Vec<Asked> }
    let q: Q = serde_json::from_str(what).map_err(|e| e.to_string())?;
    let job = Job::default();
    let rules = q.must.clone().map(|m| { let r = Rules::new(m, Setup::default()); r.set_price(q.price.unwrap_or(1.0)); r });
    let s = Search { base: &q.base, job: &job, seed: q.seed, keep: 0, goal: 0.0, t0: Instant::now(), rules: rules.as_ref() };
    let texts: Vec<Arc<str>> = q.texts.iter().map(|t| t.as_str().into()).collect();
    let (mut setup, mut best, mut o) = (q.base.clone(), q.best, vec![]);
    for (g, t, a) in &q.points {
        let mut p = Point { gear: [Gear::default(); NSLOT], tal: texts[*t].clone(), apl: texts[*a].clone() };
        for (x, g) in p.gear.iter_mut().zip(g) { *x = Gear { id: g.0, ench: g.1, sfx: g.2 } }
        let mut a = Acc::default();
        let ok = match best {
            None => s.eval(&mut setup, &p, &mut a, q.from, q.to),
            Some(b) => s.eval(&mut setup, &p, &mut a, 0, 1) && { best = Some(b.max(a.sum[0] - a.short)); a.sum[0] - a.short < b - 14.0 || s.eval(&mut setup, &p, &mut a, 1, q.to) },
        };
        o.push(if ok { (a.n - if best.is_none() { q.from } else { 0 }) as f64 } else { 0.0 }); o.extend(a.sum); o.push(a.short);
    }
    Ok(o)
}

pub struct Search<'a> { pub base: &'a Setup, pub job: &'a Job, pub seed: u64, pub keep: usize, /// error the final ranking aims for, DPS
    pub goal: f64, pub t0: Instant, /// what every result must have
    pub rules: Option<&'a Rules> }

impl<'a> Search<'a> {
    /// The character the search starts from.
    fn from(&self) -> &'a Setup { self.rules.map_or(self.base, |r| &r.from) }
    /// What a candidate has to come close to from the start: the base setup, unless it may not take part itself.
    fn bar(&self, b0: &Row) -> (f64, f64) { if self.rules.is_some() { (-1e9, -1e9) } else { (b0.a.mean(), b0.a.sum[0]) } }
    pub fn stopped(&self) -> bool { self.job.stop.load(Relaxed) }
    /// Runs batches `from..to` of a point; None if it cannot be simulated.
    fn eval(&self, s: &mut Setup, p: &Point, a: &mut Acc, from: u32, to: u32) -> bool {
        // whatever proposed it, a build nobody can learn is never simulated
        if talent_problem(&p.tal).is_some() { return false }
        p.put(s);
        let Ok(f) = Fighter::new(s) else { return false };
        a.short = self.rules.map_or(0.0, |r| r.short(&f.sheet));
        Ready::new(&f).batches(self.seed, from as u64, to as u64, |b, x| a.sum[b as usize % G] += x as f64);
        a.n = to;
        self.job.fights.fetch_add((to - from) as u64 * 16, Relaxed);
        true
    }
    pub fn view(&self, f: impl FnOnce(&mut View)) { let mut v = self.job.view.lock().unwrap(); f(&mut v); v.seconds = self.t0.elapsed().as_secs_f64(); v.fights = self.job.fights.load(Relaxed); v.built = self.job.built.load(Relaxed) }

    /// Ranks `total` candidates, best first. The base setup always takes part and is returned on its own as well.
    /// `last` is the batch count of the final round.
    pub async fn race(&self, total: u64, get: &(dyn Fn(u64) -> Option<Point> + Sync), keep: usize, last: u32) -> (Vec<Row>, Row) {
        let base = Point::of(self.base);
        let mut b0 = Row { p: base.clone(), a: Acc::default() };
        self.eval(&mut self.base.clone(), &base, &mut b0.a, 0, FIRST);
        // the base is what the results are compared to, whatever it is short of itself
        b0.a.short = 0.0;
        let kept = |i: u64| get(i).filter(|p| self.rules.map_or(true, |r| r.must.ok(p)));
        let mut rows = self.look(total, &kept, &b0).await;
        let mut n = FIRST;
        let mut round = 1;
        loop {
            crate::work::sort(&mut rows, |a, b| b.a.mean().total_cmp(&a.a.mean()));
            self.cut(&mut rows, keep);
            round += 1;
            self.publish(&rows, &b0, round);
            if n >= last || self.stopped() || rows.is_empty() { break }
            // settled early: everyone left is known to well within the goal
            if n >= 64 && rows.len() <= keep && self.settled(&rows, &b0, last) { break }
            let to = (n * 4).min(last);
            self.more(&mut rows, &mut b0, n, to, last).await;
            b0.a.short = 0.0;
            // stopped halfway: rows with different batch counts cannot be compared
            if self.stopped() { let m = rows.iter().map(|r| r.a.n).max().unwrap_or(0); let full = rows.iter().filter(|r| r.a.n == m).count(); if full >= keep.min(rows.len()) { rows.retain(|r| r.a.n == m) } else { rows.retain(|r| r.a.n < m || m == n) } }
            n = to;
        }
        rows.truncate(keep);
        (rows, b0)
    }
    /// The first round: everyone gets a short look. Streamed, and only candidates near the best so far are kept, so millions
    /// fit in memory.
    #[cfg(not(target_family = "wasm"))]
    async fn look(&self, total: u64, get: &(dyn Fn(u64) -> Option<Point> + Sync), b0: &Row) -> Vec<Row> {
        use rayon::prelude::*;
        let (best, best1) = self.bar(b0);
        let (best, best1) = (AtomicU64::new(best.to_bits()), AtomicU64::new(best1.to_bits()));
        let slack = 14.0; // DPS; well over the paired error of 64 fights
        let seen = AtomicU64::new(0);
        let chunk = 64u64;
        (0..total.div_ceil(chunk)).into_par_iter().fold(|| (self.base.clone(), Vec::<Row>::new()), |(mut s, mut v), c| {
            if self.stopped() { return (s, v) }
            let watched = clock() < self.job.show.until.load(Relaxed);
            let mut dots = vec![];
            // every few candidates one is shown, against the character the search started from
            let mut show = |i: u64, p: &Point, d: f64| if watched && i % 5 == 0 && self.job.show.room.load(Relaxed) > 0 { self.job.show.room.fetch_sub(1, Relaxed); dots.push((d as f32, keys(&p.gear, &p.tal, &p.apl))) };
            for i in c * chunk..((c + 1) * chunk).min(total) {
                let Some(p) = get(i) else { continue };
                let mut a = Acc::default();
                // sixteen fights already tell who is hopeless
                if total >= 2000 {
                    if !self.eval(&mut s, &p, &mut a, 0, 1) { continue }
                    let m = a.mean();
                    let b = f64::from_bits(best1.load(Relaxed));
                    if m > b { raise(&best1, m) }
                    if m < b - slack { show(i, &p, m - b0.a.sum[0]); self.job.built.fetch_add(1, Relaxed); continue }
                    if !self.eval(&mut s, &p, &mut a, 1, FIRST) { continue }
                } else if !self.eval(&mut s, &p, &mut a, 0, FIRST) { continue }
                self.job.built.fetch_add(1, Relaxed);
                let m = a.mean();
                show(i, &p, m - b0.a.mean());
                raise(&best, m);
                if total < 20_000 || m > f64::from_bits(best.load(Relaxed)) - slack { v.push(Row { p, a }) }
            }
            if !dots.is_empty() { self.job.show.dots.lock().unwrap().append(&mut dots) }
            if total >= 20_000 && v.len() > 4096 { let b = f64::from_bits(best.load(Relaxed)); v.retain(|r| r.a.mean() > b - slack) }
            let n = seen.fetch_add(chunk, Relaxed) + chunk;
            if n % 1024 == 0 || total < 1024 { self.view(|w| w.progress = (n as f64 / total as f64).min(1.0) * 0.7) }
            (s, v)
        }).map(|x| x.1).reduce(Vec::new, |mut a, mut b| { if a.len() < b.len() { std::mem::swap(&mut a, &mut b) } a.append(&mut b); a })
    }
    /// Takes the rows, and the base setup, from batch `n` to batch `to`.
    #[cfg(not(target_family = "wasm"))]
    async fn more(&self, rows: &mut [Row], b0: &mut Row, n: u32, to: u32, last: u32) {
        use rayon::prelude::*;
        let k = AtomicU64::new(0);
        let all = rows.len() as f64;
        rows.par_iter_mut().for_each_init(|| self.base.clone(), |s, r| if !self.stopped() { let from = r.a.n; self.eval(s, &r.p, &mut r.a, from, to); let q = k.fetch_add(1, Relaxed); if q % 64 == 0 { self.view(|w| w.progress = 0.7 + 0.3 * (n as f64 + (to - n) as f64 * q as f64 / all) / last as f64) } });
        let p = b0.p.clone();
        self.eval(&mut self.base.clone(), &p, &mut b0.a, n, to);
    }
    /// The same two rounds with the work sent out as messages, a few pieces ahead of the answers.
    #[cfg(target_family = "wasm")]
    async fn look(&self, total: u64, get: &(dyn Fn(u64) -> Option<Point> + Sync), b0: &Row) -> Vec<Row> {
        let slack = 14.0;
        let (mut best, mut best1) = self.bar(b0);
        let (mut rows, mut out, mut i): (Vec<Row>, std::collections::VecDeque<(Vec<(u64, Point)>, crate::work::Reply)>, u64) = (vec![], Default::default(), 0);
        let quick = total >= 2000;
        loop {
            while i < total && out.len() < AHEAD && !self.stopped() {
                let mut v = vec![];
                while i < total && v.len() < 48 { if let Some(p) = get(i) { v.push((i, p)) } i += 1 }
                if !v.is_empty() { let m = self.ask(v.iter().map(|x| &x.1), 0, FIRST, if quick { best1 } else { f64::NAN }); out.push_back((v, m)) }
            }
            let Some((v, m)) = out.pop_front() else { break };
            let got = m.await;
            let watched = clock() < self.job.show.until.load(Relaxed);
            for ((i, p), x) in v.into_iter().zip(got.chunks(2 + G)) {
                let mut a = Acc { sum: [0.0; G], n: x[0] as u32, short: x[1 + G] };
                a.sum.copy_from_slice(&x[1..1 + G]);
                if a.n == 0 { continue }
                self.job.fights.fetch_add(a.n as u64 * 16, Relaxed);
                self.job.built.fetch_add(1, Relaxed);
                best1 = best1.max(a.sum[0] - a.short);
                let d = if a.n < FIRST { a.sum[0] - a.short - b0.a.sum[0] } else { a.mean() - b0.a.mean() };
                if watched && i % 5 == 0 && self.job.show.room.load(Relaxed) > 0 { self.job.show.room.fetch_sub(1, Relaxed); self.job.show.dots.lock().unwrap().push((d as f32, keys(&p.gear, &p.tal, &p.apl))) }
                if a.n < FIRST { continue }
                best = best.max(a.mean());
                if total < 20_000 || a.mean() > best - slack { rows.push(Row { p, a }) }
            }
            if total >= 20_000 && rows.len() > 65_536 { rows.retain(|r| r.a.mean() > best - slack) }
            self.view(|w| w.progress = (i as f64 / total as f64).min(1.0) * 0.7);
        }
        rows
    }
    #[cfg(target_family = "wasm")]
    async fn more(&self, rows: &mut [Row], b0: &mut Row, n: u32, to: u32, last: u32) {
        // pieces of about 3000 fights: several rows, or a part of one
        let step = (to - n).min(192);
        let per = (192 / (to - n)).max(1) as usize;
        let mut todo = vec![];
        for from in (n..to).step_by(step as usize) { for k in (0..=rows.len()).step_by(per) { todo.push((k, (k + per).min(rows.len() + 1), from, (from + step).min(to))) } }
        let all = todo.len() as f64;
        let (mut out, mut sum, mut next) = (std::collections::VecDeque::new(), vec![[0.0; G]; rows.len() + 1], 0);
        loop {
            while next < todo.len() && out.len() < AHEAD && !self.stopped() { let (a, b, from, till) = todo[next]; next += 1; out.push_back((a, till - from, self.ask((a..b).map(|k| rows.get(k).map_or(&b0.p, |r| &r.p)), from, till, f64::NAN))) }
            let Some((a, fights, m)) = out.pop_front() else { break };
            for (k, x) in m.await.chunks(2 + G).enumerate() { for g in 0..G { sum[a + k][g] += x[1 + g] } self.job.fights.fetch_add(fights as u64 * 16, Relaxed); }
            self.view(|w| w.progress = 0.7 + 0.3 * (n as f64 + (to - n) as f64 * next as f64 / all) / last as f64);
        }
        // stopped halfway: nobody has the new fights
        if next < todo.len() { return }
        for (r, s) in rows.iter_mut().chain(std::iter::once(b0)).zip(&sum) { for g in 0..G { r.a.sum[g] += s[g] } r.a.n = to }
    }
    #[cfg(target_family = "wasm")]
    fn ask<'b>(&self, p: impl Iterator<Item = &'b Point>, from: u32, to: u32, best1: f64) -> crate::work::Reply {
        // texts are long and mostly the same: each one is sent once
        let mut texts: Vec<Arc<str>> = vec![];
        let mut text = |t: &Arc<str>| texts.iter().position(|x| x == t).unwrap_or_else(|| { texts.push(t.clone()); texts.len() - 1 });
        let p: Vec<Asked> = p.map(|p| (p.gear.iter().map(|g| (g.id, g.ench, g.sfx)).collect(), text(&p.tal), text(&p.apl))).collect();
        let t: Vec<&str> = texts.iter().map(|t| &**t).collect();
        crate::work::send(&serde_json::json!({"base": self.base, "seed": self.seed, "from": from, "to": to, "best": if best1.is_nan() { None } else { Some(best1) }, "must": self.rules.map(|r| &r.must), "price": self.rules.map(|r| r.price()), "texts": t, "points": p}).to_string())
    }
    /// Is more precision pointless? Yes once neighbours at the top are either told apart or within the goal of each other.
    fn settled(&self, rows: &[Row], b0: &Row, last: u32) -> bool {
        if last < 1024 { return self.noise(rows).sqrt() < self.goal }
        rows.windows(2).take(10).all(|w| { let (d, v) = w[0].a.diff(&w[1].a); d > 3.5 * v.sqrt() || v.sqrt() < self.goal })
            && self.noise(rows).sqrt() < 3.0 * self.goal && rows[0].a.diff(&b0.a).1.sqrt() < 3.0 * self.goal
    }
    /// Pooled variance of a paired difference to the leader, over the rows closest to it.
    fn noise(&self, rows: &[Row]) -> f64 {
        let v: Vec<f64> = rows.iter().skip(1).take(64).map(|r| r.a.diff(&rows[0].a).1).collect();
        if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 }
    }
    /// Drops everyone who is behind the leader by more than luck explains; the first `keep` always stay.
    fn cut(&self, rows: &mut Vec<Row>, keep: usize) {
        if rows.len() <= keep { return }
        let pool = self.noise(rows);
        let lead = rows[0].a;
        let tail = rows.split_off(keep);
        let k = rows[keep - 1].a.mean();
        rows.extend(tail.into_iter().filter(|r| { let (d, v) = r.a.diff(&lead); let w = 3.5 * v.max(pool).sqrt(); -d < w && k - r.a.mean() < w }));
    }
    fn publish(&self, rows: &[Row], base: &Row, round: u32) {
        if self.job.quiet.load(Relaxed) { return }
        let v = if self.rules.is_some() { let ok: Vec<Row> = rows.iter().filter(|r| r.a.short == 0.0).cloned().collect(); views(&ok, base, self.keep) } else { views(rows, base, self.keep) };
        if let Some(r) = v.first() {
            let mut p = self.job.show.path.lock().unwrap();
            if p.last().map_or(true, |(_, l)| r.vs_base > l.vs_base + 0.05 && (r.gear != l.gear || r.talents != l.talents || r.apl != l.apl)) { p.push((self.t0.elapsed().as_secs_f64(), r.clone())) }
        }
        self.view(|w| { w.alive = rows.len() as u64; w.round = round; if !v.is_empty() { w.rows = v } w.base = views(&[base.clone()], base, 1).pop() }) }

    /// The cheapest ways to fit each of these builds to the rules, `n` for each, best first within each.
    pub async fn fit(&self, builds: &[String], n: usize) -> Result<Vec<String>, String> {
        let Some(r) = self.rules else { return Ok(builds.to_vec()) };
        let mut o: Vec<String> = vec![];
        for b in builds {
            let v = r.must.builds(b)?;
            if v.len() <= n { for x in v { if !o.contains(&x) { o.push(x) } } continue }
            let p: Vec<Point> = v.iter().map(|t| Point { tal: t.as_str().into(), ..Point::of(&r.from) }).collect();
            for x in self.race(p.len() as u64, &|i| Some(p[i as usize].clone()), n, 64).await.0 { let t = x.p.tal.to_string(); if !o.contains(&t) { o.push(t) } }
        }
        Ok(o)
    }
    /// Every combination.
    pub async fn all(&self, sp: &Space, last: u32) -> Result<(Vec<Row>, Row), String> {
        let d = sp.dims(self.from());
        let total = d.iter().try_fold(1u64, |a, x| a.checked_mul(x.len() as u64)).filter(|n| *n <= 1u64 << 40).ok_or("too many combinations")?;
        self.view(|v| { v.phase = "every combination".into(); v.total = total });
        let base = Point::of(self.from());
        Ok(self.race(total, &|i| combine(&base, &d, i), self.keep, last).await)
    }

    /// Climbs from several starting points, then races the combinations of whatever came close to the winner.
    ///
    /// A climb moves one step at a time, and between a Shred cat and a Claw cat lies a valley: talents, rotation and
    /// idol all have to change before it pays. So each kind of cat gets a climb of its own.
    pub async fn best(&self, sp: &Space, last: u32) -> Result<(Vec<Row>, Row), String> {
        let base = Point::of(self.from());
        let uniq = |v: Vec<Arc<str>>| { let mut o: Vec<Arc<str>> = vec![]; for x in v { if !o.contains(&x) { o.push(x) } } o };
        let preset = crate::presets::TALENTS.iter().filter(|_| sp.free_talents).map(|t| Arc::from(t.1));
        let learn = |t: &Arc<str>| self.rules.map_or(true, |r| r.must.talents_ok(t));
        let tals: Vec<Arc<str>> = uniq(std::iter::once(base.tal.clone()).chain(sp.talents.iter().map(|t| t.as_str().into())).chain(preset).collect()).into_iter().filter(learn).collect();
        let apls = uniq(std::iter::once(base.apl.clone()).chain(sp.apls.iter().map(|t| t.as_str().into())).collect());
        let mut loss: Loss = HashMap::new();
        // every kind of cat in the gear of `p`, best first; `each` keeps one per build and one per rotation
        let kinds = async |p: &Point| -> Vec<Row> {
            let v: Vec<Point> = tals.iter().flat_map(|t| apls.iter().map(move |a| (t, a))).map(|(t, a)| Point { gear: class::arm(p.gear, t, sp), tal: t.clone(), apl: a.clone() }).collect();
            self.race(v.len() as u64, &|i| Some(v[i as usize].clone()), v.len(), 64).await.0
        };
        self.view(|w| w.phase = "first look at every build and rotation".into());
        let mut first = kinds(&base).await;
        // wowsims' own sets as well, with what is worn wherever one of their items is not allowed
        let mut from = vec![];
        if let Some(own) = first.first() { from.push(own.p.clone()) }
        for v in crate::presets::SETS {
            let mut p = base.clone();
            for (k, &(id, ench)) in v.iter().enumerate() { if let Some(g) = sp.slots[k].iter().filter(|g| g.id == id).max_by_key(|g| g.ench == ench) { p.gear[k] = *g } }
            if p.gear != base.gear && p.wearable() { first.extend(kinds(&p.canon()).await) }
        }
        first.sort_by(|a, b| b.a.mean().total_cmp(&a.a.mean()));
        if let Some(r) = first.first() { from.retain(|p| *p != r.p); from.insert(0, r.p.clone()) }
        let Some(top) = first.first() else { return Ok((vec![], Row { p: base, a: Acc::default() })) };
        let mut done: Vec<Point> = vec![]; // where the climbs ended, and the best of what they passed
        let mut lead = self.climb(sp, from, &mut loss, &mut done, false, 128).await.unwrap_or(top.p.clone());
        if !self.stopped() && (tals.len() > 1 || apls.len() > 1) {
            // the other kinds start from the gear just found: most of it suits any cat
            let row = kinds(&lead).await;
            let mut starts: Vec<Point> = vec![];
            for t in &tals { if let Some(r) = row.iter().find(|r| r.p.tal == *t) { starts.push(r.p.clone()) } }
            // changing the rotation is one step, so rotations need a start of their own only when their numbers move too
            if sp.free_numbers { for r in row.iter().filter(|r| r.p.tal == row[0].p.tal).take(3) { if !starts.contains(&r.p) { starts.push(r.p.clone()) } } }
            let best = row.first().map_or(0.0, |r| r.a.mean());
            starts.retain(|p| *p != lead && row.iter().find(|r| r.p == *p).map_or(false, |r| r.a.mean() > 0.9 * best));
            let n = starts.len();
            for (k, p) in starts.into_iter().enumerate() {
                if self.stopped() { break }
                self.view(|w| { w.phase = format!("climbing from start {} of {}", k + 2, n + 1); w.progress = 0.0 });
                let mut l: Loss = HashMap::new();
                self.climb(sp, vec![p], &mut l, &mut done, false, 48).await;
            }
            // every rotation as written, on the winners of the climbs
            let mut v = done.clone();
            let ends = self.race(v.len() as u64, &|i| Some(v[i as usize].clone()), 6, 256).await.0;
            for r in &ends { for a in &apls { let p = Point { apl: a.clone(), ..r.p.clone() }; if !v.contains(&p) { v.push(p) } } }
            let ends = self.race(v.len() as u64, &|i| Some(v[i as usize].clone()), 24, 512).await.0;
            if let Some(r) = ends.first() { if r.p != lead { loss.clear(); lead = r.p.clone() } }
            done = ends.into_iter().map(|r| r.p).collect();
        }
        // A set pays only with several pieces at once, and often only after the rest has moved to suit it. So every set, and
        // every two sets, are put on whole, and the best of them get climbs of their own.
        let mut tried: Vec<Point> = vec![];
        for turn in 0..3 {
            if self.stopped() { break }
            self.view(|w| w.phase = "whole sets".into());
            // what every single change costs this very character
            let mut set: HashSet<Point> = HashSet::from([lead.clone()]);
            sp.around(&lead, &loss, &mut set, false);
            let v: Vec<Point> = set.into_iter().filter(|p| p.wearable()).collect();
            loss.clear();
            learn_loss(&self.race(v.len() as u64, &|i| Some(v[i as usize].clone()), 3000, 16).await.0, Some(&lead), &mut loss);
            let mut set: HashSet<Point> = HashSet::new();
            sp.set_moves(&lead, &loss, &mut set);
            let ok = |p: &Point| p.wearable() && learn(&p.tal);
            let v: Vec<Point> = std::iter::once(lead.clone()).chain(set.into_iter().filter(ok)).collect();
            if v.len() < 2 { break }
            let one = self.race(v.len() as u64, &|i| Some(v[i as usize].clone()), 24, 64).await.0;
            let mut set: HashSet<Point> = one.iter().map(|r| r.p.clone()).collect();
            for r in one.iter().filter(|r| r.p != lead).take(12) { sp.set_moves(&r.p, &loss, &mut set) }
            let v: Vec<Point> = std::iter::once(lead.clone()).chain(set.into_iter().filter(ok)).collect();
            let rows = self.race(v.len() as u64, &|i| Some(v[i as usize].clone()), 24, 128).await.0;
            let top = rows.first().map_or(0.0, |r| r.a.dps());
            let starts: Vec<Point> = rows.iter().filter(|r| r.p != lead && !tried.contains(&r.p) && r.a.dps() > 0.96 * top).take(if turn == 0 { 3 } else { 1 }).map(|r| r.p.clone()).collect();
            if starts.is_empty() { break }
            // what is far behind now does not come back because of a set: these climbs are short
            let mut few = sp.clone();
            for k in 0..NSLOT { few.slots[k].retain(|g| *g == lead.gear[k] || loss.get(&(k, *g)).is_some_and(|l| *l < 18.0)) }
            for (k, p) in starts.iter().enumerate() {
                if self.stopped() { break }
                self.view(|w| { w.phase = format!("climbing from set {} of {}", k + 1, starts.len()); w.progress = 0.0 });
                tried.push(p.clone());
                let mut l: Loss = HashMap::new();
                self.climb(&few, vec![p.clone()], &mut l, &mut done, false, 32).await;
            }
            if !done.contains(&lead) { done.push(lead.clone()) }
            let ends = self.race(done.len() as u64, &|i| Some(done[i as usize].clone()), 24, 512).await.0;
            let Some(r) = ends.first() else { break };
            let same = r.p == lead;
            lead = r.p.clone();
            done = ends.into_iter().map(|r| r.p).collect();
            if same { break }
        }
        let mut list: Vec<Row> = vec![];
        // a minimum of some stat is a price first and a hard line in the last rounds
        let line = self.rules.filter(|r| !r.must.stats.is_empty());
        let mut hard = line.is_none();
        for round in 0..if hard { 3 } else { 6 } {
            if self.stopped() { break }
            if !hard && round == 3 { hard = true; line.unwrap().set_price(1000.0) }
            if let Some(p) = self.climb(sp, std::iter::once(lead.clone()).chain(done.iter().take(3).cloned()).collect(), &mut loss, &mut done, true, 128).await { lead = p }
            if self.stopped() { break }
            // everything within reach of the winner, in every combination
            let mut near = Space::default();
            let mut close: Vec<(f64, usize, Gear)> = loss.iter().map(|(k, l)| (*l, k.0, k.1)).filter(|x| x.0 < if line.is_some() { 15.0 } else { 6.0 }).collect();
            close.sort_by(|a, b| a.0.total_cmp(&b.0));
            for k in 0..NSLOT { near.slots[k].push(lead.gear[k]) }
            for (_, k, g) in close {
                near.slots[k].push(g);
                let n: u64 = near.dims(self.from()).iter().fold(1u64, |a, d| a.saturating_mul(d.len() as u64));
                if n > if line.is_some() { 20_000 } else { 5_000 } { near.slots[k].pop(); break }
            }
            let d = near.dims(self.from());
            let total = d.iter().map(|x| x.len() as u64).product();
            self.trace(&format!("product {total}"));
            self.view(|w| { w.phase = "combinations of the closest options".into(); w.total = total });
            let rows = self.race(total, &|i| combine(&lead, &d, i), self.keep, 256).await.0;
            let Some(r) = rows.first() else { break };
            let same = r.p == lead;
            lead = r.p.clone();
            list = rows;
            if same { if hard { break } hard = true; line.unwrap().set_price(1000.0) }
        }
        self.view(|w| w.phase = "settling the ranking".into());
        let mut v: Vec<Point> = list.into_iter().map(|r| r.p).collect();
        for p in std::iter::once(lead).chain(done) { if !v.contains(&p) { v.push(p) } }
        // when stopped, a short ranking of what was found so far still has to be made
        if self.stopped() { let j = Job::default(); let s = Search { base: self.base, job: &j, seed: self.seed, keep: self.keep, goal: self.goal, t0: self.t0, rules: self.rules }; return Ok(s.race(v.len() as u64, &|i| Some(v[i as usize].clone()), self.keep, 64).await) }
        let (rows, base) = self.race(v.len() as u64, &|i| Some(v[i as usize].clone()), self.keep, last).await;
        Ok((distinct(rows, &base.p.tal), base))
    }
    /// Compares the items somebody picked: a climb finds the enchants (and talents) that suit them, then every combination of
    /// the items is ranked with those, so that none of them is missing from the list.
    pub async fn picked(&self, sp: &Space, last: u32) -> Result<(Vec<Row>, Row), String> {
        let (rows, base) = self.best(sp, last).await?;
        let Some(lead) = rows.first().map(|r| r.p.clone()) else { return Ok((rows, base)) };
        if self.stopped() { return Ok((rows, base)) }
        let mut all = Space::default();
        for k in 0..NSLOT {
            let v = if sp.slots[k].is_empty() { vec![lead.gear[k]] } else { sp.slots[k].clone() };
            for g in &v {
                // the enchant of the winner, or where it does not fit this weapon, all that do
                if g.ench == lead.gear[k].ench || !v.iter().any(|x| x.id == g.id && x.sfx == g.sfx && x.ench == lead.gear[k].ench) { all.slots[k].push(*g) }
            }
        }
        all.talents = vec![lead.tal.to_string()]; all.apls = if sp.apls.is_empty() { vec![lead.apl.to_string()] } else { sp.apls.clone() };
        let d = all.dims(self.from());
        let n = d.iter().fold(1u64, |a, d| a.saturating_mul(d.len() as u64));
        if n > 2_000_000 { return Ok((rows, base)) }
        self.view(|w| { w.phase = "every combination of your items".into(); w.total = n });
        let more = self.race(n, &|i| combine(&lead, &d, i), self.keep.max(400), 256).await.0;
        // one row per set of items: with the best enchants the climb saw for it, or the winner's
        type Key = ([(u32, u32); NSLOT], Arc<str>, Arc<str>);
        let key = |p: &Point| -> Key { (std::array::from_fn(|k| (p.gear[k].id, p.gear[k].sfx)), p.tal.clone(), p.apl.clone()) };
        if more.iter().map(|r| key(&r.p)).collect::<HashSet<_>>().len() < 2 { return Ok((rows, base)) }
        let mut v: Vec<Point> = vec![];
        for from in [rows, more] { let mut seen: HashSet<Key> = HashSet::new(); for r in from { if seen.len() < self.keep && seen.insert(key(&r.p)) && !v.contains(&r.p) { v.push(r.p) } } }
        self.view(|w| w.phase = "settling the ranking".into());
        let (mut rows, base) = self.race(v.len() as u64, &|i| Some(v[i as usize].clone()), v.len(), last).await;
        let mut seen: HashSet<Key> = HashSet::new();
        rows.retain(|r| seen.insert(key(&r.p)));
        Ok((rows, base))
    }
    fn trace(&self, s: &str) { if std::env::var("FS_TRACE").is_ok() { eprintln!("{:.1}s {s}", self.t0.elapsed().as_secs_f64()) } }

    /// Tries every single change to the few best characters until none helps; returns the best and adds it and its
    /// neighbours to `done`. `loss` collects how much each option costs against the best character.
    async fn climb(&self, sp: &Space, mut beam: Vec<Point>, loss: &mut Loss, done: &mut Vec<Point>, thorough: bool, last: u32) -> Option<Point> {
        const BEAM: usize = 4;
        let mut found: Vec<Point> = vec![];
        // plain steps until they stop paying, then, in a thorough climb, one with pairs of changes in talents and rotation numbers
        let mut wide = false;
        for step in 0..60 {
            if self.stopped() { break }
            let mut set: HashSet<Point> = HashSet::new();
            for (k, p) in beam.iter().enumerate() {
                set.insert(p.clone());
                if k > 0 && (wide || step > 25) { break }
                sp.around(p, loss, &mut set, k == 0 && wide);
                if step % 4 == 0 || wide { sp.set_moves(p, loss, &mut set) }
            }
            let v: Vec<Point> = set.into_iter().filter(|p| p.wearable()).collect();
            self.trace(&format!("step {step} wide {wide} candidates {}", v.len()));
            self.view(|w| w.total = v.len() as u64);
            let rows = self.race(v.len() as u64, &|i| Some(v[i as usize].clone()), 600, 16).await.0;
            if rows.is_empty() { break }
            learn_loss(&rows, None, loss);
            // gains in different slots nearly add up, so also take the best change of every slot at once: the best, the two best, ...
            let p0 = &beam[0];
            let mut jump = p0.clone();
            let mut jumps = vec![];
            let mut used = [false; NSLOT + 2];
            for r in rows.iter().take_while(|r| r.p != *p0) {
                let d: Vec<usize> = (0..NSLOT).filter(|&k| r.p.gear[k] != p0.gear[k]).chain((r.p.tal != p0.tal).then_some(NSLOT)).chain((r.p.apl != p0.apl).then_some(NSLOT + 1)).collect();
                if d.is_empty() || d.iter().any(|&k| used[k]) || d.len() > 1 && !(d.len() == 2 && d[1] < NSLOT) { continue }
                for k in d { used[k] = true; if k < NSLOT { jump.gear[k] = r.p.gear[k] } else if k == NSLOT { jump.tal = r.p.tal.clone() } else { jump.apl = r.p.apl.clone() } }
                jumps.push(jump.clone().canon());
            }
            // settle the front with more fights
            let front: Vec<Point> = rows.iter().take(48).map(|r| r.p.clone()).chain(beam.iter().take(1).cloned()).chain(jumps.into_iter().filter(|p| p.wearable())).collect::<HashSet<_>>().into_iter().collect();
            let rows = self.race(front.len() as u64, &|i| Some(front[i as usize].clone()), 32, last).await.0;
            if rows.is_empty() { break }
            let old = rows.iter().find(|r| r.p == beam[0]).map_or(f64::MIN, |r| r.a.mean());
            let stuck = rows[0].p == beam[0] || rows[0].a.mean() - old < 0.05;
            found = rows.iter().take(8).map(|r| r.p.clone()).collect();
            beam = rows.iter().take(BEAM).map(|r| r.p.clone()).collect();
            if stuck { if wide || !thorough || !(sp.free_talents || sp.free_numbers) { break } wide = true } else { wide = false }
        }
        let r = found.first().cloned();
        for p in found { if !done.contains(&p) { done.push(p) } }
        r
    }
}
/// Builds that differ only in talents without any effect do the same damage to the last digit: one row for all of them, the
/// build in use or one that has a name, if there is such a one.
fn distinct(rows: Vec<Row>, own: &str) -> Vec<Row> {
    let known = |t: &str| if t == own { 2 } else { crate::presets::TALENTS.iter().any(|x| x.1 == t) as u8 };
    let mut o: Vec<Row> = vec![];
    for r in rows {
        match o.iter_mut().find(|k| k.a.sum == r.a.sum && k.a.short == r.a.short && k.p.gear == r.p.gear && k.p.apl == r.p.apl) {
            Some(k) => if known(&r.p.tal) > known(&k.p.tal) { *k = r },
            None => o.push(r),
        }
    }
    o
}
/// Notes how far every item is behind the best row, or behind `to`, from the rows that differ from it in one slot.
fn learn_loss(rows: &[Row], to: Option<&Point>, loss: &mut Loss) {
    let Some(a) = to.map_or(rows.first(), |p| rows.iter().find(|r| r.p == *p)) else { return };
    for r in rows { let diff: Vec<usize> = (0..NSLOT).filter(|&k| r.p.gear[k] != a.p.gear[k]).collect(); if diff.len() == 1 && r.p.tal == a.p.tal && r.p.apl == a.p.apl { loss.insert((diff[0], r.p.gear[diff[0]]), a.a.dps() - r.a.dps()); } }
}
/// (slot, item) -> DPS behind the best
type Loss = HashMap<(usize, Gear), f64>;

pub fn views(rows: &[Row], base: &Row, keep: usize) -> Vec<RowView> {
    rows.iter().take(keep).map(|r| {
        let (d, v) = r.a.diff(&base.a);
        let (t, w) = r.a.diff(&rows[0].a);
        let same = r.a.n == base.a.n;
        RowView { gear: r.p.gear.to_vec(), talents: r.p.tal.to_string(), apl: r.p.apl.to_string(), dps: r.a.mean(), se: r.a.se(), vs_base: if same { d } else { r.a.mean() - base.a.mean() }, vs_base_se: v.sqrt(), vs_top: t, vs_top_se: w.sqrt(), fights: r.a.n as u64 * 16 }
    }).collect()
}

// ------------------------------------------------------------------------------------------------- spaces
/// The options, slot by slot. An empty list means "what the base wears".
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Space {
    pub slots: [Vec<Gear>; NSLOT], pub talents: Vec<String>, pub apls: Vec<String>,
    /// the climb may also move talent points one or two at a time
    pub free_talents: bool,
    /// the climb may also change the `let name = number` lines of the rotation
    pub free_numbers: bool,
}
/// One way to fill one dimension.
#[derive(Clone)]
pub enum Pick { Gear(u8, Gear), Pair(u8, Gear, Gear), Tal(Arc<str>), Apl(Arc<str>) }
fn combine(base: &Point, d: &[Vec<Pick>], mut i: u64) -> Option<Point> {
    let mut p = base.clone();
    for x in d {
        match &x[(i % x.len() as u64) as usize] {
            Pick::Gear(k, g) => p.gear[*k as usize] = *g,
            Pick::Pair(k, a, b) => { p.gear[*k as usize] = *a; p.gear[*k as usize + 1] = *b }
            Pick::Tal(t) => p.tal = t.clone(), Pick::Apl(t) => p.apl = t.clone(),
        }
        i /= x.len() as u64;
    }
    if p.wearable() { Some(p.canon()) } else { None }
}
impl Space {
    /// The dimensions of the full product; pairs of rings and trinkets are listed once.
    pub fn dims(&self, base: &Setup) -> Vec<Vec<Pick>> {
        let b = Point::of(base);
        let list = |k: usize| -> Vec<Gear> { let mut v = self.slots[k].clone(); if v.is_empty() { v.push(b.gear[k]) } let mut s = HashSet::new(); v.retain(|x| s.insert(*x)); v };
        let mut o = vec![];
        for k in 0..NSLOT {
            match k {
                10 | 12 => {
                    let mut s = HashSet::new();
                    let mut v = vec![];
                    for x in list(k) { for y in list(k + 1) { let mut p = b.clone(); p.gear = [Gear::default(); NSLOT]; p.gear[k] = x; p.gear[k + 1] = y; if !p.wearable() { continue } let p = p.canon(); if s.insert((p.gear[k], p.gear[k + 1])) { v.push(Pick::Pair(k as u8, p.gear[k], p.gear[k + 1])) } } }
                    if v.is_empty() { v.push(Pick::Pair(k as u8, b.gear[k], b.gear[k + 1])) }
                    o.push(v);
                }
                14 => { // a two-hander goes with an empty off hand
                    let mut v = vec![];
                    let off = list(15);
                    let mut s = HashSet::new();
                    for x in list(14) {
                        let two = db().item(x.id).map_or(false, |i| i.hand.as_deref() == Some("2h"));
                        for y in &off { let y = if two { Gear::default() } else { *y }; if class::DUAL { let mut p = b.clone(); p.gear = [Gear::default(); NSLOT]; p.gear[14] = x; p.gear[15] = y; if !p.wearable() { continue } } if s.insert((x, y)) { v.push(Pick::Pair(14, x, y)) } }
                    }
                    if v.is_empty() { v.push(Pick::Pair(14, b.gear[14], b.gear[15])) }
                    o.push(v);
                }
                11 | 13 | 15 => {}
                _ => o.push(list(k).into_iter().map(|g| Pick::Gear(k as u8, g)).collect()),
            }
        }
        if !self.talents.is_empty() { o.push(self.talents.iter().map(|t| Pick::Tal(t.as_str().into())).collect()) }
        if !self.apls.is_empty() { o.push(self.apls.iter().map(|t| Pick::Apl(t.as_str().into())).collect()) }
        o.retain(|d| !d.is_empty());
        o
    }
    /// All characters one change away.
    fn around(&self, p: &Point, loss: &HashMap<(usize, Gear), f64>, out: &mut HashSet<Point>, wide: bool) {
        // the one-handers that came closest so far, to go with an off hand
        let mut one: Vec<(f64, Gear)> = loss.iter().filter(|(k, _)| k.0 == 14 && db().item(k.1.id).map_or(false, |x| x.hand.as_deref() != Some("2h"))).map(|(k, l)| (*l, k.1)).collect();
        one.sort_by(|a, b| a.0.total_cmp(&b.0));
        let one: Vec<Gear> = one.into_iter().take(4).map(|x| x.1).collect();
        for k in 0..NSLOT {
            for g in &self.slots[k] {
                if p.gear[k] == *g { continue }
                // item and enchant are separate changes, unless the enchant does not fit the new item
                if g.id != p.gear[k].id && g.ench != p.gear[k].ench && self.slots[k].iter().any(|x| x.id == g.id && x.ench == p.gear[k].ench) { continue }
                let mut q = p.clone();
                q.gear[k] = *g;
                let mh = q.gear[14].id; let two = |_: usize| db().item(mh).map_or(false, |x| x.hand.as_deref() == Some("2h"));
                if k == 14 && two(14) { q.gear[15] = Gear::default() }
                if k == 15 && g.id != 0 && two(14) {
                    // an off hand needs a one-hander with it
                    for m in &one { if !db().item(m.id).map_or(false, |x| x.hand.as_deref() == Some("2h")) { let mut r = q.clone(); r.gear[14] = *m; out.insert(r.canon()); } }
                    continue;
                }
                out.insert(q.canon());
            }
        }
        for t in &self.talents { if **t != *p.tal { out.insert(Point { tal: t.as_str().into(), ..p.clone() }); } }
        for t in &self.apls { if **t != *p.apl { out.insert(Point { apl: t.as_str().into(), ..p.clone() }); } }
        if self.free_talents { for t in talent_moves(&p.tal, wide) { out.insert(Point { tal: t.into(), ..p.clone() }); } }
        if self.free_numbers { for t in number_moves(&p.apl, wide) { out.insert(Point { apl: t.into(), ..p.clone() }); } }
    }
    /// For every set bonus: the cheapest pieces that reach it, all at once. For sets already worn: another piece in place of one.
    fn set_moves(&self, p: &Point, loss: &HashMap<(usize, Gear), f64>, out: &mut HashSet<Point>) {
        let d = db();
        for (name, bonuses) in &d.sets {
            let worn: Vec<usize> = (0..NSLOT).filter(|&k| d.item(p.gear[k].id).map_or(false, |i| i.set.as_deref() == Some(name))).collect();
            let mut add: Vec<(f64, usize, Gear)> = vec![];
            for k in 0..NSLOT {
                if worn.contains(&k) { continue }
                // with the enchant that is on now, if it fits: what is known about the others can be from another character
                let of = |same: bool| self.slots[k].iter().filter(|g| (!same || g.ench == p.gear[k].ench) && d.item(g.id).map_or(false, |i| i.set.as_deref() == Some(name))).map(|g| (loss.get(&(k, *g)).copied().unwrap_or(9.0), k, *g)).min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some(c) = of(true).or_else(|| of(false)) { add.push(c) }
            }
            add.sort_by(|a, b| a.0.total_cmp(&b.0));
            if worn.len() >= 2 { for &k in &worn {
                let of = |same: bool| self.slots[k].iter().filter(|g| (!same || g.ench == p.gear[k].ench) && d.item(g.id).map_or(false, |i| i.set.as_deref() != Some(name))).filter_map(|g| Some((*loss.get(&(k, *g))?, *g))).min_by(|a, b| a.0.total_cmp(&b.0));
                let Some((_, other)) = of(true).or_else(|| of(false)) else { continue };
                for (_, j, g) in &add { let mut q = p.clone(); q.gear[k] = other; q.gear[*j] = *g; out.insert(q.canon()); }
            } }
            for (need, _) in bonuses {
                let miss = (*need as usize).saturating_sub(worn.len());
                if miss < 2 || miss > add.len() { continue }
                let mut q = p.clone();
                for (_, k, g) in &add[..miss] { q.gear[*k] = *g; if *k == 14 && !class::DUAL { q.gear[15] = Gear::default() } }
                out.insert(q.canon());
            }
        }
    }
}

/// Items for the climb: everything within the filter that no other item beats in every stat.
#[derive(Clone, Deserialize)]
#[serde(default)]
pub struct Pool { pub max_ilvl: u32, pub min_ilvl: u32, pub phase: u32, pub quality: u32, pub ban: Vec<u32>, pub src: Vec<String>, pub enchants: bool, pub fixed: Vec<usize>, /// Stamina matters too
    pub also: u8, /// only what this side can get (1 Alliance, 2 Horde), and only without raids and PvP
    pub side: u32, pub early: bool }
impl Default for Pool { fn default() -> Pool { Pool { max_ilvl: 999, min_ilvl: 0, phase: 9, quality: 5, ban: vec![], src: vec![], enchants: true, fixed: vec![], also: 0, side: 0, early: false } } }
pub fn slot_name(k: usize) -> &'static str { match k { 10 | 11 => "finger", 12 | 13 => "trinket", 14 | 15 => "weapon", _ => SLOTS[k] } }
pub fn fits(i: &Item, k: usize) -> bool {
    let h = i.hand.as_deref();
    i.s == slot_name(k) && match k { 14 => h != Some("oh"), 15 if class::DUAL => matches!(h, Some("oh" | "1h")), 15 => h == Some("oh") && matches!(i.wt.as_deref(), Some("Held" | "Shield")), _ => true }
}
/// Slots that take no enchant.
pub fn plain(k: usize) -> bool { matches!(k, 10..=13 | 16) || k == 15 && !class::DUAL }
/// At least as much of everything, and more of something or first in line.
fn beats(a: &[f64; 20], b: &[f64; 20], first: bool) -> bool { a.iter().zip(b).all(|(q, w)| q >= w) && (first || a.iter().zip(b).any(|(q, w)| q > w)) }
fn vector(i: &Item, st: &crate::data::St, e: &crate::stats::Encounter, also: u8) -> [f64; 20] {
    let (mut s, mob) = (*st, e.mob_type);
    s.add(&crate::data::Spot { mob, kin: e.family, areas: e.areas }.stats(&i.at));
    for (m, x) in &i.vs { if *m == mob && *m != 0 { s.add(x) } }
    if !class::MANA { s.int = 0.0; s.spi = 0.0; s.mp5 = 0.0 }
    // what does nothing for damage counts if it is asked for
    let (r, want) = (s.resist(), |bit: u8, v: f64| if also >> bit & 1 == 1 { v } else { 0.0 });
    // rating and percent of the same thing are one stat; Strength is never worth less than the attack power it gives
    [s.str, s.agi, s.int, s.spi, s.ap + class::STR_AP * s.str + s.agi, s.hit + 10.0 * s.hitp, s.crit + 14.0 * s.critp, s.haste + 10.0 * s.hastep, s.exp + 10.0 * s.expp, s.arp, s.phys, s.mp5, s.wskill, i.dps, want(0, s.sta), want(1, r[0]), want(2, r[1]), want(3, r[2]), want(4, r[3]), want(5, r[4])]
}
impl Pool {
    pub fn space(&self, base: &Setup) -> Space {
        let d = db();
        let mut sp = Space::default();
        let b = Point::of(base);
        for k in 0..NSLOT {
            if self.fixed.contains(&k) { continue }
            let ok = |i: &Item| fits(i, k) && i.il <= self.max_ilvl && i.il >= self.min_ilvl && i.ph <= self.phase && i.q <= self.quality && !self.ban.contains(&i.id) && (self.side == 0 && !self.early || i.can_get(self.side, self.early)) && (self.src.is_empty() || self.src.iter().any(|s| i.src.contains(s.as_str())));
            // an item with random suffixes is one candidate per suffix
            let v: Vec<(&Item, [f64; 20], bool, u32)> = d.items.iter().filter(|i| ok(i)).flat_map(|i| {
                let special = !i.fx.is_empty() || class::DUAL && !i.skill.is_empty() || i.set.as_ref().map_or(false, |s| d.sets.get(s).map_or(false, |b| b.iter().any(|(_, b)| self.also > 1 || b.more())));
                let plain = vector(i, &i.st, &base.encounter, self.also);
                if i.sfx.is_empty() { vec![(i, plain, special, 0)] } else {
                    let mut w: Vec<_> = i.sfx.iter().map(|x| { let mut st = i.st; st.add(&x.2); (i, vector(i, &st, &base.encounter, self.also), false, x.0) }).collect();
                    // an effect works with any suffix: keep the plain ones that are best at something
                    if special { let all = w.clone(); w.retain(|a| !all.iter().any(|b| b.3 != a.3 && beats(&b.1, &a.1, b.3 < a.3))); for a in &mut w { a.2 = true } }
                    w
                }
            }).collect();
            // of two weapons, one with far less damage than the best and nothing special about it has no chance
            let least = if class::DUAL && (k == 14 || k == 15) { 0.75 * v.iter().map(|x| x.0.dps).fold(0.0, f64::max) } else { 0.0 };
            // beaten: another item has at least as much of everything (two of them for rings and trinkets, which come in pairs)
            let need = if matches!(k, 10..=13) || class::DUAL && k >= 14 && k < 16 { 2 } else { 1 };
            let kept: Vec<(&Item, u32)> = v.iter().enumerate().filter(|(a, (i, x, special, _))| {
                if (x.iter().all(|z| *z <= 0.0) || i.dps < least) && !special { return false }
                let two = i.hand.as_deref() == Some("2h");
                *special || v.iter().enumerate().filter(|(c, (j, y, _, _))| {
                    // a two-hander says nothing about a one-hander that leaves room for an off hand
                    c != a && !(k == 14 && !two && j.hand.as_deref() == Some("2h")) && (!class::DUAL || i.wt == j.wt && i.spd == j.spd) && beats(y, x, c < a)
                }).map(|x| x.1 .0.id).fold(vec![], |mut o: Vec<u32>, id| { if !o.contains(&id) || need == 1 { o.push(id) } o }).len() < need
            }).map(|x| (x.1 .0, x.1 .3)).collect();
            // enchants: the ones no other enchant beats, on every item
            let mut en: Vec<u32> = vec![b.gear[k].ench];
            if self.enchants { for e in self.enchants_for(k) { if !en.contains(&e) { en.push(e) } } }
            for (i, s) in &kept {
                let two = i.hand.as_deref() == Some("2h");
                let from = sp.slots[k].len();
                for &e in &en {
                    if plain(k) && e != 0 { continue }
                    if k == 14 && !two && d.enchant(e, "weapon").map_or(false, |x| x.two != 0) { continue }
                    sp.slots[k].push(Gear { id: i.id, ench: e, sfx: *s });
                }
                // the enchant in use is for two-handers only
                if sp.slots[k].len() == from { sp.slots[k].push(Gear { id: i.id, ench: ONE_HAND, sfx: *s }) }
            }
        }
        sp
    }
    /// The enchants of a slot that no other one beats in every stat.
    fn enchants_for(&self, k: usize) -> Vec<u32> {
        if plain(k) { return vec![] }
        let e: Vec<_> = db().enchants.iter().filter(|e| e.s == slot_name(k) && e.ph <= self.phase && !(class::DUAL && e.two != 0) && !e.n.starts_with("Off-Hand")).collect();
        let ev = |e: &crate::data::Enchant| { let i = Item { st: e.st, dps: e.wd, ..blank() }; vector(&i, &i.st, &Default::default(), self.also) };
        e.iter().enumerate().filter(|(a, x)| {
            let vx = ev(x);
            if !x.fx.is_empty() { return true }
            vx.iter().any(|z| *z > 0.0) && !e.iter().enumerate().any(|(c, y)| c != *a && (y.two == 0 || x.two != 0) && beats(&ev(y), &vx, c < *a))
        }).map(|x| x.1.id).collect()
    }
    /// Every item of a slot with each of those enchants, unless the slot was given several enchants to choose from.
    pub fn add_enchants(&self, sp: &mut Space, base: &Setup) {
        let (d, b) = (db(), Point::of(base));
        for k in 0..NSLOT {
            let have = if sp.slots[k].is_empty() { vec![b.gear[k]] } else { sp.slots[k].clone() };
            if have.iter().any(|g| have.iter().any(|h| h.id == g.id && h.sfx == g.sfx && h.ench != g.ench)) { continue }
            let en = self.enchants_for(k);
            if en.is_empty() { continue }
            let mut v = have.clone();
            for g in &have {
                if g.id == 0 { continue }
                if class::DUAL && k == 15 && d.item(g.id).map_or(true, |i| i.dps == 0.0) { continue }
                let two = d.item(g.id).map_or(false, |i| i.hand.as_deref() == Some("2h"));
                for &e in &en { let x = Gear { ench: e, ..*g }; if !(k == 14 && !two && d.enchant(e, "weapon").map_or(false, |x| x.two != 0)) && !v.contains(&x) { v.push(x) } }
            }
            sp.slots[k] = v;
        }
    }
}
/// Weapon - Agility, which fits every weapon.
pub const ONE_HAND: u32 = 2564;
fn blank() -> Item { serde_json::from_str(r#"{"id":0,"n":"","s":"","il":0,"q":0}"#).unwrap() }

// ------------------------------------------------------------------------------------------------- talents
#[derive(Clone, Deserialize)]
pub struct Tal { pub n: String, pub r: u32, pub m: u32, #[serde(default)] pub p: Option<usize> }
#[derive(Clone, Deserialize)]
pub struct Tree { pub t: Vec<Tal> }
pub fn trees() -> &'static Vec<Tree> { &crate::data::data().trees }
pub const POINTS: u32 = 51;
pub type Build = [[u8; 20]; 3];
/// Why a build cannot be learned, or None if it can.
fn problem(b: &Build) -> Option<String> {
    let mut all = 0;
    for (t, tr) in trees().iter().enumerate() {
        for (k, x) in tr.t.iter().enumerate() {
            let n = b[t][k] as u32;
            all += n;
            if n == 0 { continue }
            if n > x.m { return Some(format!("{} has {n} points, the most is {}", x.n, x.m)) }
            let above: u32 = tr.t.iter().zip(&b[t]).filter(|(y, _)| y.r < x.r).map(|(_, c)| *c as u32).sum();
            if above < 5 * x.r { return Some(format!("{} needs {} points in the rows above it, there are {above}", x.n, 5 * x.r)) }
            if let Some(p) = x.p { if (b[t][p] as u32) < tr.t[p].m { return Some(format!("{} needs {} at {} of {}", x.n, tr.t[p].n, tr.t[p].m, tr.t[p].m)) } }
        }
    }
    if all > POINTS { Some(format!("{all} points spent, there are only {POINTS}")) } else { None }
}
/// Can this build be learned?
pub fn legal(b: &Build) -> bool { problem(b).is_none() }
/// The same for a talent string, which can also be malformed.
pub fn talent_problem(s: &str) -> Option<String> {
    if s.is_empty() { return None }
    let p: Vec<&str> = s.split('-').collect();
    if p.len() > 3 { return Some("a talent string has three trees at most".into()) }
    for (t, x) in p.iter().enumerate() {
        if let Some(c) = x.chars().find(|c| !c.is_ascii_digit()) { return Some(format!("'{c}' does not belong in a talent string")) }
        if x.trim_end_matches('0').len() > TREES[t] { return Some(format!("tree {} has only {} talents", t + 1, TREES[t])) }
    }
    problem(&Talents::parse(s).0).map(|e| format!("this talent build cannot be learned: {e}"))
}
/// Why the gear cannot be worn, or None if it can.
pub fn gear_problem(s: &Setup) -> Option<String> {
    let d = db();
    for (k, g) in s.gear.iter().enumerate() {
        if g.id == 0 { continue }
        let Some(i) = d.item(g.id) else { return Some(format!("item {} is not in the database", g.id)) };
        if k >= NSLOT || !fits(i, k) { return Some(format!("{} does not go in the {} slot", i.n, SLOTS.get(k).unwrap_or(&"last"))) }
    }
    if Point::of(s).wearable() { None } else { Some("this gear cannot be worn together: a unique item twice, or an off hand next to a two-hander".into()) }
}
pub fn show(b: &Build) -> String {
    let v: Vec<String> = (0..3).map(|t| b[t][..TREES[t]].iter().map(|c| (b'0' + c) as char).collect::<String>().trim_end_matches('0').to_string()).collect();
    v.join("-").trim_end_matches('-').to_string()
}
/// Builds one or two moved points away (three when they leave a tree's upper rows), and any that spend a free point.
pub fn talent_moves(s: &str, wide: bool) -> Vec<String> {
    let b = Talents::parse(s).0;
    let used: u32 = b.iter().flatten().map(|x| *x as u32).sum();
    let mut o = vec![];
    let useful = |t: usize, k: usize| USEFUL[t].contains(&k);
    let all: Vec<(usize, usize, u32)> = trees().iter().enumerate().flat_map(|(t, tr)| tr.t.iter().enumerate().map(move |(k, x)| (t, k, x.m))).collect();
    for &(t, k, m) in &all {
        let have = b[t][k] as u32;
        if have >= m || !useful(t, k) { continue }
        if used < POINTS { let mut c = b; c[t][k] += 1; if legal(&c) { o.push(show(&c)) } }
        for &(u, j, _) in &all {
            if b[u][j] == 0 || (u, j) == (t, k) { continue }
            for n in 1..=(b[u][j] as u32).min(m - have).min(5) { let mut c = b; c[t][k] += n as u8; c[u][j] -= n as u8; if legal(&c) { o.push(show(&c)) } }
            // the target needs two points and each of two sources gives one
            if wide && m - have >= 2 { for &(v, i, _) in &all { if (v, i) <= (u, j) || b[v][i] == 0 || (v, i) == (t, k) { continue } let mut c = b; c[t][k] += 2; c[u][j] -= 1; c[v][i] -= 1; if legal(&c) { o.push(show(&c)) } } }
        }
    }
    o.sort(); o.dedup();
    o
}

// ------------------------------------------------------------------------------------------------- rotation numbers
/// The rotation with one of its `let name = number` lines nudged; `wide` adds every pair of nudges.
pub fn number_moves(src: &str, wide: bool) -> Vec<String> {
    let lines: Vec<&str> = src.lines().collect();
    // (line, its new text)
    let mut one: Vec<(usize, String)> = vec![];
    for (n, l) in lines.iter().enumerate() {
        let Some(d) = l.strip_prefix("let ") else { continue };
        let Some((name, rest)) = d.split_once('=') else { continue };
        let (num, note) = rest.split_once('#').map_or((rest, ""), |(a, b)| (a, b));
        let Ok(x) = num.trim().parse::<f64>() else { continue };
        let steps: &[f64] = if x >= 15.0 { &[-10.0, -5.0, -2.0, -1.0, 1.0, 2.0, 5.0, 10.0] } else { &[-2.0, -1.0, -0.5, 0.5, 1.0, 2.0] };
        for s in steps {
            let y = x + s;
            if y < 0.0 || name.trim().ends_with("cp") && (s.fract() != 0.0 || !(1.0..=5.0).contains(&y)) { continue }
            one.push((n, format!("let {}= {}{}", name, y, if note.is_empty() { String::new() } else { format!("   #{note}") })));
        }
    }
    let put = |e: &[&(usize, String)]| lines.iter().enumerate().map(|(n, l)| e.iter().find(|x| x.0 == n).map_or(*l, |x| x.1.as_str())).collect::<Vec<_>>().join("\n");
    let mut o: Vec<String> = one.iter().map(|a| put(&[a])).collect();
    if wide { for (i, a) in one.iter().enumerate() { for b in &one[i + 1..] { if a.0 != b.0 { o.push(put(&[a, b])) } } } }
    o
}
