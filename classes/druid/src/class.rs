//! What is particular to the cat, for the files in `shared`.
use crate::data::St;
use crate::stats::Sheet;
use serde::Deserialize;

/// What messages call the character, and the number of its class in wowsims.
pub const NAME: &str = "cat";
pub const ID: u64 = 11;
/// How Warcraft Logs calls class and spec.
pub const LOGS: (&str, Option<&str>) = ("Druid", Some("Feral"));
/// Explosives that work on bosses, and in Cat Form: Goblin Sapper Charge, Dense Dynamite, SAF-T Clever Dynamite.
pub const BOMBS: &[u64] = &[10646, 18641, 260814];
pub const LOG_FILE: &str = "logs.json";
/// db.json, tips.json, talents.json and meta.json, built in.
pub const BUILT_IN: [&str; 4] = [include_str!("../data/db.json"), include_str!("../data/tips.json"), include_str!("../data/talents.json"), include_str!("../data/meta.json")];
/// Effects and notes that no file of wowsims states.
pub const BY_HAND: &str = include_str!("../data/by_hand.json");
/// A character for wowsims' own program, and characters it has simulated.
pub const REQUEST: &str = include_str!("../data/wowsims_request.json");
pub const REFERENCE: &str = include_str!("../data/reference.json");
/// Where the data lies in the repository.
pub const DATA: &str = "classes/druid/data";
/// Where newer data is kept, in the program's folder.
pub const FOLDER: &str = "data";

/// Files the data is made from, by their path in the repository.
pub const FILES: [&str; 14] = ["assets/database/db.json", "assets/database/tooltips.json", "sim/core/spelldata/spells_auto_gen.go", "ui/sim/talents/trees/druid.json",
    "sim/common/forever/items_armor.go", "sim/common/forever/items_trinkets.go", "sim/common/forever/items_weapons.go", "sim/common/forever/enchants.go", "sim/common/forever/enchants_auto_gen.go",
    "sim/common/forever/stat_bonus_procs_auto_gen.go", "sim/common/shared/item_sets.go", "sim/common/forever/items_sets.go", "sim/common/forever/item_sets_auto_gen.go", "sim/druid/item_sets.go"];
/// Weapons and things for the ranged slot that the class can use, in the numbers of wowsims.
pub const WEAPONS: &[u64] = &[2, 3, 4, 5, 6, 8];
/// The heaviest armor it wears: 1 cloth, 2 leather, 3 mail, 4 plate.
pub const ARMOR: u64 = 2;
/// Spell damage counts, and weapon skill of items.
pub const SPELLS: bool = false;
pub const SKILLS: bool = false;
pub const TWO_HANDED: bool = true;
/// What an effect that names damage hears besides hits with damage.
pub const DRY: u64 = 0;
/// The class's number in spell data and the abilities that item effects can change; the cat's few are read by hand.
pub const FAMILY: u64 = 0;
pub const FLAGS: &[(&str, usize, u64)] = &[];
/// Holds two weapons.
pub const DUAL: bool = false;
/// Attack power from a point of Strength.
pub const STR_AP: f64 = 2.0;
/// Uses mana.
pub const MANA: bool = true;
/// The weapons a build is tried with first: the ones worn.
pub fn arm(gear: [crate::stats::Gear; crate::stats::NSLOT], _: &str, _: &crate::search::Space) -> [crate::stats::Gear; crate::stats::NSLOT] { gear }
pub const RANGED: &[u64] = &[6];
/// Weapon enchants work on the paw for auto attacks only: 1 white swing, 2 ability, 4 Windfury strike.
pub const ON_WEAPON: u64 = 1;

/// Where a number of the engine stands: its name, the spell, the effect's position, the column, and what to multiply it by.
/// Columns: `Curve` a talent's value per rank (as many as it has ranks, any of them named with `[]`), `At60` the
/// effect's value at level 60, `Cost` and `CostPct` of the spell, `s:` a column of the spell itself.
#[rustfmt::skip]
pub const NUMBERS: &[(&str, u64, usize, &str, f64)] = &[
    ("shred_add", 9830, 0, "At60", 1.0), ("shred_x", 9830, 1, "At60", 0.01), ("shred_cost", 9830, 0, "Cost", 1.0),
    ("claw_add", 9850, 0, "At60", 1.0), ("claw_x", 9850, 1, "At60", 0.01), ("claw_cost", 9850, 0, "Cost", 1.0),
    ("ravage_add", 9867, 0, "At60", 1.0), ("ravage_x", 9867, 1, "At60", 0.01), ("ravage_cost", 9867, 0, "Cost", 1.0),
    ("rake_hit", 9904, 0, "At60", 1.0), ("rake_hit_ap", 9904, 0, "APCoef", 1.0), ("rake_tick", 9904, 1, "At60", 1.0), ("rake_tick_ap", 9904, 1, "APCoef", 1.0), ("rake_cost", 9904, 0, "Cost", 1.0),
    ("rip_tick", 9896, 0, "At60", 1.0), ("rip_cp", 9896, 0, "PointsPerResource", 1.0), ("rip_ap", 9896, 0, "APCoef", 1.0), ("rip_cost", 9896, 0, "Cost", 1.0), ("rip_dur", 9896, 0, "s:DurationMs", 0.001),
    ("bite5_dmg", 22829, 0, "At60", 1.0), ("bite5_var", 22829, 0, "Variance", 1.0), ("bite5_cp", 22829, 0, "PointsPerResource", 1.0), ("bite5_energy", 22829, 1, "At60", 0.01),
    ("bite6_dmg", 31018, 0, "At60", 1.0), ("bite6_var", 31018, 0, "Variance", 1.0), ("bite6_cp", 31018, 0, "PointsPerResource", 1.0), ("bite6_energy", 31018, 1, "At60", 0.01),
    ("bite_ap", 22829, 0, "APCoef", 1.0), ("bite_cost", 22829, 0, "Cost", 1.0),
    ("shift_energy", 1322605, 0, "At60", 1.0), ("shift_cd", 1322605, 0, "s:CooldownMs", 0.001), ("shift_mana", 1322605, 0, "CostPct", 0.01), ("innervate_mana", 29166, 0, "CostPct", 0.01), ("cat_ap", 3025, 0, "At60", 1.0),
    ("ferocity[]", 16934, 1, "Curve", -1.0), ("shredding[]", 16966, 0, "Curve", -1.0), ("savage_fury[]", 16998, 0, "Curve", 0.01), ("sharpened[]", 16942, 0, "Curve", 1.0), ("predatory[]", 16972, 0, "Curve", 0.6),
    ("natural_instinct[]", 1223242, 0, "Curve", 0.01), ("rend_tear[]", 1223246, 0, "Curve", 0.01), ("furor[]", 17056, 0, "Curve", 0.01), ("heart_str[]", 17003, 2, "Curve", 0.01), ("heart_int[]", 17003, 0, "Curve", 0.01),
    ("naturalist[]", 17069, 1, "Curve", 0.01), ("reflection[]", 17106, 0, "Curve", 0.01), ("shapeshifter[]", 16833, 0, "Curve", -0.01), ("living_spirit[]", 1309631, 0, "Curve", 0.01), ("majesty[]", 1223082, 0, "Curve", 1.0),
    ("reach[]", 16819, 1, "Curve", 1.0), ("genesis[]", 1223081, 1, "Curve", 0.01), ("leader", 24932, 0, "At60", 1.0),
    ("motw", 9885, 1, "At60", 1.0), ("kings", 25898, 0, "At60", 0.01), ("might", 25782, 0, "At60", 1.0), ("battle_shout", 11551, 0, "At60", 1.0), ("strength_totem", 10441, 0, "At60", 1.0), ("agility_totem", 10626, 0, "At60", 1.0),
    ("windfury_ap", 10612, 1, "At60", 1.0), ("howl", 24597, 0, "At60", 1.0), ("lodestone", 1230164, 0, "At60", 1.0), ("wheel", 1230172, 0, "At60", 1.0), ("lute", 1230653, 1, "At60", 1.0), ("intellect", 10157, 0, "At60", 1.0), ("spirit", 27681, 0, "At60", 1.0),
    ("mana_spring", 10494, 0, "At60", 2.5), ("wisdom", 25894, 0, "At60", 1.0), ("sunder", 11597, 0, "At60", -1.0), ("faerie_fire", 9907, 0, "At60", -1.0), ("arthas", 11374, 0, "At60", 1.0), ("judgement", 20353, 0, "At60", 1.0),
];
/// Spells of which every column is remembered, so that a change the table above does not read is at least reported.
pub const WATCH: &[u64] = &[9830, 9850, 9867, 9904, 9896, 22829, 31018, 1322605, 29166, 768, 3025, 16870, 16864, 9907, 16934, 17056, 16966, 16998, 16942, 16972, 1328613, 16958, 16959, 17007, 24932, 1223242, 1223246, 17003, 17069, 17106, 16833, 1309631, 1223082, 16819, 1223081,
    9885, 25898, 25782, 11551, 10441, 10626, 10612, 10610, 24597, 10157, 27681, 10494, 25894, 20355, 20353, 11717, 11597, 11374];

/// The engine's numbers and the rows they came from.
/// The numbers of the cat's abilities, talents (one per rank) and the raid's buffs, as `convert.rs` reads them.
macro_rules! numbers { ($($n:ident)*; $($t:ident)*) => { #[derive(Clone, Debug, Deserialize)] pub struct K { $(pub $n: f64,)* $(pub $t: Vec<f64>,)* } } }
numbers!(shred_add shred_x shred_cost claw_add claw_x claw_cost ravage_add ravage_x ravage_cost rake_hit rake_hit_ap rake_tick rake_tick_ap rake_cost rip_tick rip_cp rip_ap rip_cost rip_dur
    bite5_dmg bite5_var bite5_cp bite5_energy bite6_dmg bite6_var bite6_cp bite6_energy bite_ap bite_cost shift_energy shift_cd shift_mana innervate_mana cat_ap leader
    motw kings might battle_shout strength_totem agility_totem windfury_ap howl lodestone wheel lute intellect spirit mana_spring wisdom sunder faerie_fire arthas judgement;
    ferocity shredding savage_fury sharpened predatory natural_instinct rend_tear furor heart_str heart_int naturalist reflection shapeshifter living_spirit majesty reach genesis);


/// Icons of the breakdown and of the buffs: a spell each.
pub const ABILITIES: &[(&str, u64)] = &[("Auto attack", 768), ("Windfury Totem", 10610), ("Shred", 9830), ("Claw", 9850), ("Rake (hit)", 9904), ("Rake (bleed)", 9904), ("Rip", 9896), ("Ferocious Bite", 22829), ("Ravage", 9867), ("Shifting Power", 1322605), ("Innervate", 29166), ("Clearcasting", 16870), ("Faerie Fire", 9907)];
pub const BUFFS: &[&str] = &["Gift of the Wild:mark_of_the_wild", "Blessing of Kings:kings", "Blessing of Might:might", "Battle Shout:battle_shout", "Strength of Earth Totem:strength_totem", "Grace of Air Totem:agility_totem", "Windfury Totem:windfury_totem", "Leader of the Pack:leader_of_the_pack",
        "Furious Howl:furious_howl", "Sharpening Wheel:sharpening_wheel", "Lodestone:lodestone", "Enchanted Lute:enchanted_lute", "Arcane Brilliance:arcane_intellect", "Prayer of Spirit:divine_spirit", "Mana Spring Totem:mana_spring", "Blessing of Wisdom:blessing_of_wisdom", "Sunder Armor:sunder", "Faerie Fire:faerie_fire",
        "Curse of Recklessness:curse_of_recklessness", "Gift of Arthas:gift_of_arthas", "Judgement of Wisdom:judgement_of_wisdom"];

/// Talents that change a cat's damage in this simulator.
pub const USEFUL: [&[usize]; 3] = [&[1, 4, 5], &[0, 1, 6, 7, 9, 10, 12, 13, 14, 15, 16, 19], &[1, 2, 3, 4, 12]];
/// Stats a rule can ask for: key, name, and roughly what one more is worth at most (DPS).
pub const STATS: &[(&str, &str, f64)] = &[("sta", "Stamina", 1.0), ("hit", "% hit", 10.0), ("exp", "% expertise", 10.0), ("crit", "% crit", 10.0), ("int", "Intellect", 1.0), ("spi", "Spirit", 1.0)];
pub fn stat(s: &Sheet, k: &str) -> f64 { match k { "sta" => s.sta, "hit" => s.hit, "exp" => s.exp, "crit" => s.crit, "int" => s.int, _ => s.spi } }


/// Stat weights: name, how much more of it, and as what; the last is weapon DPS.
pub fn weights() -> Vec<(&'static str, f64, St, f64)> {
    let st = |f: &dyn Fn(&mut St)| { let mut x = St::default(); f(&mut x); x };
    vec![("Strength", 20.0, st(&|x| x.str = 20.0), 0.0), ("Agility", 20.0, st(&|x| x.agi = 20.0), 0.0), ("Attack power", 40.0, st(&|x| x.ap = 40.0), 0.0), ("Critical strike rating", 14.0, st(&|x| x.crit = 14.0), 0.0), ("Hit rating", 10.0, st(&|x| x.hit = 10.0), 0.0),
        ("Haste rating", 10.0, st(&|x| x.haste = 10.0), 0.0), ("Expertise rating", 10.0, st(&|x| x.exp = 10.0), 0.0), ("Armor penetration", 100.0, st(&|x| x.arp = 100.0), 0.0), ("Weapon DPS", 2.0, St::default(), 2.0), ("Intellect", 30.0, st(&|x| x.int = 30.0), 0.0), ("Spirit", 30.0, st(&|x| x.spi = 30.0), 0.0), ("Mana per 5 s", 10.0, st(&|x| x.mp5 = 10.0), 0.0)]
}

/// What else wowsims has to know about a character, and how it starts there.
pub fn dress(_: &mut serde_json::Value, _: &crate::stats::Setup) {}
/// Logs show the weapon at the pull. With the Manual Crowd Pummeler there, the fight goes on with another one, which they do
/// not name: `own` stands in for it.
pub fn as_logged(s: &mut crate::stats::Setup, own: &crate::stats::Setup) {
    if s.gear[14].id == crate::stats::PUMMELER && own.gear[14].id != crate::stats::PUMMELER { s.gear[14] = own.gear[14]; s.gear[15] = own.gear[15]; s.pummeler = true }
}
pub fn as_wowsims(s: &mut crate::stats::Setup) { s.prowl = true }
