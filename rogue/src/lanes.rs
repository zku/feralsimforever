//! Sixteen fights at once, one per SIMD lane, in expected-damage mode.
//!
//! A step is either "one auto attack" or "one look at the rotation, and the cast it leads to", for every lane that is
//! ready for it; lanes wait for each other only as long as that pays. All of it is selects instead of branches, so
//! fights that are doing different things share the same instructions. Rare events (an item's effect starts or ends, a
//! long cooldown is used) are handled one lane at a time in plain code; they touch the same arrays.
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
impl A<f32> { #[inline(always)] fn v(&self) -> F { F::from_array(self.0) } #[inline(always)] fn set(&mut self, v: F) { self.0 = v.to_array() } #[inline(always)] fn add(&mut self, v: F) { self.set(self.v() + v) } }
impl A<i32> { #[inline(always)] fn v(&self) -> I { I::from_array(self.0) } #[inline(always)] fn set(&mut self, v: I) { self.0 = v.to_array() } /// `x` in the lanes of `m`
    #[inline(always)] fn put(&mut self, m: I, x: I) { self.set(si(m, x, self.v())) } }
impl A<u32> { #[inline(always)] fn v(&self) -> U { U::from_array(self.0) } #[inline(always)] fn set(&mut self, v: U) { self.0 = v.to_array() } }
#[inline(always)] fn f(x: f32) -> F { F::splat(x) }
#[inline(always)] fn i(x: i32) -> I { I::splat(x) }
/// masks are all-ones / all-zeros i32 lanes
#[inline(always)] fn mf(m: F) -> I { cast(m) }
#[inline(always)] fn sf(m: I, a: F, b: F) -> F { cast::<I, F>(m).select(a, b) }
#[inline(always)] fn si(m: I, a: I, b: I) -> I { m.select(a, b) }
#[inline(always)] fn and(m: I, a: F) -> F { cast::<I, F>(m & cast::<F, I>(a)) }
#[inline(always)] fn bits(m: I) -> u32 { m.to_bitmask() as u32 }
#[inline(always)] fn on(x: bool) -> I { i(-(x as i32)) }
/// the set bits of a lane mask
#[inline(always)]
fn each(mut m: u32) -> impl Iterator<Item = usize> { std::iter::from_fn(move || { if m == 0 { None } else { let l = m.trailing_zeros() as usize; m &= m - 1; Some(l) } }) }
const Z: A<f32> = A([0.0; N]);
const ZI: A<i32> = A([0; N]);

// ---------------------------------------------------------------------------------------------- the rotation
/// Energy as an action's cost sees it: plain; with Poised; with Poised and Boot Knife; with Boot Knife; and the same
/// under Eureka! for the actions it makes cheaper.
const NE: usize = 8;
/// `never`: the box is shut in a lane whose state has any of these bits. The rest are rows `b + c * x`, in seconds
/// until the feature is in range: timers, and lower and upper bounds on energy.
#[derive(Clone, Debug)]
struct LaneBox { act: i32, pool: bool, never: i32, rows: std::ops::Range<usize>, least: std::ops::Range<usize>, most: std::ops::Range<usize>, exits: std::ops::Range<usize>, spend: std::ops::Range<usize> }
#[derive(Clone, Debug)]
pub struct LaneProgram { /// timer, and seconds per microsecond on its way up or down
    prods: Vec<(u8, f32)>, rows: Vec<(u8, f32)>, /// energy bounds: which energy, how much
    least: Vec<(u8, f32)>, most: Vec<f32>, boxes: Vec<LaneBox>, energies: Vec<u8>, has: [bool; NACT] }
// a lane's state in bits, each fact with its opposite
const S_HIDDEN: i32 = 8;
const S_STEALTH: i32 = 10;
const S_COLD: i32 = 12;
impl LaneProgram {
    pub fn new(lines: &[(Action, Range)]) -> LaneProgram {
        let mut o = LaneProgram { prods: vec![], rows: vec![], least: vec![], most: vec![], boxes: vec![], energies: vec![], has: [false; NACT] };
        fn row(o: &mut LaneProgram, x: usize, c: f32, b: f32) {
            let c = c * 1e-6;
            let k = o.prods.iter().position(|p| *p == (x as u8, c)).unwrap_or_else(|| { o.prods.push((x as u8, c)); o.prods.len() - 1 });
            o.rows.push((k as u8, b));
        }
        for (a, r) in lines {
            o.has[*a as usize] = true;
            let mut never = 0;
            for cp in 0..6 { if (cp as f32) < r.lo[F_CP] - EPS || cp as f32 > r.hi[F_CP] + EPS { never |= 1 << cp } }
            for (x, k) in [(F_HIDDEN, S_HIDDEN), (F_STEALTH, S_STEALTH), (F_CB, S_COLD)] { for v in 0..2 { if (v as f32) < r.lo[x] - EPS || v as f32 > r.hi[x] + EPS { never |= 1 << (k + v) } } }
            let (s, l, m) = (o.rows.len(), o.least.len(), o.most.len());
            // timers fall by a second a second; they never rise by themselves
            for x in 0..NT {
                if r.lo[x] > -INF { row(&mut o, x, -1024.0, r.lo[x] * 1024.0) }
                if r.hi[x] < INF { row(&mut o, x, 1.0, -r.hi[x]) }
            }
            for (x, k) in [(F_ENERGY, 0), (F_PLAIN, 0), (F_BUILD, 1), (F_FINISH, 2), (F_CUT, 3)] { if r.lo[x] > 0.0 {
                let k = k + if cheaper(*a) && x != F_ENERGY { 4 } else { 0 };
                if !o.energies.contains(&k) { o.energies.push(k) }
                o.least.push((k, r.lo[x]));
            } }
            if r.hi[F_ENERGY] < INF { o.most.push(r.hi[F_ENERGY]) }
            let (s1, l1, m1) = (o.rows.len(), o.least.len(), o.most.len());
            let mut spend = l1..l1;
            if *a == Action::Pool {
                // how long until the pool line itself stops holding
                for x in 0..NT { if r.lo[x] > -INF { row(&mut o, x, 1.0, -r.lo[x]) } }
                if r.hi[F_ENERGY] < INF { o.least.push((0, r.hi[F_ENERGY])); if !o.energies.contains(&0) { o.energies.push(0) } }
                spend = l1..o.least.len();
            }
            o.boxes.push(LaneBox { act: *a as i32, pool: *a == Action::Pool, never, rows: s..s1, least: l..l1, most: m..m1, exits: s1..o.rows.len(), spend });
        }
        o
    }
}

// ---------------------------------------------------------------------------------------------- per-lane numbers
macro_rules! columns { ($($n:ident)*) => { #[allow(non_camel_case_types, clippy::upper_case_acronyms, dead_code)] enum Col { $($n),*, End } $(#[allow(dead_code)] const $n: usize = Col::$n as usize;)* const NC: usize = Col::End as usize; } }
// What hits need, by the armor and the temporary effects of the lane. Thresholds on attack rolls are 16 bits, kept as
// the bits of an integer; the off hand's numbers follow the main hand's.
columns! {
    W_MISS W_MISS2 W_AVOID W_AVOID2 W_GLANCE W_GLANCE2 W_CRIT W_CRIT2 WHITE WHITE2 W_MID W_MID2 W_HALF W_HALF2 AGAIN AGAIN2 AGAIN_CRIT AGAIN_CRIT2 S_AVOID S_AVOID2
    GL_LO GL_LO2 GL_W GL_W2 S_MISS MUTI_AVOID LAND NOMISS WIND CRIT AP
    SS_MID BS_MID HE_MID GH_MID AM_MID MU_MID MO_MID SH_MID SS_HALF BS_HALF HE_HALF GH_HALF AM_HALF MU_HALF MO_HALF SH_HALF SS_CRIT BS_CRIT HE_CRIT GH_CRIT AM_CRIT MU_CRIT MO_CRIT SH_CRIT
    EV_MID EV_HALF EV_CP INSTANT DEADLY POISON SPELL NORESIST PHYS PHYS_X LIMIT HASTE
}
type Row = [f32; NC];
#[inline(always)] fn whole(x: u32) -> f32 { f32::from_bits(x >> 4) }
fn numbers(fi: &Fighter, dy: &Dyn, d: &Derived, haste: f32) -> Row {
    let mut r = [0f32; NC];
    for (h, t) in [&d.mh, &d.oh].into_iter().enumerate() {
        let w = &d.white[h];
        r[W_MISS + h] = whole(t.w_miss); r[W_AVOID + h] = whole(t.w_avoid); r[W_GLANCE + h] = whole(t.w_glance); r[W_CRIT + h] = whole(t.w_crit); r[S_AVOID + h] = whole(t.s_avoid);
        r[WHITE + h] = w.mid * t.white; r[W_MID + h] = w.mid; r[W_HALF + h] = w.half; r[GL_LO + h] = t.glance.0; r[GL_W + h] = t.glance.1 - t.glance.0;
        let c = w.crit * (1.0 - t.block);
        r[AGAIN + h] = w.mid * (1.0 + c) * t.s_land; r[AGAIN_CRIT + h] = c;
    }
    r[S_MISS] = whole(d.mh.s_miss); r[MUTI_AVOID] = whole(d.muti_avoid); r[LAND] = d.mh.s_land; r[NOMISS] = 1.0 - d.mh.s_miss as f32 / T20;
    r[WIND] = d.wf.mean() * d.mh.s_land; r[CRIT] = d.mh.crit; r[AP] = d.ap;
    for (k, s) in SLOTS_OF.iter().enumerate() { let h = &d.hit[*s]; r[SS_MID + k] = h.mid; r[SS_HALF + k] = h.half; r[SS_CRIT + k] = h.crit }
    r[EV_MID] = d.hit[A_EVIS].mid; r[EV_HALF] = d.hit[A_EVIS].half; r[EV_CP] = d.evis[0] + d.evis[1];
    let (land, crit) = (1.0 - d.spell_miss, 1.0 + 0.5 * d.spell_crit);
    r[INSTANT] = d.instant * land * crit; r[DEADLY] = d.deadly * crit; r[POISON] = dy.poison; r[SPELL] = land * crit; r[NORESIST] = land;
    r[PHYS] = fi.phys + dy.phys; r[PHYS_X] = d.phys_proc * d.mh.s_land * (1.0 + d.mh.crit);
    r[LIMIT] = (1.0 + d.sheet_crit) * fi.mark * MARK.4; r[HASTE] = haste;
    r
}
/// The abilities behind the columns from SS_MID on.
const SLOTS_OF: [usize; 8] = [A_SS, A_BS, A_HEMO, A_GHOSTLY, A_AMBUSH, A_MUTI, A_MUTI2, A_SHANK];

/// What only the slow path reads.
#[derive(Clone, Copy)]
struct Slow { b_exp: [i32; NBUF], b_n: [u32; NBUF], u_ready: [i32; NBUF], stack_next: i32, pdot: [(i32, i32, f32, usize, i32, bool); 8], aux: i32, sunders: usize, armor_next: i32, rng: Rng }
const CALM: Slow = Slow { b_exp: [NEVER; NBUF], b_n: [0; NBUF], u_ready: [0; NBUF], stack_next: NEVER, pdot: [(NEVER, 0, 0.0, 0, S1, false); 8], aux: NEVER, sunders: 0, armor_next: NEVER, rng: Rng(0) };

/// A landed hit in some lanes: with the off hand in the lanes of `off`, and what it counts as for item effects.
struct Landed { m: I, off: I, totem: I, venom: I, w: I, sp: I, dry: I, mk: I }

pub struct Lanes<'a> {
    r: &'a Ready<'a>, f: &'a Fighter,
    d: [A<f32>; NC], s: [Slow; N],
    /// the columns this fighter's lanes read, and the rows worked out so far, by armor and temporary effects
    live: Vec<u8>, rows: Vec<(u64, Row)>, place: [u16; 256], weight: [u64; NBUF], memo: bool,
    /// average damage of plain effects by what sets them off, with either hand; leeches apart
    flat: Vec<(u8, bool, f32, f32)>, /// the other effects of items: which, off what, chance by hand, does it have a cooldown, is a second one at once worth something
    rolls: Vec<(usize, u32, [f32; 2], bool, bool)>, /// and those that are plain physical damage
    blows: Vec<usize>,
    has: [bool; NACT], costs: Vec<(i32, f32)>, marks: bool, bleeds: bool, again: bool, hacks: bool, stacking: bool, dagger: [I; 2], instant: [f32; 2], deadly_p: [f32; 2],
    swing: [A<i32>; 2], look: A<i32>, end: A<i32>, gcd: A<i32>,
    /// extra attacks still to come, all at the moment of the last step
    pend: A<i32>, pend_at: A<i32>, /// a strike of the off hand whose effects are still to come: 1 Mutilate's, 2 Shank
    later: A<i32>,
    energy: A<f32>, e_at: A<i32>, cp: A<f32>, t: [A<i32>; 32], /// what the rows of the rotation read, worked out anew at every look
    p: [A<f32>; 64],
    rupture_next: A<i32>, rupture: A<f32>, rupture_ap: A<f32>, garrote_next: A<i32>,
    deadly: A<i32>, deadly_next: A<i32>, stacks: A<f32>,
    held: A<f32>, mark_cp: A<f32>,
    hack: A<i32>, again_at: A<i32>, wf: A<i32>, seal: A<i32>, grave: A<i32>,
    poised: A<i32>, knife: A<i32>, cold: A<i32>, stealth: A<i32>, flaw: A<i32>,
    q_at: A<i32>, q_act: A<i32>,
    /// the next event of the slow path; the next end of Slice and Dice, Blade Flurry or Death Mark
    slow_at: A<i32>, fade_at: A<i32>, p_ready: Vec<A<i32>>,
    late: [A<i32>; 3], early: [A<i32>; 3], bomb: [A<i32>; NBOMB], bomb_at: A<i32>,
    key: A<u32>, rw: A<u32>, rs: A<u32>, rr: A<u32>, rx: A<u32>,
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
/// 16 random bits against a chance from 0 to 1
#[inline(always)] fn luck(u: I, p: F) -> I { mf(u.round_float().simd_lt(p * f(T16))) }
/// 16 random bits as a number from -1 to 1
#[inline(always)] fn spread(u: I) -> F { u.round_float() * f(2.0 / T16) - f(1.0) }
/// A mistake's delay of up to `most`, in the lanes of `m`; as in engine.rs.
#[inline(always)]
fn delay(rr: &mut A<u32>, m: I, key: U, most: i32) -> I {
    if most == 0 { return i(0) }
    (hi(draw(rr, m, key)).round_float() * f(most as f32 / 65536.0)).fast_trunc_int()
}

impl<'a> Lanes<'a> {
    pub fn new(r: &'a Ready<'a>) -> Lanes<'a> {
        let fi = r.f;
        let e = &fi.env;
        let mut has = fi.prog.lanes.has;
        // the buttons that can be hit by mistake
        if fi.slips { for a in [Action::Slice, Action::Rupture, Action::Eviscerate, Action::Sinister] { has[a as usize] |= e.can[a as usize] } }
        let h = |a: Action| has[a as usize];
        let costs = ALL.iter().filter(|a| fast(**a) && h(**a) && fi.cost[**a as usize] > 0.0).map(|a| (*a as i32, fi.cost[*a as usize])).collect();
        let marks = h(Action::Mark);
        let again = fi.mh.again > 0 || fi.oh.again > 0;
        let strikes = [Action::Sinister, Action::Backstab, Action::Hemorrhage, Action::Ghostly, Action::Ambush, Action::Mutilate, Action::Mutilate, Action::Shank].map(h);
        let rolled = |c: usize| (W_GLANCE..=W_CRIT2).contains(&c) || (W_MID..=W_HALF2).contains(&c) || (GL_LO..=GL_W2).contains(&c) || (SS_HALF..=SH_HALF).contains(&c) || matches!(c, EV_HALF | LIMIT);
        let live = (0..NC).filter(|&c| {
            if c >= SS_MID && c <= SH_CRIT && !strikes[(c - SS_MID) % 8] { return false }
            if !marks && rolled(c) { return false }
            if (AGAIN..=AGAIN_CRIT2).contains(&c) && !again { return false }
            true
        }).map(|c| c as u8).collect();
        // every combination of armor and stacks of temporary effects has a number of its own, if there are not too many
        let (mut weight, mut w, mut memo) = ([0u64; NBUF], 6u64, true);
        for (k, b) in fi.buffs.iter().enumerate() { weight[k] = w; match w.checked_mul(b.max as u64 + 1) { Some(x) => w = x, None => memo = false } }
        let mut flat = vec![];
        for (n, k) in [0, 1, 2, 5, 6].into_iter().enumerate() { for leech in 0..2 { let [a, b] = [r.flat[k][0][leech], r.flat[k][1][leech]]; if a > 0.0 || b > 0.0 { flat.push((n as u8, leech == 1, a, b)) } } }
        let (blows, rolls): (Vec<usize>, Vec<usize>) = r.list.iter().partition(|k| fi.procs[**k].icd == 0 && matches!(fi.procs[**k].act[..], [PAct::Dmg { .. }]));
        let rolls = rolls.into_iter().map(|k| { let p = &fi.procs[k]; (k, p.mask, p.p, p.icd > 0, p.icd == 0 && !p.act.iter().all(|a| matches!(a, PAct::Buff(_) | PAct::Dot { .. }))) }).collect();
        let zero = A([0u32; N]);
        Lanes {
            r, f: fi, d: [Z; NC], s: [CALM; N], live, rows: vec![], place: [u16::MAX; 256], weight, memo, has, costs,
            flat, rolls, blows, marks, bleeds: h(Action::Rupture) || h(Action::Garrote), again, hacks: fi.hack > 0 && (fi.mh.extra || fi.oh.extra),
            stacking: fi.uses.iter().any(|u| u.stack.is_some_and(|k| k.p > 0.0)), dagger: [on(fi.mh.extra), on(fi.oh.extra)],
            instant: [&fi.mh, &fi.oh].map(|h| if h.deadly { 0.0 } else { h.poison }), deadly_p: [&fi.mh, &fi.oh].map(|h| if h.deadly { h.poison } else { 0.0 }),
            swing: [ZI; 2], look: ZI, end: ZI, gcd: ZI, pend: ZI, pend_at: ZI, later: ZI, energy: Z, e_at: ZI, cp: Z, t: [ZI; 32], p: [Z; 64], rupture_next: ZI, rupture: Z, rupture_ap: Z, garrote_next: ZI, deadly: ZI, deadly_next: ZI, stacks: Z, held: Z, mark_cp: Z,
            hack: ZI, again_at: ZI, wf: ZI, seal: ZI, grave: ZI, poised: ZI, knife: ZI, cold: ZI, stealth: ZI, flaw: ZI, q_at: ZI, q_act: ZI, slow_at: ZI, fade_at: ZI, p_ready: vec![ZI; fi.procs.len()], late: [ZI; 3], early: [ZI; 3], bomb: [ZI; NBOMB], bomb_at: ZI,
            key: zero, rw: zero, rs: zero, rr: zero, rx: zero, dmg: Z,
        }
    }

    fn reset(&mut self, seed: u64, batch: u64) {
        let fi = self.f;
        // fight lengths are stratified: the 16 lanes split the range evenly, shifted from batch to batch
        let shift = (batch as f64 * 0.618_033_988_749_894_9 + (seed >> 12) as f64 * (1.0 / (1u64 << 52) as f64)).fract();
        let zi = |x: i32| A([x; N]);
        let start = fi.sunder as usize;
        for l in 0..N {
            let h = mix(seed ^ (batch * N as u64 + l as u64).wrapping_mul(0xd134_2543_de82_ef95));
            let (a, b, c) = (mix(h ^ 1), mix(h ^ 2), mix(h ^ 3));
            self.key[l] = a as u32; self.rw[l] = (a >> 32) as u32; self.rs[l] = b as u32; self.rr[l] = (b >> 32) as u32; self.rx[l] = c as u32;
            self.end[l] = us(fi.dur + fi.var * (2.0 * (l as f64 + shift) / N as f64 - 1.0)).max(S1);
            // the energy tick's phase, stratified in another order
            self.e_at[l] = -((((l * 7) % N) as f64 + (c >> 40) as f64 / (1u64 << 24) as f64) * (100_000.0 / N as f64)) as i32;
            self.s[l] = Slow { sunders: start, armor_next: if fi.sunder { 1_500_000 } else { NEVER }, rng: Rng(mix(h ^ 4)), ..CALM };
        }
        let r = self.row(0);
        for &c in &self.live { self.d[c as usize & 127] = A([self.rows[r].1[c as usize & 127]; N]) }
        self.t = [zi(-NEVER / 2); 32];
        for k in F_SHANK..NT { self.t[k] = ZI }
        self.t[F_LEFT] = self.end;
        self.swing = [ZI, zi(if fi.dual { (fi.oh.speed * 5e5) as i32 } else { NEVER })];
        self.look = ZI; self.gcd = ZI; self.pend = ZI; self.later = ZI; self.energy = A([fi.max_energy; N]); self.cp = Z;
        self.rupture_next = zi(NEVER); self.garrote_next = zi(NEVER); self.deadly = zi(-1); self.deadly_next = zi(NEVER); self.stacks = Z; self.held = Z; self.mark_cp = Z;
        self.hack = ZI; self.again_at = ZI; self.wf = ZI; self.seal = ZI; self.grave = ZI;
        self.poised = zi(-1); self.knife = ZI; self.cold = ZI; self.stealth = zi(-(fi.stealth as i32)); self.flaw = ZI; self.q_at = zi(NEVER); self.q_act = ZI;
        self.slow_at = zi(self.s[0].armor_next); self.fade_at = zi(NEVER);
        for p in self.p_ready.iter_mut() { *p = ZI }
        self.late = [ZI; 3]; self.early = [ZI; 3]; self.bomb = [ZI; NBOMB]; self.bomb_at = zi(if fi.bombs.is_empty() { NEVER } else { 0 });
        self.dmg = Z;
        if fi.prepull {
            // pressed 3 and 2 seconds before the pull; the energy for it is back by then
            if fi.env.can[Action::Flurry as usize] { self.t[F_FLURRY] = zi(us(fi.k.flurry_dur) - 3 * S1); self.t[F_FLURRYCD] = zi(fi.cd[Action::Flurry as usize] - 3 * S1); self.fade_at = self.t[F_FLURRY] }
            if fi.env.can[Action::Premeditation as usize] { self.cp = A([fi.k.premed_cp as f32; N]); self.t[F_PREMED] = zi(fi.cd[Action::Premeditation as usize] - 2 * S1) }
        }
    }

    /// One batch: the DPS of 16 fights.
    pub fn run(&mut self, seed: u64, batch: u64) -> [f32; N] {
        self.reset(seed, batch);
        let end = self.end.v();
        loop {
            // whose turn is it in each lane? No auto attacks from Stealth
            let at = si(self.stealth.v(), i(NEVER), self.swing[0].v().min(self.swing[1].v()));
            let more = (self.pend.v() | self.later.v()).simd_gt(i(0));
            let at = si(more, self.pend_at.v(), at);
            let look = self.look.v();
            let first = more | at.simd_lt(look);
            let next = si(first, at, look);
            // the end of an effect comes before that
            let (fade, slow) = (self.fade_at.v(), self.slow_at.v());
            let due = fade.min(slow).simd_le(next.min(end));
            if bits(due) != 0 {
                let vector = due & fade.simd_le(slow);
                if bits(vector) != 0 { self.fade(vector, fade) }
                let one = bits(due & !vector);
                if one != 0 { let t = next.min(end).min(fade).max(slow).to_array(); for l in each(one) { self.catch_up(l, t[l]) } }
                continue;
            }
            let alive = next.simd_le(end);
            let (a, b) = (alive & first, alive & !first);
            let (na, nb) = (bits(a).count_ones(), bits(b).count_ones());
            if na + nb == 0 { break }
            // the pass that serves more lanes for its price
            if na * 3 >= nb { self.swings(a, at) } else { self.looks(b, look) }
        }
        self.settle(i(-1), end);
        let mut o = [0.0; N];
        for l in 0..N { o[l] = self.dmg[l] / (self.end[l] as f32 * 1e-6) }
        o
    }

    #[inline(always)] fn c(&self, c: usize) -> F { self.d[c].v() }
    #[inline(always)] fn n(&self, c: usize) -> I { cast(self.d[c].v()) }
    /// A number of the hand that hits: the off hand's in the lanes of `off`.
    #[inline(always)] fn c2(&self, off: I, c: usize) -> F { sf(off, self.d[c + 1].v(), self.d[c].v()) }
    #[inline(always)] fn n2(&self, off: I, c: usize) -> I { si(off, self.n(c + 1), self.n(c)) }

    // -------------------------------------------------------------------------------------------- Death Mark, speed, bleeds
    /// Are hits rolled one by one here? As long as Death Mark counts them.
    #[inline(always)] fn marked(&self) -> I { if self.marks { mf(self.mark_cp.v().simd_gt(f(0.0))) } else { i(0) } }
    /// Damage `d` counts towards Death Mark, `x` times over.
    #[inline(always)]
    fn bank(&mut self, m: I, d: F, x: f32) {
        let (rate, base, per, apc, _) = MARK;
        let c = self.mark_cp.v();
        let most = (f(base) + f(per) * c + f(apc) * c * self.c(AP)) * self.c(LIMIT);
        let h = self.held.v();
        self.held.set(sf(m, (h + d * c * f(rate * self.f.mark * x)).min(most).max(h), h));
    }
    /// The end of Slice and Dice, Blade Flurry or Death Mark in the lanes of `m`, at `now`.
    #[inline(never)]
    fn fade(&mut self, m: I, now: I) {
        if self.marks { let p = m & self.marked() & self.t[F_MARK].v().simd_le(now); if bits(p) != 0 { self.pay_mark(p, now) } }
        let s = m & (self.t[F_SLICE].v().simd_eq(now) | self.t[F_FLURRY].v().simd_eq(now));
        if bits(s) != 0 { self.speed(s, now, now - i(1)) }
        self.fades(m, now);
    }
    #[inline(never)]
    fn pay_mark(&mut self, m: I, now: I) {
        self.settle_bleeds(m, now);
        self.dmg.add(and(m, self.held.v()));
        self.held.set(and(!m, self.held.v())); self.mark_cp.set(and(!m, self.mark_cp.v()));
    }
    #[inline(always)]
    fn fades(&mut self, m: I, now: I) {
        let left = |t: I| si(t.simd_gt(now), t, i(NEVER));
        let mut x = left(self.t[F_SLICE].v()).min(left(self.t[F_FLURRY].v()));
        if self.marks { x = x.min(si(self.marked(), self.t[F_MARK].v(), i(NEVER))) }
        self.fade_at.put(m, x);
    }
    /// The factor of Slice and Dice and Blade Flurry on attack speed.
    #[inline(always)]
    fn rush(&self, now: I) -> F {
        (f(1.0) + and(self.t[F_SLICE].v().simd_gt(now), f(self.f.k.slice_haste as f32))) * (f(1.0) + and(self.t[F_FLURRY].v().simd_gt(now), f(self.f.k.flurry_haste as f32)))
    }
    /// Swings under way keep their share when the speed changes from what it was at `was` to what it is at `now`.
    #[inline(always)]
    fn speed(&mut self, m: I, now: I, was: I) { let x = self.rush(was) / self.rush(now); self.stretch(m, now, x) }
    #[inline(always)]
    fn stretch(&mut self, m: I, now: I, x: F) {
        for s in &mut self.swing { let v = s.v(); s.put(m & v.simd_gt(now) & v.simd_lt(i(NEVER)), now + ((v - now).round_float() * x).fast_trunc_int()) }
    }

    /// Pays out the ticks up to `now`, as in engine.rs.
    #[inline(never)]
    fn settle(&mut self, m: I, now: I) { self.settle_bleeds(m, now); self.settle_deadly(m, now) }
    #[inline(always)]
    fn settle_bleeds(&mut self, m: I, now: I) {
        if !self.bleeds { return }
        let k = &self.f.k;
        let more = f(k.hemo_bleed as f32);
        let hemo = self.t[F_HEMO].v();
        let marked = self.marked();
        for g in [false, true] {
            if !self.has[if g { Action::Garrote } else { Action::Rupture } as usize] { continue }
            let (every, slot) = if g { (3 * S1, F_GARROTE) } else { (2 * S1, F_RUPTURE) };
            let last = self.t[slot].v().min(now);
            let next = if g { self.garrote_next.v() } else { self.rupture_next.v() };
            let due = m & next.simd_le(last);
            if bits(due) == 0 { continue }
            let tick = if g { (f(k.garrote_tick as f32) + self.c(AP) * f(GARROTE_AP)) * f(self.f.garrote * self.f.dmg) } else { self.rupture.v() + self.c(AP) * self.rupture_ap.v() };
            let count = |to: I| and(to.simd_ge(next), ((to - next).round_float() * f(1.0 / every as f32)).fast_trunc_int().round_float() + f(1.0));
            let all = and(due, count(last));
            let mut n = all;
            if self.has[Action::Hemorrhage as usize] { n += and(due, count(last.min(hemo - i(1)))) * more }
            self.dmg.add(and(!marked, n * tick * (f(1.0) + self.c(CRIT))));
            let after = next + all.fast_trunc_int() * i(every);
            if g { self.garrote_next.set(after) } else { self.rupture_next.set(after) }
            // while Death Mark is up every tick rolls its crit, and counts double
            let mut one = due & marked;
            let mut at = next;
            while bits(one) != 0 {
                let u = draw(&mut self.rx, one, self.key.v());
                let d = and(one, tick * (f(1.0) + and(at.simd_lt(hemo), more)) * (f(1.0) + and(luck(hi(u), self.c(CRIT)), f(1.0))));
                self.dmg.add(d);
                self.bank(one, d, 2.0);
                at += i(every);
                one = one & at.simd_le(last);
            }
        }
    }
    #[inline(always)]
    fn settle_deadly(&mut self, m: I, now: I) {
        let next = self.deadly_next.v();
        let until = self.deadly.v();
        let last = until.min(now);
        let due = m & next.simd_le(last);
        let count = |to: I| and(to.simd_ge(next), ((to - next).round_float() * f(1.0 / 3e6)).fast_trunc_int().round_float() + f(1.0));
        let all = and(due, count(last));
        let mut n = all;
        if self.f.venom { n += and(due, count(last.min(self.t[F_VENOM].v() - i(1)))) * f(self.f.k.venom_deadly as f32) }
        self.dmg.add(n * self.stacks.v() * self.c(DEADLY));
        let over = m & until.simd_le(now);
        self.deadly_next.set(si(over, i(NEVER), next + all.fast_trunc_int() * i(3 * S1)));
        self.stacks.set(and(!over, self.stacks.v()));
    }

    // -------------------------------------------------------------------------------------------- hits
    /// An auto attack at `now` in the lanes of `m`: of the hand whose turn it is, or an extra one.
    #[inline(always)]
    fn swings(&mut self, m: I, now: I) {
        let fi = self.f;
        let key = self.key.v();
        // the effects of an ability of the off hand come first, then extra attacks
        let later = self.later.v();
        let struck = m & later.simd_gt(i(0));
        self.later.set(later & !m);
        let extra = m & !struck & self.pend.v().simd_gt(i(0));
        let own = m & !(struck | extra);
        let off = struck | (own & self.swing[1].v().simd_lt(self.swing[0].v()));
        self.pend.set(self.pend.v() + extra);
        let h = f(1e6) / (f(fi.haste) * self.c(HASTE) * self.rush(now));
        self.swing[0].put(own & !off, now + (f(fi.mh.speed) * h).fast_trunc_int());
        self.swing[1].put(own & off, now + (f(fi.oh.speed) * h).fast_trunc_int());
        let a = draw(&mut self.rw, m, key);
        let b = draw(&mut self.rw, m, key);
        let roll = hi(a);
        let m = m & !struck;
        let landed = m & roll.simd_ge(self.n2(off, W_AVOID));
        let marked = m & self.marked();
        self.dmg.add(and(m & !marked, self.c2(off, WHITE)));
        if self.marks && bits(marked) != 0 {
            let u = draw(&mut self.rx, marked, key);
            let glance = roll.simd_lt(self.n2(off, W_GLANCE));
            let crit = !glance & roll.simd_lt(self.n2(off, W_CRIT));
            let x = sf(glance, self.c2(off, GL_LO) + self.c2(off, GL_W) * lo(u).round_float() * f(1.0 / T16), f(1.0) + and(crit, f(1.0)));
            let d = and(marked & landed, (self.c2(off, W_MID) + self.c2(off, W_HALF) * spread(hi(u))) * x);
            self.dmg.add(d);
            self.bank(marked & landed, d, 1.0);
        }
        let all = landed | struck;
        self.on_hit(&Landed { m: all, off, totem: !off | later.simd_eq(i(2)), venom: all, w: landed, sp: struck, dry: i(0), mk: i(0) }, b, now);
        // a miss: Rumination strikes again at times, with a hit that counts as an ability's
        if self.again {
            let p = si(off, i(fi.oh.again as i32), i(fi.mh.again as i32));
            let go = m & roll.simd_lt(self.n2(off, W_MISS)) & now.simd_ge(self.again_at.v()) & lo(a).simd_lt(p);
            if bits(go) != 0 { self.once_more(go, off, now) }
        }
    }
    #[cold]
    #[inline(never)]
    fn once_more(&mut self, m: I, off: I, now: I) {
        let key = self.key.v();
        self.again_at.put(m, now + i(self.f.again_icd));
        let (a, b) = (draw(&mut self.rx, m, key), draw(&mut self.rx, m, key));
        let landed = m & hi(a).simd_ge(self.n2(off, S_AVOID));
        let marked = m & self.marked();
        let u = draw(&mut self.rx, marked, key);
        let d = and(landed & marked, (self.c2(off, W_MID) + self.c2(off, W_HALF) * spread(hi(u))) * (f(1.0) + and(luck(lo(a), self.c2(off, AGAIN_CRIT)), f(1.0))));
        self.dmg.add(and(m & !marked, self.c2(off, AGAIN)) + d);
        self.bank(landed & marked, d, 1.0);
        self.on_hit(&Landed { m: landed, off, totem: !off, venom: landed, w: i(0), sp: landed, dry: i(0), mk: i(0) }, b, now);
    }

    /// What every landed melee hit can set off: the totem, poison, an extra attack, item effects.
    #[inline(always)]
    fn on_hit(&mut self, h: &Landed, mut b: U, now: I) {
        let fi = self.f;
        let key = self.key.v();
        // ---- a Windfury strike can set off the rest, but no second one
        let (mut wind, mut r) = (i(0), b);
        if fi.wf {
            let up = h.m & h.totem & now.simd_ge(self.wf.v()) & hi(b).simd_lt(i(13107));
            if bits(up) != 0 {
                self.wf.put(up, now + i(100_000));
                self.dmg.add(and(up, self.c(WIND)));
                r = draw(&mut self.rx, up, key);
                wind = up & hi(r).simd_ge(self.n(S_AVOID));
            }
        }
        // ---- poison
        let v = if fi.venom { self.t[F_VENOM].v().simd_gt(now) } else { i(0) };
        let more = self.c(POISON) + and(v, f(fi.k.venom_chance as f32));
        let [a, o] = self.instant;
        if a > 0.0 || o > 0.0 {
            let p = |m: I, off: I| { let p = sf(off, f(o), f(a)); and(m & mf(p.simd_gt(f(0.0))), p + more) };
            self.dmg.add((p(h.venom, h.off) + p(wind, i(0))) * self.c(INSTANT) * (f(1.0) + and(v, f(fi.k.venom_instant as f32))));
        }
        let [a, o] = self.deadly_p;
        if a > 0.0 || o > 0.0 {
            let p = sf(h.off, f(o), f(a));
            let land = self.c(NORESIST);
            let go = h.venom & mf(p.simd_gt(f(0.0))) & luck(lo(b), (p + more) * land);
            let again = wind & on(a > 0.0) & luck(lo(r), (f(a) + more) * land);
            if bits(go | again) != 0 {
                self.settle_deadly(go | again, now);
                for g in [go, again] {
                    let fresh = g & self.deadly.v().simd_le(now);
                    self.stacks.set(sf(g, sf(fresh, f(1.0), (self.stacks.v() + f(1.0)).min(f(5.0))), self.stacks.v()));
                    self.deadly_next.put(fresh, now + i(3 * S1));
                    self.deadly.put(g, now + i(us(fi.k.deadly_dur)));
                }
            }
        }
        // ---- Hack and Slash
        if self.hacks {
            let ready = now.simd_ge(self.hack.v());
            let u = draw(&mut self.rx, h.m | wind, key);
            let p = i(fi.hack as i32);
            let go = ready & ((h.m & si(h.off, self.dagger[1], self.dagger[0]) & hi(u).simd_lt(p)) | (wind & self.dagger[0] & lo(u).simd_lt(p)));
            self.hack.put(go, now + i(200_000));
            self.pend.set(self.pend.v() - go);
            self.pend_at.put(go, now);
        }
        // ---- items
        let none = i(0);
        for &(k, leech, a, b) in &self.flat {
            let (m, off) = match k { 0 => (h.w, h.off), 1 => (h.sp, h.off), 2 => (wind, none), 3 => (h.dry, h.off), _ => (h.mk, h.off) };
            self.dmg.add(and(m, sf(off, f(b), f(a))) * self.c(if leech { NORESIST } else { SPELL }));
        }
        if fi.grave > 0.0 {
            let u = draw(&mut self.rx, h.m, key);
            let go = h.m & now.simd_ge(self.grave.v()) & luck(hi(u), f(fi.k.grave_chance as f32));
            self.grave.put(go, now + i(us(fi.k.grave_icd)));
            self.dmg.add(and(go, f(fi.grave) * self.c(NORESIST)));
        }
        for k in 0..self.rolls.len() {
            // two effects share a draw, half of it each
            let (n, mask, p, wait, twice) = self.rolls[k];
            if k & 1 == 0 { b = draw(&mut self.rx, h.m, key) }
            let u = if k & 1 == 0 { hi(b) } else { lo(b) };
            let is = |x: u32, m: I| if mask & x != 0 { m } else { i(0) };
            let mut chance = and(is(1, h.w) | is(2, h.sp) | is(32, h.dry) | is(64, h.mk), sf(h.off, f(p[1]), f(p[0])));
            // the Windfury strike has a chance of its own
            if mask & 4 != 0 { let w = and(wind, f(p[0])); chance = chance + w - if twice { f(0.0) } else { chance * w } }
            let mut go = luck(u, chance);
            if wait { go = go & now.simd_ge(self.p_ready[n].v()) }
            let go = bits(go);
            if go != 0 { self.effects(go, n, now) }
        }
        if self.stacking || !self.blows.is_empty() { self.procs(h, wind, now) }
    }
    #[inline(never)]
    fn effects(&mut self, go: u32, k: usize, now: I) {
        let p = &self.f.procs[k];
        let t = now.to_array();
        for l in each(go) {
            if p.icd > 0 { self.p_ready[k][l] = t[l] + p.icd }
            for a in &p.act { self.act(l, t[l], a, k) }
        }
    }
    /// Stacking effects of trinkets, and physical damage off hits, which Death Mark counts.
    #[inline(never)]
    fn procs(&mut self, h: &Landed, wind: I, now: I) {
        let fi = self.f;
        let key = self.key.v();
        if self.stacking { let t = now.to_array(); let o = bits(h.off); for l in each(bits(h.m)) { self.roll_stacks(l, t[l], (o >> l & 1) as usize) } for l in each(bits(wind)) { self.roll_stacks(l, t[l], 0) } }
        let marked = self.marked();
        for j in 0..self.blows.len() {
            let k = self.blows[j];
            let p = &fi.procs[k];
            let PAct::Dmg { min, max, apc, .. } = p.act[0] else { continue };
            let is = |b: u32, m: I| if p.mask & b != 0 { m } else { i(0) };
            let chance = and(is(1, h.w) | is(2, h.sp) | is(32, h.dry) | is(64, h.mk), sf(h.off, f(p.p[1]), f(p.p[0]))) + and(is(4, wind), f(p.p[0]));
            // plain damage needs no roll, unless Death Mark is up
            self.dmg.add(and(!marked, chance * (f((min + max) * 0.5) + f(apc) * self.c(AP) + self.c(PHYS)) * self.c(PHYS_X)));
            if bits(marked) != 0 { let u = draw(&mut self.rx, marked & h.m, key); let go = bits(marked & h.m & luck(hi(u), chance)); if go != 0 { self.effects(go, k, now) } }
        }
    }

    // -------------------------------------------------------------------------------------------- one look
    /// How long after a random moment the player looks: the residual life of looks every 150 to 350 ms. `u` is 16 bits.
    #[inline(always)]
    fn residual(&self, u: I) -> I {
        let (lo_, w) = (self.f.react_lo as f32, self.f.react_span as f32);
        let a = u.round_float() * f((lo_ + 0.5 * w) / 65536.0);
        let late = f(lo_ + w) - (f(w * w) - f(2.0 * w) * (a - f(lo_))).max(f(0.0)).sqrt();
        sf(mf(a.simd_le(f(lo_))), a, late).fast_trunc_int()
    }

    #[inline(always)]
    fn looks(&mut self, m: I, now: I) {
        let fi = self.f;
        let prog = &fi.prog.lanes;
        let key = self.key.v();

        // ---- energy: one per 0.1 s tick, two under Adrenaline Rush
        let from = self.e_at.v();
        let n = ((now - from).round_float() * f(1.000_000_2e-5)).fast_trunc_int() & m;
        let mut energy = self.energy.v() + n.round_float();
        let rushed = if fi.env.rush { self.t[F_RUSH].v() } else { i(0) };
        if fi.env.rush { energy += ((rushed.min(now) - from).max(i(0)).round_float() * f(1.000_000_2e-5)).fast_trunc_int().round_float() * and(m, f(fi.regen_rush - 1.0)) }
        energy = energy.min(f(fi.max_energy));
        self.e_at.set(from + n * i(100_000));

        // ---- what the rotation reads
        let ru = draw(&mut self.rr, m, key);
        let react = i(fi.react_lo) + cast::<U, I>(((ru >> 16u32) * U::splat(fi.react_span >> 4)) >> 12u32);
        let cp = self.cp.v();
        let (stealth, poised, cold) = (self.stealth.v(), self.poised.v(), self.cold.v());
        let knife = self.knife.v() & self.t[F_KNIFE].v().simd_gt(now);
        let eureka = if fi.eureka { self.t[F_RACE].v().simd_gt(now) } else { i(0) };
        let hidden = stealth | self.t[F_WINDOW].v().simd_gt(now);
        // 1 << cp, and a bit for each fact or its opposite
        let two = |m: I, k: i32| si(m, i(2 << k), i(1 << k));
        let state = cast::<U, I>(U::splat(1) << cast::<I, U>(cp.fast_trunc_int())) | two(hidden, S_HIDDEN) | two(stealth, S_STEALTH) | two(cold, S_COLD);
        for (k, (t, c)) in prog.prods.iter().enumerate() {
            let t = *t as usize & 31;
            let mut v = self.t[t].v() - now;
            if (F_SLICEDOWN..=F_GARROTEDOWN).contains(&t) { v = self.t[t - F_SLICEDOWN].v() - now + react + self.late[t - F_SLICEDOWN].v() }
            self.p[k & 63].set(v.round_float() * f(*c));
        }
        let p = &self.p;
        let mut e = [energy; NE];
        for &k in &prog.energies {
            let base = if k >= 4 && fi.eureka { sf(eureka, energy * f(1.0 / 0.9), energy) } else { energy };
            e[k as usize & 7] = base + match k & 3 { 1 => and(poised, f(fi.poised)), 2 => and(poised, f(fi.poised)) + and(knife, f(fi.knife_off)), 3 => and(knife, f(fi.knife_off)), _ => f(0.0) };
        }
        let rate = if fi.env.rush { sf(rushed.simd_gt(now), f(0.05), f(0.1)) } else { f(0.1) };

        // ---- the first line that holds, and the soonest any line can
        let (mut act, mut found, mut shut, mut best) = (i(0), i(0), i(0), f(1e9));
        for b in &prog.boxes {
            let mut need = and(shut | !(state & i(b.never)).simd_eq(i(0)), f(1e9));
            for (k, c) in &prog.rows[b.rows.clone()] { need = need.fast_max(p[*k as usize & 63].v() + f(*c)) }
            for (k, c) in &prog.least[b.least.clone()] { need = need.fast_max((f(*c) - e[*k as usize & 7]) * rate) }
            for c in &prog.most[b.most.clone()] { need = need.fast_max((energy - f(*c)) * f(1024.0)) }
            let open = mf(need.simd_le(f(EPS)));
            if b.pool {
                let sat = open & !shut & !found;
                let mut out = f(1e9);
                for (k, c) in &prog.rows[b.exits.clone()] { out = out.fast_min((p[*k as usize & 63].v() + f(*c)).fast_max(f(0.0))) }
                for (k, c) in &prog.least[b.spend.clone()] { out = out.fast_min(((f(*c) - e[*k as usize & 7]) * rate).fast_max(f(0.0))) }
                best = best.fast_min(sf(sat, out, f(1e9)));
                shut = shut | sat;
            } else {
                act = si(open & !found, i(b.act), act);
                found = found | open;
                best = best.fast_min(need);
            }
        }
        // an ability pressed inside the queue window goes off as its cooldown ends
        let q = self.q_at.v();
        let fire = q.simd_le(now);
        act = si(fire, self.q_act.v(), act);
        let go = m & (found | fire);
        if fi.slips { act = self.slip(act, go, energy + and(poised, f(fi.poised)), now) }
        let is = |a: Action| if self.has[a as usize] { act.simd_eq(i(a as i32)) & go } else { i(0) };

        // ---- nothing to press: sleep until just after a line opens
        let next = now + react;
        let open = now + ((best - f(0.11)).fast_max(f(0.0)) * f(1e6)).fast_min(f(9e8)).fast_trunc_int();
        let mut look = si(next.simd_ge(open), next, open + self.residual(lo(ru)));
        look = si(q.simd_lt(i(NEVER)), next.min(q), look);

        // ---- Shank, Ghostly Strike and Death Mark can be pressed 0.4 s early
        let (shank, ghostly, mark) = (is(Action::Shank), is(Action::Ghostly), is(Action::Mark));
        let ready = (shank & self.t[F_SHANK].v()) | (ghostly & self.t[F_GHOSTLY].v()) | (mark & self.t[F_MARKCD].v());
        let wait = (shank | ghostly | mark) & ready.simd_gt(now);
        look = si(wait, ready.min(next), look);
        let done = go & !wait;
        self.q_act.put(wait, act);
        self.q_at.set(si(wait, ready, si(done, i(NEVER), q)));
        let go = done;
        let is = |a: Action| if self.has[a as usize] { act.simd_eq(i(a as i32)) & go } else { i(0) };
        let (shank, ghostly, mark) = (shank & done, ghostly & done, mark & done);
        let (ss, bs, hemo, muti, ambush, garrote) = (is(Action::Sinister), is(Action::Backstab), is(Action::Hemorrhage), is(Action::Mutilate), is(Action::Ambush), is(Action::Garrote));
        let (evis, rupture, slice, expose) = (is(Action::Eviscerate), is(Action::Rupture), is(Action::Slice), is(Action::Expose));
        let build = ss | bs | hemo | muti | ghostly | ambush;
        let ends = evis | rupture | expose | mark;
        let fin = ends | slice;
        let cast_ = build | garrote | ends;
        let any = cast_ | slice | shank;

        // ---- the price
        let mut c = f(0.0);
        for (a, x) in &self.costs { c += and(act.simd_eq(i(*a)), f(*x)) }
        c -= and(poised & !(shank | mark), f(fi.poised)) + and(knife & fin, f(fi.knife_off));
        c = c.max(f(0.0));
        if fi.eureka { c *= sf(eureka & !(garrote | rupture | slice | expose | shank), f(0.9), f(1.0)) }
        let paid = and(any, c);
        energy -= paid;
        self.poised.set(poised & (!any | shank | mark));
        let used = fin & self.knife.v();
        self.knife.set(self.knife.v() & !fin);
        self.t[F_KNIFE].put(used, i(-NEVER / 2));
        let out = any & stealth;
        if bits(out) != 0 { self.stealth.set(stealth & !out); for s in &mut self.swing { let v = s.v(); s.put(out, v.max(now)) } }

        // ---- the strikes of the main hand, Eviscerate among them, all at once
        let a = draw(&mut self.rs, any, key);
        let b = draw(&mut self.rs, any, key);
        let z = draw(&mut self.rs, any, key);
        let sure = ambush | garrote | mark; // cannot be dodged or parried
        let landed = cast_ & hi(a).simd_ge(si(muti, self.n(MUTI_AVOID), si(sure, self.n(S_MISS), self.n(S_AVOID))));
        let power = if fi.eureka { sf(eureka & !shank, f(1.1), f(1.0)) } else { f(1.0) };
        let flaw = self.flaw.v() & (ss | bs | hemo);
        let icy = cold & (ss | bs | muti | ambush | evis);
        let has = self.has;
        let sum = |s: &Self, o: usize| -> F {
            let d = &s.d;
            let mut s = f(0.0);
            for (k, m) in [ss, bs, hemo, ghostly, ambush, muti].into_iter().enumerate() { if has[STRIKES[k] as usize] { s += and(m, d[o + k].v()) } }
            s
        };
        let marked = self.marked();
        let ruined = muti & self.deadly.v().simd_gt(now);
        let x = power * (f(1.0) + and(ruined, f(fi.k.muti_poison as f32)));
        let mid = (sum(self, SS_MID) + and(evis, self.c(EV_MID) + cp * self.c(EV_CP))) * x;
        let crit = (sum(self, SS_CRIT) + and(evis, self.c(CRIT)) + and(flaw | icy, f(1.0))).min(f(1.0));
        let by = sf(ambush | evis, f(1.0), f(fi.lethal - 1.0));
        let lands = sf(muti, and(landed, f(1.0)), sf(ambush, self.c(NOMISS), self.c(LAND)));
        let crits = landed & (build | evis) & luck(lo(a), crit);
        self.dmg.add(and(!marked & (build | evis), mid * (f(1.0) + by * crit) * lands));
        if self.marks {
            let g = marked & landed & (build | evis);
            if bits(g) != 0 {
                let u = draw(&mut self.rx, g, key);
                let half = (sum(self, SS_HALF) + and(evis, self.c(EV_HALF))) * x;
                let d = and(g, (mid + half * spread(hi(u))) * (f(1.0) + and(crits, by)));
                self.dmg.add(d);
                self.bank(g, d, 1.0);
            }
        }
        // ---- and those of the off hand
        let second = (muti & landed) | shank;
        let mut crits2 = i(0);
        if bits(second) != 0 {
            let w = draw(&mut self.rs, second, key);
            let mid = (and(muti, self.c(MO_MID)) + and(shank, self.c(SH_MID))) * x;
            let crit = (and(muti, self.c(MO_CRIT)) + and(shank, self.c(SH_CRIT)) + and(icy, f(1.0))).min(f(1.0));
            let by = sf(shank, f(1.0), f(fi.lethal - 1.0));
            crits2 = second & luck(hi(w), crit);
            self.dmg.add(and(second & !marked, mid * (f(1.0) + by * crit)));
            if self.marks { let g = second & marked; if bits(g) != 0 {
                let half = (and(muti, self.c(MO_HALF)) + and(shank, self.c(SH_HALF))) * x;
                let d = and(g, (mid + half * spread(lo(w))) * (f(1.0) + and(crits2, by)));
                self.dmg.add(d);
                self.bank(g, d, 1.0);
            } }
        }

        // ---- combo points and energy that come back
        let gives = landed & (build | garrote);
        let mut points = and(gives, sf(muti, f(fi.k.muti_cp as f32), f(1.0)));
        if fi.seal > 0 {
            let g = (crits & build | crits2 & muti) & now.simd_ge(self.seal.v()) & hi(z).simd_lt(i(fi.seal as i32));
            self.seal.put(g, now + i(500_000));
            points += and(g, f(1.0));
        }
        if fi.wounds > 0 { points += and(bs & landed & lo(z).simd_lt(i(fi.wounds as i32)), f(1.0)) }
        if fi.initiative > 0 { points += and((ambush | garrote) & landed & lo(z).simd_lt(i(fi.initiative as i32)), f(1.0)) }
        energy += and(cast_ & !landed, paid * f(0.8)) + and(shank, f(fi.shank_energy));
        if fi.head_rush { energy += and(crits & (ss | bs | hemo), f(fi.k.head_rush as f32)) }
        if fi.knife > 0 {
            let g = shank & hi(z).simd_lt(i(fi.knife as i32));
            points += and(g, f(fi.k.knife_cp as f32));
            self.knife.set(self.knife.v() | g);
            self.t[F_KNIFE].put(g, now + i(us(fi.k.knife_dur)));
        }
        let spent = slice | (landed & ends);
        if fi.relentless > 0.0 { energy += and(spent & luck(hi(z), cp * f(fi.relentless)), f(fi.k.relentless_energy as f32)) }
        let back = and(spent & lo(z).simd_lt(i(fi.ruthless as i32)), f(1.0));
        self.cp.set(sf(spent, back, (cp + points).min(f(5.0))));
        self.energy.set(energy.min(f(fi.max_energy)));
        self.flaw.set(self.flaw.v() & !flaw);
        if fi.flaw > 0.0 { let u = draw(&mut self.rs, evis & landed, key); self.flaw.set(self.flaw.v() | (evis & landed & luck(hi(u), cp * f(fi.flaw)))) }
        self.cold.set(cold & !(icy & landed));

        // ---- cooldowns and what they open
        let late = |s: &mut Self, m: I| delay(&mut s.rr, m, key, fi.late_cd);
        if self.has[Action::Shank as usize] {
            let l = late(self, shank);
            self.t[F_SHANK].put(shank, now + i(fi.cd[Action::Shank as usize]) + l);
            if fi.venom && bits(shank) != 0 { self.settle_deadly(shank, now); self.t[F_VENOM].put(shank, now + i(us(fi.k.venom_dur))) }
        }
        if self.has[Action::Ghostly as usize] {
            let l = late(self, ghostly);
            self.t[F_GHOSTLY].put(ghostly, now + i(fi.cd[Action::Ghostly as usize]) + l);
            self.t[F_WINDOW].put(ghostly & landed, now + i(us(fi.k.ghostly_window)));
        }
        self.t[F_WINDOW].put(garrote | (ambush & landed), i(-NEVER / 2));

        // ---- bleeds are paid out when they are replaced or their damage changes
        let h = hemo & landed;
        let (ru_, ga) = (rupture & landed, garrote & landed);
        if self.bleeds && bits(h | ru_ | ga) != 0 {
            self.settle_bleeds(h | ru_ | ga, now);
            if bits(ru_) != 0 {
                let x = fi.rupture * fi.dmg;
                self.t[F_RUPTURE].put(ru_, now + i(2 * S1 * fi.rupture_ticks) + cp.fast_trunc_int() * i(2 * S1));
                self.rupture_next.put(ru_, now + i(2 * S1));
                self.rupture.set(sf(ru_, (f(fi.k.rupture_tick as f32) + f(fi.k.rupture_cp as f32) * cp) * f(x), self.rupture.v()));
                self.rupture_ap.set(sf(ru_, cp.min(f(3.0)) * f(RUPTURE_AP[1] * x), self.rupture_ap.v()));
                if fi.slips { self.notice(1, ru_) }
            }
            if bits(ga) != 0 {
                self.t[F_GARROTE].put(ga, now + i(3 * S1 * fi.garrote_ticks));
                self.garrote_next.put(ga, now + i(3 * S1));
                if fi.slips { self.notice(2, ga) }
            }
        }
        self.t[F_HEMO].put(h, now + i(us(fi.k.hemo_dur)));

        // ---- Slice and Dice, Death Mark
        let mut change = i(0);
        if bits(slice) != 0 {
            let fresh = slice & self.t[F_SLICE].v().simd_le(now);
            let was = self.rush(now);
            self.t[F_SLICE].put(slice, now + ((f(fi.k.slice_dur as f32) + f(3.0) * cp) * f(fi.slice * 1e6)).fast_trunc_int());
            let x = was / self.rush(now);
            self.stretch(fresh, now, x);
            if fi.slips { self.notice(0, slice) }
            change = slice;
        }
        if self.marks && bits(mark) != 0 {
            let l = late(self, mark);
            self.t[F_MARKCD].put(mark, now + i(fi.cd[Action::Mark as usize]) + l);
            let g = mark & landed;
            let old = g & self.marked();
            if bits(old) != 0 { self.pay_mark(old, now) }
            self.settle_bleeds(g, now);
            self.mark_cp.set(sf(g, cp, self.mark_cp.v()));
            self.t[F_MARK].put(g, now + i(us(fi.k.mark_dur)));
            change = change | g;
        }
        if bits(change) != 0 { self.fades(change, now) }

        // ---- the next look is at the end of the global cooldown
        let gap = if fi.slips { delay(&mut self.rr, done, key, fi.gap) } else { i(0) };
        let gcd = now + i(GCD) + gap;
        self.gcd.put(any, gcd);
        look = si(any, gcd, look);
        self.look.put(m, look);

        // ---- nothing to press: time for an explosive
        let bomb = if fi.bombs.is_empty() { 0 } else { bits(m & !done & q.simd_ge(i(NEVER)) & !wait & !stealth & now.simd_ge(self.bomb_at.v())) };
        if bomb != 0 { let (t, b) = (now.to_array(), best.to_array()); for l in each(bomb) { self.throw(l, t[l], b[l]) } }

        // ---- what the hits set off. Death Mark carries no poison
        let struck = landed;
        if bits(struck) != 0 { self.on_cast(&Landed { m: struck, off: i(0), totem: i(-1), venom: struck & !mark, w: i(0), sp: struck & (build | evis), dry: struck & (rupture | garrote), mk: struck & (expose | mark) }, b, now) }
        self.later.put(second, si(shank, i(2), i(1)));
        self.pend_at.put(second, now);

        // ---- the rare rest, a lane at a time
        let odd = bits(done & !any) | bits(expose & landed);
        if odd != 0 { let (t, ac, n) = (now.to_array(), act.to_array(), cp.to_array()); for l in each(odd) { self.odd(l, t[l], ac[l], n[l]) } }
    }
    #[inline(never)]
    fn on_cast(&mut self, h: &Landed, b: U, now: I) { self.on_hit(h, b, now) }

    // -------------------------------------------------------------------------------------------- mistakes, as in engine.rs
    /// How the end of what was just put up will be noticed: how late, or too early.
    fn notice(&mut self, k: usize, m: I) {
        let key = self.key.v();
        let l = delay(&mut self.rr, m, key, self.f.late_down);
        self.late[k].put(m, l);
        if self.f.early > 0 { let e = hi(draw(&mut self.rr, m, key)).simd_lt(i(self.f.early as i32)); self.early[k].put(m, e) }
    }
    /// The buttons the players hit when the rotation says `act`. `have` is the energy, Poised included.
    #[inline(never)]
    fn slip(&mut self, act: I, go: I, have: F, now: I) -> I {
        let fi = self.f;
        let is = |a: Action| act.simd_eq(i(a as i32)) & go;
        let to = |m: I, a: Action, o: I| si(m, i(a as i32), o);
        let can = |a: Action| if fi.env.can[a as usize] { mf(have.simd_ge(f(fi.cost[a as usize]))) } else { i(0) };
        let soon = |t: I| t.simd_gt(now) & (t - now).simd_le(i(3 * S1));
        let (evis, others, stab) = (is(Action::Eviscerate), is(Action::Slice) | is(Action::Rupture) | is(Action::Mark), is(Action::Backstab));
        let a = evis & self.early[0].v() & soon(self.t[F_SLICE].v()) & can(Action::Slice);
        let b = evis & !a & self.early[1].v() & soon(self.t[F_RUPTURE].v()) & can(Action::Rupture);
        let o = to(a, Action::Slice, to(b, Action::Rupture, act));
        if fi.wrong == 0 { return o }
        let m = (evis | others | stab) & !(a | b);
        let w = m & hi(draw(&mut self.rr, m, self.key.v())).simd_lt(i(fi.wrong as i32));
        to(w & evis & can(Action::Slice), Action::Slice, to(w & others & can(Action::Eviscerate), Action::Eviscerate, to(w & stab & can(Action::Sinister), Action::Sinister, o)))
    }

    // -------------------------------------------------------------------------------------------- slow path
    /// Long cooldowns, items and the like.
    #[cold]
    #[inline(never)]
    fn odd(&mut self, l: usize, now: i32, act: i32, cp: f32) {
        let fi = self.f;
        let a = ALL[act as usize % NACT];
        let late = |s: &mut Self| if fi.late_cd > 0 { (s.s[l].rng.f() * fi.late_cd as f32) as i32 } else { 0 };
        let cd = now + fi.cd[a as usize];
        let mut instant = true;
        match a {
            Action::Expose => {
                // takes the place of the warriors' five Sunder Armors
                self.t[F_EXPOSE][l] = now + us(fi.k.expose_dur);
                if !fi.sunder { self.settle_one(l, now); self.s[l].sunders = ((fi.k.expose_cp * cp as f64 / fi.k.sunder).round() as usize).min(5); self.recalc(l, now) }
                return;
            }
            Action::Flurry => {
                let mut c = fi.cost[a as usize];
                if self.poised[l] != 0 { c -= fi.poised; self.poised[l] = 0 }
                self.energy[l] -= c.max(0.0);
                let was = self.pace(l, now);
                self.t[F_FLURRY][l] = now + us(fi.k.flurry_dur); self.t[F_FLURRYCD][l] = cd + late(self);
                let x = was / self.pace(l, now);
                self.hurry(l, now, x);
                self.fade_at[l] = self.fade_at[l].min(self.t[F_FLURRY][l]);
                instant = false;
            }
            Action::Rush => { self.t[F_RUSH][l] = now + us(fi.k.rush_dur); self.t[F_RUSHCD][l] = cd + late(self); instant = false }
            Action::Preparation => { self.t[F_PREP][l] = cd; for k in [F_COLD, F_PREMED, F_VANISH, F_GHOSTLY, F_FLURRYCD, F_RUSHCD, F_SHANK] { self.t[k][l] = now } instant = false }
            // the rest is off the global cooldown: look again at once
            Action::Cold => { self.t[F_COLD][l] = cd + late(self); self.cold[l] = -1 }
            Action::Premeditation => { self.t[F_PREMED][l] = cd; self.cp[l] = (self.cp[l] + fi.k.premed_cp as f32).min(5.0) }
            Action::Vanish => { self.t[F_VANISH][l] = cd; self.stealth[l] = -1 }
            Action::Items => self.use_items(l, now, None),
            Action::Potion => self.use_items(l, now, fi.potion),
            Action::Racial => { let b = fi.racial.unwrap(); self.t[F_RACECD][l] = now + fi.racial_cd; self.gain(l, b, now); self.t[F_RACE][l] = self.s[l].b_exp[b] }
            Action::Tea => { self.t[F_TEA][l] = now + 300 * S1; self.energy[l] = fi.max_energy }
            _ => {}
        }
        if !instant { self.gcd[l] = now + GCD + if fi.gap > 0 { (self.s[l].rng.f() * fi.gap as f32) as i32 } else { 0 } }
        self.look[l] = if instant { now } else { self.gcd[l] };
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
        self.dmg[l] += (b.min + b.max) * 0.5 * self.d[SPELL][l];
        if b.cast > 0 { self.gcd[l] = now + b.cast; self.look[l] = self.gcd[l] }
    }
    fn lane(l: usize) -> I { let mut a = ZI; a[l] = -1; a.v() }
    fn settle_one(&mut self, l: usize, now: i32) { self.settle(Self::lane(l), i(now)) }
    /// The lane's Slice and Dice and Blade Flurry as a factor on attack speed.
    fn pace(&self, l: usize, now: i32) -> f32 { let k = &self.f.k; (if self.t[F_SLICE][l] > now { 1.0 + k.slice_haste as f32 } else { 1.0 }) * if self.t[F_FLURRY][l] > now { 1.0 + k.flurry_haste as f32 } else { 1.0 } }
    fn hurry(&mut self, l: usize, now: i32, x: f32) { for s in &mut self.swing { if s[l] > now && s[l] < NEVER { s[l] = now + ((s[l] - now) as f32 * x) as i32 } } }

    /// The numbers for a state of armor and effects, from memory if they have been worked out before.
    fn row(&mut self, l: usize) -> usize {
        let s = &self.s[l];
        let mut key = s.sunders as u64;
        for k in 0..self.f.buffs.len() { key = key.wrapping_add(s.b_n[k] as u64 * self.weight[k]) }
        let at = (key.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 56) as usize;
        let k = self.place[at] as usize;
        if self.memo && k < self.rows.len() && self.rows[k].0 == key { return k }
        let (mut d, mut h) = (Dyn::default(), 1.0);
        for (b, x) in self.f.buffs.iter().enumerate() { d.count(x, s.b_n[b]); for _ in 0..s.b_n[b] { h *= x.haste } }
        let dv = if d == Dyn::default() { self.r.table[s.sunders] } else { derive(self.f, &d, self.f.armor - self.f.armor_static - self.f.k.sunder as f32 * s.sunders as f32) };
        let v = (key, numbers(self.f, &d, &dv, h));
        if k < self.rows.len() { self.rows[k] = v; return k }
        self.rows.push(v);
        self.place[at] = (self.rows.len() - 1) as u16;
        self.rows.len() - 1
    }
    /// The lane's effects or the boss's armor have changed.
    fn recalc(&mut self, l: usize, now: i32) {
        let k = self.row(l);
        let old = self.d[HASTE][l];
        for &c in &self.live { let c = c as usize & 127; self.d[c][l] = self.rows[k].1[c] }
        let new = self.d[HASTE][l];
        if new != old { self.hurry(l, now, old / new) }
    }
    fn touch(&mut self, l: usize) { let s = &self.s[l]; self.slow_at[l] = s.armor_next.min(s.aux) }

    /// Runs the lane's slow events up to `now` in time order.
    #[cold]
    #[inline(never)]
    fn catch_up(&mut self, l: usize, now: i32) {
        loop {
            let (a, x) = (self.s[l].armor_next, self.s[l].aux);
            let k = a.min(x);
            if k > now { break }
            if a <= x {
                let s = &mut self.s[l];
                s.sunders += 1;
                s.armor_next = if s.sunders >= 5 { NEVER } else { a + 1_500_000 };
                self.recalc(l, k);
            } else { self.expire(l, k) }
        }
        self.touch(l);
    }
    fn gain(&mut self, l: usize, b: usize, now: i32) {
        let bf = &self.f.buffs[b];
        let n0 = self.s[l].b_n[b];
        let n = (n0 + 1).min(bf.max);
        let s = &mut self.s[l];
        s.b_exp[b] = now + bf.dur;
        s.aux = s.aux.min(s.b_exp[b]);
        if n != n0 { self.settle_one(l, now); self.s[l].b_n[b] = n; self.recalc(l, now) }
        self.buff_timer(l);
        self.touch(l);
        self.poke(l, now);
    }
    fn buff_timer(&mut self, l: usize) { let s = &self.s[l]; let mut m = -NEVER / 2; for b in 0..self.f.buffs.len() { if s.b_n[b] > 0 { m = m.max(s.b_exp[b]) } } self.t[F_BUFF][l] = m }
    fn expire(&mut self, l: usize, now: i32) {
        let fi = self.f;
        let (mut next, mut ch) = (NEVER, false);
        for b in 0..fi.buffs.len() {
            if self.s[l].b_n[b] > 0 && self.s[l].b_exp[b] <= now { if !ch { self.settle_one(l, now) } let s = &mut self.s[l]; s.b_n[b] = 0; s.b_exp[b] = NEVER; ch = true }
            next = next.min(self.s[l].b_exp[b]);
        }
        if self.s[l].stack_next <= now {
            self.s[l].stack_next = NEVER;
            for u in &fi.uses { if let (Some(st), Some(b)) = (u.stack, u.buff) { if st.every > 0 && self.s[l].b_n[b] > 0 {
                if !ch { self.settle_one(l, now) }
                self.add_stack(l, st.buff, self.s[l].b_exp[b]);
                next = next.min(self.s[l].b_exp[b]);
                self.s[l].stack_next = now + st.every;
                ch = true;
            } } }
        }
        next = next.min(self.s[l].stack_next);
        for p in 0..8 {
            let (t, n, d, src, per, phys) = self.s[l].pdot[p];
            if n > 0 && t <= now {
                self.dmg[l] += d;
                if phys { self.bank_one(l, d) }
                self.s[l].pdot[p] = if n > 1 { (t + per, n - 1, d, src, per, phys) } else { (NEVER, 0, 0.0, 0, S1, false) };
            }
            next = next.min(self.s[l].pdot[p].0);
        }
        self.s[l].aux = next;
        if ch { self.recalc(l, now); self.buff_timer(l) }
    }
    fn add_stack(&mut self, l: usize, b: usize, exp: i32) { let s = &mut self.s[l]; s.b_n[b] = (s.b_n[b] + 1).min(self.f.buffs[b].max); s.b_exp[b] = exp; s.aux = s.aux.min(exp) }
    fn roll_stacks(&mut self, l: usize, now: i32, h: usize) {
        let fi = self.f;
        for u in &fi.uses { if let (Some(st), Some(b)) = (u.stack, u.buff) { if st.p > 0.0 && self.s[l].b_n[b] > 0 && self.s[l].rng.f() < st.p * if h == 0 { fi.mh.speed } else { fi.oh.speed } {
            self.settle_one(l, now);
            self.add_stack(l, st.buff, self.s[l].b_exp[b]);
            self.recalc(l, now);
            self.touch(l);
        } } }
    }
    fn bank_one(&mut self, l: usize, d: f32) { if self.mark_cp[l] > 0.0 && d > 0.0 { self.bank(Self::lane(l), f(d), 1.0) } }
    /// The player who waits looks again a reaction time after something has changed.
    fn poke(&mut self, l: usize, now: i32) {
        if self.gcd[l] <= now {
            let (lo, w) = (self.f.react_lo as f32, self.f.react_span as f32);
            let a = self.s[l].rng.f() * (lo + 0.5 * w);
            let k = if a <= lo { a } else { lo + w - (w * w - 2.0 * w * (a - lo)).max(0.0).sqrt() };
            self.look[l] = self.look[l].min(now + k as i32);
        }
    }
    fn act(&mut self, l: usize, now: i32, a: &PAct, src: usize) {
        match *a {
            PAct::Dmg { min, max, apc, phys, leech } => {
                let base = (min + max) * 0.5;
                if !phys { self.dmg[l] += base * self.d[if leech { NORESIST } else { SPELL }][l]; return }
                let add = apc * self.d[AP][l] + self.d[PHYS][l];
                if self.mark_cp[l] == 0.0 { self.dmg[l] += (base + add) * self.d[PHYS_X][l]; return }
                let g = &mut self.s[l].rng;
                let (u, r, c) = (g.f(), g.f(), g.f());
                if r >= self.d[LAND][l] { return }
                let crit = self.d[CRIT][l];
                let d = (min + (max - min) * u + add) * self.d[PHYS_X][l] / (self.d[LAND][l] * (1.0 + crit)) * if c < crit { 2.0 } else { 1.0 };
                self.dmg[l] += d;
                self.bank_one(l, d);
            }
            PAct::Dot { tick, n, per, phys } => {
                let s = &mut self.s[l];
                let slot = (0..8).find(|&k| s.pdot[k].1 > 0 && s.pdot[k].3 == src).or_else(|| (0..8).find(|&k| s.pdot[k].1 == 0));
                if let Some(k) = slot { s.pdot[k] = (now + per, n, tick, src, per, phys); s.aux = s.aux.min(now + per); self.touch(l) }
            }
            PAct::Buff(b) => self.gain(l, b, now),
            // the attacks come in the next steps; those that they set off themselves are not counted here
            PAct::Extra(n) => { self.pend[l] += n as i32; self.pend_at[l] = now }
            PAct::Energy(e) => {
                let from = self.e_at[l];
                let n = (now - from).max(0) / 100_000;
                let twice = if self.f.env.rush { (self.t[F_RUSH][l].min(now) - from).max(0) / 100_000 } else { 0 };
                self.e_at[l] = from + n * 100_000;
                self.energy[l] = ((self.energy[l] + n as f32 + twice as f32 * (self.f.regen_rush - 1.0)).min(self.f.max_energy) + e).min(self.f.max_energy);
                self.poke(l, now);
            }
        }
    }
    fn use_items(&mut self, l: usize, now: i32, only: Option<usize>) {
        let fi = self.f;
        for k in 0..fi.uses.len() {
            let u = &fi.uses[k];
            if only.map_or(u.cat == CAT_POT, |o| o != k) || self.s[l].u_ready[k] > now + 1000 { continue }
            self.s[l].u_ready[k] = now + u.cd;
            if u.cat == CAT_POT { self.t[F_POT][l] = now + u.catcd.max(u.cd) } else if u.cat != 0 { for j in 0..fi.uses.len() { if j != k && fi.uses[j].cat == u.cat { let r = &mut self.s[l].u_ready[j]; *r = (*r).max(now + u.catcd) } } }
            if let Some(b) = u.buff { self.gain(l, b, now) }
            if let Some(st) = u.stack { if st.every > 0 {
                self.settle_one(l, now);
                self.add_stack(l, st.buff, self.s[l].b_exp[u.buff.unwrap()]);
                self.recalc(l, now);
                let s = &mut self.s[l];
                s.stack_next = now + st.every; s.aux = s.aux.min(s.stack_next);
                self.touch(l);
            } }
            for a in &u.act { self.act(l, now, a, usize::MAX) }
        }
        self.t[F_USE][l] = (0..fi.uses.len()).filter(|k| fi.uses[*k].cat != CAT_POT).map(|k| self.s[l].u_ready[k]).min().unwrap_or(NEVER).min(NEVER);
    }
}
/// The abilities that the vector path knows from start to end.
fn fast(a: Action) -> bool { use Action::*; matches!(a, Sinister | Backstab | Hemorrhage | Mutilate | Ghostly | Shank | Ambush | Garrote | Eviscerate | Rupture | Slice | Expose | Mark) }
const STRIKES: [Action; 6] = [Action::Sinister, Action::Backstab, Action::Hemorrhage, Action::Ghostly, Action::Ambush, Action::Mutilate];
