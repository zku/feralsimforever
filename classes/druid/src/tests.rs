use crate::engine::*;
use crate::search::*;
use crate::stats::*;
use crate::{apl, presets};
use std::time::Instant;
use crate::work::now;

fn mean(s: &Setup, batches: u64) -> f64 { let f = Fighter::new(s).unwrap(); let (mut m, mut n) = (0.0, 0.0); Ready::new(&f).batches(5, 0, batches, |_, x| { m += x as f64; n += 1.0 }); m / n }

/// data/reference.json holds characters simulated by wowsims/forever: presets, random gear, talents, races and lengths.
#[test]
fn agrees_with_wowsims() {
    #[derive(serde::Deserialize)] struct Case { setup: Setup, dps: f64, se: f64 }
    let v: Vec<Case> = serde_json::from_str(include_str!("../data/reference.json")).unwrap();
    let mut sum = 0.0;
    for c in &v {
        let mut s = c.setup.clone(); s.apl = presets::ADAPTIVE.into();
        let d = mean(&s, 1000);
        let off = d / c.dps - 1.0;
        sum += off;
        assert!(off.abs() < 0.0025 + 3.5 * c.se / c.dps, "{:.2} here, {:.2} in wowsims: {:?}", d, c.dps, c.setup.gear);
    }
    assert!((sum / v.len() as f64).abs() < 0.002);
}
/// The three engines are three implementations of one fight.
#[test]
fn engines_agree() {
    for (_, t) in presets::TALENTS { for (n, _, r) in presets::ROTATIONS {
        let mut s = presets::default_setup(); s.talents = t.into(); s.apl = r.into(); s.consumes = vec![13452, 250943, 7676, 12662];
        let f = Fighter::new(&s).unwrap(); let r = Ready::new(&f);
        let lanes = mean(&s, 2000);
        let (mut a, mut b) = (0.0, 0.0);
        r.fast(6, 0, 20_000, |_, x| a += x as f64 / 20_000.0);
        r.exact(7, 0, 40_000, &mut Detail::default(), &mut [0.0; NA], |x| b += x as f64 / 40_000.0);
        assert!((lanes / a - 1.0).abs() < 0.0015, "{n}: lanes {lanes:.2} scalar {a:.2}");
        assert!((a / b - 1.0).abs() < 0.0025, "{n}: expected {a:.2} rolled {b:.2}");
    } }
}
/// A rotation read, with everything that says nothing here left out, and written again plays the same fights.
#[test]
fn rotations_survive_being_written_again() {
    for (_, t) in presets::TALENTS { for (n, _, a) in presets::ROTATIONS {
        let mut s = presets::default_setup(); s.talents = t.into(); s.apl = a.into(); s.consumes = vec![7676, 12662];
        let was = mean(&s, 200);
        s.apl = crate::simple::again(a, &Fighter::new(&s).unwrap().env).unwrap();
        let is = mean(&s, 200);
        assert!((was - is).abs() < 0.3, "{n}: {was:.2}, then {is:.2} with\n{}", s.apl);
    } }
}
/// Nine rules are enough for nearly all the DPS of the tuned rotation, which has seventeen.
#[test]
fn few_rules_are_enough() {
    let mut base = presets::default_setup(); base.apl = presets::ROTATIONS[0].2.into(); base.consumes = vec![7676, 12662];
    let job = Job::default();
    let s = Search { base: &base, job: &job, seed: 3, keep: 50, goal: 0.1, t0: Instant::now(), rules: None };
    let (rows, was) = now(s.simple(&[], 512)).unwrap();
    let nine = rows.iter().find(|r| r.p.apl.lines().count() <= 9).unwrap();
    assert!(nine.a.mean() > 0.992 * was.a.mean(), "{:.1} of {:.1} with\n{}", nine.a.mean(), was.a.mean(), nine.p.apl);
    assert!(rows.windows(2).all(|w| w[0].p.apl.lines().count() > w[1].p.apl.lines().count()) && job.view.lock().unwrap().also.len() == rows.len() + 1);
}
/// Explosives and the Manual Crowd Pummeler at the pull: the same in all three engines, and worth what wowsims 1.0.167 gives.
#[test]
fn explosives_and_the_pummeler() {
    let run = |bombs: &[u32], pummeler: bool, d: f64| {
        let mut s: Setup = serde_json::from_str::<serde_json::Value>(crate::class::REFERENCE).unwrap().as_array().unwrap().iter().map(|c| serde_json::from_value::<Setup>(c["setup"].clone()).unwrap()).find(|s| s.gear[14].id == 19323 && s.gear[0].id == 226792).unwrap();
        s.apl = presets::ADAPTIVE.into(); s.encounter.duration = d; s.consumes = bombs.to_vec(); s.pummeler = pummeler;
        let f = Fighter::new(&s).unwrap(); let r = Ready::new(&f);
        let lanes = mean(&s, 4000);
        let (mut a, mut b) = (0.0, 0.0);
        r.fast(6, 0, 40_000, |_, x| a += x as f64 / 40_000.0);
        r.exact(7, 0, 40_000, &mut Detail::default(), &mut [0.0; NA], |x| b += x as f64 / 40_000.0);
        assert!((lanes / a - 1.0).abs() < 0.0015 && (a / b - 1.0).abs() < 0.0025, "lanes {lanes:.2} scalar {a:.2} rolled {b:.2}");
        lanes
    };
    for (d, sapper, dynamite, pummeler) in [(60.0, 10.1, 8.2, 15.7), (180.0, 3.2, 7.1, 6.7)] {
        let base = run(&[], false, d);
        for (what, got, there) in [("sapper", run(&[10646], false, d), sapper), ("dynamite", run(&[260814], false, d), dynamite), ("pummeler", run(&[], true, d), pummeler)] {
            assert!((got - base - there).abs() < 2.0, "{what} over {d} s: {:.1}, wowsims {there}", got - base);
        }
    }
}
/// The same mistakes in all three, one kind at a time and all together; and every kind costs DPS.
#[test]
fn mistakes_agree() {
    let n = presets::LEVELS.len() - 1;
    for (k, (_, t)) in presets::TALENTS.iter().enumerate() {
        let mut s = presets::default_setup(); s.talents = (*t).into(); s.apl = presets::ROTATIONS[k].2.into(); s.encounter.behind = k != 1;
        let clean = mean(&s, 2000);
        for m in 0..=presets::MISTAKES.len() {
            if m < presets::MISTAKES.len() { s.encounter = Encounter { behind: s.encounter.behind, ..Default::default() }; presets::mistake(&mut s.encounter, m, n) } else { for j in 0..m { presets::mistake(&mut s.encounter, j, n) } }
            let what = presets::MISTAKES.get(m).unwrap_or(&"everything");
            let f = Fighter::new(&s).unwrap(); let r = Ready::new(&f);
            let lanes = mean(&s, 2000);
            let (mut a, mut b) = (0.0, 0.0);
            r.fast(6, 0, 20_000, |_, x| a += x as f64 / 20_000.0);
            r.exact(7, 0, 40_000, &mut Detail::default(), &mut [0.0; NA], |x| b += x as f64 / 40_000.0);
            assert!((lanes / a - 1.0).abs() < 0.0020, "{what}: lanes {lanes:.2} scalar {a:.2}");
            assert!((a / b - 1.0).abs() < 0.0025, "{what}: expected {a:.2} rolled {b:.2}");
            assert!(lanes < clean, "{what}: {lanes:.2}, flawless {clean:.2}");
        }
    }
}
#[test]
fn rotation_errors_name_the_line() {
    let e = apl::Env::default();
    assert!(apl::compile("shred\nbite if cpp > 3", &e).unwrap_err().starts_with("line 2"));
    assert!(apl::compile("hug if cp > 3", &e).is_err());
    assert!(apl::compile("shred if energy > cp", &e).is_err());
}
#[test]
fn talent_builds() {
    for (_, t) in presets::TALENTS { let b = Talents::parse(t).0; assert!(legal(&b)); assert_eq!(show(&b), *t); assert!(talent_moves(t, false).iter().all(|m| legal(&Talents::parse(m).0))) }
    assert!(!legal(&Talents::parse("-00000000000000000001").0));
}
/// The climb must reach what a race of every combination finds.
#[test]
fn climb_finds_the_best_combination() {
    let base = presets::default_setup();
    let mut sp = Pool { max_ilvl: 66, min_ilvl: 63, phase: 1, ..Default::default() }.space(&base);
    let b = Point::of(&base);
    for k in 0..NSLOT { sp.slots[k].truncate(2); if k > 7 && k != 12 { sp.slots[k].clear() } else { sp.slots[k].push(b.gear[k]) } }
    let run = |climb: bool| { let job = Job::default(); let s = Search { base: &base, job: &job, seed: 3, keep: 10, goal: 0.1, t0: Instant::now(), rules: None }; let r = if climb { now(s.best(&sp, 1024)) } else { now(s.all(&sp, 1024)) }.unwrap(); (r.0[0].a.mean(), r.0[0].p.clone()) };
    let (a, b) = (run(false), run(true));
    assert!(b.0 > a.0 - 0.3, "every combination {:.2}, climb {:.2}", a.0, b.0);
}
/// Between a Claw cat and a Shred cat lies a valley: a search that starts as one has to find the other.
/// Low item levels are no reason to leave an item out: druids raid with this idol, and it makes Shifting Power 40 mana cheaper.
#[test]
fn low_items_are_there() {
    let d = crate::data::data();
    for id in [263411, 9449] { assert!(d.db.item(id).is_some(), "item {id} is missing") }
    let cost = |id| { let mut s = presets::default_setup(); s.gear[16] = Gear { id, ench: 0, sfx: 0 }; Fighter::new(&s).unwrap().env.shift_mana };
    assert!((0.0..=40.0).contains(&(cost(0) - cost(263411))) && cost(0) > cost(263411) + 20.0, "{} and {}", cost(0), cost(263411));
}
#[test]
fn climb_leaves_the_claw_build() {
    let mut base = presets::default_setup();
    base.talents = presets::TALENTS[1].1.into();
    base.apl = presets::ROTATIONS.iter().find(|r| r.0 == "Method: Claw").unwrap().2.into();
    base.gear[16] = Gear { id: 22397, ench: 0, sfx: 0 };
    let mut sp = Space { free_talents: true, apls: presets::ROTATIONS.iter().map(|r| r.2.to_string()).collect(), ..Default::default() };
    sp.slots[16] = [22397, 220606, 278969].iter().map(|&id| Gear { id, ench: 0, sfx: 0 }).collect();
    let job = Job::default();
    let s = Search { base: &base, job: &job, seed: 3, keep: 10, goal: 0.1, t0: Instant::now(), rules: None };
    let r = now(s.best(&sp, 1024)).unwrap().0;
    let mut shred = presets::default_setup(); shred.talents = presets::TALENTS[2].1.into(); shred.gear[16].id = 278969;
    assert!(r[0].a.mean() > mean(&shred, 1000) + 5.0, "stuck at {:.1}", r[0].a.mean());
}
/// Any one talent, and any two, can be asked for on top of any build, unless they cannot be learned together.
#[test]
fn builds_are_fitted_to_the_rules() {
    let all: Vec<(usize, usize, u8)> = trees().iter().enumerate().flat_map(|(t, x)| x.t.iter().enumerate().map(move |(k, y)| (t, k, y.m as u8))).collect();
    for (_, t) in presets::TALENTS { for (n, &(u, k, m)) in all.iter().enumerate() {
        for must in [vec![(u, k, m, m)], vec![(u, k, 0, 0)], vec![(u, k, m, m), { let x = all[(n + 7) % all.len()]; (x.0, x.1, 1, x.2) }]] {
            let r = crate::must::Must { talents: must.clone(), ..Default::default() };
            match r.builds(t) { Ok(v) => assert!(!v.is_empty() && v.iter().all(|b| legal(&Talents::parse(b).0) && r.talents_ok(b)), "{must:?}"), Err(e) => assert!(must.len() > 1, "{must:?}: {e}") }
        }
    } }
    // the best build has no Feral Swiftness: two points there cost it two useful ones at most
    let best = "050022-55000032023012125001-055";
    let v = crate::must::Must { talents: vec![(1, 2, 2, 2)], ..Default::default() }.builds(best).unwrap();
    let useful = |b: &str| { let b = Talents::parse(b).0; (0..3).map(|t| USEFUL[t].iter().map(|&k| b[t][k] as i32).sum::<i32>()).sum::<i32>() };
    assert!(v.len() > 5 && useful(best) - useful(&v[0]) <= 2);
}
fn found(q: serde_json::Value) -> serde_json::Value {
    let id = crate::api::call("bulk", &q.to_string()).unwrap().unwrap()["id"].clone();
    loop { let v = crate::api::call(&format!("bulk/{id}"), "").unwrap().unwrap(); if v["done"] == true { return v } std::thread::sleep(std::time::Duration::from_millis(20)) }
}
/// A resistance counts from items, random suffixes, sets and enchants, and a search finds it among the enchants alone.
#[test]
fn resistances_can_be_asked_for() {
    use serde_json::json;
    let base = presets::default_setup();
    let fire = |s: &Setup| Fighter::new(s).unwrap().sheet.resist[1];
    let had = fire(&base);
    let mut s = base.clone();
    let cloak = crate::data::db().items.iter().find(|i| i.s == "back" && i.sfx.iter().any(|x| x.2.fire > 0.0)).unwrap();
    let x = cloak.sfx.iter().find(|x| x.2.fire > 0.0).unwrap();
    s.gear[3] = Gear::default();
    let bare = fire(&s);
    s.gear[3] = Gear { id: cloak.id, ench: 2619, sfx: x.0 };
    assert_eq!(fire(&s), bare + cloak.st.fire + x.2.fire + 15.0);
    let ask = |least: f64| found(json!({"setup": base, "mode": "picked", "pool": {"fixed": (0..NSLOT).collect::<Vec<_>>(), "enchants": true, "phase": 1}, "space": {"slots": vec![Vec::<u32>::new(); NSLOT], "talents": [], "apls": [], "free_talents": false, "free_numbers": false}, "fights": 4096, "must": {"stats": [["fire", least]]}}));
    let r = ask(had + 50.0);
    assert_eq!(r["error"], "");
    for r in r["rows"].as_array().unwrap() {
        let mut s = base.clone(); s.gear = serde_json::from_value(r["gear"].clone()).unwrap();
        let ids = |s: &Setup| { let mut v: Vec<u32> = s.gear.iter().map(|g| g.id).collect(); v.sort(); v };
        assert!(fire(&s) >= had + 50.0 && ids(&s) == ids(&base), "{} of {}, {:?}", fire(&s), had + 50.0, s.gear);
    }
    assert!(ask(had + 400.0)["error"].as_str().unwrap().contains("Fire Resistance"));
}
/// With rules, the climb still finds what trying everything finds, and everything it shows keeps them.
#[test]
fn rules_are_kept() {
    use serde_json::json;
    let base = presets::default_setup();
    let mut sp = Pool { max_ilvl: 66, min_ilvl: 60, phase: 1, enchants: false, also: 1, ..Default::default() }.space(&base);
    let b = Point::of(&base);
    // a few plain items with different amounts of Stamina in seven slots
    let sta = |g: &Gear| crate::data::db().item(g.id).map_or(0.0, |i| i.st.sta);
    for k in 0..NSLOT { if [0, 2, 4, 5, 7, 8, 10, 11].contains(&k) { sp.slots[k].retain(|g| g.sfx == 0); sp.slots[k].sort_by(|a, b| sta(b).total_cmp(&sta(a))); let n = sp.slots[k].len(); let v: Vec<Gear> = [0, n / 2].iter().filter_map(|&i| sp.slots[k].get(i).copied()).collect(); sp.slots[k] = v; sp.slots[k].push(b.gear[k]) } else { sp.slots[k].clear() } }
    let ring = sp.slots[10][0].id;
    let have = Fighter::new(&base).unwrap().sheet.sta;
    let ask = |mode: &str, must: &serde_json::Value| found(json!({"setup": base, "mode": mode, "space": {"slots": sp.slots.iter().map(|v| v.iter().map(|g| json!({"id": g.id, "ench": g.ench, "sfx": g.sfx})).collect::<Vec<_>>()).collect::<Vec<_>>(), "talents": [], "apls": [], "free_talents": false, "free_numbers": false},
        "pool": {"fixed": (0..NSLOT).collect::<Vec<_>>(), "enchants": false}, "fights": 16384, "must": must}));
    for must in [json!({}), json!({"items": [ring]}), json!({"stats": [["sta", have + 40.0]]}), json!({"stats": [["sta", have + 25.0], ["hit", 5.0]], "talents": [[1, 2, 2, 2]]}), json!({"items": [ring], "enchants": [[9, 911]], "stats": [["sta", have + 15.0]]})] {
        let (all, climb) = (ask("all", &must), ask("best", &must));
        assert_eq!((&all["error"], &climb["error"]), (&json!(""), &json!("")), "{must}");
        let (a, c) = (all["rows"][0]["dps"].as_f64().unwrap(), climb["rows"][0]["dps"].as_f64().unwrap());
        if std::env::var("SHOW").is_ok() { eprintln!("{must}: every combination {a:.2}, climb {c:.2}; misses {}", all["missing"]) }
        assert!(c > a - 0.4, "{must}: every combination {a:.2}, climb {c:.2}");
        let m: crate::must::Must = serde_json::from_value(must.clone()).unwrap();
        for r in all["rows"].as_array().unwrap().iter().chain(climb["rows"].as_array().unwrap()) {
            let mut s = base.clone(); s.gear = serde_json::from_value(r["gear"].clone()).unwrap(); s.talents = r["talents"].as_str().unwrap().into();
            let miss = m.missing(&Point::of(&s), &Fighter::new(&s).unwrap().sheet);
            assert!(miss.is_empty(), "{must}: {miss:?}");
        }
    }
    // rules that contradict each other or what is kept are named before anything starts
    let start = |fixed: Vec<usize>, must: serde_json::Value| crate::api::call("count", &json!({"setup": base, "mode": "best", "pool": {"fixed": fixed, "phase": 1}, "must": must}).to_string()).unwrap();
    assert!(start(vec![14], json!({"items": [266153]})).unwrap_err().contains("keep"));
    assert!(start(vec![10, 11], json!({"items": [ring]})).unwrap_err().contains("keep"));
    assert!(start(vec![10], json!({"items": [ring]})).is_ok());
    assert!(start(vec![], json!({"items": [266153, 278202]})).is_err());
    let v = ask("best", &json!({"stats": [["sta", 5000.0]]}));
    assert!(v["error"].as_str().unwrap().contains("Stamina"), "{}", v["error"]);
}
/// Impossible characters are named and refused, never simulated and never a crash.
#[test]
fn impossible_builds_are_refused() {
    let ok = presets::TALENTS[0].1;
    assert_eq!(talent_problem(ok), None);
    assert_eq!(talent_problem(""), None);
    for bad in ["999-9", "0-00000000000000000001", "050022-55000032023012125001-055555", "050021-532000321230121250010000001-055", "050021-532x", "1-1-1-1", "0-05000000000100"] { assert!(talent_problem(bad).is_some(), "{bad}") }
    let mut s = presets::default_setup();
    s.talents = "999-9".into();
    assert!(Fighter::new(&s).is_err());
    // a search handed an impossible build leaves it out
    let base = presets::default_setup();
    let sp = Space { talents: vec![ok.into(), "-55555555555555555555-".into(), "0-00000000000000000001".into()], ..Default::default() };
    let job = Job::default();
    let s = Search { base: &base, job: &job, seed: 3, keep: 10, goal: 0.1, t0: Instant::now(), rules: None };
    for r in [now(s.all(&sp, 16)).unwrap().0, now(s.best(&Space { free_talents: true, ..sp.clone() }, 64)).unwrap().0] { assert!(!r.is_empty() && r.iter().all(|r| talent_problem(&r.p.tal).is_none())) }
    let mut g = presets::default_setup();
    assert_eq!(gear_problem(&g), None);
    g.gear[13] = g.gear[12];
    assert!(gear_problem(&g).is_some());
}
/// What stacks and what does not, as wowsims/forever has it. Strength, Agility, attack power in Cat Form.
#[test]
fn stacking() {
    let sheet = |cons: &[u32], b: &dyn Fn(&mut Buffs)| { let mut s = presets::default_setup(); s.consumes = cons.to_vec(); b(&mut s.buffs); let f = Fighter::new(&s).unwrap().sheet; (f.str, f.agi, f.ap) };
    let none = |_: &mut Buffs| {};
    // compared with each other, not with fixed numbers: an update of the game data may change those
    let (bare, goose, juju) = (sheet(&[], &none), sheet(&[13452], &none), sheet(&[12451], &none));
    assert!(goose.1 > bare.1 + 20.0 && goose.0 == bare.0 && juju.0 > bare.0 + 20.0 && juju.1 == bare.1);
    assert_eq!(sheet(&[13452, 10309], &none), goose); // a scroll of Agility adds nothing to it
    assert_eq!(sheet(&[13452, 250351], &none).1, goose.1); // nor does a second crit elixir
    assert_eq!(sheet(&[20452, 250072], &none), sheet(&[20452], &none)); // two meals are one Well Fed buff
    let spirit = |cons: &[u32]| { let mut s = presets::default_setup(); s.consumes = cons.to_vec(); Fighter::new(&s).unwrap().sheet.spi };
    assert_eq!(spirit(&[20452, 249876]), spirit(&[])); // and a drink is one of them
    assert!(spirit(&[249876]) > spirit(&[]));
    assert!((sheet(&[13452, 8412], &none).1 - goose.1 - (sheet(&[8412], &none).1 - bare.1)).abs() <= 1.0); // Ground Scorpok Assay adds its full 25 Agility on top, times Kings
    assert_eq!(sheet(&[8412, 8410], &none), sheet(&[8412], &none)); // but only one of the Blasted Lands potions counts
    let with = |cons: &[u32], mob: u32| { let mut s = presets::default_setup(); s.consumes = cons.to_vec(); s.encounter.mob_type = mob; mean(&s, 500) };
    assert!(with(&[250955], 1) > with(&[], 1) + 5.0 && (with(&[250955], 2) - with(&[], 2)).abs() < 0.05); // Beast Slaying: beasts only
    assert!((with(&[12217], 0) - with(&[12217, 250072, 249876], 0)).abs() > 5.0 && with(&[12217], 0) > with(&[], 0) + 1.0); // the chili goes beside food
    assert_eq!(sheet(&[12451, 10310], &none), juju); // Juju Power over the Strength scroll
    assert_eq!(sheet(&[], &|b| { b.lodestone = true; b.furious_howl = true; b.sharpening_wheel = true; b.enchanted_lute = true }), bare);
    let stone = sheet(&[], &|b| { b.lodestone = true; b.might = false });
    assert!(stone.2 < bare.2 && stone.2 > sheet(&[], &|b| b.might = false).2); // the weaker of the pair, but better than none
    let dps = |b: &dyn Fn(&mut Buffs)| { let mut s = presets::default_setup(); b(&mut s.buffs); mean(&s, 500) };
    let (ff, cor, both) = (dps(&|b| b.faerie_fire = true), dps(&|b| b.curse_of_recklessness = true), dps(&|b| { b.faerie_fire = true; b.curse_of_recklessness = true }));
    assert!((ff - cor).abs() < 1e-3 && (ff - both).abs() < 1e-3);
}

/// The short names mean what they stand for, and the old name for the time left still works.
#[test]
fn rotation_names() {
    let dps = |a: &str| { let mut s = presets::default_setup(); s.apl = a.into(); let f = Fighter::new(&s).unwrap(); let mut v = vec![]; Ready::new(&f).batches(1, 0, 8, |_, x| v.push(x)); v };
    assert_eq!(dps("ff if ff.missing\nrip if cp >= 5 and rip.missing and fight.left > 8\nrake if rake.missing\ninnervate if mana.missing >= 1500\nshift if energy < 50\nshred"),
        dps("ff if ff.remains <= 0\nrip if cp >= 5 and rip.down >= 0 and left > 8\nrake if rake.down >= 0\ninnervate if mana.max - mana >= 1500\nshift if energy < 50\nshred"));
}

/// Head to head adds up the damage in a fight's log: nothing may be missing from it.
#[test]
fn the_log_holds_all_damage() {
    for (n, tal) in presets::TALENTS { for apl in [presets::ADAPTIVE, presets::ROTATIONS[3].2] {
        let mut s = presets::default_setup(); s.talents = tal.into(); s.apl = apl.into(); s.consumes = vec![13452, 250943, 7676, 12662]; s.encounter.variation = 0.0;
        // a proc that hits and one that bleeds
        s.gear[14] = Gear { id: 279953, ..s.gear[14] };
        if crate::data::db().item(279953).is_none() { s.gear[14] = Gear { id: 12791, ench: 0, sfx: 0 } }
        let f = Fighter::new(&s).unwrap(); let r = Ready::new(&f);
        for i in 0..20 {
            let (dps, l) = r.log(3, i);
            let sum: f64 = l.iter().filter(|x| !x.msg.starts_with("Rip applied")).map(|x| { let m = x.msg.split("  [").next().unwrap(); m.rsplit(' ').next().and_then(|w| w.parse::<f64>().ok()).unwrap_or(0.0) }).sum();
            assert!((sum / (dps as f64 * s.encounter.duration) - 1.0).abs() < 0.002, "{n}: {sum} in the log, {} dealt", dps as f64 * s.encounter.duration);
        }
    } }
}
/// The sets that the page starts with: for every build one, complete, allowed, and without raids where it says so.
#[test]
fn sets_can_be_worn() {
    let all = presets::sets();
    for (n, t) in presets::TALENTS { for (k, early) in [("bis", false), ("early", true)] {
        let mut s = presets::default_setup(); s.talents = t.into();
        s.gear = serde_json::from_value::<Vec<(u32, u32, u32)>>(all[t][k].clone()).unwrap_or_else(|e| panic!("{n}, {k}: {e}; run `feralsim <class> sets`")).into_iter().map(|(id, ench, sfx)| Gear { id, ench, sfx }).collect();
        // new game data can take an item away; the page copes with that
        for g in &s.gear { if let Some(i) = crate::data::db().item(g.id) { assert!(i.can_get(1, early), "{n}, {k}: {}", i.n) } }
        if s.gear.iter().all(|g| g.id == 0 || crate::data::db().item(g.id).is_some()) { assert_eq!(gear_problem(&s), None, "{n}, {k}") }
    } }
}
