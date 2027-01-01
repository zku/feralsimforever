//! Numbers of several fights side by side, and what every engine in `lanes.rs` does with them.
//!
//! The program plays the sixteen fights of a batch in lockstep. In a browser a register holds four numbers and there are
//! sixteen of them, so there a batch is played in parts of eight or four, whatever suits the class: with all sixteen most of
//! the time went into moving numbers between registers and memory. Every fight has its own dice, so it makes no difference
//! to any result.
use crate::rules::EPS;
use bytemuck::cast;
#[cfg(not(target_family = "wasm"))] pub use wide::{f32x16 as F, i32x16 as I, u32x16 as U};
#[cfg(target_family = "wasm")] pub use crate::class::browser::{F, I, U};
/// What a class can play with in a browser.
#[cfg(target_family = "wasm")] #[allow(dead_code)] pub mod by4 { pub use wide::{f32x4 as F, i32x4 as I, u32x4 as U}; }
#[cfg(target_family = "wasm")] #[allow(dead_code)] pub mod by8 { pub use wide::{f32x8 as F, i32x8 as I, u32x8 as U}; }

/// Fights in a batch.
pub const N: usize = 16;
/// Fights in lockstep.
pub const W: usize = std::mem::size_of::<F>() / 4;
#[derive(Clone, Copy, Debug)]
#[cfg_attr(target_family = "wasm", repr(C, align(16)))]
#[cfg_attr(not(target_family = "wasm"), repr(C, align(64)))]
pub struct A<T: Copy>(pub [T; W]);
impl<T: Copy> std::ops::Index<usize> for A<T> { type Output = T; #[inline(always)] fn index(&self, i: usize) -> &T { &self.0[i & (W - 1)] } }
impl<T: Copy> std::ops::IndexMut<usize> for A<T> { #[inline(always)] fn index_mut(&mut self, i: usize) -> &mut T { &mut self.0[i & (W - 1)] } }
#[allow(dead_code)]
impl A<f32> { #[inline(always)] pub fn v(&self) -> F { F::from_array(self.0) } #[inline(always)] pub fn set(&mut self, v: F) { self.0 = v.to_array() } #[inline(always)] pub fn add(&mut self, v: F) { self.set(self.v() + v) } }
#[allow(dead_code)]
impl A<i32> { #[inline(always)] pub fn v(&self) -> I { I::from_array(self.0) } #[inline(always)] pub fn set(&mut self, v: I) { self.0 = v.to_array() } /// `x` in the lanes of `m`
    #[inline(always)] pub fn put(&mut self, m: I, x: I) { self.set(si(m, x, self.v())) } }
impl A<u32> { #[inline(always)] pub fn v(&self) -> U { U::from_array(self.0) } #[inline(always)] pub fn set(&mut self, v: U) { self.0 = v.to_array() } }
pub const Z: A<f32> = A([0.0; W]);
pub const ZI: A<i32> = A([0; W]);
pub const ZU: A<u32> = A([0; W]);
#[inline(always)] pub fn f(x: f32) -> F { F::splat(x) }
#[inline(always)] pub fn i(x: i32) -> I { I::splat(x) }
/// Reads what the compiler is not to know.
#[cfg(target_family = "wasm")]
#[inline(always)]
pub fn seen<T: Copy>(x: &A<T>) -> A<T> {
    // one register at a time, or it reads one number at a time
    const K: usize = W / 4;
    let p: *const std::arch::wasm32::v128 = (x as *const A<T>).cast();
    let v: [std::arch::wasm32::v128; K] = std::array::from_fn(|k| unsafe { std::ptr::read_volatile(p.add(k)) });
    unsafe { std::mem::transmute_copy(&v) }
}
/// A fixed number, `fk!(1.0)` or `ik!(5)`. A browser builds it from scratch wherever it is used, in three instructions; out
/// of memory, where the compiler is told not to look, it is one.
#[cfg(target_family = "wasm")]
macro_rules! fk { ($x:expr) => {{ const C: &A<f32> = &A([$x; W]); $crate::simd::seen(C).v() }} }
#[cfg(target_family = "wasm")]
macro_rules! ik { ($x:expr) => {{ const C: &A<i32> = &A([$x; W]); $crate::simd::seen(C).v() }} }
#[cfg(not(target_family = "wasm"))]
macro_rules! fk { ($x:expr) => { f($x) } }
#[cfg(not(target_family = "wasm"))]
macro_rules! ik { ($x:expr) => { i($x) } }
pub(crate) use {fk, ik};
/// The same for a number below 32.
#[inline(always)]
pub fn few(k: usize) -> I {
    #[cfg(target_family = "wasm")] { static ALL: [A<i32>; 32] = { let mut a = [ZI; 32]; let mut k = 0; while k < 32 { a[k] = A([k as i32; W]); k += 1 } a }; seen(&ALL[k & 31]).v() }
    #[cfg(not(target_family = "wasm"))] i(k as i32)
}
/// A whole number from 0 to 2^31 as a float. Where the compiler sees that it is not negative it takes a conversion that costs
/// browsers eight instructions instead of one, so it is not shown.
#[inline(always)]
pub fn real(x: I) -> F {
    #[cfg(target_family = "wasm")] { let x = A(x.to_array()); seen(&x).v().round_float() }
    #[cfg(not(target_family = "wasm"))] x.round_float()
}
/// masks are all-ones / all-zeros i32 lanes
#[inline(always)] pub fn mf(m: F) -> I { cast(m) }
#[cfg(not(target_feature = "relaxed-simd"))] #[inline(always)] pub fn sf(m: I, a: F, b: F) -> F { cast::<I, F>(m).select(a, b) }
#[cfg(not(target_feature = "relaxed-simd"))] #[inline(always)] pub fn si(m: I, a: I, b: I) -> I { m.select(a, b) }
#[cfg(not(target_feature = "relaxed-simd"))] #[inline(always)] pub fn trunc(x: F) -> I { x.fast_trunc_int() }
#[cfg(target_feature = "relaxed-simd")] type R = [std::arch::wasm32::v128; W / 4];
#[cfg(target_feature = "relaxed-simd")] #[inline(always)] pub fn sf(m: I, a: F, b: F) -> F { cast(si(m, cast(a), cast(b))) }
#[cfg(target_feature = "relaxed-simd")] #[inline(always)] pub fn si(m: I, a: I, b: I) -> I { use std::mem::transmute as t; unsafe { let (m, a, b): (R, R, R) = (t(m), t(a), t(b)); t::<R, I>(std::array::from_fn(|k| std::arch::wasm32::i32x4_relaxed_laneselect(a[k], b[k], m[k]))) } }
#[cfg(target_feature = "relaxed-simd")] #[inline(always)] pub fn trunc(x: F) -> I { use std::mem::transmute as t; unsafe { let x: R = t(x); t::<R, I>(x.map(|x| std::arch::wasm32::i32x4_relaxed_trunc_f32x4(x))) } }
#[inline(always)] pub fn and(m: I, a: F) -> F { cast::<I, F>(m & cast::<F, I>(a)) }
#[inline(always)] pub fn bits(m: I) -> u32 { m.to_bitmask() as u32 }
#[inline(always)] pub fn on(x: bool) -> I { i(-(x as i32)) }
/// the set bits of a lane mask
#[inline(always)]
pub fn each(mut m: u32) -> impl Iterator<Item = usize> { std::iter::from_fn(move || { if m == 0 { None } else { let l = m.trailing_zeros() as usize; m &= m - 1; Some(l) } }) }
/// 1 << k, for k from 0 to 15
#[cfg(not(target_family = "wasm"))]
#[inline(always)] pub fn bit_of(k: I) -> U { U::splat(1) << cast::<I, U>(k) }
/// Browsers have no such shift: k is one byte of its lane, which is looked up for the low and for the high byte.
#[cfg(target_family = "wasm")]
#[inline(always)]
pub fn bit_of(k: I) -> U {
    let k: [wide::u8x16; W / 4] = cast(k);
    let look = |t: [u8; 16]| -> U { cast::<_, U>(k.map(|k| wide::u8x16::from_array(t).shuffle_zeroing(k))) & U::splat(0xff) };
    look([1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0]) | (look([0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 4, 8, 16, 32, 64, 128]) << 8u32)
}

const K: u32 = 0x9e37_79b9;
/// One 32-bit draw from the stream `s`, advanced only in the lanes of `m`.
#[inline(always)]
pub fn draw(s: &mut A<u32>, m: I, key: U) -> U {
    let mut z = s.v() + (U::splat(K) & cast::<I, U>(m));
    s.set(z);
    z = (z ^ (z >> 16u32)) * U::splat(0x85eb_ca6b) ^ key;
    z = (z ^ (z >> 13u32)) * U::splat(0xc2b2_ae35);
    z ^ (z >> 16u32)
}
#[inline(always)] pub fn hi(z: U) -> I { cast(z >> 16u32) }
#[inline(always)] pub fn lo(z: U) -> I { cast(z & U::splat(0xffff)) }

// ---------------------------------------------------------------------------------------------- numbers worked out before
/// What one combination of armor and stacks of temporary effects makes of every hit, kept for the next fight that gets there.
pub struct Memo<T> { rows: Vec<(u64, T)>, place: [u16; 256], weight: Vec<u64>, works: bool }
impl<T> Memo<T> {
    /// `others`: how many states there are besides the effects. `most`: the most stacks of each effect.
    pub fn new(others: u64, most: impl Iterator<Item = u32>) -> Memo<T> {
        let (mut w, mut works) = (others, true);
        // every combination has a number of its own, if there are not too many
        let weight = most.map(|m| { let k = w; match w.checked_mul(m as u64 + 1) { Some(x) => w = x, None => works = false } k }).collect();
        Memo { rows: vec![], place: [u16::MAX; 256], weight, works }
    }
    /// Where the numbers of this combination are, if need be after `make`.
    #[inline(always)]
    pub fn at(&mut self, other: u64, stacks: &[u32], make: impl FnOnce() -> T) -> usize {
        let key = self.weight.iter().zip(stacks).fold(other, |k, (w, n)| k.wrapping_add(w.wrapping_mul(*n as u64)));
        let at = (key.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 56) as usize;
        let k = self.place[at] as usize;
        if k < self.rows.len() {
            if !self.works || self.rows[k].0 != key { self.rows[k] = (key, make()) }
            return k
        }
        self.rows.push((key, make()));
        self.place[at] = (self.rows.len() - 1) as u16;
        self.rows.len() - 1
    }
    #[inline(always)] pub fn get(&self, k: usize) -> &T { &self.rows[k].1 }
}

// ---------------------------------------------------------------------------------------------- the rotation
/// How far something is from holding, in seconds: `x * c + b`, `(b - x) * rate` or `(x - b) * 1024`, where `x` is the place
/// of a number below.
#[derive(Clone, Copy, PartialEq, Debug)]
#[allow(dead_code)]
pub enum Cell { Line { x: u8, c: f32, b: f32 }, Room { x: u8, b: f32 }, Full { x: u8, b: f32 } }
/// A line of the rotation: shut while a fight's state has any bit of `never`, else open once all its cells are down to zero.
#[derive(Clone, Debug)]
pub struct Step { pub act: i32, /** nothing below it is pressed while it holds, which ends with its first exit */ pub pool: bool, pub never: i32, pub cells: Vec<Cell>, pub exits: Vec<Cell> }
/// Numbers that a rotation can read: first timers, in microseconds from now, and from `FLOATS` on any others. The rate of
/// `Cell::Room` is the last.
pub const READS: usize = 64;
pub const FLOATS: usize = 32;
pub const RATE: u8 = READS as u8 - 1;
pub type Timers = [A<i32>; FLOATS];

type Span = std::ops::Range<usize>;
#[derive(Clone, Debug)]
struct Flat { act: i32, pool: bool, never: i32, rows: Span, rooms: Span, fulls: Span, out_rows: Span, out_rooms: Span }
/// The lines as tables; products are shared between lines.
#[derive(Clone, Debug)]
pub struct Guide { read: u64, timers: Vec<u8>, prods: Vec<(u8, f32)>, rows: Vec<(u8, f32)>, rooms: Vec<(u8, f32)>, fulls: Vec<(u8, f32)>, flat: Vec<Flat>, /** lines before the first that waits */ head: usize, #[cfg_attr(not(target_family = "wasm"), allow(dead_code))] pub lines: Vec<Step> }
/// Room for the products and for how far every line is from holding, kept so that no look has to clear it.
pub struct Desk { pub x: [A<f32>; READS], p: [A<f32>; 256], need: Vec<A<f32>>, #[cfg(target_family = "wasm")] plan: Option<crate::jit::Plan> }

impl Guide {
    pub fn new(lines: Vec<Step>) -> Guide {
        let mut s = Guide { read: 0, timers: vec![], prods: vec![], rows: vec![], rooms: vec![], fulls: vec![], flat: vec![], head: lines.iter().position(|l| l.pool).unwrap_or(lines.len()), lines: vec![] };
        for l in &lines {
            let mut add = |v: &[Cell]| -> (Span, Span, Span) {
                let (a, b, c) = (s.rows.len(), s.rooms.len(), s.fulls.len());
                for x in v { match *x {
                    Cell::Line { x, c, b } => {
                        // a byte names a product; a rotation has a few dozen
                        let k = s.prods.iter().position(|p| *p == (x, c)).unwrap_or_else(|| { s.prods.push((x, c)); s.prods.len() - 1 });
                        s.rows.push((k.min(255) as u8, b));
                    }
                    Cell::Room { x, b } => s.rooms.push((x, b)),
                    Cell::Full { x, b } => s.fulls.push((x, b)),
                } }
                (a..s.rows.len(), b..s.rooms.len(), c..s.fulls.len())
            };
            let (rows, rooms, fulls) = add(&l.cells);
            let (out_rows, out_rooms, _) = add(&l.exits);
            s.flat.push(Flat { act: l.act, pool: l.pool, never: l.never, rows, rooms, fulls, out_rows, out_rooms });
        }
        for (x, _) in s.prods.iter().chain(&s.rooms).chain(&s.fulls) { s.read |= 1 << x }
        s.timers = (0..FLOATS as u8).filter(|x| s.read >> x & 1 == 1).collect();
        s.lines = lines;
        s
    }
    /// Does it read this number?
    #[inline(always)]
    pub fn reads(&self, x: usize) -> bool { self.read >> x & 1 == 1 }
    /// A place to work at for so many batches.
    #[cfg_attr(not(target_family = "wasm"), allow(unused_variables))]
    pub fn desk(&self, batches: u64) -> Desk { Desk { x: [Z; READS], p: [Z; 256], need: vec![Z; self.flat.len()], #[cfg(target_family = "wasm")] plan: crate::jit::plan(&self.lines, 4 * W as u32, batches) } }
    /// What to press at `now` by the timers `t` and the numbers in `d.x`: the first line that holds, whether there is one, and
    /// the soonest any line can.
    #[inline(always)]
    pub fn decide(&self, d: &mut Desk, t: &Timers, now: I, state: U) -> (I, I, F) {
        #[cfg(target_family = "wasm")]
        if let Some(p) = &d.plan {
            let (head, mut o) = ([A(cast::<U, I>(state).to_array()), A(now.to_array())], [Z; 2]);
            (p.code)(d.x.as_ptr().cast(), t.as_ptr().cast(), head.as_ptr().cast(), p.numbers.as_ptr(), o.as_mut_ptr().cast());
            let act: I = mf(o[0].v());
            return (act & ik!(255), act.simd_gt(i(0)), o[1].v())
        }
        for k in &self.timers { let k = *k as usize & (FLOATS - 1); d.x[k].set((t[k].v() - now).round_float()) }
        self.walk(d, state)
    }
    #[cfg_attr(target_family = "wasm", inline(never))]
    #[cfg_attr(not(target_family = "wasm"), inline(always))]
    fn walk(&self, d: &mut Desk, state: U) -> (I, I, F) {
        let Desk { x, p, need, .. } = d;
        for (p, (fx, c)) in p.iter_mut().zip(&self.prods) { p.set(x[*fx as usize & (READS - 1)].v() * f(*c)) }
        let rate = x[RATE as usize].v();
        let row = |r: &(u8, f32)| p[r.0 as usize].v() + f(r.1);
        let room = |r: &(u8, f32)| (f(r.1) - x[r.0 as usize & (READS - 1)].v()) * rate;
        let full = |r: &(u8, f32)| (x[r.0 as usize & (READS - 1)].v() - f(r.1)) * f(1024.0);
        // kept in memory, or the compiler works it out again for every line
        #[cfg(target_family = "wasm")] let state = std::hint::black_box(A(state.to_array())).v();
        // how far every line is from holding
        for (b, n) in self.flat.iter().zip(need.iter_mut()) {
            let mut m = if b.never != 0 { and(!(cast::<U, I>(state) & i(b.never)).simd_eq(i(0)), f(1e9)) } else { f(0.0) };
            let mut q = self.rows[b.rows.clone()].chunks_exact(2);
            for r in &mut q { m = m.fast_max(row(&r[0])).fast_max(row(&r[1])) }
            if let [r] = q.remainder() { m = m.fast_max(row(r)) }
            for r in &self.rooms[b.rooms.clone()] { m = m.fast_max(room(r)) }
            for r in &self.fulls[b.fulls.clone()] { m = m.fast_max(full(r)) }
            n.set(m);
        }
        // up to the first line that waits there is nothing to keep track of but what came before
        let (mut act, mut found, mut best) = (i(0), i(0), f(1e9));
        let (head, tail) = self.flat.split_at(self.head);
        let (first, rest) = need.split_at(self.head);
        for (b, n) in head.iter().zip(first) {
            let n = n.v();
            let open = mf(n.simd_le(f(EPS)));
            act = act | (open & !found & i(b.act));
            found = found | open;
            best = best.fast_min(n);
        }
        let mut shut = i(0);
        for (b, n) in tail.iter().zip(rest) {
            let n = n.v().fast_max(and(shut, f(1e9)));
            let open = mf(n.simd_le(f(EPS)));
            if b.pool {
                let sat = open & !found;
                let mut out = f(1e9);
                for r in &self.rows[b.out_rows.clone()] { out = out.fast_min(row(r).fast_max(f(0.0))) }
                for r in &self.rooms[b.out_rooms.clone()] { out = out.fast_min(room(r).fast_max(f(0.0))) }
                best = best.fast_min(sf(sat, out, f(1e9)));
                shut = shut | sat;
            } else {
                act = act | (open & !found & i(b.act));
                found = found | open;
                best = best.fast_min(n);
            }
        }
        (act, found, best)
    }
}
