//! Turns the files of a wowsims/forever checkout into this simulator's data: items with their effects, enchants, sets,
//! consumables, tooltips, talents, and the numbers of the class's abilities, talents and raid buffs.
pub use crate::class::FILES;
use crate::class::{self, NUMBERS, WATCH};
use crate::golit::Go;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

pub struct Built { pub db: Value, pub tips: Value, pub talents: Value }

const CHILI: u64 = 12217;
/// Elemental Sharpening Stone and the spell its enchant puts on the wearer: the item table leaves its crit out.
const CRIT_STONE: (u64, u64) = (18262, 22755);
/// Below level 30 but still used at 60: everything that is neither food, elixir, scroll nor potion, and this elixir and the chili.
const MINOR_FORCE: u64 = 247755;
const SLOT: [&str; 15] = ["", "head", "neck", "shoulder", "back", "chest", "wrist", "hands", "waist", "legs", "feet", "finger", "trinket", "weapon", "ranged"];
const ATTR: [&str; 5] = ["str", "agi", "sta", "int", "spi"];
/// White swing, druid melee ability, Windfury strike, harmful spell (Faerie Fire).
const W: u64 = 1; const SP: u64 = 2; const WF: u64 = 4; const SPELL: u64 = 8;
/// A ranged ability, which some of a paladin's judgements count as.
const FAR: u64 = 16;
/// Any spell cast, whether or not it hits.
const CASTS: u64 = 256;

type Stats = BTreeMap<&'static str, f64>;
/// Spell damage and what belongs to it count for classes that have spells.
fn stat(k: usize) -> Option<&'static str> { Some(match k { 5 if class::SPELLS => "sp", 9 if class::SPELLS => "holy", 0 => "str", 1 => "agi", 2 => "sta", 3 => "int", 13 => "spi", 14 | 16 => "ap", 17 => "hit", 18 => "crit", 19 => "haste", 20 => "arp", 21 => "exp", 27 | 28 => "armor", 31 => "mp5", 32 => "arcane", 33 => "fire", 34 => "frost", 35 => "nature", 36 => "shadow", 37 => "phys", _ => return None }) }
fn pseudo(k: usize) -> Option<&'static str> { Some(match k { 13 if class::SPELLS => "shitp", 15 if class::SPELLS => "scritp", 22 if class::SPELLS => "shastep", 12 => "hitp", 14 => "critp", 20 => "hastep", 27 => "expp", 37 => "wskill", _ => return None }) }
fn pairs(v: &Value) -> Vec<(usize, f64)> {
    match v { Value::Object(o) => o.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v.as_f64()?))).collect(), Value::Array(a) => a.iter().enumerate().filter_map(|(k, v)| Some((k, v.as_f64()?))).collect(), _ => vec![] }
}
fn conv(s: &Value, p: &Value) -> Stats {
    let mut o = Stats::new();
    for (k, v) in pairs(s) { if let (true, Some(n)) = (v != 0.0, stat(k)) { *o.entry(n).or_default() += v } }
    for (k, v) in pairs(p) { if let (true, Some(n)) = (v != 0.0, pseudo(k)) { *o.entry(n).or_default() += v } }
    for v in o.values_mut() { *v = (*v * 1e4).round() / 1e4 }
    o
}
/// Set effects that a strike of Windfury Totem never sets off, as wowsims lists them.
const DEAF: [u64; 2] = [450625, 450626];
const RESIST: &str = "arcane fire frost nature shadow";
const MAGIC: &str = "sp holy shitp scritp shastep";
fn any(s: &Stats, names: &str) -> bool { names.split(' ').chain(MAGIC.split(' ')).any(|n| s.get(n).map_or(false, |v| *v != 0.0)) }
fn f(v: &Value) -> f64 { v.as_f64().unwrap_or(0.0) }
fn u(v: &Value) -> u64 { v.as_u64().or_else(|| v.as_f64().map(|x| x.max(0.0) as u64)).unwrap_or(0) }
fn list(v: &Value) -> impl Iterator<Item = &Value> { v.as_array().into_iter().flatten() }
fn text(v: &Value) -> &str { v.as_str().unwrap_or("") }

struct Rows { r: HashMap<u64, Value>, curves: Value }
impl Rows {
    fn get(&self, id: u64) -> Option<&Value> { self.r.get(&id) }
    fn fx(&self, id: u64) -> &[Value] { self.get(id).and_then(|r| r["Effects"].as_array()).map_or(&[], |v| v) }
    /// An effect's value for a level 60 caster.
    /// Damage keeps its fraction, everything else is the whole number the tooltip shows.
    fn at60(e: &Value) -> f64 {
        let top = match f(&e["MaxLevel"]) { x if x > 0.0 => x.min(60.0), _ => 60.0 };
        let v = (f(&e["BasePoints"]) as f32 + f(&e["PPL"]) as f32 * (top - f(&e["BaseLevel"])).max(0.0) as f32) as f64;
        if text(&e["Type"]) == "E_SCHOOL_DAMAGE" || text(&e["Aura"]) == "A_PERIODIC_DAMAGE" { v } else { v.floor() }
    }
    /// What an aura listens to.
    /// Effects that name damage also answer abilities that land without damage of their own but leave a bleed.
    fn dry(&self, id: u64) -> u64 { if class::DRY != 0 && self.get(id).is_some_and(|r| text(&r["ProcHint"]).contains("ProcHintDamage")) { class::DRY } else { 0 } }
    fn mask(&self, id: u64) -> Option<u64> {
        let pf = u(&self.get(id)?["ProcFlags"]["0"]);
        Some(if pf & 0x4 != 0 { W | WF } else { 0 } | if pf & 0x10 != 0 { SP } else { 0 } | if pf & 0x10000 != 0 { SPELL } else { 0 } | if class::SPELLS && pf & 0x100 != 0 { FAR } else { 0 })
    }
    /// The temporary effect a triggered spell puts on whoever wears the item, as an action.
    fn boon(&self, id: u64) -> Option<Value> {
        let r = self.get(id)?;
        let (dur, mut st) = (f(&r["DurationMs"]) / 1000.0, Stats::new());
        for e in self.fx(id) {
            let (bp, mi) = (f(&e["BasePoints"]), e["Misc"].as_i64().unwrap_or(0));
            let mut add = |k: &'static str| *st.entry(k).or_default() += bp;
            match text(&e["Aura"]) {
                "A_MOD_ATTACK_POWER" => add("ap"),
                "A_MOD_STAT" => for (k, a) in ATTR.iter().enumerate() { if mi == -1 || mi == k as i64 { add(a) } },
                "A_MOD_DAMAGE_DONE" if class::SPELLS && mi & 2 != 0 => add(if mi == 2 { "holy" } else { "sp" }),
                _ if has(e, &HASTE) => add("hastep"),
                _ if class::SPELLS && has(e, &CAST) => add("shastep"),
                _ => {}
            }
        }
        (dur > 0.0 && !st.is_empty()).then(|| json!({"t": "buff", "dur": dur, "stats": st, "max": u(&r["MaxStack"]).max(1)}))
    }
    /// Damage, bleed, buff and resource actions of a triggered spell.
    fn actions(&self, id: u64) -> Vec<Value> {
        let Some(r) = self.get(id) else { return vec![] };
        let (phys, dur) = (r["School"].as_u64().unwrap_or(1) == 1, f(&r["DurationMs"]) / 1000.0);
        self.fx(id).iter().filter_map(|e| {
            let (t, a, bp, var) = (text(&e["Type"]), text(&e["Aura"]), f(&e["BasePoints"]), f(&e["Variance"]));
            Some(match (t, a) {
                ("E_SCHOOL_DAMAGE", _) => json!({"t": "dmg", "phys": phys, "min": bp * (1.0 - var / 2.0), "max": bp * (1.0 + var / 2.0), "apc": f(&e["APCoef"])}),
                ("E_HEALTH_LEECH", _) => json!({"t": "dmg", "phys": false, "min": bp, "max": bp, "apc": 0, "leech": true}),
                (_, "A_PERIODIC_DAMAGE") if dur > 0.0 => json!({"t": "dot", "phys": phys, "tick": bp, "per": e["PeriodMs"].as_f64().unwrap_or(3000.0) / 1000.0, "dur": dur}),
                ("E_ADD_EXTRA_ATTACKS", _) => json!({"t": "extra", "n": bp as u64}),
                ("E_ENERGIZE", _) if u(&e["Misc"]) == 0 => json!({"t": "mana", "amt": bp}),
                ("E_ENERGIZE", _) if u(&e["Misc"]) == 3 => json!({"t": "energy", "amt": bp}),
                (_, "A_MOD_ARMOR_NO_MODS") if bp < 0.0 => json!({"t": "sunder", "amt": -bp, "stacks": u(&r["MaxStack"]).max(1), "dur": dur}),
                _ => return None,
            })
        }).collect()
    }
}
fn has(e: &Value, names: &[&str]) -> bool { names.contains(&text(&e["Aura"])) }
const CAST: [&str; 3] = ["A_MOD_CASTING_SPEED_NOT_STACK", "A_HASTE_SPELLS", "A_MOD_CASTING_SPEED"];
const HASTE: [&str; 3] = ["A_MOD_MELEE_HASTE_3", "A_MOD_MELEE_HASTE", "A_MOD_MELEE_RANGED_HASTE_2"];

/// The game's creature types to the simulator's.
fn mob(game: usize) -> Option<u32> { Some(match game { 1 => 1, 2 => 3, 3 => 2, 4 => 4, 5 => 5, 6 => 8, 7 => 6, 9 => 7, _ => return None }) }

/// Items that wowsims knows no source of, but players have: quest rewards, and what somebody wore in a log or got from a boss.
const SEEN: [u64; 5] = [227935, 266152, 266153, 276786, 278972];
/// 1: can be had now. The game's files also hold what comes later, or what belongs to other versions of the game. wowsims
/// marks what comes from raids and events that are not open; an item without any source, or from the old PvP ranks, which
/// nobody sells, counts as later too.
fn phase(i: &Value) -> u64 {
    let nowhere = list(&i["sources"]).all(|s| s.get("pvp").is_some_and(|p| p["rankGear"].as_bool() != Some(true)));
    if nowhere && !SEEN.contains(&u(&i["id"])) { 2 } else { i["phase"].as_u64().unwrap_or(1) }
}

const CRAFT: [&str; 12] = ["", "Alchemy", "Blacksmithing", "Enchanting", "Engineering", "Herbalism", "", "", "Leatherworking", "Mining", "Skinning", "Tailoring"];
const LEVEL: [&str; 9] = ["", "Hated", "Hostile", "Unfriendly", "Neutral", "Friendly", "Honored", "Revered", "Exalted"];
/// Every way to get an item, for the page: what kind it is and what has to be known about it. Sides: 1 Alliance, 2 Horde, 0 both.
/// raid, dungeon, world: who drops it, where; craft: the profession, and whether only who has it can wear it;
/// quest: its name, where, side; rep: whose, how much of it, side; pvp: whether it takes a rank, side; sold: by whom, where, side
fn ways(i: &Value, zone: &HashMap<u64, &str>, npc: &HashMap<u64, &str>, rep: &HashMap<u64, &str>) -> Vec<Value> {
    let (at, only) = (|x: &Value| zone.get(&u(&x["zoneId"])).copied().unwrap_or(""), u(&i["factionRestriction"]));
    let side = |x: &Value, k: &str| if only > 0 { only } else { u(&x[k]) };
    let mut v: Vec<Value> = vec![];
    for s in list(&i["sources"]) {
        let w = if let Some(d) = s.get("drop") {
            let kind = match u(&d["difficulty"]) { 0 => "world", 1 => "dungeon", _ => "raid" };
            json!([kind, npc.get(&u(&d["npcId"])).copied().or(d["otherName"].as_str()).unwrap_or(""), at(d)])
        } else if let Some(c) = s.get("crafted") { json!(["craft", CRAFT.get(u(&c["profession"]) as usize).unwrap_or(&""), (u(&i["requiredProfession"]) > 0) as u32]) }
        else if let Some(q) = s.get("quest") { json!(["quest", text(&q["name"]), at(q), side(q, "faction")]) }
        else if let Some(x) = s.get("rep") { json!(["rep", rep.get(&u(&x["repFactionId"])).unwrap_or(&""), LEVEL[(u(&x["repLevel"]) as usize).min(8)], side(x, "factionId")]) }
        else if let Some(p) = s.get("pvp") { json!(["pvp", p["rankGear"].as_bool().unwrap_or(false) as u32, side(p, "faction")]) }
        else if let Some(q) = s.get("soldBy") { json!(["sold", text(&q["npcName"]), at(q), side(q, "faction")]) }
        else { continue };
        if !v.contains(&w) { v.push(w) }
    }
    v
}
fn source(i: &Value, zone: &HashMap<u64, &str>, npc: &HashMap<u64, &str>, rep: &HashMap<u64, &str>) -> String {
    for s in list(&i["sources"]) {
        if let Some(d) = s.get("drop") { // a chest or a fight of several has a name of its own
            let v: Vec<&str> = [npc.get(&u(&d["npcId"])).copied().or(d["otherName"].as_str()), zone.get(&u(&d["zoneId"])).copied()].into_iter().flatten().filter(|x| !x.is_empty()).collect(); return if v.is_empty() { "Drop".into() } else { v.join(" · ") } }
        if let Some(c) = s.get("crafted") { return match CRAFT.get(u(&c["profession"]) as usize) { Some(n) if !n.is_empty() => format!("Crafted: {n}"), _ => "Crafted".into() } }
        if let Some(q) = s.get("quest") { return format!("Quest: {}", text(&q["name"])) }
        if let Some(x) = s.get("rep") { return match rep.get(&u(&x["repFactionId"])) { Some(n) => format!("Reputation: {n}, {}", LEVEL[(u(&x["repLevel"]) as usize).min(8)]), None => "Reputation".into() } }
        if let Some(p) = s.get("pvp") { return if p["rankGear"].as_bool() == Some(true) { "PvP rank" } else { "PvP" }.into() }
        if let Some(q) = s.get("soldBy") { return format!("Vendor: {}", text(&q["npcName"])) }
    }
    String::new()
}

pub fn convert(files: &HashMap<String, String>) -> Result<Built, String> {
    let file = |n: &str| files.get(n).ok_or_else(|| format!("{n} is missing"));
    let parse = |n: &str| -> Result<Value, String> { serde_json::from_str(file(n)?).map_err(|e| format!("{n}: {e}")) };
    let (db, tt, tree) = (parse(FILES[0])?, parse(FILES[1])?, parse(FILES[3])?);
    let go = file(FILES[2])?;
    let Value::Array(rows) = Go::var(go, "generatedSpells")? else { return Err("the spell list has an unknown form".into()) };
    let s = Rows { r: rows.into_iter().map(|r| (u(&r["ID"]), r)).collect(), curves: Go::var(go, "generatedCurves")? };
    let hand: Value = serde_json::from_str(class::BY_HAND).unwrap();
    let source_text: String = FILES[4..].iter().filter_map(|n| files.get(*n)).map(|s| s.as_str()).collect::<Vec<_>>().join("\n");

    // which spell sets off an item's proc, from the registrations of wowsims
    let mut trig: HashMap<u64, u64> = HashMap::new();
    let ids = Regex::new(r"\{ItemID: (\d+)").unwrap();
    for m in Regex::new(r"(?s)TriggerSpellID: (\d+)(.*?)\n\t+\}\)").unwrap().captures_iter(&source_text) { for i in ids.captures_iter(&m[2]) { trig.insert(i[1].parse().unwrap(), m[1].parse().unwrap_or(0)); } }

    let named = |k: &str| -> HashMap<u64, &str> { list(&db[k]).map(|z| (u(&z["id"]), text(&z["name"]))).collect() };
    let (zone, npc, rep) = (named("zones"), named("npcs"), named("factions"));
    let suffix: HashMap<u64, &Value> = list(&db["randomSuffixes"]).map(|x| (u(&x["id"]), x)).collect();
    let null = Value::Null;
    let mine = |i: &Value| i.get("classAllowlist").map_or(true, |c| list(c).any(|x| u(x) == class::ID) || list(c).next().is_none());

    // ---- items
    let mut items: Vec<Value> = vec![];
    for i in list(&db["items"]) {
        let (id, ty) = (u(&i["id"]), u(&i["type"]) as usize);
        if !mine(i) || ty == 0 || ty >= SLOT.len() || u(&i["armorType"]) > class::ARMOR || ty == 13 && !class::WEAPONS.contains(&u(&i["weaponType"])) || ty == 13 && !class::TWO_HANDED && u(&i["handType"]) == 4 || ty == 14 && !class::RANGED.contains(&u(&i["rangedWeaponType"])) { continue }
        let sc = &i["scalingOptions"]["0"];
        let mut o = Map::new();
        let st = conv(&sc["stats"], &i["pseudoStats"]);
        for (k, v) in [("id", json!(id)), ("n", i["name"].clone()), ("s", json!(SLOT[ty])), ("il", sc["ilvl"].clone()), ("q", json!(i["quality"].as_u64().unwrap_or(1))), ("ph", json!(phase(i))), ("src", json!(source(i, &zone, &npc, &rep))), ("ic", json!(text(&i["icon"]))), ("st", json!(st))] { o.insert(k.into(), v); }
        let w = ways(i, &zone, &npc, &rep); if !w.is_empty() { o.insert("from".into(), json!(w)); }
        if i["unique"].as_bool() == Some(true) { o.insert("u".into(), json!(1)); }
        if u(&i["limitCategory"]) != 0 { o.insert("lc".into(), json!([i["limitCategory"], u(&i["limitQuantity"]).max(1)])); }
        if !text(&i["setName"]).is_empty() { o.insert("set".into(), i["setName"].clone()); }
        if ty == 13 {
            let hand = i["handType"].as_u64().unwrap_or(3);
            o.insert("wt".into(), json!(match u(&i["weaponType"]) { 1 => "Axe", 9 => "Sword", 2 => "Dagger", 3 => "Fist", 4 => "Mace", 5 => "Held", 6 => "Polearm", 7 => "Shield", _ => "Staff" }));
            o.insert("hand".into(), json!(match hand { 1 => "mh", 2 => "1h", 4 => "2h", _ => "oh" }));
            if (hand != 3 || !class::TWO_HANDED) && f(&sc["unroundedDps"]) > 0.0 {
                o.insert("dps".into(), sc["unroundedDps"].clone()); o.insert("spd".into(), json!(i["weaponSpeed"].as_f64().unwrap_or(1.0)));
                o.insert("wd".into(), json!([sc["weaponDamageMin"].as_f64().unwrap_or(1.0), sc["weaponDamageMax"].as_f64().unwrap_or(1.0)])); o.insert("magic".into(), json!(u(&i["spellSchool"]) > 1));
            }
        }
        let vs: Vec<Value> = list(&sc["mobTypeStats"]).flat_map(|m| { let c = conv(&m["unitStats"]["stats"], &null); list(&m["mobTypes"]).filter(|_| !c.is_empty()).map(|t| json!([t, c])).collect::<Vec<_>>() }).collect();
        if !vs.is_empty() { o.insert("vs".into(), json!(vs)); }
        let at: Vec<Value> = list(&sc["areaStats"]).map(|a| (u(&a["areaType"]), conv(&a["unitStats"]["stats"], &a["unitStats"]["pseudoStats"]))).filter(|a| !a.1.is_empty()).map(|a| json!([a.0, a.1])).collect();
        if !at.is_empty() { o.insert("at".into(), json!(at)); }
        // weapon skill counts for the weapon it names; the cat's paw has a stat of its own
        let skill: Vec<Value> = list(&sc["weaponSkills"]).filter_map(|w| Some(json!([match u(&w["skill"]) { 1 => "Axe", 3 => "Mace", 5 => "Sword", 9 => "Dagger", 10 => "Fist", 2 if class::TWO_HANDED => "Two-handed Axe", 4 if class::TWO_HANDED => "Two-handed Mace", 6 if class::TWO_HANDED => "Two-handed Sword", 7 if class::TWO_HANDED => "Polearm", _ => return None }, w["value"]]))).collect();
        if class::SKILLS && !skill.is_empty() { o.insert("skill".into(), json!(skill)); }
        let sfx: Vec<Value> = list(&i["randomSuffixOptions"]).filter_map(|x| {
            let x = suffix.get(&u(x))?;
            // the suffix states shares of the item's stat budget; the game rounds each stat
            let mut c = Stats::new();
            for (k, v) in pairs(&x["unitStats"]["stats"]) { if let (true, Some(n)) = (v != 0.0, stat(k)) { let v = (v * f(&sc["randPropPoints"]) / 1e4).round(); if v != 0.0 { *c.entry(n).or_default() += v } } }
            for (k, v) in pairs(&x["unitStats"]["pseudoStats"]) { if let (true, Some(n)) = (v != 0.0, pseudo(k)) { *c.entry(n).or_default() += v } }
            any(&c, &format!("str agi ap hit crit haste exp arp phys hitp critp int spi {RESIST}")).then(|| json!([x["id"], x["name"], c]))
        }).collect();
        if !sfx.is_empty() { o.insert("sfx".into(), json!(sfx)); }
        let (fx, note) = effects(i, id, ty, &s, &hand, &trig);
        if !fx.is_empty() { o.insert("fx".into(), json!(fx)); }
        if !note.is_empty() { o.insert("note".into(), json!(note)); }
        items.push(Value::Object(o));
    }

    // ---- enchants
    let mut ench = vec![];
    let speed = Regex::new(r"movement speed by (\d+)%").unwrap();
    let mut seen = HashSet::new();
    for e in list(&db["enchants"]) {
        let id = u(&e["effectId"]);
        // scopes, a fishing line, and a quest item that is no enchant
        if !mine(e) || u(&e["type"]) == 14 || [2603, 8726].contains(&id) { continue }
        let (st, wd) = (conv(&e["unitStats"]["stats"], &e["unitStats"]["pseudoStats"]), f(&e["weaponDamage"]));
        let proc = |ppm: f64, act: Value| json!([{"k": "proc", "ppm": ppm, "icd": 0, "mask": class::ON_WEAPON, "weapon": true, "act": [act]}]);
        let fx = match id {
            1900 => proc(1.0, json!({"t": "buff", "dur": 15, "stats": {"str": 100}, "max": 1})),
            803 => proc(6.0, json!({"t": "dmg", "phys": false, "min": 40, "max": 40, "apc": 0})),
            1898 => proc(4.0, json!({"t": "dmg", "phys": false, "min": 30, "max": 30, "apc": 0, "leech": true})),
            _ => Value::Null,
        };
        let useful = !fx.is_null() || wd != 0.0 || any(&st, "str agi ap hit crit haste exp arp phys hitp critp hastep int spi mp5");
        // what else it does, for enchants somebody wants for another reason than damage
        let raw: Vec<f64> = list(&e["unitStats"]["stats"]).map(f).collect();
        let other = [(if class::SPELLS { 99 } else { 5 }, "spell power"), (29, "health"), (30, "mana"), (38, "armor")];
        let mut what: Vec<String> = other.iter().filter_map(|&(k, n)| raw.get(k).filter(|x| **x != 0.0).map(|x| format!("{x} {n}"))).collect();
        let says = |id: &Value| list(&tt["spells"][u(id).to_string()]["d"]).map(text).collect::<String>();
        if let Some(c) = speed.captures(&list(&e["applySpellIds"]).map(says).collect::<String>()) { what.push(format!("{}% movement speed", &c[1])) }
        // on weapons: what does nothing for damage, and what adds some that is not simulated (7940: nobody knows its proc rate)
        match id {
            37 => what.push("cannot be disarmed".into()), 1894 => what.push("slows the enemy".into()), 1899 => what.push("weakens the enemy's hits".into()),
            8216 => what.push("more Spirit at times".into()), 8721 => what.push("heals when dodged or parried".into()), _ => {}
        }
        let missing = [36, 249, 853, 854, 912, 7210, 7940, 7943].contains(&id) || class::SPELLS && [7941, 7942, 8217].contains(&id);
        for ty in std::iter::once(&e["type"]).chain(list(&e["extraTypes"])) {
            let ty = u(ty) as usize;
            if ty >= SLOT.len() || !seen.insert((id, ty)) || u(&e["enchantType"]) == 2 { continue }
            let mut o = json!({"id": id, "n": text(&e["name"]).replace("Enchant ", ""), "s": SLOT[ty], "ph": e["phase"].as_u64().unwrap_or(1), "st": st});
            if wd != 0.0 { o["wd"] = json!(wd) }
            if u(&e["enchantType"]) == 1 { o["two"] = json!(1) }
            if !fx.is_null() { o["fx"] = fx.clone() }
            if !useful && missing { o["missing"] = json!(1) }
            if !useful { o["idle"] = json!(1); if !what.is_empty() { o["what"] = json!(what.join(", ")) } }
            ench.push(o);
        }
    }

    // ---- consumables
    let mut cons = vec![];
    for c in list(&db["consumables"]) {
        if !mine(c) || f(&c["lvl"]) < 30.0 && u(&c["type"]) != 7 && ![MINOR_FORCE, CHILI].contains(&u(&c["id"])) { continue }
        let te = &c["temporaryEnchant"];
        let mut st = conv(&c["unitStats"]["stats"], &c["unitStats"]["pseudoStats"]);
        for (k, v) in conv(&te["unitStats"]["stats"], &te["unitStats"]["pseudoStats"]) { *st.entry(k).or_default() += v }
        let wd = f(&te["weaponDamage"]);
        if u(&c["id"]) == CRIT_STONE.0 { let v: f64 = s.fx(CRIT_STONE.1).iter().filter(|q| text(&q["Aura"]) == "A_MOD_WEAPON_CRIT_PERCENT").map(|q| f(&q["BasePoints"])).sum(); if v > 0.0 { st.insert("critp", v); } }
        // the Natural flasks work in some raids only
        let zone: Vec<Stats> = list(&c["zoneStats"]).map(|z| conv(&z["unitStats"]["stats"], &z["unitStats"]["pseudoStats"])).collect();
        for z in &zone { for (k, v) in z { *st.entry(k).or_default() += v } }
        let hyjal = zone.first().filter(|z| !z.is_empty()).cloned();
        let vs: Vec<Value> = list(&c["mobTypeStats"]).flat_map(|m| { let x = conv(&m["unitStats"]["stats"], &m["unitStats"]["pseudoStats"]); list(&m["mobTypes"]).filter(|_| !x.is_empty()).map(|t| json!([u(t), x])).collect::<Vec<_>>() }).collect();
        // Dragonbreath Chili: a fire proc in place of stats
        let bomb = class::BOMBS.contains(&u(&c["id"]));
        let fx: Vec<Value> = if bomb { list(&c["itemEffects"]).filter_map(|e| {
            // the first damage is the enemy's; the sapper's second one is for whoever carries it
            let (b, o) = (u(&e["buffId"]), &e["onUse"]);
            let act = s.actions(b).into_iter().find(|a| a["t"] == "dmg")?;
            Some(json!({"k": "use", "cd": f(&o["cooldownMs"]).max(f(&o["categoryCooldownMs"])) / 1000.0, "cat": u(&o["categoryId"]), "catcd": f(&o["categoryCooldownMs"]) / 1000.0, "dur": 0, "cast": f(&s.get(b)?["CastTimeMs"]) / 1000.0, "act": [act]}))
        }).collect() } else if u(&c["id"]) != CHILI { vec![] } else { list(&c["itemEffects"]).filter_map(|e| {
            let b = u(&e["buffId"]); let r = s.get(b)?; let act = s.actions(s.fx(b).iter().map(|q| u(&q["TriggerID"])).find(|t| *t > 0)?);
            (!act.is_empty()).then(|| json!({"k": "proc", "mask": s.mask(b).unwrap_or(0) | s.dry(b), "ch": f(&r["ProcChance"]) / 100.0, "icd": f(&r["ICDMs"]) / 1000.0, "act": act}))
        }).collect() };
        if wd == 0.0 && fx.is_empty() && vs.is_empty() && !any(&st, "str agi ap hit crit haste exp arp phys hitp critp hastep int spi mp5") { continue }
        let ty = u(&c["type"]);
        // the item table leaves out how long a potion lasts
        let dur = list(&c["itemEffects"]).map(|e| match f(&e["effectDurationMs"]) / 1000.0 { d if d == 0.0 && ty == 1 => s.get(u(&e["buffId"])).map_or(0.0, |r| f(&r["DurationMs"]) / 1000.0), d => d }).fold(0.0, f64::max);
        cons.push(json!({"id": c["id"], "n": c["name"], "type": ty, "lvl": c["lvl"], "st": st, "wd": wd, "g": text(&c["groupKey"]), "cat": u(&c["categoryId"]), "el": c["countsWithElixirs"].as_bool().unwrap_or(false), "dur": dur, "mask": u(&c["weaponSubclassMask"])}));
        let o = cons.last_mut().unwrap();
        if !vs.is_empty() { o["vs"] = json!(vs) }
        if !zone.is_empty() { o["zone"] = json!(true) }
        if !text(&c["holiday"]).is_empty() { o["holiday"] = c["holiday"].clone() }
        if !fx.is_empty() { cons.last_mut().unwrap()["fx"] = json!(fx) }
        if let Some(z) = hyjal { cons.last_mut().unwrap()["hyjal"] = json!(z) }
    }

    let mut sets = sets(&source_text, &items, &s);
    let (k, mut watch) = numbers(&s)?;
    // effects written by hand: an update cannot change them, but it can say that the original changed
    for i in list(&db["items"]).filter(|i| hand["effects"].get(i["id"].to_string()).is_some()) {
        for e in list(&i["itemEffects"]) { let b = u(&e["buffId"]); if let (Some(r), None) = (s.get(b), watch.get(b.to_string())) { let mut r = r.clone(); r["Name"] = i["name"].clone(); watch[b.to_string()] = r } }
    }
    let tips = tips(&db, &tt, &items, &cons);
    // against whom and where an effect is stronger stands in its text alone
    for i in &mut items {
        let v: Vec<Value> = list(&tips["items"][i["id"].to_string()]["e"]).filter_map(|e| more(text(&e[1]))).collect();
        if !v.is_empty() && i.get("fx").is_some() { i["more"] = json!(v) }
    }
    let gives = Regex::new(r"^\+(\d+) (All|Arcane|Fire|Frost|Nature|Shadow) Resistances?").unwrap();
    for (n, t) in tips["sets"].as_object().into_iter().flatten() {
        for b in list(&t["b"]) {
            // a resistance that wowsims' source does not show
            if let Some(c) = gives.captures(text(&b[1])) {
                let (v, all) = (c[1].parse::<f64>().unwrap_or(0.0), &c[2] == "All");
                let st = &mut sets[n.as_str()][b[0].to_string()]["st"];
                for k in RESIST.split(' ') { if (all || c[2].to_lowercase() == k) && st[k].is_null() { st[k] = json!(v) } }
            }
            let Some(m) = more(text(&b[1])) else { continue };
            let st = sets[n.as_str()][b[0].to_string()]["st"].clone();
            // doubled there: as much again
            if m["buff"] == 2.0 && st.is_object() { let at: Vec<Value> = (0..17).filter(|k| u(&m["areas"]) >> k & 1 == 1).map(|k| json!([k + 1, st])).collect(); if !at.is_empty() { sets[n.as_str()][b[0].to_string()]["at"] = json!(at) } }
        }
    }
    let talents = talents(&tt, &tree)?;
    Ok(Built { db: json!({"items": items, "enchants": ench, "sets": sets, "consumables": cons, "k": k, "watch": watch}), tips, talents })
}

/// Creature types, kinds of creature and kinds of place, in the order of wowsims' lists, by how the texts name them.
const MOBS: [&str; 8] = ["beast", "demon", "dragonkin", "elemental", "giant", "humanoid", "mechanical", "undead"];
const KIN: [&str; 20] = ["naga", "satyr", "aquatic", "earth elemental|golem|titan-forged", "fire elemental", "mountain giant", "swine", "plant", "troll", "orc", "ogre", "wolf|wolves", "worgen", "murloc", "furbolg", "dwarf|dwarves", "dinosaur", "serpentine", "elf|elves", "winged"];
const AREAS: [&str; 17] = ["forest", "mountain", "snowy", "desert", "swamp", "wasteland", "haunted", "cavernous", "volcanic", "stronghold", "day", "night", "water", "spring", "summer", "autumn", "winter"];
/// Reads from the text of an effect how it differs against some enemies or in some places.
fn more(t: &str) -> Option<Value> {
    let find = |r: &str| Regex::new(r).unwrap().captures(t).map(|c| c.iter().skip(1).map(|x| x.map_or(String::new(), |x| x.as_str().to_string())).collect::<Vec<_>>());
    let n = |s: &str| match s { "doubled" => 2.0, "tripled" => 3.0, s => s.parse::<f64>().unwrap_or(1.0) };
    let mut o = Map::new();
    // Sul'thraze: only a second hit that is not simulated
    if t.contains("This additional") { return None }
    let who = if let Some(c) = find(r"for (\d+) \w+ damage\. In (\w+) areas, also deals an additional (\d+) to (\d+)") { o.insert("dmg".into(), json!(1.0 + (n(&c[2]) + n(&c[3])) / 2.0 / n(&c[0]).max(1.0))); c[1].clone() }
        else if let Some(c) = find(r"(?i)(?:deals|inflicts) (\d+) times as much damage to ([^.]+)\.") { o.insert("dmg".into(), json!(n(&c[0]))); c[1].clone() }
        else if let Some(c) = find(r"([^.]+) take (\d+) times as much damage") { o.insert("dmg".into(), json!(n(&c[1]))); c[0].clone() }
        else if let Some(c) = find(r"Damage is (doubled|tripled) (?:against|in) ([^.]+)\.") { o.insert("dmg".into(), json!(n(&c[0]))); c[1].clone() }
        else if let Some(c) = find(r"against ([^.]+) are (\d+) times as likely") { o.insert("rate".into(), json!(n(&c[1]))); c[0].clone() }
        else if let Some(c) = find(r"Effect and duration are (doubled|tripled) in ([^.]+)\.") { o.insert("buff".into(), json!(n(&c[0]))); o.insert("dur".into(), json!(n(&c[0]))); c[1].clone() }
        else if let Some(c) = find(r"This effect is (doubled|tripled) (?:against|in|at|during|while in or on) ([^.]+)\.") { o.insert("buff".into(), json!(n(&c[0]))); c[1].clone() }
        else if let Some(c) = find(r"(\d+) additional Attack Power against (\w+)") { o.insert("ap".into(), json!(n(&c[0]))); c[1].clone() }
        else if let Some(c) = find(r"Attack Power against (\w+) by an additional (\d+)") { o.insert("ap".into(), json!(n(&c[1]))); c[0].clone() }
        else if let Some(c) = find(r"attacks against (\w+) have a chance") { o.insert("only".into(), json!(true)); c[0].clone() }
        else { return None };
    let (mut mobs, mut kin, mut areas) = (0u32, 0u32, 0u32);
    for w in Regex::new(r", and |, | and | or ").unwrap().split(&who.to_lowercase()) {
        let w = w.trim();
        let is = |name: &str| name.split('|').any(|x| w == x || w.strip_suffix('s') == Some(x) || w.starts_with(&format!("{x} ")) || w.starts_with(&format!("{x}s ")));
        // "earth elementals" are no elementals of every kind
        if let Some(k) = KIN.iter().position(|x| is(x)) { kin |= 1 << k } else if let Some(k) = MOBS.iter().position(|x| is(x)) { mobs |= 1 << k }
        else if let Some(k) = AREAS.iter().position(|x| w.contains(x)) { areas |= 1 << k }
    }
    if mobs | kin | areas == 0 { return None }
    for (k, v) in [("mobs", mobs), ("kin", kin), ("areas", areas)] { if v != 0 { o.insert(k.into(), json!(v)); } }
    Some(Value::Object(o))
}

fn effects(i: &Value, id: u64, ty: usize, s: &Rows, hand: &Value, trig: &HashMap<u64, u64>) -> (Vec<Value>, String) {
    let own = &hand["notes"][id.to_string()];
    if let Some(v) = hand["effects"][id.to_string()].as_array() { return (v.clone(), text(own).into()) }
    let (mut fx, mut note): (Vec<Value>, Vec<&str>) = (vec![], vec![]);
    let weapon = ty == 13;
    for e in list(&i["itemEffects"]) {
        let b = u(&e["buffId"]);
        let sc = &e["scalingOptions"]["0"];
        let mut est = conv(&sc["stats"], &sc["pseudoStats"]);
        let auras = s.fx(b);
        let haste: f64 = auras.iter().filter(|q| has(q, &HASTE)).map(|q| f(&q["BasePoints"]).max(0.0)).sum();
        let crit: f64 = auras.iter().filter(|q| has(q, &["A_MOD_CRIT_PCT"])).map(|q| f(&q["BasePoints"])).sum();
        if haste != 0.0 { est.insert("hastep", haste); }
        if crit != 0.0 && !est.contains_key("critp") { est.insert("critp", crit); }
        if crit != 0.0 && class::SPELLS && !est.contains_key("scritp") { est.insert("scritp", crit); }
        let spells: f64 = if class::SPELLS { auras.iter().filter(|q| has(q, &CAST)).map(|q| f(&q["BasePoints"]).max(0.0)).sum() } else { 0.0 };
        if spells != 0.0 { est.insert("shastep", spells); }
        est.retain(|k, _| "str agi ap hit crit haste exp arp phys hitp critp hastep expp int spi".split(' ').chain(MAGIC.split(' ')).any(|n| n == *k));
        let useful = est.keys().any(|k| *k != "int" && *k != "spi");
        let dur = f(&e["effectDurationMs"]) / 1000.0;
        let summon = auras.iter().any(|q| text(&q["Type"]) == "E_SUMMON");
        if let Some(on) = e.get("onUse") {
            if e.get("stackingAura").map_or(false, |x| !x.is_null()) || e.get("stackTrigger").map_or(false, |x| !x.is_null()) { if useful { note.push("on-use stacking effect") } continue }
            let (cd, cat, cc) = (f(&on["cooldownMs"]).max(0.0) / 1000.0, u(&on["categoryId"]), f(&on["categoryCooldownMs"]).max(0.0) / 1000.0);
            if useful && dur > 0.0 { fx.push(json!({"k": "use", "cd": if cd != 0.0 { cd } else { cc }, "cat": cat, "catcd": cc, "dur": dur, "stats": est})) }
            else if auras.iter().any(|q| text(&q["Type"]) == "E_SCHOOL_DAMAGE") { fx.push(json!({"k": "use", "cd": cd, "cat": cat, "catcd": cc, "dur": 0, "stats": {}, "act": s.actions(b).into_iter().filter(|a| a["t"] == "dmg" || a["t"] == "dot").collect::<Vec<_>>()})) }
            else if summon { note.push("summon not modelled") }
        } else if let Some(p) = e.get("proc") {
            let mut acts = s.actions(b);
            if useful && dur > 0.0 { acts.push(json!({"t": "buff", "dur": dur, "stats": est, "max": u(&e["maxCumulativeStacks"]).max(1)})) }
            if acts.is_empty() { if summon { note.push("summon not modelled") } continue }
            let mut d = json!({"k": "proc", "icd": f(&p["icdMs"]) / 1000.0, "act": acts});
            let tid = trig.get(&id).copied().unwrap_or(0);
            let row = s.get(tid).unwrap_or(&Value::Null);
            let (rate, kind) = (f(&i["procRate"]["rate"]), u(&i["procRate"]["kind"]));
            let from = text(&row["ProcChanceSource"]);
            if f(&p["ppm"]) != 0.0 { d["ppm"] = p["ppm"].clone() }
            else if f(&p["procChance"]) != 0.0 { d["ch"] = p["procChance"].clone() }
            else if f(&row["RPPM"]) != 0.0 { d["ppm"] = row["RPPM"].clone() }
            else if rate != 0.0 && kind == 1 { d["ppm"] = json!(rate) }
            else if rate != 0.0 && kind == 2 { d["ch"] = json!(rate / 100.0) }
            else if f(&row["ProcChance"]) != 0.0 && from.is_empty() { d["ch"] = json!((f(&row["ProcChance"]) / 100.0).min(1.0)) }
            else if from == "ProcChanceAlways" && !weapon { d["ch"] = json!(1.0) }
            else { note.push("proc rate unknown"); continue }
            if tid != 0 { d["tid"] = json!(tid) }
            let m = s.mask(tid).unwrap_or(0);
            let dry = s.dry(tid);
            if weapon && u(&row["ProcFlags"]["0"]) == 0 { d["mask"] = json!(class::ON_WEAPON); d["weapon"] = json!(true) }
            else if m != 0 { d["mask"] = json!(m | dry) } else { note.push("proc trigger unknown"); continue }
            if class::DUAL && u(&row["ProcFlags"]["1"]) & 0x20 != 0 { d["mh"] = json!(true) }
            if !class::SPELLS && m == SPELL && u(&d["mask"]) & !dry == SPELL { continue }
            fx.push(d);
        }
    }
    note.sort_unstable(); note.dedup();
    (fx, if own.is_string() { text(own).into() } else { note.join("; ") })
}

fn sets(src: &str, items: &[Value], s: &Rows) -> Value {
    let names: std::collections::BTreeSet<&str> = items.iter().filter_map(|i| i["set"].as_str()).collect();
    // set name: pieces needed, spells or named bonuses
    let mut found: HashMap<String, Vec<(u32, Vec<String>)>> = HashMap::new();
    let line = Regex::new(r"(?m)^\s*(\d+): \{([\d, ]+)\}").unwrap();
    for m in Regex::new(r#"(?s)NewParsedItemSet\((\d+), "([^"]+)".*?map\[int32\]\[\]int32\{(.*?)\n\t\}\)"#).unwrap().captures_iter(src) {
        found.insert(m[2].into(), line.captures_iter(&m[3]).map(|l| (l[1].parse().unwrap_or(9), l[2].split(',').map(|x| x.trim().to_string()).collect())).collect());
    }
    let (name, start, id) = (Regex::new(r#"Name:\s+"([^"]+)""#).unwrap(), Regex::new(r"\n\t\t(\d+):").unwrap(), Regex::new(if class::SPELLS { r"(?:MustFind|ExposeToAPL)\((\d+)\)" } else { r"MustFind\((\d+)\)" }).unwrap());
    let word = Regex::new(r"\b(dungeon\w+|pvp\w+)\b").unwrap();
    let pieces = |body: &str| -> Vec<(u32, Vec<String>)> {
        let at: Vec<_> = start.captures_iter(body).map(|c| (c.get(0).unwrap().start(), c.get(0).unwrap().end(), c[1].parse().unwrap_or(9))).collect();
        at.iter().enumerate().map(|(k, a)| { let t = &body[a.1..at.get(k + 1).map_or(body.len(), |x| x.0)]; (a.2, id.captures_iter(t).map(|c| c[1].to_string()).chain(word.captures_iter(t).map(|c| c[1].to_string())).collect()) }).collect()
    };
    for m in Regex::new(r"(?s)NewItemSet\((?:core\.)?ItemSet\{(.*?)\n\}\)").unwrap().captures_iter(src) {
        if let Some(n) = name.captures(&m[1]) { found.insert(n[1].into(), pieces(&m[1])); }
    }
    // sets that share a function: `func arathiLeatherSet(id int32, name string)`, then `arathiLeatherSet(486, "...")`
    for m in Regex::new(r"(?s)\nfunc (\w+Set)\(id int32, name string\)(.*?)\n\}\n").unwrap().captures_iter(src) {
        let body = m[2].replace("\n\t\t\t", "\n\t\t");
        for c in Regex::new(&format!(r#"= {}\(\d+, "([^"]+)"\)"#, &m[1])).unwrap().captures_iter(src) { found.insert(c[1].into(), pieces(&body)); }
    }
    let mut out = Map::new();
    for n in names {
        let Some(b) = found.get(n) else { continue };
        let mut o = Map::new();
        for (need, ids) in b { let e = bonus(ids, s); if e.as_object().map_or(false, |e| !e.is_empty()) { o.insert(need.to_string(), e); } }
        let mut fix = |k: &str, v: Value| { o.insert(k.into(), json!({"fx": [v]})); };
        match n { // read from the code of wowsims, not from data
            "Feralheart Raiment" => fix("4", json!({"k": "nature_bounty"})), "Wildheart Raiment" => fix("5", json!({"k": "nature_bounty"})),
            "Shadowcraft Armor" => fix("5", json!({"k": "proc", "ppm": 0.8, "mask": W | WF, "act": [{"t": "energy", "amt": 20}]})),
            "Symbols of Unending Life" => fix("3", json!({"k": "finisher_refund", "amt": 30})),
            "Darkmantle Armor" => fix("4", json!({"k": "proc", "ppm": 0.8, "mask": W | WF, "act": [{"t": "energy", "amt": 20}]})),
            "Battlegear of Eternal Justice" if class::SPELLS => fix("3", json!({"k": "proc", "ch": 0.2, "mask": 64, "act": [{"t": "mana", "amt": 100}]})),
            "Bonescythe Armor" => { fix("4", json!({"k": "head_rush"})); fix("8", json!({"k": "revealed_flaw"})) } _ => {}
        }
        if !o.is_empty() { out.insert(n.into(), Value::Object(o)); }
    }
    Value::Object(out)
}
fn bonus(ids: &[String], s: &Rows) -> Value {
    let (mut st, mut fx, mut vs) = (Stats::new(), vec![], vec![]);
    for n in ids {
        let id = n.parse().unwrap_or(match n.as_str() { "dungeonResistances" => 18679, "dungeonSpellDamage" => 9346, "dungeonManaRegen" => 18378, "dungeonTwoAttack" => 14049, "dungeonTwoDamage" | "pvpWildhide" => 14047, "pvpStamina" => 14467, "pvpRefuge" => 467550, _ => 0 });
        for e in s.fx(id) {
            let (bp, mi) = (f(&e["BasePoints"]), e["Misc"].as_i64().unwrap_or(0));
            let mut add = |k: &'static str| *st.entry(k).or_default() += bp;
            match text(&e["Aura"]) {
                "A_MOD_ATTACK_POWER" => add("ap"),
                "A_MOD_STAT" => for (k, a) in ATTR.iter().enumerate() { if mi == -1 || mi == k as i64 { add(a) } },
                "A_MOD_RESISTANCE" => for (bit, k) in [(4, "fire"), (8, "nature"), (16, "frost"), (32, "shadow"), (64, "arcane")] { if mi & bit != 0 { add(k) } },
                "A_MOD_HIT_CHANCE" => add("hitp"), "A_MOD_POWER_REGEN" => add("mp5"),
                "A_MOD_CRIT_PCT" if class::SPELLS => { add("critp"); *st.entry("scritp").or_default() += bp }
                "A_MOD_CRIT_PCT" | "A_MOD_WEAPON_CRIT_PERCENT" => add("critp"),
                "A_MOD_RATING" if mi & 0x80_0000 != 0 => add("exp"), "A_MOD_RATING" if mi & 224 != 0 => add("hit"), "A_MOD_RATING" if mi & 0x700 == 0x700 => add("crit"), "A_MOD_EXPERTISE" => add("expp"),
                "A_MOD_MELEE_ATTACK_POWER_VERSUS" => vs.push(json!([(1..10).filter(|t| mi >> (t - 1) & 1 == 1).filter_map(mob).map(|t| 1u32 << (t - 1)).sum::<u32>(), {"ap": bp}])),
                "A_ADD_FLAT_MODIFIER" if mi == 11 && u(&e["ClassFlags"]["Mask"]["1"]) == 0x8000_0000 => fx.push(json!({"k": "shift_cd", "s": -bp / 1000.0})),
                m @ ("A_ADD_FLAT_MODIFIER" | "A_ADD_PCT_MODIFIER") if u(&e["ClassFlags"]["Family"]) == class::FAMILY => {
                    let spells: Vec<&str> = class::FLAGS.iter().filter(|(_, w, x)| u(&e["ClassFlags"]["Mask"][w.to_string()]) & x != 0).map(|x| x.0).collect();
                    if spells.is_empty() { continue }
                    if m == "A_ADD_FLAT_MODIFIER" && mi == 11 && class::SPELLS { fx.push(json!({"k": "cooldown", "spells": spells, "s": -bp / 1000.0})) }
                    if m == "A_ADD_FLAT_MODIFIER" && mi == 14 { fx.push(json!({"k": "cost", "spells": spells, "amt": -bp})) }
                    if m == "A_ADD_PCT_MODIFIER" && mi == 0 { fx.push(json!({"k": "harder", "spells": spells, "pct": bp})) }
                }
                "A_MOD_DAMAGE_DONE" if class::SPELLS && mi & 2 != 0 => add(if mi == 2 { "holy" } else { "sp" }),
                "A_MOD_SPELL_HIT_CHANCE" if class::SPELLS => add("shitp"), "A_MOD_SPELL_CRIT_CHANCE" if class::SPELLS => add("scritp"),
                "A_PROC_TRIGGER_SPELL" => {
                    let r = s.get(id).unwrap();
                    let (mut acts, m) = (s.actions(u(&e["TriggerID"])), s.mask(id).unwrap_or(0));
                    acts.extend(s.boon(u(&e["TriggerID"])));
                    // what listens to swings and spells at so many procs per minute rolls once for every cast, whether it hits
                    let casts = f(&r["RPPM"]) != 0.0 && m & W != 0 && m & SPELL != 0 && text(&r["ProcHint"]).contains("ProcHintCastTrigger");
                    let m = if casts { m & !SPELL | if class::SPELLS { CASTS } else { 0 } } else { m };
                    let m = if DEAF.contains(&id) { m & !WF } else { m };
                    let mut p = json!({"k": "proc", "icd": f(&r["ICDMs"]) / 1000.0, "mask": m | s.dry(id), "act": acts});
                    if f(&r["RPPM"]) != 0.0 { p["ppm"] = r["RPPM"].clone() } else { p["ch"] = json!((r["ProcChance"].as_f64().unwrap_or(100.0) / 100.0).min(1.0)) }
                    if !acts.is_empty() && m != 0 { fx.push(p) }
                }
                _ if has(e, &HASTE) => add("hastep"),
                _ if class::SPELLS && has(e, &CAST) => add("shastep"),
                _ => {}
            }
        }
    }
    let mut o = Map::new();
    if !st.is_empty() { o.insert("st".into(), json!(st)); }
    if !fx.is_empty() { o.insert("fx".into(), json!(fx)); }
    if !vs.is_empty() { o.insert("vsm".into(), json!(vs)); }
    Value::Object(o)
}

// ------------------------------------------------------------------------------------------------- numbers
fn numbers(s: &Rows) -> Result<(Value, Value), String> {
    let mut k: BTreeMap<String, Value> = BTreeMap::new();
    for &(name, id, n, col, x) in NUMBERS {
        let r = s.get(id).ok_or_else(|| format!("spell {id} ({name}) is gone"))?;
        let gone = || format!("spell {id} ({}) no longer states what {name} is", text(&r["Name"]));
        let round = |v: f64| { let v = v * x; (v * 1e9).round() / 1e9 };
        let v = match col {
            "Curve" => {
                let c = &s.curves[id.to_string()][n];
                json!(c.as_array().ok_or_else(gone)?.iter().map(|v| round(f(v))).collect::<Vec<_>>())
            }
            "Cost" | "CostPct" => json!(round(f(&list(&r["Powers"]).find(|p| p.get(col).is_some()).ok_or_else(gone)?[col]))),
            _ => json!(round(if let Some(c) = col.strip_prefix("s:") { r[c].as_f64().ok_or_else(gone)? } else { let e = s.fx(id).get(n).ok_or_else(gone)?; if col == "At60" { Rows::at60(e) } else { e[col].as_f64().ok_or_else(gone)? } })),
        };
        k.insert(name.trim_end_matches("[]").into(), v);
    }
    let mut w = Map::new();
    for id in WATCH { if let Some(r) = s.get(*id) { let mut r = r.clone(); if let Some(c) = s.curves.get(id.to_string()) { r["Curve"] = c.clone() } w.insert(id.to_string(), r); } }
    Ok((json!(k), Value::Object(w)))
}
/// Differences between two versions of the watched spells, in words; and whether each one reached the simulation.
pub fn spell_changes(old: &Value, new: &Value) -> Vec<(String, bool)> {
    fn walk(a: &Value, b: &Value, path: String, out: &mut Vec<(String, Value, Value)>) {
        if a == b { return }
        match (a, b) {
            (Value::Object(x), Value::Object(y)) => for k in x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))) { walk(x.get(k).unwrap_or(&Value::Null), y.get(k).unwrap_or(&Value::Null), format!("{path}/{k}"), out) },
            (Value::Array(x), Value::Array(y)) if x.len() == y.len() => for (n, (p, q)) in x.iter().zip(y).enumerate() { walk(p, q, format!("{path}/{n}"), out) },
            _ => out.push((path, a.clone(), b.clone())),
        }
    }
    let mut res = vec![];
    for (id, r) in new.as_object().into_iter().flatten() {
        let Some(o) = old.get(id) else { continue };
        let mut d = vec![];
        walk(o, r, String::new(), &mut d);
        for (path, a, b) in d {
            let p: Vec<&str> = path.split('/').skip(1).collect();
            // which row of the table, if any, reads this place
            let read = NUMBERS.iter().any(|(_, i, n, col, _)| i.to_string() == *id && match p.as_slice() {
                ["Effects", e, c] => *e == n.to_string() && (c == col || *col == "At60" && ["BasePoints", "PPL", "BaseLevel", "MaxLevel"].contains(c)),
                ["Curve", e, _] => *col == "Curve" && *e == n.to_string(), ["Powers", _, c] => c == col, [c] => col.strip_prefix("s:") == Some(c), _ => false });
            // a talent's own row repeats one rank of its curve
            if p.first() == Some(&"Effects") && r.get("Curve").is_some() && p.last() == Some(&"BasePoints") { continue }
            let what = p.last().unwrap_or(&"");
            let what = match *what { "BasePoints" => "value", "DurationMs" => "duration (ms)", "CooldownMs" => "cooldown (ms)", "APCoef" => "attack power share", "PointsPerResource" => "per combo point", "Cost" => "cost", "CostPct" => "cost in % of base mana", x if x.parse::<u32>().is_ok() => "talent value", x => x };
            res.push((format!("{}: {what} {a} to {b}", text(&r["Name"])), read));
        }
    }
    res
}

// ------------------------------------------------------------------------------------------------- texts
fn number(x: &Value) -> Option<f64> {
    if let Some(v) = x.as_f64() { return Some(v) }
    if let Some(v) = x.get("fx") { return v["b"].as_f64() }
    let a = x.get("a")?.as_array()?;
    let mut v = number(a.first()?)?;
    if x["o"] == "floor" { return Some(v.floor()) }
    for y in &a[1..] { let y = number(y)?; v = match x["o"].as_str()? { "+" => v + y, "-" => v - y, "*" => v * y, "/" => v / y, _ => return None } }
    Some(v)
}
fn phrase(p: &Value) -> Option<String> {
    match p {
        Value::String(s) => Some(s.clone()),
        Value::Array(a) => a.iter().map(phrase).collect(),
        _ if p.get("if").is_some() => phrase(p.get("n").unwrap_or(&json!(""))),
        _ => { let v = number(p.get("n")?)?; let v = if p["abs"] == true { v.abs() } else { v }; Some(format!("{:.*}", u(&p["p"]) as usize, v)) }
    }
}
fn describe(spells: &Value, id: u64) -> String {
    let Some(d) = spells[id.to_string()]["d"].as_array() else { return String::new() };
    let parts: Option<Vec<String>> = d.iter().map(phrase).collect();
    parts.map_or(String::new(), |v| v.join(" ").replace("  ", " ").trim().to_string())
}
fn short(x: f64) -> String { format!("{}", (x * 1e5).round() / 1e5) }
fn tips(db: &Value, tt: &Value, items: &[Value], cons: &[Value]) -> Value {
    let sp = &tt["spells"];
    let w: HashMap<u64, &Value> = list(&db["items"]).map(|i| (u(&i["id"]), i)).collect();
    let mut out = Map::new();
    for i in items {
        let id = u(&i["id"]);
        let mut o = Map::new();
        let fx: Vec<Value> = list(&tt["items"][id.to_string()]["e"]).filter_map(|e| { let t = describe(sp, u(&e[1])); let s = f(&e[2]) / 1000.0;
            (!t.is_empty()).then(|| json!([e[0], t, if s <= 0.0 { String::new() } else if s >= 60.0 { format!("{} min cooldown", short(s / 60.0)) } else { format!("{} s cooldown", short(s)) }])) }).collect();
        if !fx.is_empty() { o.insert("e".into(), json!(fx)); }
        for (k, n) in [("r", "reqLvl"), ("b", "bindType"), ("a", "armorType")] { if u(&w[&id][n]) != 0 { o.insert(k.into(), w[&id][n].clone()); } }
        if !o.is_empty() { out.insert(id.to_string(), Value::Object(o)); }
    }
    let have: HashSet<&str> = items.iter().filter_map(|i| i["set"].as_str()).collect();
    let mut sets: Map<String, Value> = Map::new();
    for s in tt["sets"].as_object().into_iter().flat_map(|s| s.values()) {
        let n = text(&s["n"]);
        if !have.contains(n) { continue }
        let e = sets.entry(n.to_string()).or_insert_with(|| json!({"p": [], "b": list(&s["b"]).filter_map(|b| { let t = describe(sp, u(&b[1])); (!t.is_empty()).then(|| json!([b[0], t])) }).collect::<Vec<_>>()}));
        let p = e["p"].as_array_mut().unwrap();
        for i in list(&s["p"]) { if let Some(x) = w.get(&u(i)) { if !p.iter().any(|q| q[0] == *i) { p.push(json!([i, x["name"]])) } } }
    }
    let ic = |id: u64| sp[id.to_string()]["i"].as_str().unwrap_or("");
    let named = |n: &str| sp.as_object().into_iter().flat_map(|s| s.values()).find(|v| v["n"] == n && !matches!(v["i"].as_str(), None | Some("" | "temp"))).map_or("", |v| text(&v["i"]));
    let ability: Map<String, Value> = crate::class::ABILITIES.iter().map(|(n, i)| (n.to_string(), json!(ic(*i)))).collect();
    let buff: Map<String, Value> = crate::class::BUFFS.iter().map(|x| { let (n, k) = x.split_once(':').unwrap(); (k.to_string(), json!(named(n))) }).collect();
    let mut pic: HashMap<u64, &str> = HashMap::new();
    for i in list(&db["items"]).chain(list(&db["itemIcons"])).chain(list(&db["consumables"])) { if !text(&i["icon"]).is_empty() { pic.insert(u(&i["id"]), text(&i["icon"])); } }
    let c: Map<String, Value> = cons.iter().map(|c| u(&c["id"])).chain([7676, 13444, 12662]).map(|i| (i.to_string(), json!(pic.get(&i).unwrap_or(&"")))).collect();
    json!({"items": out, "sets": sets, "icons": {"ability": ability, "buff": buff, "cons": c}})
}
fn talents(tt: &Value, tree: &Value) -> Result<Value, String> {
    let sp = &tt["spells"];
    let mut out = vec![];
    for t in list(tree) {
        let at = |l: &Value| (u(&l["rowIdx"]), u(&l["colIdx"]));
        let loc: Vec<_> = list(&t["talents"]).map(|q| at(&q["location"])).collect();
        let mut v = vec![];
        for x in list(&t["talents"]) {
            let k = &sp[x["spellId"].to_string()];
            let ranks: Vec<String> = match k["x"].as_array().filter(|a| !a.is_empty()) { Some(a) => a.iter().map(|r| list(r).filter_map(phrase).collect::<Vec<_>>().join(" ")).collect(), None => vec![describe(sp, u(&x["spellId"]))] };
            // the game fills these two numbers in at run time
            let ranks: Vec<String> = ranks.into_iter().map(|r| r.replace("convert 0 Mana into 0 Energy", "convert 55% of your base Mana into 40 Energy")).collect();
            let (r, c) = at(&x["location"]);
            let mut e = json!({"n": x["fancyName"], "r": r, "c": c, "m": x["maxPoints"], "i": text(&k["i"]), "x": ranks, "def": x["definitionId"], "spell": x["spellId"]});
            if let Some(p) = x.get("prereqLocation") { e["p"] = json!(loc.iter().position(|l| *l == at(p)).ok_or("a talent's requirement points nowhere")?) }
            v.push(e);
        }
        out.push(json!({"n": t["name"], "bg": t["backgroundUrl"], "t": v}));
    }
    Ok(json!(out))
}
/// Reads the files from a checkout on disk.
pub fn from_dir(dir: &str) -> Result<Built, String> {
    let mut m = HashMap::new();
    for n in FILES { m.insert(n.to_string(), std::fs::read_to_string(format!("{dir}/{n}")).map_err(|e| format!("{n}: {e}"))?); }
    convert(&m)
}
