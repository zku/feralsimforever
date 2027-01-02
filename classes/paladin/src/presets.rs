/// The best build for each way to play: those of wowsims/forever, and `.github/builds.mjs` finds none better. The first is the
/// default.
pub const TALENTS: [(&str, &str); 2] = [("Unsealed Wrath", "050050002-503-05233011201301351"), ("Holy Shock", "05025210221021--0523300121130133")];
/// Where each is from.
pub const BUILT_BY: [&str; TALENTS.len()] = ["wowsims/forever", "wowsims/forever"];
pub const ADAPTIVE: &str = include_str!("../data/rotations/adaptive.apl");
/// name, where it comes from, source text
pub const ROTATIONS: [(&str, &str, &str); 6] = [
    ("Adaptive", "wowsims/forever default", ADAPTIVE),
    ("Tuned Unsealed Wrath", "found by this simulator", include_str!("../data/rotations/tuned_unsealed_wrath.apl")),
    ("Tuned Holy Shock", "found by this simulator", include_str!("../data/rotations/tuned_holy_shock.apl")),
    ("Method", "Method's Retribution guide", include_str!("../data/rotations/method.apl")),
    ("Icy Veins", "Icy Veins' Retribution guide", include_str!("../data/rotations/icy_veins.apl")),
    ("Simple", "a baseline", include_str!("../data/rotations/simple.apl")),
];
use crate::stats::{Encounter, Gear, Setup, Slips};
/// wowsims/forever's sets for the two builds: the best of the first phase, realistic ones of it, and from before the raids.
/// Item and enchant by slot; the first is the default, and a search also starts from all of them.
pub const SETS: &[&[(u32, u32)]] = &[
    &[(278488, 2543), (279498, 856), (278915, 0), (278446, 7667), (278452, 1891), (278948, 7665), (279503, 2563), (278989, 0), (278932, 2543), (278459, 1887), (278921, 0), (280212, 0), (11815, 0), (22321, 0), (278678, 1900), (0, 0), (23203, 0)],
    &[(278488, 2543), (279498, 8218), (278915, 0), (278412, 7667), (278500, 1891), (278948, 7665), (279503, 7646), (278308, 0), (278932, 2543), (278459, 1887), (278921, 0), (280212, 0), (22321, 0), (270275, 0), (278678, 7662), (0, 0), (23203, 0)],
    &[(280930, 2543), (278475, 8218), (280929, 0), (278446, 7667), (280928, 1891), (278948, 7665), (280925, 7646), (278616, 0), (278932, 2543), (280926, 1887), (278921, 0), (280212, 0), (11815, 0), (22321, 0), (278217, 1900), (0, 0), (23203, 0)],
    &[(12640, 2543), (278475, 8218), (280929, 0), (278446, 7667), (280928, 1891), (278948, 7665), (280925, 7646), (278616, 0), (280927, 2543), (280926, 1887), (278921, 0), (280212, 0), (22321, 0), (270275, 0), (278217, 7662), (0, 0), (23203, 0)],
    &[(12640, 2543), (15411, 8218), (226969, 0), (272411, 7667), (226973, 1891), (226970, 7665), (226975, 7646), (226971, 0), (252606, 2543), (226974, 1887), (19325, 0), (272406, 0), (22321, 0), (272437, 0), (647, 1900), (0, 0), (23203, 0)],
    &[(250599, 2543), (22403, 8218), (226969, 0), (272411, 7667), (226973, 1891), (226970, 7665), (226975, 7646), (226971, 0), (252606, 2543), (226974, 8492), (272406, 0), (19325, 0), (13213, 0), (22321, 0), (647, 7662), (0, 0), (23203, 0)],
];
fn gear() -> Vec<Gear> { SETS[0].iter().map(|&(id, ench)| Gear { id, ench, sfx: 0 }).collect() }
/// Items the game no longer has are left out.
/// For each of the builds above the best gear there is and the best without raids, as `feralsim <class> sets` finds them for
/// the default character. The page starts from them and looks for what is better for somebody's own race, buffs and boss.
pub fn sets() -> serde_json::Value { serde_json::from_str(include_str!("../data/sets.json")).unwrap() }
pub fn default_setup() -> Setup { Setup { gear: gear().into_iter().map(|g| if crate::data::db().item(g.id).is_some() { g } else { Gear::default() }).collect(), apl: ADAPTIVE.into(), ..Default::default() } }

/// How well someone plays: name, reaction time from and to (ms), and what goes wrong. The first is the default.
pub const LEVELS: &[(&str, f64, f64, Slips)] = &[
    ("Flawless", 150.0, 350.0, Slips { gap_ms: 0.0, judge_ms: 0.0, seal_ms: 0.0, wrong: 0.0 }),
    ("Good", 200.0, 450.0, Slips { gap_ms: 100.0, judge_ms: 300.0, seal_ms: 150.0, wrong: 0.01 }),
    ("Average", 250.0, 600.0, Slips { gap_ms: 250.0, judge_ms: 700.0, seal_ms: 400.0, wrong: 0.03 }),
    ("Sloppy", 400.0, 900.0, Slips { gap_ms: 500.0, judge_ms: 1500.0, seal_ms: 1000.0, wrong: 0.08 }),
];
pub const MISTAKES: &[&str] = &["Slow reactions", "Dead time after a button", "Judgement late", "Seal changed late", "Wrong button"];
/// Mistake `k` as someone of level `l` makes it, the rest as it was.
pub fn mistake(e: &mut Encounter, k: usize, l: usize) {
    let (_, lo, hi, x) = LEVELS[l];
    match k {
        0 => { e.react_min_ms = lo; e.react_max_ms = hi }
        1 => e.slips.gap_ms = x.gap_ms, 2 => e.slips.judge_ms = x.judge_ms, 3 => e.slips.seal_ms = x.seal_ms,
        _ => e.slips.wrong = x.wrong,
    }
}
