//! What is particular to the Retribution paladin, for the files in `shared`.
use crate::data::St;
use crate::stats::Sheet;
use serde::Deserialize;

/// What messages call the character, and the number of its class in wowsims.
pub const NAME: &str = "paladin";
pub const ID: u64 = 2;
/// How Warcraft Logs calls class and spec.
pub const LOGS: (&str, Option<&str>) = ("Paladin", Some("Retribution"));
/// Explosives that work on bosses: Goblin Sapper Charge, Dense Dynamite, SAF-T Clever Dynamite, Holy Hand Grenade of Alterac.
pub const BOMBS: &[u64] = &[10646, 18641, 260814, 284868];
pub const LOG_FILE: &str = "logs-paladin.json";
/// db.json, tips.json, talents.json and meta.json, built in.
pub const BUILT_IN: [&str; 4] = [include_str!("../data/db.json"), include_str!("../data/tips.json"), include_str!("../data/talents.json"), include_str!("../data/meta.json")];
/// Effects and notes that no file of wowsims states.
pub const BY_HAND: &str = include_str!("../data/by_hand.json");
/// A character for wowsims' own program, and characters it has simulated.
pub const REQUEST: &str = include_str!("../data/wowsims_request.json");
pub const REFERENCE: &str = include_str!("../data/reference.json");
/// Where the data lies in the repository.
pub const DATA: &str = "classes/paladin/data";
/// Where newer data is kept, in the program's folder.
pub const FOLDER: &str = "data-paladin";

/// Files the data is made from, by their path in the repository.
pub const FILES: [&str; 14] = ["assets/database/db.json", "assets/database/tooltips.json", "sim/core/spelldata/spells_auto_gen.go", "ui/sim/talents/trees/paladin.json",
    "sim/common/forever/items_armor.go", "sim/common/forever/items_trinkets.go", "sim/common/forever/items_weapons.go", "sim/common/forever/enchants.go", "sim/common/forever/enchants_auto_gen.go",
    "sim/common/forever/stat_bonus_procs_auto_gen.go", "sim/common/shared/item_sets.go", "sim/common/forever/items_sets.go", "sim/common/forever/item_sets_auto_gen.go", "sim/paladin/item_sets.go"];
/// Weapons, shields and librams, in the numbers of wowsims.
pub const WEAPONS: &[u64] = &[1, 4, 5, 6, 7, 9];
/// The heaviest armor it wears: 1 cloth, 2 leather, 3 mail, 4 plate.
pub const ARMOR: u64 = 4;
/// Spell damage counts, and weapon skill of items.
pub const SPELLS: bool = true;
pub const SKILLS: bool = true;
pub const TWO_HANDED: bool = true;
/// What an effect that names damage hears besides hits with damage.
pub const DRY: u64 = 0;
/// The class's number in spell data and the abilities that item effects can change, with the bit each of them has there.
pub const FAMILY: u64 = 10;
pub const FLAGS: &[(&str, usize, u64)] = &[("judgement", 0, 0x80_0000), ("consecration", 0, 0x20), ("holy_shock", 0, 0x20_0000), ("righteousness", 0, 0x400), ("command", 1, 0x200), ("fury", 2, 0x40), ("hammer", 1, 0x80), ("exorcism", 2, 0x2000), ("strike", 3, 0x8000), ("swift", 3, 0x800_0000)];
/// Holds two weapons.
pub const DUAL: bool = false;
/// Attack power from a point of Strength.
pub const STR_AP: f64 = 2.0;
/// Uses mana.
pub const MANA: bool = true;
/// The weapons a build is tried with first: the ones worn.
pub fn arm(gear: [crate::stats::Gear; crate::stats::NSLOT], _: &str, _: &crate::search::Space) -> [crate::stats::Gear; crate::stats::NSLOT] { gear }
pub const RANGED: &[u64] = &[7];
/// What sets off a weapon's own effect and its enchant: 1 white swing, 2 ability, 4 Windfury strike, 32 a seal's extra damage.
pub const ON_WEAPON: u64 = 39;

/// Where a number of the engine stands: see `classes/druid/src/class.rs`.
#[rustfmt::skip]
pub const NUMBERS: &[(&str, u64, usize, &str, f64)] = &[
    ("strike_add", 10333, 0, "At60", 1.0), ("strike_var", 10333, 0, "Variance", 1.0), ("strike_sp", 10333, 0, "SPCoef", 1.0), ("strike_x", 10333, 1, "At60", 0.01), ("strike_cost", 10333, 0, "Cost", 1.0), ("strike_cd", 10333, 0, "s:CategoryCooldownMs", 0.001),
    ("soc_x", 20424, 0, "At60", 0.01), ("soc_sp", 20424, 0, "SPCoef", 1.0), ("soc_icd", 20920, 0, "s:ICDMs", 0.001), ("soc_cost", 20920, 0, "Cost", 1.0), ("seal_dur", 20920, 0, "s:DurationMs", 0.001),
    ("joc_dmg", 20966, 0, "At60", 1.0), ("joc_var", 20966, 0, "Variance", 1.0), ("joc_sp", 20966, 0, "SPCoef", 1.0),
    ("sor_value", 20286, 1, "At60", 0.01), ("sor_cost", 20293, 0, "Cost", 1.0), ("jor_dmg", 20286, 0, "At60", 1.0), ("jor_var", 20286, 0, "Variance", 1.0), ("jor_sp", 20286, 0, "SPCoef", 1.0),
    ("sof_dmg", 20418, 0, "At60", 1.0), ("sof_sp", 20418, 0, "SPCoef", 1.0), ("sof_cost", 20423, 0, "Cost", 1.0), ("jof_dmg", 20414, 0, "At60", 1.0), ("jof_var", 20414, 0, "Variance", 1.0), ("jof_sp", 20414, 0, "SPCoef", 1.0),
    ("crusader", 20303, 0, "At60", 1.0), ("crusader_cost", 20308, 0, "Cost", 1.0), ("crusader_dur", 20303, 0, "s:DurationMs", 0.001),
    ("judge_mana", 20271, 0, "CostPct", 0.01), ("judge_cd", 20271, 0, "s:CooldownMs", 0.001), ("swift_cd", 1310994, 0, "s:CooldownMs", 0.001),
    ("cons_tick", 1280349, 0, "At60", 1.0), ("cons_more", 1280349, 1, "At60", 1.0), ("cons_sp", 1280349, 1, "SPCoef", 1.0), ("cons_cost", 20924, 0, "Cost", 1.0), ("cons_cd", 20924, 0, "s:CategoryCooldownMs", 0.001), ("cons_dur", 20924, 0, "s:DurationMs", 0.001),
    ("exo_dmg", 10314, 0, "At60", 1.0), ("exo_var", 10314, 0, "Variance", 1.0), ("exo_sp", 10314, 0, "SPCoef", 1.0), ("exo_cost", 10314, 0, "Cost", 1.0), ("exo_cd", 10314, 0, "s:CategoryCooldownMs", 0.001),
    ("hammer_dmg", 24239, 0, "At60", 1.0), ("hammer_var", 24239, 0, "Variance", 1.0), ("hammer_sp", 24239, 0, "SPCoef", 1.0), ("hammer_cost", 24239, 0, "Cost", 1.0), ("hammer_cd", 24239, 0, "s:CategoryCooldownMs", 0.001), ("hammer_cast", 24239, 0, "s:CastTimeMs", 0.001), ("hammer_gcd", 24239, 0, "s:GCDMs", 0.001),
    ("shock_dmg", 25902, 0, "At60", 1.0), ("shock_var", 25902, 0, "Variance", 1.0), ("shock_sp", 25902, 0, "SPCoef", 1.0), ("shock_cost", 20930, 0, "Cost", 1.0), ("shock_cd", 20930, 0, "s:CategoryCooldownMs", 0.001),
    ("favor_mana", 20216, 0, "CostPct", 0.01), ("favor_cd", 20216, 0, "s:CooldownMs", 0.001), ("vengeance_dur", 20050, 0, "s:DurationMs", 0.001), ("vengeance_max", 20050, 0, "s:MaxStack", 1.0),
    ("echo_dur", 1311703, 0, "s:DurationMs", 0.001), ("echo_max", 1311703, 0, "s:MaxStack", 1.0), ("arbiter", 1311087, 0, "At60", 0.01),
    ("divine_strength[]", 20262, 0, "Curve", 0.01), ("reverence[]", 1310899, 0, "Curve", 0.01), ("seals[]", 20224, 0, "Curve", 0.01), ("purifying[]", 429144, 1, "Curve", -0.01), ("conduit[]", 1237268, 0, "Curve", -0.01), ("divine_precision[]", 1310904, 0, "Curve", 1.0),
    ("ground[]", 1310905, 0, "Curve", 0.01), ("divine_intellect[]", 20257, 0, "Curve", 0.01), ("precision[]", 20189, 0, "Curve", 1.0), ("benediction[]", 20101, 0, "Curve", -0.01), ("better_judgement[]", 25956, 0, "Curve", -0.001), ("conviction[]", 20117, 0, "Curve", 1.0),
    ("sanctified_chance[]", 1311074, 0, "Curve", 0.01), ("sanctified[]", 1311074, 1, "Curve", 0.01), ("two_handed[]", 20111, 0, "Curve", 0.01), ("vengeance[]", 20049, 0, "Curve", 0.01), ("champion[]", 1311084, 0, "Curve", 0.01), ("champion_cast[]", 1311084, 1, "Curve", -0.001),
    ("motw", 9885, 1, "At60", 1.0), ("kings", 25898, 0, "At60", 0.01), ("might", 25782, 0, "At60", 1.0), ("battle_shout", 11551, 0, "At60", 1.0), ("strength_totem", 10441, 0, "At60", 1.0), ("agility_totem", 10626, 0, "At60", 1.0),
    ("windfury_ap", 10612, 1, "At60", 1.0), ("howl", 24597, 0, "At60", 1.0), ("lodestone", 1230164, 0, "At60", 1.0), ("wheel", 1230172, 0, "At60", 1.0), ("lute", 1230653, 1, "At60", 1.0), ("intellect", 10157, 0, "At60", 1.0), ("spirit", 27681, 0, "At60", 1.0),
    ("mana_spring", 10494, 0, "At60", 2.5), ("wisdom", 25894, 0, "At60", 1.0), ("sunder", 11597, 0, "At60", -1.0), ("faerie_fire", 9907, 0, "At60", -1.0), ("arthas", 11374, 0, "At60", 1.0), ("judgement", 20353, 0, "At60", 1.0), ("leader", 24932, 0, "At60", 1.0),
    ("elements", 1311680, 1, "At60", 0.01), ("grave_share", 1260189, 0, "At60", 0.01), ("grave_chance", 1260189, 0, "s:ProcChance", 0.01), ("grave_icd", 1260189, 0, "s:ICDMs", 0.001),
];
/// Spells whose changes are worth telling, besides those above.
pub const WATCH: &[u64] = &[10333, 20424, 20920, 20966, 20968, 20286, 20293, 20418, 20423, 20414, 20303, 20308, 20271, 1310994, 1280349, 1280353, 20924, 10314, 24239, 25902, 20930, 20216, 20050, 1311703, 1311704, 1311701, 1311087,
    20262, 1310899, 20224, 429144, 1237268, 1310904, 1310905, 20257, 20189, 20101, 25956, 20117, 1311074, 20111, 20049, 1311084, 1310735, 28852, 1291086,
    9885, 25898, 25782, 11551, 10441, 10626, 10612, 24597, 10157, 27681, 10494, 25894, 11597, 9907, 11374, 20353, 24932, 1260189, 1311680];

/// The numbers of the paladin's abilities, talents (one per rank) and the raid's buffs, as `convert.rs` reads them.
macro_rules! numbers { ($($n:ident)*; $($t:ident)*) => { #[derive(Clone, Debug, Deserialize)] pub struct K { $(pub $n: f64,)* $(pub $t: Vec<f64>,)* } } }
numbers!(strike_add strike_var strike_sp strike_x strike_cost strike_cd soc_x soc_sp soc_icd soc_cost seal_dur joc_dmg joc_var joc_sp sor_value sor_cost jor_dmg jor_var jor_sp
    sof_dmg sof_sp sof_cost jof_dmg jof_var jof_sp crusader crusader_cost crusader_dur judge_mana judge_cd swift_cd cons_tick cons_more cons_sp cons_cost cons_cd cons_dur
    exo_dmg exo_var exo_sp exo_cost exo_cd hammer_dmg hammer_var hammer_sp hammer_cost hammer_cd hammer_cast hammer_gcd shock_dmg shock_var shock_sp shock_cost shock_cd
    favor_mana favor_cd vengeance_dur vengeance_max echo_dur echo_max arbiter
    motw kings might battle_shout strength_totem agility_totem windfury_ap howl lodestone wheel lute intellect spirit mana_spring wisdom sunder faerie_fire arthas judgement leader grave_share grave_chance grave_icd elements;
    divine_strength reverence seals purifying conduit divine_precision ground divine_intellect precision benediction better_judgement conviction sanctified_chance sanctified two_handed vengeance champion champion_cast);

/// Icons of the breakdown and of the buffs: a spell each.
pub const ABILITIES: &[(&str, u64)] = &[("Auto attack", 5308), ("Windfury Totem", 10610), ("Seal of Command", 20920), ("Seal of Command (Echo)", 20920), ("Seal of Righteousness", 20293), ("Seal of Righteousness (Echo)", 20293), ("Seal of Fury", 20423), ("Seal of Fury (Echo)", 20423),
    ("Holy Strike", 10333), ("Judgement of Command", 20271), ("Judgement of Righteousness", 20271), ("Judgement of Fury", 20271), ("Consecration", 20924), ("Holy Shock", 20930), ("Exorcism", 10314), ("Hammer of Wrath", 24239),
    ("Seal of the Crusader", 20308), ("Divine Favor", 20216), ("Swift Judgement", 1310994), ("Vengeance", 20050), ("Judgement", 20271), ("Unsealed Wrath", 1310735)];
pub const BUFFS: &[&str] = &["Gift of the Wild:mark_of_the_wild", "Blessing of Kings:kings", "Blessing of Might:might", "Battle Shout:battle_shout", "Strength of Earth Totem:strength_totem", "Grace of Air Totem:agility_totem", "Windfury Totem:windfury_totem", "Leader of the Pack:leader_of_the_pack",
    "Furious Howl:furious_howl", "Sharpening Wheel:sharpening_wheel", "Lodestone:lodestone", "Enchanted Lute:enchanted_lute", "Arcane Brilliance:arcane_intellect", "Prayer of Spirit:divine_spirit", "Mana Spring Totem:mana_spring", "Blessing of Wisdom:blessing_of_wisdom", "Sunder Armor:sunder", "Faerie Fire:faerie_fire",
    "Curse of Recklessness:curse_of_recklessness", "Gift of Arthas:gift_of_arthas", "Judgement of Wisdom:judgement_of_wisdom", "Seal of the Crusader:judgement_of_the_crusader", "Curse of the Elements:curse_of_elements"];

/// Talents that change a paladin's damage in this simulator.
pub const USEFUL: [&[usize]; 3] = [&[1, 3, 4, 5, 6, 8, 9, 12, 13], &[0, 2, 9], &[1, 2, 3, 4, 7, 10, 11, 14, 15, 16]];
/// Stats a rule can ask for: key, name, and roughly what one more is worth at most (DPS).
pub const STATS: &[(&str, &str, f64)] = &[("sta", "Stamina", 1.0), ("hit", "% hit", 15.0), ("exp", "% expertise", 12.0), ("crit", "% crit", 12.0), ("int", "Intellect", 1.0), ("sp", "Spell damage", 1.0)];
pub fn stat(s: &Sheet, k: &str) -> f64 { match k { "sta" => s.sta, "hit" => s.hit, "exp" => s.exp, "crit" => s.crit, "int" => s.int, _ => s.sp } }
/// Stat weights: name, how much more of it, and as what; the last is weapon DPS.
pub fn weights() -> Vec<(&'static str, f64, St, f64)> {
    let st = |f: &dyn Fn(&mut St)| { let mut x = St::default(); f(&mut x); x };
    vec![("Strength", 20.0, st(&|x| x.str = 20.0), 0.0), ("Agility", 20.0, st(&|x| x.agi = 20.0), 0.0), ("Attack power", 40.0, st(&|x| x.ap = 40.0), 0.0), ("Spell damage", 30.0, st(&|x| x.sp = 30.0), 0.0), ("Critical strike rating", 14.0, st(&|x| x.crit = 14.0), 0.0),
        ("Hit rating", 10.0, st(&|x| x.hit = 10.0), 0.0), ("Haste rating", 10.0, st(&|x| x.haste = 10.0), 0.0), ("Expertise rating", 10.0, st(&|x| x.exp = 10.0), 0.0), ("Armor penetration", 100.0, st(&|x| x.arp = 100.0), 0.0), ("Weapon DPS", 2.0, St::default(), 2.0), ("Intellect", 30.0, st(&|x| x.int = 30.0), 0.0),
        ("Mana per 5 s", 10.0, st(&|x| x.mp5 = 10.0), 0.0)]
}

/// What else wowsims has to know about a character: with Holy Shock its page picks another rotation, which the request holds too.
pub fn dress(p: &mut serde_json::Value, s: &crate::stats::Setup) {
    let shock = crate::stats::Talents::parse(&s.talents).h(13) > 0.0;
    let other = p.as_object_mut().and_then(|o| o.remove("rotation_holy_shock"));
    if let (true, Some(r)) = (shock, other) { p["rotation"] = r }
}
/// What a log leaves out about a character: nothing for a paladin.
pub fn as_logged(_: &mut crate::stats::Setup, _: &crate::stats::Setup) {}
pub fn as_wowsims(s: &mut crate::stats::Setup) { s.approach = true; s.judge_for = "crusader".into() }
