//! Real parses from Warcraft Logs, through its official API with the user's own key.
//!
//! The rankings of a boss list every ranked character with gear and talents. They are fetched page by page, kept on this
//! computer, and compared with the simulator: each parse is simulated with its own gear, talents and fight length.
use crate::data::db;
use crate::engine::Ready;
use crate::search::{fits, legal, show, trees, talent_problem};
use crate::net::{self, dir, now};
use crate::stats::*;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

fn save(name: &str, s: &str) -> Result<(), String> { net::save(&dir().join(name), s) }
fn curl(l: &[(&str, &str)]) -> Result<(u32, String), String> { net::curl(l).map(|a| (a.code, a.text())).map_err(|e| format!("Warcraft Logs could not be reached: {e}")) }

// ------------------------------------------------------------------------------------------------- the API
#[derive(Serialize, Deserialize, Clone)]
struct Key { id: String, secret: String }
fn key() -> Option<Key> { serde_json::from_str(&std::fs::read_to_string(dir().join("warcraftlogs-key.json")).ok()?).ok() }
fn site() -> String { std::env::var("FERALSIM_WCL").unwrap_or("https://forever.warcraftlogs.com".into()) }
fn www() -> String { std::env::var("FERALSIM_WCL_WWW").or_else(|_| std::env::var("FERALSIM_WCL")).unwrap_or("https://www.warcraftlogs.com".into()) }

struct Api { token: String, base: String, note: String, left: Option<f64>, resets: f64, /// what the last request took from the hourly limit
    cost: f64 }
impl Api {
    fn login(k: &Key) -> Result<Api, String> {
        let (code, b) = curl(&[("url", &format!("{}/oauth/token", www())), ("user", &format!("{}:{}", k.id, k.secret)), ("data", "grant_type=client_credentials")])?;
        let v: Value = serde_json::from_str(&b).unwrap_or(Value::Null);
        match v["access_token"].as_str() {
            Some(t) => Ok(Api { token: t.into(), base: site(), note: String::new(), left: None, resets: 0.0, cost: 0.0 }),
            None if code == 401 || code == 400 => Err("Warcraft Logs does not accept this client ID and secret".into()),
            None => Err(format!("Warcraft Logs answered {code} to the login")),
        }
    }
    fn ask(&mut self, query: &str, vars: Value) -> Result<Value, String> {
        let q = format!("{} rateLimitData {{ pointsSpentThisHour limitPerHour pointsResetIn databasePointsSpentThisHour databaseLimitPerHour }} }}", query.trim_end().strip_suffix('}').unwrap_or(query));
        let body = json!({"query": q, "variables": vars}).to_string();
        let (code, b) = curl(&[("url", &format!("{}/api/v2/client", self.base)), ("header", &format!("Authorization: Bearer {}", self.token)), ("header", "Content-Type: application/json"), ("header", "Accept: application/json"), ("data-binary", &body)])?;
        let v: Value = serde_json::from_str(&b).map_err(|_| format!("Warcraft Logs answered {code} without data"))?;
        if code == 429 { return Err("the hourly limit of your Warcraft Logs key is used up".into()) }
        if let Some(e) = v["error"].as_str() {
            // the Forever address wants a one-time consent; the general one has the same rankings
            if e.contains("opted into") && self.base != www() {
                self.note = "Your key is not yet opted in to the Forever API, so the general address was used.".into();
                self.base = www();
                return self.ask(query, vars);
            }
            return Err(format!("Warcraft Logs: {e}"));
        }
        let r = &v["data"]["rateLimitData"];
        let left = |lim: &str, used: &str| Some(r[lim].as_f64()? - r[used].as_f64()?);
        let before = self.left;
        self.left = match (left("databaseLimitPerHour", "databasePointsSpentThisHour"), left("limitPerHour", "pointsSpentThisHour")) { (Some(a), Some(b)) => Some(a.min(b)), (a, b) => a.or(b) };
        if let (Some(a), Some(b)) = (before, self.left) { self.cost = (a - b).max(0.0) }
        self.resets = r["pointsResetIn"].as_f64().unwrap_or(0.0);
        if let Some(e) = v["errors"][0]["message"].as_str() { if v["data"].is_null() || v["data"]["worldData"].is_null() && v["data"]["reportData"].is_null() { return Err(format!("Warcraft Logs: {e}")) } }
        Ok(v["data"].clone())
    }
}

// ------------------------------------------------------------------------------------------------- parses
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Parse {
    pub boss: u32, pub page: u32, pub rank: u32, pub dps: f64, /// seconds
    pub len: f64, pub time: u64, pub code: String, pub fight: u32,
    /// in the simulator's slots; empty when the log has none
    pub gear: Vec<Gear>, pub ilvl: f64, /// worn items the simulator does not know
    pub odd: u32, pub talents: String,
    // only to find the player again in the report when the ranking came without gear or talents
    pub who: String,
}
#[derive(Serialize, Deserialize, Clone, Default)]
struct Boss { id: u32, name: String, zone: String }
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct Store { bosses: Vec<Boss>, parses: Vec<Parse>, /// (boss, page, when, more pages follow)
    pages: Vec<(u32, u32, u64, bool)> }
fn load() -> Store { std::fs::read_to_string(dir().join(crate::class::LOG_FILE)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }

fn int(v: &Value) -> u32 { v.as_u64().or_else(|| v.as_f64().map(|x| x.max(0.0) as u64)).or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0) as u32 }
/// Places the logged items by what they are: the order of slots in a log does not matter then.
pub fn read_gear(v: &Value) -> (Vec<Gear>, f64, u32) {
    let d = db();
    let mut g = vec![Gear::default(); NSLOT];
    let (mut sum, mut n, mut odd) = (0.0, 0, 0);
    let list = v.as_array().map_or(&[][..], |a| a);
    for (k, x) in list.iter().enumerate() {
        let id = int(&x["id"]);
        // a full list has the shirt and the tabard at these places
        if id == 0 || list.len() >= 18 && (k == 3 || k == 18) { continue }
        let il = x["itemLevel"].as_f64().or_else(|| x["itemLevel"].as_str().and_then(|s| s.parse().ok())).unwrap_or(0.0);
        if il > 5.0 { sum += il; n += 1 }
        let Some(i) = d.item(id) else { if il > 5.0 { odd += 1 } continue };
        let ench = int(&x["permanentEnchant"]);
        if let Some(k) = (0..NSLOT).find(|&k| g[k].id == 0 && fits(i, k)) { g[k] = Gear { id, ench, sfx: 0 } } else { odd += 1 }
    }
    if n == 0 { return (vec![], 0.0, 0) }
    (g, sum / n as f64, odd)
}
/// Talents as `{id, rank}` lists. Warcraft Logs numbers them by trait entry, a fixed distance from the trait definitions
/// the simulator's data has; some later talents sit at another distance, and a few on their own.
/// Shifting Power; Flawless Execution, Lightning Reflexes, Relentless Strikes, Dual Wield Specialization; Divine Strength, Turn Evil.
const MOVED: [(u32, u32); 7] = [(141188, 145859), (133482, 138268), (140697, 145370), (141295, 145964), (141297, 145965), (141292, 145961), (141291, 145960)];
pub fn read_talents(v: &Value) -> Option<String> {
    let mut b = [[0u8; 20]; 3];
    let mut any = false;
    for x in v.as_array()? {
        let rank = [&x["rank"], &x["points"]].iter().map(|r| int(r)).find(|r| *r > 0).unwrap_or(0);
        let ids: Vec<u32> = ["id", "talentID", "spellID", "guid"].iter().map(|k| int(&x[*k])).filter(|i| *i > 0).collect();
        let hit = ids.iter().find_map(|&i| trees().iter().enumerate().find_map(|(t, tr)| tr.t.iter().position(|y| (y.def == i + 4801 || y.def == i + 4754 || y.def == i || y.spell == i || MOVED.contains(&(i, y.def))) && rank <= y.m).map(|k| (t, k))));
        if let Some((t, k)) = hit { if rank > 0 { b[t][k] = rank as u8; any = true } }
    }
    if any && legal(&b) { Some(show(&b)) } else { None }
}
fn read_ranking(boss: u32, page: u32, v: &Value) -> (Vec<Parse>, bool) {
    let r = &v["rankings"];
    let list = r.as_array().map(|a| a.iter().enumerate().filter_map(|(k, x)| {
        let ci = &x["combatantInfo"];
        let pick = |n: &str| if x[n].is_array() { x[n].clone() } else { ci[n].clone() };
        let (gear, ilvl, odd) = read_gear(&pick("gear"));
        let talents = ["talentTree", "talents", "talentsTree"].iter().find_map(|n| read_talents(&pick(n))).unwrap_or_default();
        // the name is only needed to look up what is missing
        let who = if gear.is_empty() || talents.is_empty() { x["name"].as_str().unwrap_or("").into() } else { String::new() };
        let len = x["duration"].as_f64()? / 1000.0;
        Some(Parse { boss, page, rank: (page - 1) * 100 + k as u32 + 1, dps: x["amount"].as_f64()?, len, time: x["startTime"].as_u64().unwrap_or(0) / 1000, code: x["report"]["code"].as_str().unwrap_or("").into(), fight: int(&x["report"]["fightID"]), gear, ilvl, odd, talents, who })
    }).collect()).unwrap_or_default();
    (list, v["hasMorePages"].as_bool().unwrap_or(false))
}

// ------------------------------------------------------------------------------------------------- fetching
#[derive(Clone, Default, Serialize)]
pub struct Status { running: bool, phase: String, done: u32, total: u32, error: String, note: String, added: usize }
static STATUS: Mutex<Option<Status>> = Mutex::new(None);
static STOP: AtomicBool = AtomicBool::new(false);
fn set(f: impl FnOnce(&mut Status)) { f(STATUS.lock().unwrap().get_or_insert_with(Status::default)) }

fn bosses(a: &mut Api) -> Result<Vec<Boss>, String> {
    let d = a.ask("query { worldData { expansion(id: 3001) { zones { id name encounters { id name } } } } }", json!({}))?;
    let mut z: Vec<&Value> = d["worldData"]["expansion"]["zones"].as_array().into_iter().flatten().collect();
    z.sort_by_key(|z| int(&z["id"]));
    let mut seen: Vec<String> = vec![];
    let mut o = vec![];
    for z in z {
        let n = z["name"].as_str().unwrap_or("").to_string();
        // the raids; each has a second, later-numbered zone for another ruleset, and there are "Complete Raid" zones
        if !["Onyxia", "Hyjal", "Barrow"].iter().any(|r| n.contains(r)) || n.contains("omplete") || seen.contains(&n) { continue }
        for e in z["encounters"].as_array().into_iter().flatten() { o.push(Boss { id: int(&e["id"]), name: e["name"].as_str().unwrap_or("").into(), zone: n.clone() }) }
        seen.push(n);
    }
    if o.is_empty() { Err("Warcraft Logs lists no Forever raids for this key".into()) } else { Ok(o) }
}
/// Gear and talents of one parse from its report, for rankings that came without them.
fn complete(a: &mut Api, p: &mut Parse) -> Result<(), String> {
    let d = a.ask("query($c: String!, $f: [Int]!) { reportData { report(code: $c) { masterData { actors(type: \"Player\") { id name } } events(dataType: CombatantInfo, fightIDs: $f, limit: 1000) { data } } } }", json!({"c": p.code, "f": [p.fight]}))?;
    let r = &d["reportData"]["report"];
    let Some(id) = r["masterData"]["actors"].as_array().into_iter().flatten().find(|x| x["name"].as_str() == Some(&p.who)).map(|x| int(&x["id"])) else { return Ok(()) };
    if let Some(e) = r["events"]["data"].as_array().into_iter().flatten().find(|e| int(&e["sourceID"]) == id) {
        if p.gear.is_empty() { let (g, il, odd) = read_gear(&e["gear"]); p.gear = g; p.ilvl = il; p.odd = odd }
        if p.talents.is_empty() { p.talents = ["talentTree", "talents"].iter().find_map(|n| read_talents(&e[*n])).unwrap_or_default() }
    }
    Ok(())
}
fn fetch(pages: u32, only: Option<u32>, mine: &[u32]) -> Result<(), String> {
    let k = key().ok_or("no key yet")?;
    let mut a = Api::login(&k)?;
    let mut s = load();
    set(|x| x.phase = "looking up the raids".into());
    s.bosses = bosses(&mut a)?;
    let began = now();
    let fresh = began.saturating_sub(12 * 3600);
    let ids: Vec<(u32, String)> = s.bosses.iter().filter(|b| only.map_or(true, |o| o == b.id)).map(|b| (b.id, b.name.clone())).collect();
    set(|x| x.total = ids.len() as u32 * pages);
    let low = |a: &Api| a.left.map_or(false, |l| l < a.cost.max(3.0));
    let pause = |a: &Api| format!("Stopped early: the hourly limit of your key is nearly used up. It resets in {:.0} minutes; what is here is kept, press the button again then.", (a.resets / 60.0).ceil());
    // page by page over all bosses, so that whatever the limit allows is spread evenly
    'all: for p in 1..=pages {
        for (id, name) in &ids {
            if STOP.load(Relaxed) { break 'all }
            set(|x| { x.done += 1; x.phase = format!("{name}, parses {} to {}", p * 100 - 99, p * 100) });
            let have = |q: u32| s.pages.iter().find(|x| x.0 == *id && x.1 == q);
            if have(p).map_or(false, |x| x.2 > fresh) || p > 1 && have(p - 1).map_or(true, |x| !x.3) { continue }
            if low(&a) { set(|x| x.note = pause(&a)); break 'all }
            let d = a.ask("query($e: Int!, $p: Int, $k: String, $s: String) { worldData { encounter(id: $e) { characterRankings(className: $k, specName: $s, metric: dps, page: $p, includeCombatantInfo: true) } } }", json!({"e": id, "p": p, "k": crate::class::LOGS.0, "s": crate::class::LOGS.1}))?;
            let r = &d["worldData"]["encounter"]["characterRankings"];
            if let Some(e) = r["error"].as_str() { set(|x| x.note = format!("{name}: {e}")); continue }
            if !r["rankings"].is_array() { continue }
            // one raw answer is kept: if Warcraft Logs changes its format, this file shows how
            if p == 1 && *id == ids[0].0 { let mut t = r.clone(); if let Some(l) = t["rankings"].as_array_mut() { l.truncate(2); for x in l { x["name"] = json!("removed"); x["guild"] = Value::Null } } let _ = save("sample.json", &serde_json::to_string_pretty(&t).unwrap_or_default()); }
            let (v, more) = read_ranking(*id, p, r);
            // a parse that moved to another page since then is not counted twice
            s.parses.retain(|x| x.boss != *id || x.page != p && !v.iter().any(|y| y.code == x.code && y.fight == x.fight && y.dps == x.dps));
            s.pages.retain(|x| x.0 != *id || x.1 != p);
            s.pages.push((*id, p, now(), more));
            set(|x| x.added += v.len());
            s.parses.extend(v);
            save(crate::class::LOG_FILE, &serde_json::to_string(&s).unwrap())?;
        }
    }
    if s.pages.iter().all(|p| p.2 < began) && !s.parses.iter().any(|p| !p.who.is_empty()) { set(|x| if x.note.is_empty() { x.note = "Nothing new to get: what is here is less than 12 hours old.".into() }) }
    let mut miss: Vec<usize> = s.parses.iter().enumerate().filter(|(_, p)| (p.gear.is_empty() || p.talents.is_empty()) && !p.code.is_empty() && !p.who.is_empty() && ids.iter().any(|b| b.0 == p.boss)).map(|x| x.0).collect();
    // one request each: those with gear like the user's first, then the best
    let like = |p: &Parse| p.gear.iter().filter(|g| g.id > 0 && mine.contains(&g.id)).count();
    miss.sort_by_key(|&i| (usize::MAX - like(&s.parses[i]), s.parses[i].rank));
    let more = miss.len().saturating_sub(300);
    miss.truncate(300);
    if more > 0 { set(|x| x.note = format!("{more} parses still lack their gear or talents, which come from the reports one by one. Press the button again for the next 300.")) }
    if !miss.is_empty() && !STOP.load(Relaxed) {
        set(|x| { x.done = 0; x.total = miss.len() as u32 });
        let mut bad = 0;
        for (n, i) in miss.into_iter().enumerate() {
            if STOP.load(Relaxed) { break }
            if low(&a) { set(|x| x.note = pause(&a)); break }
            set(|x| { x.done = n as u32 + 1; x.phase = "reading gear and talents from the reports".into() });
            if complete(&mut a, &mut s.parses[i]).is_err() { bad += 1; if bad > 3 { break } }
            // a report that has neither is not asked for again
            if s.parses[i].gear.is_empty() || s.parses[i].talents.is_empty() { s.parses[i].who.clear() }
        }
        save(crate::class::LOG_FILE, &serde_json::to_string(&s).unwrap())?;
    }
    if !a.note.is_empty() { set(|x| x.note = format!("{} {}", a.note, x.note).trim().into()) }
    Ok(())
}

// ------------------------------------------------------------------------------------------------- the page's requests
pub fn status() -> Value {
    let s = load();
    let st = STATUS.lock().unwrap().clone().unwrap_or_default();
    json!({"key": key().is_some(), "folder": dir().display().to_string(), "parses": s.parses.len(), "when": s.pages.iter().map(|p| p.2).max(), "job": st})
}
pub fn data() -> Value {
    let s = load();
    json!({"bosses": s.bosses, "pages": s.pages, "site": site(), "parses": s.parses.into_iter().map(|mut p| { p.who.clear(); p }).collect::<Vec<_>>()})
}
pub fn set_key(b: &str) -> Result<Value, String> {
    let mut k: Key = serde_json::from_str(b).map_err(|e| e.to_string())?;
    k.id = k.id.trim().into(); k.secret = k.secret.trim().into();
    if k.id.is_empty() && k.secret.is_empty() { let _ = std::fs::remove_file(dir().join("warcraftlogs-key.json")); return Ok(json!({})) }
    if k.id.contains(char::is_whitespace) || k.secret.contains(char::is_whitespace) { return Err("the client ID and the secret have no spaces in them".into()) }
    Api::login(&k)?;
    save("warcraftlogs-key.json", &serde_json::to_string(&k).unwrap())?;
    Ok(json!({}))
}
pub fn start(b: &str) -> Result<Value, String> {
    #[derive(Deserialize)] struct Q { pages: u32, #[serde(default)] boss: Option<u32>, #[serde(default)] mine: Vec<u32> }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    if key().is_none() { return Err("enter your Warcraft Logs key first".into()) }
    {
        let mut s = STATUS.lock().unwrap();
        if s.as_ref().map_or(false, |s| s.running) { return Err("already getting parses".into()) }
        *s = Some(Status { running: true, phase: "logging in".into(), ..Default::default() });
    }
    STOP.store(false, Relaxed);
    std::thread::spawn(move || { let r = fetch(q.pages.clamp(1, 60), q.boss, &q.mine); set(|s| { s.running = false; if let Err(e) = r { s.error = e } }) });
    Ok(json!({}))
}
pub fn stop() -> Value { STOP.store(true, Relaxed); json!({}) }

/// What each of these characters does in the simulator: their gear, talents and fight length; race, buffs, consumables and
/// rotation from the page, or the Adaptive rotation where that does better with their talents.
pub fn simulate(b: &str) -> Result<Value, String> {
    #[derive(Deserialize)] struct One { gear: Vec<Gear>, talents: String, len: f64 }
    #[derive(Deserialize)] struct Q { setup: Setup, parses: Vec<One> }
    let q: Q = serde_json::from_str(b).map_err(|e| e.to_string())?;
    if q.parses.len() > 20_000 { return Err("too many parses at once".into()) }
    let v: Vec<Option<f64>> = q.parses.par_iter().map(|p| {
        if p.gear.is_empty() { return None }
        let mut s = q.setup.clone();
        s.gear = p.gear.clone();
        crate::class::as_logged(&mut s, &q.setup);
        if !p.talents.is_empty() { if talent_problem(&p.talents).is_some() { return None } s.talents = p.talents.clone() }
        s.encounter.duration = p.len.clamp(10.0, 900.0);
        s.encounter.variation = 0.0;
        let run = |s: &Setup| { let f = Fighter::new(s).ok()?; let mut m = 0.0; Ready::new(&f).batches(8, 0, 16, |_, x| m += x as f64); Some(m / 16.0) };
        let a = run(&s)?;
        s.apl = crate::presets::ADAPTIVE.into();
        Some(run(&s).map_or(a, |b| a.max(b)))
    }).collect();
    Ok(json!({"dps": v}))
}
/// For the tests: a ranking page as Warcraft Logs sends it.
#[cfg(test)]
pub fn parse_page(v: &Value) -> Vec<Parse> { read_ranking(1, 1, v).0 }
