pub const TALENTS: [(&str, &str); 2] = [("Cat (Shred)", "050021-53200032123012125001-055"), ("Hybrid (Claw)", "050012-50230302123110125011-055")];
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
use crate::stats::{Gear, Setup};
fn gear(v: &[(u32, u32)]) -> Vec<Gear> { v.iter().map(|&(id, ench)| Gear { id, ench, sfx: 0 }).collect() }
/// wowsims/forever's default cat set
pub fn cat_gear() -> Vec<Gear> { gear(&[(226792, 1508), (19491, 904), (226790, 2488), (13340, 7667), (252484, 1891), (226788, 7656), (19049, 8206), (272396, 0), (15065, 1508), (226794, 1887), (19325, 0), (272408, 0), (13965, 0), (280065, 0), (19323, 1896), (0, 0), (220606, 0)]) }
/// Items the game no longer has are left out.
pub fn default_setup() -> Setup { Setup { gear: cat_gear().into_iter().map(|g| if crate::data::db().item(g.id).is_some() { g } else { Gear::default() }).collect(), apl: ADAPTIVE.into(), prowl: true, ..Default::default() } }
