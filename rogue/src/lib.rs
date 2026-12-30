//! The rogue. Its stats, fight engine, rotation vocabulary and presets are in this folder; search, data, updates and the
//! answers to the page are the cat's files, compiled a second time against them.
#[path = "../../src/api.rs"] pub mod api;
pub mod apl;
pub mod class;
#[path = "../../src/cli.rs"] pub mod cli;
#[path = "../../src/convert.rs"] pub mod convert;
#[path = "../../src/data.rs"] pub mod data;
pub mod engine;
#[path = "../../src/golit.rs"] pub mod golit;
pub mod lanes;
#[path = "../../src/logs.rs"] pub mod logs;
#[path = "../../src/must.rs"] pub mod must;
#[path = "../../src/net.rs"] pub mod net;
pub mod presets;
#[path = "../../src/rules.rs"] pub mod rules;
#[path = "../../src/search.rs"] pub mod search;
pub mod stats;
#[path = "../../src/update.rs"] pub mod update;
#[path = "../../src/work.rs"] pub mod work;
#[cfg(test)]
mod tests;
