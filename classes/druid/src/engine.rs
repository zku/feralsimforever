//! The fight. One iteration is a single pass over a few integer timers (microseconds): the next swing, the next look
//! at the rotation and, only when temporary effects exist, dot ticks and buff edges.
//!
//! Two modes share this code:
//! * `EXACT` rolls every hit, for the DPS distribution, the breakdown and the log.
//! * otherwise only the rolls that change the fight's course (did the builder land, did it crit, did Omen proc) are
//!   made and every hit adds its expected damage. The mean is the same, by the tower rule, with a fraction of the
//!   variance and of the random numbers. Gear comparisons use this.
use crate::apl::*;
use crate::stats::{us, Fighter, PAct, CAT_POT, CAT_TEA};

pub const A_WHITE: usize = 0;
pub const A_WF: usize = 1;
pub const A_SHRED: usize = 2;
pub const A_CLAW: usize = 3;
pub const A_RAKE: usize = 4;
pub const A_RAKE_T: usize = 5;
pub const A_RIP: usize = 6;
pub const A_BITE: usize = 7;
pub const A_RAVAGE: usize = 8;
pub const A_PROC: usize = 9;
pub const A_EXTRA: usize = 10;
pub const A_BOMB: usize = 11;
pub const NA: usize = 12;
pub const ANAME: [&str; NA] = ["Auto attack", "Windfury Totem", "Shred", "Claw", "Rake (hit)", "Rake (bleed)", "Rip", "Ferocious Bite", "Ravage", "Item procs", "Extra attacks", "Explosives"];
pub const NBOMB: usize = 3;

pub(crate) const S1: i32 = 1_000_000;
pub(crate) const NEVER: i32 = i32::MAX / 2;
/// A queued cast lands a hair after the cooldown ends, never at the same instant. Without this, a chain of casts sits
/// exactly on thresholds such as "4 s of Rip left" and falls on the wrong side of them.
pub(crate) const GCD: i32 = S1 + 1;
/// what changing weapons in a fight takes
pub(crate) const SWAP: i32 = 1_500_000;
/// Omen of Clarity: 2 procs per minute on the paw's 1.0 s, out of 65536
pub(crate) const OMEN16: u32 = 2185;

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

/// Everything a hit needs, for one combination of armor and temporary effects.
#[derive(Clone, Copy, Default)]
pub(crate) struct Derived {
    pub(crate) swing: i32,
    // 20-bit thresholds on the attack roll, 16-bit on crit
    pub(crate) w_miss: u32, pub(crate) w_avoid: u32, pub(crate) w_glance: u32, pub(crate) w_crit: u32, pub(crate) s_miss: u32, pub(crate) s_avoid: u32, pub(crate) s_crit: u32, /// crit roll of Shred, Claw, Ravage and Windfury: from the front a blocked weapon hit cannot crit
    pub(crate) b_crit: u32,
    pub(crate) armor: f32, pub(crate) ap: f32, pub(crate) crit: f32,
    // expected damage per use
    pub(crate) white: f32, pub(crate) wf_white: f32, pub(crate) wf_spec: f32,
    pub(crate) shred: [f32; 2], pub(crate) claw: [f32; 2], pub(crate) ravage: [f32; 2], pub(crate) rake: [f32; 2], pub(crate) rake_t: f32, pub(crate) rip_b: f32, pub(crate) rip_cp: f32, pub(crate) rip_ap: f32,
    pub(crate) bite0: [f32; 2], pub(crate) bite_cp: [f32; 2], pub(crate) bite_en: [f32; 2],
    pub(crate) phys_proc: f32,
}

pub(crate) const T20: f32 = 1048576.0;
pub(crate) const T16: f32 = 65536.0;

#[derive(Clone, Copy, Default)]
pub(crate) struct Dyn { pub(crate) ap: f32, pub(crate) paw: f32, pub(crate) crit: f32, pub(crate) hit: f32, pub(crate) exp: f32, pub(crate) haste: f32, pub(crate) arp: f32, pub(crate) phys: f32, pub(crate) armor: f32 }

pub(crate) fn derive(f: &Fighter, d: &Dyn, boss_armor: f32) -> Derived {
    let ap = f.ap + d.ap;
    let crit = (f.crit + d.crit).clamp(0.0, 1.0);
    let sk = 15.0 - f.skill;
    let miss = ((if sk > 10.0 { 0.05 + sk * 0.002 } else { 0.05 + sk * 0.001 }) - f.hit - d.hit).max(0.0);
    let exp = f.exp + d.exp;
    let dodge = (0.05 + sk * 0.001 - exp).max(0.0);
    let parry = if f.behind { 0.0 } else { (0.14 - exp).max(0.0) };
    let avoid = miss + dodge + parry;
    let glance = 0.4;
    let gmul = ((1.3 - 0.05 * sk).clamp(0.01, 0.91) + (1.2 - 0.03 * sk).clamp(0.2, 0.99)) * 0.5;
    // bosses block 5% from the front; the block takes nothing off, but the hit cannot crit
    let block = if f.behind { 0.0 } else { 0.05 };
    let wcrit = crit.min((1.0 - avoid - glance - block).max(0.0));
    let bcrit = crit * (1.0 - block / (1.0 - avoid));
    let a = (boss_armor - d.armor - f.arp - d.arp).max(0.0);
    let arm = (1.0 - a / (a + 5500.0)).max(0.25);
    let land = 1.0 - avoid;
    let cm = f.crit_mult;
    let phys = f.phys + d.phys;
    let wavg = (f.wmin + f.wmax) * 0.5 + d.paw + ap / 14.0;
    let hit = |base: f32, m: f32| (base * m * f.dmg + f.goa) * arm;
    let white = hit(wavg + phys, 1.0) * (land - glance - wcrit + glance * gmul + 2.0 * wcrit);
    let wf_hit = hit(wavg + f.k.windfury_ap / 14.0 + phys, 1.0);
    let wf = wf_hit * land * (1.0 + bcrit);
    let sc = land * (1.0 + (cm - 1.0) * crit);
    let bc = land * (1.0 + (cm - 1.0) * bcrit);
    let two = |g: &dyn Fn(f32) -> f32| [g(1.0), g(f.rt)];
    let tick = 1.0 + (cm - 1.0) * crit;
    Derived {
        swing: (1e6 / (f.haste * d.haste) as f64) as i32,
        w_miss: (miss * T20) as u32, w_avoid: (avoid * T20) as u32, w_glance: ((avoid + glance) * T20) as u32, w_crit: ((avoid + glance + wcrit) * T20) as u32,
        s_miss: (miss * T20) as u32, s_avoid: (avoid * T20) as u32, s_crit: (crit * T16) as u32, b_crit: (bcrit * T16) as u32,
        armor: arm, ap, crit,
        white, wf_white: 0.2 * land * wf, wf_spec: 0.2 * wf,
        shred: two(&|r| hit((wavg + f.k.shred_add) * f.k.shred_x * r + phys, f.sf) * bc),
        claw: two(&|r| hit((wavg + f.k.claw_add) * f.k.claw_x * r + phys, f.sf) * bc),
        ravage: two(&|r| hit((wavg + f.k.ravage_add) * f.k.ravage_x * r + phys, 1.0) * (1.0 - miss) * (1.0 + (cm - 1.0) * crit)),
        rake: two(&|r| (((f.k.rake_hit + f.k.rake_hit_ap * ap) * r + phys) * f.dmg * f.sf + f.goa) * sc),
        rake_t: (f.k.rake_tick + f.k.rake_tick_ap * ap) * f.rt * f.dmg * f.sf * f.gen * tick,
        rip_b: f.k.rip_tick * f.rt * f.dmg * f.gen * tick, rip_cp: f.k.rip_cp * f.rt * f.dmg * f.gen * tick, rip_ap: f.k.rip_ap * ap * f.rt * f.dmg * f.gen * tick,
        bite0: two(&|r| (((f.bite_lo + f.bite_hi) * 0.5 * r + phys) * f.dmg + f.goa) * arm * sc),
        bite_cp: two(&|r| (f.bite_cp + f.k.bite_ap * ap) * r * f.dmg * arm * sc),
        bite_en: two(&|r| f.bite_energy * r * f.dmg * arm * sc),
        phys_proc: f.dmg * arm,
    }
}

#[derive(Clone, Default)]
pub struct Detail {
    pub casts: [u64; NA], pub hits: [u64; NA], pub crits: [u64; NA], pub avoided: [u64; NA], pub glances: [u64; NA],
    pub looks: u64, pub idles: u64, pub shorts: u64, pub polls: u64, pub shifts: u64, pub ffs: u64, pub innervates: u64, pub omens: u64, pub teas: u64, pub potions: u64, pub runes: u64,
    pub energy_spent: f64, pub energy_wasted: f64, pub mana_end: f64, pub cp_wasted: u64, pub oom_us: u64,
    pub rip_up: f64, pub rake_up: f64, pub buff_up: Vec<f64>, pub proc_n: Vec<u64>, pub proc_dmg: Vec<f64>, pub use_n: Vec<u64>,
    pub rip_cp: [u64; 6], pub bite_cp: [u64; 6],
}

impl crate::work::Part for Detail {
    fn put(&self, o: &mut Vec<f64>) {
        macro_rules! arr { ($($f:ident)*) => { $( o.extend(self.$f.iter().map(|x| *x as f64)); )* } }
        macro_rules! vecs { ($($f:ident)*) => { $( o.push(self.$f.len() as f64); o.extend(self.$f.iter().map(|x| *x as f64)); )* } }
        macro_rules! num { ($($f:ident)*) => { $( o.push(self.$f as f64); )* } }
        arr!(casts hits crits avoided glances rip_cp bite_cp);
        vecs!(buff_up proc_n proc_dmg use_n);
        num!(looks idles shorts polls shifts ffs innervates omens teas potions runes energy_spent energy_wasted mana_end cp_wasted oom_us rip_up rake_up);
    }
    fn get(i: &mut std::slice::Iter<f64>) -> Detail {
        let mut d = Detail::default();
        let mut one = || *i.next().unwrap_or(&0.0);
        macro_rules! arr { ($($f:ident)*) => { $( for x in d.$f.iter_mut() { *x = one() as _ } )* } }
        macro_rules! vecs { ($($f:ident)*) => { $( let n = one() as usize; d.$f = (0..n).map(|_| one() as _).collect(); )* } }
        macro_rules! num { ($($f:ident)*) => { $( d.$f = one() as _; )* } }
        arr!(casts hits crits avoided glances rip_cp bite_cp);
        vecs!(buff_up proc_n proc_dmg use_n);
        num!(looks idles shorts polls shifts ffs innervates omens teas potions runes energy_spent energy_wasted mana_end cp_wasted oom_us rip_up rake_up);
        d
    }
}
impl Detail {
    /// Per fight, for the page.
    pub fn info(&self, nf: f64, dur: f64) -> serde_json::Value {
        serde_json::json!({"shifts": self.shifts as f64 / nf, "omen": self.omens as f64 / nf, "innervates": self.innervates as f64 / nf, "ff": self.ffs as f64 / nf, "mana_end": self.mana_end / nf, "wasted_energy": self.energy_wasted / nf, "wasted_cp": self.cp_wasted as f64 / nf, "rip_up": self.rip_up / nf / dur, "rake_up": self.rake_up / nf / dur, "teas": self.teas as f64 / nf, "potions": self.potions as f64 / nf, "runes": self.runes as f64 / nf, "duration": dur})
    }
    pub fn add(&mut self, o: &Detail) {
        macro_rules! arr { ($($f:ident)*) => { $( for (a, b) in self.$f.iter_mut().zip(&o.$f) { *a += *b } )* } }
        macro_rules! vecs { ($($f:ident)*) => { $( if self.$f.is_empty() { self.$f = o.$f.clone() } else { for (a, b) in self.$f.iter_mut().zip(&o.$f) { *a += *b } } )* } }
        macro_rules! num { ($($f:ident)*) => { $( self.$f += o.$f; )* } }
        arr!(casts hits crits avoided glances rip_cp bite_cp);
        vecs!(buff_up proc_n proc_dmg use_n);
        num!(looks idles shorts polls shifts ffs innervates omens teas potions runes energy_spent energy_wasted mana_end cp_wasted oom_us rip_up rake_up);
    }
}

/// A fighter with its derived tables ready; cheap to build, shared by all threads.
pub struct Ready<'a> {
    pub f: &'a Fighter,
    /// [sunder stacks 0..=5][faerie fire]
    pub(crate) table: [[Derived; 2]; 6],
    /// chance out of 2048 that a Windfury strike lands and draws Judgement of Wisdom
    pub(crate) wf_jow: u32,
}
pub(crate) const NBUF: usize = 24;

pub struct LogLine { pub t: f32, pub msg: String }

impl<'a> Ready<'a> {
    pub fn new(f: &'a Fighter) -> Ready<'a> {
        let base = Dyn { haste: 1.0, ..Default::default() };
        let mut table = [[Derived::default(); 2]; 6];
        for s in 0..6 { for ff in 0..2 { table[s][ff] = derive(f, &base, f.armor - f.armor_static - f.k.sunder * s as f32 - f.k.faerie_fire * ff as f32) } }
        let wf_jow = ((1.0 - table[0][0].s_avoid as f32 / T20) * 1024.0) as u32;
        Ready { f, table, wf_jow }
    }
    /// Expected-damage iterations `from..to` of the seed; returns the per-iteration DPS through `out`.
    pub fn fast(&self, seed: u64, from: u64, to: u64, mut out: impl FnMut(u64, f32)) {
        let mut d = Detail::default();
        let mut l = vec![];
        if self.f.dynamic { for i in from..to { let (dmg, t) = self.run::<false, true, false>(seed, i, &mut d, &mut l); out(i, dmg.iter().sum::<f32>() / t) } }
        else { for i in from..to { let (dmg, t) = self.run::<false, false, false>(seed, i, &mut d, &mut l); out(i, dmg.iter().sum::<f32>() / t) } }
    }
    /// Expected-damage iterations with the split by ability.
    pub fn fast_split(&self, seed: u64, from: u64, to: u64, by: &mut [f64; NA]) {
        let mut d = Detail::default();
        let mut l = vec![];
        for i in from..to { let (dmg, t) = if self.f.dynamic { self.run::<false, true, false>(seed, i, &mut d, &mut l) } else { self.run::<false, false, false>(seed, i, &mut d, &mut l) }; for k in 0..NA { by[k] += (dmg[k] / t) as f64 } }
    }
    /// Fully rolled iterations with every counter.
    pub fn exact(&self, seed: u64, from: u64, to: u64, d: &mut Detail, by: &mut [f64; NA], mut out: impl FnMut(f32)) {
        if d.buff_up.is_empty() { d.buff_up = vec![0.0; self.f.buffs.len()]; d.proc_n = vec![0; self.f.procs.len()]; d.proc_dmg = vec![0.0; self.f.procs.len()]; d.use_n = vec![0; self.f.uses.len()] }
        let mut l = vec![];
        for i in from..to { let (dmg, t) = self.run::<true, true, false>(seed, i, d, &mut l); let mut s = 0.0; for k in 0..NA { by[k] += (dmg[k] / t) as f64; s += dmg[k] } out(s / t) }
    }
    /// Expected-damage iterations, 16 fights at a time. Calls `out` with the mean DPS of each batch.
    pub fn batches(&self, seed: u64, from: u64, to: u64, mut out: impl FnMut(u64, f32)) {
        let mut l = crate::lanes::Lanes::new(self, to - from);
        for b in from..to { let d = l.run(seed, b); out(b, d.iter().sum::<f32>() / 16.0) }
    }
    pub fn log(&self, seed: u64, i: u64) -> (f32, Vec<LogLine>) {
        let mut d = Detail { buff_up: vec![0.0; self.f.buffs.len()], proc_n: vec![0; self.f.procs.len()], proc_dmg: vec![0.0; self.f.procs.len()], use_n: vec![0; self.f.uses.len()], ..Default::default() };
        let mut l = vec![];
        let (dmg, t) = self.run::<true, true, true>(seed, i, &mut d, &mut l);
        (dmg.iter().sum::<f32>() / t, l)
    }

    #[inline(always)]
    fn run<const EXACT: bool, const DYN: bool, const LOG: bool>(&self, seed: u64, iter: u64, det: &mut Detail, log: &mut Vec<LogLine>) -> ([f32; NA], f32) {
        let mut s = Sim::<EXACT, DYN, LOG>::new(self, seed, iter);
        s.fight(det, log);
        (s.dmg, s.end as f32 * 1e-6)
    }
}

struct Sim<'a, const EXACT: bool, const DYN: bool, const LOG: bool> {
    f: &'a Fighter, r: &'a Ready<'a>,
    dv: Derived,
    end: i32,
    now: i32,
    swing: i32, look: i32,
    // energy
    energy: f32, e_tick: i32, e_phase: i32,
    cp: u32,
    // mana
    mana: f32, m_at: i32, fsr: i32, inn_until: i32, mana_blocked: bool,
    /// auras and cooldowns by absolute time, indexed by the rotation's timer features
    t: [i32; NT],
    rip_cp: u32, cc: i32, omen: i32, wf: i32,
    bounty: i32, bounty_tick: i32,
    poised: bool, stealth: bool, human: bool,
    react: i32,
    // mistakes: how late the running bleeds' end is noticed, and whether they are put up again too early
    late_rip: i32, late_rake: i32, early_rip: bool, early_rake: bool,
    gcd: i32,
    queued: Action, queued_at: i32,
    // armor phase
    stacks: usize, armor_next: i32, ff_on: usize,
    // dynamic part
    rip_next: i32, rake_next: i32, aux: i32,
    b_exp: [i32; NBUF], b_n: [u32; NBUF], b_from: [i32; NBUF],
    p_ready: [i32; NBUF], u_ready: [i32; NBUF], u_next: i32, stack_next: i32,
    /// when each explosive can be used again, and the first of them
    bomb: [i32; NBOMB], bomb_at: i32,
    pdot: [(i32, i32, f32, usize, i32); 8], // next tick, ticks left, damage, proc
    dy: Dyn,
    rw: Rng, rs: Rng, rr: Rng, rx: Rng,
    dmg: [f32; NA],
}

impl<'a, const EXACT: bool, const DYN: bool, const LOG: bool> Sim<'a, EXACT, DYN, LOG> {
    #[inline(always)]
    fn new(r: &'a Ready<'a>, seed: u64, i: u64) -> Self {
        let f = r.f;
        let h = mix(seed ^ i.wrapping_mul(0xd134_2543_de82_ef95));
        // the fight lengths and tick phases are spread evenly over the iterations rather than rolled
        let u = (i as f64 * 0.618_033_988_749_894_9 + (seed >> 12) as f64 * (1.0 / (1u64 << 52) as f64)).fract();
        let end = us(f.dur + f.var * (2.0 * u - 1.0)).max(S1);
        let mut rr = Rng(mix(h ^ 3));
        let ph = (rr.next() >> 48) as i32 * 100 / 65536 * 1000;
        let start = if f.sunder { 1 } else { 0 };
        let ff = f.ff_ext as usize * 0; // an external Faerie Fire is in the static armor already
        let mut t = [0; NT];
        for k in [F_RIP, F_RAKE, F_RIPDOWN, F_RAKEDOWN] { t[k] = -NEVER / 2 }
        t[F_LEFT] = end;
        t[F_FF] = if f.ff_ext { NEVER } else { -NEVER / 2 };
        if !f.tea { t[F_TEA] = NEVER } // never ready, so a rune need not wait for it
        Sim {
            f, r, dv: r.table[start][ff], end, now: 0, swing: 0, look: 0, energy: 100.0, e_tick: 0, e_phase: ph, cp: 0,
            mana: f.max_mana, m_at: 0, fsr: 0, inn_until: 0, mana_blocked: false,
            rip_cp: 0, cc: if f.cc_start { 14_000_000 } else { -1 }, omen: if f.cc_start { 9_000_000 } else { 0 }, wf: 0, t,
            bounty: 0, bounty_tick: NEVER, poised: true, stealth: f.prowl, human: false, react: 250_000, late_rip: 0, late_rake: 0, early_rip: false, early_rake: false, gcd: 0, queued: Action::Shift, queued_at: NEVER,
            stacks: start, armor_next: if f.sunder { 1_500_000 } else { NEVER }, ff_on: ff,
            rip_next: NEVER, rake_next: NEVER, aux: NEVER, b_exp: [NEVER; NBUF], b_n: [0; NBUF], b_from: [0; NBUF], p_ready: [0; NBUF], u_ready: [0; NBUF], u_next: if DYN && !f.uses.is_empty() { 0 } else { NEVER }, stack_next: NEVER, bomb: [0; NBOMB], bomb_at: if f.bombs.is_empty() { NEVER } else { 0 },
            pdot: [(NEVER, 0, 0.0, 0, S1); 8], dy: Dyn { haste: 1.0, ..Default::default() },
            rw: Rng(mix(h ^ 1)), rs: Rng(mix(h ^ 2)), rr, rx: Rng(mix(h ^ 4)), dmg: [0.0; NA],
        }
    }

    // ---- resources
    #[inline(always)]
    fn credit_energy(&mut self) -> f32 {
        let idx = (self.now + self.e_phase) / 100_000;
        let e = self.energy + (idx - self.e_tick) as f32;
        self.e_tick = idx;
        self.energy = e.min(100.0);
        e - self.energy // wasted
    }
    #[inline(always)]
    fn credit_mana(&mut self) {
        let a = self.m_at;
        let t = self.now;
        self.m_at = t;
        let mid = self.fsr.clamp(a, t);
        if self.inn_until > a {
            // Innervate: all Spirit regen while casting, times five, but not the energize share
            let i = self.inn_until.min(t);
            let rate = (self.f.mana_free - self.f.mp5_energize) * 5.0 + self.f.mp5_energize;
            self.mana += rate * (i - a) as f32 * 1e-6;
            if t > i { let m2 = self.fsr.clamp(i, t); self.mana += (self.f.mana_cast * (m2 - i) as f32 + self.f.mana_free * (t - m2) as f32) * 1e-6 }
        } else {
            self.mana += (self.f.mana_cast * (mid - a) as f32 + self.f.mana_free * (t - mid) as f32) * 1e-6;
        }
        self.mana = self.mana.min(self.f.max_mana);
    }
    #[inline(always)]
    fn spend_mana(&mut self, m: f32) { self.mana -= m; self.fsr = self.now + 5 * S1 }

    #[inline(always)]
    fn armor_step(&mut self) {
        while self.now >= self.armor_next { self.stacks += 1; self.armor_next = if self.stacks >= 5 { NEVER } else { self.armor_next + 1_500_000 } }
        self.refresh();
    }
    #[inline(always)]
    fn refresh(&mut self) {
        if DYN && self.dy_active() { self.dv = derive(self.f, &self.dy, self.f.armor - self.f.armor_static - self.f.k.sunder * self.stacks as f32 - self.f.k.faerie_fire * self.ff_on as f32) }
        else { self.dv = self.r.table[self.stacks][self.ff_on] }
    }
    #[inline(always)]
    fn dy_active(&self) -> bool { let d = &self.dy; d.ap != 0.0 || d.paw != 0.0 || d.crit != 0.0 || d.haste != 1.0 || d.arp != 0.0 || d.armor != 0.0 || d.hit != 0.0 || d.phys != 0.0 || d.exp != 0.0 }
    #[inline(always)]
    fn sync(&mut self) { if self.now >= self.armor_next { self.armor_step() } }

    // ---- temporary effects
    #[cold]
    #[inline(never)]
    fn gain(&mut self, i: usize, det: &mut Detail, log: &mut Vec<LogLine>) {
        let b = &self.f.buffs[i];
        let n0 = self.b_n[i];
        if n0 == 0 { self.b_from[i] = self.now }
        self.b_n[i] = (n0 + 1).min(b.max);
        self.b_exp[i] = self.now + b.dur;
        self.aux = self.aux.min(self.b_exp[i]);
        if LOG && n0 == 0 { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("{} gained", self.f.buff_names[i]) }) }
        let _ = &det;
        if self.b_n[i] != n0 { self.settle(det, log); self.recalc() }
        self.poke();
    }
    fn recalc(&mut self) {
        let mut d = Dyn { haste: 1.0, ..Default::default() };
        for (i, b) in self.f.buffs.iter().enumerate() {
            let n = self.b_n[i];
            if n == 0 { continue }
            let k = n as f32;
            d.ap += b.ap * k; d.paw += b.paw * k; d.crit += b.crit * k; d.hit += b.hit * k; d.exp += b.exp * k; d.arp += b.arp * k; d.phys += b.phys * k; d.armor += b.armor * k;
            for _ in 0..n { d.haste *= b.haste }
        }
        let old = self.dv.swing;
        self.dy = d;
        self.refresh();
        // a change of attack speed rescales the swing in progress
        if self.dv.swing != old && self.swing > self.now && !self.human { self.swing = self.now + ((self.swing - self.now) as i64 * self.dv.swing as i64 / old as i64) as i32 }
    }
    fn expire(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        let mut next = NEVER;
        let (mut ch, mut back) = (false, false);
        for i in 0..self.f.buffs.len().min(NBUF) {
            if self.b_n[i] > 0 && self.b_exp[i] <= self.now {
                if EXACT { det.buff_up[i] += (self.now.min(self.end) - self.b_from[i]) as f64 * 1e-6 }
                if !ch { self.settle(det, log) }
                self.b_n[i] = 0; self.b_exp[i] = NEVER; ch = true; back |= self.f.swap == Some(i);
                if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("{} faded", self.f.buff_names[i]) }) }
            }
            next = next.min(self.b_exp[i]);
        }
        if self.stack_next <= self.now {
            self.stack_next = NEVER;
            for k in 0..self.f.uses.len() { if let (Some(st), Some(b)) = (self.f.uses[k].stack, self.f.uses[k].buff) { if st.every > 0 && self.b_n[b] > 0 {
                if !ch { self.settle(det, log) }
                self.add_stack(st.buff, self.b_exp[b]);
                self.stack_next = self.now + st.every;
                ch = true;
            } } }
        }
        next = next.min(self.stack_next);
        for p in 0..self.pdot.len() {
            let (t, n, d, src, per) = self.pdot[p];
            if n > 0 && t <= self.now {
                self.dmg[A_PROC] += d;
                if EXACT && src < det.proc_dmg.len() { det.proc_dmg[src] += d as f64 }
                if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("{} tick {d:.0}", self.f.proc_names.get(src).map_or("Item", |x| x)) }) }
                self.pdot[p] = if n > 1 { (t + per, n - 1, d, src, per) } else { (NEVER, 0, 0.0, 0, S1) };
            }
            next = next.min(self.pdot[p].0);
        }
        if self.bounty_tick <= self.now {
            self.credit_energy(); self.energy = (self.energy + 4.0).min(100.0); self.poke();
            self.bounty_tick = if self.bounty_tick + S1 <= self.bounty { self.bounty_tick + S1 } else { NEVER };
        }
        next = next.min(self.bounty_tick);
        self.aux = next;
        if ch { self.recalc() }
        if back {
            // taking the real weapon costs a global cooldown and starts a new swing
            self.swing = self.now + self.dv.swing;
            self.gcd = self.gcd.max(self.now) + SWAP;
            self.look = self.gcd;
            self.queued_at = NEVER;
            if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: "Main weapon back in hand".into() }) }
        }
    }
    fn add_stack(&mut self, i: usize, exp: i32) { if self.b_n[i] == 0 { self.b_from[i] = self.now } self.b_n[i] = (self.b_n[i] + 1).min(self.f.buffs[i].max); self.b_exp[i] = exp; self.aux = self.aux.min(exp) }

    /// Item effects off a landed hit: 1 white swing, 2 druid ability, 4 Windfury strike, 8 spell.
    #[inline(always)]
    fn procs(&mut self, kind: u32, extra: bool, det: &mut Detail, log: &mut Vec<LogLine>) {
        if !DYN { return }
        if kind & 5 != 0 && self.f.bounty { if self.rx.f() < 1.0 / 60.0 { self.bounty = self.now + 5 * S1; self.bounty_tick = self.now + S1; self.aux = self.aux.min(self.bounty_tick) } }
        if kind & 7 != 0 { for u in 0..self.f.uses.len() { if let (Some(st), Some(b)) = (self.f.uses[u].stack, self.f.uses[u].buff) { if st.p > 0.0 && self.b_n[b] > 0 && self.rx.f() < st.p { let e = self.b_exp[b]; self.settle(det, log); self.add_stack(st.buff, e); self.recalc() } } } }
        if self.f.procs.is_empty() { return }
        self.proc_list(kind, extra, det, log)
    }
    #[inline(never)]
    fn proc_list(&mut self, kind: u32, extra: bool, det: &mut Detail, log: &mut Vec<LogLine>) {
        let f = self.f;
        for (i, p) in f.procs.iter().enumerate() {
            if p.mask & kind == 0 { continue }
            // plain damage with no cooldown needs no roll in expected mode
            if !EXACT && p.icd == 0 && matches!(p.act[..], [PAct::Dmg { .. }]) {
                if let PAct::Dmg { e, min, max, apc, phys } = p.act[0] { self.dmg[A_PROC] += p.p * if phys { self.phys_hit(min, max, apc) } else { e } }
                continue;
            }
            if self.now < self.p_ready[i] || self.rx.f() >= p.p { continue }
            if p.icd > 0 { self.p_ready[i] = self.now + p.icd }
            if EXACT { det.proc_n[i] += 1 }
            for a in &p.act { self.act(a, i, extra, det, log) }
        }
    }
    fn phys_hit(&self, min: f32, max: f32, apc: f32) -> f32 {
        let land = 1.0 - self.dv.s_avoid as f32 / T20;
        ((min + max) * 0.5 + apc * self.dv.ap + self.f.phys + self.dy.phys) * self.dv.phys_proc * land * (1.0 + self.dv.crit)
    }
    fn act(&mut self, a: &PAct, src: usize, extra: bool, det: &mut Detail, log: &mut Vec<LogLine>) {
        match *a {
            PAct::Dmg { e, min, max, apc, phys } => {
                let d = if !EXACT { if phys { self.phys_hit(min, max, apc) } else { e } } else {
                    let base = min + (max - min) * self.rx.f();
                    let r = self.rx.f();
                    let c = self.rx.f();
                    if phys { if r < self.dv.s_avoid as f32 / T20 { 0.0 } else { (base + apc * self.dv.ap + self.f.phys + self.dy.phys) * self.dv.phys_proc * if c < self.dv.crit { 2.0 } else { 1.0 } } }
                    else if r < (0.17 - self.f.hit).max(0.0) { 0.0 } else { base * if c < self.f.spell_crit { 1.5 } else { 1.0 } }
                };
                self.dmg[A_PROC] += d;
                if EXACT && src < det.proc_dmg.len() { det.proc_dmg[src] += d as f64 }
                if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("{} {:.0}", self.f.proc_names.get(self.f.procs.get(src).map_or(0, |p| p.src)).map_or("Item", |x| x), d) }) }
            }
            PAct::Dot { tick, n, per } => {
                // a second proc of the same effect restarts it
                let slot = (0..self.pdot.len()).find(|&k| self.pdot[k].1 > 0 && self.pdot[k].3 == src).or_else(|| (0..self.pdot.len()).find(|&k| self.pdot[k].1 == 0));
                if let Some(k) = slot { self.pdot[k] = (self.now + per, n, tick, src, per); self.aux = self.aux.min(self.now + per) }
            }
            PAct::Buff(b) => self.gain(b, det, log),
            PAct::Extra(n) => { if !extra { for _ in 0..n { self.white(A_EXTRA, true, det, log) } } }
            PAct::Mana(m) => { self.credit_mana(); self.mana = (self.mana + m).min(self.f.max_mana); self.poke() }
            PAct::Energy(e) => { self.credit_energy(); self.energy = (self.energy + e).min(100.0); self.poke() }
        }
    }

    // ---- hits
    /// Judgement of Wisdom and Omen of Clarity off a landed hit; `bits` are fresh random bits.
    #[inline(always)]
    fn on_land(&mut self, omen_bits: u32, jow_bit: bool, det: &mut Detail, log: &mut Vec<LogLine>) {
        let j = jow_bit & self.f.jow;
        self.mana += self.f.k.judgement * j as u32 as f32;
        if self.mana_blocked & j { self.poke() }
        if omen_bits < OMEN16 && self.now >= self.omen { self.omen_proc(det, log) }
    }
    #[inline(always)]
    fn omen_proc(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        self.cc = self.now + 15 * S1;
        self.omen = self.now + 10 * S1;
        self.poke();
        if EXACT { det.omens += 1 }
        if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: "Omen of Clarity: Clearcasting".into() }) }
    }
    /// Something the rotation reads changed while the player waits: the next look comes a reaction later at most.
    #[inline(always)]
    fn poke(&mut self) { if self.gcd <= self.now { let k = self.residual(); self.look = self.look.min(self.now + k) } }
    #[inline(always)]
    fn windfury(&mut self, spec: bool, bits: u32, scale: f32, det: &mut Detail, log: &mut Vec<LogLine>) {
        // a hit rolls the totem at 20%, once per 100 ms
        if !self.f.wf || self.now < self.wf { return }
        if !EXACT && spec { self.dmg[A_WF] += self.dv.wf_spec }
        if bits as f32 >= 0.2 * scale { return }
        self.wf = self.now + 100_000;
        let r = self.rx.next();
        let roll = (r & 0xFFFFF) as u32;
        if EXACT {
            det.casts[A_WF] += 1;
            if roll >= self.dv.s_avoid {
                let w = self.f.wmin + (self.f.wmax - self.f.wmin) * self.rx.f() + self.dy.paw + (self.dv.ap + self.f.k.windfury_ap) / 14.0 + self.f.phys + self.dy.phys;
                let c = ((r >> 20) & 0xFFFF) as u32;
                let crit = c < self.dv.b_crit;
                let d = (w * self.f.dmg + self.f.goa) * self.dv.armor * if crit { 2.0 } else { 1.0 };
                self.dmg[A_WF] += d;
                if crit { det.crits[A_WF] += 1 } else { det.hits[A_WF] += 1 }
                if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("Windfury strike {}{:.0}", if crit { "crit " } else { "" }, d) }) }
            } else { det.avoided[A_WF] += 1 }
        }
        if roll >= self.dv.s_avoid {
            if r >> 63 != 0 { self.on_land(u32::MAX, true, det, log) }
            self.procs(4, false, det, log);
        }
    }
    /// An auto attack in expected mode. Only Omen of Clarity is worth a branch; the rest is arithmetic on the bits of one
    /// random number: 20 land, 16 Omen, 1 Judgement of Wisdom, 16 Windfury, 11 the strike's own hit and Judgement.
    #[inline(always)]
    fn white_fast(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        let r = self.rw.next();
        let landed = (r & 0xFFFFF) as u32 >= self.dv.w_avoid;
        let wf_up = self.f.wf & (self.now >= self.wf);
        self.dmg[A_WHITE] += self.dv.white;
        self.dmg[A_WF] += if wf_up { self.dv.wf_white } else { 0.0 };
        let jow = landed & ((r >> 36) & 1 == 1) & self.f.jow;
        let wf = landed & wf_up & (((r >> 37) & 0xFFFF) < 13107);
        let jow2 = wf & self.f.jow & (((r >> 53) as u32) < self.r.wf_jow);
        self.wf = if wf { self.now + 100_000 } else { self.wf };
        self.mana += self.f.k.judgement * (jow as u32 + jow2 as u32) as f32;
        self.stealth = false;
        if landed & (((r >> 20) as u32 & 0xFFFF) < OMEN16) & (self.now >= self.omen) { self.omen_proc(det, log) }
        if self.mana_blocked & (jow | jow2) { self.poke() }
        if DYN && landed { self.procs(1, false, det, log); if wf && (r >> 53) < 1884 { self.procs(4, false, det, log) } }
    }
    #[inline(always)]
    fn white(&mut self, slot: usize, extra: bool, det: &mut Detail, log: &mut Vec<LogLine>) {
        if !EXACT && !extra && !self.human { return self.white_fast(det, log) }
        let r = self.rw.next();
        let roll = (r & 0xFFFFF) as u32;
        let landed = roll >= self.dv.w_avoid;
        if self.human { self.human_swing(slot, landed, log) }
        else if !EXACT { self.dmg[slot] += self.dv.white; if self.f.wf && self.now >= self.wf { self.dmg[A_WF] += self.dv.wf_white } }
        else {
            det.casts[slot] += 1;
            if landed {
                let mut d = ((self.f.wmin + (self.f.wmax - self.f.wmin) * self.rx.f() + self.dy.paw + self.dv.ap / 14.0 + self.f.phys + self.dy.phys) * self.f.dmg + self.f.goa) * self.dv.armor;
                let kind;
                if roll < self.dv.w_glance {
                    let sk = 15.0 - self.f.skill;
                    let (lo, hi) = ((1.3 - 0.05 * sk).clamp(0.01, 0.91), (1.2 - 0.03 * sk).clamp(0.2, 0.99));
                    d *= lo + (hi - lo) * self.rx.f(); det.glances[slot] += 1; kind = "glance ";
                } else if roll < self.dv.w_crit { d *= 2.0; det.crits[slot] += 1; kind = "crit " } else { det.hits[slot] += 1; kind = "" }
                self.dmg[slot] += d;
                if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("{} {kind}{d:.0}", ANAME[slot]) }) }
            } else { det.avoided[slot] += 1; if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("{} {}", ANAME[slot], if roll < self.dv.w_miss { "missed" } else { "dodged" }) }) } }
        }
        self.stealth = false;
        if landed {
            self.on_land((r >> 20) as u32 & 0xFFFF, (r >> 36) & 1 == 1, det, log);
            if !self.human { self.windfury(false, (r >> 37) as u32 & 0xFFFFF, T20, det, log) }
            self.procs(1, extra, det, log);
        }
    }
    #[cold]
    fn human_swing(&mut self, slot: usize, landed: bool, log: &mut Vec<LogLine>) {
        // out of Cat Form for an Innervate: the real weapon swings
        let f = self.f;
        let d = ((f.hw_min + f.hw_max) * 0.5 + f.hw_speed * f.hw_ap / 14.0 + f.phys) * f.dmg + f.goa;
        let crit = (self.dv.crit - 0.06).max(0.0);
        if !EXACT { self.dmg[slot] += d * self.dv.armor * (0.55 - self.dv.w_avoid as f32 / T20 + 0.4 * 0.65 + crit) } else if landed {
            let d = d * self.dv.armor * (0.6 + 0.4 * 0.65 + crit);
            self.dmg[slot] += d;
            if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("{} {d:.0}", ANAME[slot]) }) }
        }
    }

    /// An energy ability's cost: returns what was paid.
    #[inline(always)]
    fn pay(&mut self, cost: f32, det: &mut Detail) -> f32 {
        let c = if self.cc > self.now { self.cc = -1; 0.0 } else if self.poised { self.poised = false; cost - 10.0 } else { cost };
        self.energy -= c;
        if EXACT { det.energy_spent += c as f64 }
        c
    }
    #[inline(always)]
    fn bleeding(&self) -> usize { (self.f.bleed_active || self.t[F_RIP] > self.now || self.t[F_RAKE] > self.now) as usize }

    #[inline(always)]
    fn builder(&mut self, a: usize, cost: f32, e: f32, det: &mut Detail, log: &mut Vec<LogLine>) -> bool {
        let bl = self.bleeding();
        let paid = self.pay(cost, det);
        let r = self.rs.next();
        let roll = (r & 0xFFFFF) as u32;
        // Ravage cannot be dodged
        let landed = roll >= if a == A_RAVAGE { self.dv.s_miss } else { self.dv.s_avoid };
        let crit = ((r >> 20) as u32 & 0xFFFF) < if a == A_RAKE { self.dv.s_crit } else { self.dv.b_crit };
        if !EXACT { self.dmg[a] += e } else {
            det.casts[a] += 1;
            if landed {
                let w = self.f.wmin + (self.f.wmax - self.f.wmin) * self.rx.f() + self.dy.paw + self.dv.ap / 14.0;
                let rt = if bl == 1 { self.f.rt } else { 1.0 };
                let ph = self.f.phys + self.dy.phys;
                let mut d = match a {
                    A_SHRED => (((w + self.f.k.shred_add) * self.f.k.shred_x * rt + ph) * self.f.dmg * self.f.sf + self.f.goa) * self.dv.armor,
                    A_CLAW => (((w + self.f.k.claw_add) * self.f.k.claw_x * rt + ph) * self.f.dmg * self.f.sf + self.f.goa) * self.dv.armor,
                    A_RAVAGE => (((w + self.f.k.ravage_add) * self.f.k.ravage_x * rt + ph) * self.f.dmg + self.f.goa) * self.dv.armor,
                    _ => ((self.f.k.rake_hit + self.f.k.rake_hit_ap * self.dv.ap) * rt + ph) * self.f.dmg * self.f.sf + self.f.goa,
                };
                if crit { d *= self.f.crit_mult; det.crits[a] += 1 } else { det.hits[a] += 1 }
                self.dmg[a] += d;
                if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("{} {}{d:.0}  [energy {:.0}, cp {}]", ANAME[a], if crit { "crit " } else { "" }, self.energy, (self.cp + 1).min(5)) }) }
            } else { det.avoided[a] += 1; if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("{} avoided", ANAME[a]) }) } }
        }
        if landed {
            let bf = crit && match self.f.bf { 0 => false, 1 => (r >> 36) & 1 == 1, _ => true };
            let n = self.cp + 1 + bf as u32;
            if EXACT && n > 5 { det.cp_wasted += (n - 5) as u64 }
            self.cp = n.min(5);
            // Blood Frenzy's extra point belongs in the line just written
            if LOG && bf { if let Some(l) = log.last_mut() { if let Some(i) = l.msg.rfind(", cp ") { l.msg.truncate(i); l.msg += &format!(", cp {}]", self.cp) } } }
            self.special_land(r, det, log);
        } else { self.energy = (self.energy + paid * 0.8).min(100.0) }
        landed
    }
    #[inline(always)]
    fn special_land(&mut self, r: u64, det: &mut Detail, log: &mut Vec<LogLine>) {
        self.on_land((r >> 37) as u32 & 0xFFFF, (r >> 53) & 1 == 1, det, log);
        self.windfury(true, (r >> 54) as u32, 1024.0, det, log);
        self.procs(2, false, det, log);
    }

    #[inline(always)]
    fn rip_tick(&self) -> f32 { self.dv.rip_b + self.dv.rip_cp * self.rip_cp as f32 + self.dv.rip_ap * self.rip_cp.min(4) as f32 }
    /// Pays out the bleed ticks up to now. Ticks change nothing but the damage done, so they are only counted when the
    /// damage per tick is about to change: at a new application, a buff edge or the end of the fight.
    #[inline(always)]
    fn settle(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        let last = self.t[F_RIP].min(self.now);
        if self.rip_next <= last { let n = (last - self.rip_next) / (2 * S1) + 1; let e = self.rip_tick(); self.pay_ticks(A_RIP, e, n, self.rip_next, 2 * S1, det, log); self.rip_next += n * 2 * S1 }
        let last = self.t[F_RAKE].min(self.now);
        if self.rake_next <= last { let n = (last - self.rake_next) / (3 * S1) + 1; let e = self.dv.rake_t; self.pay_ticks(A_RAKE_T, e, n, self.rake_next, 3 * S1, det, log); self.rake_next += n * 3 * S1 }
        // an extended Rake that ends between two ticks still pays one at its end
        if DYN && self.f.primal > 0 { let te = self.t[F_RAKE]; if te <= self.now && self.rake_next != NEVER && self.rake_next - te < 3 * S1 { let e = self.dv.rake_t; self.pay_ticks(A_RAKE_T, e, 1, te, S1, det, log); } if te <= self.now { self.rake_next = NEVER } }
    }
    #[inline(always)]
    fn pay_ticks(&mut self, a: usize, e: f32, n: i32, first: i32, per: i32, det: &mut Detail, log: &mut Vec<LogLine>) {
        if !EXACT { self.dmg[a] += e * n as f32; return }
        let base = e / (1.0 + (self.f.crit_mult - 1.0) * self.dv.crit);
        for k in 0..n {
            let crit = ((self.rx.next() >> 48) as u32) < self.dv.s_crit;
            let d = if crit { base * self.f.crit_mult } else { base };
            self.dmg[a] += d;
            if crit { det.crits[a] += 1 } else { det.hits[a] += 1 }
            if LOG { log.push(LogLine { t: (first + k * per) as f32 * 1e-6, msg: format!("{} tick {}{d:.0}", ANAME[a], if crit { "crit " } else { "" }) }) }
        }
    }
    #[inline(always)]
    fn start_rake(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        self.settle(det, log);
        self.rake_next = self.now + 3 * S1;
        self.t[F_RAKE] = self.now + 9 * S1;
        if self.f.slips { (self.late_rake, self.early_rake) = self.notice() }
    }
    #[inline(always)]
    fn start_rip(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        self.settle(det, log);
        self.rip_cp = self.cp;
        self.rip_next = self.now + 2 * S1;
        self.t[F_RIP] = self.now + 2 * S1 * self.f.rip_ticks;
        if self.f.slips { (self.late_rip, self.early_rip) = self.notice() }
    }

    // ---- mistakes
    /// A delay of up to `most`.
    #[inline(always)]
    fn delay(&mut self, most: i32) -> i32 { if most == 0 { 0 } else { ((self.rr.next() >> 32) * most as u64 >> 32) as i32 } }
    /// How the end of a bleed that was just put up will be noticed.
    fn notice(&mut self) -> (i32, bool) { (self.delay(self.f.late_bleed), self.f.early > 0 && ((self.rr.next() >> 48) as u32) < self.f.early) }
    /// The button the player hits when the rotation says `a`.
    #[inline(never)]
    fn slip(&mut self, a: Action) -> Action {
        let f = self.f;
        let have = if self.cc > self.now { 999.0 } else if self.poised { self.energy + 10.0 } else { self.energy };
        let soon = |t: i32| t > self.now && t - self.now <= 3 * S1;
        let filler = matches!(a, Action::Shred | Action::Claw);
        if (filler || a == Action::Bite) && self.early_rip && self.cp >= 5 && soon(self.t[F_RIP]) && have >= f.c_rip { return Action::Rip }
        if filler && self.early_rake && soon(self.t[F_RAKE]) && have >= f.c_rake { return Action::Rake }
        if f.wrong == 0 { return a }
        let (b, cost) = match a {
            Action::Shred | Action::Claw => (Action::Rake, f.c_rake),
            Action::Rake if f.behind => (Action::Shred, f.c_shred),
            Action::Rake => (Action::Claw, f.c_claw),
            Action::Rip => (Action::Bite, f.c_bite),
            Action::Bite => (Action::Rip, f.c_rip),
            _ => return a,
        };
        if ((self.rr.next() >> 48) as u32) < f.wrong && have >= cost { b } else { a }
    }

    // ---- the player
    #[inline(always)]
    fn reaction(&mut self) -> i32 {
        let r = (self.rr.next() >> 32) as u32;
        self.f.react_lo + ((r as u64 * self.f.react_span as u64) >> 32) as i32
    }
    #[inline(always)]
    fn features(&self) -> [f32; NX] {
        let mut x = [0f32; NX];
        let mut t = [0i32; NX];
        t[..NT].copy_from_slice(&self.t);
        for i in 0..NX { x[i] = (t[i] - self.now) as f32 * 1e-6 }
        // the player notices a bleed is gone a reaction time after it fell off
        let react = self.react as f32 * 1e-6;
        x[F_RIPDOWN] = x[F_RIP] + react + self.late_rip as f32 * 1e-6;
        x[F_RAKEDOWN] = x[F_RAKE] + react + self.late_rake as f32 * 1e-6;
        x[F_ENERGY] = self.energy;
        x[F_MANA] = self.mana;
        if DYN { let mut m = 0; for i in 0..self.f.buffs.len().min(NBUF) { if self.b_n[i] > 0 { m = m.max(self.b_exp[i]) } } x[F_BUFF] = (m - self.now) as f32 * 1e-6 }
        x
    }

    #[cold]
    #[inline(never)]
    fn use_items(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        let f = self.f;
        let mut next = NEVER;
        for i in 0..f.uses.len() {
            if self.u_ready[i] <= self.now {
                let u = &f.uses[i];
                if u.cat == CAT_POT && self.t[F_POT] > self.now { self.u_ready[i] = self.t[F_POT]; next = next.min(self.t[F_POT]); continue }
                self.u_ready[i] = self.now + u.cd;
                if u.cat == CAT_POT { self.t[F_POT] = self.now + u.catcd } else if u.cat != 0 { for k in 0..f.uses.len() { if k != i && f.uses[k].cat == u.cat { self.u_ready[k] = self.u_ready[k].max(self.now + u.catcd) } } }
                if EXACT { det.use_n[i] += 1 }
                if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("Used {}", u.name) }) }
                if let Some(b) = u.buff { self.gain(b, det, log) }
                if let Some(st) = u.stack { if st.every > 0 { let e = self.b_exp[u.buff.unwrap()]; self.settle(det, log); self.add_stack(st.buff, e); self.recalc(); self.stack_next = self.now + st.every; self.aux = self.aux.min(self.stack_next) } }
                for a in &u.act { self.act(a, usize::MAX, false, det, log) }
            }
            next = next.min(self.u_ready[i]);
        }
        self.u_next = next;
    }

    /// Nothing to press for the next `n` seconds: time for an explosive. True if the throw takes a moment.
    #[cold]
    #[inline(never)]
    fn throw(&mut self, n: f32, det: &mut Detail, log: &mut Vec<LogLine>) -> bool {
        let f = self.f;
        let Some(k) = (0..f.bombs.len()).find(|&k| self.bomb[k] <= self.now) else { return false };
        let b = f.bombs[k];
        // at least half of the throw has to fit (a little more, as waiting times come in tenths of a second)
        if n < b.cast as f32 * 0.55e-6 { return false }
        for j in 0..f.bombs.len() { self.bomb[j] = if j == k { self.now + b.cd } else { self.bomb[j].max(self.now + b.wait) } }
        self.bomb_at = (0..f.bombs.len()).map(|j| self.bomb[j]).min().unwrap();
        let d = if !EXACT { b.e } else {
            det.casts[A_BOMB] += 1;
            if self.rx.f() < (0.17 - f.hit).max(0.0) { det.avoided[A_BOMB] += 1; 0.0 } else {
                let crit = self.rx.f() < f.spell_crit;
                if crit { det.crits[A_BOMB] += 1 } else { det.hits[A_BOMB] += 1 }
                (b.min + (b.max - b.min) * self.rx.f()) * if crit { 1.5 } else { 1.0 }
            }
        };
        self.dmg[A_BOMB] += d;
        if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("Explosive {d:.0}") }) }
        if b.cast == 0 { return false }
        self.gcd = self.now + b.cast;
        self.look = self.gcd;
        self.mana_blocked = false;
        true
    }

    /// The rotation's turn, with the global cooldown ready.
    #[inline(always)]
    fn act_now(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        self.react = self.reaction();
        loop {
            self.sync();
            if DYN && self.now >= self.u_next { self.use_items(det, log) }
            let w = self.credit_energy();
            if EXACT { det.energy_wasted += w as f64 }
            // regeneration only adds, so while the last known amount clears every threshold there is nothing to work out
            if EXACT || self.mana < self.f.prog.mana_top { self.credit_mana() }
            let x = self.features();
            let a = if self.queued_at <= self.now { self.queued } else {
                if EXACT { det.looks += 1 }
                match self.r.f.prog.split().look(state(self.cp, self.cc > self.now, self.poised, self.stealth), &x) { Ok(a) => a, Err(n) => { if self.now >= self.bomb_at && !self.stealth && self.throw(n, det, log) { return } return self.idle(n, x[F_MANA], det) } }
            };
            let f = self.f;
            let a = if f.slips { self.slip(a) } else { a };
            let mut gcd = GCD;
            match a {
                Action::Pool => return self.idle(0.0, x[F_MANA], det),
                Action::Shred => { let e = self.dv.shred[self.bleeding()]; self.stealth = false; let ok = self.builder(A_SHRED, f.c_shred, e, det, log); if DYN && ok && f.primal > 0 && self.t[F_RAKE] > self.now { self.extend_rake() } }
                Action::Claw => { let e = self.dv.claw[self.bleeding()]; self.stealth = false; self.builder(A_CLAW, f.c_claw, e, det, log); }
                Action::Ravage => { let e = self.dv.ravage[self.bleeding()]; self.stealth = false; self.builder(A_RAVAGE, f.c_ravage, e, det, log); }
                Action::Rake => { let e = self.dv.rake[self.bleeding()]; self.stealth = false; if self.builder(A_RAKE, f.c_rake, e, det, log) && !f.bleed_immune { if EXACT { det.rake_up += (self.now + 9 * S1).min(self.end) as f64 * 1e-6 - (self.t[F_RAKE].max(self.now)) as f64 * 1e-6 } self.start_rake(det, log) } }
                Action::Rip | Action::Bite => { self.stealth = false; self.finisher(a, det, log) }
                // pressed inside the queue window: it goes off as its cooldown ends, unless a look before then finds better
                Action::Shift if self.t[F_SHIFT] > self.now => { self.queued = a; self.queued_at = self.t[F_SHIFT]; self.look = self.t[F_SHIFT].min(self.now + self.react); return }
                Action::Ff if self.t[F_FFCD] > self.now => { self.queued = a; self.queued_at = self.t[F_FFCD]; self.look = self.t[F_FFCD].min(self.now + self.react); return }
                Action::Shift => {
                    self.credit_mana();
                    self.spend_mana(f.c_shift);
                    self.energy = (self.energy + f.shift_energy).min(100.0);
                    self.t[F_SHIFT] = self.now + f.shift_cd + self.delay(f.late_shift);
                    if EXACT { det.shifts += 1 }
                    if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("Shifting Power  [energy {:.0}, mana {:.0}]", self.energy, self.mana) }) }
                }
                Action::Ff => {
                    self.t[F_FFCD] = self.now + 6 * S1; self.stealth = false;
                    let r = self.rs.next();
                    let land = (r >> 40) as f32 / (1u64 << 24) as f32 >= (0.17 - f.hit).max(0.0);
                    if EXACT { det.ffs += 1 }
                    if land { self.t[F_FF] = self.now + 40 * S1; self.ff_on = 1; self.refresh(); self.on_land(u32::MAX, r & 1 == 1, det, log); self.procs(8, false, det, log) }
                    if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("Faerie Fire{}", if land { "" } else { " resisted" }) }) }
                }
                Action::Innervate => { self.innervate(det, log); gcd = 3 * S1 }
                Action::Tea => { self.energy = 100.0; self.t[F_TEA] = self.now + 300 * S1; self.t[F_RUNE] = self.t[F_RUNE].max(self.now + 120 * S1); if EXACT { det.teas += 1 } if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: "Thistle Tea".into() }) } continue }
                Action::Potion => { self.credit_mana(); let (a, b) = f.potion.unwrap(); self.mana = (self.mana + a + (b - a) * self.rx.f()).min(f.max_mana); self.t[F_POT] = self.now + 120 * S1; if EXACT { det.potions += 1 } if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: "Mana potion".into() }) } continue }
                Action::Rune => { self.credit_mana(); let (a, b) = f.rune.unwrap(); self.mana = (self.mana + a + (b - a) * self.rx.f()).min(f.max_mana); self.t[F_RUNE] = self.now + 120 * S1; self.t[F_TEA] = self.t[F_TEA].max(self.now + 120 * S1); if EXACT { det.runes += 1 } if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: "Rune".into() }) } continue }
            }
            self.queued_at = NEVER;
            self.gcd = self.now + gcd + self.delay(f.gap);
            self.look = self.gcd;
            self.mana_blocked = false;
            let _ = CAT_TEA;
            return;
        }
    }
    fn extend_rake(&mut self) {
        // at most the full duration left; the extra time adds ticks on the running cadence
        self.t[F_RAKE] = (self.t[F_RAKE] + self.f.primal).min(self.now + 9 * S1);
    }
    #[inline(always)]
    fn finisher(&mut self, a: Action, det: &mut Detail, log: &mut Vec<LogLine>) {
        let f = self.f;
        let bl = self.bleeding();
        let rip = a == Action::Rip;
        let paid = self.pay(if rip { f.c_rip } else { f.c_bite }, det);
        let r = self.rs.next();
        let roll = (r & 0xFFFFF) as u32;
        let landed = roll >= self.dv.s_avoid && !(rip && f.bleed_immune);
        let cp = self.cp as f32;
        if rip {
            if EXACT { det.casts[A_RIP] += 1; if !landed { det.avoided[A_RIP] += 1 } else { det.rip_cp[self.cp as usize] += 1; let n = (2 * S1 * f.rip_ticks + self.now).min(self.end); det.rip_up += (n - self.t[F_RIP].max(self.now)) as f64 * 1e-6 } }
            if landed { self.start_rip(det, log) }
        } else {
            let d = &self.dv;
            if !EXACT { self.dmg[A_BITE] += d.bite0[bl] + d.bite_cp[bl] * cp + d.bite_en[bl] * self.energy } else {
                det.casts[A_BITE] += 1;
                if landed {
                    let rt = if bl == 1 { f.rt } else { 1.0 };
                    let base = f.bite_lo + (f.bite_hi - f.bite_lo) * self.rx.f() + f.bite_cp * cp + self.energy * f.bite_energy + self.f.k.bite_ap * cp * d.ap;
                    let crit = ((r >> 20) as u32 & 0xFFFF) < d.s_crit;
                    let h = ((base * rt + f.phys + self.dy.phys) * f.dmg + f.goa) * d.armor * if crit { f.crit_mult } else { 1.0 };
                    self.dmg[A_BITE] += h;
                    det.bite_cp[self.cp as usize] += 1;
                    if crit { det.crits[A_BITE] += 1 } else { det.hits[A_BITE] += 1 }
                    if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("Ferocious Bite {}{h:.0}  [{} cp, energy {:.0}]", if crit { "crit " } else { "" }, self.cp, self.energy) }) }
                } else { det.avoided[A_BITE] += 1 }
            }
        }
        if LOG && (rip || !landed) { log.push(LogLine { t: self.now as f32 * 1e-6, msg: format!("{} {}  [{} cp, energy {:.0}]", if rip { "Rip" } else { "Ferocious Bite" }, if landed { "applied" } else { "avoided" }, self.cp, self.energy) }) }
        if landed {
            if !rip && !f.pred_disc { self.energy = 0.0 }
            self.cp = 0;
            self.special_land(r, det, log);
        } else { self.energy = (self.energy + paid * 0.8 + f.finisher_refund).min(100.0) }
    }
    #[cold]
    #[inline(never)]
    fn innervate(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        // drop form, Innervate (1.5 s), Cat Form (1.5 s). Furor returns its share of the energy, regeneration included.
        let f = self.f;
        self.credit_mana();
        self.spend_mana(f.c_inn);
        self.t[F_INN] = self.now + 360 * S1;
        self.inn_until = self.now + 20 * S1;
        self.human = true;
        if EXACT { det.innervates += 1 }
        if LOG { log.push(LogLine { t: self.now as f32 * 1e-6, msg: "Innervate, then Cat Form".into() }) }
        let back = self.now + 1_500_000;
        while self.swing < back && self.swing < self.end { let t = self.now; self.now = self.swing; self.sync(); self.white(A_WHITE, false, det, log); self.swing = self.now + (f.hw_speed / f.haste * 1e6) as i32; self.now = self.now.max(t) }
        self.now = back;
        self.human = false;
        self.credit_mana();
        let e = (self.energy + 15.0).min(100.0) * f.furor;
        self.credit_energy();
        self.energy = e;
        self.spend_mana(f.c_cat);
        self.now = back - 1_500_000; // the caller adds the full 3 s
        self.m_at = back; self.e_tick = (back + self.e_phase) / 100_000;
    }

    /// A player who looks every `react` (150 to 350 ms) looks this long after a random moment: the residual life of
    /// that renewal process, drawn by inverting its distribution.
    #[inline(always)]
    fn residual(&mut self) -> i32 {
        let u = (self.rr.next() >> 40) as f32 * (1.0 / (1u64 << 24) as f32);
        let (lo, w) = (self.f.react_lo as f32, self.f.react_span as f32);
        let mean = lo + 0.5 * w;
        let a = u * mean;
        // uniform up to `lo`, then a falling line to `lo + w`
        if a <= lo { a as i32 } else { (lo + w - (w * w - 2.0 * w * (a - lo)).max(0.0).sqrt()) as i32 }
    }
    /// Nothing to press: sleep until a line can open. The looks in between find nothing, so only the first one after
    /// the opening is simulated.
    #[inline(always)]
    fn idle(&mut self, n: f32, mana: f32, det: &mut Detail) {
        if EXACT { det.idles += 1 }
        self.mana_blocked = mana < self.f.c_shift.max(1500.0);
        // energy comes in 0.1 s ticks, so the straight-line estimate can be up to one tick late
        let mut open = self.now.saturating_add(((n - 0.11).max(0.0) * 1e6).min(9e8) as i32);
        if DYN { open = open.min(self.u_next.max(self.now)) }
        let next = self.now + self.react;
        self.look = if next >= open { next } else { let k = self.residual(); open.saturating_add(k) };
        if self.queued_at < NEVER { self.look = next.min(self.queued_at) }
    }

    #[inline(always)]
    fn fight(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        loop {
            // swings up to the player's next look
            while self.swing < self.look {
                if self.swing > self.end { return self.finish(det, log) }
                if DYN && self.aux <= self.swing { self.now = self.aux; self.expire(det, log); continue }
                self.now = self.swing;
                self.sync();
                self.swing = self.now + self.dv.swing;
                self.white(A_WHITE, false, det, log);
            }
            if self.look > self.end { return self.finish(det, log) }
            if DYN && self.aux <= self.look { self.now = self.aux; self.expire(det, log); continue }
            self.now = self.look;
            self.act_now(det, log);
        }
    }
    #[inline(always)]
    fn finish(&mut self, det: &mut Detail, log: &mut Vec<LogLine>) {
        if DYN { while self.aux <= self.end { self.now = self.aux; self.expire(det, log) } }
        self.now = self.end;
        self.settle(det, log);
        if EXACT {
            self.credit_mana();
            det.mana_end += self.mana as f64;
            for i in 0..self.f.buffs.len().min(NBUF) { if self.b_n[i] > 0 { det.buff_up[i] += (self.end - self.b_from[i]) as f64 * 1e-6 } }
        }
        if LOG { log.sort_by(|a, b| a.t.total_cmp(&b.t)) }
    }
}
