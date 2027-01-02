//! Game data, made by `convert.rs` from the wowsims/forever repository: built in, and replaced by newer data when there is some.
pub use crate::class::K;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{atomic::{AtomicPtr, Ordering::{Acquire, Release}}, OnceLock};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct St {
    pub str: f64,
    pub agi: f64,
    pub sta: f64,
    pub int: f64,
    pub spi: f64,
    pub ap: f64,
    pub hit: f64,
    pub crit: f64,
    pub haste: f64,
    pub exp: f64,
    pub arp: f64,
    pub phys: f64,
    pub mp5: f64,
    /// flat percents
    pub hitp: f64,
    pub critp: f64,
    /// multiplicative attack speed, percent
    pub hastep: f64,
    pub expp: f64,
    pub wskill: f64,
    /// chance of a poison, in percent
    pub psn: f64,
    pub armor: f64,
    /// damage of every spell, and of Holy spells
    pub sp: f64,
    pub holy: f64,
    /// percent that spells alone get: to hit, to crit, casting speed
    pub shitp: f64,
    pub scritp: f64,
    pub shastep: f64,
    /// resistances: nothing for damage, but some fights ask for them
    pub arcane: f64,
    pub fire: f64,
    pub frost: f64,
    pub nature: f64,
    pub shadow: f64,
}
macro_rules! each_stat { ($m:ident, $a:expr, $b:expr) => { $m!($a,$b; str agi sta int spi ap hit crit haste exp arp phys mp5 hitp critp expp wskill armor psn sp holy shitp scritp arcane fire frost nature shadow) } }
macro_rules! add_fields { ($a:expr,$b:expr; $($f:ident)*) => { $( $a.$f += $b.$f; )* } }
impl St {
    /// Arcane, fire, frost, nature, shadow.
    pub fn resist(&self) -> [f64; 5] { [self.arcane, self.fire, self.frost, self.nature, self.shadow] }
    pub fn add(&mut self, o: &St) {
        each_stat!(add_fields, self, o);
        self.hastep = ((1.0 + self.hastep / 100.0) * (1.0 + o.hastep / 100.0) - 1.0) * 100.0;
        self.shastep = ((1.0 + self.shastep / 100.0) * (1.0 + o.shastep / 100.0) - 1.0) * 100.0;
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Act {
    Dmg { phys: bool, min: f64, max: f64, #[serde(default)] apc: f64, #[serde(default)] leech: bool },
    Dot { phys: bool, tick: f64, per: f64, dur: f64 },
    Buff { dur: f64, stats: St, #[serde(default = "one")] max: u32 },
    Extra { n: u32 },
    Mana { amt: f64 },
    Energy { amt: f64 },
    Sunder { amt: f64, stacks: u32, dur: f64 },
}
fn one() -> u32 { 1 }

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Stack {
    #[serde(default)] pub every: f64,
    #[serde(default)] pub ppm: f64,
    pub max: u32,
    pub stats: St,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "k", rename_all = "snake_case")]
pub enum Fx {
    Proc { mask: u32, #[serde(default)] ch: f64, #[serde(default)] ppm: f64, #[serde(default)] icd: f64, #[serde(default)] weapon: bool, /// main hand hits only
        #[serde(default)] mh: bool, #[serde(default)] only: u32, act: Vec<Act> },
    Use { cd: f64, #[serde(default)] cat: u32, #[serde(default)] catcd: f64, dur: f64, #[serde(default)] stats: St, stack: Option<Stack>, #[serde(default)] charges: u32, #[serde(default)] act: Vec<Act>, /// seconds it takes to use
        #[serde(default)] cast: f64 },
    Wolfshead { energy: f64 },
    RipDur { s: f64 },
    ShiftCd { s: f64 },
    ShiftMana { amt: f64 },
    Cost { spells: Vec<String>, amt: f64 },
    PrimalAttraction { s: f64, demon: f64 },
    NatureBounty,
    FinisherRefund { amt: f64 },
    HeadRush,
    RevealedFlaw,
    /// Abilities that do more damage.
    Harder { spells: Vec<String>, pct: f64 },
    /// Abilities with a shorter cooldown, that cost less (in percent), or that crit more often (in percent).
    Cooldown { spells: Vec<String>, s: f64 },
    Cheaper { spells: Vec<String>, pct: f64 },
    Sharper { spells: Vec<String>, pct: f64 },
    /// More Holy damage from the paladin's own Judgement of the Crusader.
    Crusader { amt: f64 },
    /// More damage against one kind of enemy.
    Versus { mob: u32, pct: f64 },
    /// A Judgement on a beast brings Holy Strike back sooner.
    WildSky { s: f64 },
    /// Stats against an enemy with less than this share of its health left, in percent.
    Finish { health: f64, stats: St },
    /// A white swing that misses strikes again.
    Again { ch: f64, icd: f64 },
    #[serde(other)] Unknown,
}

/// What an effect does differently against some enemies or in some places. The masks have one bit for each creature type, kind of
/// creature and kind of place; one that matches is enough.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct More {
    pub mobs: u32, pub kin: u32, pub areas: u32,
    /// times as much damage, times as likely, times as much of its stats, times as long
    pub dmg: f64, pub rate: f64, pub buff: f64, pub dur: f64,
    /// attack power on top
    pub ap: f64,
    /// does nothing anywhere else
    pub only: bool,
}
impl Default for More { fn default() -> Self { More { mobs: 0, kin: 0, areas: 0, dmg: 1.0, rate: 1.0, buff: 1.0, dur: 1.0, ap: 0.0, only: false } } }
/// Who is fought and where: creature type and kind of creature (0: neither), and the kinds of place as bits.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot { pub mob: u32, pub kin: u32, pub areas: u32 }
impl Spot {
    fn bit(n: u32) -> u32 { if n == 0 { 0 } else { 1 << (n - 1) } }
    fn is(&self, m: &More) -> bool { m.mobs & Self::bit(self.mob) | m.kin & Self::bit(self.kin) | m.areas & self.areas != 0 }
    pub fn stats(&self, at: &[(u32, St)]) -> St { let mut s = St::default(); for (a, x) in at { if self.areas & Self::bit(*a) != 0 { s.add(x) } } s }
}
/// Bosses outside Mount Hyjal and its raids, by their number in the game: Onyxia.
pub const ELSEWHERE: [u32; 1] = [1084];
fn times(s: &St, n: f64) -> St {
    let mut o = *s;
    macro_rules! by { ($a:expr,$n:expr; $($f:ident)*) => { $( $a.$f *= $n; )* } }
    each_stat!(by, o, n);
    o.hastep *= n; o.shastep *= n;
    o
}
impl Consumable {
    /// Its stats in the fight with this boss (0: a fight without a name).
    pub fn stats(&self, boss: u32) -> St { let mut s = self.st; if let Some(h) = self.hyjal.filter(|_| ELSEWHERE.contains(&boss)) { s.add(&times(&h, -1.0)) } s }
}
impl Item {
    /// Its effects against this enemy in this place.
    pub fn effects(&self, spot: Spot) -> Vec<Fx> {
        let mut fx = self.fx.clone();
        for m in &self.more {
            if !spot.is(m) { if m.only { fx.retain(|f| !matches!(f, Fx::Proc { .. })) } continue }
            let act = |a: &mut Vec<Act>| for a in a { match a {
                Act::Dmg { min, max, .. } => { *min *= m.dmg; *max *= m.dmg }
                Act::Dot { tick, .. } => *tick *= m.dmg,
                Act::Buff { stats, dur, .. } => { *stats = times(stats, m.buff); stats.ap += m.ap; *dur *= m.dur }
                _ => {}
            } };
            for f in &mut fx { match f {
                Fx::Proc { ch, ppm, act: a, .. } => { *ch *= m.rate; *ppm *= m.rate; act(a) }
                Fx::Use { stats, dur, act: a, .. } => { *stats = times(stats, m.buff); *dur *= m.dur; act(a) }
                _ => {}
            } }
        }
        fx
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Item {
    pub id: u32,
    pub n: String,
    pub s: String,
    pub il: u32,
    pub q: u32,
    #[serde(default)] pub ph: u32,
    #[serde(default)] pub src: String,
    /// every way to get it: see `ways` in convert.rs
    #[serde(default)] pub from: Vec<Vec<serde_json::Value>>,
    #[serde(default)] pub ic: String,
    #[serde(default)] pub st: St,
    #[serde(default)] pub u: u32,
    #[serde(default)] pub lc: Option<(u32, u32)>,
    #[serde(default)] pub set: Option<String>,
    #[serde(default)] pub wt: Option<String>,
    #[serde(default)] pub hand: Option<String>,
    #[serde(default)] pub dps: f64,
    #[serde(default)] pub spd: f64,
    #[serde(default)] pub wd: Option<(f64, f64)>,
    #[serde(default)] pub magic: bool,
    /// stats against one mob type
    #[serde(default)] pub vs: Vec<(u32, St)>,
    /// stats in one kind of place: biome, time of day or water
    #[serde(default)] pub at: Vec<(u32, St)>,
    /// how its effects differ against some enemies or in some places
    #[serde(default)] pub more: Vec<More>,
    #[serde(default)] pub sfx: Vec<(u32, String, St)>,
    #[serde(default)] pub fx: Vec<Fx>,
    #[serde(default)] pub note: String,
    /// weapon skill: kind of weapon and how much more
    #[serde(default)] pub skill: Vec<(String, f64)>,
}
/// Quests, places and reputations that take a raid: Onyxia's head, and the faction of the Barrow Deeps.
const BY_RAID: [&str; 4] = ["For All To See", "Celebrating Good Times", "Onyxia's Lair", "The Watchers"];
impl Item {
    /// Whether a character of a side (1 Alliance, 2 Horde, 0 either) can get it, and if `early` without raids and PvP.
    pub fn can_get(&self, side: u32, early: bool) -> bool {
        let of = |w: &Vec<serde_json::Value>, k: usize| w.get(k).and_then(|v| v.as_u64()).map_or(true, |s| s == 0 || side == 0 || s == side as u64);
        self.from.is_empty() && !early || self.from.iter().any(|w| match w[0].as_str() {
            Some("raid") => !early, Some("pvp") => !early && of(w, 2), Some("quest" | "rep" | "sold") => of(w, 3) && !(early && w.iter().any(|v| v.as_str().map_or(false, |v| BY_RAID.contains(&v)))), _ => true,
        })
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Enchant {
    pub id: u32,
    pub n: String,
    pub s: String,
    #[serde(default)] pub ph: u32,
    #[serde(default)] pub st: St,
    #[serde(default)] pub wd: f64,
    #[serde(default)] pub two: u32,
    #[serde(default)] pub fx: Vec<Fx>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Bonus {
    #[serde(default)] pub st: St,
    #[serde(default)] pub fx: Vec<Fx>,
    /// (mob type mask, stats)
    #[serde(default)] pub vsm: Vec<(u32, St)>,
    /// stats in one kind of place
    #[serde(default)] pub at: Vec<(u32, St)>,
}
impl Bonus {
    /// More than resistances.
    pub fn more(&self) -> bool { !self.fx.is_empty() || !self.vsm.is_empty() || !self.at.is_empty() || St { arcane: 0.0, fire: 0.0, frost: 0.0, nature: 0.0, shadow: 0.0, ..self.st } != St::default() }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Consumable {
    pub id: u32,
    pub n: String,
    #[serde(rename = "type")] pub ty: u32,
    #[serde(default)] pub lvl: u32,
    #[serde(default)] pub st: St,
    #[serde(default)] pub wd: f64,
    #[serde(default)] pub g: String,
    #[serde(default)] pub fx: Vec<Fx>,
    #[serde(default)] pub vs: Vec<(u32, St)>,
    /// the part of `st` that only counts in Mount Hyjal and its raids
    #[serde(default)] pub hyjal: Option<St>,
    #[serde(default)] pub cat: u32,
    #[serde(default)] pub el: bool,
    #[serde(default)] pub dur: f64,
    #[serde(default)] pub mask: u32,
}

#[derive(Deserialize)]
struct Raw {
    k: K,
    items: Vec<Item>,
    enchants: Vec<Enchant>,
    sets: HashMap<String, HashMap<u32, Bonus>>,
    consumables: Vec<Consumable>,
}

pub struct Db {
    pub k: K,
    pub items: Vec<Item>,
    pub enchants: Vec<Enchant>,
    /// set name -> (pieces needed, bonus), sorted
    pub sets: HashMap<String, Vec<(u32, Bonus)>>,
    pub consumables: Vec<Consumable>,
    by_id: HashMap<u32, usize>,
}
impl Db {
    pub fn item(&self, id: u32) -> Option<&Item> { self.by_id.get(&id).map(|&i| &self.items[i]) }
    pub fn enchant(&self, id: u32, slot: &str) -> Option<&Enchant> {
        self.enchants.iter().find(|e| e.id == id && e.s == slot)
    }
    pub fn consumable(&self, id: u32) -> Option<&Consumable> { self.consumables.iter().find(|c| c.id == id) }
}

/// Everything that comes from wowsims, in one piece: swapped as a whole when an update arrives. Old pieces stay in memory
/// for whoever still reads them.
pub struct Data { pub db: Db, pub trees: Vec<crate::search::Tree>, pub json: [String; 3], pub meta: Meta }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    /// the converter that made it; data of another version is not used
    pub format: u32,
    /// when it was made, in seconds since 1970
    pub made: u64,
    /// the versions of the files it was made from
    pub tags: HashMap<String, String>,
}
pub const FORMAT: u32 = 12;
impl Data {
    pub fn parse(json: [String; 3], meta: Meta) -> Result<Data, String> {
        let r: Raw = serde_json::from_str(&json[0]).map_err(|e| format!("db.json: {e}"))?;
        let trees = serde_json::from_str(&json[2]).map_err(|e| format!("talents.json: {e}"))?;
        let by_id = r.items.iter().enumerate().map(|(k, i)| (i.id, k)).collect();
        let sets = r.sets.into_iter().map(|(n, b)| {
            let mut v: Vec<_> = b.into_iter().collect();
            v.sort_by_key(|x| x.0);
            (n, v)
        }).collect();
        Ok(Data { db: Db { k: r.k, items: r.items, enchants: r.enchants, sets, consumables: r.consumables, by_id }, trees, json, meta })
    }
    /// The data this program was built with.
    pub fn built_in() -> Data {
        let [a, b, c, m] = crate::class::BUILT_IN;
        Data::parse([a, b, c].map(String::from), serde_json::from_str(m).expect("meta.json")).expect("built-in data")
    }
}
static NOW: AtomicPtr<Data> = AtomicPtr::new(std::ptr::null_mut());
pub fn data() -> &'static Data {
    let p = NOW.load(Acquire);
    if !p.is_null() { return unsafe { &*p } }
    static FIRST: OnceLock<()> = OnceLock::new();
    FIRST.get_or_init(|| install(Data::built_in()));
    unsafe { &*NOW.load(Acquire) }
}
/// Everything that starts from now on uses this data.
pub fn install(d: Data) { NOW.store(Box::leak(Box::new(d)), Release) }
#[inline] pub fn db() -> &'static Db { &data().db }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::Fighter;
    /// Against whom and where: the numbers are those of the texts in the game.
    #[test]
    fn some_items_care_for_the_fight() {
        let d = data();
        let (any, dwarf, orc, furbolg) = (Spot::default(), Spot { mob: 6, kin: 16, areas: 0 }, Spot { mob: 6, kin: 10, areas: 0 }, Spot { mob: 6, kin: 15, areas: 0 });
        let first = |id: u32, s: Spot| d.db.item(id).unwrap().effects(s).into_iter().next();
        let (ch, hit) = (|f: Option<Fx>| match f { Some(Fx::Proc { ch, .. }) => ch, _ => 0.0 }, |f: Option<Fx>| match f { Some(Fx::Proc { act, .. }) => match act[0] { Act::Dmg { max, .. } => max.round(), _ => 0.0 }, _ => 0.0 });
        // Hand of Justice, Heart of Wyrmthalak, Scented Runewood Brooch
        assert_eq!((ch(first(11815, any)), ch(first(11815, dwarf)), ch(first(11815, orc))), (0.01, 0.03, 0.01));
        assert_eq!((hit(first(22321, any)), hit(first(22321, orc)), hit(first(22321, dwarf))), (168.0, 504.0, 168.0));
        assert_eq!((hit(first(269741, any)), hit(first(269741, furbolg))), (0.0, 126.0));
        // Molten Heart of the Mountain, doubled in volcanic places
        let ap = |s| match first(249470, s) { Some(Fx::Use { stats, .. }) => stats.ap, _ => 0.0 };
        assert_eq!((ap(any), ap(Spot { areas: 1 << 8, ..any }), ap(Spot { areas: 1, ..any })), (55.0, 110.0, 55.0));
        // Cleansed Vilebranch Medallion, 14 attack power and 28 more in forests
        let mut s = crate::presets::default_setup();
        s.gear[12] = crate::stats::Gear { id: 270275, ..Default::default() };
        let mut sheet = |areas: u32| { s.encounter.areas = areas; Fighter::new(&s).unwrap().sheet.ap };
        let (none, forest, snow) = (sheet(0), sheet(1), sheet(4));
        assert!(none == snow && forest - none > 27.9 && forest - none < 40.0, "{none} {forest} {snow}");
        // the Natural flasks work everywhere but at Onyxia
        let f = d.db.consumable(274274).unwrap();
        assert_eq!((f.stats(0).crit, f.stats(3348).crit, f.stats(1084).crit), (28.0, 28.0, 0.0));
        // a biome of its own is no subtype: "Earth Elementals" are not all elementals
        assert!(d.db.items.iter().flat_map(|i| &i.more).all(|m| m.mobs | m.kin | m.areas != 0));
        assert!(d.db.items.iter().filter(|i| !i.more.is_empty()).count() >= 20);
    }
}
