//! Turns a character setup into the flat numbers the engine runs on. This follows the wowsims/forever stat order:
//! raw sums, then percent multipliers, then each attribute floored before anything derives from it.
use crate::apl::{self, Env, Program};
use crate::engine::CASTS;
use crate::data::{db, Act, Fx, St, K};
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
    pub arcane_intellect: bool, pub divine_spirit: bool, pub mana_spring: bool, pub blessing_of_wisdom: bool,
    // on the boss
    pub sunder: bool, pub faerie_fire: bool, pub curse_of_recklessness: bool, pub gift_of_arthas: bool, pub judgement_of_wisdom: bool,
    /// another paladin's
    pub judgement_of_the_crusader: bool,
    pub curse_of_elements: bool,
}
impl Default for Buffs {
    fn default() -> Self {
        Buffs { mark_of_the_wild: true, kings: true, might: true, battle_shout: true, strength_totem: true, agility_totem: true, windfury_totem: true, sharpening_wheel: false, lodestone: false, enchanted_lute: false, furious_howl: false, leader_of_the_pack: true, arcane_intellect: true, divine_spirit: true, mana_spring: true, blessing_of_wisdom: true, sunder: true, faerie_fire: true, curse_of_recklessness: false, gift_of_arthas: false, judgement_of_wisdom: true, judgement_of_the_crusader: false, curse_of_elements: true }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Encounter {
    pub duration: f64, pub variation: f64, pub armor: f64, pub mob_type: u32,
    /// kind of creature within its type, the kinds of place it stands in as bits, and which boss the page took them from
    pub family: u32, pub areas: u32, pub boss: u32,
    pub behind: bool,
    /// the share of the fight at whose start the boss has 20% of its health left
    pub execute: f64,
    pub react_min_ms: f64, pub react_max_ms: f64,
    pub slips: Slips,
}
/// What the player gets wrong. The times are averages; each time is anything from nothing to twice that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slips {
    /// between the end of a global cooldown and the next button
    pub gap_ms: f64,
    /// Judgement is ready and the player has not seen it
    pub judge_ms: f64,
    /// the seal should change and the player has not seen it
    pub seal_ms: f64,
    /// share of buttons where the neighbouring one is pressed: Holy Strike for Consecration, one seal for the other
    pub wrong: f64,
}
impl Default for Encounter {
    fn default() -> Self { Encounter { duration: 180.0, variation: 5.0, armor: 3731.0, mob_type: 0, family: 0, areas: 0, boss: 0, behind: true, execute: 0.2, react_min_ms: 150.0, react_max_ms: 350.0, slips: Slips::default() } }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub race: String, pub talents: String, pub gear: Vec<Gear>, pub consumes: Vec<u32>, pub buffs: Buffs, pub encounter: Encounter,
    /// rotation source text
    pub apl: String,
    /// the judgement this paladin keeps on the boss: crusader, wisdom, light or none. Its seal is up before the pull
    pub judge_for: String,
    /// the fight starts at a distance of 25 yards
    pub approach: bool,
    /// stats on top of the gear, for stat weights and what-ifs
    pub extra: St, pub extra_dps: f64,
}
impl Default for Setup {
    fn default() -> Self { Setup { race: "Human".into(), talents: crate::presets::TALENTS[0].1.into(), gear: vec![Gear::default(); NSLOT], consumes: vec![], buffs: Buffs::default(), encounter: Encounter::default(), apl: String::new(), judge_for: "crusader".into(), approach: true, extra: St::default(), extra_dps: 0.0 } }
}

pub const TREES: [usize; 3] = [17, 17, 17];
#[derive(Clone, Copy, Debug, Default)]
pub struct Talents(pub [[u8; 20]; 3]);
impl Talents {
    pub fn parse(s: &str) -> Talents {
        let mut t = Talents::default();
        for (i, p) in s.split('-').take(3).enumerate() { for (j, c) in p.chars().take(TREES[i]).enumerate() { t.0[i][j] = c.to_digit(10).unwrap_or(0) as u8 } }
        t
    }
    /// Holy, Protection, Retribution
    pub fn h(&self, i: usize) -> f64 { self.0[0][i] as f64 }
    pub fn p(&self, i: usize) -> f64 { self.0[1][i] as f64 }
    pub fn r(&self, i: usize) -> f64 { self.0[2][i] as f64 }
}

/// Str Agi Sta Int Spi offsets of a race; paladins start from 105/65/100/70/75
fn race(n: &str) -> [f64; 5] {
    match n { "Dwarf" => [2.0, -4.0, 3.0, -1.0, -1.0], "Undead" => [-1.0, -2.0, 1.0, -2.0, 5.0], _ => [0.0; 5] }
}
pub const RACES: [&str; 3] = ["Human", "Dwarf", "Undead"];
const BASE_MANA: f64 = 1512.0;
const BEAST: u32 = 1;
const DEMON: u32 = 2;
const UNDEAD: u32 = 8;

/// What the character sheet would show, everything permanent included.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Sheet {
    /// arcane, fire, frost, nature, shadow: from items, sets and enchants alone
    pub resist: [f64; 5],
    pub str: f64, pub agi: f64, pub sta: f64, pub int: f64, pub spi: f64, pub ap: f64, pub crit: f64, pub hit: f64, pub exp: f64, pub haste: f64,
    pub arp: f64, pub phys: f64, pub mana: f64, pub mp5: f64, pub weapon_min: f64, pub weapon_max: f64, pub speed: f64, pub skill: f64,
    /// Holy spells: damage, crit, hit, and casting speed
    pub sp: f64, pub scrit: f64, pub shit: f64, pub chaste: f64,
}

/// A temporary effect in its final units.
#[derive(Clone, Copy, Debug, Default)]
pub struct BuffDelta { pub ap: f32, pub sp: f32, pub crit: f32, pub scrit: f32, pub hit: f32, pub shit: f32, pub exp: f32, pub haste: f32, pub chaste: f32, pub arp: f32, pub phys: f32, pub armor: f32, pub dur: i32, pub max: u32 }
#[derive(Clone, Copy, Debug)]
pub enum PAct { Dmg { e: f32, min: f32, max: f32, apc: f32, phys: bool, /// a health leech cannot crit
    leech: bool }, Dot { tick: f32, n: i32, per: i32 }, Buff(usize), Extra(u32), Mana(f32) }
#[derive(Clone, Debug)]
pub struct Proc { pub mask: u32, pub p: f32, pub icd: i32, pub act: Vec<PAct>, pub src: usize }
#[derive(Clone, Debug)]
pub struct Use { pub cd: i32, pub cat: u32, pub catcd: i32, pub buff: Option<usize>, pub act: Vec<PAct>, pub stack: Option<UseStack>, pub name: String, /// the share of the fight after which it starts on its own; 0 for what the player uses
    pub from: f32 }
#[derive(Clone, Copy, Debug)]
pub struct UseStack { pub every: i32, pub p: f32, pub buff: usize }

/// An explosive: its own cooldown and the one it puts on all of them, how long it takes to throw, its fire damage and
/// what is left of that on average.
#[derive(Clone, Copy, Debug)]
pub struct Bomb { pub cd: i32, pub wait: i32, pub cast: i32, pub min: f32, pub max: f32, pub e: f32 }
const BOMB: u32 = 24;

/// An ability's damage before any hit roll: `base` and its spread, the share of spell damage, and what multiplies it.
/// Whoever is judged with the Crusader takes `sp` times that much more, which `x` does not touch.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spell { pub base: f32, pub var: f32, pub sp: f32, pub x: f32, /// crit on top
    pub crit: f32, pub cost: f32, pub cd: i32 }

#[derive(Clone, Debug)]
pub struct Fighter {
    pub sheet: Sheet, pub env: Env,
    // --- base combat numbers (f32, fractions not percents)
    pub ap: f32, pub sp: f32, /// crit of melee, of the judgements and hammers that count as ranged, and of spells
    pub crit: f32, pub rcrit: f32, pub scrit: f32, pub hit: f32, /// Holy spells, and other spells
    pub shit: f32, pub ohit: f32, pub exp: f32, pub haste: f32, pub chaste: f32, pub arp: f32, pub phys: f32, pub skill: f32,
    pub wmin: f32, pub wmax: f32, pub speed: f32, pub norm: f32, pub armed: bool,
    // --- multipliers
    /// everything Physical and Holy; per stack of Vengeance; Holy damage on Consecrated Ground
    pub dmg: f32, pub vengeance: f32, pub ground: f32,
    /// what the boss takes more from Holy damage: from the own judgement, and from another paladin's
    pub crusader: f32, pub other_crusader: f32, /// all magic, from Curse of the Elements
    pub cursed: f32,
    pub soc_x: f32, pub soc_sp: f32, pub soc_p: f32, pub soc_icd: i32, pub sor: f32, pub sor_sp: f32, pub sor_x: f32, pub sof: Spell,
    pub strike: Spell, /// Divine Precision helps Holy Strike too
    pub strike_hit: f32, pub joc: Spell, pub jor: Spell, pub jof: Spell, pub cons: Spell, pub cons_ticks: i32, pub shock: Spell, pub exo: Spell, pub hammer: Spell, pub hammer_cast: f32, pub hammer_gcd: f32,
    pub c_judge: f32, pub judge_cd: i32, pub swift_cd: i32, pub c_seal: [f32; 5], pub seal_dur: i32, pub c_favor: f32, pub favor_cd: i32,
    pub refund: f32, pub refund_p: f32, pub unsealed: bool, pub echo_dur: i32, pub echo_max: u32, pub veng_dur: i32, pub veng_max: u32, pub crusader_dur: i32,
    pub wild_sky: i32, pub windfury_ap: f32, pub sunder_armor: f32,
    // --- mana
    pub max_mana: f32, pub mana_cast: f32, pub mana_free: f32, pub jow: bool, /// judges Wisdom: the mana comes from then on
    pub own_jow: bool, pub jow_mana: f32,
    pub wf: bool, pub goa: f32, pub sunder: bool, pub armor: f32, pub behind: bool,
    /// the seal at the start, and when Judgement, melee, Consecration and Holy Shock are in reach
    pub first_seal: usize, pub reach: [i32; 4],
    pub execute: f64,
    pub react_lo: i32, pub react_span: u32,
    /// mistakes: the longest delays in microseconds, and chances out of 65536
    pub slips: bool, pub gap: i32, pub late_judge: i32, pub late_seal: i32, pub wrong: u32,
    pub dur: f64, pub var: f64,
    pub potion: Option<(f32, f32)>, pub rune: Option<(f32, f32)>,
    // --- temporary effects
    pub buffs: Vec<BuffDelta>, pub buff_names: Vec<String>, pub procs: Vec<Proc>, pub uses: Vec<Use>, pub bombs: Vec<Bomb>, pub proc_names: Vec<String>,
    pub prog: std::sync::Arc<Program>,
    /// has temporary effects
    pub dynamic: bool,
    /// the rotation reads what swings change
    pub watches_swings: bool,
}

pub const CAT_POT: u32 = 4;
pub const MANA_POTION: u32 = 13444;
pub const DEMONIC_RUNE: u32 = 12662;
pub const DARK_RUNE: u32 = 20520;
const JUJU_FLURRY: u32 = 12450;

struct Mult { str: f64, sta: f64, int: f64, spi: f64, all: f64, /// spell damage from Intellect
    sp: f64 }
struct Flat { raw: St, m: Mult }
struct Final { str: f64, agi: f64, sta: f64, int: f64, spi: f64, ap: f64, crit: f64, aura_crit: f64, hit: f64, exp: f64, haste: f64, arp: f64, phys: f64, mp5: f64, sp: f64, scrit: f64, shit: f64, chaste: f64 }
impl Flat {
    fn finish(&self) -> Final {
        let r = &self.raw;
        let f = |x: f64| (x + 1e-9).floor();
        let m = &self.m;
        let (s, a, st, i, sp) = (f(r.str * m.str * m.all), f(r.agi * m.all), f(r.sta * m.sta * m.all), f(r.int * m.int * m.all), f(r.spi * m.spi * m.all));
        let aura = r.critp + r.crit / 14.0;
        Final { str: s, agi: a, sta: st, int: i, spi: sp, ap: r.ap + 2.0 * s, crit: 0.7 + 0.0506 * a + aura, aura_crit: aura, hit: r.hitp + r.hit / 10.0, exp: r.expp + r.exp / 10.0,
            haste: (1.0 + r.hastep / 100.0) * (1.0 + r.haste / 1000.0), arp: r.arp, phys: r.phys, mp5: r.mp5,
            sp: r.sp + r.holy + i * m.sp, scrit: 3.5 + 0.0167 * i + r.scritp + r.crit / 14.0, shit: r.shitp + r.hit / 10.0, chaste: (1.0 + r.shastep / 100.0) * (1.0 + r.haste / 1000.0) }
    }
}

const SEC: f64 = 1e6;
pub fn us(s: f64) -> i32 { (s * SEC).round() as i32 }

impl Fighter {
    pub fn new(s: &Setup) -> Result<Fighter, String> {
        let d = db();
        if !(1.0..=1000.0).contains(&s.encounter.duration) || !(0.0..=1000.0).contains(&s.encounter.variation) || s.encounter.duration + s.encounter.variation > 1000.0 { return Err("the fight has to last between 1 and 1000 seconds".into()) }
        let t = Talents::parse(&s.talents);
        // the numbers of the game, and what the learned rank of a talent gives
        let k: &'static K = &d.k;
        let rank = |v: &Vec<f64>, n: f64| if n > 0.0 { v.get(n as usize - 1).or(v.last()).copied().unwrap_or(0.0) } else { 0.0 };
        for (i, tr) in crate::search::trees().iter().enumerate() { for (j, x) in tr.t.iter().enumerate() { if t.0[i][j] as u32 > x.m { return Err(format!("{} has {} points, the most is {}", x.n, t.0[i][j], x.m)) } } }
        let ro = race(&s.race);
        let b = &s.buffs;
        let e = &s.encounter;
        let spot = crate::data::Spot { mob: e.mob_type, kin: e.family, areas: e.areas };
        let mob_bit = if e.mob_type == 0 { 0 } else { 1u32 << (e.mob_type - 1) };
        let mut raw = St { str: 105.0 + ro[0], agi: 65.0 + ro[1], sta: 100.0 + ro[2], int: 70.0 + ro[3], spi: 75.0 + ro[4], ap: 160.0, ..Default::default() };
        let is = |r: &str| s.race == r;
        if is("Human") { raw.critp += 1.0; raw.scritp += 1.0 }
        if is("Dwarf") { raw.hitp += 1.0; raw.shitp += 1.0 }
        raw.add(&s.extra);
        let mut fx: Vec<(String, Fx, bool)> = vec![]; // name, effect, from the main hand
        let mut sets: Vec<(&str, u32)> = vec![];
        let mut weapon: Option<&crate::data::Item> = None;
        let mut wflat = 0.0;
        let mut skills: Vec<(&str, f64)> = vec![];
        for (sl, g) in s.gear.iter().enumerate().take(NSLOT) {
            if g.id == 0 { continue }
            let it = d.item(g.id).ok_or_else(|| format!("unknown item {}", g.id))?;
            raw.add(&it.st);
            if g.sfx != 0 { if let Some(x) = it.sfx.iter().find(|x| x.0 == g.sfx) { raw.add(&x.2) } }
            for (m, st) in &it.vs { if *m == e.mob_type && *m != 0 { raw.add(st) } }
            raw.add(&spot.stats(&it.at));
            for (n, v) in &it.skill { skills.push((n, *v)) }
            if let Some(n) = &it.set {
                // two of the same item count once
                if !s.gear[..sl].iter().any(|o| o.id == g.id) { match sets.iter_mut().find(|x| x.0 == n) { Some(x) => x.1 += 1, None => sets.push((n, 1)) } }
            }
            if sl == 14 && it.dps > 0.0 { weapon = Some(it) }
            if sl == 15 && s.gear[14].id != 0 && d.item(s.gear[14].id).is_some_and(|w| w.hand.as_deref() == Some("2h")) { return Err("a two-hander leaves no room for an off hand".into()) }
            for f in it.effects(spot) { if sl == 13 && s.gear[12].id == g.id { continue } if sl == 11 && s.gear[10].id == g.id { continue } fx.push((it.n.clone(), f, sl == 14)) }
            if g.ench != 0 {
                let slot = if sl == 10 || sl == 11 { "finger" } else if sl >= 14 && sl <= 15 { "weapon" } else { SLOTS[sl] };
                if let Some(en) = d.enchant(g.ench, slot) {
                    raw.add(&en.st);
                    if sl == 14 { wflat += en.wd; for f in &en.fx { fx.push((en.n.clone(), f.clone(), true)) } }
                }
            }
        }
        for (n, c) in &sets {
            if let Some(bs) = d.sets.get(*n) { for (need, bo) in bs { if c >= need {
                raw.add(&bo.st);
                for (m, st) in &bo.vsm { if m & mob_bit != 0 { raw.add(st) } }
                raw.add(&spot.stats(&bo.at));
                for f in &bo.fx { fx.push((format!("{n} ({need})"), f.clone(), false)) }
            } } }
        }
        let resist = raw.resist();
        // consumables: of elixirs, scrolls and Jujus the strongest counts per stat, and of each kind of elixir, and of food and drinks, only one is active
        let mut elixir = St::default();
        let (mut potion, mut rune) = (None, None);
        let mut kinds: Vec<&str> = vec![];
        for c in &s.consumes {
            match *c { MANA_POTION => { potion = Some((1350.0, 2250.0)); continue } DEMONIC_RUNE | DARK_RUNE => { rune = Some((900.0, 1500.0)); continue } _ => {} }
            let Some(c) = d.consumable(*c) else { continue };
            if c.id == JUJU_FLURRY { continue }
            for x in &c.fx { fx.push((c.n.clone(), x.clone(), false)) }
            // food and drinks give the same buff, Well Fed: only one of them counts
            let g = match c.ty { 3 if c.fx.is_empty() => "well fed", 2 => "flask", 6 => "stone", _ => c.g.as_str() };
            if !g.is_empty() { if kinds.contains(&g) { continue } kinds.push(g) }
            let mut st = c.stats(e.boss);
            for (m, x) in &c.vs { if *m == e.mob_type && *m != 0 { st.add(x) } }
            match c.ty {
                1 => { // offensive potion
                    let dur = if c.dur > 0.0 { c.dur } else { 20.0 };
                    fx.push((c.n.clone(), Fx::Use { cd: 120.0, cat: CAT_POT, catcd: 120.0, dur, stats: st, stack: None, charges: 0, act: vec![], cast: 0.0 }, false));
                }
                6 => { wflat += c.wd; raw.add(&c.st) }
                _ if matches!(c.ty, 4 | 11) || c.el => {
                    macro_rules! mx { ($($f:ident)*) => { $( elixir.$f = elixir.$f.max(st.$f); )* } }
                    mx!(str agi sta int spi ap hit crit haste exp arp phys mp5 hitp critp expp sp holy shitp scritp);
                }
                _ => raw.add(&st),
            }
        }
        if b.arcane_intellect { elixir.int = elixir.int.max(k.intellect) }
        if b.divine_spirit { elixir.spi = elixir.spi.max(k.spirit) }
        raw.add(&elixir);
        // these come in pairs of which only the stronger counts
        let one = |x: bool, a: f64, y: bool, c: f64| (if x { a } else { 0.0f64 }).max(if y { c } else { 0.0 });
        let all = one(b.mark_of_the_wild, k.motw, b.enchanted_lute, k.lute);
        for x in [&mut raw.str, &mut raw.agi, &mut raw.sta, &mut raw.int, &mut raw.spi] { *x += all }
        raw.str += one(b.strength_totem, k.strength_totem, b.sharpening_wheel, k.wheel);
        raw.ap += one(b.might, k.might, b.lodestone, k.lodestone) + one(b.battle_shout, k.battle_shout, b.furious_howl, k.howl);
        if b.agility_totem { raw.agi += k.agility_totem }
        if b.leader_of_the_pack { raw.critp += k.leader; raw.scritp += k.leader }
        let conviction = rank(&k.conviction, t.r(3));
        raw.critp += conviction; raw.scritp += conviction;
        let precision = rank(&k.precision, t.p(2));
        raw.hitp += precision; raw.shitp += precision;
        let m = Mult { str: 1.0 + rank(&k.divine_strength, t.h(1)), sta: 1.0, int: 1.0 + rank(&k.divine_intellect, t.p(0)), spi: if is("Human") { 1.1 } else { 1.0 }, all: if b.kings { 1.0 + k.kings } else { 1.0 }, sp: rank(&k.champion, t.r(15)) };
        let flat = Flat { raw, m };
        let f = flat.finish();

        let spirit_regen = f.spi.min(50.0) / 4.0 + (f.spi - 50.0).max(0.0) / 8.0;
        let mp5 = f.mp5 + if b.mana_spring { k.mana_spring } else { 0.0 } + if b.blessing_of_wisdom { k.wisdom } else { 0.0 };
        let max_mana = BASE_MANA + f.int.min(20.0) + 15.0 * (f.int - 20.0).max(0.0);

        // the weapon
        let two_handed = weapon.is_some_and(|w| w.hand.as_deref() == Some("2h"));
        let kind = weapon.and_then(|w| w.wt.clone()).unwrap_or_default();
        let kind = if two_handed && kind != "Polearm" { format!("Two-handed {kind}") } else { kind };
        let skill: f64 = skills.iter().filter(|x| x.0 == kind).map(|x| x.1).sum();
        let speed = weapon.map_or(2.0, |w| w.spd);
        let more = wflat + s.extra_dps * speed;
        let (wmin, wmax) = weapon.and_then(|w| w.wd).map_or((1.0, 1.0), |w| (w.0 + more, w.1 + more));

        // aura crit suppression takes up to 1.8% of the crit that is not from Agility
        let supp = |aura: f64| 0.03 + (aura / 100.0).clamp(0.0, 0.018);
        let base_crit = f.crit / 100.0 - supp(f.aura_crit);
        // in game Conviction misses what counts as a ranged attack
        let ranged_crit = (f.crit - conviction) / 100.0 - supp(f.aura_crit - conviction);
        let holy_hit = f.shit + rank(&k.divine_precision, t.h(9));

        // what items change about abilities, by the names of `class::FLAGS`
        let (mut harder, mut sooner, mut cheaper, mut sharper): (Vec<(String, f64)>, Vec<(String, f64)>, Vec<(String, f64)>, Vec<(String, f64)>) = Default::default();
        // Big Game Hunter
        let (mut crusader, mut versus, mut wild_sky) = (0.0, if is("Dwarf") && e.mob_type == BEAST { 1.05 } else { 1.0 }, 0.0);

        let mut buffs: Vec<BuffDelta> = vec![];
        let mut buff_names: Vec<String> = vec![];
        let mut procs: Vec<Proc> = vec![];
        let mut proc_names = vec![];
        let mut uses: Vec<Use> = vec![];
        let mut bombs: Vec<Bomb> = vec![];
        let part = |a: f64, b: f64| ((a - b) / 100.0) as f32;
        let delta = |st: &St, dur: f64, max: u32| -> BuffDelta {
            let mut r2 = flat.raw; r2.add(st);
            let g = Flat { raw: r2, m: Mult { ..flat.m } }.finish();
            BuffDelta { ap: (g.ap - f.ap) as f32, sp: (g.sp - f.sp) as f32, crit: part(g.crit, f.crit), scrit: part(g.scrit, f.scrit), hit: part(g.hit, f.hit), shit: part(g.shit, f.shit), exp: part(g.exp, f.exp), haste: (g.haste / f.haste) as f32, chaste: (g.chaste / f.chaste) as f32, arp: (g.arp - f.arp) as f32, phys: (g.phys - f.phys) as f32, armor: 0.0, dur: us(dur), max }
        };
        let plain = BuffDelta { haste: 1.0, chaste: 1.0, max: 1, ..Default::default() };
        // an item's bleed: rolls to land like a special, and its ticks can crit
        let bleed = (1.0 - (0.08 - f.hit / 100.0).max(0.0) - (0.065 - f.exp / 100.0).max(0.0)) * (1.0 + base_crit);
        let cursed = if b.curse_of_elements { 1.0 + k.elements } else { 1.0 };
        let magic_e = |lo: f64, hi: f64, leech: bool| (cursed * (lo + hi) / 2.0 * (1.0 - (0.17 - f.shit / 100.0).max(0.0)) * (1.0 + if leech { 0.0 } else { 0.5 * f.scrit / 100.0 })) as f32;
        for (name, x, mh) in &fx {
            let acts = |act: &Vec<Act>, buffs: &mut Vec<BuffDelta>, buff_names: &mut Vec<String>| -> Vec<PAct> {
                act.iter().filter_map(|a| Some(match a {
                    Act::Dmg { phys, min, max, apc, leech } => PAct::Dmg { e: magic_e(*min, *max, *leech), min: *min as f32, max: *max as f32, apc: *apc as f32, phys: *phys, leech: *leech },
                    Act::Dot { tick, per, dur, phys } => PAct::Dot { tick: (*tick * if *phys { bleed } else { cursed }) as f32, n: (dur / per).round() as i32, per: us(*per) },
                    Act::Buff { dur, stats, max } => { buffs.push(delta(stats, *dur, *max)); buff_names.push(name.clone()); PAct::Buff(buffs.len() - 1) }
                    Act::Sunder { amt, stacks, dur } => { buffs.push(BuffDelta { armor: *amt as f32, dur: us(*dur), max: *stacks, ..plain }); buff_names.push(name.clone()); PAct::Buff(buffs.len() - 1) }
                    Act::Extra { n } => PAct::Extra(*n), Act::Mana { amt } => PAct::Mana(*amt as f32), Act::Energy { .. } => return None,
                })).collect()
            };
            match x {
                Fx::Proc { mask, ch, ppm, icd, weapon, only, act, .. } => {
                    if *weapon && !*mh || *only != 0 && *only != e.mob_type { continue }
                    // procs per minute are priced on the weapon's own speed, those of spells on a cast of 1.5 s
                    let p = if *ppm > 0.0 { ppm * if mask & 7 == 0 { 1.5 } else { speed } / 60.0 } else { *ch };
                    let a = acts(act, &mut buffs, &mut buff_names);
                    if a.is_empty() { continue }
                    // one effect that swings set off at the weapon's speed and casts at theirs
                    let both = *ppm > 0.0 && mask & CASTS != 0 && mask & 7 != 0;
                    if both { procs.push(Proc { mask: CASTS, p: (ppm * 1.5 / 60.0) as f32, icd: us(*icd), act: a.clone(), src: proc_names.len() }); proc_names.push(name.clone()) }
                    procs.push(Proc { mask: if both { mask & !CASTS } else { *mask }, p: p as f32, icd: us(*icd), act: a, src: proc_names.len() });
                    proc_names.push(name.clone());
                }
                // explosives wait for a moment without anything to press
                Fx::Use { cat: BOMB, cd, catcd, cast, act, .. } => if let Some(Act::Dmg { min, max, .. }) = act.first() { bombs.push(Bomb { cd: us(*cd), wait: us(*catcd), cast: us(*cast), min: *min as f32, max: *max as f32, e: magic_e(*min, *max, false) }) },
                Fx::Use { cd, cat, catcd, dur, stats, stack, act, .. } => {
                    let a = acts(act, &mut buffs, &mut buff_names);
                    let buff = if *dur > 0.0 { buffs.push(delta(stats, *dur, 1)); buff_names.push(name.clone()); Some(buffs.len() - 1) } else { None };
                    let stack = stack.as_ref().map(|k| { buffs.push(delta(&k.stats, *dur, k.max)); buff_names.push(format!("{name} stacks")); UseStack { every: us(k.every), p: (k.ppm * speed / 60.0) as f32, buff: buffs.len() - 1 } });
                    uses.push(Use { cd: us(*cd), cat: *cat, catcd: us(*catcd), buff, act: a, stack, name: name.clone(), from: 0.0 });
                }
                Fx::Finish { health, stats } => { buffs.push(delta(stats, 1000.0, 1)); buff_names.push(name.clone()); uses.push(Use { cd: us(1000.0), cat: 0, catcd: 0, buff: Some(buffs.len() - 1), act: vec![], stack: None, name: name.clone(), from: (1.0 - health / 100.0) as f32 }) }
                Fx::Harder { spells, pct } => for q in spells { harder.push((q.clone(), *pct / 100.0)) },
                Fx::Cooldown { spells, s } => for q in spells { sooner.push((q.clone(), *s)) },
                Fx::Cheaper { spells, pct } => for q in spells { cheaper.push((q.clone(), *pct / 100.0)) },
                Fx::Sharper { spells, pct } => for q in spells { sharper.push((q.clone(), *pct / 100.0)) },
                Fx::Crusader { amt } => crusader += amt,
                Fx::Versus { mob, pct } => if *mob == e.mob_type { versus *= 1.0 + pct / 100.0 },
                Fx::WildSky { s } => if e.mob_type == BEAST { wild_sky = *s },
                _ => {}
            }
        }
        bombs.sort_by_key(|b| -b.cd);
        bombs.truncate(crate::engine::NBOMB);
        if is("Undead") {
            // Touch of the Grave: a share of the own health, on most landed hits after its cooldown
            let health = 1381.0 + 20.0 + 15.0 * ((f.sta + 70.0 * flat.m.all) - 20.0); // with Power Word: Fortitude
            // no debuff on the boss adds to it
            let x = health * k.grave_share / cursed;
            procs.push(Proc { mask: 31, p: k.grave_chance as f32, icd: us(k.grave_icd), act: vec![PAct::Dmg { e: magic_e(x, x, true), min: x as f32, max: x as f32, apc: 0.0, phys: false, leech: true }], src: proc_names.len() });
            proc_names.push("Touch of the Grave".into());
        }
        if s.consumes.contains(&JUJU_FLURRY) { buffs.push(BuffDelta { haste: 1.03, dur: us(20.0), ..plain }); buff_names.push("Juju Flurry".into()); uses.push(Use { cd: us(60.0), cat: 0, catcd: 0, buff: Some(buffs.len() - 1), act: vec![], stack: None, name: "Juju Flurry".into(), from: 0.0 }) }

        let of = |v: &Vec<(String, f64)>, n: &str| v.iter().filter(|x| x.0 == n).map(|x| x.1).collect::<Vec<_>>();
        let times = |n: &str| of(&harder, n).iter().fold(1.0, |a, x| a * (1.0 + x));
        let less = |n: &str| of(&sooner, n).iter().sum::<f64>();
        let price = |n: &str| of(&cheaper, n).iter().fold(1.0, |a, x| a * (1.0 - x));
        let edge = |n: &str| of(&sharper, n).iter().sum::<f64>() as f32;
        let (bene, conduit, seals) = (1.0 - rank(&k.benediction, t.r(1)), 1.0 - rank(&k.conduit, t.h(8)), 1.0 + rank(&k.seals, t.h(4)));
        let spell = |base: f64, var: f64, sp: f64, x: f64, n: &str, cost: f64, cd: f64| Spell { base: base as f32, var: var as f32, sp: sp as f32, x: (x * times(n)) as f32, crit: edge(n), cost: (cost * price(n)) as f32, cd: us(cd - less(n)) };
        let c_seal = [0.0, k.soc_cost, k.sor_cost, k.crusader_cost, k.sof_cost].map(|c| (c * bene * price("seal")) as f32);
        let c_judge = ((BASE_MANA * k.judge_mana).round() * bene) as f32;
        let c_favor = (BASE_MANA * k.favor_mana).round() as f32;
        // Seal of Righteousness: slower weapons hit harder, two-handers most
        let (hand, sor_sp) = if two_handed { (1.2, 0.12) } else { (0.85 - 0.17 * (2.0 - speed).max(0.0), 0.1) };
        let evil = e.mob_type == DEMON || e.mob_type == UNDEAD;
        let strike = Spell { base: k.strike_add as f32, var: k.strike_var as f32, sp: k.strike_sp as f32, x: (k.strike_x * (1.0 + if t.r(10) > 0.0 { k.arbiter } else { 0.0 }) * times("strike")) as f32, crit: edge("strike"), cost: (k.strike_cost * bene) as f32, cd: us(k.strike_cd - less("strike")) };
        let cons = spell(k.cons_tick + k.cons_more, 0.0, k.cons_sp, 1.0, "consecration", k.cons_cost * bene * conduit, k.cons_cd);
        let shock = spell(k.shock_dmg, k.shock_var, k.shock_sp, 1.0, "holy_shock", k.shock_cost * bene, k.shock_cd);
        let exo = spell(k.exo_dmg, k.exo_var, k.exo_sp, 1.0, "exorcism", k.exo_cost * bene * conduit, k.exo_cd * (1.0 - rank(&k.purifying, t.h(5))));
        let hammer = spell(k.hammer_dmg, k.hammer_var, k.hammer_sp, 1.0, "hammer", k.hammer_cost * conduit, k.hammer_cd);
        let hammer_cast = (k.hammer_cast - rank(&k.champion_cast, t.r(15))).max(0.0);
        let judge_cd = us(k.judge_cd - rank(&k.better_judgement, t.r(2)) - less("judgement"));

        let assigned = matches!(s.judge_for.as_str(), "crusader" | "wisdom" | "light");
        let has_command = t.r(7) > 0.0;
        let env = Env {
            judge: c_judge, strike: strike.cost, cons: cons.cost, shock: shock.cost, exo: exo.cost, hammer: hammer.cost, command: c_seal[apl::COMMAND], right: c_seal[apl::RIGHT], crusader: c_seal[apl::ASSIGNED], fury: c_seal[apl::FURY], favor: c_favor,
            has_command, has_shock: t.h(13) > 0.0, has_favor: t.h(6) > 0.0 && t.h(13) > 0.0, has_swift: t.p(9) > 0.0, unsealed: t.r(16) > 0.0, conduit: t.h(8) as f32, champion: t.r(15) as f32, sanctified: t.r(4) as f32, vengeance: t.r(14) as f32, ground: t.h(12) as f32, arbiter: t.r(10) > 0.0,
            evil, two_handed, assigned, speed: speed as f32, judge_cd: judge_cd as f32 * 1e-6, strike_cd: strike.cd as f32 * 1e-6, shock_cd: shock.cd as f32 * 1e-6, hammer_cast: (hammer_cast / f.chaste) as f32, gcd: (1.5 / f.chaste).max(1.0) as f32,
            duration: e.duration as f32, max_mana: max_mana as f32, potion: potion.is_some(), rune: rune.is_some(),
        };
        let prog = apl::compile(&s.apl, &env)?;
        let watches_swings = prog.boxes.iter().any(|(_, r)| [apl::F_SWING, apl::F_AGO, apl::F_ECHO, apl::F_EC, apl::F_ER, apl::F_EF, apl::F_VS, apl::F_VENG, apl::F_JS, apl::F_SS].iter().any(|&x| r.lo[x] > f32::NEG_INFINITY || r.hi[x] < f32::INFINITY));
        // Faerie Fire and Curse of Recklessness take the same 505 armor and do not add up
        let minor = if b.faerie_fire || b.curse_of_recklessness { k.faerie_fire } else { 0.0 };
        let dynamic = !buffs.is_empty() || !procs.is_empty() || !uses.is_empty();
        // seconds until Judgement (10 yards), a swing (5), Consecration (8) and Holy Shock (20) reach the boss
        let run = 7.0 * (1.0 + match t.r(8) as u32 { 0 => 0.0, 1 => 0.08, _ => 0.15 });
        let reach = if s.approach { [us(15.0 / run), us(20.0 / run), us(17.0 / run), us(5.0 / run)] } else { [0; 4] };
        let longest = |ms: f64| us(ms.clamp(0.0, 10_000.0) * 2e-3);
        let dmg = (1.0 + if two_handed { rank(&k.two_handed, t.r(11)) } else { 0.0 }) * versus;
        Ok(Fighter {
            env, sheet: Sheet { resist, str: f.str, agi: f.agi, sta: f.sta, int: f.int, spi: f.spi, ap: f.ap, crit: f.crit, hit: f.hit, exp: f.exp, haste: (f.haste - 1.0) * 100.0, arp: f.arp, phys: f.phys, mana: max_mana, mp5, weapon_min: wmin, weapon_max: wmax, speed, skill, sp: f.sp, scrit: f.scrit, shit: holy_hit, chaste: (f.chaste - 1.0) * 100.0 },
            ap: f.ap as f32, sp: f.sp as f32, crit: base_crit as f32, rcrit: ranged_crit as f32, scrit: (f.scrit / 100.0) as f32, hit: (f.hit / 100.0) as f32, shit: (holy_hit / 100.0) as f32, ohit: (f.shit / 100.0) as f32, exp: (f.exp / 100.0) as f32, haste: f.haste as f32, chaste: f.chaste as f32, arp: f.arp as f32, phys: f.phys as f32, skill: skill as f32,
            wmin: wmin as f32, wmax: wmax as f32, speed: speed as f32, norm: if two_handed { 3.3 } else { 2.4 }, armed: weapon.is_some(),
            dmg: dmg as f32, vengeance: rank(&k.vengeance, t.r(14)) as f32, ground: rank(&k.ground, t.h(12)) as f32,
            crusader: if s.judge_for == "crusader" { (k.crusader + crusader) as f32 } else { 0.0 }, other_crusader: if b.judgement_of_the_crusader { k.crusader as f32 } else { 0.0 },
            cursed: cursed as f32,
            soc_x: (k.soc_x * seals) as f32, soc_sp: k.soc_sp as f32, soc_p: (7.0 * speed / 60.0).min(1.0) as f32, soc_icd: us(k.soc_icd), sor: (k.sor_value * speed * hand) as f32, sor_sp: sor_sp as f32, sor_x: seals as f32, sof: spell(k.sof_dmg, 0.0, k.sof_sp, seals, "", 0.0, 0.0),
            strike, strike_hit: (rank(&k.divine_precision, t.h(9)) / 100.0) as f32, joc: spell(k.joc_dmg / 2.0, k.joc_var, k.joc_sp, seals, "command", 0.0, 0.0), jor: spell(k.jor_dmg, k.jor_var, k.jor_sp, seals, "righteousness", 0.0, 0.0), jof: spell(k.jof_dmg, k.jof_var, k.jof_sp, seals, "fury", 0.0, 0.0),
            cons, cons_ticks: k.cons_dur.round() as i32, shock, exo, hammer, hammer_cast: hammer_cast as f32, hammer_gcd: k.hammer_gcd as f32,
            c_judge, judge_cd, swift_cd: us(k.swift_cd - less("swift")), c_seal, seal_dur: us(k.seal_dur), c_favor, favor_cd: us(k.favor_cd),
            refund: rank(&k.sanctified, t.r(4)) as f32, refund_p: rank(&k.sanctified_chance, t.r(4)) as f32, unsealed: t.r(16) > 0.0, echo_dur: us(k.echo_dur), echo_max: k.echo_max as u32, veng_dur: us(k.vengeance_dur), veng_max: if t.r(14) > 0.0 { k.vengeance_max as u32 } else { 0 }, crusader_dur: us(k.crusader_dur),
            wild_sky: us(wild_sky), windfury_ap: k.windfury_ap as f32, sunder_armor: k.sunder as f32,
            max_mana: max_mana as f32, mana_cast: (mp5 / 5.0 + spirit_regen * rank(&k.reverence, t.h(3))) as f32, mana_free: (mp5 / 5.0 + spirit_regen) as f32, jow: b.judgement_of_wisdom, own_jow: s.judge_for == "wisdom", jow_mana: k.judgement as f32,
            wf: b.windfury_totem, goa: if b.gift_of_arthas { k.arthas as f32 } else { 0.0 }, sunder: b.sunder, armor: (e.armor - minor) as f32, behind: e.behind,
            first_seal: if assigned { apl::ASSIGNED } else if has_command { apl::COMMAND } else { apl::RIGHT }, reach, execute: e.execute.clamp(0.0, 1.0),
            // never quite 0: a player who looks again at the same instant would look forever
            react_lo: us(e.react_min_ms.clamp(10.0, 5000.0) / 1000.0), react_span: us((e.react_max_ms - e.react_min_ms).clamp(10.0, 5000.0) / 1000.0) as u32,
            slips: e.slips != Slips::default(), gap: longest(e.slips.gap_ms), late_judge: longest(e.slips.judge_ms), late_seal: longest(e.slips.seal_ms), wrong: (e.slips.wrong.clamp(0.0, 1.0) * 65536.0) as u32,
            dur: e.duration, var: e.variation, potion, rune, buffs, buff_names, procs, uses, bombs, proc_names, prog, dynamic, watches_swings,
        })
    }
}
