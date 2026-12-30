//! The simulator as a WebAssembly module, called by site/worker.js. Texts and numbers go in and out through this module's
//! memory: `room` makes space for input, `out_at` and `out_len` say where the last result lies.
//! Built twice: for the cat, and with the feature `rogue` for the rogue.
#![allow(dead_code)] // the program uses more of the shared files than this does
#[path = "../../src/api.rs"] mod api;
#[cfg_attr(feature = "rogue", path = "../../rogue/src/apl.rs")]
#[cfg_attr(not(feature = "rogue"), path = "../../src/apl.rs")] mod apl;
#[cfg_attr(feature = "rogue", path = "../../rogue/src/class.rs")]
#[cfg_attr(not(feature = "rogue"), path = "../../src/class.rs")] mod class;
#[path = "../../src/data.rs"] mod data;
#[cfg_attr(feature = "rogue", path = "../../rogue/src/engine.rs")]
#[cfg_attr(not(feature = "rogue"), path = "../../src/engine.rs")] mod engine;
#[cfg_attr(feature = "rogue", path = "../../rogue/src/lanes.rs")]
#[cfg_attr(not(feature = "rogue"), path = "../../src/lanes.rs")] mod lanes;
#[path = "../../src/must.rs"] mod must;
#[cfg_attr(feature = "rogue", path = "../../rogue/src/presets.rs")]
#[cfg_attr(not(feature = "rogue"), path = "../../src/presets.rs")] mod presets;
#[path = "../../src/rules.rs"] mod rules;
#[path = "../../src/search.rs"] mod search;
#[cfg_attr(feature = "rogue", path = "../../rogue/src/stats.rs")]
#[cfg_attr(not(feature = "rogue"), path = "../../src/stats.rs")] mod stats;
#[path = "../../src/work.rs"] mod work;

use std::cell::RefCell;
use work::{Mode, MODE};

thread_local! {
    static IN: RefCell<Vec<Vec<u64>>> = const { RefCell::new(vec![]) };
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(vec![]) };
}
/// Space for `n` bytes of input. The next call takes everything that was put into such spaces, in order.
#[no_mangle] pub extern "C" fn room(n: usize) -> *mut u64 { IN.with_borrow_mut(|v| { v.push(vec![0; n.div_ceil(8)]); v.last_mut().unwrap().as_mut_ptr() }) }
#[no_mangle] pub extern "C" fn out_at() -> *const u8 { OUT.with_borrow(|o| o.as_ptr()) }
#[no_mangle] pub extern "C" fn out_len() -> usize { OUT.with_borrow(|o| o.len()) }

fn text(v: &[u64], n: usize) -> String { String::from_utf8_lossy(&bytemuck::cast_slice::<u64, u8>(v)[..n]).into_owned() }
fn numbers(v: &[f64]) -> Vec<u8> { bytemuck::cast_slice(v).to_vec() }
/// 0: the result is an answer, 1: it is the text of an error.
fn finish(r: Result<Vec<u8>, String>) -> u32 { let (o, c) = match r { Ok(v) => (v, 0), Err(e) => (e.into_bytes(), 1) }; OUT.with_borrow_mut(|x| *x = o); c }
fn ask(path: &str, body: &str) -> Result<Vec<u8>, String> {
    if let Some(f) = api::file(path) { return Ok(f.as_bytes().to_vec()) }
    api::call(path, body).unwrap_or_else(|| Err("not found".into())).map(|v| v.to_string().into_bytes())
}
/// One request, answered by this copy alone. Input: path, body.
#[no_mangle] pub extern "C" fn call(path: usize, body: usize) -> u32 { let v = IN.take(); finish(ask(&text(&v[0], path), &text(&v[1], body))) }
/// This copy's share of a request, `me` of `of`. The result is numbers for `merge`.
#[no_mangle] pub extern "C" fn share(path: usize, body: usize, me: u32, of: u32) -> u32 {
    let v = IN.take();
    MODE.set(Mode::Share { me: me as u64, of: of as u64, out: vec![] });
    let r = ask(&text(&v[0], path), &text(&v[1], body));
    let Mode::Share { out, .. } = MODE.replace(Mode::Alone) else { unreachable!() };
    finish(r.map(|_| numbers(&out)))
}
/// Puts the shares together. Input: path, body, then every share in order.
#[no_mangle] pub extern "C" fn merge(path: usize, body: usize) -> u32 {
    let mut v = IN.take().into_iter();
    let (p, b) = (text(&v.next().unwrap(), path), text(&v.next().unwrap(), body));
    MODE.set(Mode::Merge(v.map(|x| (bytemuck::cast_slice::<u64, f64>(&x).to_vec(), 0)).collect()));
    let r = ask(&p, &b);
    MODE.set(Mode::Alone);
    finish(r)
}
/// A piece of a search that another copy leads. Input: what it `post`ed.
#[no_mangle] pub extern "C" fn piece(len: usize) -> u32 { let v = IN.take(); finish(search::piece(&text(&v[0], len)).map(|o| numbers(&o))) }
/// The answer to a piece, for the copy that leads the search. Input: the numbers.
#[no_mangle] pub extern "C" fn answer(id: u32) { let v = IN.take(); work::answer(id, bytemuck::cast_slice::<u64, f64>(&v[0]).to_vec()); api::step() }
/// When a panic stops the module, its reason is left as the result.
#[no_mangle] pub extern "C" fn start() { std::panic::set_hook(Box::new(|p| { finish(Err(p.to_string())); })) }
