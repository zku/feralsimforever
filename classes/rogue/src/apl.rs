//! What a rotation of the rogue can read and do. The language itself is in `shared/rules.rs`.
pub use crate::rules::*;
use serde::Serialize;

/// How many rows a block of boxes can have.
pub const ROWS: usize = 48;
// timers: seconds until the event, negative once it is past
pub const F_SLICE: usize = 0;
pub const F_RUPTURE: usize = 1;
pub const F_GARROTE: usize = 2;
pub const F_SLICEDOWN: usize = 3; // the same timers plus a reaction time: when the player notices that it is gone
pub const F_RUPTUREDOWN: usize = 4;
pub const F_GARROTEDOWN: usize = 5;
pub const F_MARK: usize = 6;
pub const F_HEMO: usize = 7;
pub const F_EXPOSE: usize = 8;
pub const F_VENOM: usize = 9;
pub const F_KNIFE: usize = 10;
pub const F_WINDOW: usize = 11; // Ghostly Strike: Ambush and Garrote without Stealth
pub const F_FLURRY: usize = 12;
pub const F_RUSH: usize = 13;
pub const F_RACE: usize = 14;
pub const F_BUFF: usize = 15;
pub const F_SHANK: usize = 16; // from here on cooldowns
pub const F_GHOSTLY: usize = 17;
pub const F_MARKCD: usize = 18;
pub const F_COLD: usize = 19;
pub const F_FLURRYCD: usize = 20;
pub const F_RUSHCD: usize = 21;
pub const F_PREMED: usize = 22;
pub const F_VANISH: usize = 23;
pub const F_PREP: usize = 24;
pub const F_TEA: usize = 25;
pub const F_POT: usize = 26;
pub const F_RACECD: usize = 27;
pub const F_USE: usize = 28;
pub const F_LEFT: usize = 29;
pub const F_TIME: usize = 30; // stored negated, so that it falls like the rest
pub const NT: usize = 31;
pub const F_ENERGY: usize = 31;
pub const NX: usize = 32;
// discrete: compiled away, one program per combination
pub const F_CP: usize = 32;
pub const F_HIDDEN: usize = 33; // Stealth, or Ghostly Strike's window
pub const F_STEALTH: usize = 34;
pub const F_CB: usize = 35; // Cold Blood is on
pub const F_BUILD: usize = 36; // energy usable for a builder's cost: 10 more while Poised, 10% more under Eureka!
pub const F_FINISH: usize = 37; // the same for a finisher, with Boot Knife's discount
pub const F_PLAIN: usize = 38; // and for Shank and Death Mark, which Poised does not cover
pub const F_CUT: usize = 39; // Death Mark: Boot Knife and Eureka! only
pub const NF: usize = 40;
pub const FEATURES: [(&str, usize, f32); 34] = [
    ("energy", F_ENERGY, 1.0), ("cp", F_CP, 1.0), ("slice.remains", F_SLICE, 1.0), ("rupture.remains", F_RUPTURE, 1.0), ("garrote.remains", F_GARROTE, 1.0), ("slice.down", F_SLICEDOWN, -1.0), ("rupture.down", F_RUPTUREDOWN, -1.0), ("garrote.down", F_GARROTEDOWN, -1.0),
    ("mark.remains", F_MARK, 1.0), ("hemorrhage.remains", F_HEMO, 1.0), ("expose.remains", F_EXPOSE, 1.0), ("venom.remains", F_VENOM, 1.0), ("boot_knife.remains", F_KNIFE, 1.0), ("ghostly.window", F_WINDOW, 1.0), ("flurry.remains", F_FLURRY, 1.0), ("rush.remains", F_RUSH, 1.0), ("racial.remains", F_RACE, 1.0), ("buff.remains", F_BUFF, 1.0),
    ("shank.cd", F_SHANK, 1.0), ("ghostly.cd", F_GHOSTLY, 1.0), ("mark.cd", F_MARKCD, 1.0), ("cold_blood.cd", F_COLD, 1.0), ("flurry.cd", F_FLURRYCD, 1.0), ("rush.cd", F_RUSHCD, 1.0), ("premeditation.cd", F_PREMED, 1.0), ("vanish.cd", F_VANISH, 1.0), ("preparation.cd", F_PREP, 1.0), ("tea.cd", F_TEA, 1.0), ("potion.cd", F_POT, 1.0), ("racial.cd", F_RACECD, 1.0),
    ("time", F_TIME, -1.0), ("fight.left", F_LEFT, 1.0), ("stealth", F_STEALTH, 1.0), ("cold_blood", F_CB, 1.0),
];

/// Names for the comparisons nearly every rotation makes.
pub const SHORT: [(&str, &str); 3] = [("slice.missing", "(slice.down >= 0)"), ("rupture.missing", "(rupture.down >= 0)"), ("garrote.missing", "(garrote.down >= 0)")];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub enum Action { Pool, Sinister, Backstab, Hemorrhage, Mutilate, Ghostly, Shank, Ambush, Garrote, Eviscerate, Rupture, Slice, Expose, Mark, Cold, Flurry, Rush, Premeditation, Vanish, Preparation, Items, Racial, Potion, Tea }
pub const NACT: usize = 24;
pub const ALL: [Action; NACT] = { use Action::*; [Pool, Sinister, Backstab, Hemorrhage, Mutilate, Ghostly, Shank, Ambush, Garrote, Eviscerate, Rupture, Slice, Expose, Mark, Cold, Flurry, Rush, Premeditation, Vanish, Preparation, Items, Racial, Potion, Tea] };

impl Action {
    pub fn parse(s: &str) -> Option<Action> {
        use Action::*;
        Some(match s {
            "pool" | "wait" => Pool, "sinister_strike" | "sinister" => Sinister, "backstab" => Backstab, "hemorrhage" | "hemo" => Hemorrhage, "mutilate" => Mutilate, "ghostly_strike" | "ghostly" => Ghostly, "shank" => Shank, "ambush" => Ambush, "garrote" => Garrote,
            "eviscerate" => Eviscerate, "rupture" => Rupture, "slice_and_dice" | "slice" => Slice, "expose_armor" | "expose" => Expose, "death_mark" | "mark" => Mark, "cold_blood" | "cold" => Cold, "blade_flurry" | "flurry" => Flurry, "adrenaline_rush" | "rush" => Rush,
            "premeditation" => Premeditation, "vanish" => Vanish, "preparation" => Preparation, "items" => Items, "racial" => Racial, "potion" => Potion, "tea" | "thistle_tea" => Tea, _ => return None,
        })
    }
}

/// Costs and talent facts a condition can read as constants; also the implicit requirements of each action.
#[derive(Clone, Copy, Debug, Default)]
pub struct Env {
    /// energy and full cooldown (seconds) of every action, and whether this character can do it at all
    pub cost: [f32; NACT], pub cd: [f32; NACT], pub can: [bool; NACT],
    pub max_energy: f32, pub poised: f32, pub knife: f32, pub rush: bool, pub gnome: bool,
    pub tal: [[u8; 20]; 3], pub duration: f32, pub behind: bool, pub bleed_immune: bool, pub sundered: bool, pub dagger: bool, pub poisoned: bool,
}
const TALENTS: &[(&str, usize, usize)] = &[("talent.improved_slice_and_dice", 0, 5), ("talent.ruthlessness", 0, 3), ("talent.relentless_strikes", 0, 12), ("talent.blood_splatter", 0, 7), ("talent.cold_blood", 0, 10), ("talent.venom", 0, 13), ("talent.seal_fate", 0, 15), ("talent.mutilate", 0, 16),
    ("talent.flawless_execution", 1, 11), ("talent.blade_flurry", 1, 15), ("talent.flash_of_steel", 1, 17), ("talent.adrenaline_rush", 1, 18),
    ("talent.improved_ambush", 2, 5), ("talent.premeditation", 2, 8), ("talent.serrated_blades", 2, 9), ("talent.ghostly_strike", 2, 11), ("talent.preparation", 2, 14), ("talent.hemorrhage", 2, 15), ("talent.boot_knife", 2, 16), ("talent.death_mark", 2, 17)];
const COSTS: &[(&str, Action)] = &[("cost.sinister_strike", Action::Sinister), ("cost.backstab", Action::Backstab), ("cost.hemorrhage", Action::Hemorrhage), ("cost.mutilate", Action::Mutilate), ("cost.ghostly_strike", Action::Ghostly), ("cost.ambush", Action::Ambush), ("cost.garrote", Action::Garrote),
    ("cost.eviscerate", Action::Eviscerate), ("cost.rupture", Action::Rupture), ("cost.slice_and_dice", Action::Slice), ("cost.death_mark", Action::Mark), ("cost.blade_flurry", Action::Flurry)];
const MORE: &[&str] = &["fight.length", "fight", "energy.max", "shank.full_cd", "behind", "bleed_immune", "sundered", "dagger", "deadly_poison", "true", "false"];
/// Everything in `Env`, as bits.
pub type EnvKey = [u32; 64];
impl Env {
    /// All that a compiled rotation depends on.
    pub fn key(&self, src: &str) -> EnvKey {
        let mut k = [0u32; 64];
        for i in 0..NACT { k[i] = self.cost[i].to_bits(); k[NACT + 5] |= (self.can[i] as u32) << i }
        let mut put = |i: usize, v: u32| k[30 + i] = v;
        put(0, self.max_energy.to_bits()); put(1, self.poised.to_bits()); put(2, self.knife.to_bits());
        put(3, [self.rush, self.gnome, self.behind, self.bleed_immune, self.sundered, self.dagger, self.poisoned].iter().enumerate().map(|(i, x)| (*x as u32) << i).sum());
        put(4, if src.contains("fight") { self.duration.to_bits() } else { 0 }); put(5, self.cd[Action::Shank as usize].to_bits());
        // talents only as far as the text asks for them
        if src.contains("talent.") { for (i, (n, t, x)) in TALENTS.iter().enumerate() { if src.contains(n) { put(6 + i, self.tal[*t][*x] as u32) } } }
        k
    }
    /// Every constant with its value here, for the plain wording on the page.
    pub fn constants(&self) -> Vec<(&'static str, f32)> { COSTS.iter().map(|x| x.0).chain(TALENTS.iter().map(|x| x.0)).chain(MORE.iter().copied()).map(|n| (n, self.constant(n).unwrap())).collect() }
    pub fn constant(&self, n: &str) -> Option<f32> {
        let b = |x: bool| if x { 1.0 } else { 0.0 };
        if let Some(x) = TALENTS.iter().find(|x| x.0 == n) { return Some(self.tal[x.1][x.2] as f32) }
        if let Some(x) = COSTS.iter().find(|x| x.0 == n) { return Some(self.cost[x.1 as usize]) }
        Some(match n {
            "fight" | "fight.length" => self.duration, "energy.max" => self.max_energy, "shank.full_cd" => self.cd[Action::Shank as usize],
            "behind" => b(self.behind), "bleed_immune" => b(self.bleed_immune), "sundered" => b(self.sundered), "dagger" => b(self.dagger), "deadly_poison" => b(self.poisoned), "true" => 1.0, "false" => 0.0,
            _ => return None,
        })
    }
}

/// combo points 0..=5, Stealth, Ghostly Strike's window, Poised, Boot Knife, Cold Blood, Eureka!
pub const STATES: usize = 6 * 64;
#[inline(always)]
pub fn state(cp: u32, stealth: bool, window: bool, poised: bool, knife: bool, cold: bool, eureka: bool) -> usize { cp as usize + 6 * (stealth as usize | (window as usize) << 1 | (poised as usize) << 2 | (knife as usize) << 3 | (cold as usize) << 4 | (eureka as usize) << 5) }

/// The spell queue window: a spell this close to coming off cooldown can already be pressed, and waits.
pub const QUEUE: f32 = 0.4;
/// What an action needs whatever the line says.
pub fn implicit(a: Action, e: &Env) -> Option<Range> {
    if !e.can[a as usize] { return None }
    let mut r = Range::any();
    let c = e.cost[a as usize];
    match a {
        Action::Pool => {}
        Action::Sinister | Action::Backstab | Action::Hemorrhage | Action::Mutilate => r.lo[F_BUILD] = c,
        Action::Ghostly => { r.lo[F_BUILD] = c; r.hi[F_GHOSTLY] = QUEUE }
        Action::Shank => { r.lo[F_PLAIN] = c; r.hi[F_SHANK] = QUEUE }
        Action::Ambush => { r.lo[F_BUILD] = c; r.lo[F_HIDDEN] = 1.0 }
        Action::Garrote => { r.lo[F_BUILD] = c; r.lo[F_HIDDEN] = 1.0 }
        Action::Eviscerate => { r.lo[F_FINISH] = c; r.lo[F_CP] = 1.0 }
        Action::Rupture | Action::Slice => { r.lo[F_FINISH] = c; r.lo[F_CP] = 1.0 }
        Action::Expose => { r.lo[F_FINISH] = c; r.lo[F_CP] = 1.0 }
        Action::Mark => { r.lo[F_CUT] = c; r.lo[F_CP] = 1.0; r.hi[F_MARKCD] = QUEUE }
        Action::Cold => r.hi[F_COLD] = 0.0,
        Action::Flurry => { r.lo[F_BUILD] = c; r.hi[F_FLURRYCD] = 0.0 }
        Action::Rush => r.hi[F_RUSHCD] = 0.0,
        Action::Premeditation => r.hi[F_PREMED] = 0.0,
        Action::Vanish => { r.hi[F_VANISH] = 0.0; r.hi[F_STEALTH] = 0.0 }
        Action::Preparation => r.hi[F_PREP] = 0.0,
        Action::Items => r.hi[F_USE] = 0.0,
        Action::Racial => r.hi[F_RACECD] = 0.0,
        Action::Potion => r.hi[F_POT] = 0.0,
        Action::Tea => { r.hi[F_TEA] = 0.0; r.hi[F_ENERGY] = e.max_energy - 0.01 }
    }
    Some(r)
}
/// Actions this character can never press, whatever a line says.
pub fn idle(e: &Env) -> Vec<Action> { ALL.into_iter().filter(|a| implicit(*a, e).is_none()).collect() }

/// Features that count in whole steps from 1, and up to what.
pub fn counted(f: usize) -> Option<f64> { (f == F_CP).then_some(5.0) }
/// Can `= 0` be said of this feature when it means a timer that has run out?
pub fn counts_down(f: usize) -> bool { f < NT && !matches!(f, F_SLICEDOWN | F_RUPTUREDOWN | F_GARROTEDOWN | F_TIME) }
/// The step that turns `>=` into `>`: big enough to survive EPS, too small to matter in play.
pub fn step(f: usize) -> f32 { match f { F_ENERGY | F_BUILD | F_FINISH | F_PLAIN | F_CUT | F_CP => 1e-3, _ => 5e-5 } }
/// Seconds per unit of a feature, on its way up and down: timers fall 1 per second, energy rises 10, or 20 under Adrenaline Rush.
pub fn rates(f: usize, e: &Env) -> (f32, f32) { if f < NT { (1024.0, 1.0) } else { (if e.rush { 0.05 } else { 0.1 }, 1024.0) } }
/// Rogues have no mana.
pub fn top(_: &[(Action, Range)]) -> f32 { 0.0 }
/// Eureka! makes these a tenth cheaper, and all but Death Mark a tenth stronger.
pub fn cheaper(a: Action) -> bool { use Action::*; matches!(a, Sinister | Backstab | Ambush | Hemorrhage | Ghostly | Mutilate | Eviscerate | Mark) }
/// Settles the discrete features of a box for one state. False: the line can never apply in it.
pub fn settle(a: Action, r: &mut Range, st: usize, e: &Env) -> bool {
    let (cp, b) = ((st % 6) as f32, st / 6);
    let on = |k: usize| b >> k & 1 == 1;
    let (stealth, window, poised, knife, cold, eureka) = (on(0), on(1), on(2), on(3), on(4), on(5));
    let holds = |f: usize, x: f32| r.lo[f] <= x && x <= r.hi[f];
    let n = |x: bool| x as u32 as f32;
    if !holds(F_CP, cp) || !holds(F_HIDDEN, n(stealth || window)) || !holds(F_STEALTH, n(stealth)) || !holds(F_CB, n(cold)) { return false }
    let mut need = r.lo[F_ENERGY];
    let (p, k, x) = (if poised { e.poised } else { 0.0 }, if knife { e.knife } else { 0.0 }, if eureka && cheaper(a) { 0.9 } else { 1.0 });
    for (f, less) in [(F_BUILD, p), (F_FINISH, p + k), (F_PLAIN, 0.0), (F_CUT, k)] { need = need.max((r.lo[f] - less) * x) }
    for f in [F_CP, F_HIDDEN, F_STEALTH, F_CB, F_BUILD, F_FINISH, F_PLAIN, F_CUT] { r.lo[f] = -INF; r.hi[f] = INF }
    r.lo[F_ENERGY] = if need <= 0.0 { -INF } else { need };
    if r.hi[F_ENERGY] >= e.max_energy { r.hi[F_ENERGY] = INF }
    r.lo[F_ENERGY] <= r.hi[F_ENERGY] && r.lo[F_ENERGY] <= e.max_energy
}
