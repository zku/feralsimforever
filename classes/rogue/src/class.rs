//! What is particular to the rogue, for the files in `shared`.
use crate::data::St;
use crate::stats::Sheet;
use serde::Deserialize;

/// What messages call the character, and the number of its class in wowsims.
pub const NAME: &str = "rogue";
pub const ID: u64 = 4;
/// How Warcraft Logs calls class and spec.
pub const LOGS: (&str, Option<&str>) = ("Rogue", None); // every tree
/// Explosives that work on bosses: Goblin Sapper Charge, Dense Dynamite, SAF-T Clever Dynamite.
pub const BOMBS: &[u64] = &[10646, 18641, 260814];
pub const LOG_FILE: &str = "logs-rogue.json";
/// db.json, tips.json, talents.json and meta.json, built in.
pub const BUILT_IN: [&str; 4] = [include_str!("../data/db.json"), include_str!("../data/tips.json"), include_str!("../data/talents.json"), include_str!("../data/meta.json")];
/// Effects and notes that no file of wowsims states.
pub const BY_HAND: &str = include_str!("../data/by_hand.json");
/// A character for wowsims' own program, and characters it has simulated.
pub const REQUEST: &str = include_str!("../data/wowsims_request.json");
pub const REFERENCE: &str = include_str!("../data/reference.json");
/// Where the data lies in the repository.
pub const DATA: &str = "classes/rogue/data";
/// Where newer data is kept, in the program's folder.
pub const FOLDER: &str = "data-rogue";

/// Files the data is made from, by their path in the repository.
pub const FILES: [&str; 14] = ["assets/database/db.json", "assets/database/tooltips.json", "sim/core/spelldata/spells_auto_gen.go", "ui/sim/talents/trees/rogue.json",
    "sim/common/forever/items_armor.go", "sim/common/forever/items_trinkets.go", "sim/common/forever/items_weapons.go", "sim/common/forever/enchants.go", "sim/common/forever/enchants_auto_gen.go",
    "sim/common/forever/stat_bonus_procs_auto_gen.go", "sim/common/shared/item_sets.go", "sim/common/forever/items_sets.go", "sim/common/forever/item_sets_auto_gen.go", "sim/rogue/item_sets.go"];
/// Weapons and things for the ranged slot that the class can use, in the numbers of wowsims.
pub const WEAPONS: &[u64] = &[1, 2, 3, 4, 9];
/// The heaviest armor it wears: 1 cloth, 2 leather, 3 mail, 4 plate.
pub const ARMOR: u64 = 2;
/// Spell damage counts, and weapon skill of items.
pub const SPELLS: bool = false;
pub const SKILLS: bool = true;
pub const TWO_HANDED: bool = false;
/// What an effect that names damage hears besides hits with damage: Garrote and Rupture (32), Death Mark (64).
pub const DRY: u64 = 96;
/// The class's number in spell data and the abilities that item effects can change, with the bit each of them has there.
pub const FAMILY: u64 = 8;
pub const FLAGS: &[(&str, usize, u64)] = &[("sinister_strike", 0, 0x2), ("backstab", 0, 0x4), ("garrote", 0, 0x100), ("ambush", 0, 0x200), ("eviscerate", 0, 0x20000), ("slice_and_dice", 0, 0x40000), ("expose_armor", 0, 0x80000), ("rupture", 0, 0x10_0000),
    ("hemorrhage", 0, 0x200_0000), ("ghostly_strike", 0, 0x400_0000), ("shank", 0, 0x2000_0000), ("mutilate", 1, 0x2), ("death_mark", 2, 0x4)];
/// Holds two weapons.
pub const DUAL: bool = true;
/// Attack power from a point of Strength.
pub const STR_AP: f64 = 1.0;
/// Uses mana.
pub const MANA: bool = false;
/// The weapons a build is tried with first: the ones worn, unless its talents ask for another kind and the search has some.
pub fn arm(mut gear: [crate::stats::Gear; crate::stats::NSLOT], tal: &str, sp: &crate::search::Space) -> [crate::stats::Gear; crate::stats::NSLOT] {
    let t = crate::stats::Talents::parse(tal);
    let d = crate::data::db();
    let dagger = |id: u32| d.item(id).is_some_and(|i| i.wt.as_deref() == Some("Dagger"));
    // Mutilate needs two daggers, Puncturing Wounds one, and Aggression without them is for Sinister Strike
    let stab = t.a(16) > 0.0 || t.c(3) > 0.0;
    for k in [14, 15] {
        let want = if k == 14 { stab } else if t.a(16) > 0.0 { true } else { continue };
        if dagger(gear[k].id) == want || k == 14 && t.s(15) > 0.0 { continue }
        let other = gear[29 - k].id;
        let best = sp.slots[k].iter().filter(|g| dagger(g.id) == want && (g.id != other || d.item(other).is_some_and(|i| i.u == 0))).max_by(|a, b| { let v = |g: &crate::stats::Gear| d.item(g.id).map_or(0.0, |i| i.dps) + if g.ench == gear[k].ench { 0.01 } else { 0.0 }; v(a).total_cmp(&v(b)) });
        if let Some(g) = best { gear[k] = *g }
    }
    gear
}
pub const RANGED: &[u64] = &[1, 2, 3, 4];
/// What sets off a weapon's own effect and its enchant: 1 white swing, 2 ability, 4 Windfury strike.
pub const ON_WEAPON: u64 = 39;

/// Where a number of the engine stands: see `classes/druid/src/class.rs`.
#[rustfmt::skip]
pub const NUMBERS: &[(&str, u64, usize, &str, f64)] = &[
    ("ss_add", 11294, 0, "At60", 1.0), ("ss_cost", 11294, 0, "Cost", 1.0),
    ("bs_add", 11281, 0, "At60", 1.0), ("bs_x", 11281, 1, "At60", 0.01), ("bs_cost", 11281, 0, "Cost", 1.0), ("bs9_add", 25300, 0, "At60", 1.0),
    ("ambush_add", 11269, 0, "At60", 1.0), ("ambush_x", 11269, 1, "At60", 0.01), ("ambush_cost", 11269, 0, "Cost", 1.0),
    ("garrote_tick", 11290, 0, "At60", 1.0), ("garrote_dur", 11290, 0, "s:DurationMs", 0.001), ("garrote_cost", 11290, 0, "Cost", 1.0),
    ("rupture_tick", 11275, 0, "At60", 1.0), ("rupture_cp", 11275, 0, "PointsPerResource", 1.0), ("rupture_dur", 11275, 0, "s:DurationMs", 0.001), ("rupture_cost", 11275, 0, "Cost", 1.0),
    ("evis_dmg", 11300, 0, "At60", 1.0), ("evis_var", 11300, 0, "Variance", 1.0), ("evis_cp", 11300, 0, "PointsPerResource", 1.0), ("evis_cost", 11300, 0, "Cost", 1.0),
    ("evis9_dmg", 31016, 0, "At60", 1.0), ("evis9_cp", 31016, 0, "PointsPerResource", 1.0),
    ("mark_dur", 1325758, 0, "s:DurationMs", 0.001), ("mark_cd", 1325758, 0, "s:CooldownMs", 0.001), ("mark_cost", 1325758, 0, "Cost", 1.0),
    ("expose_cp", 11198, 0, "PointsPerResource", -1.0), ("expose_dur", 11198, 0, "s:DurationMs", 0.001), ("expose_cost", 11198, 0, "Cost", 1.0),
    ("ghostly_x", 14278, 0, "At60", 0.01), ("ghostly_dagger", 14278, 3, "At60", 0.01), ("ghostly_cost", 14278, 0, "Cost", 1.0), ("ghostly_cd", 14278, 0, "s:CooldownMs", 0.001), ("ghostly_window", 1329326, 0, "s:DurationMs", 0.001),
    ("hemo_x", 16511, 3, "At60", 0.01), ("hemo_dagger", 16511, 4, "At60", 0.01), ("hemo_bleed", 16511, 2, "At60", 0.01), ("hemo_dur", 16511, 0, "s:DurationMs", 0.001), ("hemo_cost", 16511, 0, "Cost", 1.0),
    ("shank_x", 1329549, 0, "At60", 0.01), ("shank_energy", 1329549, 1, "At60", 1.0), ("shank_cost", 1329549, 0, "Cost", 1.0), ("shank_cd", 1329549, 0, "s:CooldownMs", 0.001),
    ("venom_instant", 1310703, 0, "At60", 0.01), ("venom_deadly", 1310703, 1, "At60", 0.01), ("venom_chance", 1310703, 2, "At60", 0.01), ("venom_dur", 1310703, 0, "s:DurationMs", 0.001),
    ("knife_cp", 1329285, 0, "At60", 1.0), ("knife_cost", 1329285, 2, "At60", -1.0), ("knife_dur", 1329285, 0, "s:DurationMs", 0.001),
    ("slice_haste", 6774, 1, "At60", 0.01), ("slice_dur", 6774, 0, "s:DurationMs", 0.001), ("slice_cost", 6774, 0, "Cost", 1.0),
    ("premed_cp", 14183, 0, "At60", 1.0), ("premed_cd", 14183, 0, "s:CooldownMs", 0.001),
    ("muti_add", 1241586, 0, "At60", 1.0), ("muti_x", 1241586, 1, "At60", 0.01), ("muti_cp", 1241584, 0, "At60", 1.0), ("muti_poison", 1241584, 3, "At60", 0.01), ("muti_cost", 1241584, 0, "Cost", 1.0),
    ("poised_cost", 1328826, 0, "At60", -1.0),
    ("deadly4_tick", 11354, 0, "At60", 1.0), ("deadly5_tick", 25349, 0, "At60", 1.0), ("deadly_dur", 11354, 0, "s:DurationMs", 0.001), ("deadly_chance", 11354, 0, "s:ProcChance", 0.01),
    ("instant_dmg", 11337, 0, "At60", 1.0), ("instant_var", 11337, 0, "Variance", 1.0), ("instant_chance", 11337, 0, "s:ProcChance", 0.01),
    ("rush_regen", 13750, 0, "At60", 0.01), ("rush_dur", 13750, 0, "s:DurationMs", 0.001), ("rush_cd", 13750, 0, "s:CooldownMs", 0.001),
    ("flurry_haste", 13877, 0, "At60", 0.01), ("flurry_dur", 13877, 0, "s:DurationMs", 0.001), ("flurry_cd", 13877, 0, "s:CooldownMs", 0.001), ("flurry_cost", 13877, 0, "Cost", 1.0),
    ("cold_crit", 14177, 0, "At60", 0.01), ("cold_cd", 14177, 0, "s:CooldownMs", 0.001), ("vanish_cd", 1857, 0, "s:CategoryCooldownMs", 0.001), ("prep_cd", 14185, 0, "s:CooldownMs", 0.001),
    ("relentless_energy", 14181, 0, "At60", 1.0), ("head_rush", 28813, 0, "At60", 1.0), ("flawless", 1310711, 0, "At60", -1.0), ("splatter_rupture", 1329256, 0, "At60", 0.001), ("splatter_garrote", 1329256, 1, "At60", 0.001),
    ("grave_share", 1260189, 0, "At60", 0.01), ("grave_chance", 1260189, 0, "s:ProcChance", 0.01), ("grave_icd", 1260189, 0, "s:ICDMs", 0.001),
    ("malice[]", 14138, 0, "Curve", 1.0), ("ruthlessness[]", 14156, 0, "Curve", 0.01), ("better_expose[]", 14168, 0, "Curve", -1.0), ("better_slice[]", 14165, 0, "Curve", 0.01), ("vigor[]", 14983, 0, "Curve", 1.0), ("lethality[]", 14128, 0, "Curve", 0.01),
    ("vile_instant[]", 16513, 0, "Curve", 0.01), ("vile_deadly[]", 16513, 1, "Curve", 0.01), ("better_poisons[]", 14113, 0, "Curve", 0.01), ("relentless[]", 14179, 0, "Curve", 0.01), ("seal_fate[]", 14186, 0, "Curve", 0.01),
    ("coup[]", 14162, 0, "Curve", 0.01), ("coup_mark[]", 14162, 1, "Curve", 0.01), ("efficient[]", 13732, 0, "Curve", -1.0), ("wounds_bs[]", 1224716, 0, "Curve", 0.01), ("wounds_cp[]", 1224716, 1, "Curve", 0.01), ("wounds_muti[]", 1224716, 2, "Curve", 0.01),
    ("precision[]", 13705, 0, "Curve", 1.0), ("composure[]", 1329265, 0, "Curve", -1.0), ("weapon_expertise[]", 30919, 0, "Curve", 1.0), ("aggression[]", 18427, 0, "Curve", 0.01), ("dual_wield[]", 13715, 0, "Curve", 0.01),
    ("hack_crit[]", 13960, 0, "Curve", 0.01), ("hack_armor[]", 13960, 1, "Curve", 0.01), ("hack_extra[]", 13960, 2, "Curve", 0.01), ("steel_energy[]", 1329284, 0, "Curve", 1.0), ("steel_cd[]", 1329284, 1, "Curve", -0.001),
    ("opportunity[]", 14057, 0, "Curve", 0.01), ("opportunity_dot[]", 14057, 1, "Curve", 0.01), ("dirty_deeds[]", 14082, 0, "Curve", -1.0), ("better_ambush[]", 14079, 0, "Curve", 0.01), ("initiative[]", 13976, 0, "Curve", 0.01),
    ("serrated_armor[]", 14171, 0, "Curve", 0.01), ("serrated_rupture[]", 14171, 1, "Curve", 0.01), ("elusive[]", 13981, 0, "Curve", -0.001), ("boot_knife[]", 1329286, 0, "Curve", 0.01),
    ("motw", 9885, 1, "At60", 1.0), ("kings", 25898, 0, "At60", 0.01), ("might", 25782, 0, "At60", 1.0), ("battle_shout", 11551, 0, "At60", 1.0), ("strength_totem", 10441, 0, "At60", 1.0), ("agility_totem", 10626, 0, "At60", 1.0),
    ("windfury_ap", 10612, 1, "At60", 1.0), ("howl", 24597, 0, "At60", 1.0), ("lodestone", 1230164, 0, "At60", 1.0), ("wheel", 1230172, 0, "At60", 1.0), ("lute", 1230653, 1, "At60", 1.0),
    ("sunder", 11597, 0, "At60", -1.0), ("faerie_fire", 9907, 0, "At60", -1.0), ("arthas", 11374, 0, "At60", 1.0), ("leader", 24932, 0, "At60", 1.0),
];
/// Spells whose changes are worth telling, besides those above.
pub const WATCH: &[u64] = &[11294, 11281, 25300, 11269, 11290, 11275, 11300, 31016, 1325758, 11198, 14278, 1329326, 16511, 1329549, 1310703, 1329285, 6774, 14183, 1241584, 1241586, 1241590, 1328826, 11354, 25349, 11337, 13750, 13877, 14177, 1857, 14185, 14181,
    14138, 14156, 14168, 14165, 14983, 1329256, 14128, 16513, 14113, 14179, 14186, 14162, 13732, 1224716, 13705, 1329265, 1310711, 30919, 18427, 13715, 13960, 1329284, 14057, 14082, 14079, 13976, 14171, 13981, 1329286, 1260189, 1259812, 20572,
    9885, 25898, 25782, 11551, 10441, 10626, 10612, 24597, 11597, 9907, 11374, 24932];

/// The numbers of the rogue's abilities, talents (one per rank) and the raid's buffs, as `convert.rs` reads them.
macro_rules! numbers { ($($n:ident)*; $($t:ident)*) => { #[derive(Clone, Debug, Deserialize)] pub struct K { $(pub $n: f64,)* $(pub $t: Vec<f64>,)* } } }
numbers!(ss_add ss_cost bs_add bs_x bs_cost bs9_add ambush_add ambush_x ambush_cost garrote_tick garrote_dur garrote_cost rupture_tick rupture_cp rupture_dur rupture_cost evis_dmg evis_var evis_cp evis_cost evis9_dmg evis9_cp
    mark_dur mark_cd mark_cost expose_cp expose_dur expose_cost ghostly_x ghostly_dagger ghostly_cost ghostly_cd ghostly_window hemo_x hemo_dagger hemo_bleed hemo_dur hemo_cost shank_x shank_energy shank_cost shank_cd
    venom_instant venom_deadly venom_chance venom_dur knife_cp knife_cost knife_dur slice_haste slice_dur slice_cost premed_cp premed_cd muti_add muti_x muti_cp muti_poison muti_cost poised_cost
    deadly4_tick deadly5_tick deadly_dur deadly_chance instant_dmg instant_var instant_chance rush_regen rush_dur rush_cd flurry_haste flurry_dur flurry_cd flurry_cost cold_crit cold_cd vanish_cd prep_cd
    relentless_energy head_rush flawless splatter_rupture splatter_garrote grave_share grave_chance grave_icd
    motw kings might battle_shout strength_totem agility_totem windfury_ap howl lodestone wheel lute sunder faerie_fire arthas leader;
    malice ruthlessness better_expose better_slice vigor lethality vile_instant vile_deadly better_poisons relentless seal_fate coup coup_mark efficient wounds_bs wounds_cp wounds_muti precision composure weapon_expertise aggression dual_wield
    hack_crit hack_armor hack_extra steel_energy steel_cd opportunity opportunity_dot dirty_deeds better_ambush initiative serrated_armor serrated_rupture elusive boot_knife);

/// Icons of the breakdown and of the buffs: a spell each.
pub const ABILITIES: &[(&str, u64)] = &[("Main hand", 768), ("Off hand", 674), ("Windfury Totem", 10610), ("Sinister Strike", 11294), ("Backstab", 11281), ("Hemorrhage", 16511), ("Mutilate (main hand)", 1241584), ("Mutilate (off hand)", 1241584), ("Ghostly Strike", 14278),
    ("Shank", 1329549), ("Ambush", 11269), ("Garrote", 11290), ("Eviscerate", 11300), ("Rupture", 11275), ("Death Mark", 1325758), ("Instant Poison", 11337), ("Deadly Poison", 11354), ("Hack and Slash", 13960), ("Slice and Dice", 6774), ("Expose Armor", 11198),
    ("Blade Flurry", 13877), ("Adrenaline Rush", 13750), ("Cold Blood", 14177), ("Premeditation", 14183), ("Vanish", 1857), ("Preparation", 14185), ("Venom", 1310703), ("Boot Knife", 1329286)];
pub const BUFFS: &[&str] = &["Gift of the Wild:mark_of_the_wild", "Blessing of Kings:kings", "Blessing of Might:might", "Battle Shout:battle_shout", "Strength of Earth Totem:strength_totem", "Grace of Air Totem:agility_totem", "Windfury Totem:windfury_totem", "Leader of the Pack:leader_of_the_pack",
    "Furious Howl:furious_howl", "Sharpening Wheel:sharpening_wheel", "Lodestone:lodestone", "Enchanted Lute:enchanted_lute", "Sunder Armor:sunder", "Faerie Fire:faerie_fire", "Curse of Recklessness:curse_of_recklessness", "Gift of Arthas:gift_of_arthas"];

/// Talents that change a rogue's damage in this simulator.
pub const USEFUL: [&[usize]; 3] = [&[2, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 15, 16], &[0, 1, 3, 5, 9, 11, 12, 13, 14, 15, 16, 17, 18], &[2, 3, 5, 7, 8, 9, 10, 11, 14, 15, 16, 17]];
/// Stats a rule can ask for: key, name, and roughly what one more is worth at most (DPS).
pub const STATS: &[(&str, &str, f64)] = &[("sta", "Stamina", 1.0), ("hit", "% hit", 15.0), ("exp", "% expertise", 15.0), ("crit", "% crit", 10.0)];
pub fn stat(s: &Sheet, k: &str) -> f64 { match k { "sta" => s.sta, "hit" => s.hit, "exp" => s.exp, _ => s.crit } }
/// Stat weights: name, how much more of it, and as what; the last is weapon DPS.
pub fn weights() -> Vec<(&'static str, f64, St, f64)> {
    let st = |f: &dyn Fn(&mut St)| { let mut x = St::default(); f(&mut x); x };
    vec![("Strength", 20.0, st(&|x| x.str = 20.0), 0.0), ("Agility", 20.0, st(&|x| x.agi = 20.0), 0.0), ("Attack power", 40.0, st(&|x| x.ap = 40.0), 0.0), ("Critical strike rating", 14.0, st(&|x| x.crit = 14.0), 0.0), ("Hit rating", 10.0, st(&|x| x.hit = 10.0), 0.0),
        ("Haste rating", 10.0, st(&|x| x.haste = 10.0), 0.0), ("Expertise rating", 10.0, st(&|x| x.exp = 10.0), 0.0), ("Armor penetration", 100.0, st(&|x| x.arp = 100.0), 0.0), ("Main hand DPS", 2.0, St::default(), 2.0), ("Off hand DPS", 2.0, st(&|x| x.wskill = 0.0), -2.0)]
}

/// What else wowsims has to know about a character: the poisons, and the two switches of its rotation that its page sets.
pub fn dress(p: &mut serde_json::Value, s: &crate::stats::Setup) {
    p["consumables"] = serde_json::json!({"mh_weapon_imbue_id": s.poison(0), "oh_weapon_imbue_id": s.poison(1)});
    let t = crate::stats::Talents::parse(&s.talents);
    let dagger = s.gear.get(14).and_then(|g| crate::data::db().item(g.id)).is_some_and(|i| i.wt.as_deref() == Some("Dagger"));
    for v in p["rotation"]["valueVariables"].as_array_mut().into_iter().flatten() {
        let on = match v["name"].as_str() { Some("Use Slice and Dice") => t.a(5) == 3.0, Some("Use Backstab") => dagger && t.a(16) == 0.0 && t.s(15) == 0.0, _ => continue };
        v["value"] = serde_json::json!({"const": {"val": on.to_string()}});
    }
}
/// What a log leaves out about a character: nothing for a rogue.
pub fn as_logged(_: &mut crate::stats::Setup, _: &crate::stats::Setup) {}
pub fn as_wowsims(s: &mut crate::stats::Setup) { s.prepull = true; s.stealth = false }
