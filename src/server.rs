//! The local web server: static page, JSON in, JSON out. Listens on this machine only.
use crate::data::{data, db, St};
use crate::engine::*;
use crate::search::*;
use crate::stats::*;
use crate::presets;
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tiny_http::{Header, Method, Request, Response, Server};

/// Item texts, set lists and icon names for the page.
const UI: &str = include_str!("../ui/index.html");
/// The 3D views, made from ui/src; the page fetches it when one is opened.
const SCENE: &str = include_str!("../ui/scene.js");

pub struct Dist { pub mean: f64, pub sd: f64, pub lo: f64, pub hi: f64, pub bins: Vec<u32>, pub d: Detail, pub by: [f64; NA], pub seconds: f64 }
/// Fully rolled fights over all cores, with the breakdown and a histogram.
pub fn exact_all(r: &Ready, seed: u64, n: u64) -> Dist {
    let t0 = Instant::now();
    let part = 256u64;
    let (d, by, mut v) = (0..n.div_ceil(part)).into_par_iter().map(|c| {
        let mut d = Detail::default(); let mut by = [0.0; NA]; let mut v = Vec::with_capacity(part as usize);
        r.exact(seed, c * part, ((c + 1) * part).min(n), &mut d, &mut by, |x| v.push(x));
        (d, by, v)
    }).reduce(|| (Detail::default(), [0.0; NA], vec![]), |mut a, mut b| { a.0.add(&b.0); for k in 0..NA { a.1[k] += b.1[k] } a.2.append(&mut b.2); a });
    let m = v.iter().map(|x| *x as f64).sum::<f64>() / n as f64;
    let sd = (v.iter().map(|x| (*x as f64 - m).powi(2)).sum::<f64>() / n as f64).sqrt();
    v.sort_unstable_by(f32::total_cmp);
    let (lo, hi) = (v[0] as f64, v[v.len() - 1] as f64);
    let mut bins = vec![0u32; 48];
    for x in &v { bins[(((*x as f64 - lo) / (hi - lo).max(1e-9) * 48.0) as usize).min(47)] += 1 }
    Dist { mean: m, sd, lo, hi, bins, d, by, seconds: t0.elapsed().as_secs_f64() }
}
/// Expected-damage mean over all cores: (mean, standard error, fights per second).
pub fn mean_all(r: &Ready, seed: u64, batches: u64) -> (f64, f64, f64) {
    let t0 = Instant::now();
    let part = 32u64;
    let (s, q) = (0..batches.div_ceil(part)).into_par_iter().map(|c| { let (mut s, mut q) = (0f64, 0f64); r.batches(seed, c * part, ((c + 1) * part).min(batches), |_, x| { s += x as f64; q += (x as f64).powi(2) }); (s, q) }).reduce(|| (0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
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
    #[derive(Deserialize)] struct Q { setup: Setup, #[serde(default)] fights: u64 }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    TURN.fetch_add(1, Relaxed);
    let f = fighter(&q.setup)?;
    let r = Ready::new(&f);
    let n = if q.fights == 0 { 20_000 } else { q.fights.min(5_000_000) };
    let (mean, se, speed) = mean_all(&r, 1, n / 16 + 1);
    let x = exact_all(&r, 2, n);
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
    let run = |r: &Ready| -> Vec<f32> { (0..N / 100).into_par_iter().flat_map_iter(|c| { let mut v = vec![]; r.exact(SEED, c * 100, c * 100 + 100, &mut Detail::default(), &mut [0.0; NA], |x| v.push(x)); v }).collect() };
    let (va, vb) = (run(&ra), run(&rb));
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
    #[derive(Deserialize)] struct Q { setup: Setup }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    let s = &q.setup;
    let st = |f: &dyn Fn(&mut St)| { let mut x = St::default(); f(&mut x); x };
    let list: Vec<(&str, f64, St, f64)> = vec![("Strength", 20.0, st(&|x| x.str = 20.0), 0.0), ("Agility", 20.0, st(&|x| x.agi = 20.0), 0.0), ("Attack power", 40.0, st(&|x| x.ap = 40.0), 0.0), ("Critical strike rating", 14.0, st(&|x| x.crit = 14.0), 0.0), ("Hit rating", 10.0, st(&|x| x.hit = 10.0), 0.0),
        ("Haste rating", 10.0, st(&|x| x.haste = 10.0), 0.0), ("Expertise rating", 10.0, st(&|x| x.exp = 10.0), 0.0), ("Armor penetration", 100.0, st(&|x| x.arp = 100.0), 0.0), ("Weapon DPS", 2.0, St::default(), 2.0), ("Intellect", 30.0, st(&|x| x.int = 30.0), 0.0), ("Spirit", 30.0, st(&|x| x.spi = 30.0), 0.0), ("Mana per 5 s", 10.0, st(&|x| x.mp5 = 10.0), 0.0)];
    let run = |x: St, d: f64| -> Result<Vec<f64>, String> {
        let mut s = s.clone(); s.extra.add(&x); s.extra_dps += d;
        let f = Fighter::new(&s)?; let r = Ready::new(&f);
        Ok((0..32u64).into_par_iter().map(|g| { let mut m = 0.0; r.batches(3, g * 64, (g + 1) * 64, |_, x| m += x as f64); m / 64.0 }).collect())
    };
    fighter(&q.setup)?;
    let base = run(St::default(), 0.0)?;
    let rows: Result<Vec<Value>, String> = list.into_iter().map(|(n, by, x, d)| {
        let v = run(x, d)?;
        let e: Vec<f64> = v.iter().zip(&base).map(|(a, b)| (a - b) / by).collect();
        let m = e.iter().sum::<f64>() / 32.0;
        let se = (e.iter().map(|x| (x - m).powi(2)).sum::<f64>() / 31.0 / 32.0).sqrt();
        Ok(json!({"name": n, "dps": m, "se": se, "step": by}))
    }).collect();
    Ok(json!({"rows": rows?}))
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
    let v: Vec<Option<f64>> = q.options.par_iter().map(|g| run(g).map(|x| x - now)).collect();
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
    let v: Vec<Value> = todo.par_iter().map(|&(t, k, d)| { let mut c = b; c[t][k] = (c[t][k] as i32 + d) as u8; json!([format!("{t}.{k}"), d, run(&show(&c)) - now]) }).collect();
    Ok(json!({"points": v}))
}
/// Counts the requests that make a running `variants` pointless: the character has changed, and the new one goes first.
static TURN: AtomicU64 = AtomicU64::new(0);
/// The character with other buffs or consumables, each against the character as it is: DPS difference and its error.
fn variants(b: &str) -> Result<Value, String> {
    #[derive(Deserialize)] struct V { #[serde(default)] consumes: Option<Vec<u32>>, #[serde(default)] buffs: Option<Buffs> }
    #[derive(Deserialize)] struct Q { setup: Setup, variants: Vec<V> }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    fighter(&q.setup)?;
    if q.variants.len() > 500 { return Err("too many variants".into()) }
    // the same fights for everyone, in 16 groups: the spread of the paired differences is the error
    const G: u64 = 16;
    const N: u64 = 16;
    let turn = TURN.fetch_add(1, Relaxed) + 1;
    let run = |v: Option<&V>, g: u64| -> Result<f64, String> {
        if TURN.load(Relaxed) != turn { return Err("superseded".into()) }
        let mut s = q.setup.clone();
        if let Some(v) = v { if let Some(c) = &v.consumes { s.consumes = c.clone() } if let Some(b) = &v.buffs { s.buffs = b.clone() } }
        let f = Fighter::new(&s)?;
        let mut m = 0.0;
        Ready::new(&f).batches(4, g * N, (g + 1) * N, |_, x| m += x as f64);
        Ok(m / N as f64)
    };
    let all = |v: Option<&V>| -> Result<Vec<f64>, String> { (0..G).into_par_iter().map(|g| run(v, g)).collect() };
    let base = all(None)?;
    let rows: Result<Vec<Value>, String> = q.variants.par_iter().map(|v| {
        let d: Vec<f64> = all(Some(v))?.iter().zip(&base).map(|(a, b)| a - b).collect();
        let m = d.iter().sum::<f64>() / G as f64;
        Ok(json!([m, (d.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (G - 1) as f64 / G as f64).sqrt()]))
    }).collect();
    Ok(json!({"rows": rows?}))
}
fn check(b: &str) -> Result<Value, String> {
    let s: Setup = serde_json::from_str(b).map_err(|e| e.to_string())?;
    let f = Fighter::new(&s)?;
    Ok(json!({"sheet": f.sheet, "boxes": f.prog.boxes.len(), "consts": f.env.constants().into_iter().map(|(n, v)| (n.to_string(), json!((v as f64 * 100.0).round() / 100.0))).collect::<serde_json::Map<_, _>>(), "idle": crate::apl::idle(&f.env), "problem": talent_problem(&s.talents).or_else(|| gear_problem(&s))}))
}

#[derive(Deserialize)]
struct Bulk { setup: Setup, mode: String, #[serde(default)] space: Space, #[serde(default)] pool: Pool, #[serde(default)] keep: usize, #[serde(default)] fights: u64, #[serde(default)] seed: u64 }
fn space(q: &Bulk) -> Space {
    let mut sp = q.space.clone();
    if q.mode != "all" { let p = q.pool.space(&q.setup); for k in 0..NSLOT { if sp.slots[k].is_empty() { sp.slots[k] = p.slots[k].clone() } } if q.pool.enchants { q.pool.add_enchants(&mut sp, &q.setup) } }
    sp
}
fn count(b: &str) -> Result<Value, String> {
    let q: Bulk = serde_json::from_str(b).map_err(|e| e.to_string())?;
    let sp = space(&q);
    let n: f64 = sp.dims(&q.setup).iter().map(|d| d.len() as f64).product();
    Ok(json!({"combinations": n, "slots": sp.slots.iter().map(|s| s.len()).collect::<Vec<_>>()}))
}

#[derive(Default)]
struct Jobs { next: u64, map: HashMap<u64, Arc<Job>> }
fn start(b: &str, jobs: &Mutex<Jobs>) -> Result<Value, String> {
    let q: Bulk = serde_json::from_str(b).map_err(|e| e.to_string())?;
    fighter(&q.setup)?;
    for t in &q.space.talents { if let Some(e) = talent_problem(t) { return Err(format!("{t}: {e}")) } }
    let job = Arc::new(Job::default());
    let id = { let mut j = jobs.lock().unwrap(); for o in j.map.values() { o.stop.store(true, Relaxed) } if j.map.len() > 20 { j.map.clear() } j.next += 1; let id = j.next; j.map.insert(id, job.clone()); id };
    std::thread::spawn(move || {
        let sp = space(&q);
        let keep = if q.keep == 0 { 50 } else { q.keep.min(1000) };
        let s = Search { base: &q.setup, job: &job, seed: 0x5eed ^ q.seed, keep, goal: 0.08, t0: Instant::now() };
        let last = ((if q.fights == 0 { 65_536 } else { q.fights }) / 16).clamp(4, 1 << 20) as u32;
        let r = match q.mode.as_str() { "best" => s.best(&sp, last), "picked" => s.picked(&sp, last), _ => s.all(&sp, last) };
        let mut v = job.view.lock().unwrap();
        match r { Ok((rows, base)) => { if !rows.is_empty() && !(job.stop.load(Relaxed) && !v.rows.is_empty()) { v.rows = views(&rows, &base, keep) } v.base = views(&[base.clone()], &base, 1).pop() } Err(e) => v.error = e }
        v.done = true; v.progress = 1.0; v.seconds = s.t0.elapsed().as_secs_f64(); v.fights = job.fights.load(Relaxed); v.built = job.built.load(Relaxed);
    });
    Ok(json!({"id": id}))
}

fn info() -> Value {
    json!({"slots": SLOTS, "races": RACES, "talents": presets::TALENTS.iter().map(|(n, t)| json!({"name": n, "talents": t})).collect::<Vec<_>>(),
        "rotations": presets::ROTATIONS.iter().map(|(n, s, t)| json!({"name": n, "source": s, "text": t})).collect::<Vec<_>>(),
        "features": crate::apl::FEATURES.iter().map(|f| f.0).collect::<Vec<_>>(), "setup": presets::default_setup(), "useful": USEFUL, "cores": rayon::current_num_threads()})
}

fn reply(r: Request, code: u16, ty: &str, body: impl Into<Vec<u8>>) {
    let h = |a: &str, b: &str| Header::from_bytes(a.as_bytes(), b.as_bytes()).unwrap();
    let _ = r.respond(Response::from_data(body.into()).with_status_code(code).with_header(h("Content-Type", ty)).with_header(h("Cache-Control", "no-store")));
}
pub fn serve(port: u16, open: bool) -> Result<(), String> {
    let sv = Arc::new(Server::http(("127.0.0.1", port)).map_err(|e| format!("cannot listen on port {port}: {e}"))?);
    let url = format!("http://localhost:{port}");
    println!("feralsim is running at {url}  ({} threads). Ctrl-C stops it.", rayon::current_num_threads());
    db();
    crate::update::watch();
    if open { let (c, a): (&str, &[&str]) = if cfg!(target_os = "macos") { ("open", &[]) } else if cfg!(windows) { ("cmd", &["/C", "start"]) } else { ("xdg-open", &[]) }; let _ = std::process::Command::new(c).args(a).arg(&url).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn(); }
    let jobs = Arc::new(Mutex::new(Jobs::default()));
    let hs: Vec<_> = (0..6).map(|_| { let (sv, jobs) = (sv.clone(), jobs.clone()); std::thread::spawn(move || { while let Ok(r) = sv.recv() { handle(r, port, &jobs) } }) }).collect();
    for h in hs { let _ = h.join(); }
    Ok(())
}
fn handle(mut r: Request, port: u16, jobs: &Mutex<Jobs>) {
    // another web page must not be able to talk to this server through the browser
    let get = |n: &str| r.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(n)).map(|h| h.value.as_str().to_string());
    let local = |h: &str| [format!("localhost:{port}"), format!("127.0.0.1:{port}")].iter().any(|x| x == h);
    if !get("Host").map_or(false, |h| local(&h)) || !get("Origin").map_or(true, |o| local(o.trim_start_matches("http://"))) { return reply(r, 403, "text/plain", "this server answers local pages only") }
    let url = r.url().split('?').next().unwrap_or("").to_string();
    if *r.method() == Method::Get {
        return match url.as_str() {
            "/" => reply(r, 200, "text/html; charset=utf-8", UI),
            "/api/db" => reply(r, 200, "application/json", data().json[0].as_str()),
            "/api/talents" => reply(r, 200, "application/json", data().json[2].as_str()),
            "/api/tips" => reply(r, 200, "application/json; charset=utf-8", data().json[1].as_str()),
            "/api/data" => reply(r, 200, "application/json", crate::update::status().to_string()),
            "/api/logs" => reply(r, 200, "application/json", crate::logs::status().to_string()),
            "/api/logs/data" => reply(r, 200, "application/json", crate::logs::data().to_string()),
            "/api/info" => reply(r, 200, "application/json", info().to_string()),
            u if u.starts_with("/api/bulk/") => {
                let job = u[10..].parse::<u64>().ok().and_then(|i| jobs.lock().unwrap().map.get(&i).cloned());
                match job { Some(j) => { let mut v = j.view.lock().unwrap().clone(); if !v.done { v.fights = j.fights.load(Relaxed); v.built = j.built.load(Relaxed) } reply(r, 200, "application/json", serde_json::to_string(&v).unwrap()) } None => reply(r, 404, "application/json", r#"{"error":"no such job"}"#) }
            }
            // /api/swarm/<job>/<leaders already known>: what a search tried since the last time somebody looked
            u if u.starts_with("/api/swarm/") => {
                let mut p = u[11..].split('/').map(|x| x.parse::<u64>().ok());
                let job = p.next().flatten().and_then(|i| jobs.lock().unwrap().map.get(&i).cloned());
                match job {
                    Some(j) => {
                        let (dots, path) = j.show.take(p.next().flatten().unwrap_or(0) as usize);
                        let dots: Vec<Value> = dots.iter().map(|(d, k)| { let mut v = vec![json!((*d as f64 * 100.0).round() / 100.0)]; v.extend(k.iter().map(|x| json!(x))); Value::Array(v) }).collect();
                        let path: Vec<Value> = path.iter().map(|(t, v)| json!({"t": t, "row": v, "keys": keys(&v.gear, &v.talents, &v.apl)})).collect();
                        reply(r, 200, "application/json", json!({"dots": dots, "path": path, "done": j.view.lock().unwrap().done}).to_string())
                    }
                    None => reply(r, 404, "application/json", r#"{"error":"no such job"}"#),
                }
            }
            "/scene.js" => reply(r, 200, "text/javascript; charset=utf-8", SCENE),
            _ => reply(r, 404, "text/plain", "not found"),
        };
    }
    let mut b = String::new();
    if r.as_reader().take(16 << 20).read_to_string(&mut b).is_err() { return reply(r, 400, "text/plain", "unreadable body") }
    let run = || -> Result<Value, String> { match url.as_str() {
        "/api/sim" => sim(&b), "/api/log" => log(&b), "/api/weights" => weights(&b), "/api/rank" => rank(&b), "/api/points" => points(&b), "/api/variants" => variants(&b), "/api/duel" => duel(&b),
        "/api/data/check" => crate::update::check_now(), "/api/data/auto" => crate::update::auto(&b), "/api/data/reset" => crate::update::reset(), "/api/data/verify" => crate::update::compare_with_wowsims(&b), "/api/logs/key" => crate::logs::set_key(&b), "/api/logs/get" => crate::logs::start(&b), "/api/logs/stop" => Ok(crate::logs::stop()), "/api/logs/sim" => crate::logs::simulate(&b), "/api/check" => check(&b), "/api/count" => count(&b), "/api/bulk" => start(&b, jobs),
        u if u.starts_with("/api/stop/") => { if let Some(j) = u[10..].parse::<u64>().ok().and_then(|i| jobs.lock().unwrap().map.get(&i).cloned()) { j.stop.store(true, Relaxed) } Ok(json!({})) }
        _ => Err("not found".into()),
    } };
    match run() { Ok(v) => reply(r, 200, "application/json", v.to_string()), Err(e) => reply(r, 400, "application/json", json!({"error": e}).to_string()) }
}
