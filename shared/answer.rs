//! What the page can ask the program about a class, besides what `api` answers everywhere: game data and real logs.
use crate::{api, logs, update};
use serde_json::Value;

/// The answer to a request, or None if there is no such thing. `get`: nothing was sent along.
pub fn answer(get: bool, path: &str, body: &str) -> Option<Result<Value, String>> {
    Some(match (get, path) {
        (true, "data") => Ok(update::status()),
        (true, "logs") => Ok(logs::status()),
        (true, "logs/data") => Ok(logs::data()),
        (_, "data/check") => update::check_now(),
        (_, "data/auto") => update::auto(body),
        (_, "data/reset") => update::reset(),
        (_, "data/verify") => update::compare_with_wowsims(body),
        (_, "logs/key") => logs::set_key(body),
        (_, "logs/get") => logs::start(body),
        (_, "logs/stop") => Ok(logs::stop()),
        (_, "logs/sim") => logs::simulate(body),
        (_, p) => return api::call(p, body),
    })
}
