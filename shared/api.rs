//! Everything the page can ask for: JSON in, JSON out. Used by the local server and by the version for browsers.
use crate::data::{data, db, St};
use crate::engine::*;
use crate::must::{Must, Rules, RESIST};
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
    let mut o = portrait(&f, &x.d, &x.by, nf);
    let (to, more) = (o.as_object_mut().unwrap(), json!({"dps": mean, "se": se, "speed": speed, "exact": {"dps": x.mean, "sd": x.sd, "lo": x.lo, "hi": x.hi, "bins": x.bins, "seconds": x.seconds}, "fights": n}));
    if let Value::Object(m) = more { to.extend(m) }
    Ok(o)
}
/// What a character is and does in an average fight, out of the counts of `nf` fights.
fn portrait(f: &Fighter, d: &Detail, by: &[f64; NA], nf: f64) -> Value {
    let rows: Vec<Value> = (0..NA).filter(|&k| by[k] > 0.0 || d.casts[k] > 0).map(|k| json!({"name": ANAME[k], "dps": by[k] / nf, "casts": d.casts[k] as f64 / nf, "hits": d.hits[k] as f64 / nf, "crits": d.crits[k] as f64 / nf, "avoided": d.avoided[k] as f64 / nf, "glances": d.glances[k] as f64 / nf})).collect();
    json!({"rows": rows, "sheet": f.sheet, "info": d.info(nf, f.dur),
        "buffs": f.buff_names.iter().zip(&d.buff_up).map(|(a, u)| json!({"name": a, "up": u / nf / f.dur})).collect::<Vec<_>>(),
        "procs": f.proc_names.iter().zip(&d.proc_n).zip(&d.proc_dmg).map(|((a, k), x)| json!({"name": a, "n": *k as f64 / nf, "dps": x / nf / f.dur})).collect::<Vec<_>>()})
}
fn log(b: &str) -> Result<Value, String> {
    #[derive(Deserialize)] struct Q { setup: Setup, #[serde(default)] fight: u64 }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    let f = fighter(&q.setup)?;
    let (dps, l) = Ready::new(&f).log(2, q.fight);
    Ok(json!({"dps": dps, "lines": l.iter().map(|x| json!([x.t, x.msg])).collect::<Vec<_>>()}))
}
/// Two characters over many fights: what each of them does on average, and how sure the difference of every ability is.
fn versus(b: &str) -> Result<Value, String> {
    #[derive(Deserialize)] struct Q { a: Setup, b: Setup, #[serde(default)] fights: u64 }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    let f = [fighter(&q.a)?, fighter(&q.b).map_err(|e| format!("the other: {e}"))?];
    let r = [Ready::new(&f[0]), Ready::new(&f[1])];
    const PART: u64 = 256;
    let groups = q.fights.clamp(4096, 1_000_000).div_ceil(PART);
    // the same fights with the same luck for both, as far as that goes
    let v = each(groups * 2, |i| { let (mut d, mut by) = (Detail::default(), [0.0; NA]); r[i as usize % 2].exact(2, i / 2 * PART, (i / 2 + 1) * PART, &mut d, &mut by, |_| {}); (d, by) });
    let (mut d, mut by) = ([Detail::default(), Detail::default()], [[0.0; NA]; 2]);
    for (i, (e, x)) in v.iter().enumerate() { d[i % 2].add(e); for k in 0..NA { by[i % 2][k] += x[k] } }
    let nf = (groups * PART) as f64;
    let sure = |of: &dyn Fn(&[f64; NA]) -> f64| {
        let x: Vec<f64> = v.chunks(2).map(|g| (of(&g[1].1) - of(&g[0].1)) / PART as f64).collect();
        let (n, m) = (x.len() as f64, x.iter().sum::<f64>() / x.len() as f64);
        (m, (x.iter().map(|y| (y - m).powi(2)).sum::<f64>() / (n - 1.0) / n).sqrt())
    };
    let (diff, se) = sure(&|x| x.iter().sum());
    let each_se: serde_json::Map<String, Value> = (0..NA).filter(|&k| by[0][k] > 0.0 || by[1][k] > 0.0).map(|k| (ANAME[k].to_string(), json!(sure(&|x| x[k]).1))).collect();
    let side = |i: usize| { let mut o = portrait(&f[i], &d[i], &by[i], nf); o["dps"] = json!(by[i].iter().sum::<f64>() / nf); o };
    Ok(json!({"fights": groups * PART, "a": side(0), "b": side(1), "diff": diff, "se": se, "each_se": each_se}))
}
fn weights(b: &str) -> Result<Value, String> {
    #[derive(Deserialize)] struct Q { setup: Setup, #[serde(default)] show: Option<u64> }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    let s = &q.setup;
    let list = crate::class::weights();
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
    #[derive(Deserialize)] struct Q { setup: Setup, #[serde(default)] slot: usize, options: Vec<Gear>, /** the slot of each option, when they are not all for the same */ #[serde(default)] slots: Vec<usize>, #[serde(default)] groups: u32 }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    if q.slot >= NSLOT || q.slots.iter().any(|k| *k >= NSLOT) || !q.slots.is_empty() && q.slots.len() != q.options.len() { return Err("no such slot".into()) }
    fighter(&q.setup)?;
    // groups of 16 fights
    let n = if q.groups == 0 { 64 } else { q.groups.min(1024) as u64 };
    let mut base = q.setup.clone();
    base.gear.resize(NSLOT, Gear::default());
    let run = |slot: usize, g: &Gear| -> Option<f64> {
        let mut s = base.clone();
        s.gear[slot] = *g;
        let two = |i: u32| db().item(i).map_or(false, |x| x.hand.as_deref() == Some("2h"));
        if slot == 14 && two(g.id) { s.gear[15] = Gear::default() }
        if slot == 15 && two(s.gear[14].id) && g.id != 0 { return None }
        if g.id != 0 && !Point::of(&s).wearable() { return None }
        let f = Fighter::new(&s).ok()?;
        let mut m = 0.0;
        Ready::new(&f).batches(1, 0, n, |_, x| m += x as f64);
        Some(m / n as f64)
    };
    // what is worn goes first, as one of them: every share of the work would otherwise simulate it again
    let v: Vec<Option<f64>> = each(q.options.len() as u64 + 1, |i| match i { 0 => run(q.slot, &base.gear[q.slot]), i => { let i = i as usize - 1; run(q.slots.get(i).copied().unwrap_or(q.slot), &q.options[i]) } });
    let now = v[0].unwrap_or(0.0);
    let v: Vec<Option<f64>> = v[1..].iter().map(|x| x.map(|x| x - now)).collect();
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
/// The character with other buffs, consumables, talents or another race, each against the character as it is: DPS difference and its error.
fn variants(b: &str) -> Result<Value, String> {
    #[derive(Deserialize)] struct V { #[serde(default)] consumes: Option<Vec<u32>>, #[serde(default)] buffs: Option<Buffs>, #[serde(default)] race: Option<String>, #[serde(default)] talents: Option<String>, #[serde(default)] apl: Option<String> }
    #[derive(Deserialize)] struct Q { setup: Setup, variants: Vec<V>, #[serde(default)] show: Option<u64> }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    fighter(&q.setup)?;
    if q.variants.len() > 500 { return Err("too many variants".into()) }
    // the same fights for everyone, in 16 groups: the spread of the paired differences is the error
    const G: u64 = 16;
    const N: u64 = 16;
    let turn = TURN.fetch_add(1, Relaxed) + 1;
    let setup = |v: Option<&V>| { let mut s = q.setup.clone(); if let Some(v) = v { if let Some(c) = &v.consumes { s.consumes = c.clone() } if let Some(b) = &v.buffs { s.buffs = b.clone() } if let Some(r) = &v.race { s.race = r.clone() } if let Some(t) = &v.talents { s.talents = t.clone() } if let Some(a) = &v.apl { s.apl = a.clone() } } s };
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
    pool.also = must.stats.iter().fold(0, |m, s| m | if s.0 == "sta" { 1 } else { RESIST.iter().position(|r| r.0 == s.0).map_or(0, |i| 2 << i) });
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
    let run = async |s: &Search<'_>, sp: &Space| match q.mode.as_str() { "best" => s.best(sp, last).await, "picked" => s.picked(sp, last).await, "simple" => s.simple(&sp.apls, last).await, _ => s.all(sp, last).await };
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
    json!({"class": crate::class::NAME, "slots": SLOTS, "races": RACES, "talents": presets::TALENTS.iter().zip(presets::BUILT_BY).map(|((n, t), by)| json!({"name": n, "talents": t, "source": by})).collect::<Vec<_>>(),
        "rotations": presets::ROTATIONS.iter().map(|(n, s, t)| json!({"name": n, "source": s, "text": t})).collect::<Vec<_>>(),
        "features": crate::apl::FEATURES.iter().map(|f| f.0).collect::<Vec<_>>(), "setup": presets::default_setup(), "useful": USEFUL, "mistakes": presets::MISTAKES, "stats": crate::must::stats().map(|x| [x.0, x.1]).collect::<Vec<_>>(),
        "levels": presets::LEVELS.iter().map(|(n, lo, hi, s)| json!({"name": n, "react_min_ms": lo, "react_max_ms": hi, "slips": s})).collect::<Vec<_>>(), "made": data().meta.made, "sets": presets::sets(), "cores": crate::work::cores()})
}

/// Answers one request of the page; None if it is not one of these.
pub fn call(path: &str, b: &str) -> Option<Result<Value, String>> {
    let mut p = path.split('/');
    Some(match p.next().unwrap_or("") {
        "sim" => sim(b), "pulse" => Ok(pulse(b)), "log" => log(b), "weights" => weights(b), "mistakes" => mistakes(b), "rank" => rank(b), "points" => points(b), "variants" => variants(b), "versus" => versus(b), "check" => check(b), "count" => count(b), "info" => Ok(info()),
        "bulk" => match p.next() { None => start(b), id => progress(id) },
        "swarm" => swarm(p.next(), p.next()),
        "stop" => job(p.next()).map(|j| { j.stop.store(true, Relaxed); json!({}) }),
        _ => return None,
    })
}
/// The data files the page works with.
pub fn file(path: &str) -> Option<&'static str> { let d = &data().json; match path { "db" => Some(&d[0]), "tips" => Some(&d[1]), "talents" => Some(&d[2]), _ => None } }
