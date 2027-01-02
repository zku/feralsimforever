//! Turns a character setup into the flat numbers the rogue's engine runs on, in the stat order of wowsims/forever: raw
//! sums, then percent multipliers, then each attribute floored before anything derives from it.
use crate::apl::{self, Env, Program};
use crate::data::{db, Act, Fx, Item, St, K};
use serde::{Deserialize, Serialize};

pub const NSLOT: usize = 17;
pub const SLOTS: [&str; NSLOT] = ["head", "neck", "shoulder", "back", "chest", "wrist", "hands", "waist", "legs", "feet", "finger1", "finger2", "trinket1", "trinket2", "mainhand", "offhand", "ranged"];

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(default)]
pub struct Gear { pub id: u32, pub ench: u32, pub sfx: u32 }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Buffs {
    pub mark_of_the_wild: bool, pub kings: bool, pub might: bool, pub battle_shout: bool, pub strength_totem: bool,
    pub agility_totem: bool, pub windfury_totem: bool, pub sharpening_wheel: bool, pub lodestone: bool, pub enchanted_lute: bool, pub furious_howl: bool, pub leader_of_the_pack: bool,
    // on the boss
    pub sunder: bool, pub faerie_fire: bool, pub curse_of_recklessness: bool, pub gift_of_arthas: bool,
}
impl Default for Buffs {
    fn default() -> Self {
        Buffs { mark_of_the_wild: true, kings: true, might: true, battle_shout: true, strength_totem: true, agility_totem: true, windfury_totem: true, sharpening_wheel: false, lodestone: false, enchanted_lute: false, furious_howl: false, leader_of_the_pack: true, sunder: true, faerie_fire: true, curse_of_recklessness: false, gift_of_arthas: true }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Encounter {
    pub duration: f64, pub variation: f64, pub armor: f64, pub mob_type: u32,
    /// kind of creature within its type, the kinds of place it stands in as bits, and which boss the page took them from
    pub family: u32, pub areas: u32, pub boss: u32,
    pub behind: bool, pub bleed_immune: bool,
    /// Nature damage does nothing: no poisons
    pub poison_immune: bool,
    pub react_min_ms: f64, pub react_max_ms: f64,
    pub slips: Slips,
}
/// What the player gets wrong. The times are averages; each time is anything from nothing to twice that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slips {
    /// between the end of a global cooldown and the next button
    pub gap_ms: f64,
    /// a cooldown is ready and the player has not seen it
    pub shift_ms: f64,
    /// Slice and Dice or a bleed has run out and the player has not seen it, on top of the reaction time
    pub bleed_ms: f64,
    /// share of Slice and Dices and bleeds that are put up again in their last 3 seconds
    pub early: f64,
    /// share of finishers where the neighbouring one is pressed
    pub wrong: f64,
}
impl Default for Encounter {
    fn default() -> Self { Encounter { duration: 180.0, variation: 5.0, armor: 3731.0, mob_type: 0, family: 0, areas: 0, boss: 0, behind: true, bleed_immune: false, poison_immune: false, react_min_ms: 150.0, react_max_ms: 350.0, slips: Slips::default() } }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub race: String, pub talents: String, pub gear: Vec<Gear>, pub consumes: Vec<u32>, pub buffs: Buffs, pub encounter: Encounter,
    /// rotation source text
    pub apl: String,
    /// poison on the main hand and on the off hand, by its item; 0 leaves the choice to the simulator, 1 is none
    pub poisons: [u32; 2],
    /// open from Stealth
    pub stealth: bool,
    /// Blade Flurry and Premeditation just before the pull
    pub prepull: bool,
    /// the ranks of Backstab and Eviscerate that come from books
    pub backstab_book: bool, pub eviscerate_book: bool,
    /// stats on top of the gear, for stat weights and what-ifs; weapon DPS below 0 goes to the off hand
    pub extra: St, pub extra_dps: f64,
}
impl Default for Setup {
    fn default() -> Self { Setup { race: "Human".into(), talents: crate::presets::TALENTS[0].1.into(), gear: vec![Gear::default(); NSLOT], consumes: vec![], buffs: Buffs::default(), encounter: Encounter::default(), apl: String::new(), poisons: [0, 0], stealth: false, prepull: true, backstab_book: false, eviscerate_book: false, extra: St::default(), extra_dps: 0.0 } }
}
impl Setup {
    /// The poison on hand `h`: what is asked for, or what suits the build.
    pub fn poison(&self, h: usize) -> u32 {
        if self.poisons[h] != 0 { return self.poisons[h] }
        let t = Talents::parse(&self.talents);
        // Mutilate wants Deadly Poison on the target soon, and Venom and the fast daggers make more of Instant Poison in the main hand
        let first = t.a(16) > 0.0 || t.a(13) > 0.0 || t.s(15) > 0.0 && t.a(15) > 0.0;
        if first == (h == 0) { INSTANT } else { DEADLY_4 }
    }
}
/// Poisons by their item.
pub const INSTANT: u32 = 8928;
pub const DEADLY_4: u32 = 8985;
pub const DEADLY_5: u32 = 20844;

pub const TREES: [usize; 3] = [17, 19, 18];
#[derive(Clone, Copy, Debug, Default)]
pub struct Talents(pub [[u8; 20]; 3]);
impl Talents {
    pub fn parse(s: &str) -> Talents {
        let mut t = Talents::default();
        for (i, p) in s.split('-').take(3).enumerate() { for (j, c) in p.chars().take(TREES[i]).enumerate() { t.0[i][j] = c.to_digit(10).unwrap_or(0) as u8 } }
        t
    }
    /// Assassination, Combat, Subtlety
    pub fn a(&self, i: usize) -> f64 { self.0[0][i] as f64 }
    pub fn c(&self, i: usize) -> f64 { self.0[1][i] as f64 }
    pub fn s(&self, i: usize) -> f64 { self.0[2][i] as f64 }
}

/// Str Agi Sta offsets of a race; rogues start from 80/130/75
fn race(n: &str) -> [f64; 3] {
    match n {
        "Orc" => [3.0, -3.0, 2.0],
        "Dwarf" => [2.0, -4.0, 3.0],
        "Night Elf" => [-3.0, 5.0, -1.0],
        "Undead" => [-1.0, -2.0, 1.0],
        "Gnome" => [-5.0, 3.0, -1.0],
        "Troll" => [1.0, 2.0, 1.0],
        "High Order Skyborne" => [-3.0, 4.0, -1.0],
        "Windshaper Skyborne" => [-4.0, 3.0, 0.0],
        _ => [0.0; 3],
    }
}
pub const RACES: [&str; 9] = ["Human", "Dwarf", "Night Elf", "Gnome", "High Order Skyborne", "Orc", "Undead", "Troll", "Windshaper Skyborne"];

/// What the character sheet would show, everything permanent included.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Sheet {
    /// arcane, fire, frost, nature, shadow: from items, sets and enchants alone
    pub resist: [f64; 5],
    pub str: f64, pub agi: f64, pub sta: f64, pub ap: f64, pub crit: f64, pub hit: f64, pub exp: f64, pub haste: f64, pub arp: f64, pub phys: f64, pub energy: f64,
    /// main hand and off hand: damage with every bonus, speed, weapon skill above the usual
    pub mh_min: f64, pub mh_max: f64, pub mh_speed: f64, pub mh_skill: f64, pub oh_min: f64, pub oh_max: f64, pub oh_speed: f64, pub oh_skill: f64,
    pub mana: f64,
}

/// A temporary effect in its final units.
#[derive(Clone, Copy, Debug, Default)]
pub struct BuffDelta { pub ap: f32, /// share of all attack power on top
    pub apx: f32, pub crit: f32, /// the part of the crit that is not from agility: poisons and spells get it too
    pub aura: f32, pub hit: f32, pub exp: f32, pub haste: f32, pub arp: f32, pub phys: f32, pub armor: f32, pub poison: f32, pub dur: i32, pub max: u32 }
#[derive(Clone, Copy, Debug)]
pub enum PAct { Dmg { min: f32, max: f32, apc: f32, phys: bool, /// a health leech cannot crit
    leech: bool }, Dot { phys: bool, tick: f32, n: i32, per: i32 }, Buff(usize), Extra(u32), Energy(f32) }
#[derive(Clone, Debug)]
pub struct Proc { pub mask: u32, /// chance off a main hand and an off hand hit
    pub p: [f32; 2], pub icd: i32, pub act: Vec<PAct>, pub src: usize }
#[derive(Clone, Debug)]
pub struct Use { pub cd: i32, pub cat: u32, pub catcd: i32, pub buff: Option<usize>, pub act: Vec<PAct>, pub stack: Option<UseStack>, pub name: String }
#[derive(Clone, Copy, Debug)]
pub struct UseStack { pub every: i32, pub p: f32, pub buff: usize }

/// An explosive: its own cooldown and the one it puts on all of them, how long it takes to throw, and its fire damage.
#[derive(Clone, Copy, Debug)]
pub struct Bomb { pub cd: i32, pub wait: i32, pub cast: i32, pub min: f32, pub max: f32 }

/// One weapon.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hand {
    pub min: f32, pub max: f32, pub speed: f32, /// speed that abilities count attack power with
    pub norm: f32, pub skill: f32,
    /// crit from the weapon's stone and from Hack and Slash
    pub crit: f32,
    /// Hack and Slash gives extra attacks for it
    pub extra: bool, pub dagger: bool,
    /// chance out of 65536 that a missed white swing strikes again
    pub again: u32,
    /// chance of the poison on it to go off, and which one that is
    pub poison: f32, pub deadly: bool,
}

#[derive(Clone, Debug)]
pub struct Fighter {
    pub sheet: Sheet, pub env: Env, pub k: K,
    // --- base combat numbers (fractions, not percents)
    pub ap: f32, pub crit: f32, /// crit as the sheet shows it, for Death Mark's limit
    pub crit_sheet: f32, /// crit that does not come from Agility: bosses take up to 1.8% of it
    pub crit_aura: f32,
    pub hit: f32, pub exp: f32, pub haste: f32, pub arp: f32, pub phys: f32,
    pub mh: Hand, pub oh: Hand, pub dual: bool,
    // --- multipliers
    pub dmg: f32, pub ignore: f32,
    pub ss: f32, pub bs: f32, pub ambush: f32, pub muti: f32, pub hemo: f32, pub ghostly: f32, pub shank: f32, pub evis: f32, pub off: f32, pub garrote: f32, pub rupture: f32, pub instant: f32, pub deadly: f32, pub mark: f32,
    /// what a crit of the builders does
    pub lethal: f32, pub bs_crit: f32, pub muti_crit: f32, pub ambush_crit: f32,
    pub bs_add: f32, pub evis_lo: f32, pub evis_hi: f32, pub evis_cp: f32, pub deadly_tick: f32,
    // --- costs of the abilities, in the order of `apl::Action`
    pub cost: [f32; apl::NACT],
    pub max_energy: f32, pub poised: f32, pub knife_off: f32, pub regen_rush: f32,
    // --- cooldowns and durations in microseconds
    pub cd: [i32; apl::NACT],
    pub slice: f32, pub rupture_ticks: i32, pub garrote_ticks: i32,
    // --- chances out of 65536
    pub ruthless: u32, pub relentless: f32, pub seal: u32, pub wounds: u32, pub knife: u32, pub initiative: u32, pub hack: u32, pub flaw: f32, pub again_icd: i32, pub mutilates: bool, pub precision: f32,
    pub shank_energy: f32, pub venom: bool, pub head_rush: bool, pub hemo_on: bool,
    pub wf: bool, pub goa: f32, pub sunder: bool, pub armor: f32, pub armor_static: f32,
    pub behind: bool, pub bleed_immune: bool,
    pub react_lo: i32, pub react_span: u32,
    /// mistakes: the longest delays in microseconds, and chances out of 65536
    pub slips: bool, pub gap: i32, pub late_cd: i32, pub late_down: i32, pub early: u32, pub wrong: u32,
    pub dur: f64, pub var: f64,
    pub stealth: bool, pub prepull: bool,
    /// the race's cooldown: what it does, how long, how often
    pub racial: Option<usize>, pub racial_cd: i32, pub eureka: bool, /// the undead's drain
    pub grave: f32,
    // --- temporary effects
    pub buffs: Vec<BuffDelta>, pub buff_names: Vec<String>, pub procs: Vec<Proc>, pub uses: Vec<Use>, /// the one with the longest cooldown first
    pub bombs: Vec<Bomb>, pub proc_names: Vec<String>, /// the offensive potion among the uses
    pub potion: Option<usize>,
    pub spell_crit: f32, pub spell_miss: f32,
    pub prog: std::sync::Arc<Program>,
}

pub const CAT_POT: u32 = 4;
const BOMB: u32 = 24;
pub const TEA: u32 = 7676;
const JUJU_FLURRY: u32 = 12450;

struct Flat { raw: St, kings: f64 }
struct Final { str: f64, agi: f64, sta: f64, ap: f64, crit: f64, aura: f64, hit: f64, exp: f64, haste: f64, arp: f64, phys: f64 }
const CRIT_PER_AGI: f64 = 0.0345;
impl Flat {
    fn finish(&self) -> Final {
        let r = &self.raw;
        let f = |x: f64| (x + 1e-9).floor();
        let (s, a, st) = (f(r.str * self.kings), f(r.agi * self.kings), f(r.sta * self.kings));
        let aura = r.critp + r.crit / 14.0;
        Final { str: s, agi: a, sta: st, ap: r.ap + s + a, crit: CRIT_PER_AGI * a + aura, aura, hit: r.hitp + r.hit / 10.0, exp: r.expp + r.exp / 10.0,
            haste: (1.0 + r.hastep / 100.0) * (1.0 + r.haste / 1000.0), arp: r.arp, phys: r.phys }
    }
}

pub fn us(s: f64) -> i32 { (s * 1e6).round() as i32 }
// Shares of attack power are measured by wowsims, not stated in the game's files (EV-0086 there); each follows a later raise of the ability.
const DEADLY_AP: f64 = 0.0089 * 24.0 / 18.0;
pub const INSTANT_AP: f32 = 0.0100 * 1.205;
pub const EVIS_AP: f32 = 0.029 * 1.113;
pub const GARROTE_AP: f32 = 0.0291 * 1.185;
pub const RUPTURE_AP: [f32; 6] = [0.0, 0.01 * 1.175, 0.02 * 1.175, 0.03 * 1.175, 0.03 * 1.175, 0.03 * 1.175];
pub const DEADLY_AP32: f32 = DEADLY_AP as f32;
/// Death Mark: stored per combo point, and its limit: base, per point, attack power per point, and the factor on it all.
pub const MARK: (f32, f32, f32, f32, f32) = (0.12, 156.0, 245.0, 0.04, 1.5);

impl Fighter {
    pub fn new(s: &Setup) -> Result<Fighter, String> {
        use crate::apl::Action as A;
        let d = db();
        let e = &s.encounter;
        if !(1.0..=1000.0).contains(&e.duration) || !(0.0..=1000.0).contains(&e.variation) || e.duration + e.variation > 1000.0 { return Err("the fight has to last between 1 and 1000 seconds".into()) }
        let t = Talents::parse(&s.talents);
        let k: &'static K = &d.k;
        let rank = |v: &Vec<f64>, n: f64| if n > 0.0 { v.get(n as usize - 1).or(v.last()).copied().unwrap_or(0.0) } else { 0.0 };
        for (i, tr) in crate::search::trees().iter().enumerate() { for (j, x) in tr.t.iter().enumerate() { if t.0[i][j] as u32 > x.m { return Err(format!("{} has {} points, the most is {}", x.n, t.0[i][j], x.m)) } } }
        let ro = race(&s.race);
        let is = |n: &str| s.race == n;
        let b = &s.buffs;
        let spot = crate::data::Spot { mob: e.mob_type, kin: e.family, areas: e.areas };
        let mob_bit = if e.mob_type == 0 { 0 } else { 1u32 << (e.mob_type - 1) };
        let mut raw = St { str: 80.0 + ro[0], agi: 130.0 + ro[1], sta: 75.0 + ro[2], ap: 100.0, ..Default::default() };
        if s.race.ends_with("Skyborne") { raw.hastep = 2.0 }
        if is("Human") { raw.critp += 1.0 }
        if is("Dwarf") { raw.hitp += 1.0 }
        raw.add(&s.extra);
        let mut fx: Vec<(String, Fx, usize)> = vec![]; // name, effect, from the main hand (1), the off hand (2) or neither
        let mut sets: Vec<(&str, u32)> = vec![];
        let mut held: [Option<&Item>; 2] = [None, None];
        let mut flat_dmg = [0.0f64; 2];
        let mut skill: Vec<(&str, f64)> = vec![];
        for (sl, g) in s.gear.iter().enumerate().take(NSLOT) {
            if g.id == 0 { continue }
            let it = d.item(g.id).ok_or_else(|| format!("unknown item {}", g.id))?;
            raw.add(&it.st);
            if g.sfx != 0 { if let Some(x) = it.sfx.iter().find(|x| x.0 == g.sfx) { raw.add(&x.2) } }
            for (m, st) in &it.vs { if *m == e.mob_type && *m != 0 { raw.add(st) } }
            raw.add(&spot.stats(&it.at));
            if let Some(n) = &it.set { if !s.gear[..sl].iter().any(|o| o.id == g.id) { match sets.iter_mut().find(|x| x.0 == n) { Some(x) => x.1 += 1, None => sets.push((n, 1)) } } }
            for (n, v) in &it.skill { skill.push((n, *v)) }
            let hand = if sl == 14 || sl == 15 { sl - 13 } else { 0 };
            if hand > 0 { held[hand - 1] = Some(it) }
            for f in it.effects(spot) { if sl == 13 && s.gear[12].id == g.id || sl == 11 && s.gear[10].id == g.id { continue } fx.push((it.n.clone(), f, hand)) }
            if g.ench != 0 {
                let slot = if sl == 10 || sl == 11 { "finger" } else if hand > 0 { "weapon" } else { SLOTS[sl] };
                if let Some(en) = d.enchant(g.ench, slot) { raw.add(&en.st); if hand > 0 { flat_dmg[hand - 1] += en.wd } for f in &en.fx { fx.push((en.n.clone(), f.clone(), hand)) } }
            }
        }
        if held[0].map_or(true, |i| i.dps <= 0.0) { return Err("a rogue needs a weapon in the main hand".into()) }
        for (n, c) in &sets {
            if let Some(bs) = d.sets.get(*n) { for (need, bo) in bs { if c >= need {
                raw.add(&bo.st);
                for (m, st) in &bo.vsm { if m & mob_bit != 0 { raw.add(st) } }
                raw.add(&spot.stats(&bo.at));
                for f in &bo.fx { fx.push((format!("{n} ({need})"), f.clone(), 0)) }
            } } }
        }
        let resist = raw.resist();
        // consumables: of elixirs, scrolls and Jujus the strongest counts per stat, and of each kind of elixir, and of food and drinks, only one is active
        let mut elixir = St::default();
        let mut tea = false;
        let mut stone_crit = [0.0f64; 2];
        let mut kinds: Vec<&str> = vec![];
        for c in &s.consumes {
            if *c == TEA { tea = true; continue }
            let Some(c) = d.consumable(*c) else { continue };
            if c.id == JUJU_FLURRY { continue }
            for x in &c.fx { fx.push((c.n.clone(), x.clone(), 0)) }
            let g = match c.ty { 3 if c.fx.is_empty() => "well fed", 2 => "flask", 6 => "stone", _ => c.g.as_str() };
            if !g.is_empty() { if kinds.contains(&g) { continue } kinds.push(g) }
            let mut st = c.stats(e.boss);
            for (m, x) in &c.vs { if *m == e.mob_type && *m != 0 { st.add(x) } }
            match c.ty {
                1 => {
                    let dur = if c.dur > 0.0 { c.dur } else { 20.0 };
                    fx.push((c.n.clone(), Fx::Use { cd: 120.0, cat: CAT_POT, catcd: 120.0, dur, stats: st, stack: None, charges: 0, act: vec![], cast: 0.0 }, 0));
                }
                // one on each weapon that it fits; its crit is that weapon's alone
                6 => for h in 0..2 { if let Some(i) = held[h] { let bit = match i.wt.as_deref() { Some("Axe") => 0, Some("Mace") => 4, Some("Sword") => 7, Some("Fist") => 13, Some("Dagger") => 15, _ => 31 }; if c.mask == 0 || c.mask >> bit & 1 == 1 { flat_dmg[h] += c.wd; stone_crit[h] += c.st.critp; raw.ap += c.st.ap } } },
                _ if matches!(c.ty, 4 | 11) || c.el => {
                    macro_rules! mx { ($($f:ident)*) => { $( elixir.$f = elixir.$f.max(c.st.$f); )* } }
                    mx!(str agi sta int spi ap hit crit haste exp arp phys mp5 hitp critp expp);
                }
                _ => raw.add(&c.st),
            }
        }
        raw.add(&elixir);
        // these come in pairs of which only the stronger counts
        let one = |x: bool, a: f64, y: bool, c: f64| (if x { a } else { 0.0f64 }).max(if y { c } else { 0.0 });
        let all = one(b.mark_of_the_wild, k.motw, b.enchanted_lute, k.lute);
        for x in [&mut raw.str, &mut raw.agi, &mut raw.sta] { *x += all }
        raw.str += one(b.strength_totem, k.strength_totem, b.sharpening_wheel, k.wheel);
        raw.ap += one(b.might, k.might, b.lodestone, k.lodestone) + one(b.battle_shout, k.battle_shout, b.furious_howl, k.howl);
        if b.agility_totem { raw.agi += k.agility_totem }
        if b.leader_of_the_pack { raw.critp += k.leader }
        raw.critp += rank(&k.malice, t.a(2));
        raw.hitp += rank(&k.precision, t.c(5));
        raw.expp += rank(&k.weapon_expertise, t.c(12));
        let flat = Flat { raw, kings: if b.kings { 1.0 + k.kings } else { 1.0 } };
        let f = flat.finish();

        // --- the weapons
        let hack = t.c(16);
        let mut hands = [Hand::default(); 2];
        for h in 0..2 {
            let Some(i) = held[h].filter(|i| i.dps > 0.0) else { continue };
            let wt = i.wt.as_deref().unwrap_or("");
            let more = flat_dmg[h] + (if h == 0 { s.extra_dps.max(0.0) } else { (-s.extra_dps).max(0.0) }) * i.spd;
            let (lo, hi) = i.wd.unwrap_or((1.0, 2.0));
            let dagger = wt == "Dagger";
            let edge = matches!(wt, "Dagger" | "Fist");
            let p = s.poison(h);
            let deadly = p == DEADLY_4 || p == DEADLY_5;
            let chance = if e.poison_immune { 0.0 } else if p == INSTANT { k.instant_chance } else if deadly { k.deadly_chance } else { 0.0 };
            hands[h] = Hand { again: 0,
                min: (lo + more) as f32, max: (hi + more) as f32, speed: i.spd as f32, norm: if dagger { 1.7 } else { 2.4 }, skill: skill.iter().filter(|x| x.0 == wt).map(|x| x.1).sum::<f64>() as f32,
                crit: (stone_crit[h] / 100.0 + if edge { rank(&k.hack_crit, hack) } else { 0.0 }) as f32, extra: hack > 0.0 && matches!(wt, "Sword" | "Axe"), dagger,
                poison: if chance > 0.0 { (chance + rank(&k.better_poisons, t.a(11))) as f32 } else { 0.0 }, deadly,
            };
        }
        let dual = hands[1].speed > 0.0;
        let mace = held.iter().flatten().any(|i| i.wt.as_deref() == Some("Mace"));
        let ignore = rank(&k.serrated_armor, t.s(9)) + if mace { rank(&k.hack_armor, hack) } else { 0.0 };

        // --- costs, before anything temporary
        let mut cost = [0f64; apl::NACT];
        let dirty = rank(&k.dirty_deeds, t.s(3));
        let eff = rank(&k.efficient, t.c(1));
        for (a, c) in [(A::Sinister, k.ss_cost - eff), (A::Backstab, k.bs_cost), (A::Hemorrhage, k.hemo_cost - eff), (A::Mutilate, k.muti_cost), (A::Ghostly, k.ghostly_cost), (A::Shank, k.shank_cost), (A::Ambush, k.ambush_cost), (A::Garrote, k.garrote_cost - dirty),
            (A::Eviscerate, k.evis_cost - if t.c(11) > 0.0 { k.flawless } else { 0.0 }), (A::Rupture, k.rupture_cost), (A::Slice, k.slice_cost), (A::Expose, k.expose_cost - rank(&k.better_expose, t.a(4))), (A::Mark, k.mark_cost), (A::Flurry, k.flurry_cost)] { cost[a as usize] = c.max(0.0) }
        let mut hard = [1f64; apl::NACT];
        let mut cd = [0i32; apl::NACT];
        for (a, c) in [(A::Ghostly, k.ghostly_cd), (A::Shank, k.shank_cd - rank(&k.steel_cd, t.c(17))), (A::Mark, k.mark_cd), (A::Cold, k.cold_cd), (A::Flurry, k.flurry_cd), (A::Rush, k.rush_cd), (A::Premeditation, k.premed_cd), (A::Vanish, k.vanish_cd - rank(&k.elusive, t.s(10))), (A::Preparation, k.prep_cd)] { cd[a as usize] = us(c) }

        let gnome = is("Gnome");
        let max_energy = (100.0 + rank(&k.vigor, t.a(6))) * if gnome { 1.05 } else { 1.0 };
        let spell_crit = f.aura / 100.0;
        let spell_miss = (0.17 - f.hit / 100.0).max(0.0);

        let mut buffs: Vec<BuffDelta> = vec![];
        let mut buff_names: Vec<String> = vec![];
        let mut procs: Vec<Proc> = vec![];
        let mut proc_names = vec![];
        let mut uses: Vec<Use> = vec![];
        let mut bombs: Vec<Bomb> = vec![];
        let (mut head_rush, mut flaw, mut again_icd) = (false, 0.0f32, 0);
        let delta = |st: &St, dur: f64, max: u32| -> BuffDelta {
            let mut r2 = flat.raw; r2.add(st);
            let g = Flat { raw: r2, kings: flat.kings }.finish();
            BuffDelta { ap: (g.ap - f.ap) as f32, apx: 0.0, crit: ((g.crit - f.crit) / 100.0) as f32, aura: ((g.aura - f.aura) / 100.0) as f32, hit: ((g.hit - f.hit) / 100.0) as f32, exp: ((g.exp - f.exp) / 100.0) as f32, haste: (g.haste / f.haste) as f32, arp: (g.arp - f.arp) as f32, phys: (g.phys - f.phys) as f32, armor: 0.0, poison: (st.psn / 100.0) as f32, dur: us(dur), max }
        };
        // an item's bleed: rolls to land like a special, and its ticks can crit
        let bleed = (1.0 - (0.08 - f.hit / 100.0).max(0.0) - (0.065 - f.exp / 100.0).max(0.0)) * (1.0 + (f.crit / 100.0 - 0.03).max(0.0));
        for (name, x, hand) in &fx {
            let acts = |act: &Vec<Act>, buffs: &mut Vec<BuffDelta>, buff_names: &mut Vec<String>| -> Vec<PAct> {
                act.iter().filter_map(|a| Some(match a {
                    Act::Dmg { phys, min, max, apc, leech } => PAct::Dmg { leech: *leech, min: *min as f32, max: *max as f32, apc: *apc as f32, phys: *phys },
                    Act::Dot { tick, per, dur, phys } => PAct::Dot { phys: *phys, tick: (*tick * if *phys { bleed } else { 1.0 }) as f32, n: (dur / per).round() as i32, per: us(*per) },
                    Act::Buff { dur, stats, max } => { buffs.push(delta(stats, *dur, *max)); buff_names.push(name.clone()); PAct::Buff(buffs.len() - 1) }
                    Act::Sunder { amt, stacks, dur } => { buffs.push(BuffDelta { haste: 1.0, armor: *amt as f32, dur: us(*dur), max: *stacks, ..Default::default() }); buff_names.push(name.clone()); PAct::Buff(buffs.len() - 1) }
                    Act::Extra { n } => PAct::Extra(*n), Act::Energy { amt } => PAct::Energy(*amt as f32), Act::Mana { .. } => return None,
                })).collect()
            };
            match x {
                Fx::Proc { mask, ch, ppm, icd, weapon, mh, only, act } => {
                    if *only != 0 && *only != e.mob_type { continue }
                    let a = acts(act, &mut buffs, &mut buff_names);
                    if a.is_empty() { continue }
                    // so many per minute: the slower the weapon that hits, the likelier; a weapon's own effect needs that weapon
                    let p = |h: usize| if *weapon && *hand != h + 1 || *mh && h == 1 || hands[h].speed == 0.0 { 0.0 } else if *ppm > 0.0 { *ppm as f32 * hands[h].speed / 60.0 } else { *ch as f32 };
                    procs.push(Proc { mask: *mask, p: [p(0), p(1)], icd: us(*icd), act: a, src: proc_names.len() });
                    proc_names.push(name.clone());
                }
                // explosives wait for a moment without anything to press
                Fx::Use { cat: BOMB, cd, catcd, cast, act, .. } => if let Some(Act::Dmg { min, max, .. }) = act.first() { bombs.push(Bomb { cd: us(*cd), wait: us(*catcd), cast: us(*cast), min: *min as f32, max: *max as f32 }) },
                Fx::Use { cd, cat, catcd, dur, stats, stack, act, .. } => {
                    let a = acts(act, &mut buffs, &mut buff_names);
                    let buff = if *dur > 0.0 { buffs.push(delta(stats, *dur, 1)); buff_names.push(name.clone()); Some(buffs.len() - 1) } else { None };
                    let stack = stack.as_ref().map(|k| { buffs.push(delta(&k.stats, *dur, k.max)); buff_names.push(format!("{name} stacks")); UseStack { every: us(k.every), p: (k.ppm / 60.0) as f32, buff: buffs.len() - 1 } });
                    uses.push(Use { cd: us(*cd), cat: *cat, catcd: us(*catcd), buff, act: a, stack, name: name.clone() });
                }
                Fx::HeadRush => head_rush = true,
                Fx::Cost { spells, amt } => for a in spells.iter().filter_map(|n| apl::Action::parse(n)) { cost[a as usize] = (cost[a as usize] - amt).max(0.0) },
                Fx::Harder { spells, pct } => for a in spells.iter().filter_map(|n| apl::Action::parse(n)) { hard[a as usize] *= 1.0 + pct / 100.0 },
                Fx::Again { ch, icd } => if *hand > 0 { hands[hand - 1].again = (ch * 65536.0) as u32; again_icd = us(*icd) },
                Fx::RevealedFlaw => flaw = 0.05,
                _ => {}
            }
        }
        if s.consumes.contains(&JUJU_FLURRY) { buffs.push(BuffDelta { haste: 1.03, dur: us(20.0), max: 1, ..Default::default() }); buff_names.push("Juju Flurry".into()); uses.push(Use { cd: us(60.0), cat: 0, catcd: 0, buff: Some(buffs.len() - 1), act: vec![], stack: None, name: "Juju Flurry".into() }) }
        let potion = uses.iter().position(|u| u.cat == CAT_POT);
        // the race's own cooldown
        let (r, racial_cd) = match s.race.as_str() {
            "Night Elf" => (Some(("Elune's Light", BuffDelta { crit: 0.10, haste: 1.0, dur: us(15.0), max: 1, ..Default::default() })), 180.0),
            "Orc" => (Some(("Blood Fury", BuffDelta { apx: 0.10, haste: 1.0, dur: us(15.0), max: 1, ..Default::default() })), 120.0),
            "Troll" => (Some(("Berserking", BuffDelta { haste: 1.1, dur: us(15.0), max: 1, ..Default::default() })), 180.0),
            "Gnome" => (Some(("Eureka!", BuffDelta { haste: 1.0, dur: us(8.0), max: 1, ..Default::default() })), 120.0),
            _ => (None, 0.0),
        };
        let racial = r.map(|(n, x)| { buffs.push(x); buff_names.push(n.into()); buffs.len() - 1 });
        bombs.sort_by_key(|b| -b.cd);
        bombs.truncate(crate::engine::NBOMB);
        if buffs.len() > crate::engine::NBUF { return Err("too many temporary effects at once".into()) }

        let (muti_ok, stab_ok) = (t.a(16) > 0.0 && hands[0].dagger && hands[1].dagger, hands[0].dagger && e.behind);
        let env = Env {
            cost: cost.map(|x| x as f32), cd: cd.map(|x| x as f32 * 1e-6),
            max_energy: max_energy as f32, poised: (k.poised_cost + rank(&k.composure, t.c(9))) as f32, knife: k.knife_cost as f32, rush: t.c(18) > 0.0, gnome,
            can: {
                let mut c = [true; apl::NACT];
                for (a, x) in [(A::Backstab, stab_ok), (A::Hemorrhage, t.s(15) > 0.0), (A::Mutilate, muti_ok), (A::Ghostly, t.s(11) > 0.0), (A::Shank, dual), (A::Ambush, stab_ok), (A::Garrote, !e.bleed_immune && (e.behind || t.s(3) > 0.0)), (A::Rupture, !e.bleed_immune),
                    (A::Mark, t.s(17) > 0.0), (A::Cold, t.a(10) > 0.0), (A::Flurry, t.c(15) > 0.0), (A::Rush, t.c(18) > 0.0), (A::Premeditation, t.s(8) > 0.0), // nobody vanishes without anything to do from Stealth
                    (A::Vanish, e.behind || !e.bleed_immune && t.s(3) > 0.0), (A::Preparation, t.s(14) > 0.0), (A::Items, uses.iter().any(|u| u.cat != CAT_POT)), (A::Racial, racial.is_some()), (A::Potion, potion.is_some()), (A::Tea, tea)] { c[a as usize] = x }
                c
            },
            tal: t.0, duration: e.duration as f32, behind: e.behind, bleed_immune: e.bleed_immune, sundered: b.sunder, dagger: hands[0].dagger, poisoned: hands.iter().any(|h| h.deadly && h.poison > 0.0),
        };
        let prog = apl::compile(&s.apl, &env)?;
        let minor = b.faerie_fire || b.curse_of_recklessness;
        let longest = |ms: f64| us(ms.clamp(0.0, 10_000.0) * 2e-3);
        let chance = |p: f64| (p.clamp(0.0, 1.0) * 65536.0) as u32;
        let versus = match (s.race.as_str(), e.mob_type) { ("Dwarf" | "Troll", 1) => 1.05, (r, 4) if r.ends_with("Skyborne") => 1.05, _ => 1.0 };
        let opp = 1.0 + rank(&k.opportunity, t.s(2));
        let agg = 1.0 + rank(&k.aggression, t.c(13));
        let off = 1.0 + rank(&k.dual_wield, t.c(14));
        let coup = 1.0 + rank(&k.coup_mark, t.c(0));
        let (ev, ecp) = if s.eviscerate_book { (k.evis9_dmg, k.evis9_cp) } else { (k.evis_dmg, k.evis_cp) };
        let ap = |h: &Hand, x: f64| x * h.speed as f64 * f.ap / 14.0;
        let show = |h: &Hand, x: f64| ((h.min as f64 * x + ap(h, x)).round(), (h.max as f64 * x + ap(h, x)).round());
        let ((m0, m1), (o0, o1)) = (show(&hands[0], 1.0), show(&hands[1], 0.5 * off));
        // 15 health per stamina, the first 20 points 1 each; every raid has a priest for Power Word: Fortitude
        let health = 1543.0 + 15.0 * (f.sta + 70.0 * if b.kings { 1.1 } else { 1.0 } - 20.0);
        let kn = |x: f64| x as f32;
        Ok(Fighter {
            env, k: k.clone(), sheet: Sheet { resist, str: f.str, agi: f.agi, sta: f.sta, ap: f.ap, crit: f.crit, hit: f.hit, exp: f.exp, haste: (f.haste - 1.0) * 100.0, arp: f.arp, phys: f.phys, energy: max_energy, mh_min: m0, mh_max: m1, mh_speed: hands[0].speed as f64, mh_skill: hands[0].skill as f64, oh_min: o0, oh_max: o1, oh_speed: hands[1].speed as f64, oh_skill: hands[1].skill as f64, mana: 0.0 },
            ap: kn(f.ap), crit: kn(f.crit / 100.0), crit_sheet: kn((f.crit + stone_crit[0]) / 100.0), crit_aura: kn(f.aura / 100.0), hit: kn(f.hit / 100.0), exp: kn(f.exp / 100.0), haste: kn(f.haste), arp: kn(f.arp), phys: kn(f.phys),
            mh: hands[0], oh: hands[1], dual,
            dmg: kn(versus), ignore: kn(1.0 - ignore),
            ss: kn(agg * hard[A::Sinister as usize]), bs: kn(k.bs_x * opp * hard[A::Backstab as usize]), ambush: kn(k.ambush_x * opp * hard[A::Ambush as usize]), muti: kn(k.muti_x * opp * hard[A::Mutilate as usize]), hemo: kn(if hands[0].dagger { k.hemo_dagger } else { k.hemo_x } * hard[A::Hemorrhage as usize]),
            ghostly: kn(if hands[0].dagger { k.ghostly_dagger } else { k.ghostly_x } * hard[A::Ghostly as usize]), shank: kn(k.shank_x * off * hard[A::Shank as usize]), evis: kn(agg * (1.0 + rank(&k.coup, t.c(0))) * hard[A::Eviscerate as usize]),
            off: kn(off), garrote: kn(1.0 + rank(&k.opportunity_dot, t.s(2))), rupture: kn(1.0 + rank(&k.serrated_rupture, t.s(9))), instant: kn(1.0 + rank(&k.vile_instant, t.a(9))), deadly: kn(1.0 + rank(&k.vile_deadly, t.a(9))), mark: kn(coup),
            lethal: kn(2.0 + rank(&k.lethality, t.a(8))), bs_crit: kn(rank(&k.wounds_bs, t.c(3))), muti_crit: kn(rank(&k.wounds_muti, t.c(3))), ambush_crit: kn(rank(&k.better_ambush, t.s(5))),
            bs_add: kn(if s.backstab_book { k.bs9_add } else { k.bs_add }), evis_lo: kn(ev * (1.0 - k.evis_var / 2.0)), evis_hi: kn(ev * (1.0 + k.evis_var / 2.0)), evis_cp: kn(ecp), deadly_tick: kn(if s.poisons.contains(&DEADLY_5) { k.deadly5_tick } else { k.deadly4_tick }),
            cost: cost.map(kn), max_energy: kn(max_energy), poised: kn(k.poised_cost + rank(&k.composure, t.c(9))), knife_off: kn(k.knife_cost), regen_rush: kn(1.0 + k.rush_regen), cd,
            slice: kn(1.0 + rank(&k.better_slice, t.a(5))),
            rupture_ticks: ((k.rupture_dur + if t.a(7) > 0.0 { k.splatter_rupture } else { 0.0 }) / 2.0).round() as i32, garrote_ticks: ((k.garrote_dur + if t.a(7) > 0.0 { k.splatter_garrote } else { 0.0 }) / 3.0).round() as i32,
            again_icd, mutilates: muti_ok, precision: kn(rank(&k.precision, t.c(5)) / 100.0), ruthless: chance(rank(&k.ruthlessness, t.a(3))), relentless: kn(rank(&k.relentless, t.a(12))), seal: chance(rank(&k.seal_fate, t.a(15))), wounds: chance(rank(&k.wounds_cp, t.c(3))), knife: chance(rank(&k.boot_knife, t.s(16))), initiative: chance(rank(&k.initiative, t.s(7))), hack: chance(rank(&k.hack_extra, hack)), flaw,
            shank_energy: kn(k.shank_energy + rank(&k.steel_energy, t.c(17))), venom: t.a(13) > 0.0, head_rush, hemo_on: t.s(15) > 0.0,
            wf: b.windfury_totem, goa: if b.gift_of_arthas { kn(k.arthas) } else { 0.0 }, sunder: b.sunder, armor: kn(e.armor), armor_static: if minor { kn(k.faerie_fire) } else { 0.0 },
            behind: e.behind, bleed_immune: e.bleed_immune,
            react_lo: us(e.react_min_ms.clamp(10.0, 5000.0) / 1000.0), react_span: us((e.react_max_ms - e.react_min_ms).clamp(10.0, 5000.0) / 1000.0) as u32,
            slips: e.slips != Slips::default(), gap: longest(e.slips.gap_ms), late_cd: longest(e.slips.shift_ms), late_down: longest(e.slips.bleed_ms), early: chance(e.slips.early), wrong: chance(e.slips.wrong),
            dur: e.duration, var: e.variation, stealth: s.stealth, prepull: s.prepull,
            racial, racial_cd: us(racial_cd), eureka: gnome, grave: if is("Undead") { kn(health * k.grave_share) } else { 0.0 },
            buffs, buff_names, procs, uses, bombs, proc_names, potion, spell_crit: kn(spell_crit), spell_miss: kn(spell_miss), prog,
        })
    }
}
