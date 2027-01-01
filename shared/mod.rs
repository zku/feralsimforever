//! What every class uses: the rotation language, searches, the game data and its updates, and the answers to
//! the page. These files are compiled once for each class, as part of its crate, against the class's own `class`, `apl`,
//! `stats`, `engine`, `lanes` and `presets`. So the compiler sees one class at a time, and no fight ever asks which one it is.
pub mod api;
pub mod data;
pub mod must;
pub mod rules;
pub mod search;
pub mod simd;
pub mod simple;
pub mod work;

// and one that only a browser needs
#[cfg(target_family = "wasm")] pub mod jit;
// the parts that need a computer around them; a browser has none
#[cfg(not(target_family = "wasm"))] pub mod answer;
#[cfg(not(target_family = "wasm"))] pub mod cli;
#[cfg(not(target_family = "wasm"))] pub mod convert;
#[cfg(not(target_family = "wasm"))] pub mod golit;
#[cfg(not(target_family = "wasm"))] pub mod net;
#[cfg(not(target_family = "wasm"))] pub mod update;
