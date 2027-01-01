//! The fight, one at a time and with every hit rolled: the breakdown, the log and the reference for `lanes.rs`, which runs
//! sixteen fights at once and adds up expected damage instead. One pass over a few timers in microseconds: the next swing,
//! the next look at the rotation, the next tick of Consecration, and the next edge of a temporary effect.
use crate::apl::*;
use crate::stats::{us, Fighter, PAct, Spell, CAT_POT};

pub const A_WHITE: usize = 0;
pub const A_WF: usize = 1;
pub const A_SOC: usize = 2;
pub const A_SOCE: usize = 3;
pub const A_SOR: usize = 4;
pub const A_SORE: usize = 5;
pub const A_SOF: usize = 6;
pub const A_SOFE: usize = 7;
pub const A_STRIKE: usize = 8;
pub const A_JOC: usize = 9;
pub const A_JOR: usize = 10;
pub const A_JOF: usize = 11;
pub const A_CONS: usize = 12;
pub const A_SHOCK: usize = 13;
pub const A_EXO: usize = 14;
pub const A_HAMMER: usize = 15;
pub const A_EXTRA: usize = 16;
pub const A_PROC: usize = 17;
pub const A_BOMB: usize = 18;
pub const NA: usize = 19;
pub const ANAME: [&str; NA] = ["Auto attack", "Windfury Totem", "Seal of Command", "Seal of Command (Echo)", "Seal of Righteousness", "Seal of Righteousness (Echo)", "Seal of Fury", "Seal of Fury (Echo)", "Holy Strike",
    "Judgement of Command", "Judgement of Righteousness", "Judgement of Fury", "Consecration", "Holy Shock", "Exorcism", "Hammer of Wrath", "Extra attacks", "Item procs", "Explosives"];
pub const SEALS: [&str; 5] = ["", "Seal of Command", "Seal of Righteousness", "Seal of the Crusader", "Seal of Fury"];
pub const NBOMB: usize = 3;
pub(crate) const NBUF: usize = 24;

pub(crate) const S1: i32 = 1_000_000;
pub(crate) const NEVER: i32 = i32::MAX / 2;
/// What a landed hit is to the effects of items: 1 white swing, 2 ability, 4 Windfury strike, 8 spell, 16 ranged ability,
/// 32 the extra damage of a seal, 64 a Judgement whatever comes of it,
/// 128 a Consecration as it lands, which few effects hear: it does no damage at that moment.
pub(crate) const WHITE: u32 = 1;
pub(crate) const SPECIAL: u32 = 2;
pub(crate) const WIND: u32 = 4;
pub(crate) const MAGIC: u32 = 8;
pub(crate) const FAR: u32 = 16;
pub(crate) const HOLY: u32 = 32;
pub(crate) const VERDICT: u32 = 64;
pub(crate) const GROUND: u32 = 128;
/// any spell cast that costs mana, whether it lands or not
pub(crate) const CASTS: u32 = 256;

/// wyrand, one stream per purpose so that two gear sets see the same luck for the same swing or cast number
#[derive(Clone, Copy)]
pub(crate) struct Rng(pub(crate) u64);
impl Rng {
    #[inline(always)]
    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0xa076_1d64_78bd_642f);
        let t = (self.0 as u128).wrapping_mul((self.0 ^ 0xe703_7ed1_a0b4_28db) as u128);
        (t >> 64) as u64 ^ t as u64
    }
    #[inline(always)]
    pub(crate) fn f(&mut self) -> f32 { (self.next() >> 40) as f32 * (1.0 / (1u64 << 24) as f32) }
}
pub(crate) fn mix(mut z: u64) -> u64 { z = z.wrapping_add(0x9e37_79b9_7f4a_7c15); z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9); z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb); z ^ (z >> 31) }

#[derive(Clone, Copy, Default)]
pub(crate) struct Dyn { pub(crate) ap: f32, pub(crate) sp: f32, pub(crate) crit: f32, pub(crate) scrit: f32, pub(crate) hit: f32, pub(crate) shit: f32, pub(crate) exp: f32, pub(crate) haste: f32, pub(crate) chaste: f32, pub(crate) arp: f32, pub(crate) phys: f32, pub(crate) armor: f32 }
pub(crate) const STILL: Dyn = Dyn { ap: 0.0, sp: 0.0, crit: 0.0, scrit: 0.0, hit: 0.0, shit: 0.0, exp: 0.0, haste: 1.0, chaste: 1.0, arp: 0.0, phys: 0.0, armor: 0.0 };

/// Everything a hit needs, for one combination of armor, judgement and temporary effects. Vengeance and Consecrated Ground
/// come on top of it.
#[derive(Clone, Copy, Default)]
pub(crate) struct Derived {
    pub(crate) swing: i32, pub(crate) gcd: i32, pub(crate) cast: i32, pub(crate) hammer_gcd: i32,
    // where the parts of the attack roll end: a white swing's, and an ability's
    pub(crate) miss: f32, pub(crate) avoid: f32, pub(crate) glance: f32, pub(crate) wcrit: f32,
    /// a weapon hit that is blocked from the front cannot crit
    pub(crate) bcrit: f32, pub(crate) crit: f32, pub(crate) rcrit: f32, pub(crate) scrit: f32,
    /// misses of ranged attacks, Holy spells and other spells
    pub(crate) rmiss: f32, /// a Holy Strike that does not land
    pub(crate) strike: f32, pub(crate) smiss: f32, pub(crate) omiss: f32,
    pub(crate) armor: f32, pub(crate) ap: f32, pub(crate) sp: f32, pub(crate) crusader: f32, pub(crate) phys: f32,
    /// expected damage of a use, before Vengeance, and what the judged boss takes more, which Vengeance leaves alone. Seals:
    /// of a hit that happens
    pub(crate) a: [f32; NA], pub(crate) b: [f32; NA],
}
/// The glancing blows of a weapon skill, from and to.
pub(crate) fn glancing(skill: f32) -> (f32, f32) { let sk = 15.0 - skill; ((1.3 - 0.05 * sk).clamp(0.01, 0.91), (1.2 - 0.03 * sk).clamp(0.2, 0.99)) }

pub(crate) fn derive(f: &Fighter, d: &Dyn, boss_armor: f32, crusader: f32) -> Derived {
    let (ap, sp) = (f.ap + d.ap, f.sp + d.sp);
    let crit = (f.crit + d.crit).clamp(0.0, 1.0);
    let rcrit = (f.rcrit + d.crit).clamp(0.0, 1.0);
    let scrit = (f.scrit + d.scrit).clamp(0.0, 1.0);
    let sk = 15.0 - f.skill;
    let hit = f.hit + d.hit;
    let miss = ((if sk > 10.0 { 0.05 + sk * 0.002 } else { 0.05 + sk * 0.001 }) - hit).max(0.0);
    let exp = f.exp + d.exp;
    let avoid = miss + (0.05 + sk * 0.001 - exp).max(0.0) + if f.behind { 0.0 } else { (0.14 - exp).max(0.0) };
    let glance = 0.4;
    let (g0, g1) = glancing(f.skill);
    let block = if f.behind { 0.0 } else { 0.05 };
    let wcrit = crit.min((1.0 - avoid - glance - block).max(0.0));
    let bcrit = crit * (1.0 - block / (1.0 - avoid));
    let strike = avoid - miss.min(f.strike_hit);
    let rmiss = (0.08 - hit).max(0.0);
    let smiss = (0.17 - f.shit - d.shit).max(0.0);
    let omiss = (0.17 - f.ohit - d.shit).max(0.0);
    let ar = (boss_armor - d.armor - f.arp - d.arp).max(0.0);
    let armor = (1.0 - ar / (ar + 5500.0)).max(0.25);
    let phys = f.phys + d.phys;
    let w = (f.wmin + f.wmax) * 0.5;
    let blow = |ap: f32| ((w + ap / 14.0 * f.speed + phys) * f.dmg + f.goa) * armor;
    let land = 1.0 - avoid;
    let (mut a, mut b) = ([0.0; NA], [0.0; NA]);
    a[A_WHITE] = blow(ap) * (land - glance - wcrit + glance * (g0 + g1) * 0.5 + 2.0 * wcrit);
    a[A_EXTRA] = a[A_WHITE];
    // a strike of the totem and a hit of a seal: once it lands
    a[A_WF] = blow(ap + f.windfury_ap) * (1.0 + bcrit);
    let mut put = |k: usize, done: f32, taken: f32, luck: f32| { a[k] = done * f.dmg * f.cursed * luck; b[k] = taken * crusader * f.cursed * luck };
    let soc = (w + ap / 14.0 * f.speed + f.soc_sp * sp) * f.soc_x;
    put(A_SOC, soc, f.soc_sp, 1.0 + crit);
    put(A_SOR, (f.sor + f.sor_sp * (sp + crusader)) * f.sor_x, 0.0, 1.0 + crit);
    let one = |s: &Spell| (s.base + s.sp * sp) * s.x;
    put(A_SOF, one(&f.sof), f.sof.sp, 1.0 + crit);
    put(A_STRIKE, (f.strike.base + w + ap / 14.0 * f.norm + f.strike.sp * sp) * f.strike.x, f.strike.sp, (1.0 - strike) * (1.0 + crit + f.strike.crit));
    put(A_JOC, one(&f.joc), f.joc.sp, (1.0 - miss) * (1.0 + crit));
    put(A_JOR, one(&f.jor), f.jor.sp, (1.0 - rmiss) * (1.0 + rcrit));
    put(A_JOF, one(&f.jof), f.jof.sp, (1.0 - rmiss) * (1.0 + rcrit));
    put(A_HAMMER, one(&f.hammer), f.hammer.sp, (1.0 - rmiss) * (1.0 + rcrit));
    put(A_CONS, one(&f.cons), f.cons.sp, (1.0 - smiss) * (1.0 + 0.5 * scrit));
    put(A_EXO, one(&f.exo), f.exo.sp, (1.0 - smiss) * (1.0 + 0.5 * scrit));
    put(A_SHOCK, one(&f.shock), f.shock.sp, (1.0 - smiss) * (1.0 + 0.5 * (scrit + f.shock.crit).min(1.0)));
    for (x, y) in [(A_SOCE, A_SOC), (A_SORE, A_SOR), (A_SOFE, A_SOF)] { a[x] = a[y]; b[x] = b[y] }
    let ch = f.chaste * d.chaste;
    let cast = us((f.hammer_cast / ch) as f64);
    Derived {
        swing: (1e6 * (f.speed / (f.haste * d.haste)) as f64) as i32, gcd: us((1.5 / ch).max(1.0) as f64), cast, hammer_gcd: us((f.hammer_gcd / ch).max(f.hammer_gcd) as f64).max(cast),
        miss, avoid, glance: avoid + glance, wcrit: avoid + glance + wcrit, bcrit, crit, rcrit, scrit, rmiss, strike, smiss, omiss, armor, ap, sp, crusader, phys, a, b,
    }
}

#[derive(Clone, Default)]
pub struct Detail {
    pub casts: [u64; NA], pub hits: [u64; NA], pub crits: [u64; NA], pub avoided: [u64; NA], pub glances: [u64; NA],
    pub looks: u64, pub idles: u64, pub judges: u64, pub swifts: u64, pub favors: u64, pub potions: u64, pub runes: u64, pub seals: [u64; 5],
    pub mana_end: f64, pub mana_spent: f64, pub seal_up: f64, pub crusader_up: f64, pub vengeance: f64, pub echo_lost: u64, pub oom: f64,
    pub buff_up: Vec<f64>, pub proc_n: Vec<u64>, pub proc_dmg: Vec<f64>, pub use_n: Vec<u64>,
}
macro_rules! every { ($m:ident) => { $m! { arr casts hits crits avoided glances seals; vecs buff_up proc_n proc_dmg use_n; num looks idles judges swifts favors potions runes mana_end mana_spent seal_up crusader_up vengeance echo_lost oom } } }
impl crate::work::Part for Detail {
    fn put(&self, o: &mut Vec<f64>) {
        macro_rules! go { (arr $($a:ident)*; vecs $($v:ident)*; num $($n:ident)*) => { $( o.extend(self.$a.iter().map(|x| *x as f64)); )* $( o.push(self.$v.len() as f64); o.extend(self.$v.iter().map(|x| *x as f64)); )* $( o.push(self.$n as f64); )* } }
        every!(go);
    }
    fn get(i: &mut std::slice::Iter<f64>) -> Detail {
        let mut d = Detail::default();
        let mut one = || *i.next().unwrap_or(&0.0);
        macro_rules! go { (arr $($a:ident)*; vecs $($v:ident)*; num $($n:ident)*) => { $( for x in d.$a.iter_mut() { *x = one() as _ } )* $( let n = one() as usize; d.$v = (0..n).map(|_| one() as _).collect(); )* $( d.$n = one() as _; )* } }
        every!(go);
        d
    }
}
impl Detail {
    /// Per fight, for the page.
    pub fn info(&self, nf: f64, dur: f64) -> serde_json::Value {
        let n = |x: u64| x as f64 / nf;
        serde_json::json!({"judges": n(self.judges), "swifts": n(self.swifts), "favors": n(self.favors), "potions": n(self.potions), "runes": n(self.runes), "seals": self.seals.iter().map(|x| n(*x)).collect::<Vec<_>>(), "mana_end": self.mana_end / nf, "mana_spent": self.mana_spent / nf,
            "seal_up": self.seal_up / nf / dur, "crusader_up": self.crusader_up / nf / dur, "vengeance": self.vengeance / nf / dur, "echo_lost": n(self.echo_lost), "oom": self.oom / nf, "duration": dur})
    }
    pub fn add(&mut self, o: &Detail) {
        macro_rules! go { (arr $($a:ident)*; vecs $($v:ident)*; num $($n:ident)*) => { $( for (a, b) in self.$a.iter_mut().zip(&o.$a) { *a += *b } )* $( if self.$v.is_empty() { self.$v = o.$v.clone() } else { for (a, b) in self.$v.iter_mut().zip(&o.$v) { *a += *b } } )* $( self.$n += o.$n; )* } }
        every!(go);
    }
}

/// A fighter with its derived tables ready; cheap to build, shared by all threads.
pub struct Ready<'a> {
    pub f: &'a Fighter,
    /// [stacks of Sunder Armor][judged with the Crusader]
    pub(crate) table: [[Derived; 2]; 6],
}
pub struct LogLine { pub t: f32, pub msg: String }

impl<'a> Ready<'a> {
    pub fn new(f: &'a Fighter) -> Ready<'a> {
        let mut table = [[Derived::default(); 2]; 6];
        for s in 0..6 { for j in 0..2 { table[s][j] = derive(f, &STILL, f.armor - f.sunder_armor * s as f32, if j == 1 { f.crusader.max(f.other_crusader) } else { f.other_crusader }) } }
        Ready { f, table }
    }
    /// Fully rolled iterations `from..to` of the seed; returns the DPS of each through `out`.
    pub fn fast(&self, seed: u64, from: u64, to: u64, mut out: impl FnMut(u64, f32)) { let mut i = from; self.exact(seed, from, to, &mut Detail::default(), &mut [0.0; NA], |x| { out(i, x); i += 1 }) }
    pub fn fast_split(&self, seed: u64, from: u64, to: u64, by: &mut [f64; NA]) { self.exact(seed, from, to, &mut Detail::default(), by, |_| {}) }
    /// Fully rolled iterations with every counter.
    pub fn exact(&self, seed: u64, from: u64, to: u64, d: &mut Detail, by: &mut [f64; NA], mut out: impl FnMut(f32)) {
        self.room(d);
        let mut l = vec![];
        for i in from..to { let (dmg, t) = self.run::<false>(seed, i, d, &mut l); let mut s = 0.0; for k in 0..NA { by[k] += (dmg[k] / t) as f64; s += dmg[k] } out(s / t) }
    }
    /// Expected-damage iterations, 16 fights at a time. Calls `out` with the mean DPS of each batch.
    pub fn batches(&self, seed: u64, from: u64, to: u64, mut out: impl FnMut(u64, f32)) {
        let mut l = crate::lanes::Lanes::new(self, to - from);
        for b in from..to { let d = l.run(seed, b); out(b, d.iter().sum::<f32>() / 16.0) }
    }
    pub fn log(&self, seed: u64, i: u64) -> (f32, Vec<LogLine>) {
        let mut d = Detail::default();
        self.room(&mut d);
        let mut l = vec![];
        let (dmg, t) = self.run::<true>(seed, i, &mut d, &mut l);
        (dmg.iter().sum::<f32>() / t, l)
    }
    fn room(&self, d: &mut Detail) { if d.buff_up.is_empty() { d.buff_up = vec![0.0; self.f.buffs.len()]; d.proc_n = vec![0; self.f.procs.len()]; d.proc_dmg = vec![0.0; self.f.procs.len()]; d.use_n = vec![0; self.f.uses.len()] } }
    fn run<const LOG: bool>(&self, seed: u64, iter: u64, det: &mut Detail, log: &mut Vec<LogLine>) -> ([f32; NA], f32) {
        let mut s = Sim::<LOG>::new(self, seed, iter);
        s.fight(det, log);
        (s.dmg, s.end as f32 * 1e-6)
    }
}

/// How a hit is rolled: like an ability in melee, only a miss, only a crit, like a shot, like a spell.
#[derive(Clone, Copy, PartialEq)]
enum Roll { Melee, Strike, Miss, Sure, Shot, Spell }

struct Sim<'a, const LOG: bool> {
    f: &'a Fighter, r: &'a Ready<'a>,
    dv: Derived,
    end: i32, now: i32, swing: i32, look: i32, last_swing: i32,
    mana: f32, m_at: i32, fsr: i32, blocked: bool,
    /// auras and cooldowns by absolute time, indexed by the rotation's timer features
    t: [i32; NT],
    seal: usize, soc: i32, wf: i32,
    echo: usize, copies: u32,
    veng: u32, crits: u32, judged: usize, jow: bool, favor: bool,
    cons_next: i32, cons_left: i32, mark: i32,
    react: i32, gcd: i32, queued: Action, queued_at: i32, saw: bool, late: i32, next_known: bool,
    // armor phase
    stacks: usize, armor_next: i32,
    // temporary effects
    aux: i32, b_exp: [i32; NBUF], b_n: [u32; NBUF], b_from: [i32; NBUF], p_ready: [i32; NBUF], u_ready: [i32; NBUF], u_next: i32, stack_next: i32,
    bomb: [i32; NBOMB], bomb_at: i32,
    pdot: [(i32, i32, f32, usize, i32); 8], // next tick, ticks left, damage, proc
    dy: Dyn,
    since: [i32; 2], // the seal and the Crusader's judgement were last counted, for their uptime
    veng_at: i32,
    rw: Rng, rs: Rng, rr: Rng, rx: Rng,
    dmg: [f32; NA],
}

impl<'a, const LOG: bool> Sim<'a, LOG> {
    fn new(r: &'a Ready<'a>, seed: u64, i: u64) -> Self {
        let f = r.f;
        let h = mix(seed ^ i.wrapping_mul(0xd134_2543_de82_ef95));
        // the fight lengths are spread evenly over the iterations rather than rolled
        let u = (i as f64 * 0.618_033_988_749_894_9 + (seed >> 12) as f64 * (1.0 / (1u64 << 52) as f64)).fract();
        let end = us(f.dur + f.var * (2.0 * u - 1.0)).max(S1);
        let start = f.sunder as usize;
        let mut t = [0; NT];
        for k in [F_CRUSADER, F_ECHO, F_VENG, F_BUFF] { t[k] = -NEVER / 2 }
        t[F_LEFT] = end;
        t[F_EXEC] = (end as f64 * (1.0 - f.execute)) as i32;
        // the seal goes up a second and a half before the pull, the bonus of the first cast's global cooldown
        t[F_SEAL] = f.seal_dur - 1_500_000;
        (t[F_JUDGE], t[F_SWIFT], t[F_STRIKE], t[F_CONS], t[F_SHOCK]) = (f.reach[0], f.reach[0], f.reach[1], f.reach[2], f.reach[3]);
        let mut u_ready = [f.reach[1]; NBUF];
        for (u, x) in f.uses.iter().zip(u_ready.iter_mut()) { if u.from > 0.0 { *x = (end as f64 * u.from as f64) as i32 } }
        Sim {
            f, r, dv: r.table[start][0], end, now: 0, swing: f.reach[1], look: 0, last_swing: -10 * S1,
            mana: (f.max_mana - f.c_seal[f.first_seal] + 1.5 * f.mana_cast).min(f.max_mana), m_at: 0, fsr: 3_500_000, blocked: false, t,
            seal: f.first_seal, soc: 0, wf: 0, echo: NONE, copies: 0, veng: 0, crits: 0, judged: 0, jow: f.jow, favor: false, cons_next: NEVER, cons_left: 0, mark: 0,
            react: 250_000, gcd: 0, queued: Action::Pool, queued_at: NEVER, saw: false, late: 0, next_known: true,
            stacks: start, armor_next: if f.sunder { 1_500_000 } else { NEVER },
            aux: NEVER, b_exp: [NEVER; NBUF], b_n: [0; NBUF], b_from: [0; NBUF], p_ready: [0; NBUF], u_ready, u_next: (0..f.uses.len()).map(|k| u_ready[k]).min().unwrap_or(NEVER), stack_next: NEVER, bomb: [f.reach[1]; NBOMB], bomb_at: if f.bombs.is_empty() { NEVER } else { f.reach[1] },
            pdot: [(NEVER, 0, 0.0, 0, S1); 8], dy: STILL, since: [0, NEVER], veng_at: 0,
            rw: Rng(mix(h ^ 1)), rs: Rng(mix(h ^ 2)), rr: Rng(mix(h ^ 3)), rx: Rng(mix(h ^ 4)), dmg: [0.0; NA],
        }
    }
    fn say(&self, log: &mut Vec<LogLine>, msg: String) { log.push(LogLine { t: self.now as f32 * 1e-6, msg }) }

    // ---- resources
    #[inline(always)]
    fn credit_mana(&mut self) {
        let (a, t) = (self.m_at, self.now);
        self.m_at = t;
        let mid = self.fsr.clamp(a, t);
        self.mana = (self.mana + (self.f.mana_cast * (mid - a) as f32 + self.f.mana_free * (t - mid) as f32) * 1e-6).min(self.f.max_mana);
    }
    fn pay(&mut self, m: f32, det: &mut Detail) { self.mana -= m; det.mana_spent += m as f64; if m > 0.0 { self.fsr = self.now + 5 * S1 } }
    fn gain_mana(&mut self, m: f32) { self.credit_mana(); self.mana = (self.mana + m).min(self.f.max_mana); if self.blocked { self.poke() } }

    // ---- the seal, the boss, and what is on both
    fn up(&self) -> usize { if self.t[F_SEAL] > self.now { self.seal } else { NONE } }
    fn copies_of(&self, s: usize) -> u32 { if self.echo == s && self.t[F_ECHO] > self.now { self.copies } else { 0 } }
    fn vm(&self) -> f32 { 1.0 + self.f.vengeance * if self.t[F_VENG] > self.now { self.veng as f32 } else { 0.0 } }
    fn refresh(&mut self) {
        self.dv = if active(&self.dy) { let f = self.f; derive(f, &self.dy, f.armor - f.sunder_armor * self.stacks as f32, if self.judged == 1 { f.crusader.max(f.other_crusader) } else { f.other_crusader }) } else { self.r.table[self.stacks][self.judged] };
    }
    #[inline(always)]
    fn sync(&mut self) {
        if self.now < self.armor_next { return }
        while self.now >= self.armor_next { self.stacks += 1; self.armor_next = if self.stacks >= 5 { NEVER } else { self.armor_next + 1_500_000 } }
        self.refresh();
    }
    /// The crits since the last call go to Vengeance.
    fn avenge(&mut self, det: &mut Detail) {
        if self.crits == 0 || self.f.veng_max == 0 { return }
        let n = if self.t[F_VENG] > self.now { self.veng } else { 0 };
        det.vengeance += n as f64 * (self.now.min(self.t[F_VENG]) - self.veng_at).max(0) as f64 * 1e-6;
        self.veng_at = self.now;
        self.veng = (n + self.crits).min(self.f.veng_max);
        self.t[F_VENG] = self.now + self.f.veng_dur;
        self.crits = 0;
    }

    // ---- temporary effects
    fn gain(&mut self, i: usize, log: &mut Vec<LogLine>) {
        let b = &self.f.buffs[i];
        let n0 = self.b_n[i];
        if n0 == 0 { self.b_from[i] = self.now }
        self.b_n[i] = (n0 + 1).min(b.max);
        self.b_exp[i] = self.now + b.dur;
        self.aux = self.aux.min(self.b_exp[i]);
        if LOG && n0 == 0 { self.say(log, format!("{} gained", self.f.buff_names[i])) }
        if self.b_n[i] != n0 { self.recalc() }
        self.poke();
    }
    fn recalc(&mut self) {
        let mut d = STILL;
        for (i, b) in self.f.buffs.iter().enumerate() { add(&mut d, b, self.b_n[i]) }
        let old = self.dv.swing;
        self.dy = d;
        self.refresh();
        // a change of attack speed rescales the swing in progress
        if self.dv.swing != old && self.swing > self.now { self.swing = self.now + ((self.swing - self.now) as i64 * self.dv.swing as i64 / old as i64) as i32 }
    }
    fn expire(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        let mut next = NEVER;
        let mut ch = false;
        for i in 0..self.f.buffs.len().min(NBUF) {
            if self.b_n[i] > 0 && self.b_exp[i] <= self.now {
                det.buff_up[i] += (self.now.min(self.end) - self.b_from[i]) as f64 * 1e-6;
                self.b_n[i] = 0; self.b_exp[i] = NEVER; ch = true;
                if LOG { self.say(log, format!("{} faded", self.f.buff_names[i])) }
            }
            next = next.min(self.b_exp[i]);
        }
        if self.stack_next <= self.now {
            self.stack_next = NEVER;
            for k in 0..self.f.uses.len() { if let (Some(st), Some(b)) = (self.f.uses[k].stack, self.f.uses[k].buff) { if st.every > 0 && self.b_n[b] > 0 {
                self.add_stack(st.buff, self.b_exp[b]);
                next = next.min(self.b_exp[b]);
                self.stack_next = self.now + st.every;
                ch = true;
            } } }
        }
        next = next.min(self.stack_next);
        for p in 0..self.pdot.len() {
            let (t, n, d, src, per) = self.pdot[p];
            if n > 0 && t <= self.now {
                self.dmg[A_PROC] += d;
                if src < det.proc_dmg.len() { det.proc_dmg[src] += d as f64 }
                if LOG { self.say(log, format!("{} tick {d:.0}", self.f.proc_names.get(src).map_or("Item", |x| x))) }
                self.pdot[p] = if n > 1 { (t + per, n - 1, d, src, per) } else { (NEVER, 0, 0.0, 0, S1) };
            }
            next = next.min(self.pdot[p].0);
        }
        self.aux = next;
        if ch { self.recalc() }
    }
    fn add_stack(&mut self, i: usize, exp: i32) { if self.b_n[i] == 0 { self.b_from[i] = self.now } self.b_n[i] = (self.b_n[i] + 1).min(self.f.buffs[i].max); self.b_exp[i] = exp; self.aux = self.aux.min(exp) }

    /// Item effects off a landed hit.
    fn procs(&mut self, kind: u32, extra: bool, det: &mut Detail, log: &mut Vec<LogLine>) {
        let f = self.f;
        if kind & 7 != 0 { for u in &f.uses { if let (Some(st), Some(b)) = (u.stack, u.buff) { if st.p > 0.0 && self.b_n[b] > 0 && self.rx.f() < st.p { let e = self.b_exp[b]; self.add_stack(st.buff, e); self.recalc() } } } }
        for (i, p) in f.procs.iter().enumerate() {
            if p.mask & kind == 0 || self.now < self.p_ready[i] || self.rx.f() >= p.p { continue }
            if p.icd > 0 { self.p_ready[i] = self.now + p.icd }
            det.proc_n[i] += 1;
            for a in &p.act { self.act(a, i, extra, det, log) }
        }
    }
    fn act(&mut self, a: &PAct, src: usize, extra: bool, det: &mut Detail, log: &mut Vec<LogLine>) {
        match *a {
            PAct::Dmg { min, max, apc, phys, leech, .. } => {
                let base = min + (max - min) * self.rx.f();
                let (r, c) = (self.rx.f(), self.rx.f());
                let (hit, crit) = if phys { (r >= self.dv.avoid, c < self.dv.crit) } else { (r >= self.dv.omiss, !leech && c < self.dv.scrit) };
                let d = if !hit { 0.0 } else if phys { (base + apc * self.dv.ap + self.dv.phys) * self.f.dmg * self.vm() * self.dv.armor * if crit { 2.0 } else { 1.0 } } else { base * self.f.cursed * if crit { 1.5 } else { 1.0 } };
                self.crits += (hit && crit) as u32;
                self.dmg[A_PROC] += d;
                if src < det.proc_dmg.len() { det.proc_dmg[src] += d as f64 }
                if LOG { self.say(log, format!("{} {d:.0}", self.f.proc_names.get(self.f.procs.get(src).map_or(0, |p| p.src)).map_or("Item", |x| x))) }
            }
            PAct::Dot { tick, n, per } => {
                // a second proc of the same effect restarts it
                let slot = (0..self.pdot.len()).find(|&k| self.pdot[k].1 > 0 && self.pdot[k].3 == src).or_else(|| (0..self.pdot.len()).find(|&k| self.pdot[k].1 == 0));
                if let Some(k) = slot { self.pdot[k] = (self.now + per, n, tick, src, per); self.aux = self.aux.min(self.now + per) }
            }
            PAct::Buff(b) => self.gain(b, log),
            PAct::Extra(n) => if !extra { for _ in 0..n { self.swing(A_EXTRA, det, log) } },
            PAct::Mana(m) => { self.gain_mana(m); self.poke() }
        }
    }

    // ---- hits
    /// What a landed hit sets off besides the seals: mana, the totem and items.
    fn landed(&mut self, kind: u32, jow: bool, wind: bool, extra: bool, det: &mut Detail, log: &mut Vec<LogLine>) {
        if jow && self.jow && self.rx.next() >> 63 != 0 { self.gain_mana(self.f.jow_mana) }
        if wind { self.windfury(det, log) }
        self.procs(kind, extra, det, log);
    }
    /// A Holy hit of `s`, with `base` in place of what the spell states if it depends on the weapon. True if it landed.
    #[inline(always)]
    fn holy(&mut self, a: usize, done: f32, taken: f32, roll: Roll, more_crit: f32, det: &mut Detail, log: &mut Vec<LogLine>) -> bool {
        let d = self.dv;
        let (miss, crit, mul) = match roll {
            Roll::Melee => (d.avoid, d.crit + more_crit, 2.0), Roll::Strike => (d.strike, d.crit + more_crit, 2.0), Roll::Miss => (d.miss, d.crit + more_crit, 2.0), Roll::Sure => (0.0, d.crit + more_crit, 2.0),
            Roll::Shot => (d.rmiss, d.rcrit + more_crit, 2.0), Roll::Spell => (d.smiss, d.scrit + more_crit, 1.5),
        };
        if a != A_CONS { det.casts[a] += 1 }
        let (u, c) = (self.rs.f(), self.rs.f());
        if u < miss { det.avoided[a] += 1; if LOG { self.say(log, format!("{} {}", ANAME[a], if roll == Roll::Melee && u >= d.miss || roll == Roll::Strike && u >= d.miss - self.f.strike_hit { "dodged" } else { "missed" })) } return false }
        let crit = c < crit;
        let ground = self.f.cursed * if self.mark > self.now { 1.0 + self.f.ground } else { 1.0 };
        let x = (done * self.f.dmg * self.vm() + taken * d.crusader) * ground * if crit { mul } else { 1.0 };
        self.dmg[a] += x;
        if crit { det.crits[a] += 1; if a != A_CONS { self.crits += 1 } } else { det.hits[a] += 1 }
        if LOG { let mana = if a >= A_STRIKE && a != A_CONS { format!("  [mana {:.0}]", self.mana) } else { String::new() }; self.say(log, format!("{} {}{x:.0}{mana}", ANAME[a], if crit { "crit " } else { "" })) }
        true
    }
    fn cast(&mut self, a: usize, s: &Spell, roll: Roll, more: f32, det: &mut Detail, log: &mut Vec<LogLine>) -> bool {
        let base = s.base * (1.0 + s.var * (self.rx.f() - 0.5));
        self.holy(a, (base + s.sp * self.dv.sp) * s.x, s.sp, roll, s.crit + more, det, log)
    }
    fn weapon(&mut self) -> f32 { self.f.wmin + (self.f.wmax - self.f.wmin) * self.rx.f() }
    /// The hit of a seal, or of a stored copy of one.
    fn seal_hit(&mut self, s: usize, echo: usize, det: &mut Detail, log: &mut Vec<LogLine>) {
        let f = self.f;
        match s {
            COMMAND => {
                let done = (self.weapon() + self.dv.ap / 14.0 * f.speed + f.soc_sp * self.dv.sp) * f.soc_x;
                if self.holy(A_SOC + echo, done, f.soc_sp, Roll::Melee, 0.0, det, log) { self.landed(SPECIAL, true, true, false, det, log) }
            }
            RIGHT => { let done = (f.sor + f.sor_sp * (self.dv.sp + self.dv.crusader)) * f.sor_x; self.holy(A_SOR + echo, done, 0.0, Roll::Sure, 0.0, det, log); self.landed(HOLY, false, false, false, det, log) }
            FURY => { let s = f.sof; self.cast(A_SOF + echo, &s, Roll::Sure, 0.0, det, log); self.landed(HOLY, false, false, false, det, log) }
            _ => {}
        }
    }
    /// A landed swing or strike of the totem: the seal answers, and the judgement on the boss lasts longer.
    fn struck(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        if self.t[F_CRUSADER] > self.now { self.t[F_CRUSADER] = self.now + self.f.crusader_dur }
        match self.up() {
            COMMAND => if self.now >= self.soc && self.rx.f() < self.f.soc_p { self.soc = self.now + self.f.soc_icd; self.seal_hit(COMMAND, 0, det, log) },
            s => self.seal_hit(s, 0, det, log),
        }
    }
    fn windfury(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        // a landed hit rolls the totem at 20%, once per 100 ms
        if !self.f.wf || self.now < self.wf || self.rx.f() >= 0.2 { return }
        self.wf = self.now + 100_000;
        det.casts[A_WF] += 1;
        if self.rx.f() < self.dv.avoid { det.avoided[A_WF] += 1; return }
        let crit = self.rx.f() < self.dv.bcrit;
        let d = ((self.weapon() + (self.dv.ap + self.f.windfury_ap) / 14.0 * self.f.speed + self.dv.phys) * self.f.dmg * self.vm() + self.f.goa) * self.dv.armor * if crit { 2.0 } else { 1.0 };
        self.dmg[A_WF] += d;
        if crit { det.crits[A_WF] += 1; self.crits += 1 } else { det.hits[A_WF] += 1 }
        if LOG { self.say(log, format!("Windfury Totem {}{d:.0}", if crit { "crit " } else { "" })) }
        self.landed(WIND, true, false, false, det, log);
        self.struck(det, log);
    }
    fn swing(&mut self, a: usize, det: &mut Detail, log: &mut Vec<LogLine>) {
        let u = self.rw.f();
        let d = self.dv;
        det.casts[a] += 1;
        if u < d.avoid { det.avoided[a] += 1; if LOG { self.say(log, format!("{} {}", ANAME[a], if u < d.miss { "missed" } else { "dodged" })) } if self.f.watches_swings { self.poke() } return }
        let mut x = ((self.weapon() + d.ap / 14.0 * self.f.speed + d.phys) * self.f.dmg * self.vm() + self.f.goa) * d.armor;
        let how = if u < d.glance { let (lo, hi) = glancing(self.f.skill); x *= lo + (hi - lo) * self.rx.f(); det.glances[a] += 1; "glance " } else if u < d.wcrit { x *= 2.0; det.crits[a] += 1; self.crits += 1; "crit " } else { det.hits[a] += 1; "" };
        self.dmg[a] += x;
        if LOG { self.say(log, format!("{} {how}{x:.0}", ANAME[a])) }
        let extra = a == A_EXTRA;
        self.struck(det, log);
        self.landed(WHITE, true, true, extra, det, log);
        self.avenge(det);
        // Unsealed Wrath: the stored copies of another seal are used up, and this one is stored
        let s = self.up();
        if self.f.unsealed && !extra && s != NONE {
            if self.echo != s && self.t[F_ECHO] > self.now {
                let (e, n) = (self.echo, self.copies);
                self.copies = 0;
                for _ in 0..n { match e { COMMAND => if self.rx.f() < self.f.soc_p { self.seal_hit(COMMAND, 1, det, log) }, _ => self.seal_hit(e, 1, det, log) } }
                self.avenge(det);
            }
            // only the three that do damage matter here
            if s != ASSIGNED {
                let n = self.copies_of(s);
                if n >= self.f.echo_max { det.echo_lost += 1 }
                self.copies = (n + 1).min(self.f.echo_max);
                self.echo = s;
                self.t[F_ECHO] = self.now + self.f.echo_dur;
            } else { self.t[F_ECHO] = self.t[F_ECHO].min(self.now) }
        }
        if self.f.watches_swings { self.poke() }
    }
    fn tick(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        let s = self.f.cons;
        self.cast(A_CONS, &s, Roll::Spell, 0.0, det, log);
        self.cons_left -= 1;
        self.cons_next = if self.cons_left > 0 { self.cons_next + S1 } else { NEVER };
    }

    // ---- the player
    /// A mistake's delay of up to `most`.
    fn delay(&mut self, most: i32) -> i32 { if most == 0 { 0 } else { ((self.rr.next() >> 32) * most as u64 >> 32) as i32 } }
    /// The button the player hits when the rotation says `a`.
    fn slip(&mut self, a: Action) -> Action {
        let f = self.f;
        if f.wrong == 0 { return a }
        let ready = |s: &Spell, k: usize| self.t[k] <= self.now && self.mana >= s.cost;
        let b = match a {
            Action::Strike if ready(&f.cons, F_CONS) => Action::Consecration, Action::Consecration if ready(&f.strike, F_STRIKE) => Action::Strike,
            Action::Command if self.mana >= f.c_seal[RIGHT] => Action::Righteousness, Action::Righteousness if f.env.has_command && self.mana >= f.c_seal[COMMAND] => Action::Command,
            _ => return a,
        };
        if ((self.rr.next() >> 48) as u32) < f.wrong { b } else { a }
    }
    fn reaction(&mut self) -> i32 { let r = (self.rr.next() >> 32) as u32; self.f.react_lo + ((r as u64 * self.f.react_span as u64) >> 32) as i32 }
    /// A player who looks every `react` (150 to 350 ms) looks this long after a random moment: the residual life of
    /// that renewal process, drawn by inverting its distribution.
    fn residual(&mut self) -> i32 {
        let u = (self.rr.next() >> 40) as f32 * (1.0 / (1u64 << 24) as f32);
        let (lo, w) = (self.f.react_lo as f32, self.f.react_span as f32);
        let a = u * (lo + 0.5 * w);
        // uniform up to `lo`, then a falling line to `lo + w`
        if a <= lo { a as i32 } else { (lo + w - (w * w - 2.0 * w * (a - lo)).max(0.0).sqrt()) as i32 }
    }
    /// Something the rotation reads changed while the player waits. If the next look is a known one, it stays that; if the
    /// player sleeps until a line can open, the first of the looks that nobody simulates comes a reaction later at most.
    fn poke(&mut self) { if self.gcd <= self.now && !self.next_known { let k = self.residual(); self.look = self.look.min(self.now + k); self.next_known = true } }
    fn features(&self) -> [f32; NX] {
        let mut x = [0f32; NX];
        for i in 0..NT { x[i] = (self.t[i] - self.now) as f32 * 1e-6 }
        x[F_SWING] = (self.swing - self.now) as f32 * 1e-6;
        x[F_AGO] = (self.last_swing - self.now) as f32 * 1e-6;
        x[F_TIME] = -self.now as f32 * 1e-6;
        x[F_GCD] = (self.gcd - self.now) as f32 * 1e-6;
        x[F_MANA] = self.mana;
        for (f, s) in [(F_EC, COMMAND), (F_ER, RIGHT), (F_EF, FURY)] { x[f] = self.copies_of(s) as f32 }
        x[F_JS] = (self.t[F_JUDGE] - self.swing) as f32 * 1e-6;
        x[F_SS] = (self.t[F_SEAL] - self.swing) as f32 * 1e-6;
        x[F_VS] = if self.t[F_VENG] > self.now { self.veng as f32 } else { 0.0 };
        let mut m = -NEVER / 2; for i in 0..self.f.buffs.len().min(NBUF) { if self.b_n[i] > 0 { m = m.max(self.b_exp[i]) } } x[F_BUFF] = (m - self.now) as f32 * 1e-6;
        x
    }
    fn use_items(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        let f = self.f;
        let mut next = NEVER;
        for i in 0..f.uses.len() {
            if self.u_ready[i] <= self.now {
                let u = &f.uses[i];
                if u.cat == CAT_POT && self.t[F_POT] > self.now { self.u_ready[i] = self.t[F_POT]; next = next.min(self.t[F_POT]); continue }
                self.u_ready[i] = self.now + u.cd;
                if u.cat == CAT_POT { self.t[F_POT] = self.now + u.catcd } else if u.cat != 0 { for k in 0..f.uses.len() { if k != i && f.uses[k].cat == u.cat { self.u_ready[k] = self.u_ready[k].max(self.now + u.catcd) } } }
                det.use_n[i] += 1;
                if LOG && u.from == 0.0 { self.say(log, format!("Used {}", u.name)) }
                if let Some(b) = u.buff { self.gain(b, log) }
                if let Some(st) = u.stack { if st.every > 0 { let e = self.b_exp[u.buff.unwrap()]; self.add_stack(st.buff, e); self.recalc(); self.stack_next = self.now + st.every; self.aux = self.aux.min(self.stack_next) } }
                for a in &u.act { self.act(a, usize::MAX, false, det, log) }
            }
            next = next.min(self.u_ready[i]);
        }
        self.u_next = next;
    }
    /// Nothing to press for the next `n` seconds: time for an explosive. True if the throw takes a moment.
    fn throw(&mut self, n: f32, det: &mut Detail, log: &mut Vec<LogLine>) -> bool {
        let f = self.f;
        let Some(k) = (0..f.bombs.len()).find(|&k| self.bomb[k] <= self.now) else { return false };
        let b = f.bombs[k];
        // at least half of the throw has to fit
        if n < b.cast as f32 * 0.55e-6 { return false }
        for j in 0..f.bombs.len() { self.bomb[j] = if j == k { self.now + b.cd } else { self.bomb[j].max(self.now + b.wait) } }
        self.bomb_at = (0..f.bombs.len()).map(|j| self.bomb[j]).min().unwrap();
        det.casts[A_BOMB] += 1;
        let d = if self.rx.f() < self.dv.omiss { det.avoided[A_BOMB] += 1; 0.0 } else {
            let crit = self.rx.f() < self.dv.scrit;
            if crit { det.crits[A_BOMB] += 1; self.crits += 1 } else { det.hits[A_BOMB] += 1 }
            (b.min + (b.max - b.min) * self.rx.f()) * self.f.cursed * if crit { 1.5 } else { 1.0 }
        };
        self.avenge(det);
        self.dmg[A_BOMB] += d;
        if LOG { self.say(log, format!("Explosive {d:.0}")) }
        if b.cast == 0 { return false }
        self.gcd = self.now + b.cast;
        if self.swing < self.gcd { self.swing = self.gcd }
        self.look = self.gcd;
        true
    }
    fn judge(&mut self, swift: bool, det: &mut Detail, log: &mut Vec<LogLine>) {
        let f = self.f;
        let s = self.up();
        if !swift { self.pay(f.c_judge, det); self.t[F_JUDGE] = self.now + f.judge_cd + self.delay(f.late_judge); det.judges += 1 } else { self.t[F_SWIFT] = self.now + f.swift_cd; det.swifts += 1 }
        let (land, kind) = match s {
            COMMAND => { let j = f.joc; (self.cast(A_JOC, &j, Roll::Miss, 0.0, det, log), SPECIAL) }
            RIGHT => { let j = f.jor; (self.cast(A_JOR, &j, Roll::Shot, 0.0, det, log), FAR) }
            FURY => { let j = f.jof; (self.cast(A_JOF, &j, Roll::Shot, 0.0, det, log), FAR) }
            _ => {
                if self.t[F_CRUSADER] <= self.now { self.since[1] = self.now }
                self.t[F_CRUSADER] = self.now + f.crusader_dur;
                self.jow |= f.own_jow;
                if f.crusader > 0.0 && self.judged == 0 { self.judged = 1; self.refresh() }
                if LOG { self.say(log, format!("Judgement of {}", if f.crusader > 0.0 { "the Crusader" } else if f.own_jow { "Wisdom" } else { "Light" })) }
                (false, 0)
            }
        };
        self.procs(if swift { CASTS } else { VERDICT | CASTS }, false, det, log);
        if land { self.landed(kind, true, kind == SPECIAL, false, det, log) }
        if f.refund > 0.0 && self.rx.f() < f.refund_p { self.gain_mana(f.refund * f.c_seal[s]) }
        if f.wild_sky > 0 { self.t[F_STRIKE] -= f.wild_sky }
        self.avenge(det);
    }

    /// The rotation's turn. During the global cooldown it only has eyes for what does not need it.
    fn act_now(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        self.react = self.reaction();
        let f = self.f;
        loop {
            self.sync();
            if self.now >= self.u_next && self.gcd <= self.now { self.use_items(det, log) }
            self.credit_mana();
            let x = self.features();
            let a = if self.queued_at <= self.now { self.queued } else {
                det.looks += 1;
                match f.prog.split().look(state(self.up(), self.favor), &x) {
                    Ok(a) => a,
                    Err(n) => {
                        // what was pressed early is no longer wanted
                        self.queued_at = NEVER;
                        if self.gcd > self.now { self.look = self.gcd; return }
                        if self.now >= self.bomb_at && self.throw(n, det, log) { return }
                        return self.idle(n, det)
                    }
                }
            };
            let a = if f.slips { self.slip(a) } else { a };
            let at = match a { Action::Judge => F_JUDGE, Action::Strike => F_STRIKE, Action::Consecration => F_CONS, Action::Shock => F_SHOCK, Action::Exorcism => F_EXO, Action::Hammer => F_HAMMER, _ => NT };
            // pressed inside the queue window: it goes off as its cooldown ends, unless a look before then finds better
            if at < NT && self.t[at] > self.now { self.queued = a; self.queued_at = self.t[at]; self.look = self.t[at].min(self.now + self.react); self.next_known = true; return }
            self.queued_at = NEVER;
            let mut gcd = self.dv.gcd;
            let seal = |s: usize, me: &mut Self, det: &mut Detail, log: &mut Vec<LogLine>| -> bool {
                // the player takes a moment to see that it is time for another seal
                if f.late_seal > 0 && !me.saw { me.saw = true; me.late = me.now + me.delay(f.late_seal) }
                if me.saw && me.now < me.late { me.look = me.late; return false }
                me.saw = false;
                me.pay(f.c_seal[s], det);
                me.procs(CASTS, false, det, log);
                if me.up() != NONE { det.seal_up += (me.now - me.since[0]) as f64 * 1e-6 } else { det.seal_up += (me.t[F_SEAL] - me.since[0]).max(0) as f64 * 1e-6 }
                me.since[0] = me.now;
                me.seal = s;
                me.t[F_SEAL] = me.now + f.seal_dur;
                det.seals[s] += 1;
                if LOG { me.say(log, format!("{}  [mana {:.0}]", SEALS[s], me.mana)) }
                true
            };
            match a {
                Action::Pool => return self.idle(0.0, det),
                Action::Judge => { self.judge(false, det, log); continue }
                Action::Swift => { self.judge(true, det, log); continue }
                Action::Favor => { self.pay(f.c_favor, det); self.favor = true; self.t[F_FAVOR] = self.now + f.favor_cd; det.favors += 1; if LOG { self.say(log, "Divine Favor".into()) } continue }
                Action::Potion => { let (a, b) = f.potion.unwrap(); let m = a + (b - a) * self.rx.f(); self.gain_mana(m); self.t[F_POT] = self.now + 120 * S1; det.potions += 1; if LOG { self.say(log, "Mana potion".into()) } continue }
                Action::Rune => { let (a, b) = f.rune.unwrap(); let m = a + (b - a) * self.rx.f(); self.gain_mana(m); self.t[F_RUNE] = self.now + 120 * S1; det.runes += 1; if LOG { self.say(log, "Rune".into()) } continue }
                Action::Command => if !seal(COMMAND, self, det, log) { return },
                Action::Righteousness => if !seal(RIGHT, self, det, log) { return },
                Action::Crusader => if !seal(ASSIGNED, self, det, log) { return },
                Action::Fury => if !seal(FURY, self, det, log) { return },
                Action::Strike => {
                    let s = f.strike;
                    self.pay(s.cost, det);
                    self.t[F_STRIKE] = self.now + s.cd;
                    let done = (s.base * (1.0 + s.var * (self.rx.f() - 0.5)) + self.weapon() + self.dv.ap / 14.0 * f.norm + s.sp * self.dv.sp) * s.x;
                    if self.holy(A_STRIKE, done, s.sp, Roll::Strike, s.crit, det, log) {
                        if f.env.arbiter && self.t[F_CRUSADER] > self.now { self.t[F_CRUSADER] = self.now + f.crusader_dur }
                        self.landed(SPECIAL, true, true, false, det, log)
                    }
                    self.avenge(det);
                    // a melee ability's global cooldown knows no haste
                    gcd = 1_500_000;
                }
                Action::Consecration => {
                    det.casts[A_CONS] += 1;
                    self.pay(f.cons.cost, det);
                    self.t[F_CONS] = self.now + f.cons.cd;
                    if self.cons_left > 0 && self.cons_next <= self.now { self.tick(det, log) }
                    self.cons_left = f.cons_ticks;
                    self.cons_next = self.now + S1;
                    self.mark = self.now + f.cons_ticks * S1 + 600_000;
                    if LOG { self.say(log, format!("Consecration cast  [mana {:.0}]", self.mana)) }
                    self.procs(CASTS, false, det, log);
                    if self.rs.f() >= self.dv.smiss { self.landed(GROUND, true, false, false, det, log) }
                }
                Action::Shock => {
                    let s = f.shock;
                    self.pay(s.cost, det);
                    self.t[F_SHOCK] = self.now + s.cd;
                    let more = if self.favor { 1.0 } else { 0.0 };
                    self.favor = false;
                    self.procs(CASTS, false, det, log);
                    if self.cast(A_SHOCK, &s, Roll::Spell, more, det, log) { self.landed(MAGIC, true, false, false, det, log) }
                    self.avenge(det);
                }
                Action::Exorcism => { let s = f.exo; self.pay(s.cost, det); self.t[F_EXO] = self.now + s.cd; self.procs(CASTS, false, det, log); if self.cast(A_EXO, &s, Roll::Spell, 0.0, det, log) { self.landed(MAGIC, true, false, false, det, log) } self.avenge(det) }
                Action::Hammer => {
                    let s = f.hammer;
                    self.pay(s.cost, det);
                    self.t[F_HAMMER] = self.now + s.cd;
                    if self.cast(A_HAMMER, &s, Roll::Shot, 0.0, det, log) { self.landed(FAR, true, false, false, det, log) }
                    self.avenge(det);
                    gcd = self.dv.hammer_gcd;
                    // the swing timer stands still during the cast
                    self.swing += self.dv.cast;
                }
            }
            self.gcd = self.now + gcd + self.delay(f.gap);
            // Judgement does not wait for the global cooldown
            let j = self.t[F_JUDGE].max(self.now + self.react);
            self.look = j.min(self.gcd);
            self.blocked = false;
            return;
        }
    }
    /// Nothing to press: sleep until a line can open. The looks in between find nothing, so only the first one after
    /// the opening is simulated.
    fn idle(&mut self, n: f32, det: &mut Detail) {
        det.idles += 1;
        self.blocked = self.mana < self.f.prog.mana_top;
        let mut open = self.now.saturating_add((n.max(0.0) * 1e6).min(9e8) as i32);
        open = open.min(self.u_next.max(self.now));
        let next = self.now + self.react;
        self.next_known = next >= open;
        self.look = if self.next_known { next } else { let k = self.residual(); open.saturating_add(k) };
    }

    fn fight(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        loop {
            let next = self.swing.min(self.look).min(self.aux).min(self.cons_next);
            if next > self.end { break }
            self.now = next;
            self.sync();
            if self.aux == next { self.expire(det, log) }
            else if self.cons_next == next { self.tick(det, log) }
            else if self.swing == next { self.last_swing = next; self.swing = next + self.dv.swing; self.swing(A_WHITE, det, log) }
            else { self.act_now(det, log) }
        }
        self.now = self.end;
        self.credit_mana();
        det.mana_end += self.mana as f64;
        det.seal_up += (self.end.min(self.t[F_SEAL]) - self.since[0]).max(0) as f64 * 1e-6;
        if self.since[1] < NEVER { det.crusader_up += (self.end.min(self.t[F_CRUSADER]) - self.since[1]).max(0) as f64 * 1e-6 }
        det.vengeance += self.veng as f64 * (self.end.min(self.t[F_VENG]) - self.veng_at).max(0) as f64 * 1e-6;
        for i in 0..self.f.buffs.len().min(NBUF) { if self.b_n[i] > 0 { det.buff_up[i] += (self.end - self.b_from[i]) as f64 * 1e-6 } }
        if LOG { log.sort_by(|a, b| a.t.total_cmp(&b.t)) }
    }
}
pub(crate) fn add(d: &mut Dyn, b: &crate::stats::BuffDelta, n: u32) {
    if n == 0 { return }
    let k = n as f32;
    d.ap += b.ap * k; d.sp += b.sp * k; d.crit += b.crit * k; d.scrit += b.scrit * k; d.hit += b.hit * k; d.shit += b.shit * k; d.exp += b.exp * k; d.arp += b.arp * k; d.phys += b.phys * k; d.armor += b.armor * k;
    for _ in 0..n { d.haste *= b.haste; d.chaste *= b.chaste }
}
#[inline(always)]
pub(crate) fn active(d: &Dyn) -> bool { d.ap != 0.0 || d.sp != 0.0 || d.crit != 0.0 || d.scrit != 0.0 || d.haste != 1.0 || d.chaste != 1.0 || d.arp != 0.0 || d.armor != 0.0 || d.hit != 0.0 || d.shit != 0.0 || d.phys != 0.0 || d.exp != 0.0 }
