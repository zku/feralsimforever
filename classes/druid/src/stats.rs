//! Turns a character setup into the flat numbers the engine runs on. This follows the wowsims/forever stat order:
//! raw sums, then percent multipliers, then each attribute floored before anything derives from it.
use crate::apl::{self, Env, Program};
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
}
impl Default for Buffs {
    fn default() -> Self {
        Buffs { mark_of_the_wild: true, kings: true, might: true, battle_shout: true, strength_totem: true, agility_totem: true, windfury_totem: true, sharpening_wheel: false, lodestone: false, enchanted_lute: false, furious_howl: false, leader_of_the_pack: false, arcane_intellect: true, divine_spirit: true, mana_spring: true, blessing_of_wisdom: false, sunder: true, faerie_fire: false, curse_of_recklessness: false, gift_of_arthas: true, judgement_of_wisdom: true }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Encounter {
    pub duration: f64, pub variation: f64, pub armor: f64, pub mob_type: u32,
    /// kind of creature within its type, the kinds of place it stands in as bits, and which boss the page took them from
    pub family: u32, pub areas: u32, pub boss: u32,
    pub behind: bool,
    /// another player keeps a bleed on the boss, so Rend and Tear is always on
    pub bleed_active: bool, pub bleed_immune: bool,
    pub react_min_ms: f64, pub react_max_ms: f64,
    pub slips: Slips,
}
/// What the player gets wrong. The times are averages; each time is anything from nothing to twice that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slips {
    /// between the end of a global cooldown and the next button
    pub gap_ms: f64,
    /// Shifting Power is ready and the player has not seen it
    pub shift_ms: f64,
    /// a bleed has run out and the player has not seen it, on top of the reaction time
    pub bleed_ms: f64,
    /// share of bleeds that are put up again in their last 3 seconds
    pub early: f64,
    /// share of attacks where the neighbouring button is pressed: Rake for Shred or Claw, Bite for Rip, and the other way round
    pub wrong: f64,
}
impl Default for Encounter {
    fn default() -> Self { Encounter { duration: 180.0, variation: 5.0, armor: 3731.0, mob_type: 0, family: 0, areas: 0, boss: 0, behind: true, bleed_active: true, bleed_immune: false, react_min_ms: 150.0, react_max_ms: 350.0, slips: Slips::default() } }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub race: String, pub talents: String, pub gear: Vec<Gear>, pub consumes: Vec<u32>, pub buffs: Buffs, pub encounter: Encounter,
    /// rotation source text
    pub apl: String,
    /// open from Prowl (makes the `ravage` action usable once)
    pub prowl: bool,
    pub prepull_clearcasting: bool, pub bite_book: bool,
    /// start with the Manual Crowd Pummeler, use it at once and take the real weapon when its haste ends
    pub pummeler: bool,
    /// stats on top of the gear, for stat weights and what-ifs
    pub extra: St, pub extra_dps: f64,
}
impl Default for Setup {
    fn default() -> Self { Setup { race: "Tauren".into(), talents: crate::presets::TALENTS[0].1.into(), gear: vec![Gear::default(); NSLOT], consumes: vec![], buffs: Buffs::default(), encounter: Encounter::default(), apl: String::new(), prowl: false, prepull_clearcasting: false, bite_book: false, pummeler: false, extra: St::default(), extra_dps: 0.0 } }
}

pub const TREES: [usize; 3] = [16, 20, 16];
#[derive(Clone, Copy, Debug, Default)]
pub struct Talents(pub [[u8; 20]; 3]);
impl Talents {
    pub fn parse(s: &str) -> Talents {
        let mut t = Talents::default();
        for (i, p) in s.split('-').take(3).enumerate() { for (j, c) in p.chars().take(TREES[i]).enumerate() { t.0[i][j] = c.to_digit(10).unwrap_or(0) as u8 } }
        t
    }
    pub fn b(&self, i: usize) -> f64 { self.0[0][i] as f64 }
    pub fn f(&self, i: usize) -> f64 { self.0[1][i] as f64 }
    pub fn r(&self, i: usize) -> f64 { self.0[2][i] as f64 }
}

/// base Str Agi Sta Int Spi with the race's offsets; druids are 65/60/70/100/110
fn race(n: &str) -> ([f64; 5], f64) {
    match n {
        "Night Elf" => ([-3.0, 5.0, -1.0, 0.0, 0.0], 1.0),
        "Tauren" => ([5.0, -5.0, 2.0, -5.0, 2.0], 1.0),
        "Troll" => ([1.0, 2.0, 1.0, -4.0, 1.0], 1.0),
        "High Order Skyborne" => ([-3.0, 4.0, -1.0, 4.0, -3.0], 1.02),
        "Windshaper Skyborne" => ([-4.0, 3.0, 0.0, -1.0, 3.0], 1.02),
        _ => ([0.0; 5], 1.0),
    }
}
pub const RACES: [&str; 4] = ["Night Elf", "Tauren", "High Order Skyborne", "Windshaper Skyborne"];

/// What the character sheet would show in Cat Form, everything permanent included.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Sheet {
    /// arcane, fire, frost, nature, shadow: from items, sets and enchants alone
    pub resist: [f64; 5],
    pub str: f64, pub agi: f64, pub sta: f64, pub int: f64, pub spi: f64, pub ap: f64, pub crit: f64, pub hit: f64, pub exp: f64, pub haste: f64,
    pub arp: f64, pub phys: f64, pub mana: f64, pub mp5: f64, pub weapon_min: f64, pub weapon_max: f64, pub skill: f64,
}

/// A temporary effect in its final units.
#[derive(Clone, Copy, Debug, Default)]
pub struct BuffDelta { pub ap: f32, /// on the paw's own damage
    pub paw: f32, pub crit: f32, pub hit: f32, pub exp: f32, pub haste: f32, pub arp: f32, pub phys: f32, pub armor: f32, pub dur: i32, pub max: u32 }
#[derive(Clone, Copy, Debug)]
pub enum PAct { Dmg { e: f32, min: f32, max: f32, apc: f32, phys: bool }, Dot { tick: f32, n: i32, per: i32 }, Buff(usize), Extra(u32), Mana(f32), Energy(f32) }
#[derive(Clone, Debug)]
pub struct Proc { pub mask: u32, pub p: f32, pub icd: i32, pub act: Vec<PAct>, pub src: usize }
#[derive(Clone, Debug)]
pub struct Use { pub cd: i32, pub cat: u32, pub catcd: i32, pub buff: Option<usize>, pub act: Vec<PAct>, pub stack: Option<UseStack>, pub name: String }
#[derive(Clone, Copy, Debug)]
pub struct UseStack { pub every: i32, pub p: f32, pub buff: usize }

/// An explosive: its own cooldown and the one it puts on all of them, how long it takes to throw, its fire damage and
/// what is left of that on average.
#[derive(Clone, Copy, Debug)]
pub struct Bomb { pub cd: i32, pub wait: i32, pub cast: i32, pub min: f32, pub max: f32, pub e: f32 }
const BOMB: u32 = 24;
pub const PUMMELER: u32 = 9449;
const SUPERIOR_IMPACT: u32 = 1896;

/// The numbers the engines read while a fight runs.
macro_rules! in_fight { ($($n:ident)*) => { #[derive(Clone, Copy, Debug)] pub struct N { $(pub $n: f32,)* } impl N { fn of(k: &K) -> N { N { $($n: k.$n as f32,)* } } } } }
in_fight!(shred_add shred_x claw_add claw_x ravage_add ravage_x rake_hit rake_hit_ap rake_tick rake_tick_ap rip_tick rip_cp rip_ap bite_ap windfury_ap sunder faerie_fire judgement);

#[derive(Clone, Debug)]
pub struct Fighter {
    pub sheet: Sheet, pub env: Env,
    /// the abilities' own numbers
    pub k: N,
    // --- base combat numbers (f32, fractions not percents)
    pub ap: f32, pub crit: f32, pub hit: f32, pub exp: f32, pub haste: f32, pub arp: f32, pub phys: f32, pub skill: f32,
    pub wmin: f32, pub wmax: f32,
    pub hw_min: f32, pub hw_max: f32, pub hw_speed: f32, pub hw_ap: f32,
    // --- multipliers
    pub dmg: f32, pub sf: f32, pub gen: f32, pub rt: f32, pub crit_mult: f32,
    // --- costs in energy/mana
    pub c_shred: f32, pub c_claw: f32, pub c_rake: f32, pub c_rip: f32, pub c_bite: f32, pub c_ravage: f32, pub c_shift: f32, pub c_cat: f32, pub c_inn: f32,
    pub shift_energy: f32, pub shift_cd: i32, pub rip_ticks: i32, pub bf: u32, pub pred_disc: bool, pub furor: f32, pub finisher_refund: f32,
    pub bite_lo: f32, pub bite_hi: f32, pub bite_cp: f32, pub bite_energy: f32,
    pub bounty: bool, pub primal: i32,
    // --- mana
    pub max_mana: f32, pub mana_cast: f32, pub mana_free: f32, pub mp5_energize: f32, pub jow: bool,
    pub wf: bool, pub ff_ext: bool, pub goa: f32, pub sunder: bool,
    pub armor: f32, pub armor_static: f32,
    pub behind: bool, pub bleed_active: bool, pub bleed_immune: bool,
    pub react_lo: i32, pub react_span: u32,
    /// mistakes: the longest delays in microseconds, and chances out of 65536
    pub slips: bool, pub gap: i32, pub late_shift: i32, pub late_bleed: i32, pub early: u32, pub wrong: u32,
    pub dur: f64, pub var: f64,
    pub tea: bool, pub potion: Option<(f32, f32)>, pub rune: Option<(f32, f32)>,
    pub prowl: bool, pub cc_start: bool,
    // --- temporary effects
    pub buffs: Vec<BuffDelta>, pub buff_names: Vec<String>, pub procs: Vec<Proc>, pub uses: Vec<Use>, pub bombs: Vec<Bomb>, pub proc_names: Vec<String>, /// the effect with whose end the real weapon comes back
    pub swap: Option<usize>,
    pub spell_crit: f32,
    pub prog: std::sync::Arc<Program>,
    /// needs the event-driven path (temporary effects, dot extension, conditional bleed bonus)
    pub dynamic: bool,
}

pub const CAT_TEA: u32 = 1153;
pub const CAT_POT: u32 = 4;
pub const TEA: u32 = 7676;
pub const MANA_POTION: u32 = 13444;
pub const DEMONIC_RUNE: u32 = 12662;
pub const DARK_RUNE: u32 = 20520;
const JUJU_FLURRY: u32 = 12450;

struct Mult { str: f64, agi: f64, sta: f64, int: f64, spi: f64 }
struct Flat { raw: St, m: Mult }
struct Final { str: f64, agi: f64, sta: f64, int: f64, spi: f64, ap: f64, crit: f64, aura_crit: f64, hit: f64, exp: f64, haste: f64, arp: f64, phys: f64, mp5: f64, skill: f64 }
impl Flat {
    fn finish(&self) -> Final {
        let r = &self.raw;
        let f = |x: f64| (x + 1e-9).floor();
        let (s, a, st, i, sp) = (f(r.str * self.m.str), f(r.agi * self.m.agi), f(r.sta * self.m.sta), f(r.int * self.m.int), f(r.spi * self.m.spi));
        let aura = r.critp + r.crit / 14.0;
        Final { str: s, agi: a, sta: st, int: i, spi: sp, ap: r.ap + 2.0 * s + a, crit: 0.9 + 0.05 * a + aura, aura_crit: aura, hit: r.hitp + r.hit / 10.0, exp: r.expp + r.exp / 10.0,
            haste: (1.0 + r.hastep / 100.0) * (1.0 + r.haste / 1000.0), arp: r.arp, phys: r.phys, mp5: r.mp5, skill: r.wskill }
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
        let (naturalist, heart_str, heart_int) = (rank(&k.naturalist, t.r(2)), rank(&k.heart_str, t.r(1)), rank(&k.heart_int, t.r(1)));
        for (i, tr) in crate::search::trees().iter().enumerate() { for (j, x) in tr.t.iter().enumerate() { if t.0[i][j] as u32 > x.m { return Err(format!("{} has {} points, the most is {}", x.n, t.0[i][j], x.m)) } } }
        let (ro, race_haste) = race(&s.race);
        let b = &s.buffs;
        let e = &s.encounter;
        let spot = crate::data::Spot { mob: e.mob_type, kin: e.family, areas: e.areas };
        let mob_bit = if e.mob_type == 0 { 0 } else { 1u32 << (e.mob_type - 1) };
        let mut raw = St { str: 65.0 + ro[0], agi: 60.0 + ro[1], sta: 70.0 + ro[2], int: 100.0 + ro[3], spi: 110.0 + ro[4], ap: -20.0, ..Default::default() };
        raw.hastep = (race_haste - 1.0) * 100.0;
        raw.add(&s.extra);
        let mut fx: Vec<(String, Fx, bool)> = vec![]; // name, effect, from the main hand
        let mut sets: Vec<(&str, u32)> = vec![];
        let (mut dps, mut wflat, mut hw) = (None, 0.0, (1.0, 1.0, 2.0));
        let mut two_hand = false;
        for (sl, g) in s.gear.iter().enumerate().take(NSLOT) {
            if g.id == 0 { continue }
            let it = d.item(g.id).ok_or_else(|| format!("unknown item {}", g.id))?;
            raw.add(&it.st);
            if g.sfx != 0 { if let Some(x) = it.sfx.iter().find(|x| x.0 == g.sfx) { raw.add(&x.2) } }
            for (m, st) in &it.vs { if *m == e.mob_type && *m != 0 { raw.add(st) } }
            raw.add(&spot.stats(&it.at));
            if let Some(n) = &it.set {
                // two of the same item count once
                if !s.gear[..sl].iter().any(|o| o.id == g.id) { match sets.iter_mut().find(|x| x.0 == n) { Some(x) => x.1 += 1, None => sets.push((n, 1)) } }
            }
            if sl == 14 { two_hand = it.hand.as_deref() == Some("2h"); if it.dps > 0.0 { dps = Some(it.dps); if let Some(w) = it.wd { hw = (w.0, w.1, it.spd) } } }
            if sl == 15 && two_hand { return Err("a two-hander leaves no room for an off hand".into()) }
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
        let (mut tea, mut potion, mut rune) = (false, None, None);
        let mut kinds: Vec<&str> = vec![];
        for c in &s.consumes {
            match *c { TEA => { tea = true; continue } MANA_POTION => { potion = Some((1350.0, 2250.0)); continue } DEMONIC_RUNE | DARK_RUNE => { rune = Some((900.0, 1500.0)); continue } _ => {} }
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
                    macro_rules! mx { ($($f:ident)*) => { $( elixir.$f = elixir.$f.max(c.st.$f); )* } }
                    mx!(str agi sta int spi ap hit crit haste exp arp phys mp5 hitp critp expp);
                }
                _ => raw.add(&c.st),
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
        // Cat Form, and the talents that need it
        let cat_ap = k.cat_ap + rank(&k.predatory, t.f(10));
        raw.ap += cat_ap;
        raw.critp += rank(&k.sharpened, t.f(9)) + rank(&k.majesty, t.b(4));
        if b.leader_of_the_pack || t.f(14) > 0.0 { raw.critp += k.leader }
        raw.hitp += rank(&k.reach, t.b(5));
        let kings = if b.kings { 1.0 + k.kings } else { 1.0 };
        let m = Mult { str: kings * (1.0 + heart_str), agi: kings, sta: kings, int: kings * (1.0 + heart_int), spi: kings * (1.0 + rank(&k.living_spirit, t.r(12))) };
        let flat = Flat { raw, m };
        let f = flat.finish();

        let spirit_regen = f.spi.min(50.0) / 4.0 + (f.spi - 50.0).max(0.0) / 8.0;
        let energize = if b.mana_spring { k.mana_spring } else { 0.0 };
        let mp5 = f.mp5 + energize + if b.blessing_of_wisdom { k.wisdom } else { 0.0 };
        let max_mana = 1244.0 + f.int.min(20.0) + 15.0 * (f.int - 20.0).max(0.0);
        let refl = rank(&k.reflection, t.r(3));

        // the paw: weapon DPS at 1.0 speed, ±20%, rounded, then flat enchant and stone damage
        let (mut wmin, mut wmax) = (1.0, 1.0);
        if let Some(dps) = dps { let mean = dps + s.extra_dps; wmin = ((mean * 0.8) as f32 as f64).floor().max(1.0) + wflat; wmax = ((mean * 1.2) as f32 as f64).round().max(1.0) + wflat }

        // costs
        let ferocity = rank(&k.ferocity, t.f(0));
        let mut c = [k.shred_cost - rank(&k.shredding, t.f(6)), k.claw_cost - ferocity, k.rake_cost - ferocity, k.rip_cost, k.bite_cost, k.ravage_cost];
        let (mut shift_energy, mut shift_cd, mut rip_ticks, mut bounty, mut primal, mut fref, mut shift_flat, mut ferocity_idol) = (k.shift_energy, k.shift_cd, (k.rip_dur / 2.0).round() as i32, false, 0, 0.0, 0.0, false);
        let base_mana: f64 = 1244.0;
        let shift_pct = 1.0 - rank(&k.shapeshifter, t.r(4));

        // aura crit suppression takes up to 1.8% of the crit that is not from Agility
        let supp = 0.03 + (f.aura_crit / 100.0).clamp(0.0, 0.018);
        let base_crit = f.crit / 100.0 - supp;
        let spell_crit = (1.8 + 0.0167 * f.int + f.aura_crit) / 100.0;

        let mut buffs: Vec<BuffDelta> = vec![];
        let mut buff_names: Vec<String> = vec![];
        let mut procs: Vec<Proc> = vec![];
        let mut proc_names = vec![];
        let mut uses: Vec<Use> = vec![];
        let mut bombs: Vec<Bomb> = vec![];
        let mut swap = None;
        let delta = |st: &St, dur: f64, max: u32| -> BuffDelta {
            let mut r2 = flat.raw; r2.add(st);
            let g = Flat { raw: r2, m: Mult { ..flat.m } }.finish();
            BuffDelta { ap: (g.ap - f.ap) as f32, paw: 0.0, crit: ((g.crit - f.crit) / 100.0) as f32, hit: ((g.hit - f.hit) / 100.0) as f32, exp: ((g.exp - f.exp) / 100.0) as f32, haste: (g.haste / f.haste) as f32, arp: (g.arp - f.arp) as f32, phys: (g.phys - f.phys) as f32, armor: 0.0, dur: us(dur), max }
        };
        // an item's bleed: rolls to land like a special, and its ticks can crit
        let bleed = (1.0 + naturalist) * (1.0 - (0.08 - f.hit / 100.0).max(0.0) - (0.065 - f.exp / 100.0).max(0.0)) * (1.0 + base_crit);
        let magic_e = |lo: f64, hi: f64| ((lo + hi) / 2.0 * (1.0 - (0.17 - f.hit / 100.0).max(0.0)) * (1.0 + 0.5 * spell_crit)) as f32;
        for (name, x, mh) in &fx {
            let acts = |act: &Vec<Act>, buffs: &mut Vec<BuffDelta>, buff_names: &mut Vec<String>| -> Vec<PAct> {
                act.iter().map(|a| match a {
                    Act::Dmg { phys, min, max, apc, leech } => PAct::Dmg { e: if *leech { magic_e(*min, *max) / (1.0 + 0.5 * spell_crit as f32) } else { magic_e(*min, *max) }, min: *min as f32, max: *max as f32, apc: *apc as f32, phys: *phys },
                    Act::Dot { tick, per, dur, phys } => PAct::Dot { tick: (*tick * if *phys { bleed } else { 1.0 }) as f32, n: (dur / per).round() as i32, per: us(*per) },
                    Act::Buff { dur, stats, max } => { buffs.push(delta(stats, *dur, *max)); buff_names.push(name.clone()); PAct::Buff(buffs.len() - 1) }
                    Act::Sunder { amt, stacks, dur } => { buffs.push(BuffDelta { haste: 1.0, armor: *amt as f32, dur: us(*dur), max: *stacks, ..Default::default() }); buff_names.push(name.clone()); PAct::Buff(buffs.len() - 1) }
                    Act::Extra { n } => PAct::Extra(*n), Act::Mana { amt } => PAct::Mana(*amt as f32), Act::Energy { amt } => PAct::Energy(*amt as f32),
                }).collect()
            };
            match x {
                Fx::Proc { mask, ch, ppm, icd, weapon, only, act, .. } => {
                    if *weapon && !*mh || *only != 0 && *only != e.mob_type { continue }
                    let p = if *ppm > 0.0 { ppm / 60.0 } else { *ch };
                    let a = acts(act, &mut buffs, &mut buff_names);
                    procs.push(Proc { mask: *mask, p: p as f32, icd: us(*icd), act: a, src: proc_names.len() });
                    proc_names.push(name.clone());
                }
                // explosives wait for a moment without anything to press
                Fx::Use { cat: BOMB, cd, catcd, cast, act, .. } => if let Some(Act::Dmg { min, max, .. }) = act.first() { bombs.push(Bomb { cd: us(*cd), wait: us(*catcd), cast: us(*cast), min: *min as f32, max: *max as f32, e: magic_e(*min, *max) }) },
                Fx::Use { cd, cat, catcd, dur, stats, stack, act, .. } => {
                    let a = acts(act, &mut buffs, &mut buff_names);
                    let buff = if *dur > 0.0 { buffs.push(delta(stats, *dur, 1)); buff_names.push(name.clone()); Some(buffs.len() - 1) } else { None };
                    let stack = stack.as_ref().map(|k| { buffs.push(delta(&k.stats, *dur, k.max)); buff_names.push(format!("{name} stacks")); UseStack { every: us(k.every), p: (k.ppm / 60.0) as f32, buff: buffs.len() - 1 } });
                    uses.push(Use { cd: us(*cd), cat: *cat, catcd: us(*catcd), buff, act: a, stack, name: name.clone() });
                }
                Fx::Wolfshead { energy } => shift_energy += energy,
                Fx::RipDur { s } => rip_ticks += (s / 2.0) as i32,
                Fx::ShiftCd { s } => shift_cd -= s,
                Fx::ShiftMana { amt } => shift_flat += amt,
                Fx::Cost { spells, amt } => { ferocity_idol = true; for q in spells { match q.as_str() { "claw" => c[1] -= amt, "rake" => c[2] -= amt, "shred" => c[0] -= amt, _ => {} } } }
                Fx::PrimalAttraction { s, demon } => primal = us(if e.mob_type == 2 { *demon } else { *s }),
                Fx::NatureBounty => bounty = true,
                Fx::FinisherRefund { amt } => fref = *amt,
                _ => {}
            }
        }
        bombs.sort_by_key(|b| -b.cd);
        bombs.truncate(crate::engine::NBOMB);
        if s.pummeler && s.gear.get(14).is_some_and(|g| g.id != PUMMELER) && d.item(PUMMELER).is_some() {
            // what the character has less, or more, with it in hand; its haste lasts 30 s
            let mut q = Setup { pummeler: false, ..s.clone() };
            q.gear.resize(NSLOT, Gear::default());
            q.gear[14] = Gear { id: PUMMELER, ench: SUPERIOR_IMPACT, sfx: 0 };
            q.gear[15] = Gear::default();
            let w = Fighter::new(&q)?.sheet;
            let part = |a: f64, b: f64| ((a - b) / 100.0) as f32;
            swap = Some(buffs.len());
            buffs.push(BuffDelta { ap: (w.ap - f.ap) as f32, paw: ((w.weapon_min + w.weapon_max - wmin - wmax) / 2.0) as f32, crit: part(w.crit, f.crit), hit: part(w.hit, f.hit), exp: part(w.exp, f.exp), haste: (1.5 * (1.0 + w.haste / 100.0) / f.haste) as f32, arp: (w.arp - f.arp) as f32, phys: (w.phys - f.phys) as f32, armor: 0.0, dur: us(30.0), max: 1 });
            buff_names.push("Manual Crowd Pummeler".into());
            uses.push(Use { cd: us(1000.0), cat: 0, catcd: 0, buff: swap, act: vec![], stack: None, name: "Manual Crowd Pummeler".into() });
        }
        // racial cooldowns
        if s.race == "Night Elf" { buffs.push(BuffDelta { crit: 0.10, haste: 1.0, dur: us(15.0), max: 1, ..Default::default() }); buff_names.push("Elune's Light".into()); uses.push(Use { cd: us(180.0), cat: 0, catcd: 0, buff: Some(buffs.len() - 1), act: vec![], stack: None, name: "Elune's Light".into() }) }
        if s.race == "Troll" { buffs.push(BuffDelta { haste: 1.1, dur: us(15.0), max: 1, ..Default::default() }); buff_names.push("Berserking".into()); uses.push(Use { cd: us(180.0), cat: 0, catcd: 0, buff: Some(buffs.len() - 1), act: vec![], stack: None, name: "Berserking".into() }) }
        if s.consumes.contains(&JUJU_FLURRY) { buffs.push(BuffDelta { haste: 1.03, dur: us(20.0), max: 1, ..Default::default() }); buff_names.push("Juju Flurry".into()); uses.push(Use { cd: us(60.0), cat: 0, catcd: 0, buff: Some(buffs.len() - 1), act: vec![], stack: None, name: "Juju Flurry".into() }) }

        let c_shift = ((base_mana * k.shift_mana).floor() - shift_flat) * shift_pct;
        let env = Env {
            shred: c[0] as f32, claw: c[1] as f32, rake: c[2] as f32, rip: c[3] as f32, bite: c[4] as f32, ravage: c[5] as f32, shift_mana: c_shift as f32, innervate_mana: (base_mana * k.innervate_mana).floor() as f32, has_shift: t.f(19) > 0.0, behind: e.behind,
            shift_cd: shift_cd as f32, blood_frenzy: t.f(13) as f32, pred_disc: t.f(12) > 0.0, shredding: t.f(6) as f32, duration: e.duration as f32, tea, potion: potion.is_some(), rune: rune.is_some(),
            ff_external: b.faerie_fire || b.curse_of_recklessness, max_mana: max_mana as f32, idol_ferocity: ferocity_idol, ferocity: t.f(0) as f32, bleed_immune: e.bleed_immune,
        };
        let prog = apl::compile(&s.apl, &env)?;
        // Faerie Fire and Curse of Recklessness take the same 505 armor and do not add up; with either there, the cat need not cast its own
        let minor = b.faerie_fire || b.curse_of_recklessness;
        let mut armor_static = 0.0;
        if minor { armor_static += k.faerie_fire }
        let dynamic = !buffs.is_empty() || !procs.is_empty() || !uses.is_empty() || primal != 0 || bounty || (!e.bleed_active && t.f(16) > 0.0);
        let hum = f.ap - cat_ap - f.agi; // attack power outside Cat Form
        let hum_str = (flat.raw.str * kings + 1e-9).floor();
        let longest = |ms: f64| us(ms.clamp(0.0, 10_000.0) * 2e-3);
        let chance = |p: f64| (p.clamp(0.0, 1.0) * 65536.0) as u32;
        let bite = if s.bite_book { (k.bite6_dmg, k.bite6_var, k.bite6_cp as f32, k.bite6_energy) } else { (k.bite5_dmg, k.bite5_var, k.bite5_cp as f32, k.bite5_energy) };
        Ok(Fighter {
            env, sheet: Sheet { resist, str: f.str, agi: f.agi, sta: f.sta, int: f.int, spi: f.spi, ap: f.ap, crit: f.crit, hit: f.hit, exp: f.exp, haste: (f.haste - 1.0) * 100.0, arp: f.arp, phys: f.phys, mana: max_mana, mp5, weapon_min: wmin, weapon_max: wmax, skill: f.skill },
            ap: f.ap as f32, crit: base_crit as f32, hit: (f.hit / 100.0) as f32, exp: (f.exp / 100.0) as f32, haste: f.haste as f32, arp: f.arp as f32, phys: f.phys as f32, skill: f.skill as f32,
            wmin: wmin as f32, wmax: wmax as f32,
            hw_min: (hw.0 + wflat) as f32, hw_max: (hw.1 + wflat) as f32, hw_speed: hw.2 as f32, hw_ap: (hum - 2.0 * f.str + 2.0 * hum_str) as f32,
            k: N::of(k), dmg: (1.0 + naturalist) as f32, sf: (1.0 + rank(&k.savage_fury, t.f(7))) as f32, gen: (1.0 + rank(&k.genesis, t.b(1))) as f32, rt: (1.0 + rank(&k.rend_tear, t.f(16))) as f32, crit_mult: (2.0 + rank(&k.natural_instinct, t.f(15))) as f32,
            c_shred: c[0] as f32, c_claw: c[1] as f32, c_rake: c[2] as f32, c_rip: c[3] as f32, c_bite: c[4] as f32, c_ravage: c[5] as f32, c_shift: c_shift as f32, c_cat: c_shift as f32, c_inn: (base_mana * k.innervate_mana).floor() as f32,
            shift_energy: shift_energy as f32, shift_cd: us(shift_cd), rip_ticks, bf: t.f(13) as u32, pred_disc: t.f(12) > 0.0, furor: rank(&k.furor, t.f(1)) as f32, finisher_refund: fref as f32,
            bite_lo: (bite.0 * (1.0 - bite.1 / 2.0)) as f32, bite_hi: (bite.0 * (1.0 + bite.1 / 2.0)) as f32, bite_cp: bite.2, bite_energy: bite.3 as f32,
            bounty, primal,
            max_mana: max_mana as f32, mana_cast: (mp5 / 5.0 + spirit_regen * refl) as f32, mana_free: (mp5 / 5.0 + spirit_regen) as f32, mp5_energize: (energize / 5.0) as f32, jow: b.judgement_of_wisdom,
            wf: b.windfury_totem, ff_ext: minor, goa: if b.gift_of_arthas { k.arthas as f32 } else { 0.0 }, sunder: b.sunder, armor: e.armor as f32, armor_static: armor_static as f32,
            behind: e.behind, bleed_active: e.bleed_active, bleed_immune: e.bleed_immune,
            // never quite 0: a player who looks again at the same instant would look forever
            react_lo: us(e.react_min_ms.clamp(10.0, 5000.0) / 1000.0), react_span: us((e.react_max_ms - e.react_min_ms).clamp(10.0, 5000.0) / 1000.0) as u32,
            slips: e.slips != Slips::default(), gap: longest(e.slips.gap_ms), late_shift: longest(e.slips.shift_ms), late_bleed: longest(e.slips.bleed_ms), early: chance(e.slips.early), wrong: chance(e.slips.wrong),
            dur: e.duration, var: e.variation,
            tea, potion, rune, prowl: s.prowl, cc_start: s.prepull_clearcasting,
            buffs, buff_names, procs, uses, bombs, swap, proc_names, spell_crit: spell_crit as f32, prog, dynamic,
        })
    }
}
