//! Everything the page can ask for: JSON in, JSON out. Used by the local server and by the version for browsers.
use crate::data::{data, db, St};
use crate::engine::*;
use crate::must::{Must, Rules, STATS};
use crate::search::*;
use crate::stats::*;
use crate::presets;
use crate::work::{each, Instant};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};


pub struct Dist { pub mean: f64, pub sd: f64, pub lo: f64, pub hi: f64, pub bins: Vec<u32>, pub d: Detail, pub by: [f64; NA], pub seconds: f64 }
/// What a long simulation has so far, for whoever watches it: fights by DPS between `lo` and `hi`, their number, sum and sum
/// of squares, and how much of all the work is done.
struct Live { lo: f64, hi: f64, of: f64, done: f64, bins: Vec<u32>, n: u64, sum: f64, squares: f64 }
static LIVE: Mutex<Option<Live>> = Mutex::new(None);
/// Counts the simulations of a character: a long one gives up as soon as another is asked for.
static SIMS: AtomicU64 = AtomicU64::new(0);
fn stale(watched: Option<u64>) -> bool { watched.is_some_and(|me| SIMS.load(Relaxed) != me) }
/// The expected-damage engine is about three times as fast, so a fight of it is a third of the work.
const LIGHT: f64 = 0.33;
fn live(work: f64, fights: &[f32]) {
    let mut l = LIVE.lock().unwrap();
    let Some(l) = l.as_mut() else { return };
    l.done += work;
    l.n += fights.len() as u64;
    let k = l.bins.len() as f64;
    for x in fights { let x = *x as f64; l.sum += x; l.squares += x * x; let at = (x - l.lo) / (l.hi - l.lo) * k; if at >= 0.0 && at < k { l.bins[at as usize] += 1 } }
}
/// What a comparison of many options has so far, for whoever asked to watch it under the number `id`: the mean DPS of every
/// option in every group of fights, group by group, with the first option being the character as it is.
struct Grid { id: u64, fights: u64, about: Value, cells: Vec<f64> }
static GRIDS: Mutex<BTreeMap<&str, Grid>> = Mutex::new(BTreeMap::new());
/// Runs `f(option, group)` for all of them, the first group of everyone first. Returns them option by option.
fn compare(name: &'static str, show: Option<u64>, fights: u64, about: Value, options: usize, groups: usize, f: impl Fn(usize, u64) -> Option<f64> + Sync + Send) -> Vec<f64> {
    if let Some(id) = show { GRIDS.lock().unwrap().insert(name, Grid { id, fights, about, cells: vec![f64::NAN; options * groups] }); }
    let v = each((options * groups) as u64, |i| {
        let x = f(i as usize % options, i / options as u64);
        if let (Some(x), Some(id)) = (x, show) { if let Some(g) = GRIDS.lock().unwrap().get_mut(name).filter(|g| g.id == id) { g.cells[i as usize] = x } }
        x.unwrap_or(0.0)
    });
    (0..options * groups).map(|k| v[k % groups * options + k / groups]).collect()
}
fn pulse(b: &str) -> Value {
    if let Some(g) = GRIDS.lock().unwrap().get(b.trim_matches('"')) { return json!({"id": g.id, "fights": g.fights, "about": g.about, "cells": g.cells.iter().map(|x| (x * 1e4).round() / 1e4).collect::<Vec<_>>()}) }
    if b.len() > 2 { return json!({}) }
    LIVE.lock().unwrap().as_ref().map_or(json!({}), |l| json!({"done": l.done, "of": l.of, "bins": l.bins, "n": l.n, "sum": l.sum, "squares": l.squares}))
}
/// Fully rolled fights over all cores, with the breakdown and a histogram.
pub fn exact_all(r: &Ready, seed: u64, n: u64, watched: Option<u64>) -> Dist {
    let t0 = Instant::now();
    let part = 256u64;
    let (mut d, mut by, mut v) = (Detail::default(), [0.0; NA], Vec::with_capacity(n as usize));
    for (e, b, mut w) in each(n.div_ceil(part), |c| {
        if stale(watched) { return Default::default() }
        let mut d = Detail::default(); let mut by = [0.0; NA]; let mut v = Vec::with_capacity(part as usize);
        r.exact(seed, c * part, ((c + 1) * part).min(n), &mut d, &mut by, |x| v.push(x));
        if watched.is_some() { live(v.len() as f64, &v) }
        (d, by, v)
    }) { d.add(&e); for k in 0..NA { by[k] += b[k] } v.append(&mut w) }
    if v.is_empty() { v.push(0.0) } // another copy of the program has them all
    let m = v.iter().map(|x| *x as f64).sum::<f64>() / n as f64;
    let sd = (v.iter().map(|x| (*x as f64 - m).powi(2)).sum::<f64>() / n as f64).sqrt();
    v.sort_unstable_by(f32::total_cmp);
    let (lo, hi) = (v[0] as f64, v[v.len() - 1] as f64);
    let mut bins = vec![0u32; 48];
    for x in &v { bins[(((*x as f64 - lo) / (hi - lo).max(1e-9) * 48.0) as usize).min(47)] += 1 }
    Dist { mean: m, sd, lo, hi, bins, d, by, seconds: t0.elapsed().as_secs_f64() }
}
/// Expected-damage mean over all cores: (mean, standard error, fights per second).
pub fn mean_all(r: &Ready, seed: u64, batches: u64) -> (f64, f64, f64) { mean_of(r, seed, batches, None) }
fn mean_of(r: &Ready, seed: u64, batches: u64, watched: Option<u64>) -> (f64, f64, f64) {
    let t0 = Instant::now();
    let part = 32u64;
    let (s, q) = each(batches.div_ceil(part), |c| { if stale(watched) { return (0.0, 0.0) } let (mut s, mut q) = (0f64, 0f64); r.batches(seed, c * part, ((c + 1) * part).min(batches), |_, x| { s += x as f64; q += (x as f64).powi(2) }); if watched.is_some() { live(16.0 * LIGHT * (((c + 1) * part).min(batches) - c * part) as f64, &[]) } (s, q) }).into_iter().fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
    let n = batches as f64;
    let m = s / n;
    (m, ((q / n - m * m).max(0.0) / n).sqrt(), n * 16.0 / t0.elapsed().as_secs_f64())
}

/// A character for the page to simulate; one that could not exist is refused.
fn fighter(s: &Setup) -> Result<Fighter, String> {
    if let Some(e) = talent_problem(&s.talents).or_else(|| gear_problem(s)) { return Err(e) }
    Fighter::new(s)
}
fn sim(b: &str) -> Result<Value, String> {
    #[derive(Deserialize)] struct Q { setup: Setup, #[serde(default)] fights: u64, /// the range to show while it runs
        #[serde(default)] show: Option<(f64, f64)> }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    if q.show.is_none() { TURN.fetch_add(1, Relaxed); }
    let me = SIMS.fetch_add(1, Relaxed) + 1;
    let f = fighter(&q.setup)?;
    let r = Ready::new(&f);
    let n = if q.fights == 0 { 20_000 } else { q.fights.min(5_000_000) };
    let watched = q.show.map(|_| me);
    if let Some((lo, hi)) = q.show { *LIVE.lock().unwrap() = Some(Live { lo, hi: hi.max(lo + 1.0), of: n as f64 * (1.0 + LIGHT), done: 0.0, bins: vec![0; 80], n: 0, sum: 0.0, squares: 0.0 }) }
    let x = exact_all(&r, 2, n, watched);
    let (mean, se, speed) = mean_of(&r, 1, n / 16 + 1, watched);
    if stale(watched) { return Err("superseded".into()) }
    let nf = n as f64;
    let rows: Vec<Value> = (0..NA).filter(|&k| x.by[k] > 0.0 || x.d.casts[k] > 0).map(|k| json!({"name": ANAME[k], "dps": x.by[k] / nf, "casts": x.d.casts[k] as f64 / nf, "hits": x.d.hits[k] as f64 / nf, "crits": x.d.crits[k] as f64 / nf, "avoided": x.d.avoided[k] as f64 / nf, "glances": x.d.glances[k] as f64 / nf})).collect();
    let dur = f.dur;
    Ok(json!({"dps": mean, "se": se, "speed": speed, "exact": {"dps": x.mean, "sd": x.sd, "lo": x.lo, "hi": x.hi, "bins": x.bins, "seconds": x.seconds}, "fights": n, "rows": rows, "sheet": f.sheet,
        "info": {"shifts": x.d.shifts as f64 / nf, "omen": x.d.omens as f64 / nf, "innervates": x.d.innervates as f64 / nf, "ff": x.d.ffs as f64 / nf, "mana_end": x.d.mana_end / nf, "wasted_energy": x.d.energy_wasted / nf, "wasted_cp": x.d.cp_wasted as f64 / nf, "rip_up": x.d.rip_up / nf / dur, "rake_up": x.d.rake_up / nf / dur, "teas": x.d.teas as f64 / nf, "potions": x.d.potions as f64 / nf, "runes": x.d.runes as f64 / nf, "duration": dur},
        "buffs": f.buff_names.iter().zip(&x.d.buff_up).map(|(a, u)| json!({"name": a, "up": u / nf / dur})).collect::<Vec<_>>(),
        "procs": f.proc_names.iter().zip(&x.d.proc_n).zip(&x.d.proc_dmg).map(|((a, k), d)| json!({"name": a, "n": *k as f64 / nf, "dps": d / nf / dur})).collect::<Vec<_>>()}))
}
fn log(b: &str) -> Result<Value, String> {
    #[derive(Deserialize)] struct Q { setup: Setup, #[serde(default)] fight: u64 }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    let f = fighter(&q.setup)?;
    let (dps, l) = Ready::new(&f).log(2, q.fight);
    Ok(json!({"dps": dps, "lines": l.iter().map(|x| json!([x.t, x.msg])).collect::<Vec<_>>()}))
}
/// Two characters in the same fights with the same luck: how often the first one wins, and one fight of the kind asked
/// for, told event by event.
fn duel(b: &str) -> Result<Value, String> {
    #[derive(Deserialize)] struct Q { a: Setup, b: Setup, #[serde(default)] pick: String, #[serde(default)] skip: usize }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    let mut b = q.b;
    b.encounter = q.a.encounter.clone();
    let (fa, fb) = (fighter(&q.a)?, fighter(&b).map_err(|e| format!("the rival: {e}"))?);
    let (ra, rb) = (Ready::new(&fa), Ready::new(&fb));
    const N: u64 = 4000;
    const SEED: u64 = 21;
    let run = |r: &Ready| -> Vec<f32> { each(N / 100, |c| { let mut v = vec![]; r.exact(SEED, c * 100, c * 100 + 100, &mut Detail::default(), &mut [0.0; NA], |x| v.push(x)); v }).concat() };
    let (mut va, mut vb) = (run(&ra), run(&rb));
    va.resize(N as usize, 0.0); vb.resize(N as usize, 0.0);
    let (ma, mb) = (mean_all(&ra, 1, 1250).0, mean_all(&rb, 1, 1250).0);
    let wins = va.iter().zip(&vb).filter(|(x, y)| x > y).count() as f64 / N as f64;
    let sd = |v: &[f64]| { let m = v.iter().sum::<f64>() / v.len() as f64; (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len() as f64).sqrt().max(1e-3) };
    let d: Vec<f64> = va.iter().zip(&vb).map(|(x, y)| (x - y) as f64).collect();
    let (sa, sdiff) = (sd(&va.iter().map(|x| *x as f64).collect::<Vec<_>>()), sd(&d));
    // smaller is better: a typical fight has a normal lead and normal DPS, the others are about what they are named for
    let score = |i: usize| match q.pick.as_str() {
        "lucky" => -(va[i] as f64), "unlucky" => va[i] as f64, "close" => d[i].abs(), "upset" => if ma >= mb { d[i] } else { -d[i] },
        _ => ((va[i] as f64 - ma) / sa).abs() + 2.0 * ((d[i] - (ma - mb)) / sdiff).abs(),
    };
    let mut order: Vec<usize> = (0..N as usize).collect();
    order.sort_by(|x, y| score(*x).total_cmp(&score(*y)));
    let i = order[q.skip % 200];
    let tell = |f: &Fighter, r: &Ready, mean: f64| { let (dps, l) = r.log(SEED, i as u64); json!({"dps": dps, "mean": mean, "mana": f.max_mana, "sheet": f.sheet, "lines": l.iter().map(|x| json!([x.t, x.msg])).collect::<Vec<_>>()}) };
    Ok(json!({"fight": i, "of": N, "wins": wins, "a": tell(&fa, &ra, ma), "b": tell(&fb, &rb, mb), "luck": va.iter().filter(|x| **x <= va[i]).count() as f64 / N as f64}))
}
fn weights(b: &str) -> Result<Value, String> {
    #[derive(Deserialize)] struct Q { setup: Setup, #[serde(default)] show: Option<u64> }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    let s = &q.setup;
    let st = |f: &dyn Fn(&mut St)| { let mut x = St::default(); f(&mut x); x };
    let list: Vec<(&str, f64, St, f64)> = vec![("Strength", 20.0, st(&|x| x.str = 20.0), 0.0), ("Agility", 20.0, st(&|x| x.agi = 20.0), 0.0), ("Attack power", 40.0, st(&|x| x.ap = 40.0), 0.0), ("Critical strike rating", 14.0, st(&|x| x.crit = 14.0), 0.0), ("Hit rating", 10.0, st(&|x| x.hit = 10.0), 0.0),
        ("Haste rating", 10.0, st(&|x| x.haste = 10.0), 0.0), ("Expertise rating", 10.0, st(&|x| x.exp = 10.0), 0.0), ("Armor penetration", 100.0, st(&|x| x.arp = 100.0), 0.0), ("Weapon DPS", 2.0, St::default(), 2.0), ("Intellect", 30.0, st(&|x| x.int = 30.0), 0.0), ("Spirit", 30.0, st(&|x| x.spi = 30.0), 0.0), ("Mana per 5 s", 10.0, st(&|x| x.mp5 = 10.0), 0.0)];
    fighter(&q.setup)?;
    let all: Vec<Fighter> = std::iter::once((St::default(), 0.0)).chain(list.iter().map(|l| (l.2, l.3))).map(|(x, d)| { let mut s = s.clone(); s.extra.add(&x); s.extra_dps += d; Fighter::new(&s) }).collect::<Result<_, _>>()?;
    let all: Vec<Ready> = all.iter().map(Ready::new).collect();
    let about = json!(list.iter().map(|l| json!([l.0, l.1])).collect::<Vec<_>>());
    let v = compare("weights", q.show, 1024, about, all.len(), 32, |o, g| { let mut m = 0.0; all[o].batches(3, g * 64, (g + 1) * 64, |_, x| m += x as f64); Some(m / 64.0) });
    let (base, v) = v.split_at(32);
    let rows: Vec<Value> = list.into_iter().zip(v.chunks(32)).map(|((n, by, _, _), v)| {
        let e: Vec<f64> = v.iter().zip(base).map(|(a, b)| (a - b) / by).collect();
        let m = e.iter().sum::<f64>() / 32.0;
        let se = (e.iter().map(|x| (x - m).powi(2)).sum::<f64>() / 31.0 / 32.0).sqrt();
        json!({"name": n, "dps": m, "se": se, "step": by})
    }).collect();
    Ok(json!({"rows": rows}))
}
/// What mistakes cost this character: each kind on its own at every level, everything at once, and, if the character is not
/// played flawlessly now, what it would win by getting one thing right.
fn mistakes(b: &str) -> Result<Value, String> {
    #[derive(Deserialize)] struct Q { setup: Setup, #[serde(default)] show: Option<u64> }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    fighter(&q.setup)?;
    let (levels, kinds) = (presets::LEVELS.len(), presets::MISTAKES.len());
    let you = q.setup.encounter.clone();
    let mut clean = you.clone();
    for k in 0..kinds { presets::mistake(&mut clean, k, 0) }
    // flawless; kind by kind, level by level; everything, level by level; the player; the player with one thing right
    let with = |e: &Encounter, l: usize, ks: std::ops::Range<usize>| { let mut e = e.clone(); for k in ks { presets::mistake(&mut e, k, l) } e };
    let mut list = vec![clean.clone()];
    for k in 0..kinds { for l in 1..levels { list.push(with(&clean, l, k..k + 1)) } }
    for l in 1..levels { list.push(with(&clean, l, 0..kinds)) }
    let own = list.len();
    if (you.react_min_ms, you.react_max_ms, you.slips) != (clean.react_min_ms, clean.react_max_ms, clean.slips) {
        list.push(you.clone());
        for k in 0..kinds { list.push(with(&you, 0, k..k + 1)) }
    }
    let all: Vec<Fighter> = list.into_iter().map(|e| { let mut s = q.setup.clone(); s.encounter = e; Fighter::new(&s) }).collect::<Result<_, _>>()?;
    let all: Vec<Ready> = all.iter().map(Ready::new).collect();
    const G: usize = 32;
    let v = compare("mistakes", q.show, 256, json!(own), all.len(), G, |o, g| { let mut m = 0.0; all[o].batches(6, g * 16, (g + 1) * 16, |_, x| m += x as f64); Some(m / 16.0) });
    let v: Vec<&[f64]> = v.chunks(G).collect();
    // what `a` has more than `b`, and its standard error
    let less = |a: usize, b: usize| {
        let d: Vec<f64> = v[a].iter().zip(v[b]).map(|(a, b)| a - b).collect();
        let m = d.iter().sum::<f64>() / G as f64;
        json!([m, (d.iter().map(|x| (x - m).powi(2)).sum::<f64>() / ((G - 1) * G) as f64).sqrt()])
    };
    let mean = |o: usize| v[o].iter().sum::<f64>() / G as f64;
    let n = levels - 1;
    let fixed = own + 1 < all.len();
    Ok(json!({"dps": mean(0), "costs": (0..kinds).map(|k| json!({"name": presets::MISTAKES[k], "by": (0..n).map(|l| less(0, 1 + k * n + l)).collect::<Vec<_>>(), "fixed": if fixed { less(own + 1 + k, own) } else { Value::Null }})).collect::<Vec<_>>(),
        "all": (0..n).map(|l| less(0, 1 + kinds * n + l)).collect::<Vec<_>>(), "you": if fixed { json!({"dps": mean(own), "cost": less(0, own)}) } else { Value::Null }}))
}
/// DPS of many options for the current character, in one go: what the item picker shows next to every item.
fn rank(b: &str) -> Result<Value, String> {
    #[derive(Deserialize)] struct Q { setup: Setup, slot: usize, options: Vec<Gear> }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    if q.slot >= NSLOT { return Err("no such slot".into()) }
    fighter(&q.setup)?;
    let mut base = q.setup.clone();
    base.gear.resize(NSLOT, Gear::default());
    let run = |g: &Gear| -> Option<f64> {
        let mut s = base.clone();
        s.gear[q.slot] = *g;
        let two = |i: u32| db().item(i).map_or(false, |x| x.hand.as_deref() == Some("2h"));
        if q.slot == 14 && two(g.id) { s.gear[15] = Gear::default() }
        if q.slot == 15 && two(s.gear[14].id) && g.id != 0 { return None }
        if g.id != 0 && !Point::of(&s).wearable() { return None }
        let f = Fighter::new(&s).ok()?;
        let mut m = 0.0;
        Ready::new(&f).batches(1, 0, 64, |_, x| m += x as f64);
        Some(m / 64.0)
    };
    let now = run(&base.gear[q.slot]).unwrap_or(0.0);
    let v: Vec<Option<f64>> = each(q.options.len() as u64, |i| run(&q.options[i as usize]).map(|x| x - now));
    Ok(json!({"dps": now, "delta": v}))
}
/// What one point more or less in each talent does, whether or not the build could be learned.
fn points(b: &str) -> Result<Value, String> {
    #[derive(Deserialize)] struct Q { setup: Setup }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    let run = |t: &str| -> f64 { let mut s = q.setup.clone(); s.talents = t.into(); let Ok(f) = Fighter::new(&s) else { return f64::NAN }; let mut m = 0.0; Ready::new(&f).batches(1, 0, 128, |_, x| m += x as f64); m / 128.0 };
    let b = Talents::parse(&q.setup.talents).0;
    let now = run(&show(&b));
    let todo: Vec<(usize, usize, i32)> = USEFUL.iter().enumerate().flat_map(|(t, v)| v.iter().flat_map(move |&k| [(t, k, -1), (t, k, 1)])).filter(|&(t, k, d)| { let n = b[t][k] as i32 + d; n >= 0 && n <= trees()[t].t[k].m as i32 }).collect();
    let v = each(todo.len() as u64, |i| { let (t, k, d) = todo[i as usize]; let mut c = b; c[t][k] = (c[t][k] as i32 + d) as u8; run(&show(&c)) - now });
    let v: Vec<Value> = todo.iter().zip(v).map(|((t, k, d), x)| json!([format!("{t}.{k}"), d, x])).collect();
    Ok(json!({"points": v}))
}
/// Counts the requests that make a running `variants` pointless: the character has changed, and the new one goes first.
static TURN: AtomicU64 = AtomicU64::new(0);
/// The character with other buffs or consumables, each against the character as it is: DPS difference and its error.
fn variants(b: &str) -> Result<Value, String> {
    #[derive(Deserialize)] struct V { #[serde(default)] consumes: Option<Vec<u32>>, #[serde(default)] buffs: Option<Buffs> }
    #[derive(Deserialize)] struct Q { setup: Setup, variants: Vec<V>, #[serde(default)] show: Option<u64> }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    fighter(&q.setup)?;
    if q.variants.len() > 500 { return Err("too many variants".into()) }
    // the same fights for everyone, in 16 groups: the spread of the paired differences is the error
    const G: u64 = 16;
    const N: u64 = 16;
    let turn = TURN.fetch_add(1, Relaxed) + 1;
    let setup = |v: Option<&V>| { let mut s = q.setup.clone(); if let Some(v) = v { if let Some(c) = &v.consumes { s.consumes = c.clone() } if let Some(b) = &v.buffs { s.buffs = b.clone() } } s };
    let all: Vec<Fighter> = std::iter::once(None).chain(q.variants.iter().map(Some)).map(|v| Fighter::new(&setup(v))).collect::<Result<_, _>>()?;
    let all: Vec<Ready> = all.iter().map(Ready::new).collect();
    let v = compare("variants", q.show, 16 * N, Value::Null, all.len(), G as usize, |o, g| {
        if TURN.load(Relaxed) != turn { return None }
        let mut m = 0.0;
        all[o].batches(4, g * N, (g + 1) * N, |_, x| m += x as f64);
        Some(m / N as f64)
    });
    if TURN.load(Relaxed) != turn { return Err("superseded".into()) }
    let (base, v) = v.split_at(G as usize);
    let rows: Vec<Value> = v.chunks(G as usize).map(|v| {
        let d: Vec<f64> = v.iter().zip(base).map(|(a, b)| a - b).collect();
        let m = d.iter().sum::<f64>() / G as f64;
        json!([m, (d.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (G - 1) as f64 / G as f64).sqrt()])
    }).collect();
    Ok(json!({"rows": rows}))
}
fn check(b: &str) -> Result<Value, String> {
    let s: Setup = serde_json::from_str(b).map_err(|e| e.to_string())?;
    let f = Fighter::new(&s)?;
    Ok(json!({"sheet": f.sheet, "boxes": f.prog.boxes.len(), "consts": f.env.constants().into_iter().map(|(n, v)| (n.to_string(), json!((v as f64 * 100.0).round() / 100.0))).collect::<serde_json::Map<_, _>>(), "idle": crate::apl::idle(&f.env), "problem": talent_problem(&s.talents).or_else(|| gear_problem(&s))}))
}

#[derive(Deserialize)]
struct Bulk { setup: Setup, mode: String, #[serde(default)] space: Space, #[serde(default)] pool: Pool, #[serde(default)] keep: usize, #[serde(default)] fights: u64, #[serde(default)] seed: u64, #[serde(default)] must: Must }
/// The options of a search, and its rules if it has any.
fn space(q: &Bulk) -> Result<(Space, Option<Rules>), String> {
    q.must.check()?;
    let (mut pool, mut must) = (q.pool.clone(), q.must.clone());
    if q.mode != "all" { must.keep(&mut pool, &q.setup) }
    pool.stamina = must.stats.iter().any(|s| s.0 == "sta");
    let mut sp = q.space.clone();
    if q.mode != "all" { let p = pool.space(&q.setup); for k in 0..NSLOT { if sp.slots[k].is_empty() { sp.slots[k] = p.slots[k].clone() } } if pool.enchants { pool.add_enchants(&mut sp, &q.setup) } } else { pool.enchants = false }
    if must.is_empty() { return Ok((sp, None)) }
    let mut from = q.setup.clone();
    must.gear(&mut sp, &pool, &mut from)?;
    from.talents = must.builds(&from.talents)?.swap_remove(0);
    Ok((sp, Some(Rules::new(must, from))))
}
fn count(b: &str) -> Result<Value, String> {
    let q: Bulk = serde_json::from_str(b).map_err(|e| e.to_string())?;
    let (sp, rules) = space(&q)?;
    let n: f64 = sp.dims(rules.as_ref().map_or(&q.setup, |r| &r.from)).iter().map(|d| d.len() as f64).product();
    Ok(json!({"combinations": n, "slots": sp.slots.iter().map(|s| s.len()).collect::<Vec<_>>()}))
}

struct Jobs { next: u64, map: Vec<(u64, Arc<Job>)> }
static JOBS: Mutex<Jobs> = Mutex::new(Jobs { next: 0, map: vec![] });
fn job(id: Option<&str>) -> Result<Arc<Job>, String> { let i = id.and_then(|x| x.parse::<u64>().ok()); JOBS.lock().unwrap().map.iter().find(|j| Some(j.0) == i).map(|j| j.1.clone()).ok_or_else(|| "no such job".into()) }
/// Starts a search. A search that is still running is stopped: one at a time gets the whole machine.
fn start(b: &str) -> Result<Value, String> {
    let q: Bulk = serde_json::from_str(b).map_err(|e| e.to_string())?;
    fighter(&q.setup)?;
    for t in &q.space.talents { if let Some(e) = talent_problem(t) { return Err(format!("{t}: {e}")) } }
    space(&q)?;
    let job = Arc::new(Job::default());
    let id = { let mut j = JOBS.lock().unwrap(); for o in &j.map { o.1.stop.store(true, Relaxed) } if j.map.len() > 20 { j.map.clear() } j.next += 1; let id = j.next; j.map.push((id, job.clone())); id };
    #[cfg(not(target_family = "wasm"))]
    std::thread::spawn(move || crate::work::now(search(q, job)));
    #[cfg(target_family = "wasm")]
    { crate::work::forget(); SEARCH.with_borrow_mut(|s| *s = Some(Box::pin(search(q, job)))); step() }
    Ok(json!({"id": id}))
}
async fn found(q: &Bulk, s: &Search<'_>, sp: &mut Space, last: u32) -> Result<(Vec<Row>, Row), String> {
    let run = async |s: &Search<'_>, sp: &Space| match q.mode.as_str() { "best" => s.best(sp, last).await, "picked" => s.picked(sp, last).await, _ => s.all(sp, last).await };
    let Some(r) = s.rules else { return run(s, sp).await };
    let sheet = |p: &Point| -> Result<Sheet, String> { let mut x = q.setup.clone(); p.put(&mut x); Ok(Fighter::new(&x)?.sheet) };
    let base = Point::of(&q.setup);
    let missing = r.must.missing(&base, &sheet(&base)?);
    s.job.view.lock().unwrap().missing = missing;
    // builds that break a rule are changed first, in the way that costs least
    let mut from = r.from.clone();
    if !r.must.talents.is_empty() {
        s.job.view.lock().unwrap().phase = "fitting the talents to your rules".into();
        let n = if sp.free_talents { 2 } else { 1 };
        let mut own = s.fit(&[q.setup.talents.clone()], n).await?;
        from.talents = own.remove(0);
        let mut more: Vec<String> = sp.talents.clone();
        if sp.free_talents { more.extend(presets::TALENTS.iter().map(|t| t.1.to_string())) }
        // one that cannot be fitted is no loss as long as another can
        let mut list = own;
        for t in more { if let Ok(v) = s.fit(&[t], n).await { list.extend(v) } }
        list.retain(|t| *t != from.talents);
        sp.talents = if list.is_empty() { list } else { std::iter::once(from.talents.clone()).chain(list).collect() };
    }
    let rules = Rules::new(r.must.clone(), from);
    let s = Search { base: s.base, job: s.job, seed: s.seed, keep: s.keep, goal: s.goal, t0: s.t0, rules: Some(&rules) };
    if q.mode == "all" { rules.set_price(1000.0) }
    let (mut rows, base) = run(&s, sp).await?;
    let near = rows.first().map(|x| x.p.clone());
    rows.retain(|x| x.a.short == 0.0);
    if rows.is_empty() && !s.job.stop.load(Relaxed) {
        return Err(match near { Some(p) => format!("Nothing was found that meets all of it. The closest still lacks {}.", rules.must.missing(&p, &sheet(&p)?).join(", ")), None => "Nothing was found that meets all of it.".into() });
    }
    Ok((rows, base))
}
async fn search(q: Bulk, job: Arc<Job>) {
    let Ok((mut sp, rules)) = space(&q) else { return };
    let keep = if q.keep == 0 { 50 } else { q.keep.min(1000) };
    let s = Search { base: &q.setup, job: &job, seed: 0x5eed ^ q.seed, keep, goal: 0.08, t0: Instant::now(), rules: rules.as_ref() };
    let last = ((if q.fights == 0 { 65_536 } else { q.fights }) / 16).clamp(4, 1 << 20) as u32;
    let r = found(&q, &s, &mut sp, last).await;
    let mut v = job.view.lock().unwrap();
    match r { Ok((rows, base)) => { if !rows.is_empty() && !(job.stop.load(Relaxed) && !v.rows.is_empty()) { v.rows = views(&rows, &base, keep) } v.base = views(&[base.clone()], &base, 1).pop() } Err(e) => v.error = e }
    v.done = true; v.progress = 1.0; v.seconds = s.t0.elapsed().as_secs_f64(); v.fights = job.fights.load(Relaxed); v.built = job.built.load(Relaxed);
}
#[cfg(target_family = "wasm")]
thread_local! { static SEARCH: std::cell::RefCell<Option<std::pin::Pin<Box<dyn std::future::Future<Output = ()>>>>> = const { std::cell::RefCell::new(None) } }
/// Carries the search on as far as the answers go that have come in.
#[cfg(target_family = "wasm")]
pub fn step() {
    let Some(mut f) = SEARCH.with_borrow_mut(|s| s.take()) else { return };
    if f.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())).is_pending() { SEARCH.with_borrow_mut(|s| *s = Some(f)) }
}
fn progress(id: Option<&str>) -> Result<Value, String> {
    let j = job(id)?;
    let mut v = j.view.lock().unwrap().clone();
    if !v.done { v.fights = j.fights.load(Relaxed); v.built = j.built.load(Relaxed) }
    serde_json::to_value(&v).map_err(|e| e.to_string())
}
/// What a search tried since the last time somebody looked, and the leaders from number `from` on.
fn swarm(id: Option<&str>, from: Option<&str>) -> Result<Value, String> {
    let j = job(id)?;
    let (dots, path) = j.show.take(from.and_then(|x| x.parse().ok()).unwrap_or(0));
    let dots: Vec<Value> = dots.iter().map(|(d, k)| { let mut v = vec![json!((*d as f64 * 100.0).round() / 100.0)]; v.extend(k.iter().map(|x| json!(x))); Value::Array(v) }).collect();
    let path: Vec<Value> = path.iter().map(|(t, v)| json!({"t": t, "row": v, "keys": keys(&v.gear, &v.talents, &v.apl)})).collect();
    let done = j.view.lock().unwrap().done;
    Ok(json!({"dots": dots, "path": path, "done": done}))
}

fn info() -> Value {
    json!({"slots": SLOTS, "races": RACES, "talents": presets::TALENTS.iter().map(|(n, t)| json!({"name": n, "talents": t})).collect::<Vec<_>>(),
        "rotations": presets::ROTATIONS.iter().map(|(n, s, t)| json!({"name": n, "source": s, "text": t})).collect::<Vec<_>>(),
        "features": crate::apl::FEATURES.iter().map(|f| f.0).collect::<Vec<_>>(), "setup": presets::default_setup(), "useful": USEFUL, "mistakes": presets::MISTAKES, "stats": STATS.iter().map(|x| [x.0, x.1]).collect::<Vec<_>>(),
        "levels": presets::LEVELS.iter().map(|(n, lo, hi, s)| json!({"name": n, "react_min_ms": lo, "react_max_ms": hi, "slips": s})).collect::<Vec<_>>(), "made": data().meta.made, "cores": crate::work::cores()})
}

/// Answers one request of the page; None if it is not one of these.
pub fn call(path: &str, b: &str) -> Option<Result<Value, String>> {
    let mut p = path.split('/');
    Some(match p.next().unwrap_or("") {
        "sim" => sim(b), "pulse" => Ok(pulse(b)), "log" => log(b), "weights" => weights(b), "mistakes" => mistakes(b), "rank" => rank(b), "points" => points(b), "variants" => variants(b), "duel" => duel(b), "check" => check(b), "count" => count(b), "info" => Ok(info()),
        "bulk" => match p.next() { None => start(b), id => progress(id) },
        "swarm" => swarm(p.next(), p.next()),
        "stop" => job(p.next()).map(|j| { j.stop.store(true, Relaxed); json!({}) }),
        _ => return None,
    })
}
/// The data files the page works with.
pub fn file(path: &str) -> Option<&'static str> { let d = &data().json; match path { "db" => Some(&d[0]), "tips" => Some(&d[1]), "talents" => Some(&d[2]), _ => None } }
