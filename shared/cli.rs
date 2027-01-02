//! The program's commands besides the web page: benchmarks, data for the repository, comparisons with wowsims.
use crate::engine::*;
use crate::search::Point;
use crate::stats::*;
use crate::work::now;
use crate::{class, convert, data, presets, search, update};
use std::time::Instant;

fn load(a: Option<&String>) -> Setup {
    let mut s: Setup = match a { Some(p) => serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap(), None => presets::default_setup() };
    if s.apl.is_empty() { s.apl = presets::ADAPTIVE.into() }
    s
}

/// Runs a command. False: it is none of these.
pub fn run(a: &[String]) -> bool {
    match a.get(1).map(|s| s.as_str()) {
        Some("bench") => {
            let s = load(a.get(3));
            let f = Fighter::new(&s).unwrap();
            let r = Ready::new(&f);
            let n: u64 = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(200_000);
            println!("rotation blocks,rows={:?}", f.prog.split().size());
            {
                let t = Instant::now(); let nb = n / 16; let (mut m, mut q) = (0f64, 0f64);
                r.batches(1, 0, nb, |_, x| { m += x as f64; q += (x as f64).powi(2) });
                let el = t.elapsed().as_secs_f64(); let mean = m / nb as f64; let var = q / nb as f64 - mean * mean;
                println!("lanes {:>9.0} it/s/core  dps {:.2}  sd(1 fight) {:.2}  se@{n} {:.4}", (nb * 16) as f64 / el, mean, (var * 16.0).sqrt(), (var / nb as f64).sqrt());
            }
            for exact in [false, true] {
                let t = Instant::now();
                let (mut m, mut q) = (0f64, 0f64);
                let mut add = |x: f32| { let x = x as f64; m += x; q += x * x };
                if exact { let mut d = Detail::default(); let mut by = [0.0; NA]; r.exact(1, 0, n, &mut d, &mut by, &mut add) } else { r.fast(1, 0, n, |_, x| add(x)) }
                let el = t.elapsed().as_secs_f64();
                let (mean, var) = (m / n as f64, q / n as f64 - (m / n as f64).powi(2));
                println!("{} {:>9.0} it/s/core  dps {:.2}  sd {:.2}  se@{n} {:.4}", if exact { "exact" } else { "fast " }, n as f64 / el, mean, var.sqrt(), (var / n as f64).sqrt());
            }
        }
        Some("update") => { // look for newer game data once
            println!("{}", update::once().unwrap_or_else(|e| e));
        }
        Some("take") => { // take [folder]: newer game data for the repository, with what changed; used by GitHub
            match update::take(a.get(2).map_or(class::DATA, |s| s)) { Ok(Some(t)) => print!("{t}"), Ok(None) => println!("nothing new"), Err(e) => { eprintln!("{e}"); std::process::exit(1) } }
        }
        Some("reference") => { // reference [file]: the test characters, simulated again by the newest wowsims
            match update::reference(a.get(2).unwrap_or(&format!("{}/reference.json", class::DATA))) { Ok(t) => println!("{t}"), Err(e) => { eprintln!("{e}"); std::process::exit(1) } }
        }
        Some("speed") => { // speed: fights a second on one core, here and in the newest wowsims
            match update::speed() { Ok(t) => println!("{t}"), Err(e) => { eprintln!("{e}"); std::process::exit(1) } }
        }
        Some("verify") => { // verify [setup.json]: against the newest wowsims release
            match update::verify(a.get(2).map(|_| load(a.get(2)))) {
                Ok(v) => { println!("wowsims {}", v["version"].as_str().unwrap_or("")); for r in v["rows"].as_array().unwrap() { let (x, y) = (r["here"].as_f64().unwrap(), r["there"].as_f64().unwrap()); println!("{:<32} here {x:8.2}  wowsims {y:8.2}  {:+.2}%", r["name"].as_str().unwrap(), (x / y - 1.0) * 100.0) } }
                Err(e) => eprintln!("{e}"),
            }
        }
        Some("convert") => { // convert <wowsims checkout> [folder]: the data files from a checkout
            let b = convert::from_dir(&a[2]).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
            let d = a.get(3).map_or(class::DATA, |s| s.as_str());
            for (n, v) in [("db", b.db), ("tips", b.tips), ("talents", b.talents)] { std::fs::write(format!("{d}/{n}.json"), v.to_string()).unwrap() }
        }
        Some("json") => { // one setup in, one result out, per line; used by the validation scripts
            use std::io::BufRead;
            for l in std::io::stdin().lock().lines() {
                let l = l.unwrap();
                #[derive(serde::Deserialize)] struct Q { #[serde(default)] n: u64, setup: Setup, #[serde(default)] log: bool, /** without the engine that rolls every hit */ #[serde(default)] quick: bool, /** only sixteen fights at a time */ #[serde(default)] only: bool }
                let q: Q = match serde_json::from_str(&l) { Ok(q) => q, Err(e) => { println!("{}", serde_json::json!({"error": e.to_string()})); continue } };
                let f = match Fighter::new(&q.setup) { Ok(f) => f, Err(e) => { println!("{}", serde_json::json!({"error": e})); continue } };
                let r = Ready::new(&f);
                let mut d = Detail::default(); let mut by = [0.0; NA]; let (mut m, mut v) = (0f64, 0f64);
                let (mut fm, mut lm) = (0f64, 0f64);
                if q.n > 0 { if !q.quick && !q.only { r.exact(7, 0, q.n, &mut d, &mut by, |x| { m += x as f64; v += (x as f64).powi(2) }) } if !q.only { r.fast(9, 0, q.n, |_, x| fm += x as f64) } r.batches(9, 0, q.n / 16, |_, x| lm += x as f64) }
                let n = q.n.max(1) as f64;
                let lg: Vec<String> = if q.log { r.log(7, 0).1.iter().map(|x| format!("{:7.2} {}", x.t, x.msg)).collect() } else { vec![] };
                println!("{}", serde_json::json!({"sheet": f.sheet, "dps": m / n, "fast": fm / n, "lanes": lm / (q.n / 16).max(1) as f64, "sd": (v / n - (m / n).powi(2)).max(0.0).sqrt(), "by": ANAME.iter().zip(by).map(|(a, x)| (a.to_string(), x / n)).collect::<std::collections::BTreeMap<_, _>>(),
                    "casts": ANAME.iter().zip(d.casts).map(|(a, x)| (a.to_string(), x as f64 / n)).collect::<std::collections::BTreeMap<_, _>>(), "hits": ANAME.iter().zip(d.hits).map(|(a, x)| (a.to_string(), x as f64 / n)).collect::<std::collections::BTreeMap<_, _>>(), "crits": ANAME.iter().zip(d.crits).map(|(a, x)| (a.to_string(), x as f64 / n)).collect::<std::collections::BTreeMap<_, _>>(),
                    "info": d.info(n, f.dur), "procs": f.proc_names.iter().zip(&d.proc_n).map(|(a, x)| (a.clone(), *x as f64 / n)).collect::<Vec<_>>(), "proc_dps": d.proc_dmg.iter().map(|x| x / n / f.dur).collect::<Vec<_>>(), "buffs": f.buff_names.iter().zip(&d.buff_up).map(|(a, x)| (a.clone(), x / n)).collect::<Vec<_>>(), "log": lg}));
            }
        }
        Some("build") => { let s = load(a.get(2)); let t = Instant::now(); let mut x = 0.0; for _ in 0..20000 { let f = Fighter::new(&s).unwrap(); Ready::new(&f); x += f.ap } println!("{:.2} us per character {x}", t.elapsed().as_secs_f64() * 1e6 / 20000.0) }
        Some("bulk") => {
            // bulk [all|best] : a benchmark of the search on the default character
            let base = load(a.get(3)); let job = search::Job::default();
            let s = search::Search { base: &base, job: &job, seed: 1, keep: 20, goal: 0.1, t0: Instant::now(), rules: None };
            let pool = search::Pool { max_ilvl: 80, phase: 1, ..Default::default() };
            let mut sp = pool.space(&base); sp.free_talents = true;
            for k in 0..NSLOT { println!("{} {}", SLOTS[k], sp.slots[k].len()) }
            let (rows, b) = if a[2] == "all" { for k in 0..NSLOT { let k0 = Point::of(&base).gear[k]; if k < 10 { sp.slots[k].truncate(2); sp.slots[k].push(k0) } else { sp.slots[k].clear() } } now(s.all(&sp, 1024)) } else { now(s.best(&sp, 4096)) }.unwrap();
            for r in search::views(&rows, &b, 10) { println!("{:.2} ±{:.2}  vs base {:+.2} ±{:.2}  vs top {:+.2} ±{:.2} n {} {} {:?}", r.dps, r.se, r.vs_base, r.vs_base_se, r.vs_top, r.vs_top_se, r.fights, r.talents, r.gear.iter().map(|g| data::db().item(g.id).map_or("-".into(), |i| format!("{}+{}", i.n, g.ench))).collect::<Vec<_>>()) }
            let v = job.view.lock().unwrap(); println!("{} total {} s {:.1} fights {} built {}", v.phase, v.total, s.t0.elapsed().as_secs_f64(), job.fights.load(std::sync::atomic::Ordering::Relaxed), job.built.load(std::sync::atomic::Ordering::Relaxed));
        }
        Some("sets") => { // sets [folder]: the best gear for each talent build, with raids and without, for the repository
            use serde_json::{json, Value};
            let of = |s: &Setup, early: bool| -> Result<(Vec<Gear>, f64), String> {
                let q = json!({"setup": s, "mode": "best", "pool": {"phase": 1, "enchants": true, "side": 1, "early": early}, "space": {"slots": vec![Vec::<u8>::new(); NSLOT], "talents": [], "free_talents": false, "apls": presets::ROTATIONS.iter().filter(|r| r.0 != "Simple").map(|r| r.2).collect::<Vec<_>>()}, "fights": 8192});
                let id = crate::api::call("bulk", &q.to_string()).unwrap()?["id"].clone();
                loop {
                    let v = crate::api::call(&format!("bulk/{id}"), "").unwrap()?;
                    if v["done"] == true { if v["error"] != "" { return Err(v["error"].to_string()) } let r = &v["rows"][0]; return Ok((serde_json::from_value(r["gear"].clone()).unwrap(), r["dps"].as_f64().unwrap())) }
                    std::thread::sleep(std::time::Duration::from_millis(50))
                }
            };
            let mut all = serde_json::Map::new();
            for (n, t) in presets::TALENTS {
                let mut s = presets::default_setup(); s.talents = t.into();
                let mut one = serde_json::Map::new();
                for (k, early) in [("bis", false), ("early", true)] {
                    let mut from = s.clone(); if early { for g in &mut from.gear { if data::db().item(g.id).map_or(false, |i| !i.can_get(1, true)) { *g = Gear::default() } } }
                    // the weapons that the build needs, or else the strongest: without one nothing can be tried
                    let pool = search::Pool { phase: 1, side: 1, early, ..Default::default() }; let sp = pool.space(&from);
                    let dps = |g: &Gear| data::db().item(g.id).map_or(0.0, |i| i.dps);
                    for k in [14, 15] { if from.gear[k].id == 0 && (k == 14 || class::DUAL) { let o = from.gear[14].id; if let Some(g) = sp.slots[k].iter().filter(|g| g.id != o).max_by(|a, b| dps(a).total_cmp(&dps(b))) { from.gear[k] = *g } } }
                    let mut g = [Gear::default(); NSLOT]; g.copy_from_slice(&from.gear[..NSLOT]); from.gear = class::arm(g, t, &sp).to_vec();
                    let (g, d) = of(&from, early).unwrap_or_else(|e| { eprintln!("{n}: {e}"); std::process::exit(1) });
                    println!("{n}, {k}: {d:.1} DPS\n  {}", g.iter().filter_map(|g| data::db().item(g.id)).map(|i| i.n.as_str()).collect::<Vec<_>>().join(", "));
                    one.insert(k.into(), Value::Array(g.iter().map(|g| json!([g.id, g.ench, g.sfx])).collect()));
                }
                all.insert(t.into(), Value::Object(one));
            }
            std::fs::write(format!("{}/sets.json", a.get(2).map_or(class::DATA, |s| s)), serde_json::to_string(&all).unwrap().replace("},\"", "},\n\"") + "\n").unwrap();
        }
        Some("simple") => { // simple file.apl [setup.json]: the same rotation with fewer and fewer rules
            let mut base = load(a.get(3)); if let Some(f) = a.get(2) { base.apl = std::fs::read_to_string(f).unwrap() } let job = search::Job::default();
            let s = search::Search { base: &base, job: &job, seed: 1, keep: 50, goal: 0.05, t0: Instant::now(), rules: None };
            let more: Vec<String> = presets::ROTATIONS.iter().map(|r| r.2.to_string()).collect();
            let (rows, b) = now(s.simple(&more, 1024)).unwrap();
            println!("as it was: {:.1}", b.a.mean());
            let also = job.view.lock().unwrap().also.clone();
            println!("with mistakes: {:.1}", also.first().unwrap_or(&0.0));
            for (r, m) in rows.iter().zip(also.iter().skip(1)) { println!("\n{} rules, {:.1}, with mistakes {m:.1}\n{}", r.p.apl.lines().count(), r.a.mean(), r.p.apl) }
            println!("{:.1} s, {} fights", s.t0.elapsed().as_secs_f64(), job.fights.load(std::sync::atomic::Ordering::Relaxed));
        }
        Some("tune") => { // tune file.apl [setup.json]: climbs over the numbers of a rotation
            let mut base = load(a.get(3)); base.apl = std::fs::read_to_string(&a[2]).unwrap(); let job = search::Job::default();
            let s = search::Search { base: &base, job: &job, seed: 1, keep: 5, goal: 0.05, t0: Instant::now(), rules: None };
            let sp = search::Space { free_numbers: true, ..Default::default() };
            let (rows, b) = now(s.best(&sp, 4096)).unwrap();
            for r in search::views(&rows, &b, 5) { println!("{:.2} vs base {:+.2} ±{:.2}\n{}", r.dps, r.vs_base, r.vs_base_se, r.apl.lines().filter(|l| l.starts_with("let") && !l.contains("funded")).collect::<Vec<_>>().join("; ")) }
        }
        Some("rotations") => { // every preset with every talent preset
            for d in [60.0, 180.0, 300.0] { let mut s = load(a.get(2)); s.encounter.duration = d; println!("--- {d} s"); for (t, x) in presets::TALENTS { s.talents = x.into(); for (n, _, r) in presets::ROTATIONS { s.apl = r.into(); let f = Fighter::new(&s).unwrap(); let r = Ready::new(&f); let (mut m, mut c) = (0.0, 0); r.batches(1, 0, 2000, |_, x| { m += x; c += 1 }); println!("{t:<14} {n:<16} {:.2}", m / c as f32) } } }
        }
        Some("prof") => { let s = load(a.get(3)); let f = Fighter::new(&s).unwrap(); let r = Ready::new(&f); let mut m = 0.0; r.fast(1, 0, a[2].parse().unwrap(), |_, x| m += x); println!("{m}") }
        Some("split") => {
            let s = load(a.get(3)); let f = Fighter::new(&s).unwrap(); let r = Ready::new(&f); let n: u64 = a[2].parse().unwrap();
            let mut by = [0.0; NA]; r.fast_split(1, 0, n, &mut by);
            let mut ex = [0.0; NA]; let mut d = Detail::default(); r.exact(1, 0, n, &mut d, &mut ex, |_| {});
            for k in 0..NA { if ex[k] > 0.0 { println!("{:<16} fast {:8.3} exact {:8.3}", ANAME[k], by[k] / n as f64, ex[k] / n as f64) } }
            println!("looks {} idles {}", d.looks as f64/n as f64, d.idles as f64/n as f64);
            println!("total fast {:.3} exact {:.3}", by.iter().sum::<f64>() / n as f64, ex.iter().sum::<f64>() / n as f64);
        }
        Some("logs") => { let s = load(a.get(3)); let f = Fighter::new(&s).unwrap(); let r = Ready::new(&f); for i in 0..a[2].parse::<u64>().unwrap() { println!("== {i}"); for l in r.log(1, i).1 { println!("{:.2} {}", l.t, l.msg) } } }
        _ => return false,
    }
    true
}
