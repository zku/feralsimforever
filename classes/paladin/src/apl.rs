//! What a rotation of the paladin can read and do. The language itself is in `rules.rs`.
pub use crate::rules::*;
use serde::Serialize;

/// How many rows a block of boxes can have.
pub const ROWS: usize = 56;
// timers: seconds until the event, negative once it is past
pub const F_JUDGE: usize = 0;
pub const F_STRIKE: usize = 1;
pub const F_CONS: usize = 2;
pub const F_SHOCK: usize = 3;
pub const F_EXO: usize = 4;
pub const F_HAMMER: usize = 5;
pub const F_SEAL: usize = 6;
pub const F_CRUSADER: usize = 7;
pub const F_ECHO: usize = 8;
pub const F_SWING: usize = 9;
pub const F_VENG: usize = 10;
pub const F_FAVOR: usize = 11;
pub const F_SWIFT: usize = 12;
pub const F_LEFT: usize = 13;
pub const F_EXEC: usize = 14; // until the boss has 20% of its health left
pub const F_BUFF: usize = 15;
pub const F_POT: usize = 16;
pub const F_RUNE: usize = 17;
pub const F_TIME: usize = 18; // stored negated, so that it falls like the rest
pub const F_AGO: usize = 19; // since the last swing, negated too
pub const F_GCD: usize = 20;
pub const NT: usize = 21;
pub const F_MANA: usize = 21;
// what the swings do: these change on their own, but nobody can say when
pub const F_EC: usize = 22; // stored copies of Command, Righteousness and Fury
pub const F_ER: usize = 23;
pub const F_EF: usize = 24;
pub const F_VS: usize = 25; // Vengeance
pub const F_JS: usize = 26; // how long after the next swing Judgement is ready, and the seal runs out: these stand still between swings
pub const F_SS: usize = 27;
pub const NX: usize = 32;
// discrete: compiled away, one program per combination
pub const F_SC: usize = 32; // the seal: Command, Righteousness, the one for the assigned judgement, Fury, any
pub const F_SR: usize = 33;
pub const F_SA: usize = 34;
pub const F_SF: usize = 35;
pub const F_ANY: usize = 36;
pub const F_UP: usize = 37; // Divine Favor waits for a Holy Shock
pub const NF: usize = 38;
pub const FEATURES: [(&str, usize, f32); 38] = [
    ("judge.cd", F_JUDGE, 1.0), ("strike.cd", F_STRIKE, 1.0), ("consecration.cd", F_CONS, 1.0), ("shock.cd", F_SHOCK, 1.0), ("exorcism.cd", F_EXO, 1.0), ("hammer.cd", F_HAMMER, 1.0),
    ("seal.remains", F_SEAL, 1.0), ("crusader.remains", F_CRUSADER, 1.0), ("echo.remains", F_ECHO, 1.0), ("swing.in", F_SWING, 1.0), ("swing.ago", F_AGO, -1.0), ("vengeance.remains", F_VENG, 1.0),
    ("favor.cd", F_FAVOR, 1.0), ("swift.cd", F_SWIFT, 1.0), ("fight.left", F_LEFT, 1.0), ("left", F_LEFT, 1.0), ("execute.in", F_EXEC, 1.0), ("buff.remains", F_BUFF, 1.0), ("potion.cd", F_POT, 1.0), ("rune.cd", F_RUNE, 1.0),
    ("time", F_TIME, -1.0), ("gcd", F_GCD, 1.0), ("mana", F_MANA, 1.0), ("echo.command", F_EC, 1.0), ("echo.righteousness", F_ER, 1.0), ("echo.fury", F_EF, 1.0), ("vengeance", F_VS, 1.0),
    ("judge.after_swing", F_JS, 1.0), ("seal.after_swing", F_SS, 1.0),
    ("seal.command", F_SC, 1.0), ("seal.righteousness", F_SR, 1.0), ("seal.crusader", F_SA, 1.0), ("seal.fury", F_SF, 1.0), ("seal.any", F_ANY, 1.0), ("favor.up", F_UP, 1.0),
    ("holy_strike.cd", F_STRIKE, 1.0), ("holy_shock.cd", F_SHOCK, 1.0), ("divine_favor.cd", F_FAVOR, 1.0),
];

/// Names for the comparisons nearly every rotation makes.
pub const SHORT: [(&str, &str); 4] = [("seal.missing", "(not seal.any)"), ("crusader.missing", "(crusader.remains <= 0)"), ("execute", "(execute.in <= 0)"), ("mana.missing", "(mana.max - mana)")];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub enum Action { Pool, Judge, Swift, Strike, Consecration, Shock, Exorcism, Hammer, Command, Righteousness, Crusader, Fury, Favor, Potion, Rune }
impl Action {
    pub fn parse(s: &str) -> Option<Action> {
        use Action::*;
        Some(match s {
            "pool" | "wait" => Pool, "judge" | "judgement" => Judge, "swift" | "swift_judgement" => Swift, "strike" | "holy_strike" => Strike, "consecration" => Consecration, "shock" | "holy_shock" => Shock,
            "exorcism" => Exorcism, "hammer" | "hammer_of_wrath" => Hammer, "command" | "seal_of_command" => Command, "righteousness" | "seal_of_righteousness" => Righteousness,
            "crusader" | "seal_of_the_crusader" => Crusader, "fury" | "seal_of_fury" => Fury, "favor" | "divine_favor" => Favor, "potion" | "mana_potion" => Potion, "rune" => Rune, _ => return None,
        })
    }
}

/// The spell queue window: a spell this close to coming off cooldown can already be pressed, and waits.
const QUEUE: f32 = 0.4;

/// Everything in `Env`, as bits.
pub type EnvKey = [u32; 40];
/// Costs, talents and the fight as a condition can read them; also the implicit requirements of each action.
#[derive(Clone, Copy, Debug, Default)]
pub struct Env {
    pub judge: f32, pub strike: f32, pub cons: f32, pub shock: f32, pub exo: f32, pub hammer: f32, pub command: f32, pub right: f32, pub crusader: f32, pub fury: f32, pub favor: f32,
    pub has_command: bool, pub has_shock: bool, pub has_favor: bool, pub has_swift: bool, pub unsealed: bool, pub conduit: f32, pub champion: f32, pub sanctified: f32, pub vengeance: f32, pub ground: f32, pub arbiter: bool,
    pub evil: bool, pub two_handed: bool, pub assigned: bool, pub speed: f32, pub judge_cd: f32, pub strike_cd: f32, pub shock_cd: f32, pub hammer_cast: f32, pub gcd: f32,
    pub duration: f32, pub max_mana: f32, pub potion: bool, pub rune: bool,
}
impl Env {
    /// All that a compiled rotation depends on.
    pub fn key(&self, src: &str) -> EnvKey {
        let b = |x: bool| x as u32;
        let f = |x: f32| x.to_bits();
        // how much mana there is and how long a cast takes change with every item; few rotations ask
        let some = |n: &str, x: f32| if src.contains(n) { f(x) } else { 0 };
        [f(self.judge), f(self.strike), f(self.cons), f(self.shock), f(self.exo), f(self.hammer), f(self.command), f(self.right), f(self.crusader), f(self.fury), f(self.favor),
            b(self.has_command), b(self.has_shock), b(self.has_favor), b(self.has_swift), b(self.unsealed), f(self.conduit), f(self.champion), f(self.sanctified), f(self.vengeance), f(self.ground), b(self.arbiter),
            b(self.evil), b(self.two_handed), b(self.assigned), some("weapon.speed", self.speed), f(self.judge_cd), f(self.strike_cd), f(self.shock_cd), some("hammer.cast", self.hammer_cast), some("gcd.full", self.gcd), f(self.duration),
            if src.contains("mana.max") || src.contains("mana.missing") { f(self.max_mana) } else { 0 }, b(self.potion), b(self.rune), 0, 0, 0, 0, 0]
    }
    /// Every constant with its value here, for the plain wording on the page.
    pub fn constants(&self) -> Vec<(&'static str, f32)> {
        ["cost.judge", "cost.strike", "cost.consecration", "cost.shock", "cost.exorcism", "cost.hammer", "cost.command", "cost.righteousness", "cost.crusader", "cost.fury", "cost.favor", "talent.command", "talent.holy_shock", "talent.divine_favor",
            "talent.swift_judgement", "talent.unsealed_wrath", "talent.holy_conduit", "talent.champion", "talent.sanctified_judgement", "talent.vengeance", "talent.consecrated_ground", "talent.sacred_arbiter", "undead_or_demon", "two_handed", "assigned", "weapon.speed", "judge.full_cd",
            "strike.full_cd", "shock.full_cd", "hammer.cast", "gcd.full", "fight.length", "fight", "mana.max", "true", "false"].iter().map(|n| (*n, self.constant(n).unwrap())).collect()
    }
    pub fn constant(&self, n: &str) -> Option<f32> {
        let b = |x: bool| if x { 1.0 } else { 0.0 };
        Some(match n {
            "cost.judge" => self.judge, "cost.strike" => self.strike, "cost.consecration" => self.cons, "cost.shock" => self.shock, "cost.exorcism" => self.exo, "cost.hammer" => self.hammer,
            "cost.command" => self.command, "cost.righteousness" => self.right, "cost.crusader" => self.crusader, "cost.fury" => self.fury, "cost.favor" => self.favor,
            "talent.command" => b(self.has_command), "talent.holy_shock" => b(self.has_shock), "talent.divine_favor" => b(self.has_favor), "talent.swift_judgement" => b(self.has_swift), "talent.unsealed_wrath" => b(self.unsealed),
            "talent.holy_conduit" => self.conduit, "talent.champion" => self.champion, "talent.sanctified_judgement" => self.sanctified, "talent.vengeance" => self.vengeance, "talent.consecrated_ground" => self.ground, "talent.sacred_arbiter" => b(self.arbiter),
            "undead_or_demon" => b(self.evil), "two_handed" => b(self.two_handed), "assigned" => b(self.assigned), "weapon.speed" => self.speed, "judge.full_cd" => self.judge_cd, "strike.full_cd" => self.strike_cd, "shock.full_cd" => self.shock_cd,
            "hammer.cast" => self.hammer_cast, "gcd.full" => self.gcd, "fight" | "fight.length" => self.duration, "mana.max" => self.max_mana, "true" => 1.0, "false" => 0.0,
            _ => return None,
        })
    }
}

/// The seal, by number: none, Command, Righteousness, the one for the assigned judgement, Fury.
pub const NONE: usize = 0;
pub const COMMAND: usize = 1;
pub const RIGHT: usize = 2;
pub const ASSIGNED: usize = 3;
pub const FURY: usize = 4;
/// seal, and whether Divine Favor is up
pub const STATES: usize = 10;
#[inline(always)]
pub fn state(seal: usize, favor: bool) -> usize { seal + 5 * favor as usize }
/// The value of a discrete feature in a state.
pub fn known(f: usize, st: usize) -> f32 {
    let seal = st % 5;
    (match f { F_SC => seal == COMMAND, F_SR => seal == RIGHT, F_SA => seal == ASSIGNED, F_SF => seal == FURY, F_ANY => seal != NONE, _ => st >= 5 }) as u32 as f32
}
/// What an action needs whatever the line says.
pub fn implicit(a: Action, e: &Env) -> Option<Range> {
    let mut r = Range::any();
    let mut spell = |cd: Option<usize>, mana: f32, gcd: bool| { if let Some(f) = cd { r.hi[f] = QUEUE } if gcd { r.hi[F_GCD] = 0.0 } r.lo[F_MANA] = mana };
    match a {
        Action::Pool => {}
        Action::Judge => { spell(Some(F_JUDGE), e.judge, false); r.lo[F_ANY] = 1.0 }
        Action::Swift => { if !e.has_swift { return None } spell(None, 0.0, false); r.hi[F_SWIFT] = 0.0; r.lo[F_MANA] = -INF; r.lo[F_ANY] = 1.0 }
        Action::Strike => spell(Some(F_STRIKE), e.strike, true),
        Action::Consecration => spell(Some(F_CONS), e.cons, true),
        Action::Shock => { if !e.has_shock { return None } spell(Some(F_SHOCK), e.shock, true) }
        Action::Exorcism => { if !e.evil { return None } spell(Some(F_EXO), e.exo, true) }
        Action::Hammer => { spell(Some(F_HAMMER), e.hammer, true); r.hi[F_EXEC] = 0.0 }
        Action::Command => { if !e.has_command { return None } spell(None, e.command, true) }
        Action::Righteousness => spell(None, e.right, true),
        Action::Crusader => { if !e.assigned { return None } spell(None, e.crusader, true) }
        Action::Fury => spell(None, e.fury, true),
        Action::Favor => { if !e.has_favor { return None } spell(None, e.favor, false); r.hi[F_FAVOR] = 0.0; r.hi[F_UP] = 0.0 }
        Action::Potion => { if !e.potion { return None } r.hi[F_POT] = 0.0 }
        Action::Rune => { if !e.rune { return None } r.hi[F_RUNE] = 0.0 }
    }
    Some(r)
}

/// Actions this character can never press, whatever a line says.
pub fn idle(e: &Env) -> Vec<Action> {
    use Action::*;
    [Swift, Shock, Exorcism, Command, Crusader, Favor, Potion, Rune].into_iter().filter(|a| implicit(*a, e).is_none()).collect()
}
/// Features that count in whole steps from 1, and up to what.
pub fn counted(f: usize) -> Option<f64> { match f { F_EC | F_ER | F_EF => Some(3.0), F_VS => Some(5.0), _ => None } }
/// Can `= 0` be said of this feature when it means a timer that has run out?
pub fn counts_down(f: usize) -> bool { f < NT && f != F_TIME && f != F_AGO }
/// The step that turns `>=` into `>`: big enough to survive EPS, too small to matter in play.
pub fn step(f: usize) -> f32 { match f { F_MANA => 0.01, _ if f > F_MANA => 1e-3, _ => 5e-5 } }
/// Seconds per unit of a feature, on its way up and down: timers fall 1 per second, mana rises at most 256; stacks wait for a swing.
pub fn rates(f: usize, _: &Env) -> (f32, f32) { if f < NT { (1024.0, 1.0) } else if f == F_MANA { (1.0 / 256.0, 1024.0) } else { (1024.0, 1024.0) } }
/// The highest value of mana that any line compares against.
pub fn top(boxes: &[(Action, Range)]) -> f32 { let mut m = 0f32; for (_, r) in boxes { for v in [r.lo[F_MANA], r.hi[F_MANA]] { if v.is_finite() { m = m.max(v + 1.0) } } } m }
/// Settles the discrete features of a box for one state. False: the line can never apply in it.
pub fn settle(_: Action, r: &mut Range, st: usize, _: &Env) -> bool {
    for f in NX..NF { let x = known(f, st); if x < r.lo[f] || x > r.hi[f] { return false } r.lo[f] = -INF; r.hi[f] = INF }
    true
}
