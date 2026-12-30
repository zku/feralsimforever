//! Work that is spread over the cores, and the clock. The program uses threads. In a browser every core has a copy of this
//! module without shared memory, so there the same functions send work around as messages (web/README.md).
use std::future::Future;

/// Values that can travel between copies as plain numbers. `Default` stands in for what another copy computes.
#[cfg_attr(not(target_family = "wasm"), allow(dead_code))]
pub trait Part: Default + Send {
    fn put(&self, o: &mut Vec<f64>);
    fn get(i: &mut std::slice::Iter<f64>) -> Self;
}
impl Part for f64 { fn put(&self, o: &mut Vec<f64>) { o.push(*self) } fn get(i: &mut std::slice::Iter<f64>) -> f64 { *i.next().unwrap_or(&f64::NAN) } }
impl Part for Option<f64> { fn put(&self, o: &mut Vec<f64>) { o.push(self.unwrap_or(f64::NAN)) } fn get(i: &mut std::slice::Iter<f64>) -> Self { Some(f64::get(i)).filter(|x| !x.is_nan()) } }
impl Part for Vec<f32> {
    fn put(&self, o: &mut Vec<f64>) { o.push(self.len() as f64); o.extend(self.iter().map(|x| *x as f64)) }
    fn get(i: &mut std::slice::Iter<f64>) -> Self { let n = f64::get(i) as usize; i.by_ref().take(n).map(|x| *x as f32).collect() }
}
impl<const N: usize> Part for [f64; N] where [f64; N]: Default { fn put(&self, o: &mut Vec<f64>) { o.extend(self) } fn get(i: &mut std::slice::Iter<f64>) -> Self { let mut a = Self::default(); for x in &mut a { *x = f64::get(i) } a } }
impl<A: Part, B: Part> Part for (A, B) { fn put(&self, o: &mut Vec<f64>) { self.0.put(o); self.1.put(o) } fn get(i: &mut std::slice::Iter<f64>) -> Self { let a = A::get(i); (a, B::get(i)) } }
impl<A: Part, B: Part, C: Part> Part for (A, B, C) { fn put(&self, o: &mut Vec<f64>) { self.0.put(o); self.1.put(o); self.2.put(o) } fn get(i: &mut std::slice::Iter<f64>) -> Self { let a = A::get(i); let b = B::get(i); (a, b, C::get(i)) } }

/// Finishes work that never has to wait: everything but a search in a browser.
pub fn now<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) { std::task::Poll::Ready(x) => x, _ => unreachable!("this work waits for others") }
}

#[cfg(not(target_family = "wasm"))]
mod here {
    use super::Part;
    use rayon::prelude::*;
    pub use std::time::Instant;
    /// `f(0)`, `f(1)`, ... `f(n - 1)`, over all cores.
    pub fn each<T: Part>(n: u64, f: impl Fn(u64) -> T + Sync + Send) -> Vec<T> { (0..n).into_par_iter().map(f).collect() }
    pub fn sort<T: Send>(v: &mut [T], f: impl Fn(&T, &T) -> std::cmp::Ordering + Sync) { v.par_sort_unstable_by(f) }
    pub fn cores() -> usize { rayon::current_num_threads() }
}

#[cfg(target_family = "wasm")]
mod here {
    use super::Part;
    use std::cell::RefCell;
    use std::collections::HashMap;
    #[link(wasm_import_module = "host")]
    extern "C" {
        /// milliseconds
        fn clock() -> f64;
        /// hands out a piece of work of a search; the answer comes through `answer`
        fn post(at: *const u8, len: usize, id: u32);
    }
    #[derive(Clone, Copy)]
    pub struct Instant(f64);
    impl Instant {
        pub fn now() -> Instant { Instant(unsafe { clock() }) }
        pub fn elapsed(&self) -> std::time::Duration { std::time::Duration::from_secs_f64((unsafe { clock() } - self.0).max(0.0) / 1e3) }
    }
    /// How the current request is worked on: by this copy alone, one share of `of`, or putting the shares together.
    pub enum Mode { Alone, Share { me: u64, of: u64, out: Vec<f64> }, Merge(Vec<(Vec<f64>, usize)>) }
    thread_local! {
        pub static MODE: RefCell<Mode> = const { RefCell::new(Mode::Alone) };
        static ANSWERS: RefCell<HashMap<u32, Vec<f64>>> = RefCell::new(HashMap::new());
        static NEXT: RefCell<u32> = const { RefCell::new(1) };
    }
    /// A request runs three times over: every copy runs all of it but computes only its share of each `each`, then one
    /// copy runs it again with all shares at hand. So no `each` may depend on the result of another.
    pub fn each<T: Part>(n: u64, f: impl Fn(u64) -> T + Sync + Send) -> Vec<T> {
        let (me, of, merge) = MODE.with_borrow(|m| match m { Mode::Alone => (0, 1, false), Mode::Share { me, of, .. } => (*me, *of, false), Mode::Merge(p) => (0, p.len() as u64, true) });
        if merge {
            return MODE.with_borrow_mut(|m| { let Mode::Merge(p) = m else { unreachable!() }; (0..n).map(|i| { let (v, at) = &mut p[(i % of) as usize]; let mut it = v[(*at).min(v.len())..].iter(); let x = T::get(&mut it); *at = v.len() - it.len(); x }).collect() })
        }
        (0..n).map(|i| if i % of == me { let x = f(i); MODE.with_borrow_mut(|m| if let Mode::Share { out, .. } = m { x.put(out) }); x } else { T::default() }).collect()
    }
    pub fn sort<T: Send>(v: &mut [T], f: impl Fn(&T, &T) -> std::cmp::Ordering + Sync) { v.sort_unstable_by(f) }
    pub fn cores() -> usize { 1 }

    /// Sends a piece of a search to whichever copy is free and waits for the numbers it answers with.
    pub fn send(what: &str) -> Reply { let id = NEXT.with_borrow_mut(|n| { *n += 1; *n }); unsafe { post(what.as_ptr(), what.len(), id) } Reply(id) }
    pub fn answer(id: u32, v: Vec<f64>) { ANSWERS.with_borrow_mut(|a| { a.insert(id, v); }) }
    pub fn forget() { ANSWERS.with_borrow_mut(|a| a.clear()) }
    pub struct Reply(u32);
    impl std::future::Future for Reply {
        type Output = Vec<f64>;
        // whoever delivers an answer looks at all waiting searches again, so no waker is needed
        fn poll(self: std::pin::Pin<&mut Self>, _: &mut std::task::Context) -> std::task::Poll<Vec<f64>> { ANSWERS.with_borrow_mut(|a| a.remove(&self.0)).map_or(std::task::Poll::Pending, std::task::Poll::Ready) }
    }
}
pub use here::*;
