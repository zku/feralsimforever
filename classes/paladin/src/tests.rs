use crate::engine::*;
use crate::presets;
use crate::search::*;
use crate::stats::*;
use crate::work::now;
use std::time::Instant;

fn one(s: &Setup, n: u64) -> f64 { let f = Fighter::new(s).unwrap(); let mut m = 0.0; Ready::new(&f).exact(5, 0, n, &mut Detail::default(), &mut [0.0; NA], |x| m += x as f64); m / n as f64 }
/// Sixteen fights at a time, as everything but the breakdown and the log uses.
fn lanes(s: &Setup, n: u64) -> f64 { let f = Fighter::new(s).unwrap(); let mut m = 0.0; Ready::new(&f).batches(5, 0, n / 16, |_, x| m += x as f64); m / (n / 16) as f64 }
/// A raid's worth of consumables: a flask, strength, attack power, food, a grenade and a sapper charge.
const RAID: [u32; 10] = [13512, 12451, 12460, 8410, 250071, 12217, 18262, 284868, 10646, 12820];
const UNSEALED: &str = presets::TALENTS[0].1;
const SHOCK: &str = presets::TALENTS[1].1;
/// The gear wowsims pairs with the build.
fn dressed(talents: &str) -> Setup {
    let mut s = presets::default_setup(); s.talents = talents.into();
    if talents == SHOCK { s.gear = presets::SETS[1].iter().map(|&(id, ench)| Gear { id, ench, sfx: 0 }).collect() }
    s
}
fn agree(n: &str, s: &Setup, fights: u64, within: f64) { let (a, b) = (lanes(s, fights), one(s, fights)); assert!((a / b - 1.0).abs() < within, "{n}: lanes {a:.2}, one by one {b:.2}") }

/// data/reference.json holds characters simulated by wowsims/forever: random gear, talents, races and lengths.
#[test]
fn agrees_with_wowsims() {
    #[derive(serde::Deserialize)] struct Case { setup: Setup, dps: f64, se: f64 }
    let v: Vec<Case> = serde_json::from_str(crate::class::REFERENCE).unwrap();
    assert!(v.len() > 9);
    let mut sum = 0.0;
    for c in &v {
        let mut s = c.setup.clone(); s.apl = presets::ADAPTIVE.into(); crate::class::as_wowsims(&mut s);
        let d = lanes(&s, 32_000);
        let off = d / c.dps - 1.0;
        sum += off;
        // short fights and little mana make single casts count, and those fall a moment earlier or later
        assert!(off.abs() < 0.012 + 3.5 * c.se / c.dps, "{d:.2} here, {:.2} in wowsims: {} {:?}", c.dps, s.talents, s.gear);
    }
    assert!((sum / v.len() as f64).abs() < 0.003);
}
/// Sixteen fights at a time have to come to the same as one by one, whatever the character, the fight and the player.
#[test]
fn lanes_agree() {
    let mut v: Vec<(String, Setup)> = vec![];
    for (k, (n, t)) in presets::TALENTS.iter().enumerate() {
        for (r, _, x) in presets::ROTATIONS { let mut s = dressed(t); s.apl = x.into(); s.consumes = RAID.into(); s.race = RACES[k % RACES.len()].into(); v.push((format!("{n}, {r}"), s)) }
        let mut s = dressed(t); for m in 0..5 { presets::mistake(&mut s.encounter, m, 2) } v.push((format!("{n}, played badly"), s));
        let mut s = dressed(t); s.encounter.behind = false; s.buffs.sunder = false; s.judge_for = "wisdom".into(); v.push((format!("{n}, in front, no Sunder Armor"), s));
        let mut s = dressed(t); s.encounter.mob_type = 8; s.encounter.duration = 45.0; s.judge_for = "none".into(); v.push((format!("{n}, a short fight against the undead"), s));
        let mut s = dressed(t); s.apl = "judge if not seal.fury\nfury if seal.missing or seal.crusader or echo.righteousness >= 2 and not seal.fury\nrighteousness if echo.fury >= 1 and not seal.righteousness\nstrike".into(); v.push((format!("{n}, Seal of Fury"), s));
    }
    #[derive(serde::Deserialize)] struct Case { setup: Setup }
    for (k, c) in serde_json::from_str::<Vec<Case>>(crate::class::REFERENCE).unwrap().into_iter().enumerate() { let mut s = c.setup; s.apl = presets::ADAPTIVE.into(); v.push((format!("random character {k}"), s)) }
    for (n, s) in v { agree(&n, &s, 48_000, 0.0035) }
}
/// Every item and set with an effect of its own.
#[test]
fn lanes_agree_on_items() {
    let mut s = dressed(UNSEALED); s.consumes = RAID.into();
    for i in crate::data::db().items.iter().filter(|i| !i.fx.is_empty() && i.il >= 60) {
        let Some(k) = (0..NSLOT).rev().find(|k| fits(i, *k)) else { continue };
        let mut x = s.clone(); x.gear[k] = Gear { id: i.id, ench: 0, sfx: 0 };
        if gear_problem(&x).is_some() || Fighter::new(&x).is_err() { continue }
        agree(&i.n, &x, 24_000, 0.006);
    }
}
#[test]
fn mistakes_cost() {
    let worst = presets::LEVELS.len() - 1;
    for t in [UNSEALED, SHOCK] {
        let mut s = dressed(t); s.apl = presets::ROTATIONS[if t == SHOCK { 2 } else { 1 }].2.into();
        let clean = lanes(&s, 32_000);
        for m in 0..=presets::MISTAKES.len() {
            if m < presets::MISTAKES.len() { s.encounter = Encounter::default(); presets::mistake(&mut s.encounter, m, worst) } else { for k in 0..m { presets::mistake(&mut s.encounter, k, worst) } }
            let what = presets::MISTAKES.get(m).unwrap_or(&"everything");
            let a = lanes(&s, 32_000);
            assert!(a < clean + 0.5, "{what}: {a:.2}, flawless {clean:.2}");
        }
    }
}
/// The log and the breakdown hold all of the damage.
#[test]
fn the_log_holds_all_damage() {
    for (_, t) in presets::TALENTS {
        let mut s = dressed(t); s.consumes = RAID.into(); s.race = "Undead".into(); s.encounter.mob_type = 8;
        let f = Fighter::new(&s).unwrap(); let r = Ready::new(&f);
        let (dps, l) = r.log(3, 7);
        let end = l.iter().map(|x| x.t).fold(0.0, f32::max);
        let sum: f64 = l.iter().filter_map(|x| { let m = x.msg.split("  [").next().unwrap(); if m.contains("stack") { None } else { m.rsplit(' ').next()?.parse::<f64>().ok() } }).sum();
        let dur = sum / dps as f64;
        assert!(dur >= end as f64 - 2.0 && (174.0..186.0).contains(&dur), "{t}: the log adds up to a fight of {dur:.1} s");
    }
}
/// A rotation read, with everything that says nothing here left out, and written again plays the same fights.
#[test]
fn rotations_survive_being_written_again() {
    for (_, t) in presets::TALENTS { for (n, _, a) in presets::ROTATIONS {
        let mut s = dressed(t); s.apl = a.into(); s.consumes = RAID.into();
        let was = lanes(&s, 16_000);
        s.apl = crate::simple::again(a, &Fighter::new(&s).unwrap().env).unwrap();
        let is = lanes(&s, 16_000);
        assert!((was - is).abs() < 0.3, "{n}: {was:.2}, then {is:.2} with\n{}", s.apl);
    } }
}
/// Few rules do nearly all that the best rotation does.
#[test]
fn few_rules_are_enough() {
    let mut s = dressed(UNSEALED); s.apl = presets::ROTATIONS[1].2.into();
    let job = Job::default();
    let q = Search { base: &s, job: &job, seed: 1, keep: 50, goal: 0.1, t0: Instant::now(), rules: None };
    let more: Vec<String> = presets::ROTATIONS.iter().map(|r| r.2.to_string()).collect();
    let (rows, b) = now(q.simple(&more, 256)).unwrap();
    let r = rows.iter().find(|r| r.p.apl.lines().count() == 6).expect("six rules");
    assert!(r.a.mean() > b.a.mean() * 0.96, "{:.1} with six rules, {:.1} before", r.a.mean(), b.a.mean());
    assert!(r.p.apl.contains("righteousness") && r.p.apl.contains("echo.command"), "{}", r.p.apl);
}
#[test]
fn fights_end() { let mut s = dressed(UNSEALED); s.consumes = RAID.into(); s.encounter.duration = 400.0; lanes(&s, 40_000); one(&s, 4000); }
/// What each talent build is about shows.
#[test]
fn builds() {
    let with = |t: &str, k: usize| { let mut s = dressed(t); s.apl = presets::ROTATIONS[k].2.into(); lanes(&s, 32_000) };
    assert!(with(UNSEALED, 1) > with(UNSEALED, 5) + 50.0, "changing seals pays with Unsealed Wrath");
    assert!(with(SHOCK, 2) > with(SHOCK, 1) + 30.0, "and not without it");
    // a shield needs a free hand
    let mut s = dressed(UNSEALED); let shield = crate::data::db().items.iter().find(|i| i.wt.as_deref() == Some("Shield") && i.il >= 60).unwrap();
    s.gear[15] = Gear { id: shield.id, ench: 0, sfx: 0 };
    assert!(gear_problem(&s).is_some());
    let one = crate::data::db().items.iter().find(|i| i.hand.as_deref() == Some("1h") && i.il >= 60).unwrap();
    s.gear[14] = Gear { id: one.id, ench: 0, sfx: 0 };
    assert_eq!(gear_problem(&s), None);
}
/// Spell power, strength and hit all count; which of them is worth more depends on the build.
#[test]
fn stats_count() {
    for t in [UNSEALED, SHOCK] {
        let s = dressed(t); let f = Fighter::new(&s).unwrap(); let base = f.ap;
        assert!(base > 1000.0 && f.sp > 50.0, "{base} {}", f.sp);
        let plain = lanes(&s, 64_000);
        let mut x = s.clone(); x.consumes = vec![13512]; let flask = lanes(&x, 64_000);
        x.consumes = vec![12460, 12820]; let ap = lanes(&x, 64_000);
        assert!(flask > plain + 25.0 && ap > plain + 8.0, "{plain:.1} plain, {flask:.1} with 150 spell power, {ap:.1} with 75 attack power");
    }
}
#[test]
fn a_search_finds_both_builds_and_their_rotations() {
    let base = presets::default_setup(); let job = Job::default();
    let s = Search { base: &base, job: &job, seed: 1, keep: 20, goal: 0.3, t0: Instant::now(), rules: None };
    let pool = Pool { max_ilvl: 80, min_ilvl: 66, phase: 1, fixed: (0..NSLOT).filter(|k| *k != 12 && *k != 14).collect(), ..Default::default() };
    let mut sp = pool.space(&base);
    sp.talents = presets::TALENTS.iter().map(|t| t.1.to_string()).collect();
    sp.apls = presets::ROTATIONS.iter().map(|r| r.2.to_string()).collect();
    let (rows, b) = now(s.best(&sp, 256)).unwrap();
    let v = views(&rows, &b, 20);
    assert!(v[0].vs_base > 2.0, "{:.1}", v[0].vs_base);
    assert!(rows.iter().all(|r| r.p.wearable()));
}
#[test]
fn rotation_names() {
    let s = presets::default_setup();
    for (n, _, x) in presets::ROTATIONS { let mut s = s.clone(); s.apl = x.into(); assert!(Fighter::new(&s).is_ok(), "{n}") }
    let mut s = s; s.apl = "shred\n".into();
    assert!(Fighter::new(&s).err().unwrap().contains('1'));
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
