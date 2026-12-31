//! The classes this program knows. A new one is a crate in `classes` and a line here, in `web` and on the page.
use serde_json::Value;

/// What the program needs of a class.
pub struct Class {
    /// Its name in commands and addresses.
    pub name: &'static str,
    /// Loads newer game data than the built-in one, if some was fetched.
    pub load: fn(),
    /// Gets ready to serve the page, and looks for new game data from time to time.
    pub open: fn(),
    /// Runs a command. False: there is no such command.
    pub run: fn(&[String]) -> bool,
    /// Texts that the page loads as they are.
    pub file: fn(&str) -> Option<&'static str>,
    pub answer: fn(bool, &str, &str) -> Option<Result<Value, String>>,
}
macro_rules! class { ($c:ident) => { Class { name: stringify!($c), load: $c::update::load, open: || { $c::data::db(); $c::update::watch() }, run: $c::cli::run, file: $c::api::file, answer: $c::answer::answer } } }

/// The first is meant when no class is named.
pub static CLASSES: [Class; 3] = [class!(druid), class!(rogue), class!(paladin)];

/// The class that a path like `rogue/sim` names, and the rest of the path.
pub fn of(path: &str) -> (&'static Class, &str) {
    CLASSES.iter().find_map(|c| Some((c, path.strip_prefix(c.name)?.strip_prefix('/')?))).unwrap_or((&CLASSES[0], path))
}
