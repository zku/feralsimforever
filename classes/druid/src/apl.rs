//! What a rotation of the cat can read and do. The language itself is in `rules.rs`.
pub use crate::rules::*;
use serde::Serialize;

pub const NF: usize = 20;
/// How many rows a block of boxes can have.
pub const ROWS: usize = 32;
// timers: seconds until the event, negative once it is past
pub const F_RIP: usize = 0;
pub const F_RAKE: usize = 1;
pub const F_RIPDOWN: usize = 2; // the same timers plus a reaction time: when the player notices the bleed is gone
pub const F_RAKEDOWN: usize = 3;
pub const F_SHIFT: usize = 4;
pub const F_LEFT: usize = 5;
pub const F_FF: usize = 6;
pub const F_FFCD: usize = 7;
pub const F_INN: usize = 8;
pub const F_BUFF: usize = 9;
pub const F_TEA: usize = 10;
pub const F_POT: usize = 11;
pub const F_RUNE: usize = 12;
pub const F_TIME: usize = 13; // stored negated, so that it falls like the rest
pub const NT: usize = 14;
pub const F_ENERGY: usize = 14;
pub const F_MANA: usize = 15;
// discrete: compiled away, one program per combination
pub const F_CP: usize = 16;
pub const F_CC: usize = 17;
pub const F_STEALTH: usize = 18;
pub const F_EPAY: usize = 19; // energy usable for a cost: free under Clearcasting, +10 while Poised
pub const NX: usize = 16;
pub const FEATURES: [(&str, usize, f32); 20] = [
    ("energy", F_ENERGY, 1.0), ("cp", F_CP, 1.0), ("rip.remains", F_RIP, 1.0), ("rake.remains", F_RAKE, 1.0), ("rip.down", F_RIPDOWN, -1.0),
    ("rake.down", F_RAKEDOWN, -1.0), ("clearcasting", F_CC, 1.0), ("shift.cd", F_SHIFT, 1.0), ("time", F_TIME, -1.0), ("fight.left", F_LEFT, 1.0), ("left", F_LEFT, 1.0),
    ("mana", F_MANA, 1.0), ("ff.remains", F_FF, 1.0), ("innervate.cd", F_INN, 1.0), ("stealth", F_STEALTH, 1.0), ("buff.remains", F_BUFF, 1.0),
    ("tea.cd", F_TEA, 1.0), ("potion.cd", F_POT, 1.0), ("rune.cd", F_RUNE, 1.0), ("ff.cd", F_FFCD, 1.0),
];

/// Names for the comparisons nearly every rotation makes.
pub const SHORT: [(&str, &str); 4] = [("rip.missing", "(rip.down >= 0)"), ("rake.missing", "(rake.down >= 0)"), ("ff.missing", "(ff.remains <= 0)"), ("mana.missing", "(mana.max - mana)")];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub enum Action { Pool, Shred, Claw, Rake, Rip, Bite, Shift, Ff, Ravage, Innervate, Tea, Potion, Rune }
impl Action {
    pub fn parse(s: &str) -> Option<Action> {
        use Action::*;
        Some(match s {
            "pool" | "wait" => Pool, "shred" => Shred, "claw" => Claw, "rake" => Rake, "rip" => Rip,
            "bite" | "ferocious_bite" => Bite, "shift" | "shifting_power" => Shift, "ff" | "faerie_fire" => Ff,
            "ravage" => Ravage, "innervate" => Innervate, "tea" | "thistle_tea" => Tea, "potion" | "mana_potion" => Potion,
            "rune" => Rune, _ => return None,
        })
    }
}

/// The spell queue window: a spell this close to coming off cooldown can already be pressed, and waits.
const QUEUE: f32 = 0.4;

/// Everything in `Env`, as bits.
pub type EnvKey = [u32; 24];
/// Costs and talent facts a condition can read as constants; also the implicit requirements of each action.
#[derive(Clone, Copy, Debug, Default)]
pub struct Env {
    pub shred: f32, pub claw: f32, pub rake: f32, pub rip: f32, pub bite: f32, pub ravage: f32, pub shift_mana: f32,
    pub innervate_mana: f32, pub has_shift: bool, pub behind: bool, pub shift_cd: f32, pub blood_frenzy: f32,
    pub pred_disc: bool, pub shredding: f32, pub duration: f32, pub tea: bool, pub potion: bool, pub rune: bool,
    pub ff_external: bool, pub max_mana: f32, pub idol_ferocity: bool, pub ferocity: f32, pub bleed_immune: bool,
}
impl Env {
    /// All that a compiled rotation depends on.
    pub fn key(&self, src: &str) -> EnvKey {
        let mana_max = src.contains("mana.max") || src.contains("mana.missing");
        let b = |x: bool| x as u32;
        let f = |x: f32| x.to_bits();
        [f(self.shred), f(self.claw), f(self.rake), f(self.rip), f(self.bite), f(self.ravage), f(self.shift_mana), f(self.innervate_mana), b(self.has_shift), b(self.behind), f(self.shift_cd), f(self.blood_frenzy), b(self.pred_disc),
            f(self.shredding), f(self.duration), b(self.tea), b(self.potion), b(self.rune), b(self.ff_external), if mana_max { f(self.max_mana) } else { 0 }, b(self.idol_ferocity), f(self.ferocity), b(self.bleed_immune), 0]
    }
    /// Every constant with its value here, for the plain wording on the page.
    pub fn constants(&self) -> Vec<(&'static str, f32)> {
        ["cost.shred", "cost.claw", "cost.rake", "cost.rip", "cost.bite", "cost.shift", "talent.shifting_power", "talent.blood_frenzy", "talent.predatory_discipline", "talent.shredding_attacks", "talent.ferocity", "behind", "bleed_immune",
            "shift.full_cd", "fight.length", "fight", "mana.max", "idol_of_ferocity", "true", "false"].iter().map(|n| (*n, self.constant(n).unwrap())).collect()
    }
    pub fn constant(&self, n: &str) -> Option<f32> {
        let b = |x: bool| if x { 1.0 } else { 0.0 };
        Some(match n {
            "cost.shred" => self.shred, "cost.claw" => self.claw, "cost.rake" => self.rake, "cost.rip" => self.rip,
            "cost.bite" => self.bite, "cost.shift" => self.shift_mana, "talent.shifting_power" => b(self.has_shift),
            "talent.blood_frenzy" => self.blood_frenzy, "talent.predatory_discipline" => b(self.pred_disc),
            "talent.shredding_attacks" => self.shredding, "talent.ferocity" => self.ferocity, "behind" => b(self.behind), "bleed_immune" => b(self.bleed_immune),
            "shift.full_cd" => self.shift_cd, "fight" | "fight.length" => self.duration, "mana.max" => self.max_mana,
            "idol_of_ferocity" => b(self.idol_ferocity), "true" => 1.0, "false" => 0.0,
            _ => return None,
        })
    }
}

/// combo points 0..=5, Clearcasting, Poised, Prowl
pub const STATES: usize = 48;
#[inline(always)]
pub fn state(cp: u32, cc: bool, poised: bool, stealth: bool) -> usize { cp as usize + 6 * (cc as usize + 2 * (poised as usize + 2 * stealth as usize)) }
/// What an action needs whatever the line says.
pub fn implicit(a: Action, e: &Env) -> Option<Range> {
    let mut r = Range::any();
    match a {
        Action::Pool => {}
        Action::Shred => { if !e.behind { return None } r.lo[F_EPAY] = e.shred }
        Action::Claw => r.lo[F_EPAY] = e.claw,
        Action::Rake => { if e.bleed_immune { return None } r.lo[F_EPAY] = e.rake }
        Action::Rip => { if e.bleed_immune { return None } r.lo[F_EPAY] = e.rip; r.lo[F_CP] = 1.0 }
        Action::Bite => { r.lo[F_EPAY] = e.bite; r.lo[F_CP] = 1.0 }
        Action::Ravage => { if !e.behind { return None } r.lo[F_EPAY] = e.ravage; r.lo[F_STEALTH] = 1.0 }
        Action::Shift => { if !e.has_shift { return None } r.hi[F_SHIFT] = QUEUE; r.hi[F_ENERGY] = 99.99; r.lo[F_MANA] = e.shift_mana }
        Action::Ff => { if e.ff_external { return None } r.hi[F_FFCD] = QUEUE }
        Action::Innervate => { r.hi[F_INN] = 0.0; r.lo[F_MANA] = e.innervate_mana }
        Action::Tea => { if !e.tea { return None } r.hi[F_TEA] = 0.0; r.hi[F_ENERGY] = 99.99 }
        Action::Potion => { if !e.potion { return None } r.hi[F_POT] = 0.0 }
        Action::Rune => { if !e.rune { return None } r.hi[F_RUNE] = 0.0 }
    }
    Some(r)
}

/// Actions this character can never press, whatever a line says.
pub fn idle(e: &Env) -> Vec<Action> {
    use Action::*;
    [Shred, Rake, Rip, Ravage, Shift, Ff, Tea, Potion, Rune].into_iter().filter(|a| implicit(*a, e).is_none()).collect()
}
/// Features that count in whole steps from 1, and up to what.
pub fn counted(f: usize) -> Option<f64> { (f == F_CP).then_some(5.0) }
/// Can `= 0` be said of this feature when it means a timer that has run out?
pub fn counts_down(f: usize) -> bool { f < NT && f != F_RIPDOWN && f != F_RAKEDOWN && f != F_TIME }
/// The step that turns `>=` into `>`: big enough to survive EPS, too small to matter in play.
pub fn step(f: usize) -> f32 { match f { F_MANA => 0.01, F_ENERGY | F_EPAY | F_CP => 1e-3, _ => 5e-5 } }
/// Seconds per unit of a feature, on its way up and down: timers fall 1 per second, energy rises 10, mana at most 256.
pub fn rates(f: usize, _: &Env) -> (f32, f32) { if f < NT { (1024.0, 1.0) } else if f == F_ENERGY { (0.1, 1024.0) } else { (1.0 / 256.0, 1024.0) } }
/// The highest value of mana that any line compares against.
pub fn top(boxes: &[(Action, Range)]) -> f32 { let mut m = 0f32; for (_, r) in boxes { for v in [r.lo[F_MANA], r.hi[F_MANA]] { if v.is_finite() { m = m.max(v + 1.0) } } } m }
/// Settles the discrete features of a box for one state. False: the line can never apply in it.
pub fn settle(_: Action, r: &mut Range, st: usize, _: &Env) -> bool {
    let (cp, cc, poised, stealth) = ((st % 6) as f32, (st / 6) & 1 == 1, (st / 12) & 1 == 1, (st / 24) & 1 == 1);
    let holds = |f: usize, x: f32| r.lo[f] <= x && x <= r.hi[f];
    if !holds(F_CP, cp) || !holds(F_CC, cc as u32 as f32) || !holds(F_STEALTH, stealth as u32 as f32) { return false }
    for f in [F_CP, F_CC, F_STEALTH] { r.lo[f] = -INF; r.hi[f] = INF }
    if !cc { r.lo[F_ENERGY] = r.lo[F_ENERGY].max(r.lo[F_EPAY] - if poised { 10.0 } else { 0.0 }) }
    r.lo[F_EPAY] = -INF;
    // energy never leaves 0..=100
    if r.lo[F_ENERGY] <= 0.0 { r.lo[F_ENERGY] = -INF }
    if r.hi[F_ENERGY] >= 100.0 { r.hi[F_ENERGY] = INF }
    r.lo[F_ENERGY] <= r.hi[F_ENERGY] && r.lo[F_ENERGY] <= 100.0
}
