//! Sixteen fights in lockstep, one per SIMD lane, in expected-damage mode.
//!
//! Every lane goes through the same two passes: "auto attacks up to the player's next look" and "one look at the
//! rotation, and the cast it leads to". All of it is selects instead of branches, so sixteen fights that are doing
//! different things share the same instructions. Every hit that could happen adds its damage times its chance; dice only
//! decide what changes the course of the fight: Vengeance, stored seals, mana and temporary effects. Rare events are
//! handled one lane at a time in plain code; they touch the same arrays.
//!
//! `engine.rs` is the reference: `cargo test` holds the two to the same mean.
use crate::apl::*;
use crate::engine::*;
use crate::stats::*;
use bytemuck::cast;
use wide::{f32x16 as F, i32x16 as I, u32x16 as U};

pub const N: usize = 16;
#[derive(Clone, Copy, Debug)]
#[repr(C, align(64))]
struct A<T: Copy>([T; N]);
impl<T: Copy> std::ops::Index<usize> for A<T> { type Output = T; #[inline(always)] fn index(&self, i: usize) -> &T { &self.0[i & (N - 1)] } }
impl<T: Copy> std::ops::IndexMut<usize> for A<T> { #[inline(always)] fn index_mut(&mut self, i: usize) -> &mut T { &mut self.0[i & (N - 1)] } }
impl A<f32> { #[inline(always)] fn v(&self) -> F { F::from_array(self.0) } #[inline(always)] fn set(&mut self, v: F) { self.0 = v.to_array() } }
impl A<i32> { #[inline(always)] fn v(&self) -> I { I::from_array(self.0) } #[inline(always)] fn set(&mut self, v: I) { self.0 = v.to_array() } }
impl A<u32> { #[inline(always)] fn v(&self) -> U { U::from_array(self.0) } #[inline(always)] fn set(&mut self, v: U) { self.0 = v.to_array() } }
#[inline(always)] fn f(x: f32) -> F { F::splat(x) }
#[inline(always)] fn i(x: i32) -> I { I::splat(x) }
/// masks are all-ones / all-zeros i32 lanes
#[inline(always)] fn mf(m: F) -> I { cast(m) }
#[inline(always)] fn sf(m: I, a: F, b: F) -> F { cast::<I, F>(m).select(a, b) }
#[inline(always)] fn si(m: I, a: I, b: I) -> I { m.select(a, b) }
#[inline(always)] fn and(m: I, a: F) -> F { cast::<I, F>(m & cast::<F, I>(a)) }
#[inline(always)] fn one(m: I) -> F { and(m, f(1.0)) }
#[inline(always)] fn bits(m: I) -> u32 { m.to_bitmask() as u32 }
#[inline(always)] fn on(x: bool) -> I { if x { i(-1) } else { i(0) } }

// ---------------------------------------------------------------------------------------------- the rotation
/// `gate`: 0 where the box's conditions on the seal and Divine Favor hold, by state; else out of reach
#[derive(Clone, Debug)]
struct LaneBox { act: i32, pool: bool, gate: A<f32>, rows: std::ops::Range<usize>, exits: std::ops::Range<usize> }
/// Every line of the rotation as rows `b + c * x`; the products are shared between lines.
#[derive(Clone, Debug)]
pub struct LaneProgram { prods: Vec<(u8, f32)>, rows: Vec<(u8, f32)>, boxes: Vec<LaneBox>, uses: Vec<u8>, slow: bool }
const NP: usize = 64;
impl LaneProgram {
    pub fn new(lines: &[(Action, Range)]) -> LaneProgram {
        let mut o = LaneProgram { prods: vec![], rows: vec![], boxes: vec![], uses: vec![], slow: false };
        fn prod(o: &mut LaneProgram, f: usize, c: f32) -> u8 {
            if !o.uses.contains(&(f as u8)) { o.uses.push(f as u8) }
            if let Some(k) = o.prods.iter().position(|p| *p == (f as u8, c)) { return k as u8 }
            o.prods.push((f as u8, c));
            (o.prods.len() - 1) as u8
        }
        for (a, r) in lines {
            let s = o.rows.len();
            let mut gate = Z;
            for st in 0..N { for x in NX..NF { let v = known(x, st % STATES); if v < r.lo[x] - EPS || v > r.hi[x] + EPS { gate[st] = 1e9 } } }
            for x in 0..NX {
                let (up, dn) = scale(x);
                if r.lo[x] > f32::NEG_INFINITY { let k = prod(&mut o, x, -up); o.rows.push((k, r.lo[x] * up)) }
                if r.hi[x] < f32::INFINITY { let k = prod(&mut o, x, dn); o.rows.push((k, -r.hi[x] * dn)) }
            }
            let e = o.rows.len();
            if *a == Action::Pool {
                // how long until the pool line itself stops holding
                for x in 0..NX {
                    let (up, dn) = scale(x);
                    if r.hi[x] < f32::INFINITY && up < 1.0 { let k = prod(&mut o, x, -up); o.rows.push((k, r.hi[x] * up)) }
                    if r.lo[x] > f32::NEG_INFINITY && dn == 1.0 { let k = prod(&mut o, x, dn); o.rows.push((k, -r.lo[x] * dn)) }
                }
            }
            o.slow |= matches!(a, Action::Swift | Action::Favor | Action::Potion | Action::Rune);
            o.boxes.push(LaneBox { act: *a as i32, pool: *a == Action::Pool, gate, rows: s..e, exits: e..o.rows.len() });
        }
        o
    }
}
/// seconds per unit for a feature that is too low / too high
fn scale(x: usize) -> (f32, f32) { if x < NT { (1024.0, 1.0) } else if x == F_MANA { (1.0 / 256.0, 1024.0) } else { (1024.0, 1024.0) } }

// ---------------------------------------------------------------------------------------------- per-lane numbers
/// The hits whose damage every lane has at hand, by their number in `Derived`.
const HITS: [usize; 13] = [A_WHITE, A_WF, A_SOC, A_SOR, A_SOF, A_STRIKE, A_JOC, A_JOR, A_JOF, A_CONS, A_SHOCK, A_EXO, A_HAMMER];
const H_WHITE: usize = 0; const H_WF: usize = 1; const H_SOC: usize = 2; const H_SOR: usize = 3; const H_SOF: usize = 4; const H_STRIKE: usize = 5; const H_JOC: usize = 6; const H_JOR: usize = 7; const H_JOF: usize = 8; const H_CONS: usize = 9; const H_SHOCK: usize = 10; const H_EXO: usize = 11; const H_HAMMER: usize = 12;
/// `Derived`, one column per lane; chances are out of 65536 where dice meet them
struct Cols {
    swing: A<i32>, gcd: A<i32>, cast: A<i32>, hammer_gcd: A<i32>,
    avoid: A<i32>, wcrit: A<i32>, bcrit: A<i32>, crit: A<i32>, rcrit: A<i32>, scrit: A<i32>, miss: A<i32>, rmiss: A<i32>, smiss: A<i32>, strike: A<i32>,
    land: A<f32>, sure: A<f32>, a: [A<f32>; 13], b: [A<f32>; 13], favor: A<f32>, ap: A<f32>, phys: A<f32>, blow: A<f32>, ocrit: A<f32>,
}
const Z: A<f32> = A([0.0; N]);
const ZI: A<i32> = A([0; N]);
impl Cols {
    fn new() -> Cols { Cols { swing: ZI, gcd: ZI, cast: ZI, hammer_gcd: ZI, avoid: ZI, wcrit: ZI, bcrit: ZI, crit: ZI, rcrit: ZI, scrit: ZI, miss: ZI, rmiss: ZI, smiss: ZI, strike: ZI, land: Z, sure: Z, a: [Z; 13], b: [Z; 13], favor: Z, ap: Z, phys: Z, blow: Z, ocrit: Z } }
    #[inline(always)]
    fn set(&mut self, l: usize, d: &Derived, fi: &Fighter) {
        let p = |x: f32| (x.min(1.0) * T16) as i32;
        self.swing[l] = d.swing; self.gcd[l] = d.gcd; self.cast[l] = d.cast; self.hammer_gcd[l] = d.hammer_gcd;
        self.avoid[l] = p(d.avoid); self.wcrit[l] = p((d.wcrit - d.glance) / (1.0 - d.avoid)); self.bcrit[l] = p(d.bcrit); self.crit[l] = p(d.crit); self.rcrit[l] = p(d.rcrit); self.scrit[l] = p(d.scrit);
        self.miss[l] = p(d.miss); self.rmiss[l] = p(d.rmiss); self.smiss[l] = p(d.smiss); self.strike[l] = p(d.strike);
        self.land[l] = 1.0 - d.avoid; self.sure[l] = 1.0 - d.miss;
        for (k, h) in HITS.iter().enumerate() { self.a[k][l] = d.a[*h]; self.b[k][l] = d.b[*h] }
        // the hit of Seal of Command can miss
        self.a[H_SOC][l] *= 1.0 - d.avoid; self.b[H_SOC][l] *= 1.0 - d.avoid;
        // Divine Favor makes it a crit for sure
        self.favor[l] = 1.5 / (1.0 + 0.5 * (d.scrit + fi.shock.crit).min(1.0));
        self.ap[l] = d.ap; self.phys[l] = d.phys; self.ocrit[l] = (1.0 - d.omiss) * d.scrit; self.blow[l] = fi.dmg * d.armor * (1.0 - d.avoid) * (1.0 + d.crit);
    }
}
const T16: f32 = 65536.0;

/// What only the slow path reads.
#[derive(Clone, Copy)]
struct Slow { dy: Dyn, b_exp: [i32; NBUF], b_n: [u32; NBUF], u_ready: [i32; NBUF], stack_next: i32, pdot: [(i32, i32, f32, usize, i32); 8], aux: i32, stacks: usize, armor_next: i32, judged: usize, rng: Rng }

/// The hits of one moment by what they are to items: how many are to be expected, and how many the dice gave.
struct Tally { white: F, special: F, wind: F, holy: F, n: [F; 4] }

pub struct Lanes<'a> {
    r: &'a Ready<'a>, f: &'a Fighter,
    d: Cols, s: [Slow; N],
    swing: A<i32>, last: A<i32>, look: A<i32>, end: A<i32>, gcd: A<i32>, known: A<i32>,
    mana: A<f32>, m_at: A<i32>, fsr: A<i32>, blocked: A<i32>, jow: A<i32>,
    t: [A<i32>; NT],
    seal: A<i32>, soc: A<i32>, wf: A<i32>, echo: A<i32>, copies: A<f32>, veng: A<f32>, favor: A<i32>,
    /// when the Consecration that runs was cast, how many of its ticks are paid out, and until when it marks the boss
    cons: A<i32>, paid: A<f32>, mark: A<i32>,
    q_at: A<i32>, q_act: A<i32>, saw: A<i32>, late: A<i32>,
    slow_at: A<i32>, u_next: A<i32>, p_ready: Vec<A<i32>>,
    bomb: [A<i32>; NBOMB], bomb_at: A<i32>,
    key: A<u32>, rw: A<u32>, rc: A<u32>, rr: A<u32>, rx: A<u32>,
    dmg: A<f32>,
}

const K: u32 = 0x9e37_79b9;
/// One 32-bit draw from the stream `s`, advanced only in the lanes of `m`.
#[inline(always)]
fn draw(s: &mut A<u32>, m: I, key: U) -> U {
    let mut z = s.v() + (U::splat(K) & cast::<I, U>(m));
    s.set(z);
    z = (z ^ (z >> 16u32)) * U::splat(0x85eb_ca6b) ^ key;
    z = (z ^ (z >> 13u32)) * U::splat(0xc2b2_ae35);
    z ^ (z >> 16u32)
}
#[inline(always)] fn hi(z: U) -> I { cast(z >> 16u32) }
#[inline(always)] fn lo(z: U) -> I { cast(z & U::splat(0xffff)) }
#[inline(always)] fn bit(z: U, k: u32) -> I { (cast::<U, I>(z >> k) & i(1)).simd_eq(i(1)) }
/// A mistake's delay of up to `most`, in the lanes of `m`; as in engine.rs.
#[inline(always)]
fn delay(rr: &mut A<u32>, m: I, key: U, most: i32) -> I {
    if most == 0 { return i(0) }
    (hi(draw(rr, m, key)).round_float() * f(most as f32 / T16)).fast_trunc_int()
}

impl<'a> Lanes<'a> {
    pub fn new(r: &'a Ready<'a>) -> Lanes<'a> {
        let s = Slow { dy: STILL, b_exp: [NEVER; NBUF], b_n: [0; NBUF], u_ready: [0; NBUF], stack_next: NEVER, pdot: [(NEVER, 0, 0.0, 0, S1); 8], aux: NEVER, stacks: 0, armor_next: NEVER, judged: 0, rng: Rng(0) };
        let zu = A([0u32; N]);
        Lanes { r, f: r.f, d: Cols::new(), s: [s; N], swing: ZI, last: ZI, look: ZI, end: ZI, gcd: ZI, known: ZI, mana: Z, m_at: ZI, fsr: ZI, blocked: ZI, jow: ZI, t: [ZI; NT], seal: ZI, soc: ZI, wf: ZI, echo: ZI, copies: Z, veng: Z, favor: ZI, cons: ZI, paid: Z, mark: ZI,
            q_at: ZI, q_act: ZI, saw: ZI, late: ZI, slow_at: ZI, u_next: ZI, p_ready: vec![ZI; r.f.procs.len()], bomb: [ZI; NBOMB], bomb_at: ZI, key: zu, rw: zu, rc: zu, rr: zu, rx: zu, dmg: Z }
    }

    fn reset(&mut self, seed: u64, batch: u64) {
        let f = self.f;
        // fight lengths are stratified: the 16 lanes split the range evenly, shifted from batch to batch
        let shift = (batch as f64 * 0.618_033_988_749_894_9 + (seed >> 12) as f64 * (1.0 / (1u64 << 52) as f64)).fract();
        let start = f.sunder as usize;
        let zi = |x: i32| A([x; N]);
        self.t = [ZI; NT];
        for k in [F_CRUSADER, F_ECHO, F_VENG, F_BUFF] { self.t[k] = zi(-NEVER / 2) }
        self.t[F_SEAL] = zi(f.seal_dur - 1_500_000);
        for (k, x) in [(F_JUDGE, 0), (F_SWIFT, 0), (F_STRIKE, 1), (F_CONS, 2), (F_SHOCK, 3)] { self.t[k] = zi(f.reach[x]) }
        self.u_next = zi(NEVER);
        for l in 0..N {
            let h = mix(seed ^ (batch * N as u64 + l as u64).wrapping_mul(0xd134_2543_de82_ef95));
            let (a, b, c) = (mix(h ^ 1), mix(h ^ 2), mix(h ^ 3));
            self.key[l] = a as u32; self.rw[l] = (a >> 32) as u32; self.rc[l] = b as u32; self.rr[l] = (b >> 32) as u32; self.rx[l] = c as u32;
            let end = us(f.dur + f.var * (2.0 * (l as f64 + shift) / N as f64 - 1.0)).max(S1);
            self.end[l] = end;
            self.t[F_LEFT][l] = end;
            self.t[F_EXEC][l] = (end as f64 * (1.0 - f.execute)) as i32;
            let s = &mut self.s[l];
            s.stacks = start; s.armor_next = if f.sunder { 1_500_000 } else { NEVER }; s.judged = 0; s.rng = Rng(mix(h ^ 4)); s.aux = NEVER;
            if f.dynamic {
                s.dy = STILL; s.b_exp = [NEVER; NBUF]; s.b_n = [0; NBUF]; s.stack_next = NEVER; s.pdot = [(NEVER, 0, 0.0, 0, S1); 8];
                for (k, u) in f.uses.iter().enumerate() { s.u_ready[k] = if u.from > 0.0 { (end as f64 * u.from as f64) as i32 } else { f.reach[1] }; self.u_next[l] = self.u_next[l].min(s.u_ready[k]) }
            }
            self.d.set(l, &self.r.table[start][0], f);
        }
        self.swing = zi(f.reach[1]); self.last = zi(-10 * S1); self.look = ZI; self.gcd = ZI; self.known = zi(-1);
        self.mana = A([(f.max_mana - f.c_seal[f.first_seal] + 1.5 * f.mana_cast).min(f.max_mana); N]); self.m_at = ZI; self.fsr = zi(3_500_000); self.blocked = ZI; self.jow = zi(-(f.jow as i32));
        self.seal = zi(f.first_seal as i32); self.soc = ZI; self.wf = ZI; self.echo = ZI; self.copies = Z; self.veng = Z; self.favor = ZI; self.cons = zi(-20 * S1); self.paid = A([f.cons_ticks as f32; N]); self.mark = ZI;
        self.q_at = zi(NEVER); self.q_act = ZI; self.saw = ZI; self.late = ZI;
        self.slow_at = zi(self.s[0].armor_next);
        for p in self.p_ready.iter_mut() { *p = ZI }
        self.bomb = [zi(f.reach[1]); NBOMB]; self.bomb_at = zi(if f.bombs.is_empty() { NEVER } else { f.reach[1] });
        self.dmg = Z;
    }

    /// One batch: the DPS of 16 fights.
    pub fn run(&mut self, seed: u64, batch: u64) -> [f32; N] {
        self.reset(seed, batch);
        let end = self.end.v();
        // the usual setup has none of the optional machinery; let the compiler drop it
        let plain = !self.f.dynamic;
        loop {
            loop {
                let sw = self.swing.v();
                let m = sw.simd_lt(self.look.v()) & sw.simd_le(end);
                if bits(m) == 0 { break }
                if plain { self.swings::<false>(m, sw) } else { self.swings::<true>(m, sw) }
            }
            let now = self.look.v();
            let m = now.simd_le(end);
            if bits(m) == 0 { break }
            if plain { self.looks::<false>(m, now) } else { self.looks::<true>(m, now) }
        }
        let mut o = [0.0; N];
        for l in 0..N {
            let e = self.end[l];
            if e >= self.slow_at[l] { self.catch_up(l, e) }
            self.settle(l, e);
            o[l] = self.dmg[l] / (e as f32 * 1e-6);
        }
        o
    }

    // -------------------------------------------------------------------------------------------- what is up
    /// What Vengeance makes of damage.
    #[inline(always)]
    fn vm(&self, now: I) -> F { f(1.0) + f(self.f.vengeance) * and(self.t[F_VENG].v().simd_gt(now), self.veng.v()) }
    /// What the consecrated ground makes of Holy damage.
    #[inline(always)]
    fn ground(&self, now: I) -> F { if self.f.ground == 0.0 { f(1.0) } else { f(1.0) + and(self.mark.v().simd_gt(now), f(self.f.ground)) } }
    #[inline(always)]
    fn seal_up(&self, now: I) -> I { self.seal.v() & self.t[F_SEAL].v().simd_gt(now) }
    #[inline(always)]
    fn hit(&self, h: usize, vm: F) -> F { self.d.a[h].v() * vm + self.d.b[h].v() }
    /// Pays the ticks of Consecration up to now, before what they do changes.
    #[inline(always)]
    fn settle_all(&mut self, m: I, now: I, vm: F) {
        let due = ((now - self.cons.v()).round_float() * f(1e-6 + 1e-13)).fast_trunc_int().round_float().min(f(self.f.cons_ticks as f32));
        let n = and(m, (due - self.paid.v()).fast_max(f(0.0)));
        self.dmg.set(self.dmg.v() + n * self.hit(H_CONS, vm) * f(1.0 + self.f.ground));
        self.paid.set(self.paid.v() + n);
    }
    /// The crits go to Vengeance.
    #[inline(always)]
    fn avenge(&mut self, crits: F, now: I, vm: F) {
        if self.f.veng_max == 0 { return }
        let any = mf(crits.simd_gt(f(0.0)));
        let te = self.t[F_VENG].v();
        let n0 = and(te.simd_gt(now), self.veng.v());
        let n = (n0 + crits).min(f(self.f.veng_max as f32));
        let ch = any & mf(n.simd_gt(self.veng.v()) | n.simd_lt(self.veng.v()));
        if bits(ch) != 0 { self.settle_all(ch, now, vm) }
        self.veng.set(sf(any, n, self.veng.v()));
        self.t[F_VENG].set(si(any, now + i(self.f.veng_dur), te));
    }
    /// The player waits and something changed: see `Sim::poke`.
    #[inline(always)]
    fn poke_all(&mut self, m: I, now: I) {
        let p = m & self.gcd.v().simd_le(now) & !self.known.v();
        if bits(p) == 0 { return }
        let key = self.key.v();
        let u = draw(&mut self.rr, p, key);
        self.look.set(si(p, self.look.v().min(now + self.residual(lo(u))), self.look.v()));
        self.known.set(self.known.v() | p);
    }

    // -------------------------------------------------------------------------------------------- auto attacks
    #[inline(always)]
    fn swings<const DYN: bool>(&mut self, m: I, now: I) {
        let late = bits(m & now.simd_ge(self.slow_at.v()));
        if late != 0 { self.catch_up_all(late, now) }
        let fi = self.f;
        let key = self.key.v();
        let (a, b, c) = (draw(&mut self.rw, m, key), draw(&mut self.rw, m, key), draw(&mut self.rw, m, key));
        let vm = self.vm(now);
        let g = self.ground(now);
        let land = self.d.land.v();
        let seal = self.seal_up(now);
        let (cmd, rgt, fury) = (m & seal.simd_eq(i(COMMAND as i32)), m & seal.simd_eq(i(RIGHT as i32)), m & seal.simd_eq(i(FURY as i32)));
        // chances: the totem answers a landed hit, Seal of Command a landed swing or strike of the totem
        let w = and(on(fi.wf) & now.simd_ge(self.wf.v()), f(0.2));
        let s = and(cmd & now.simd_ge(self.soc.v()), f(fi.soc_p));
        let first = s * land * w; // the totem answers the hit of Seal of Command
        let gust = first + (f(1.0) - first) * w; // or the swing itself
        let n_soc = land * s * (f(1.0) + (f(1.0) - s) * w * land);
        let n_wf = land * gust * land;
        let n_ext = land * (f(1.0) + gust * land); // hits of the seals that answer every one

        // ---- dice
        let landed = m & hi(a).simd_ge(self.d.avoid.v());
        let crit0 = landed & lo(a).simd_lt(self.d.wcrit.v());
        let soc1 = landed & mf(hi(b).round_float().simd_lt(s * f(T16)));
        let wind = landed & mf(lo(b).round_float().simd_lt(gust * f(T16)));
        let windl = wind & hi(c).simd_ge(self.d.avoid.v());
        // the seal's own hit: from the swing, or else from the totem
        let soc2 = windl & !soc1 & mf(lo(c).round_float().simd_lt(s * f(T16)));
        let ext = rgt | fury;
        let (d, e) = (draw(&mut self.rw, landed, key), draw(&mut self.rw, landed, key));
        let bc = self.d.crit.v();
        let socl = (soc1 | soc2) & hi(d).simd_ge(self.d.avoid.v());
        let crits = one(crit0) + one(windl & lo(d).simd_lt(self.d.bcrit.v())) + one(((socl) | (landed & ext)) & hi(e).simd_lt(bc)) + one(windl & ext & lo(e).simd_lt(bc));
        self.wf.set(si(wind, now + i(100_000), self.wf.v()));
        self.soc.set(si(soc1 | soc2, now + i(fi.soc_icd), self.soc.v()));

        // ---- damage to be expected
        let holy = |me: &Self| and(cmd, n_soc * me.hit(H_SOC, vm)) + and(rgt, n_ext * me.hit(H_SOR, vm)) + and(fury, n_ext * me.hit(H_SOF, vm));
        let mut dmg = and(m, self.hit(H_WHITE, vm) + n_wf * self.hit(H_WF, vm)) + holy(self) * g;
        let mut t = Tally { white: and(m, land), special: and(cmd, n_soc * land), wind: and(m, n_wf), holy: and(ext, n_ext), n: [one(landed), one(socl), one(windl), one(landed & ext) + one(windl & ext)] };
        let mut mana = one(landed & bit(a, 7)) + one(windl & bit(b, 7)) + one(socl & bit(c, 7));

        // ---- the judgement on the boss lasts longer
        let tc = self.t[F_CRUSADER].v();
        self.t[F_CRUSADER].set(si(landed & tc.simd_gt(now), now + i(fi.crusader_dur), tc));

        self.avenge(crits, now, vm);
        // ---- Unsealed Wrath: stored copies of another seal are used up, and this one is stored
        if fi.unsealed {
            let te = self.t[F_ECHO].v();
            let alive = te.simd_gt(now);
            let ec = self.echo.v();
            let n = self.copies.v();
            let sealed = m & seal.simd_gt(i(0));
            let use_ = sealed & alive & ec.simd_ne(seal);
            if bits(use_) != 0 {
                let vm = self.vm(now);
                let mut crits = f(0.0);
                let (ce, re) = (use_ & ec.simd_eq(i(COMMAND as i32)), use_ & ec.simd_eq(i(RIGHT as i32)));
                let fe = use_ & !ce & !re;
                let (x, y) = (draw(&mut self.rw, use_, key), draw(&mut self.rw, use_, key));
                let p = f(fi.soc_p);
                // copies of Command have their chance each, and land and call the totem like the seal's hit; if it answers, the seal of now does too
                let q = p * land * w;
                let q1 = f(1.0) - q;
                let none = sf(mf(n.simd_ge(f(2.5))), q1 * q1 * q1, sf(mf(n.simd_ge(f(1.5))), q1 * q1, q1));
                let late_wind = and(ce, land * (f(1.0) - gust) * (f(1.0) - none));
                let more = late_wind * land;
                dmg += (and(ce, land * n * p * self.hit(H_SOC, vm)) + and(re, land * n * self.hit(H_SOR, vm)) + and(fe, land * n * self.hit(H_SOF, vm))) * g
                    + more * self.hit(H_WF, vm) + and(rgt, more * self.hit(H_SOR, vm)) * g + and(fury, more * self.hit(H_SOF, vm)) * g;
                t.special += and(ce, land * n * p * land); t.holy += and(re | fe, land * n) + and(ext, more); t.wind += more;
                // dice: three copies at most, each with a chance of its own to happen and to crit
                let ul = use_ & landed;
                let pc = (p * land * f(T16)).fast_trunc_int();
                let pc = si(ce, pc, i(65536));
                let hits = [hi(x), lo(x), hi(y)];
                let mut k = f(0.0);
                let z = draw(&mut self.rw, use_, key);
                let luck = [hi(z), lo(z), lo(y)];
                for j in 0..3 { let h = ul & mf(n.simd_gt(f(j as f32 + 0.5))) & hits[j].simd_lt(pc); k += one(h); crits += one(h & luck[j].simd_lt(bc)) }
                t.n[1] += and(ce, k); t.n[3] += and(re | fe, k);
                mana += and(ce, k * f(0.5));
                // one of the copies' hits calls the totem
                let g2 = ce & ul & !wind & mf(k.simd_gt(f(0.0))) & on(fi.wf) & now.simd_ge(self.wf.v());
                let u = draw(&mut self.rw, g2, key);
                let g2 = g2 & mf(hi(u).round_float().simd_lt(k * (f(0.22) - f(0.02) * k) * f(T16)));
                if bits(g2) != 0 {
                    let h = g2 & lo(u).simd_ge(self.d.avoid.v());
                    let v = draw(&mut self.rw, h, key);
                    crits += one(h & hi(v).simd_lt(self.d.bcrit.v())) + one(h & ext & lo(v).simd_lt(bc));
                    mana += one(h & bit(u, 3));
                    t.n[2] += one(h); t.n[3] += one(h & ext);
                }
                self.wf.set(si(g2, now + i(100_000), self.wf.v()));
                self.avenge(crits, now, vm);
            }
            // only the three that do damage matter here
            let store = landed & (cmd | ext);
            let same = store & alive & ec.simd_eq(seal);
            self.copies.set(sf(same, (n + f(1.0)).min(f(fi.echo_max as f32)), sf(store, f(1.0), n)));
            self.echo.set(si(store, seal, ec));
            self.t[F_ECHO].set(si(store, now + i(fi.echo_dur), si(landed & sealed & !store, te.min(now), te)));
        }
        self.dmg.set(self.dmg.v() + dmg);
        self.mana.set(self.mana.v() + and(self.jow.v(), mana * f(fi.jow_mana)));
        self.last.set(si(m, now, self.last.v()));
        self.swing.set(self.swing.v() + (m & self.d.swing.v()));
        let wake = (self.blocked.v() & self.jow.v() & mf(mana.simd_gt(f(0.0)))) | (m & on(fi.watches_swings));
        self.poke_all(wake, now);
        if DYN { self.procs(&t, 7 | HOLY, m, now, vm) }
    }

    /// Item effects off hits: damage that needs no dice is added by its chance, the rest goes to the slow path.
    #[inline(always)]
    fn procs(&mut self, t: &Tally, kinds: u32, m: I, now: I, vm: F) {
        let fi = self.f;
        if fi.uses.iter().any(|u| u.stack.is_some_and(|k| k.p > 0.0)) {
            let n = (t.n[0] + t.n[1] + t.n[2]).to_array();
            let at = now.to_array();
            for l in 0..N { for _ in 0..n[l] as u32 { self.roll_stacks(l, at[l]) } }
        }
        let mut luck = f(0.0);
        for (k, p) in fi.procs.iter().enumerate() {
            if p.mask & kinds == 0 { continue }
            let pick = |a: [F; 4]| { let mut x = f(0.0); for (b, v) in [(WHITE, a[0]), (SPECIAL, a[1]), (WIND, a[2]), (HOLY, a[3])] { if p.mask & b != 0 { x += v } } x };
            if p.icd == 0 { if let [PAct::Dmg { e, min, max, apc, phys, leech }] = p.act[..] {
                let n = pick([t.white, t.special, t.wind, t.holy]) * f(p.p);
                let d = if phys { (f((min + max) * 0.5) + f(apc) * self.d.ap.v() + self.d.phys.v()) * self.d.blow.v() * vm } else { f(e) };
                self.dmg.set(self.dmg.v() + n * d);
                if phys { luck += pick(t.n) * f(p.p / T16) * self.d.crit.v().round_float() * self.d.land.v() } else if !leech { luck += pick(t.n) * f(p.p) * self.d.ocrit.v() }
                continue;
            } }
            let n = pick(t.n);
            // the chance that at least one of them sets it off
            let c = n * f(p.p) * (f(1.0) - f(0.5 * p.p) * (n - f(1.0)).fast_max(f(0.0)));
            self.set_off(k, m & mf(n.simd_gt(f(0.0))), c, now);
        }
        // their crits count for Vengeance
        if fi.veng_max > 0 {
            let key = self.key.v();
            let hope = m & mf(luck.simd_gt(f(0.0)));
            if bits(hope) != 0 { let c = hope & mf(hi(draw(&mut self.rx, hope, key)).round_float().simd_lt(luck * f(T16))); if bits(c) != 0 { let vm = self.vm(now); self.avenge(one(c), now, vm) } }
        }
    }
    /// Rolls effect `k` in the lanes of `m` at the chance `c`.
    #[inline(always)]
    fn set_off(&mut self, k: usize, m: I, c: F, now: I) {
        let key = self.key.v();
        let m = m & now.simd_ge(self.p_ready[k].v());
        if bits(m) == 0 { return }
        let u = draw(&mut self.rx, m, key);
        let go = bits(m & mf((cast::<U, I>(u >> 1u32)).round_float().simd_lt(c * f(2147483648.0))));
        if go == 0 { return }
        let (t, p) = (now.to_array(), &self.f.procs[k]);
        for l in each(go) {
            if p.icd > 0 { self.p_ready[k][l] = t[l] + p.icd }
            for a in &p.act { self.act(l, t[l], a, k, false) }
        }
    }

    // -------------------------------------------------------------------------------------------- one look
    /// How long after a random moment the player looks: the residual life of looks every 150 to 350 ms. `u` is 16 bits.
    #[inline(always)]
    fn residual(&self, u: I) -> I {
        let (lo_, w) = (self.f.react_lo as f32, self.f.react_span as f32);
        let a = u.round_float() * f((lo_ + 0.5 * w) / T16);
        let late = f(lo_ + w) - (f(w * w) - f(2.0 * w) * (a - f(lo_))).max(f(0.0)).sqrt();
        sf(mf(a.simd_le(f(lo_))), a, late).fast_trunc_int()
    }

    #[inline(always)]
    fn looks<const DYN: bool>(&mut self, m: I, now: I) {
        let fi = self.f;
        let prog = &fi.prog.lanes;
        let late = bits(m & now.simd_ge(self.slow_at.v()));
        if late != 0 { self.catch_up_all(late, now) }
        let busy = self.gcd.v().simd_gt(now);
        if DYN { let u = bits(m & !busy & now.simd_ge(self.u_next.v())); if u != 0 { let t = now.to_array(); for l in each(u) { self.use_items(l, t[l]) } } }
        let key = self.key.v();
        let ms = f(1e-6);

        // ---- mana at the rate of the five second rule
        let at = si(m, now, self.m_at.v());
        let a = self.m_at.v();
        let mid = self.fsr.v().max(a).min(at);
        let mut mana = (self.mana.v() + ((mid - a).round_float() * f(fi.mana_cast) + (at - mid).round_float() * f(fi.mana_free)) * ms).min(f(fi.max_mana));
        self.m_at.set(at);

        // ---- what the rotation reads
        let ru = draw(&mut self.rr, m, key);
        let react = i(fi.react_lo) + cast::<U, I>(((ru >> 16u32) * U::splat(fi.react_span >> 4)) >> 12u32);
        let seal = self.seal_up(now);
        let vn = and(self.t[F_VENG].v().simd_gt(now), self.veng.v());
        let mut x = [f(0.0); NX];
        for &k in &prog.uses {
            let k = k as usize;
            let copies = |s: usize| and(self.t[F_ECHO].v().simd_gt(now) & self.echo.v().simd_eq(i(s as i32)), self.copies.v());
            x[k & (NX - 1)] = match k {
                F_SWING => (self.swing.v() - now).round_float() * ms, F_AGO => (self.last.v() - now).round_float() * ms, F_TIME => (i(0) - now).round_float() * ms, F_GCD => (self.gcd.v() - now).round_float() * ms,
                F_MANA => mana, F_EC => copies(COMMAND), F_ER => copies(RIGHT), F_EF => copies(FURY), F_VS => vn,
                F_JS => (self.t[F_JUDGE].v() - self.swing.v()).round_float() * ms, F_SS => (self.t[F_SEAL].v() - self.swing.v()).round_float() * ms,
                _ => (self.t[k].v() - now).round_float() * ms,
            };
        }
        let state: U = cast(seal + (self.favor.v() & i(5)));
        let mut p = [f(0.0); NP];
        for (k, (fx, c)) in prog.prods.iter().enumerate() { p[k.min(NP - 1)] = x[(*fx as usize) & (NX - 1)] * f(*c) }

        // ---- the first line that holds, and the soonest any line can
        let (mut act, mut found, mut shut, mut best) = (i(0), i(0), i(0), f(1e9));
        for b in &prog.boxes {
            let mut need = b.gate.v().shuffle_wrapping(state).fast_max(and(shut, f(1e9)));
            for (k, c) in &prog.rows[b.rows.clone()] { need = need.fast_max(p[(*k as usize).min(NP - 1)] + f(*c)) }
            let open = mf(need.simd_le(f(EPS)));
            if b.pool {
                let sat = open & !shut & !found;
                let mut out = f(1e9);
                for (k, c) in &prog.rows[b.exits.clone()] { out = out.fast_min((p[(*k as usize).min(NP - 1)] + f(*c)).fast_max(f(0.0))) }
                best = best.fast_min(sf(sat, out, f(1e9)));
                shut = shut | sat;
            } else {
                act = si(open & !found, i(b.act), act);
                found = found | open;
                best = best.fast_min(need);
            }
        }
        // a spell pressed inside the queue window goes off as its cooldown ends
        let q = self.q_at.v();
        let fire = q.simd_le(now);
        act = si(fire, self.q_act.v(), act);
        let go = m & (found | fire);
        if fi.slips { act = self.slip(act, go, mana, now) }
        let is = |a: Action| act.simd_eq(i(a as i32)) & go;

        // ---- nothing to press: back to the end of the global cooldown, or asleep until just after a line opens
        let idle = m & !go;
        let next = now + react;
        let open = now + (best.fast_max(f(0.0)) * f(1e6)).fast_min(f(9e8)).fast_trunc_int();
        let open = if DYN { open.min(self.u_next.v().max(now)) } else { open };
        let soon = next.simd_ge(open);
        let mut look = si(idle, si(busy, self.gcd.v(), si(soon, next, open + self.residual(lo(ru)))), self.look.v());
        let mut known = si(idle & !busy, soon, self.known.v());
        self.blocked.set(si(idle & !busy, mf(mana.simd_lt(f(fi.prog.mana_top))), self.blocked.v()));

        // ---- what can be pressed 0.4 s early
        let (judge, strike, cons, shock, exo, ham) = (is(Action::Judge), is(Action::Strike), is(Action::Consecration), is(Action::Shock), is(Action::Exorcism), is(Action::Hammer));
        let ready = (judge & self.t[F_JUDGE].v()) | (strike & self.t[F_STRIKE].v()) | (cons & self.t[F_CONS].v()) | (shock & self.t[F_SHOCK].v()) | (exo & self.t[F_EXO].v()) | (ham & self.t[F_HAMMER].v());
        let wait = (judge | strike | cons | shock | exo | ham) & ready.simd_gt(now);
        self.q_act.set(si(wait, act, self.q_act.v()));
        self.q_at.set(si(wait, ready, si(m, i(NEVER), q)));
        look = si(wait, ready.min(next), look);
        known = known | wait;
        let mut done = go & !wait;

        // ---- seals; a player who is late for them hesitates
        let (c1, c2, c3, c4) = (is(Action::Command), is(Action::Righteousness), is(Action::Crusader), is(Action::Fury));
        let mut sealing = (c1 | c2 | c3 | c4) & done;
        if fi.late_seal > 0 {
            let fresh = sealing & !self.saw.v();
            let d = delay(&mut self.rr, fresh, key, fi.late_seal);
            self.late.set(si(fresh, now + d, self.late.v()));
            let hold = sealing & self.late.v().simd_gt(now);
            self.saw.set(si(sealing, hold, self.saw.v()));
            look = si(hold, self.late.v(), look);
            known = known | hold;
            sealing = sealing & !hold;
            done = done & !hold;
        }
        let new_seal = (c1 & i(COMMAND as i32)) | (c2 & i(RIGHT as i32)) | (c3 & i(ASSIGNED as i32)) | (c4 & i(FURY as i32));
        self.seal.set(si(sealing, new_seal, self.seal.v()));
        self.t[F_SEAL].set(si(sealing, now + i(fi.seal_dur), self.t[F_SEAL].v()));
        let mut cost = and(c1, f(fi.c_seal[COMMAND])) + and(c2, f(fi.c_seal[RIGHT])) + and(c3, f(fi.c_seal[ASSIGNED])) + and(c4, f(fi.c_seal[FURY]));

        // ---- the strikes and spells, all at once
        let done6 = |x: I| x & done;
        let (judge, strike, cons, shock, exo, ham) = (done6(judge), done6(strike), done6(cons), done6(shock), done6(exo), done6(ham));
        cost += and(judge, f(fi.c_judge)) + and(strike, f(fi.strike.cost)) + and(cons, f(fi.cons.cost)) + and(shock, f(fi.shock.cost)) + and(exo, f(fi.exo.cost)) + and(ham, f(fi.hammer.cost));
        let cost = and(done, cost);
        mana -= cost;
        self.fsr.set(si(mf(cost.simd_gt(f(0.0))), now + i(5 * S1), self.fsr.v()));
        let cd = |me: &mut Self, k: usize, m: I, c: i32| { let t = me.t[k].v(); me.t[k].set(si(m, now + i(c), t)) };
        cd(self, F_STRIKE, strike, fi.strike.cd); cd(self, F_CONS, cons, fi.cons.cd); cd(self, F_SHOCK, shock, fi.shock.cd); cd(self, F_EXO, exo, fi.exo.cd); cd(self, F_HAMMER, ham, fi.hammer.cd);
        let slow = if fi.slips { delay(&mut self.rr, judge, key, fi.late_judge) } else { i(0) };
        self.t[F_JUDGE].set(si(judge, now + i(fi.judge_cd) + slow, self.t[F_JUDGE].v()));
        let vm = self.vm(now);
        let g = self.ground(now);
        let (joc, jor, jof, joa) = (judge & seal.simd_eq(i(COMMAND as i32)), judge & seal.simd_eq(i(RIGHT as i32)), judge & seal.simd_eq(i(FURY as i32)), judge & seal.simd_eq(i(ASSIGNED as i32)));
        let hits = strike | joc | jor | jof | shock | exo | ham;
        let favor = shock & self.favor.v();
        let mut dmg = and(strike, self.hit(H_STRIKE, vm)) + and(joc, self.hit(H_JOC, vm)) + and(shock, self.hit(H_SHOCK, vm) * sf(favor, self.d.favor.v(), f(1.0))) + and(ham, self.hit(H_HAMMER, vm));
        if fi.env.evil { dmg += and(exo, self.hit(H_EXO, vm)) }
        let odd = jor | jof;
        if bits(odd) != 0 { dmg += and(jor, self.hit(H_JOR, vm)) + and(jof, self.hit(H_JOF, vm)) }
        self.dmg.set(self.dmg.v() + dmg * g);
        self.favor.set(self.favor.v() & !shock);

        // ---- Consecration: what is left of the last one, then the new one
        if bits(cons) != 0 {
            self.settle_all(cons, now, vm);
            self.cons.set(si(cons, now, self.cons.v()));
            self.paid.set(and(!cons, self.paid.v()));
            self.mark.set(si(cons, now + i(fi.cons_ticks * S1 + 600_000), self.mark.v()));
        }

        // ---- dice for what they set off
        let (a, b) = (draw(&mut self.rc, hits | cons, key), draw(&mut self.rc, hits | cons, key));
        let spell = shock | exo | cons;
        let shot = jor | jof | ham;
        let d = &self.d;
        let miss = (strike & d.strike.v()) | (joc & d.miss.v()) | (shot & d.rmiss.v()) | (spell & d.smiss.v());
        let luck = ((strike | joc) & d.crit.v()) | (shot & d.rcrit.v()) | (spell & d.scrit.v());
        let luck = si(favor, i(65536), luck + (shock & i((fi.shock.crit * T16) as i32)) + (strike & i((fi.strike.crit * T16) as i32)));
        let landed = (hits | cons) & hi(a).simd_ge(miss);
        let mut crits = one(landed & hits & lo(a).simd_lt(luck));
        let mut gain = one(landed & bit(b, 0));
        let melee = strike | joc;
        let mut t = Tally { white: f(0.0), special: and(strike, f(1.0) - d.strike.v().round_float() * f(1.0 / T16)) + and(joc, d.sure.v()), wind: f(0.0), holy: f(0.0), n: [f(0.0), one(landed & melee), f(0.0), f(0.0)] };
        if bits(melee) != 0 && fi.wf {
            // the totem answers a landed ability, and the seal the totem
            let up = melee & now.simd_ge(self.wf.v());
            let (cmd, rgt, fury) = (seal.simd_eq(i(COMMAND as i32)) & now.simd_ge(self.soc.v()), seal.simd_eq(i(RIGHT as i32)), seal.simd_eq(i(FURY as i32)));
            let n = and(up, t.special * f(0.2) * d.land.v());
            let more = n * (self.hit(H_WF, vm) + (and(cmd, f(fi.soc_p) * self.hit(H_SOC, vm)) + and(rgt, self.hit(H_SOR, vm)) + and(fury, self.hit(H_SOF, vm))) * g);
            self.dmg.set(self.dmg.v() + more);
            t.wind = n; t.special += and(cmd, n * f(fi.soc_p) * d.land.v()); t.holy = and(rgt | fury, n);
            let wind = up & landed & (hi(b)).simd_lt(i(13107));
            if bits(wind) != 0 {
                let (c, e) = (draw(&mut self.rc, wind, key), draw(&mut self.rc, wind, key));
                let windl = wind & hi(c).simd_ge(self.d.avoid.v());
                let soc = windl & cmd & mf(lo(c).round_float().simd_lt(f(fi.soc_p * T16)));
                let ext = windl & (rgt | fury);
                crits += one(windl & hi(e).simd_lt(self.d.bcrit.v())) + one((soc | ext) & lo(e).simd_lt(self.d.crit.v()));
                gain += one(windl & bit(b, 1)) + one(soc & bit(b, 2));
                t.n[1] += one(soc); t.n[2] = one(windl); t.n[3] = one(ext);
                self.wf.set(si(wind, now + i(100_000), self.wf.v()));
                self.soc.set(si(soc, now + i(fi.soc_icd), self.soc.v()));
                let tc = self.t[F_CRUSADER].v();
                self.t[F_CRUSADER].set(si(windl & tc.simd_gt(now), now + i(fi.crusader_dur), tc));
            }
        }
        if fi.env.arbiter { let tc = self.t[F_CRUSADER].v(); self.t[F_CRUSADER].set(si(strike & landed & tc.simd_gt(now), now + i(fi.crusader_dur), tc)) }
        mana += and(self.jow.v(), gain * f(fi.jow_mana));
        if fi.refund > 0.0 {
            let back = judge & (lo(b) >> 3u32).simd_lt(i((fi.refund_p * 8192.0).ceil() as i32));
            mana += and(back, (and(joc, f(fi.c_seal[COMMAND])) + and(jor, f(fi.c_seal[RIGHT])) + and(joa, f(fi.c_seal[ASSIGNED])) + and(jof, f(fi.c_seal[FURY]))) * f(fi.refund));
        }
        if fi.wild_sky > 0 { let ts = self.t[F_STRIKE].v(); self.t[F_STRIKE].set(si(judge, ts - i(fi.wild_sky), ts)) }
        if bits(joa) != 0 { let t = now.to_array(); for l in each(bits(joa)) { self.assigned(l, t[l]) } }
        self.avenge(crits, now, vm);

        // ---- the next look: after a Judgement at once, otherwise when Judgement or everything is ready again
        let timed = strike | cons | shock | exo | ham | sealing;
        let mut gcd = si(strike, i(1_500_000), self.d.gcd.v());
        if bits(ham) != 0 { gcd = si(ham, self.d.hammer_gcd.v(), gcd); self.swing.set(self.swing.v() + (ham & self.d.cast.v())) }
        let gap = if fi.slips { delay(&mut self.rr, timed, key, fi.gap) } else { i(0) };
        let over = si(timed, now + gcd + gap, self.gcd.v());
        self.gcd.set(over);
        look = si(timed, over.min(self.t[F_JUDGE].v().max(next)), si(done, now, look));
        self.blocked.set(self.blocked.v() & !done);
        self.look.set(look);
        self.known.set(known | done);
        self.mana.set(mana);
        if DYN {
            if bits(hits) != 0 { self.procs(&t, 7 | HOLY, melee, now, vm) }
            for (k, p) in fi.procs.iter().enumerate() {
                if p.mask & (MAGIC | FAR | VERDICT | GROUND | CASTS) == 0 { continue }
                let mut h = i(0);
                if p.mask & MAGIC != 0 { h = h | (landed & (shock | exo)) } if p.mask & FAR != 0 { h = h | (landed & shot) } if p.mask & VERDICT != 0 { h = h | judge } if p.mask & CASTS != 0 { h = h | judge | sealing | cons | shock | exo } if p.mask & GROUND != 0 { h = h | (landed & cons) }
                if bits(h) != 0 { self.set_off(k, h, f(p.p), now) }
            }
        }

        // ---- nothing to press: time for an explosive
        if !fi.bombs.is_empty() {
            let go = bits(idle & !busy & now.simd_ge(self.bomb_at.v()));
            if go != 0 { let (t, b) = (now.to_array(), best.to_array()); for l in each(go) { self.throw(l, t[l], b[l]) } }
        }
        // ---- the rare rest, a lane at a time
        if prog.slow { let odd = bits(done & !(timed | judge)); if odd != 0 { let (t, ac) = (now.to_array(), act.to_array()); for l in each(odd) { self.odd(l, t[l], ac[l]) } } }
    }

    // -------------------------------------------------------------------------------------------- mistakes, as in engine.rs
    #[inline(never)]
    fn slip(&mut self, act: I, go: I, mana: F, now: I) -> I {
        let fi = self.f;
        if fi.wrong == 0 { return act }
        let is = |a: Action| act.simd_eq(i(a as i32)) & go;
        let can = |k: usize, c: f32| self.t[k].v().simd_le(now) & mf(mana.simd_ge(f(c)));
        let (s, c) = (is(Action::Strike) & can(F_CONS, fi.cons.cost), is(Action::Consecration) & can(F_STRIKE, fi.strike.cost));
        let (k, r) = (is(Action::Command) & mf(mana.simd_ge(f(fi.c_seal[RIGHT]))), is(Action::Righteousness) & on(fi.env.has_command) & mf(mana.simd_ge(f(fi.c_seal[COMMAND]))));
        let u = draw(&mut self.rr, s | c | k | r, self.key.v());
        let w = hi(u).simd_lt(i(fi.wrong as i32));
        let to = |m: I, a: Action, o: I| si(m & w, i(a as i32), o);
        to(s, Action::Consecration, to(c, Action::Strike, to(k, Action::Righteousness, to(r, Action::Command, act))))
    }

    // -------------------------------------------------------------------------------------------- slow path
    /// The judgement this paladin keeps on the boss lands.
    #[cold]
    #[inline(never)]
    fn assigned(&mut self, l: usize, now: i32) {
        self.t[F_CRUSADER][l] = now + self.f.crusader_dur;
        if self.f.own_jow { self.jow[l] = -1 }
        if self.f.crusader > 0.0 && self.s[l].judged == 0 { self.settle(l, now); self.s[l].judged = 1; self.refresh(l) }
    }
    #[cold]
    #[inline(never)]
    fn odd(&mut self, l: usize, now: i32, act: i32) {
        let f = self.f;
        let u = self.s[l].rng.f();
        if act == Action::Favor as i32 { self.mana[l] -= f.c_favor; self.fsr[l] = now + 5 * S1; self.favor[l] = -1; self.t[F_FAVOR][l] = now + f.favor_cd }
        else if act == Action::Potion as i32 { let (a, b) = f.potion.unwrap(); self.mana[l] = (self.mana[l] + a + (b - a) * u).min(f.max_mana); self.t[F_POT][l] = now + 120 * S1 }
        else if act == Action::Rune as i32 { let (a, b) = f.rune.unwrap(); self.mana[l] = (self.mana[l] + a + (b - a) * u).min(f.max_mana); self.t[F_RUNE][l] = now + 120 * S1 }
        else {
            // Swift Judgement
            self.t[F_SWIFT][l] = now + f.swift_cd;
            self.lane_procs(l, now, CASTS, false);
            let seal = if self.t[F_SEAL][l] > now { self.seal[l] as usize } else { NONE };
            let d = self.lane_derived(l);
            let (h, miss, luck, kind) = match seal { COMMAND => (H_JOC, d.miss, d.crit, SPECIAL), RIGHT => (H_JOR, d.rmiss, d.rcrit, FAR), FURY => (H_JOF, d.rmiss, d.rcrit, FAR), _ => { self.assigned(l, now); (NA, 1.0, 0.0, 0) } };
            if h < NA {
                self.dmg[l] += self.lane_hit(h, l, now) * self.lane_ground(l, now);
                let land = u >= miss;
                if land && self.s[l].rng.f() < 0.5 && self.jow[l] != 0 { self.mana[l] += f.jow_mana }
                if land { self.lane_procs(l, now, kind, false) }
                if land && kind == SPECIAL && self.s[l].rng.f() < 0.2 { self.lane_wind(l, now) }
                if land && self.s[l].rng.f() < luck { self.lane_crit(l, now) }
            }
            if self.s[l].rng.f() < f.refund_p { self.mana[l] += f.refund * f.c_seal[seal] }
            if f.wild_sky > 0 { self.t[F_STRIKE][l] -= f.wild_sky }
        }
        self.look[l] = now;
    }
    fn lane_derived(&self, l: usize) -> Derived {
        let (s, f) = (&self.s[l], self.f);
        if f.dynamic && active(&s.dy) { derive(f, &s.dy, f.armor - f.sunder_armor * s.stacks as f32, if s.judged == 1 { f.crusader.max(f.other_crusader) } else { f.other_crusader }) } else { self.r.table[s.stacks][s.judged] }
    }
    fn lane_vm(&self, l: usize, now: i32) -> f32 { 1.0 + self.f.vengeance * if self.t[F_VENG][l] > now { self.veng[l] } else { 0.0 } }
    fn lane_ground(&self, l: usize, now: i32) -> f32 { 1.0 + if self.mark[l] > now { self.f.ground } else { 0.0 } }
    fn lane_hit(&self, h: usize, l: usize, now: i32) -> f32 { self.d.a[h][l] * self.lane_vm(l, now) + self.d.b[h][l] }
    fn lane_crit(&mut self, l: usize, now: i32) {
        if self.f.veng_max == 0 { return }
        let n = if self.t[F_VENG][l] > now { self.veng[l] } else { 0.0 };
        if n < self.f.veng_max as f32 { self.settle(l, now) }
        self.veng[l] = (n + 1.0).min(self.f.veng_max as f32);
        self.t[F_VENG][l] = now + self.f.veng_dur;
    }
    /// The totem answers for sure: its strike, and what the seal makes of it.
    fn lane_wind(&mut self, l: usize, now: i32) {
        if !self.f.wf || now < self.wf[l] { return }
        self.wf[l] = now + 100_000;
        if self.s[l].rng.f() >= self.d.land[l] { return }
        self.dmg[l] += self.lane_hit(H_WF, l, now);
        self.lane_struck(l, now);
        self.lane_procs(l, now, WIND, false);
        if self.jow[l] != 0 && self.s[l].rng.f() < 0.5 { self.mana[l] += self.f.jow_mana }
    }
    /// A landed swing or strike of the totem: the seal answers.
    fn lane_struck(&mut self, l: usize, now: i32) {
        let f = self.f;
        if self.t[F_CRUSADER][l] > now { self.t[F_CRUSADER][l] = now + f.crusader_dur }
        let (g, seal) = (self.lane_ground(l, now), if self.t[F_SEAL][l] > now { self.seal[l] as usize } else { NONE });
        match seal {
            COMMAND => if now >= self.soc[l] && self.s[l].rng.f() < f.soc_p {
                self.soc[l] = now + f.soc_icd;
                self.dmg[l] += self.lane_hit(H_SOC, l, now) * g;
                if self.s[l].rng.f() < self.d.land[l] { self.lane_procs(l, now, SPECIAL, false); if self.jow[l] != 0 && self.s[l].rng.f() < 0.5 { self.mana[l] += f.jow_mana } if self.s[l].rng.f() < 0.2 { self.lane_wind(l, now) } }
            },
            RIGHT | FURY => { self.dmg[l] += self.lane_hit(if seal == RIGHT { H_SOR } else { H_SOF }, l, now) * g; self.lane_procs(l, now, HOLY, false) }
            _ => {}
        }
        if seal != NONE && seal != ASSIGNED && self.s[l].rng.f() < self.d.crit[l] as f32 / T16 { self.lane_crit(l, now) }
    }
    fn lane_procs(&mut self, l: usize, now: i32, kind: u32, extra: bool) {
        let f = self.f;
        for (k, p) in f.procs.iter().enumerate() {
            if p.mask & kind == 0 || now < self.p_ready[k][l] || self.s[l].rng.f() >= p.p { continue }
            if p.icd > 0 { self.p_ready[k][l] = now + p.icd }
            for a in &p.act { self.act(l, now, a, k, extra) }
        }
    }
    /// An extra attack, with everything a swing sets off except more extra attacks and stored seals.
    fn extra_swing(&mut self, l: usize, now: i32) {
        self.dmg[l] += self.lane_hit(H_WHITE, l, now);
        if self.s[l].rng.f() >= self.d.land[l] { return }
        self.lane_struck(l, now);
        if self.jow[l] != 0 && self.s[l].rng.f() < 0.5 { self.mana[l] += self.f.jow_mana }
        if self.s[l].rng.f() < 0.2 { self.lane_wind(l, now) }
        self.lane_procs(l, now, WHITE, true);
        if self.s[l].rng.f() < self.d.wcrit[l] as f32 / T16 { self.lane_crit(l, now) }
    }
    #[inline(always)]
    fn refresh(&mut self, l: usize) { let d = self.lane_derived(l); self.d.set(l, &d, self.f) }
    fn touch(&mut self, l: usize) { let s = &self.s[l]; self.slow_at[l] = s.armor_next.min(s.aux) }

    #[cold]
    #[inline(never)]
    fn catch_up_all(&mut self, late: u32, now: I) { let t = now.to_array(); for l in each(late) { self.catch_up(l, t[l]) } }
    /// Runs the lane's slow events up to `now` in time order.
    fn catch_up(&mut self, l: usize, now: i32) {
        loop {
            let (a, x) = (self.s[l].armor_next, self.s[l].aux);
            let k = a.min(x);
            if k > now { break }
            if a <= x {
                // armor changes nothing about Holy damage, so the ticks of Consecration can wait
                let s = &mut self.s[l];
                s.stacks += 1;
                s.armor_next = if s.stacks >= 5 { NEVER } else { a + 1_500_000 };
                self.refresh(l);
            } else { self.expire(l, k) }
        }
        self.touch(l);
    }
    fn settle(&mut self, l: usize, now: i32) {
        let due = ((now - self.cons[l]) / S1).min(self.f.cons_ticks) as f32;
        let n = due - self.paid[l];
        if n > 0.0 { self.dmg[l] += n * self.lane_hit(H_CONS, l, now) * (1.0 + self.f.ground); self.paid[l] = due }
    }
    fn gain(&mut self, l: usize, b: usize, now: i32) {
        let bf = &self.f.buffs[b];
        let s = &mut self.s[l];
        let n0 = s.b_n[b];
        s.b_n[b] = (n0 + 1).min(bf.max);
        s.b_exp[b] = now + bf.dur;
        s.aux = s.aux.min(s.b_exp[b]);
        if s.b_n[b] != n0 { self.recalc(l, now) }
        self.buff_timer(l);
        self.touch(l);
    }
    fn buff_timer(&mut self, l: usize) { let s = &self.s[l]; let mut m = -NEVER / 2; for b in 0..self.f.buffs.len().min(NBUF) { if s.b_n[b] > 0 { m = m.max(s.b_exp[b]) } } self.t[F_BUFF][l] = m }
    fn recalc(&mut self, l: usize, now: i32) {
        self.settle(l, now);
        let mut d = STILL;
        for (b, x) in self.f.buffs.iter().enumerate() { add(&mut d, x, self.s[l].b_n[b]) }
        self.s[l].dy = d;
        let old = self.d.swing[l];
        self.refresh(l);
        let new = self.d.swing[l];
        if new != old && self.swing[l] > now { self.swing[l] = now + ((self.swing[l] - now) as i64 * new as i64 / old as i64) as i32 }
    }
    fn expire(&mut self, l: usize, now: i32) {
        let f = self.f;
        let (mut next, mut ch) = (NEVER, false);
        for b in 0..f.buffs.len().min(NBUF) {
            let s = &mut self.s[l];
            if s.b_n[b] > 0 && s.b_exp[b] <= now { s.b_n[b] = 0; s.b_exp[b] = NEVER; ch = true }
            next = next.min(s.b_exp[b]);
        }
        if self.s[l].stack_next <= now {
            self.s[l].stack_next = NEVER;
            for u in &f.uses { if let (Some(st), Some(b)) = (u.stack, u.buff) { if st.every > 0 && self.s[l].b_n[b] > 0 {
                let s = &mut self.s[l];
                s.b_n[st.buff] = (s.b_n[st.buff] + 1).min(f.buffs[st.buff].max); s.b_exp[st.buff] = s.b_exp[b];
                next = next.min(s.b_exp[b]);
                s.stack_next = now + st.every;
                ch = true;
            } } }
        }
        next = next.min(self.s[l].stack_next);
        for p in 0..8 {
            let (t, n, d, src, per) = self.s[l].pdot[p];
            if n > 0 && t <= now {
                self.dmg[l] += d;
                self.s[l].pdot[p] = if n > 1 { (t + per, n - 1, d, src, per) } else { (NEVER, 0, 0.0, 0, S1) };
            }
            next = next.min(self.s[l].pdot[p].0);
        }
        self.s[l].aux = next;
        if ch { self.recalc(l, now); self.buff_timer(l) }
    }
    /// As in engine.rs.
    #[cold]
    #[inline(never)]
    fn throw(&mut self, l: usize, now: i32, n: f32) {
        let v = &self.f.bombs;
        let Some(k) = (0..v.len()).find(|&k| self.bomb[k][l] <= now) else { return };
        let b = v[k];
        if n < b.cast as f32 * 0.55e-6 { return }
        for j in 0..v.len() { self.bomb[j][l] = if j == k { now + b.cd } else { self.bomb[j][l].max(now + b.wait) } }
        self.bomb_at[l] = (0..v.len()).map(|j| self.bomb[j][l]).min().unwrap();
        self.dmg[l] += b.e;
        if self.s[l].rng.f() < self.d.ocrit[l] { self.lane_crit(l, now) }
        if b.cast > 0 { self.gcd[l] = now + b.cast; self.look[l] = self.gcd[l]; self.blocked[l] = 0; self.known[l] = -1; self.swing[l] = self.swing[l].max(self.gcd[l]) }
    }
    fn poke(&mut self, l: usize, now: i32) {
        if self.gcd[l] <= now && self.known[l] == 0 {
            let (lo, w) = (self.f.react_lo as f32, self.f.react_span as f32);
            let a = self.s[l].rng.f() * (lo + 0.5 * w);
            let k = if a <= lo { a } else { lo + w - (w * w - 2.0 * w * (a - lo)).max(0.0).sqrt() };
            self.look[l] = self.look[l].min(now + k as i32);
            self.known[l] = -1;
        }
    }
    fn roll_stacks(&mut self, l: usize, now: i32) {
        let f = self.f;
        for u in &f.uses { if let (Some(st), Some(b)) = (u.stack, u.buff) { if st.p > 0.0 && self.s[l].b_n[b] > 0 && self.s[l].rng.f() < st.p {
            let s = &mut self.s[l];
            s.b_n[st.buff] = (s.b_n[st.buff] + 1).min(f.buffs[st.buff].max); s.b_exp[st.buff] = s.b_exp[b]; s.aux = s.aux.min(s.b_exp[b]);
            self.recalc(l, now);
            self.touch(l);
        } } }
    }
    fn act(&mut self, l: usize, now: i32, a: &PAct, src: usize, extra: bool) {
        match *a {
            PAct::Dmg { e, min, max, apc, phys, leech } => { let d = if phys { ((min + max) * 0.5 + apc * self.d.ap[l] + self.d.phys[l]) * self.d.blow[l] * self.lane_vm(l, now) } else { e }; self.dmg[l] += d; let c = if phys { self.d.land[l] * self.d.crit[l] as f32 / T16 } else if leech { 0.0 } else { self.d.ocrit[l] }; if self.f.veng_max > 0 && self.s[l].rng.f() < c { self.lane_crit(l, now) } }
            PAct::Dot { tick, n, per } => {
                let s = &mut self.s[l];
                let slot = (0..8).find(|&k| s.pdot[k].1 > 0 && s.pdot[k].3 == src).or_else(|| (0..8).find(|&k| s.pdot[k].1 == 0));
                if let Some(k) = slot { s.pdot[k] = (now + per, n, tick, src, per); s.aux = s.aux.min(now + per); self.touch(l) }
            }
            PAct::Buff(b) => { self.gain(l, b, now); self.poke(l, now) }
            PAct::Extra(n) => if !extra { for _ in 0..n { self.extra_swing(l, now) } },
            PAct::Mana(m) => { self.mana[l] += m; self.poke(l, now) }
        }
    }
    #[cold]
    #[inline(never)]
    fn use_items(&mut self, l: usize, now: i32) {
        let f = self.f;
        let mut next = NEVER;
        for k in 0..f.uses.len() {
            if self.s[l].u_ready[k] <= now {
                let u = &f.uses[k];
                let pot = self.t[F_POT][l];
                if u.cat == CAT_POT && pot > now { self.s[l].u_ready[k] = pot; next = next.min(pot); continue }
                self.s[l].u_ready[k] = now + u.cd;
                if u.cat == CAT_POT { self.t[F_POT][l] = now + u.catcd } else if u.cat != 0 { for j in 0..f.uses.len() { if j != k && f.uses[j].cat == u.cat { self.s[l].u_ready[j] = self.s[l].u_ready[j].max(now + u.catcd) } } }
                if let Some(b) = u.buff { self.gain(l, b, now) }
                if let Some(st) = u.stack { if st.every > 0 { let s = &mut self.s[l]; s.b_n[st.buff] = 1; s.b_exp[st.buff] = s.b_exp[u.buff.unwrap()]; s.stack_next = now + st.every; s.aux = s.aux.min(s.stack_next); self.recalc(l, now); self.touch(l) } }
                for a in &u.act { self.act(l, now, a, usize::MAX, false) }
            }
            next = next.min(self.s[l].u_ready[k]);
        }
        self.u_next[l] = next;
    }
}
/// the set bits of a lane mask
#[inline(always)]
fn each(mut m: u32) -> impl Iterator<Item = usize> { std::iter::from_fn(move || { if m == 0 { None } else { let l = m.trailing_zeros() as usize; m &= m - 1; Some(l) } }) }
