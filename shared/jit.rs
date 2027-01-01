//! A rotation as machine code. In a browser most of the time went into walking through the rotation's tables, so a rotation
//! that is used a lot is written as a small WebAssembly function, which the browser compiles. The numbers in it are read from
//! a list beside it, so rotations of the same shape share one function.
//!
//! The function gives exactly what `Guide::walk` in simd.rs gives, to the last bit: `web/check.mjs` holds the two together.
use crate::simd::{Cell, Step, FLOATS, RATE};
use std::cell::RefCell;
use std::collections::HashMap;

/// Numbers, timers, what state the fights are in and what time it is there, the numbers of the rotation, and room for what
/// comes out: what to press, and the soonest anything can be.
pub type Code = extern "C" fn(*const f32, *const i32, *const i32, *const [u32; 4], *mut f32);
pub struct Plan { pub code: Code, pub numbers: Vec<[u32; 4]> }

#[link(wasm_import_module = "host")]
extern "C" {
    /// Compiles a module and puts its function into this module's table: where it is there, or 0 if that did not work.
    fn compile(at: *const u8, len: usize) -> usize;
}
struct Known { batches: u64, code: Option<Code>, tried: bool }
thread_local! {
    static KNOWN: RefCell<HashMap<Vec<u8>, Known>> = RefCell::new(HashMap::new());
    static AFTER: RefCell<u64> = const { RefCell::new(24) };
}
/// For the tests: compiles after this many batches.
pub fn after(n: u64) { AFTER.with_borrow_mut(|a| *a = n); KNOWN.with_borrow_mut(|k| k.clear()) }
/// Shapes that are remembered. A search that changes a rotation's numbers stays with one; far more would only take memory.
const MANY: usize = 400;

/// The function for a rotation about to be used for `batches`, if it is worth having one. `stride`: bytes from one input to the next.
pub fn plan(lines: &[Step], stride: u32, batches: u64) -> Option<Plan> {
    let w = Writer::new(lines, stride);
    if w.numbers.len() > 250 || w.cells.len() > 250 || w.prods.len() > 250 { return None } // they are counted in bytes
    let code = KNOWN.with_borrow_mut(|known| {
        if known.len() > MANY && !known.contains_key(&w.key) { return None }
        let after = AFTER.with_borrow(|a| *a);
        let k = known.entry(w.key.clone()).or_insert(Known { batches: 0, code: None, tried: false });
        k.batches += batches;
        if !k.tried && k.batches >= after {
            k.tried = true;
            let m = w.module(lines);
            let at = unsafe { compile(m.as_ptr(), m.len()) };
            // the host has checked that the function takes and gives what `Code` says; a call checks it again
            if at != 0 { k.code = Some(unsafe { std::mem::transmute::<usize, Code>(at) }) }
        }
        k.code
    })?;
    Some(Plan { code, numbers: w.numbers.into_iter().map(|n| [n; 4]).collect() })
}

/// Goes through a rotation the same way twice: for its shape and numbers, and for the code.
struct Writer { stride: u32, key: Vec<u8>, numbers: Vec<u32>, prods: Vec<(u8, u32)>, cells: Vec<Cell> }
const EPS: f32 = crate::rules::EPS;
/// The first numbers of every list.
const N_EPS: usize = 0; const N_FAR: usize = 1; const N_FULL: usize = 2;
/// What a line leaves behind if it is open: how early it comes, so that the largest is the first line's, then what it presses.
fn mark(k: usize, l: &Step) -> u32 { (255 - k as u32) << 8 | l.act as u32 }
impl Writer {
    fn new(lines: &[Step], stride: u32) -> Writer {
        let mut w = Writer { stride, key: vec![stride as u8], numbers: vec![EPS.to_bits(), 1e9f32.to_bits(), 1024f32.to_bits()], prods: vec![], cells: vec![] };
        for (k, l) in lines.iter().enumerate() {
            w.key.extend([255, l.pool as u8, (l.never != 0) as u8, l.cells.len() as u8, l.exits.len() as u8]);
            let (a, n) = (w.number(mark(k, l)), w.number(l.never as u32));
            w.key.extend([a, n]);
            for c in l.cells.iter().chain(&l.exits) { let c = w.cell(c); w.key.push(c) }
        }
        for c in &w.cells { let (k, x) = match c { Cell::Line { x, .. } => (0, x), Cell::Room { x, .. } => (1, x), Cell::Full { x, .. } => (2, x) }; w.key.extend([k, *x]) }
        for k in 0..w.cells.len() { let c = w.cells[k]; let (b, p) = match c { Cell::Line { x, c, b } => (b, w.prod(x, c)), Cell::Room { b, .. } | Cell::Full { b, .. } => (b, 0) }; let b = w.number(b.to_bits()); w.key.extend([b, p as u8]) }
        for k in 0..w.prods.len() { let (x, c) = w.prods[k]; let n = w.number(c); w.key.extend([x, n, (c == ONE) as u8]) }
        w
    }
    fn number(&mut self, n: u32) -> u8 { self.numbers.iter().position(|x| *x == n).unwrap_or_else(|| { self.numbers.push(n); self.numbers.len() - 1 }) as u8 }
    fn prod(&mut self, x: u8, c: f32) -> usize { let p = (x, c.to_bits()); self.prods.iter().position(|q| *q == p).unwrap_or_else(|| { self.prods.push(p); self.prods.len() - 1 }) }
    fn cell(&mut self, c: &Cell) -> u8 { let k = self.cells.iter().position(|x| x == c).unwrap_or_else(|| { self.cells.push(*c); self.cells.len() - 1 }); k as u8 }

    fn module(&self, lines: &[Step]) -> Vec<u8> {
        let find = |n: u32| self.numbers.iter().position(|x| *x == n).unwrap();
        // parameters 0 to 4, then the numbers in the order they are needed
        const ACT: u32 = 5; const BEST: u32 = 6; const SHUT: u32 = 7; const NEED: u32 = 8; const OPEN: u32 = 9; const OUT: u32 = 10; const FAR: u32 = 11; const STATE: u32 = 12; const NEAR: u32 = 13; const NOW: u32 = 14; const ALSO: u32 = 15;
        let (t0, p0) = (16, 16 + FLOATS as u32);
        let c0 = p0 + self.prods.len() as u32;
        let mut gates: Vec<i32> = vec![]; // each only once
        for l in lines { if l.never != 0 && !gates.contains(&l.never) { gates.push(l.never) } }
        let g0 = c0 + self.cells.len() as u32;
        // lines have much in common, and the larger of two things that are in several is worked out once: what each line asks
        // for as numbers of cells, then such pairs
        let first = self.cells.len();
        let mut asks: Vec<Vec<usize>> = lines.iter().map(|l| {
            let mut v: Vec<usize> = l.cells.iter().map(|c| self.cells.iter().position(|x| x == c).unwrap()).collect();
            v.dedup();
            v
        }).collect();
        let mut pairs: Vec<(usize, usize)> = vec![];
        loop {
            let mut most = (1, 0, 0);
            for v in &asks { for (k, a) in v.iter().enumerate() { for b in &v[k + 1..] {
                let n = asks.iter().filter(|v| v.contains(a) && v.contains(b)).count();
                if n > most.0 { most = (n, *a, *b) }
            } } }
            if most.0 < 2 { break }
            let new = first + pairs.len();
            pairs.push((most.1, most.2));
            for v in &mut asks { if v.contains(&most.1) && v.contains(&most.2) { v.retain(|x| *x != most.1 && *x != most.2); v.insert(0, new) } }
        }
        let mut uses = vec![0; first + pairs.len()];
        for x in asks.iter().flatten().copied().chain(pairs.iter().flat_map(|p| [p.0, p.1])) { uses[x] += 1 }
        for c in lines.iter().flat_map(|l| &l.exits) { uses[self.cells.iter().position(|x| x == c).unwrap()] += 1 }
        let g0 = g0 + pairs.len() as u32;
        let locals = g0 + gates.len() as u32 - 5;
        let mut o = Code_(vec![]);
        let splat = |o: &mut Code_, k: usize| { o.get(3); o.load(16 * k as u32) };
        for part in 0..self.stride / 16 {
            let (mut have_t, mut have_p, mut have) = ([false; FLOATS], vec![false; self.prods.len()], vec![false; uses.len()]);
            let mut have_g = vec![false; gates.len()];
            for l in [SHUT, ACT] { o.zero(); o.set(l) }
            splat(&mut o, N_FAR); o.tee(FAR); o.tee(BEST); o.set(ALSO);
            splat(&mut o, N_EPS); o.set(NEAR);
            o.get(2); o.load(16 * part); o.set(STATE);
            o.get(2); o.load(self.stride + 16 * part); o.set(NOW);
            // a number, or a timer as how long from now
            let mut input = |o: &mut Code_, x: u8| {
                let at = x as u32 * self.stride + 16 * part;
                if x as usize >= FLOATS { o.get(0); o.load(at); return }
                if have_t[x as usize] { o.get(t0 + x as u32); return }
                o.get(1); o.load(at); o.get(NOW); o.simd(0xb1); o.simd(0xfa); o.tee(t0 + x as u32);
                have_t[x as usize] = true;
            };
            let mut pooled = false;
            // leaves a cell or the larger of a pair on the stack
            let mut ask = |o: &mut Code_, k: usize| {
                let mut todo = vec![(k, false)];
                while let Some((k, ready)) = todo.pop() {
                    if have[k] { o.get(c0 + k as u32); continue }
                    if k >= first {
                        if !ready { let (a, b) = pairs[k - first]; todo.extend([(k, true), (b, false), (a, false)]); continue }
                        o.simd(0xeb);
                    } else { match self.cells[k] {
                        Cell::Line { x, c, b } => {
                            let c = c.to_bits();
                            let p = self.prods.iter().position(|q| *q == (x, c)).unwrap();
                            if have_p[p] { o.get(p0 + p as u32) } else { input(o, x); if c != ONE { splat(o, find(c)); o.simd(0xe6) } o.tee(p0 + p as u32); have_p[p] = true }
                            splat(o, find(b.to_bits())); o.simd(0xe4);
                        }
                        Cell::Room { x, b } => { splat(o, find(b.to_bits())); input(o, x); o.simd(0xe5); input(o, RATE); o.simd(0xe6) }
                        Cell::Full { x, b } => { input(o, x); splat(o, find(b.to_bits())); o.simd(0xe5); splat(o, N_FULL); o.simd(0xe6) }
                    } }
                    if uses[k] > 1 { o.tee(c0 + k as u32); have[k] = true }
                }
            };
            for (k, l) in lines.iter().enumerate() {
                let mut n = 0;
                for x in &asks[k] { ask(&mut o, *x); n += 1; if n > 1 { o.simd(0xeb) } }
                if n == 0 { o.zero() }
                // what its state shuts, or a line above that holds everything back, is no number at all: neither near nor nearest
                if l.never != 0 {
                    let g = gates.iter().position(|g| *g == l.never).unwrap();
                    if have_g[g] { o.get(g0 + g as u32) } else {
                        o.get(STATE); splat(&mut o, find(l.never as u32)); o.simd(0x4e); o.zero(); o.simd(0x3b);
                        if lines.iter().filter(|x| x.never == l.never).count() > 1 { o.tee(g0 + g as u32); have_g[g] = true }
                    }
                    o.simd(0x50);
                }
                if pooled { o.get(SHUT); o.simd(0x50) }
                o.tee(NEED); o.get(NEAR); o.simd(0x45);
                let b = if k & 1 == 0 { BEST } else { ALSO }; // two of them, as each step waits for the one before
                if l.pool {
                    o.get(ACT); o.zero(); o.simd(0x37); o.simd(0x4e); o.set(OPEN);
                    o.get(FAR); o.set(OUT);
                    for c in &l.exits { o.get(OUT); ask(&mut o, self.cells.iter().position(|x| x == c).unwrap()); o.zero(); o.simd(0xeb); o.simd(0xea); o.set(OUT) }
                    o.get(b); o.get(OUT); o.get(FAR); o.get(OPEN); o.simd(0x52); o.simd(0xea); o.set(b);
                    o.get(SHUT); o.get(OPEN); o.simd(0x50); o.set(SHUT);
                    pooled = true;
                } else {
                    splat(&mut o, find(mark(k, l))); o.simd(0x4e); o.get(ACT); o.simd(0xb8); o.set(ACT);
                    o.get(b); o.get(NEED); o.simd(0xea); o.set(b);
                }
            }
            o.get(BEST); o.get(ALSO); o.simd(0xea); o.set(BEST);
            for (k, l) in [ACT, BEST].into_iter().enumerate() { o.get(4); o.get(l); o.simd(0x0b); o.mem(4, k as u32 * self.stride + 16 * part) }
        }
        o.op(0x0b);
        let mut body = Code_(vec![1]); body.num(locals); body.op(0x7b); body.0.extend(&o.0);
        let mut code = Code_(vec![1]); code.num(body.0.len() as u32); code.0.extend(&body.0);
        let mut m = Code_(b"\0asm\x01\0\0\0".to_vec());
        m.section(1, &[1, 0x60, 5, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0]); // one type: five integers, nothing back
        m.section(2, &[1, 1, b'e', 1, b'm', 2, 0, 0]); // the memory of the module that asked
        m.section(3, &[1, 0]);
        m.section(7, &[1, 1, b'f', 0, 0]);
        m.section(10, &code.0);
        m.0
    }
}
const ONE: u32 = 1f32.to_bits();
/// Bytes of a WebAssembly module.
struct Code_(Vec<u8>);
impl Code_ {
    fn op(&mut self, b: u8) { self.0.push(b) }
    fn num(&mut self, mut n: u32) { loop { let b = (n & 127) as u8; n >>= 7; if n == 0 { self.0.push(b); break } self.0.push(b | 128) } }
    fn simd(&mut self, n: u32) { self.op(0xfd); self.num(n) }
    fn mem(&mut self, align: u32, at: u32) { self.num(align); self.num(at) }
    fn get(&mut self, l: u32) { self.op(0x20); self.num(l) }
    fn set(&mut self, l: u32) { self.op(0x21); self.num(l) }
    fn tee(&mut self, l: u32) { self.op(0x22); self.num(l) }
    fn load(&mut self, at: u32) { self.simd(0x00); self.mem(4, at) }
    fn zero(&mut self) { self.simd(0x0c); self.0.extend([0; 16]) }
    fn section(&mut self, id: u8, b: &[u8]) { self.op(id); self.num(b.len() as u32); self.0.extend(b) }
}
