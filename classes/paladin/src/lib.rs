//! The Retribution paladin: its character sheet, fight engines, rotation words and presets. Everything else is in `shared`.
#[path = "../../../shared/mod.rs"] mod shared;
pub use shared::*;

pub mod apl;
pub mod class;
pub mod engine;
pub mod lanes;
pub mod presets;
pub mod stats;
#[cfg(test)]
mod tests;
