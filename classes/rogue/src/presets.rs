/// The best build for each way to play, as `.github/builds.mjs` finds them, and Death Mark for those who keep Slice and Dice up.
/// The first is the default.
pub const TALENTS: [(&str, &str); 7] = [("Combat, Sinister Strike", "0053031121-3200132202012321551"), ("Combat, Backstab", "005303002-3203030202012321551-003"), ("Combat, Venom", "00530311250001-320013220201132125"), ("Mutilate", "00530221250151031-32030302020103-001"),
    ("Hemorrhage, Seal Fate", "0053031123025102-02-0052030313210001"), ("Death Mark", "005320012-320002-025210231321101151"), ("Death Mark, Slice and Dice", "005303012-320001-025210231321101151")];
/// Where each is from.
pub const BUILT_BY: [&str; TALENTS.len()] = ["found by this simulator", "found by this simulator", "found by this simulator", "found by this simulator", "found by this simulator", "wowsims/forever", "wowsims/forever"];
pub const ADAPTIVE: &str = include_str!("../data/rotations/adaptive.apl");
/// name, where it comes from, source text
pub const ROTATIONS: [(&str, &str, &str); 9] = [
    ("Adaptive", "wowsims/forever default", ADAPTIVE),
    ("Tuned Combat", "found by this simulator", include_str!("../data/rotations/tuned_combat.apl")),
    ("Tuned Mutilate", "found by this simulator", include_str!("../data/rotations/tuned_mutilate.apl")),
    ("Tuned Death Mark", "found by this simulator", include_str!("../data/rotations/tuned_death_mark.apl")),
    ("Tuned Hemorrhage", "found by this simulator", include_str!("../data/rotations/tuned_hemorrhage.apl")),
    ("Wowhead: Combat", "Wowhead's Combat guide", include_str!("../data/rotations/wowhead_combat.apl")),
    ("Wowhead: Mutilate", "Wowhead's Assassination guide", include_str!("../data/rotations/wowhead_mutilate.apl")),
    ("Wowhead: Subtlety", "Wowhead's Subtlety guide", include_str!("../data/rotations/wowhead_subtlety.apl")),
    ("Simple", "a baseline", include_str!("../data/rotations/simple.apl")),
];
use crate::stats::{Encounter, Gear, Setup, Slips};
/// wowsims/forever's best sets for Sinister Strike (the default), Backstab, Hemorrhage and Mutilate: item and enchant by
/// slot. A search also starts from these.
pub const SETS: &[&[(u32, u32)]] = &[
    &[(278488, 1508), (279498, 904), (280876, 0), (18204, 7667), (280879, 1891), (278977, 7656), (280875, 8206), (278308, 0), (280872, 1508), (280878, 8737), (278945, 0), (280212, 0), (22321, 0), (19289, 0), (17068, 1900), (278218, 1900), (278260, 0)],
    &[(278488, 1508), (279498, 904), (280876, 0), (18204, 7667), (280879, 1891), (278977, 7656), (280875, 8206), (278308, 0), (280872, 1508), (280878, 8737), (280212, 0), (278945, 0), (22321, 0), (19120, 0), (272596, 1900), (278218, 1900), (278260, 0)],
    &[(278488, 1508), (18205, 904), (280876, 0), (18204, 7667), (280879, 1891), (278977, 7656), (280875, 8206), (278308, 0), (280872, 1508), (280878, 8737), (280212, 0), (278945, 0), (22321, 0), (19120, 0), (17068, 1900), (18202, 2564), (278260, 0)],
    &[(278488, 1508), (279498, 904), (280876, 0), (18204, 7667), (280879, 1891), (278977, 7656), (280875, 8206), (278308, 0), (280872, 1508), (280878, 8737), (280212, 0), (278945, 0), (22321, 0), (19120, 0), (278461, 1900), (12590, 2564), (278260, 0)],
];
fn gear() -> Vec<Gear> { SETS[0].iter().map(|&(id, ench)| Gear { id, ench, sfx: 0 }).collect() }
/// Items the game no longer has are left out.
/// For each of the builds above the best gear there is and the best without raids, as `feralsim <class> sets` finds them for
/// the default character. The page starts from them and looks for what is better for somebody's own race, buffs and boss.
pub fn sets() -> serde_json::Value { serde_json::from_str(include_str!("../data/sets.json")).unwrap() }
pub fn default_setup() -> Setup { Setup { gear: gear().into_iter().map(|g| if crate::data::db().item(g.id).is_some() { g } else { Gear::default() }).collect(), apl: ADAPTIVE.into(), ..Default::default() } }

/// How well someone plays: name, reaction time from and to (ms), and what goes wrong. The first is the default.
pub const LEVELS: &[(&str, f64, f64, Slips)] = &[
    ("Flawless", 150.0, 350.0, Slips { gap_ms: 0.0, shift_ms: 0.0, bleed_ms: 0.0, early: 0.0, wrong: 0.0 }),
    ("Good", 200.0, 450.0, Slips { gap_ms: 100.0, shift_ms: 500.0, bleed_ms: 500.0, early: 0.05, wrong: 0.01 }),
    ("Average", 250.0, 600.0, Slips { gap_ms: 250.0, shift_ms: 1500.0, bleed_ms: 1000.0, early: 0.1, wrong: 0.03 }),
    ("Sloppy", 400.0, 900.0, Slips { gap_ms: 500.0, shift_ms: 4000.0, bleed_ms: 2000.0, early: 0.2, wrong: 0.08 }),
];
pub const MISTAKES: &[&str] = &["Slow reactions", "Dead time after a button", "Cooldowns late", "Slice and Dice or a bleed noticed late", "Slice and Dice or a bleed refreshed too early", "Wrong button"];
/// Mistake `k` as someone of level `l` makes it, the rest as it was.
pub fn mistake(e: &mut Encounter, k: usize, l: usize) {
    let (_, lo, hi, x) = LEVELS[l];
    match k {
        0 => { e.react_min_ms = lo; e.react_max_ms = hi }
        1 => e.slips.gap_ms = x.gap_ms, 2 => e.slips.shift_ms = x.shift_ms, 3 => e.slips.bleed_ms = x.bleed_ms, 4 => e.slips.early = x.early,
        _ => e.slips.wrong = x.wrong,
    }
}
