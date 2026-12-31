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
}
macro_rules! each_stat { ($m:ident, $a:expr, $b:expr) => { $m!($a,$b; str agi sta int spi ap hit crit haste exp arp phys mp5 hitp critp expp wskill armor psn sp holy shitp scritp) } }
macro_rules! add_fields { ($a:expr,$b:expr; $($f:ident)*) => { $( $a.$f += $b.$f; )* } }
impl St {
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

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Item {
    pub id: u32,
    pub n: String,
    pub s: String,
    pub il: u32,
    pub q: u32,
    #[serde(default)] pub ph: u32,
    #[serde(default)] pub src: String,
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
    #[serde(default)] pub sfx: Vec<(u32, String, St)>,
    #[serde(default)] pub fx: Vec<Fx>,
    #[serde(default)] pub note: String,
    /// weapon skill: kind of weapon and how much more
    #[serde(default)] pub skill: Vec<(String, f64)>,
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
pub const FORMAT: u32 = 7;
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
