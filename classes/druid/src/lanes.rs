//! Sixteen fights in lockstep, one per SIMD lane, in expected-damage mode.
//!
//! Every lane goes through the same two passes: "auto attacks up to the player's next look" and "one look at the
//! rotation, and the cast it leads to". All of it is selects instead of branches, so sixteen fights that are doing
//! different things share the same instructions. Rare events (a buff starts or ends, a trinket is used, Innervate)
//! are handled one lane at a time in plain code; they touch the same arrays.
//!
//! `engine.rs` is the reference: `cargo test` holds the two to the same mean.
use crate::apl::*;
use crate::engine::*;
use crate::stats::*;
use crate::simd::*;
use bytemuck::cast;

// ---------------------------------------------------------------------------------------------- the rotation
/// The lines as `simd` takes them: timers and resources as seconds until they are in range, and the states that shut a line,
/// by combo points, Clearcasting and Prowl.
#[derive(Clone, Debug)]
pub struct LaneProgram { guide: Guide, slow: bool }
impl LaneProgram {
    pub fn new(lines: &[(Action, Range)]) -> LaneProgram {
        let (mut v, mut slow) = (vec![], false);
        for (a, r) in lines {
            let mut never = 0;
            for st in 0..N {
                let (cp, cc, stealth) = if st >= 12 { (0.0, st & 1, 1.0) } else { ((st % 6) as f32, st / 6, 0.0) };
                for (x, v) in [(F_CP, cp), (F_CC, cc as f32), (F_STEALTH, stealth)] { if v < r.lo[x] - EPS || v > r.hi[x] + EPS { never |= 1 << st } }
            }
            let (mut cells, mut exits) = (vec![], vec![]);
            let line = |x: usize, c: f32, b: f32| if x < NT { Cell::Line { x: x as u8, c: c * 1e-6, b } } else { Cell::Line { x: (FLOATS + x) as u8, c, b } };
            for x in 0..NF {
                if matches!(x, F_CP | F_CC | F_STEALTH) { continue }
                let (up, dn) = scale(x);
                if r.lo[x] > f32::NEG_INFINITY { cells.push(line(x, -up, r.lo[x] * up)) }
                if r.hi[x] < f32::INFINITY { cells.push(line(x, dn, -r.hi[x] * dn)) }
            }
            if *a == Action::Pool {
                // how long until the pool line itself stops holding
                for x in 0..NF {
                    let (up, dn) = scale(x);
                    if r.hi[x] < f32::INFINITY && up < 1.0 { exits.push(line(x, -up, r.hi[x] * up)) }
                    if r.lo[x] > f32::NEG_INFINITY && dn == 1.0 { exits.push(line(x, dn, -r.lo[x] * dn)) }
                }
            }
            slow |= matches!(a, Action::Innervate | Action::Tea | Action::Potion | Action::Rune);
            v.push(Step { act: *a as i32, pool: *a == Action::Pool, never, cells, exits });
        }
        let guide = Guide::new(v);
        LaneProgram { guide, slow }
    }
}
/// seconds per unit for a feature that is too low / too high
fn scale(x: usize) -> (f32, f32) { if x < NT { (1024.0, 1.0) } else if x == F_ENERGY || x == F_EPAY { (0.1, 1024.0) } else if x == F_MANA { (1.0 / 256.0, 1024.0) } else { (1024.0, 1024.0) } }

// ---------------------------------------------------------------------------------------------- per-lane numbers
/// `Derived`, one column per lane
#[repr(C)]
struct Cols {
    swing: A<i32>, w_avoid: A<i32>, s_avoid: A<i32>, s_miss: A<i32>, s_crit: A<i32>, b_crit: A<i32>,
    white: A<f32>, wf_white: A<f32>, wf_spec: A<f32>,
    dmg: [[A<f32>; 2]; 6], bite_cp: [A<f32>; 2], bite_en: [A<f32>; 2],
    rake_t: A<f32>, rip_b: A<f32>, rip_cp: A<f32>, rip_ap: A<f32>,
}
const COLS: usize = std::mem::size_of::<Cols>() / std::mem::size_of::<A<i32>>();
/// What is kept of a combination of armor and effects.
struct Kept { dy: Dyn, d: Derived, cols: [i32; COLS] }
impl Cols {
    /// The numbers of one lane, and back.
    #[inline(always)]
    fn all(&mut self) -> &mut [A<i32>; COLS] { let p: *mut Cols = self; unsafe { &mut *p.cast() } } // nothing but columns of 32 bits
    fn take(&mut self, l: usize) -> [i32; COLS] { let a = self.all(); std::array::from_fn(|k| a[k][l]) }
    #[inline(always)]
    fn give(&mut self, l: usize, v: &[i32; COLS]) { for (a, v) in self.all().iter_mut().zip(v) { a[l] = *v } }
    fn new() -> Cols { Cols { swing: ZI, w_avoid: ZI, s_avoid: ZI, s_miss: ZI, s_crit: ZI, b_crit: ZI, white: Z, wf_white: Z, wf_spec: Z, dmg: [[Z; 2]; 6], bite_cp: [Z; 2], bite_en: [Z; 2], rake_t: Z, rip_b: Z, rip_cp: Z, rip_ap: Z } }
    #[inline(always)]
    fn set(&mut self, l: usize, d: &Derived) {
        self.swing[l] = d.swing;
        // attack rolls use 16 bits here
        self.w_avoid[l] = (d.w_avoid >> 4) as i32; self.s_avoid[l] = (d.s_avoid >> 4) as i32; self.s_miss[l] = (d.s_miss >> 4) as i32; self.s_crit[l] = d.s_crit as i32; self.b_crit[l] = d.b_crit as i32;
        self.white[l] = d.white; self.wf_white[l] = d.wf_white; self.wf_spec[l] = d.wf_spec;
        for b in 0..2 {
            self.dmg[0][b][l] = d.shred[b]; self.dmg[1][b][l] = d.claw[b]; self.dmg[2][b][l] = d.rake[b]; self.dmg[3][b][l] = d.ravage[b]; self.dmg[4][b][l] = d.bite0[b];
            self.bite_cp[b][l] = d.bite_cp[b]; self.bite_en[b][l] = d.bite_en[b];
        }
        self.rake_t[l] = d.rake_t; self.rip_b[l] = d.rip_b; self.rip_cp[l] = d.rip_cp; self.rip_ap[l] = d.rip_ap;
    }
}

/// What only the slow path reads.
#[derive(Clone, Copy)]
struct Slow {
    b_exp: [i32; NBUF], b_n: [u32; NBUF], u_ready: [i32; NBUF], stack_next: i32, pdot: [(i32, i32, f32, usize, i32); 8],
    bounty: i32, bounty_tick: i32, aux: i32, stacks: usize, armor_next: i32, ff_on: usize, rng: Rng,
}

pub struct Lanes<'a> {
    r: &'a Ready<'a>, f: &'a Fighter,
    d: Cols, memo: Memo<Kept>, s: [Slow; W],
    swing: A<i32>, look: A<i32>, end: A<i32>, gcd: A<i32>,
    energy: A<f32>, e_at: A<i32>, cp: A<f32>,
    mana: A<f32>, m_at: A<i32>, fsr: A<i32>, inn_until: A<i32>, blocked: A<i32>,
    t: Timers,
    rip_cpt: A<f32>, rip_next: A<i32>, rake_next: A<i32>, cc: A<i32>, omen: A<i32>, wf: A<i32>,
    poised: A<i32>, stealth: A<i32>, q_at: A<i32>, q_act: A<i32>,
    slow_at: A<i32>, u_next: A<i32>, p_ready: Vec<A<i32>>,
    late_rip: A<i32>, late_rake: A<i32>, early_rip: A<i32>, early_rake: A<i32>,
    bomb: [A<i32>; NBOMB], bomb_at: A<i32>,
    desk: Desk,
    key: A<u32>, rw: A<u32>, rc: A<u32>, rr: A<u32>, rx: A<u32>,
    /// for `residual`, which fight after fight asks for
    wait: [A<f32>; 5],
    dmg: A<f32>,
}

/// How long a look takes at least, and how much longer at most, as `residual` needs it.
fn wait(f: &Fighter) -> [A<f32>; 5] {
    let (lo, w) = (f.react_lo as f32, f.react_span as f32);
    [(lo + 0.5 * w) / 65536.0, lo, lo + w, w * w, 2.0 * w].map(|x| A([x; W]))
}
/// A mistake's delay of up to `most`, in the lanes of `m`; as in engine.rs.
#[inline(always)]
fn delay(rr: &mut A<u32>, m: I, key: U, most: i32) -> I {
    if most == 0 { return i(0) }
    trunc(real(hi(draw(rr, m, key))) * f(most as f32 / 65536.0))
}
/// How the end of a bleed that was just put up will be noticed: how late, or too early.
#[inline(always)]
fn notice(rr: &mut A<u32>, m: I, key: U, fi: &Fighter) -> (I, I) {
    (delay(rr, m, key, fi.late_bleed), if fi.early == 0 { i(0) } else { hi(draw(rr, m, key)).simd_lt(i(fi.early as i32)) })
}

impl<'a> Lanes<'a> {
    /// To play so many batches.
    pub fn new(r: &'a Ready<'a>, batches: u64) -> Lanes<'a> {
        let f = r.f;
        let s = Slow { b_exp: [NEVER; NBUF], b_n: [0; NBUF], u_ready: [0; NBUF], stack_next: NEVER, pdot: [(NEVER, 0, 0.0, 0, S1); 8], bounty: 0, bounty_tick: NEVER, aux: NEVER, stacks: 0, armor_next: NEVER, ff_on: 0, rng: Rng(0) };
        Lanes { r, f, d: Cols::new(), memo: Memo::new(12, r.f.buffs.iter().map(|b| b.max)), s: [s; W], swing: ZI, look: ZI, end: ZI, gcd: ZI, energy: Z, e_at: ZI, cp: Z, mana: Z, m_at: ZI, fsr: ZI, inn_until: ZI, blocked: ZI, t: [ZI; FLOATS], rip_cpt: Z, rip_next: ZI, rake_next: ZI, cc: ZI, omen: ZI, wf: ZI, poised: ZI, stealth: ZI, q_at: ZI, q_act: ZI, slow_at: ZI, u_next: ZI, bomb: [ZI; NBOMB], bomb_at: ZI, p_ready: vec![ZI; f.procs.len()], late_rip: ZI, late_rake: ZI, early_rip: ZI, early_rake: ZI, desk: f.prog.lanes.guide.desk(batches), key: ZU, rw: ZU, rc: ZU, rr: ZU, rx: ZU, wait: wait(r.f), dmg: Z }
    }

    fn reset(&mut self, seed: u64, batch: u64, part: usize) {
        let f = self.f;
        // fight lengths are stratified: the 16 lanes split the range evenly, shifted from batch to batch
        let shift = (batch as f64 * 0.618_033_988_749_894_9 + (seed >> 12) as f64 * (1.0 / (1u64 << 52) as f64)).fract();
        let start = f.sunder as usize;
        for l in 0..W {
            let g = part * W + l; // the fight within its batch
            let h = mix(seed ^ (batch * N as u64 + g as u64).wrapping_mul(0xd134_2543_de82_ef95));
            let (a, b, c) = (mix(h ^ 1), mix(h ^ 2), mix(h ^ 3));
            self.key[l] = a as u32; self.rw[l] = (a >> 32) as u32; self.rc[l] = b as u32; self.rr[l] = (b >> 32) as u32; self.rx[l] = c as u32;
            self.end[l] = us(f.dur + f.var * (2.0 * (g as f64 + shift) / N as f64 - 1.0)).max(S1);
            // the regeneration tick's phase, stratified in another order
            self.e_at[l] = -((((g * 7) % N) as f64 + (c >> 40) as f64 / (1u64 << 24) as f64) * (100_000.0 / N as f64)) as i32;
            let s = &mut self.s[l];
            s.stacks = start; s.armor_next = if f.sunder { 1_500_000 } else { NEVER }; s.ff_on = 0; s.rng = Rng(mix(h ^ 4)); s.aux = NEVER;
            if f.dynamic { s.b_exp = [NEVER; NBUF]; s.b_n = [0; NBUF]; s.u_ready = [0; NBUF]; s.stack_next = NEVER; s.pdot = [(NEVER, 0, 0.0, 0, S1); 8]; s.bounty_tick = NEVER }
            self.d.set(l, &self.r.table[start][0]);
        }
        let zi = |x: i32| A([x; W]);
        self.swing = ZI; self.look = ZI; self.gcd = ZI; self.energy = A([100.0; W]); self.cp = Z; self.mana = A([f.max_mana; W]); self.m_at = ZI; self.fsr = ZI; self.inn_until = ZI; self.blocked = ZI;
        self.t = [ZI; FLOATS];
        for k in [F_RIP, F_RAKE, F_RIPDOWN, F_RAKEDOWN, F_BUFF] { self.t[k] = zi(-NEVER / 2) }
        self.t[F_LEFT] = self.end;
        self.t[F_FF] = zi(if f.ff_ext { NEVER } else { -NEVER / 2 });
        if !f.tea { self.t[F_TEA] = zi(NEVER) }
        self.rip_cpt = Z; self.rip_next = zi(NEVER); self.rake_next = zi(NEVER);
        self.cc = zi(if f.cc_start { 14_000_000 } else { -1 }); self.omen = zi(if f.cc_start { 9_000_000 } else { 0 }); self.wf = ZI;
        self.poised = zi(-1); self.stealth = zi(-(f.prowl as i32)); self.q_at = zi(NEVER); self.q_act = ZI;
        self.slow_at = zi(self.s[0].armor_next); self.u_next = zi(if f.uses.is_empty() { NEVER } else { 0 });
        for p in self.p_ready.iter_mut() { *p = ZI }
        self.late_rip = ZI; self.late_rake = ZI; self.early_rip = ZI; self.early_rake = ZI;
        self.bomb = [ZI; NBOMB]; self.bomb_at = zi(if f.bombs.is_empty() { NEVER } else { 0 });
        self.dmg = Z;
    }

    /// One batch: the DPS of 16 fights.
    pub fn run(&mut self, seed: u64, batch: u64) -> [f32; N] {
        let mut o = [0.0; N];
        for (part, o) in o.chunks_exact_mut(W).enumerate() { self.part(seed, batch, part, o) }
        o
    }
    fn part(&mut self, seed: u64, batch: u64, part: usize, o: &mut [f32]) {
        self.reset(seed, batch, part);
        let end = self.end.v();
        // the usual setup has none of the optional machinery; let the compiler drop it
        let f = self.f;
        let plain = !f.dynamic;
        loop {
            let (sw, now) = (self.swing.v(), self.look.v());
            let a = sw.simd_lt(now) & sw.simd_le(end);
            let b = now.simd_le(end) & !a;
            let (na, nb) = (bits(a).count_ones(), bits(b).count_ones());
            if na + nb == 0 { break }
            // the pass that serves more fights for its price
            if na * 3 >= nb { if plain { self.swings::<false>(a, sw) } else { self.swings::<true>(a, sw) } } else if plain { self.looks::<false>(b, now) } else { self.looks::<true>(b, now) }
        }
        for l in 0..W {
            let e = self.end[l];
            if e >= self.slow_at[l] { self.catch_up(l, e) }
            self.settle(l, e);
            o[l] = self.dmg[l] / (e as f32 * 1e-6);
        }
    }

    // -------------------------------------------------------------------------------------------- auto attacks
    #[inline(always)]
    fn swings<const DYN: bool>(&mut self, m: I, now: I) {
        let late = bits(m & now.simd_ge(self.slow_at.v()));
        if late != 0 { self.catch_up_all(late, now) }
        let key = self.key.v();
        let a = draw(&mut self.rw, m, key);
        let b = draw(&mut self.rw, m, key);
        let d = &self.d;
        let landed = m & hi(a).simd_ge(d.w_avoid.v());
        let yes = i(-1);
        let on = |x: bool| if x { yes } else { i(0) };
        let up = m & now.simd_ge(self.wf.v()) & on(self.f.wf);
        let dmg = self.dmg.v() + and(m, d.white.v()) + and(up, d.wf_white.v());
        let lo_a = lo(a);
        let jow = landed & (lo_a & ik!(1)).simd_eq(ik!(1)) & on(self.f.jow);
        let wf = landed & up & (lo_a >> 1u32).simd_lt(ik!(6554));
        let lb = lo(b);
        let wf_l = lb >> 5u32; // 11 bits: does the strike land, and draw Judgement of Wisdom
        let jow2 = wf & wf_l.simd_lt(i(self.r.wf_jow as i32)) & on(self.f.jow);
        self.wf.set(si(wf, now + ik!(100_000), self.wf.v()));
        self.mana.set(self.mana.v() + and(jow, f(self.f.k.judgement)) + and(jow2, f(self.f.k.judgement)));
        self.stealth.set(self.stealth.v() & !m);
        let omen = landed & hi(b).simd_lt(ik!(OMEN16 as i32)) & now.simd_ge(self.omen.v());
        self.cc.set(si(omen, now + ik!(15 * S1), self.cc.v()));
        self.omen.set(si(omen, now + ik!(10 * S1), self.omen.v()));
        self.swing.set(self.swing.v() + (m & d.swing.v()));
        let poke = (omen | (self.blocked.v() & (jow | jow2))) & self.gcd.v().simd_le(now);
        if bits(poke) != 0 {
            let u = draw(&mut self.rr, poke, key);
            self.look.set(si(poke, self.look.v().min(now + self.residual(lo(u))), self.look.v()));
        }
        self.dmg.set(dmg);
        if DYN {
            let wf_landed = wf & wf_l.simd_lt(i(2 * self.r.wf_jow as i32));
            let e = self.procs(1, landed, wf_landed, now);
            self.dmg.set(self.dmg.v() + e);
        }
    }

    /// Item effects off landed hits; returns the damage of those that need no roll and hands procs to the slow path.
    #[inline(always)]
    fn procs(&mut self, kind: u32, landed: I, wf: I, now: I) -> F {
        let fi = self.f;
        let mut dmg = f(0.0);
        if fi.bounty {
            let hit = if kind == 1 { landed | wf } else { wf };
            // both hits of one swing: 1/60 each, near enough to one roll at the summed chance
            let u = draw(&mut self.rx, hit, self.key.v());
            let n = and(landed & hit & i(if kind == 1 { -1 } else { 0 }), fk!(1092.27)) + and(wf, fk!(1092.27));
            let p = bits(hit & mf(real(lo(u)).simd_lt(n)));
            if p != 0 { for l in each(p) { let t = now.to_array()[l]; let s = &mut self.s[l]; s.bounty = t + 5 * S1; s.bounty_tick = t + S1; s.aux = s.aux.min(s.bounty_tick); self.touch(l) } }
        }
        if fi.uses.iter().any(|u| u.stack.map_or(false, |k| k.p > 0.0)) {
            for l in each(bits(landed)) { let t = now.to_array()[l]; self.roll_stacks(l, t) }
            for l in each(bits(wf)) { let t = now.to_array()[l]; self.roll_stacks(l, t) }
        }
        for (k, p) in fi.procs.iter().enumerate() {
            for (bit, hit) in [(kind, landed), (4, wf)] {
                if p.mask & bit == 0 { continue }
                if p.icd == 0 { if let [PAct::Dmg { e, min, max, apc, phys }] = p.act[..] {
                    if phys { for l in each(bits(hit)) { let x = p.p * self.phys_hit(l, min, max, apc); self.dmg[l] += x } } else { dmg += and(hit, f(p.p * e)) }
                    continue;
                } }
                let u = draw(&mut self.rx, hit, self.key.v());
                let go = bits(hit & cast::<U, I>(u >> 1u32).simd_lt(i((p.p as f64 * 2147483648.0).min(2147483647.0) as i32)) & now.simd_ge(self.p_ready[k].v()));
                for l in each(go) {
                    let t = now.to_array()[l];
                    if p.icd > 0 { self.p_ready[k][l] = t + p.icd }
                    for a in &p.act { self.act(l, t, a, k, false) }
                }
            }
        }
        dmg
    }

    // -------------------------------------------------------------------------------------------- one look
    /// How long after a random moment the player looks: the residual life of looks every 150 to 350 ms. `u` is 16 bits.
    #[inline(always)]
    fn residual(&self, u: I) -> I {
        let [per, lo, all, sq, two] = &self.wait;
        let a = real(u) * per.v();
        let late = all.v() - (sq.v() - two.v() * (a - lo.v())).fast_max(f(0.0)).sqrt();
        trunc(sf(mf(a.simd_le(lo.v())), a, late))
    }

    #[inline(always)]
    fn looks<const DYN: bool>(&mut self, m: I, now: I) {
        let r = self.r;
        let fi = self.f;
        let prog = &fi.prog.lanes;
        let late = bits(m & now.simd_ge(self.slow_at.v()));
        if late != 0 { self.catch_up_all(late, now) }
        // who has just changed weapons looks again later
        let m = if DYN && fi.swap.is_some() { m & self.look.v().simd_le(now) } else { m };
        if DYN { let u = bits(m & now.simd_ge(self.u_next.v())); if u != 0 { let t = now.to_array(); for l in each(u) { self.use_items(l, t[l]) } } }
        let key = self.key.v();
        let ms = fk!(1e-6);

        // ---- resources: one energy per 0.1 s tick, mana at the rate of the five second rule
        let n = trunc((now - self.e_at.v()).round_float() * fk!(1.000_000_2e-5));
        let n = n & m;
        let mut energy = (self.energy.v() + n.round_float()).fast_min(fk!(100.0));
        self.e_at.set(self.e_at.v() + n * ik!(100_000));
        let at = si(m, now, self.m_at.v());
        let a = self.m_at.v();
        let inn = self.inn_until.v().max(a).min(at);
        let mid = self.fsr.v().max(inn).min(at);
        let mut mana = self.mana.v() + ((inn - a).round_float() * f((fi.mana_free - fi.mp5_energize) * 5.0 + fi.mp5_energize) + (mid - inn).round_float() * f(fi.mana_cast) + (at - mid).round_float() * f(fi.mana_free)) * ms;
        mana = mana.fast_min(f(fi.max_mana));
        self.m_at.set(at);

        // ---- what the rotation reads
        let ru = draw(&mut self.rr, m, key);
        let react = i(fi.react_lo) + cast::<U, I>(((ru >> 16u32) * U::splat(fi.react_span >> 4)) >> 12u32);
        let cp = self.cp.v();
        let free = self.cc.v().simd_gt(now);
        let poised = self.poised.v();
        if prog.guide.reads(F_RIPDOWN) { self.t[F_RIPDOWN].set(self.t[F_RIP].v() + react + self.late_rip.v()) }
        if prog.guide.reads(F_RAKEDOWN) { self.t[F_RAKEDOWN].set(self.t[F_RAKE].v() + react + self.late_rake.v()) }
        let epay = energy + sf(free, fk!(999.0), and(poised, fk!(10.0)));
        let x = &mut self.desk.x; x[FLOATS + F_ENERGY].set(energy); x[FLOATS + F_MANA].set(mana); x[FLOATS + F_EPAY].set(epay);
        let state = bit_of(si(self.stealth.v(), ik!(12) + (free & ik!(1)), trunc(cp) + (free & ik!(6))));
        let (mut act, found, best) = prog.guide.decide(&mut self.desk, &self.t, now, state);
        // a spell pressed inside the queue window goes off as its cooldown ends
        let q = self.q_at.v();
        let fire = q.simd_le(now);
        act = si(fire, self.q_act.v(), act);
        let go = m & (found | fire);
        if fi.slips { act = self.slip(act, go, epay, now) }
        let is = |a: Action| act.simd_eq(few(a as usize)) & go;

        // ---- nothing to press: sleep until just after a line opens
        let idle = m & !go;
        let next = now + react;
        let open = now + trunc(((best - fk!(0.11)).fast_max(f(0.0)) * fk!(1e6)).fast_min(fk!(9e8)));
        let open = if DYN { open.min(self.u_next.v().max(now)) } else { open };
        let resid = self.residual(lo(ru));
        let mut look = si(next.simd_ge(open), next, open + resid);
        look = si(q.simd_lt(ik!(NEVER)), next.min(q), look);
        look = si(m, look, self.look.v());
        self.blocked.set(si(m, idle & mf(mana.simd_lt(f(fi.c_shift.max(1500.0)))), self.blocked.v()));

        // ---- Shifting Power and Faerie Fire can be pressed 0.4 s early
        let (shift, ff) = (is(Action::Shift), is(Action::Ff));
        let ts = self.t[F_SHIFT].v();
        let tf = self.t[F_FFCD].v();
        let wait = (shift & ts.simd_gt(now)) | (ff & tf.simd_gt(now));
        let ready_at = si(shift, ts, tf);
        self.q_act.set(si(wait, act, self.q_act.v()));
        look = si(wait, ready_at.min(next), look);
        let done = go & !wait;
        self.q_at.set(si(wait, ready_at, si(done, ik!(NEVER), q)));
        let (shift, ff) = (shift & !wait, ff & !wait);
        mana -= and(shift, f(fi.c_shift));
        energy = sf(shift, (energy + f(fi.shift_energy)).fast_min(fk!(100.0)), energy);
        self.fsr.set(si(shift, now + ik!(5 * S1), self.fsr.v()));
        let late = if fi.slips { delay(&mut self.rr, shift, key, fi.late_shift) } else { i(0) };
        self.t[F_SHIFT].set(si(shift, now + i(fi.shift_cd) + late, ts));

        // ---- the energy abilities, all at once
        let (shred, claw, rake, rav, rip, bite) = (is(Action::Shred), is(Action::Claw), is(Action::Rake), is(Action::Ravage), is(Action::Rip), is(Action::Bite));
        let build = shred | claw | rake | rav;
        let fin = rip | bite;
        let hit = build | fin;
        let d = &self.d;
        let cost = and(shred, f(fi.c_shred)) + and(claw, f(fi.c_claw)) + and(rake, f(fi.c_rake)) + and(rav, f(fi.c_ravage)) + and(rip, f(fi.c_rip)) + and(bite, f(fi.c_bite));
        let paid = and(hit & !free, cost - and(poised, fk!(10.0)));
        energy -= paid;
        let pick = |k: usize| -> F {
            let v = |b: usize| and(shred, d.dmg[0][b].v()) + and(claw, d.dmg[1][b].v()) + and(rake, d.dmg[2][b].v()) + and(rav, d.dmg[3][b].v()) + and(bite, d.dmg[4][b].v() + d.bite_cp[b].v() * cp + d.bite_en[b].v() * energy);
            v(k)
        };
        let mut dmg = self.dmg.v();
        if DYN && !fi.bleed_active {
            let bleeding = self.t[F_RIP].v().simd_gt(now) | self.t[F_RAKE].v().simd_gt(now);
            dmg += sf(bleeding, pick(1), pick(0));
        } else { dmg += pick(1) }
        let a = draw(&mut self.rc, hit | ff, key);
        let b = draw(&mut self.rc, hit | ff, key);
        let (ha, la, hb, lb) = (hi(a), lo(a), hi(b), lo(b));
        let mut landed = hit & ha.simd_ge(si(rav, d.s_miss.v(), d.s_avoid.v()));
        if fi.bleed_immune { landed = landed & !rip }
        let crit = la.simd_lt(si(rake, d.s_crit.v(), d.b_crit.v()));
        // Blood Frenzy: a critical builder adds a point, always at 2/2 and half the time at 1/2
        let extra = match fi.bf { 0 => i(0), 1 => crit & (lb & ik!(1)).simd_eq(ik!(1)), _ => crit };
        let ncp = sf(landed & build, (cp + fk!(1.0) + and(extra, fk!(1.0))).fast_min(fk!(5.0)), and(!(landed & fin), cp));
        let miss = hit & !landed;
        energy = sf(miss, (energy + paid * fk!(0.8) + and(fin, f(fi.finisher_refund))).fast_min(fk!(100.0)), energy);
        if !fi.pred_disc { energy = and(!(landed & bite), energy) }
        self.cp.set(ncp);
        self.cc.set(si(hit & free, i(-1), self.cc.v()));
        self.poised.set(poised & (!hit | free));
        self.stealth.set(self.stealth.v() & !hit);

        // ---- bleeds are paid out in whole when they are replaced or their damage changes
        if DYN && fi.primal > 0 { self.dmg.set(dmg); let g = bits(rake & landed); if g != 0 { let t = now.to_array(); for l in each(g) { self.settle(l, t[l]); self.rake_next[l] = NEVER } } dmg = self.dmg.v() }
        let d = &self.d;
        if !fi.bleed_immune {
            let g = rake & landed;
            let te = self.t[F_RAKE].v();
            let nx = self.rake_next.v();
            let last = te.min(now);
            let k = trunc((last - nx).round_float() * fk!(1.0 / 3e6)) + ik!(1);
            dmg += and(g & nx.simd_le(last), k.round_float() * d.rake_t.v());
            self.rake_next.set(si(g, now + ik!(3 * S1), nx));
            self.t[F_RAKE].set(si(g, now + ik!(9 * S1), te));
            if fi.slips { let (l, e) = notice(&mut self.rr, g, key, fi); self.late_rake.set(si(g, l, self.late_rake.v())); self.early_rake.set(si(g, e, self.early_rake.v())) }
        }
        {
            let g = rip & landed;
            let te = self.t[F_RIP].v();
            let nx = self.rip_next.v();
            let last = te.min(now);
            let k = trunc((last - nx).round_float() * fk!(1.0 / 2e6)) + ik!(1);
            let rc = self.rip_cpt.v();
            dmg += and(g & nx.simd_le(last), k.round_float() * (d.rip_b.v() + d.rip_cp.v() * rc + d.rip_ap.v() * rc.fast_min(fk!(4.0))));
            self.rip_next.set(si(g, now + ik!(2 * S1), nx));
            self.t[F_RIP].set(si(g, now + i(2 * S1 * fi.rip_ticks), te));
            self.rip_cpt.set(sf(g, cp, rc));
            if fi.slips { let (l, e) = notice(&mut self.rr, g, key, fi); self.late_rip.set(si(g, l, self.late_rip.v())); self.early_rip.set(si(g, e, self.early_rip.v())) }
        }
        if DYN && fi.primal > 0 {
            let te = self.t[F_RAKE].v();
            self.t[F_RAKE].set(si(shred & landed & te.simd_gt(now), (te + i(fi.primal)).min(now + ik!(9 * S1)), te));
        }

        // ---- what a landed ability triggers
        let on = |x: bool| if x { i(-1) } else { i(0) };
        let omen = landed & hb.simd_lt(ik!(OMEN16 as i32)) & now.simd_ge(self.omen.v());
        self.cc.set(si(omen, now + ik!(15 * S1), self.cc.v()));
        self.omen.set(si(omen, now + ik!(10 * S1), self.omen.v()));
        let up = landed & now.simd_ge(self.wf.v()) & on(fi.wf);
        dmg += and(up, d.wf_spec.v());
        let jow = landed & (lb & ik!(2)).simd_eq(ik!(2)) & on(fi.jow);
        let wf = up & (lb >> 2u32).simd_lt(ik!(3277)); // 20% of 14 bits
        let wf_l = la & ik!(2047);
        let jow2 = wf & wf_l.simd_lt(i(r.wf_jow as i32)) & on(fi.jow);
        self.wf.set(si(wf, now + ik!(100_000), self.wf.v()));
        mana += and(jow, f(fi.k.judgement)) + and(jow2, f(fi.k.judgement));

        // ---- the next look is at the end of the global cooldown
        let gap = if fi.slips { delay(&mut self.rr, done, key, fi.gap) } else { i(0) };
        let gcd = si(done, now + ik!(GCD) + gap, self.gcd.v());
        self.gcd.set(gcd);
        look = si(done, gcd, look);
        self.look.set(look);
        self.energy.set(energy);
        self.mana.set(mana);
        self.dmg.set(dmg);
        if DYN {
            let w = wf & wf_l.simd_lt(i(2 * r.wf_jow as i32));
            let e = self.procs(2, landed, w, now);
            self.dmg.set(self.dmg.v() + e);
        }

        // ---- nothing to press: time for an explosive
        if !fi.bombs.is_empty() {
            let go = bits(idle & q.simd_ge(ik!(NEVER)) & !self.stealth.v() & now.simd_ge(self.bomb_at.v()));
            if go != 0 { let (t, b) = (now.to_array(), best.to_array()); for l in each(go) { self.throw(l, t[l], b[l]) } }
        }

        // ---- the rare rest, a lane at a time
        let odd = bits(ff) | if prog.slow { bits(go & !(hit | shift | ff | wait)) } else { 0 };
        if odd != 0 { let (t, ac, h, z) = (now.to_array(), act.to_array(), ha.to_array(), lb.to_array()); for l in each(odd) { self.odd(l, t[l], ac[l], h[l], z[l]) } }
    }

    // -------------------------------------------------------------------------------------------- mistakes, as in engine.rs
    /// The buttons the players hit when the rotation says `act`. `have` is the energy, Clearcasting included.
    #[inline(never)]
    fn slip(&mut self, act: I, go: I, have: F, now: I) -> I {
        let fi = self.f;
        let is = |a: Action| act.simd_eq(few(a as usize)) & go;
        let to = |m: I, a: Action, o: I| si(m, few(a as usize), o);
        let can = |c: f32| mf(have.simd_ge(f(c)));
        let soon = |t: I| t.simd_gt(now) & (t - now).simd_le(ik!(3 * S1));
        let (filler, rake, rip, bite) = (is(Action::Shred) | is(Action::Claw), is(Action::Rake), is(Action::Rip), is(Action::Bite));
        let er = (filler | bite) & self.early_rip.v() & mf(self.cp.v().simd_ge(fk!(5.0))) & soon(self.t[F_RIP].v()) & can(fi.c_rip);
        let ek = filler & !er & self.early_rake.v() & soon(self.t[F_RAKE].v()) & can(fi.c_rake);
        let o = to(er, Action::Rip, to(ek, Action::Rake, act));
        if fi.wrong == 0 { return o }
        let m = (filler | rake | rip | bite) & !(er | ek);
        let u = draw(&mut self.rr, m, self.key.v());
        let w = m & hi(u).simd_lt(i(fi.wrong as i32));
        let (b, cost) = if fi.behind { (Action::Shred, fi.c_shred) } else { (Action::Claw, fi.c_claw) };
        to(w & filler & can(fi.c_rake), Action::Rake, to(w & rake & can(cost), b, to(w & rip & can(fi.c_bite), Action::Bite, to(w & bite & can(fi.c_rip), Action::Rip, o))))
    }

    // -------------------------------------------------------------------------------------------- slow path
    #[cold]
    #[inline(never)]
    fn odd(&mut self, l: usize, now: i32, act: i32, h: i32, z: i32) {
        let f = self.f;
        if act == Action::Ff as i32 {
            self.t[F_FFCD][l] = now + 6 * S1;
            self.stealth[l] = 0;
            if h as f32 >= (0.17 - f.hit).max(0.0) * T16 {
                self.t[F_FF][l] = now + 40 * S1;
                self.s[l].ff_on = 1;
                self.refresh(l);
                if z & 2 != 0 && f.jow { self.mana[l] += self.f.k.judgement }
                for (k, p) in f.procs.iter().enumerate() { if p.mask & 8 != 0 && now >= self.p_ready[k][l] && self.s[l].rng.f() < p.p { if p.icd > 0 { self.p_ready[k][l] = now + p.icd } for a in &p.act { self.act(l, now, a, k, false) } } }
            }
        } else if act == Action::Innervate as i32 {
            // drop form, Innervate, Cat Form again: 3 s without a cast, 1.5 s of them swinging the real weapon
            self.mana[l] -= f.c_inn;
            self.fsr[l] = now + 5 * S1;
            self.t[F_INN][l] = now + 360 * S1;
            self.inn_until[l] = now + 20 * S1;
            let back = now + 1_500_000;
            while self.swing[l] < back && self.swing[l] <= self.end[l] {
                let t = self.swing[l];
                if t >= self.slow_at[l] { self.catch_up(l, t) }
                let k = self.kept(l);
                let d = self.memo.get(k).d;
                let h = ((f.hw_min + f.hw_max) * 0.5 + f.hw_speed * f.hw_ap / 14.0 + f.phys) * f.dmg + f.goa;
                self.dmg[l] += h * d.armor * (0.55 - d.w_avoid as f32 / T20 + 0.4 * 0.65 + (d.crit - 0.06).max(0.0));
                if self.s[l].rng.f() >= d.w_avoid as f32 / T20 && f.jow && self.s[l].rng.f() < 0.5 { self.mana[l] += self.f.k.judgement }
                self.swing[l] = t + (f.hw_speed / f.haste * 1e6) as i32;
            }
            let rate = (f.mana_free - f.mp5_energize) * 5.0 + f.mp5_energize;
            self.mana[l] = (self.mana[l] + rate * 1.5).min(f.max_mana) - f.c_cat;
            self.m_at[l] = back;
            self.fsr[l] = back + 5 * S1;
            self.energy[l] = (self.energy[l] + 15.0).min(100.0) * f.furor;
            self.e_at[l] += 1_500_000;
            self.gcd[l] = now + 3 * S1 + if f.gap > 0 { (self.s[l].rng.f() * f.gap as f32) as i32 } else { 0 };
            self.look[l] = self.gcd[l];
        } else {
            let u = self.s[l].rng.f();
            if act == Action::Tea as i32 { self.energy[l] = 100.0; self.t[F_TEA][l] = now + 300 * S1; self.t[F_RUNE][l] = self.t[F_RUNE][l].max(now + 120 * S1) }
            else if act == Action::Potion as i32 { let (a, b) = f.potion.unwrap(); self.mana[l] = (self.mana[l] + a + (b - a) * u).min(f.max_mana); self.t[F_POT][l] = now + 120 * S1 }
            else { let (a, b) = f.rune.unwrap(); self.mana[l] = (self.mana[l] + a + (b - a) * u).min(f.max_mana); self.t[F_RUNE][l] = now + 120 * S1; self.t[F_TEA][l] = self.t[F_TEA][l].max(now + 120 * S1) }
            // off the global cooldown: look again at once
            self.gcd[l] = now;
            self.look[l] = now;
        }
    }
    /// Where the numbers of the lane's armor and effects are.
    fn kept(&mut self, l: usize) -> usize {
        let (s, fi, r) = (&self.s[l], self.f, self.r);
        self.memo.at((s.stacks + 6 * s.ff_on) as u64, &s.b_n, || {
            let dy = lane_dyn(fi, s);
            let d = lane_derived(fi, r, s, &dy);
            let mut c = Cols::new();
            c.set(0, &d);
            Kept { dy, d, cols: c.take(0) }
        })
    }
    fn refresh(&mut self, l: usize) { let k = self.kept(l); self.d.give(l, &self.memo.get(k).cols) }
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
                let s = &mut self.s[l];
                s.stacks += 1;
                s.armor_next = if s.stacks >= 5 { NEVER } else { a + 1_500_000 };
                self.refresh(l);
            } else { self.expire(l, k) }
        }
        self.touch(l);
    }
    fn settle(&mut self, l: usize, now: i32) {
        let last = self.t[F_RIP][l].min(now);
        if self.rip_next[l] <= last { let n = (last - self.rip_next[l]) / (2 * S1) + 1; let c = self.rip_cpt[l]; self.dmg[l] += n as f32 * (self.d.rip_b[l] + self.d.rip_cp[l] * c + self.d.rip_ap[l] * c.min(4.0)); self.rip_next[l] += n * 2 * S1 }
        let last = self.t[F_RAKE][l].min(now);
        if self.rake_next[l] <= last { let n = (last - self.rake_next[l]) / (3 * S1) + 1; self.dmg[l] += n as f32 * self.d.rake_t[l]; self.rake_next[l] += n * 3 * S1 }
        // an extended Rake that ends between two ticks still pays one at its end
        if self.f.primal > 0 { let te = self.t[F_RAKE][l]; if te <= now { if self.rake_next[l] != NEVER && self.rake_next[l] - te < 3 * S1 { self.dmg[l] += self.d.rake_t[l] } self.rake_next[l] = NEVER } }
    }
    fn gain(&mut self, l: usize, b: usize, now: i32) {
        let bf = &self.f.buffs[b];
        let s = &mut self.s[l];
        let n0 = s.b_n[b];
        s.b_n[b] = (n0 + 1).min(bf.max);
        s.b_exp[b] = now + bf.dur;
        s.aux = s.aux.min(s.b_exp[b]);
        if s.b_n[b] != n0 { self.settle(l, now); self.recalc(l, now) }
        self.buff_timer(l);
        self.touch(l);
    }
    fn buff_timer(&mut self, l: usize) { let s = &self.s[l]; let mut m = -NEVER / 2; for b in 0..self.f.buffs.len().min(NBUF) { if s.b_n[b] > 0 { m = m.max(s.b_exp[b]) } } self.t[F_BUFF][l] = m }
    fn recalc(&mut self, l: usize, now: i32) {
        let old = self.d.swing[l];
        self.refresh(l);
        let new = self.d.swing[l];
        if new != old && self.swing[l] > now { self.swing[l] = now + ((self.swing[l] - now) as i64 * new as i64 / old as i64) as i32 }
    }
    fn expire(&mut self, l: usize, now: i32) {
        let f = self.f;
        let (mut next, mut ch, mut back) = (NEVER, false, false);
        self.settle(l, now);
        for b in 0..f.buffs.len().min(NBUF) {
            let s = &mut self.s[l];
            if s.b_n[b] > 0 && s.b_exp[b] <= now { s.b_n[b] = 0; s.b_exp[b] = NEVER; ch = true; back |= f.swap == Some(b) }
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
        if self.s[l].bounty_tick <= now {
            self.add_energy(l, 4.0, now);
            let s = &mut self.s[l];
            s.bounty_tick = if s.bounty_tick + S1 <= s.bounty { s.bounty_tick + S1 } else { NEVER };
        }
        next = next.min(self.s[l].bounty_tick);
        self.s[l].aux = next;
        if ch { self.recalc(l, now); self.buff_timer(l) }
        if back { self.swing[l] = now + self.d.swing[l]; self.gcd[l] = self.gcd[l].max(now) + SWAP; self.look[l] = self.gcd[l]; self.q_at[l] = NEVER }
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
        if b.cast > 0 { self.gcd[l] = now + b.cast; self.look[l] = self.gcd[l]; self.blocked[l] = 0 }
    }
    fn add_energy(&mut self, l: usize, e: f32, now: i32) {
        let n = (now - self.e_at[l]).max(0) / 100_000;
        self.e_at[l] += n * 100_000;
        self.energy[l] = ((self.energy[l] + n as f32).min(100.0) + e).min(100.0);
        self.poke(l, now);
    }
    fn poke(&mut self, l: usize, now: i32) {
        if self.gcd[l] <= now {
            let (lo, w) = (self.f.react_lo as f32, self.f.react_span as f32);
            let a = self.s[l].rng.f() * (lo + 0.5 * w);
            let k = if a <= lo { a } else { lo + w - (w * w - 2.0 * w * (a - lo)).max(0.0).sqrt() };
            self.look[l] = self.look[l].min(now + k as i32);
        }
    }
    fn phys_hit(&mut self, l: usize, min: f32, max: f32, apc: f32) -> f32 {
        let k = self.kept(l);
        let Kept { dy, d, .. } = self.memo.get(k);
        ((min + max) * 0.5 + apc * d.ap + self.f.phys + dy.phys) * d.phys_proc * (1.0 - d.s_avoid as f32 / T20) * (1.0 + d.crit)
    }
    fn roll_stacks(&mut self, l: usize, now: i32) {
        let f = self.f;
        for u in &f.uses { if let (Some(st), Some(b)) = (u.stack, u.buff) { if st.p > 0.0 && self.s[l].b_n[b] > 0 && self.s[l].rng.f() < st.p {
            self.settle(l, now);
            let s = &mut self.s[l];
            s.b_n[st.buff] = (s.b_n[st.buff] + 1).min(f.buffs[st.buff].max); s.b_exp[st.buff] = s.b_exp[b]; s.aux = s.aux.min(s.b_exp[b]);
            self.recalc(l, now);
            self.touch(l);
        } } }
    }
    fn act(&mut self, l: usize, now: i32, a: &PAct, src: usize, extra: bool) {
        match *a {
            PAct::Dmg { e, min, max, apc, phys } => { let d = if phys { self.phys_hit(l, min, max, apc) } else { e }; self.dmg[l] += d }
            PAct::Dot { tick, n, per } => {
                let s = &mut self.s[l];
                let slot = (0..8).find(|&k| s.pdot[k].1 > 0 && s.pdot[k].3 == src).or_else(|| (0..8).find(|&k| s.pdot[k].1 == 0));
                if let Some(k) = slot { s.pdot[k] = (now + per, n, tick, src, per); s.aux = s.aux.min(now + per); self.touch(l) }
            }
            PAct::Buff(b) => { self.gain(l, b, now); self.poke(l, now) }
            PAct::Extra(n) => { if !extra { for _ in 0..n { self.extra_swing(l, now) } } }
            PAct::Mana(m) => { self.mana[l] += m; self.poke(l, now) }
            PAct::Energy(e) => self.add_energy(l, e, now),
        }
    }
    /// An extra attack, with everything a swing triggers except more extra attacks.
    fn extra_swing(&mut self, l: usize, now: i32) {
        let f = self.f;
        let up = f.wf && now >= self.wf[l];
        self.dmg[l] += self.d.white[l] + if up { self.d.wf_white[l] } else { 0.0 };
        let r = self.s[l].rng.next();
        if ((r & 0xffff) as i32) < self.d.w_avoid[l] { return }
        if (r >> 16) & 1 == 1 && f.jow { self.mana[l] += self.f.k.judgement }
        if ((r >> 17) & 0xffff) < OMEN16 as u64 && now >= self.omen[l] { self.cc[l] = now + 15 * S1; self.omen[l] = now + 10 * S1; self.poke(l, now) }
        let mut kinds = 1;
        if up && ((r >> 33) & 0xffff) < 13107 { self.wf[l] = now + 100_000; let z = (r >> 53) as u32; if z < self.r.wf_jow && f.jow { self.mana[l] += self.f.k.judgement } if z < 2 * self.r.wf_jow { kinds |= 4 } }
        for bit in [1, 4] { if kinds & bit != 0 {
            if f.bounty && self.s[l].rng.f() < 1.0 / 60.0 { let s = &mut self.s[l]; s.bounty = now + 5 * S1; s.bounty_tick = now + S1; s.aux = s.aux.min(s.bounty_tick); self.touch(l) }
            for (k, p) in f.procs.iter().enumerate() {
                if p.mask & bit == 0 || now < self.p_ready[k][l] || self.s[l].rng.f() >= p.p { continue }
                if p.icd > 0 { self.p_ready[k][l] = now + p.icd }
                for a in &p.act { self.act(l, now, a, k, true) }
            }
        } }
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
/// What the lane's temporary effects add up to.
fn lane_dyn(f: &Fighter, s: &Slow) -> Dyn {
    let mut d = Dyn { haste: 1.0, ..Default::default() };
    for (b, x) in f.buffs.iter().enumerate() {
        let n = s.b_n[b];
        if n == 0 { continue }
        let k = n as f32;
        d.ap += x.ap * k; d.paw += x.paw * k; d.crit += x.crit * k; d.hit += x.hit * k; d.exp += x.exp * k; d.arp += x.arp * k; d.phys += x.phys * k; d.armor += x.armor * k;
        for _ in 0..n { d.haste *= x.haste }
    }
    d
}
fn lane_derived(f: &Fighter, r: &Ready, s: &Slow, dy: &Dyn) -> Derived {
    if f.dynamic && active(dy) { derive(f, dy, f.armor - f.armor_static - f.k.sunder * s.stacks as f32 - f.k.faerie_fire * s.ff_on as f32) } else { r.table[s.stacks][s.ff_on] }
}
#[inline(always)]
fn active(d: &Dyn) -> bool { d.ap != 0.0 || d.paw != 0.0 || d.crit != 0.0 || d.haste != 1.0 || d.arp != 0.0 || d.armor != 0.0 || d.hit != 0.0 || d.phys != 0.0 || d.exp != 0.0 }
