//! What the page can ask the program about a class, besides what `api` answers everywhere: game data.
use crate::{api, update};
use serde_json::Value;

/// The answer to a request, or None if there is no such thing. `get`: nothing was sent along.
pub fn answer(get: bool, path: &str, body: &str) -> Option<Result<Value, String>> {
    Some(match (get, path) {
        (true, "data") => Ok(update::status()),
        (_, "data/check") => update::check_now(),
        (_, "data/auto") => update::auto(body),
        (_, "data/reset") => update::reset(),
        (_, "data/verify") => update::compare_with_wowsims(body),
        (_, p) => return api::call(p, body),
    })
}
