use crate::engine::*;
use crate::presets;
use crate::search::*;
use crate::stats::*;
use crate::work::now;
use std::time::Instant;

fn fast(s: &Setup, n: u64) -> f64 { let f = Fighter::new(s).unwrap(); let mut m = 0.0; Ready::new(&f).fast(5, 0, n, |_, x| m += x as f64); m / n as f64 }
/// Sixteen fights at a time, as everything but the breakdown and the log uses.
fn lanes(s: &Setup, n: u64) -> f64 { let f = Fighter::new(s).unwrap(); let mut m = 0.0; Ready::new(&f).batches(5, 0, n / 16, |_, x| m += x as f64); m / (n / 16) as f64 }
fn exact(s: &Setup, n: u64) -> f64 { let f = Fighter::new(s).unwrap(); let mut m = 0.0; Ready::new(&f).exact(6, 0, n, &mut Detail::default(), &mut [0.0; NA], |x| m += x as f64); m / n as f64 }
/// A raid's worth of consumables.
const RAID: [u32; 13] = [13452, 247755, 12451, 12460, 8412, 250072, 12217, 18262, 250943, 274275, 7676, 10646, 18641];
/// The weapons each of the builds wants.
fn armed(talents: &str) -> Setup {
    let mut s = presets::default_setup(); s.talents = talents.into();
    let t = Talents::parse(talents);
    if t.a(16) > 0.0 { s.gear[14] = Gear { id: 278461, ench: 1900, sfx: 0 }; s.gear[15] = Gear { id: 12590, ench: 2564, sfx: 0 } } else if t.c(3) > 0.0 { s.gear[14] = Gear { id: 272596, ench: 1900, sfx: 0 } }
    s
}

/// data/reference.json holds characters simulated by wowsims/forever: random gear, talents, races and lengths.
#[test]
fn agrees_with_wowsims() {
    #[derive(serde::Deserialize)] struct Case { setup: Setup, dps: f64, se: f64 }
    let v: Vec<Case> = serde_json::from_str(crate::class::REFERENCE).unwrap();
    assert!(v.len() > 9);
    let mut sum = 0.0;
    for c in &v {
        let mut s = c.setup.clone(); s.apl = presets::ADAPTIVE.into(); crate::class::as_wowsims(&mut s);
        let d = fast(&s, 16_000);
        let off = d / c.dps - 1.0;
        sum += off;
        assert!(off.abs() < 0.005 + 3.5 * c.se / c.dps, "{d:.2} here, {:.2} in wowsims: {} {:?}", c.dps, s.talents, s.gear);
    }
    assert!((sum / v.len() as f64).abs() < 0.0025);
}
/// Sixteen fights at a time have to come to the same as one by one, whatever the character, the fight and the player.
#[test]
fn lanes_agree() {
    let mut v: Vec<(String, Setup)> = vec![];
    for (k, (n, t)) in presets::TALENTS.iter().enumerate() {
        for (r, _, x) in presets::ROTATIONS { let mut s = armed(t); s.apl = x.into(); s.consumes = RAID.into(); s.race = RACES[k % RACES.len()].into(); v.push((format!("{n}, {r}"), s)) }
        let mut s = armed(t); presets::mistake(&mut s.encounter, 5, 3); for m in 0..5 { presets::mistake(&mut s.encounter, m, 2) } v.push((format!("{n}, played badly"), s));
        let mut s = armed(t); s.encounter.behind = false; s.buffs.sunder = false; s.stealth = true; s.race = "Gnome".into(); s.apl = format!("expose_armor if expose.remains = 0 and cp >= 3\n{}", presets::ADAPTIVE); v.push((format!("{n}, in front, no Sunder Armor"), s));
        let mut s = armed(t); s.encounter.bleed_immune = true; s.encounter.duration = 45.0; s.poisons = [DEADLY_4, DEADLY_4]; v.push((format!("{n}, a short fight without bleeds"), s));
    }
    #[derive(serde::Deserialize)] struct Case { setup: Setup }
    for (k, c) in serde_json::from_str::<Vec<Case>>(crate::class::REFERENCE).unwrap().into_iter().enumerate() { let mut s = c.setup; s.apl = presets::ADAPTIVE.into(); v.push((format!("random character {k}"), s)) }
    for (n, s) in v { let (a, b) = (lanes(&s, 32_000), fast(&s, 32_000)); assert!((a / b - 1.0).abs() < 0.002, "{n}: lanes {a:.2}, one by one {b:.2}") }
}
/// Every item and set with an effect of its own.
#[test]
fn lanes_agree_on_items() {
    let d = crate::data::db();
    let mut s = armed(presets::TALENTS[0].1); s.consumes = RAID.into();
    for i in d.items.iter().filter(|i| !i.fx.is_empty() && i.il >= 60) {
        let Some(k) = (0..NSLOT).rev().find(|k| fits(i, *k)) else { continue };
        let mut x = s.clone(); x.gear[k] = Gear { id: i.id, ench: 0, sfx: 0 };
        if gear_problem(&x).is_some() || Fighter::new(&x).is_err() { continue }
        let (a, b) = (lanes(&x, 8000), fast(&x, 8000));
        assert!((a / b - 1.0).abs() < 0.004, "{}: lanes {a:.2}, one by one {b:.2}", i.n);
    }
}
/// Rolled hits and expected hits are two ways to count the same fight.
#[test]
fn engines_agree() {
    for (n, t) in presets::TALENTS { for (r, _, x) in presets::ROTATIONS {
        let mut s = armed(t); s.apl = x.into(); s.consumes = RAID.into();
        let (a, b) = (fast(&s, 20_000), exact(&s, 30_000));
        assert!(a > 250.0, "{n}, {r}: {a:.1}"); // some are meant for other talents
        assert!((a / b - 1.0).abs() < 0.0025, "{n}, {r}: expected {a:.2} rolled {b:.2}");
    } }
}
#[test]
fn mistakes_cost() {
    let worst = presets::LEVELS.len() - 1;
    for t in [presets::TALENTS[0].1, presets::TALENTS[3].1, presets::TALENTS[5].1] {
        let mut s = armed(t); let clean = fast(&s, 20_000);
        for m in 0..=presets::MISTAKES.len() {
            if m < presets::MISTAKES.len() { s.encounter = Encounter::default(); presets::mistake(&mut s.encounter, m, worst) } else { for k in 0..m { presets::mistake(&mut s.encounter, k, worst) } }
            let what = presets::MISTAKES.get(m).unwrap_or(&"everything");
            let (a, b) = (fast(&s, 20_000), exact(&s, 40_000));
            assert!((a / b - 1.0).abs() < 0.0025, "{what}: expected {a:.2} rolled {b:.2}");
            assert!(a < clean + 0.5, "{what}: {a:.2}, flawless {clean:.2}");
        }
    }
}
/// The log and the breakdown hold all of the damage.
#[test]
fn the_log_holds_all_damage() {
    for (_, t) in presets::TALENTS {
        let mut s = armed(t); s.consumes = RAID.into(); s.race = "Undead".into();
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
        let mut s = armed(t); s.apl = a.into(); s.consumes = RAID.into();
        let was = fast(&s, 6400);
        s.apl = crate::simple::again(a, &Fighter::new(&s).unwrap().env).unwrap();
        let is = fast(&s, 6400);
        assert!((was - is).abs() < 0.3, "{n}: {was:.2}, then {is:.2} with\n{}", s.apl);
    } }
}
/// A trinket or potion that comes off its cooldown must not be pressed for ever.
#[test]
fn fights_end() { let mut s = armed(presets::TALENTS[0].1); s.consumes = RAID.into(); s.encounter.duration = 400.0; fast(&s, 40_000); }
#[test]
fn weapons() {
    let s = presets::default_setup();
    let sword = Gear { id: 278218, ench: 1900, sfx: 0 };
    let with = |a: Gear, b: Gear| { let mut x = s.clone(); x.gear[14] = a; x.gear[15] = b; gear_problem(&x) };
    assert_eq!(with(sword, sword), None, "the same sword in both hands");
    assert!(with(Gear { id: 12590, ench: 0, sfx: 0 }, Gear { id: 12590, ench: 0, sfx: 0 }).is_some(), "a unique dagger twice");
    // Mutilate and Backstab need daggers
    let mut x = armed(presets::TALENTS[3].1); let good = fast(&x, 4000); x.gear[15] = sword; assert!(fast(&x, 4000) < 0.8 * good);
    // the poisons that suit a build are found without help
    for (n, t) in presets::TALENTS { let mut x = armed(t); let auto = fast(&x, 20_000); for p in [[INSTANT, DEADLY_4], [DEADLY_4, INSTANT], [INSTANT, INSTANT], [DEADLY_4, DEADLY_4], [1, 1]] { x.poisons = p; let d = fast(&x, 20_000); assert!(d < auto + 1.5, "{n}: {d:.1} with {p:?}, {auto:.1} without choosing") } }
}
#[test]
fn a_search_finds_weapons_for_every_build() {
    let base = presets::default_setup(); let job = Job::default();
    let s = Search { base: &base, job: &job, seed: 1, keep: 20, goal: 0.3, t0: Instant::now(), rules: None };
    let pool = Pool { max_ilvl: 80, min_ilvl: 66, phase: 1, fixed: (0..NSLOT).filter(|k| *k != 14 && *k != 15).collect(), ..Default::default() };
    let mut sp = pool.space(&base);
    for k in [14, 15] { for g in &sp.slots[k] { assert!(crate::data::db().enchant(g.ench, "weapon").map_or(true, |e| e.two == 0), "a two-hand enchant on a one-hander"); } }
    sp.talents = presets::TALENTS.iter().map(|t| t.1.to_string()).collect();
    let (rows, b) = now(s.best(&sp, 256)).unwrap();
    let v = views(&rows, &b, 20);
    assert!(v[0].vs_base > 50.0, "{:.1}", v[0].vs_base);
    assert!(v.iter().any(|r| Talents::parse(&r.talents).a(16) > 0.0) || v[0].dps > 1000.0);
    assert!(rows.iter().all(|r| r.p.wearable()));
}
/// Where a search starts must not change where it ends, also when that is a set of which no single piece is worth wearing.
#[test]
fn a_search_ends_at_the_same_place_from_anywhere() {
    let end = |gear: Option<[u32; NSLOT]>| {
        let mut base = presets::default_setup(); base.talents = presets::TALENTS[5].1.into(); base.consumes = RAID.into();
        if let Some(g) = gear { base.gear = g.iter().map(|id| Gear { id: *id, ench: 0, sfx: 0 }).collect() }
        let job = Job::default();
        let s = Search { base: &base, job: &job, seed: 1, keep: 10, goal: 0.3, t0: Instant::now(), rules: None };
        let sp = Pool { max_ilvl: 80, min_ilvl: 60, phase: 1, ..Default::default() }.space(&base);
        let (rows, b) = now(s.best(&sp, 1024)).unwrap();
        views(&rows, &b, 1)[0].dps
    };
    let (a, b) = (end(None), end(Some([16707, 12026, 16708, 11626, 252483, 16710, 15063, 16713, 15062, 10257, 18500, 17713, 22321, 260205, 811, 280021, 2100])));
    assert!((a - b).abs() < 1.5, "{a:.1} from the default gear, {b:.1} from an imported one without enchants");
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
