/// The best build for each way to play, as `.github/builds.mjs` finds them, and two that give up some DPS for something else.
/// The first is the default.
pub const TALENTS: [(&str, &str); 4] = [("Cat (Shred)", "050022-55000032023012125001-055"), ("Cat (Claw)", "050022-55100002123012125001-05501"),
    ("Shred, with Feral Charge", "050021-53200032123012125001-055"), ("Hybrid, cat and bear", "050012-50230302123110125011-055")];
/// Where each is from.
pub const BUILT_BY: [&str; TALENTS.len()] = ["found by this simulator", "found by this simulator", "wowsims/forever", "wowsims/forever"];
pub const ADAPTIVE: &str = include_str!("../data/rotations/adaptive.apl");
/// name, where it comes from, source text
pub const ROTATIONS: [(&str, &str, &str); 8] = [
    ("Tuned Shred", "found by this simulator", include_str!("../data/rotations/tuned.apl")),
    ("Adaptive", "wowsims/forever default", ADAPTIVE),
    ("Method: Shred", "Method's mono cat list", include_str!("../data/rotations/method_shred.apl")),
    ("Method: Claw", "Method's hybrid list", include_str!("../data/rotations/method_claw.apl")),
    ("Conquest Capped", "Conquest Capped's guide", include_str!("../data/rotations/conquest.apl")),
    ("Wowhead", "Wowhead's guide", include_str!("../data/rotations/wowhead.apl")),
    ("wowtbc.gg", "wowtbc.gg's guide", include_str!("../data/rotations/wowtbc.apl")),
    ("Simple", "a baseline", include_str!("../data/rotations/simple.apl")),
];
use crate::stats::{Encounter, Gear, Setup, Slips};
/// wowsims/forever's default cat set: item and enchant by slot. A search also starts from it.
pub const SETS: &[&[(u32, u32)]] = &[&[(226792, 1508), (19491, 904), (226790, 2488), (13340, 7667), (252484, 1891), (226788, 7656), (19049, 8206), (272396, 0), (15065, 1508), (226794, 1887), (19325, 0), (272408, 0), (13965, 0), (280065, 0), (19323, 1896), (0, 0), (220606, 0)]];
pub fn cat_gear() -> Vec<Gear> { SETS[0].iter().map(|&(id, ench)| Gear { id, ench, sfx: 0 }).collect() }
/// Items the game no longer has are left out.
/// For each of the builds above the best gear there is and the best without raids, as `feralsim <class> sets` finds them for
/// the default character. The page starts from them and looks for what is better for somebody's own race, buffs and boss.
pub fn sets() -> serde_json::Value { serde_json::from_str(include_str!("../data/sets.json")).unwrap() }
pub fn default_setup() -> Setup { Setup { gear: cat_gear().into_iter().map(|g| if crate::data::db().item(g.id).is_some() { g } else { Gear::default() }).collect(), apl: ADAPTIVE.into(), prowl: true, ..Default::default() } }

/// How well someone plays: name, reaction time from and to (ms), and what goes wrong. The first is the default.
pub const LEVELS: &[(&str, f64, f64, Slips)] = &[
    ("Flawless", 150.0, 350.0, Slips { gap_ms: 0.0, shift_ms: 0.0, bleed_ms: 0.0, early: 0.0, wrong: 0.0 }),
    ("Good", 200.0, 450.0, Slips { gap_ms: 100.0, shift_ms: 300.0, bleed_ms: 500.0, early: 0.05, wrong: 0.01 }),
    ("Average", 250.0, 600.0, Slips { gap_ms: 250.0, shift_ms: 700.0, bleed_ms: 1000.0, early: 0.1, wrong: 0.03 }),
    ("Sloppy", 400.0, 900.0, Slips { gap_ms: 500.0, shift_ms: 1500.0, bleed_ms: 2000.0, early: 0.2, wrong: 0.08 }),
];
pub const MISTAKES: &[&str] = &["Slow reactions", "Dead time after a button", "Shifting Power late", "Bleeds noticed late", "Bleeds refreshed too early", "Wrong button"];
/// Mistake `k` as someone of level `l` makes it, the rest as it was.
pub fn mistake(e: &mut Encounter, k: usize, l: usize) {
    let (_, lo, hi, x) = LEVELS[l];
    match k {
        0 => { e.react_min_ms = lo; e.react_max_ms = hi }
        1 => e.slips.gap_ms = x.gap_ms, 2 => e.slips.shift_ms = x.shift_ms, 3 => e.slips.bleed_ms = x.bleed_ms, 4 => e.slips.early = x.early,
        _ => e.slips.wrong = x.wrong,
    }
}
