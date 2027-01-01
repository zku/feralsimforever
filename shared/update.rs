//! Keeps the game data as new as wowsims/forever, and compares this simulator with wowsims itself.
//!
//! wowsims turns every hotfix and patch of the game into files of its repository within hours. This fetches those files when they
//! change, converts them (`convert.rs`), tries the result, and swaps it in. The comparison runs the command-line program
//! of the newest wowsims release on the same characters.
use crate::class::NAME;
use crate::convert::{convert, spell_changes, FILES};
use crate::data::{data, install, Data, Meta, FORMAT};
use crate::engine::Ready;
use crate::net::{curl, dir, now, save};
use crate::stats::{Fighter, Setup};
use crate::{presets, search};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

fn repo() -> String { std::env::var("FERALSIM_WOWSIMS").unwrap_or("https://raw.githubusercontent.com/wowsims/forever/HEAD/".into()) }
const CLI: &str = "https://github.com/wowsims/forever/releases/latest/download/";
fn folder() -> PathBuf { dir().join(crate::class::FOLDER) }

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Notes { auto: bool, /// last look at wowsims
    checked: u64, /// what the last updates changed, newest first
    log: Vec<Change> }
impl Default for Notes { fn default() -> Notes { Notes { auto: true, checked: 0, log: vec![] } } }
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Change { when: u64, items: Vec<String>, spells: Vec<String>, /// changes to spells that this program does not read
    unread: Vec<String>, more: usize }
impl Change { fn none(&self) -> bool { self.items.is_empty() && self.spells.is_empty() && self.unread.is_empty() } }
fn notes() -> Notes { std::fs::read_to_string(folder().join("notes.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn keep(n: &Notes) { let _ = save(&folder().join("notes.json"), &serde_json::to_string(n).unwrap()); }

#[derive(Clone, Default, Serialize)]
struct Status { busy: String, error: String, news: String, check: Option<Value> }
static STATUS: Mutex<Status> = Mutex::new(Status { busy: String::new(), error: String::new(), news: String::new(), check: None });
fn set(f: impl FnOnce(&mut Status)) { f(&mut STATUS.lock().unwrap()) }

/// Data from an earlier update, unless this program comes with newer.
pub fn load() {
    let read = |n: &str| std::fs::read_to_string(folder().join(n)).ok();
    let Some(m) = read("meta.json").and_then(|s| serde_json::from_str::<Meta>(&s).ok()) else { return };
    if m.format != FORMAT || m.made <= data().meta.made { return }
    let (Some(a), Some(b), Some(c)) = (read("db.json"), read("tips.json"), read("talents.json")) else { return };
    if let Ok(d) = Data::parse([a, b, c], m) { if works(&d).is_ok() { install(d) } }
}
/// New data has to hold a whole game, and every rotation has to run on it.
fn works(d: &Data) -> Result<(), String> {
    let old = data();
    for (n, a, b) in [("items", d.db.items.len(), old.db.items.len()), ("enchants", d.db.enchants.len(), old.db.enchants.len()), ("consumables", d.db.consumables.len(), old.db.consumables.len()), ("sets", d.db.sets.len(), old.db.sets.len())] {
        if a * 10 < b * 9 { return Err(format!("only {a} {n} instead of {b}")) }
    }
    let shape = |t: &Vec<search::Tree>| t.iter().map(|t| t.t.iter().map(|x| (x.n.clone(), x.r, x.m, x.p)).collect::<Vec<_>>()).collect::<Vec<_>>();
    if shape(&d.trees) != shape(&old.trees) { return Err("the talent trees themselves changed, which needs a new version of this program".into()) }
    Ok(())
}
fn default_dps() -> Result<f64, String> {
    let mut sum = 0.0;
    for (_, t) in presets::TALENTS { for (_, _, r) in presets::ROTATIONS {
        let mut s = presets::default_setup(); s.talents = t.into(); s.apl = r.into();
        let f = Fighter::new(&s)?;
        Ready::new(&f).batches(3, 0, 4, |_, x| sum += x as f64 / 64.0);
    } }
    if sum.is_finite() && sum > 100.0 { Ok(sum) } else { Err(format!("the default {NAME} does {sum:.0} DPS on it")) }
}

/// Looks for newer files and takes them over. None: nothing new.
fn update() -> Result<Option<Change>, String> {
    // data written by an older importer is read again in full
    let none = Default::default();
    let have = if data().meta.format == FORMAT { &data().meta.tags } else { &none };
    let raw = folder().join("wowsims");
    let path = |n: &str| raw.join(n.replace('/', "_"));
    let get = |n: &str, tag: Option<&String>| -> Result<Option<(String, String)>, String> {
        let url = format!("{}{n}", repo());
        let match_ = tag.map(|t| format!("If-None-Match: {t}"));
        let mut l = vec![("url", url.as_str())];
        if let Some(m) = &match_ { l.push(("header", m)) }
        let a = curl(&l)?;
        match a.code { 304 => Ok(None), 200 => Ok(Some((a.text(), a.etag.clone()))), c => Err(format!("GitHub answered {c} for {n}")) }
    };
    let net = rayon::ThreadPoolBuilder::new().num_threads(6).build().map_err(|e| e.to_string())?;
    let new: Vec<_> = net.install(|| FILES.par_iter().map(|n| get(n, have.get(*n)).map(|x| (*n, x))).collect::<Result<Vec<_>, _>>())?;
    if new.iter().all(|x| x.1.is_none()) { return Ok(None) }
    set(|s| s.busy = "Getting new game data".into());
    let mut files = HashMap::new();
    let mut tags = have.clone();
    // of the unchanged files the copy from last time will do, if it is there and still the same
    let kept: HashMap<String, String> = std::fs::read_to_string(raw.join("tags.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let all: Vec<_> = net.install(|| new.into_par_iter().map(|(n, x)| Ok((n, match x {
        Some(x) => x,
        None => match std::fs::read_to_string(path(n)) { Ok(t) if kept.get(n).is_some() && kept.get(n) == have.get(n) => (t, have[n].clone()), _ => get(n, None)?.ok_or("nothing")? },
    }))).collect::<Result<Vec<_>, String>>())?;
    for (n, (t, tag)) in all { save(&path(n), &t)?; tags.insert(n.into(), tag); files.insert(n.to_string(), t); }
    save(&raw.join("tags.json"), &serde_json::to_string(&tags).unwrap())?;
    set(|s| s.busy = "Reading new game data".into());
    let b = convert(&files)?;
    let meta = Meta { format: FORMAT, made: now(), tags };
    let old = data();
    // both read back from text: a number that was never written can differ in its last digit
    let text = b.db.to_string();
    let mut c = compare(&serde_json::from_str(&old.json[0]).unwrap_or_default(), &serde_json::from_str(&text).unwrap_or_default());
    c.when = meta.made;
    let d = Data::parse([text, b.tips.to_string(), b.talents.to_string()], meta)?;
    works(&d)?;
    let before = default_dps()?;
    let (texts, m) = (d.json.clone(), serde_json::to_string(&d.meta).unwrap());
    install(d);
    // a cat that suddenly does half or double is a misread file, not a hotfix
    let after = default_dps().and_then(|x| if (0.6..1.7).contains(&(x / before)) { Ok(x) } else { Err(format!("the default {NAME} goes from {before:.0} to {x:.0} DPS on it")) });
    if let Err(e) = after { let o = Data::parse(old.json.clone(), old.meta.clone())?; install(o); return Err(e) }
    for (n, t) in ["db.json", "tips.json", "talents.json"].iter().zip(&texts) { save(&folder().join(n), t)?; }
    save(&folder().join("meta.json"), &m)?;
    if !c.none() { let mut n = notes(); n.log.insert(0, c.clone()); n.log.truncate(20); keep(&n); }
    Ok(Some(c))
}

fn words(v: &Value) -> String { v.as_object().map_or(String::new(), |o| o.iter().map(|(k, v)| format!("{v} {}", match k.as_str() { "str" => "Strength", "agi" => "Agility", "sta" => "Stamina", "int" => "Intellect", "spi" => "Spirit", "ap" => "attack power", "hitp" => "% hit", "critp" => "% crit", "hastep" => "% haste", "arp" => "armor penetration", "phys" => "weapon damage", "mp5" => "mana per 5 s", "exp" => "expertise", k => k })).collect::<Vec<_>>().join(", ")) }
/// What an update changed, in words.
fn compare(a: &Value, b: &Value) -> Change {
    let mut c = Change::default();
    for (kind, slot) in [("items", false), ("enchants", true), ("consumables", false)] {
        let key = |i: &Value| format!("{} {}", i["id"], if slot { i["s"].as_str().unwrap_or("") } else { "" });
        let old: HashMap<String, &Value> = a[kind].as_array().into_iter().flatten().map(|i| (key(i), i)).collect();
        let new: HashMap<String, &Value> = b[kind].as_array().into_iter().flatten().map(|i| (key(i), i)).collect();
        for i in b[kind].as_array().into_iter().flatten() {
            let n = i["n"].as_str().unwrap_or("");
            let Some(o) = old.get(&key(i)) else { c.items.push(format!("{n}: new")); continue };
            let mut d = vec![];
            if o["st"] != i["st"] { d.push(format!("{} to {}", if words(&o["st"]).is_empty() { "nothing".into() } else { words(&o["st"]) }, words(&i["st"]))) }
            if o["ph"] != i["ph"] { d.push(if i["ph"].as_u64() == Some(1) { "in the game now" } else { "not in the game yet" }.into()) }
            if o["dps"] != i["dps"] { d.push(format!("weapon DPS {} to {}", o["dps"], i["dps"])) }
            if o["wd"] != i["wd"] && o["dps"] == i["dps"] { d.push("weapon damage".into()) }
            if o["fx"] != i["fx"] { d.push("its effect".into()) }
            if o["sfx"] != i["sfx"] { d.push("its random suffixes".into()) }
            if o["set"] != i["set"] { d.push("its set".into()) }
            if o["g"] != i["g"] { d.push("what it stacks with".into()) }
            if !d.is_empty() { c.items.push(format!("{n}: {}", d.join("; "))) }
        }
        for i in a[kind].as_array().into_iter().flatten() { if !new.contains_key(&key(i)) { c.items.push(format!("{}: gone", i["n"].as_str().unwrap_or(""))) } }
    }
    for (n, x) in b["sets"].as_object().into_iter().flatten() { if a["sets"].get(n) != Some(x) { c.items.push(format!("{n}: set bonus")) } }
    c.more = c.items.len().saturating_sub(200);
    c.items.truncate(200);
    for (t, read) in spell_changes(&a["watch"], &b["watch"]) { if read { c.spells.push(t) } else { c.unread.push(t) } }
    c
}

/// Runs one job at a time in the background.
fn job(what: &str, f: impl FnOnce() -> Result<(), String> + Send + 'static) -> Result<Value, String> {
    { let mut s = STATUS.lock().unwrap(); if !s.busy.is_empty() { return Err("still busy with the last request".into()) } s.busy = what.into(); s.error.clear(); s.news.clear() }
    std::thread::spawn(move || { let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err("it could not be read".into())); set(|s| { s.busy.clear(); if let Err(e) = r { s.error = e } }) });
    Ok(json!({}))
}
fn look() -> Result<(), String> {
    let r = update().map_err(|e| format!("The game data stays as it is: {e}"))?;
    let mut n = notes(); n.checked = now(); keep(&n);
    if r.is_some() { set(|s| s.check = None) }
    set(|s| s.news = match r { None => "The game data is as new as wowsims.", Some(c) if c.none() => "Fetched the newest files of wowsims. Nothing in them changes the simulation.", Some(_) => "Game data updated." }.into());
    Ok(())
}
/// Looks now and then every three hours, as long as the user wants that.
pub fn watch() {
    std::thread::spawn(|| loop {
        if notes().auto { let _ = job("Looking for new game data", look); }
        std::thread::sleep(Duration::from_secs(3 * 3600));
    });
}
/// For the command line.
pub fn once() -> Result<String, String> {
    let r = update()?;
    let mut n = notes(); n.checked = now(); keep(&n);
    Ok(match r { None => "nothing new".into(), Some(c) if c.none() => "newest files fetched, nothing changed for the simulation".into(), Some(c) => format!("updated\n{}\n{}\nchanged but not read by this program: {}", c.items.join("\n"), c.spells.join("\n"), c.unread.join("; ")) })
}
pub fn status() -> Value {
    let n = notes();
    json!({"made": data().meta.made, "own": folder().join("meta.json").exists(), "auto": n.auto, "checked": n.checked, "log": n.log, "job": STATUS.lock().unwrap().clone()})
}
pub fn check_now() -> Result<Value, String> { job("Looking for new game data", look) }
pub fn auto(b: &str) -> Result<Value, String> { let mut n = notes(); n.auto = serde_json::from_str(b).map_err(|e| e.to_string())?; keep(&n); Ok(json!({})) }
/// Back to the data this program was built with, and no updates until the user asks for them.
pub fn reset() -> Result<Value, String> {
    let mut n = notes(); n.auto = false; n.log.clear(); keep(&n);
    for f in ["meta.json", "db.json", "tips.json", "talents.json"] { let _ = std::fs::remove_file(folder().join(f)); }
    install(Data::built_in());
    set(|s| { s.check = None; s.news = "Back to the built-in data. Looking by itself is switched off.".into() });
    Ok(json!({}))
}

// ------------------------------------------------------------------------------------------------- against wowsims
/// The newest release of wowsims' command line program.
struct Wowsims { at: PathBuf, exe: PathBuf, version: String, /** held to one core, to compare speeds */ alone: bool }
impl Wowsims {
    fn newest() -> Result<Wowsims, String> {
        let at = dir().join("wowsimcli");
        std::fs::create_dir_all(&at).map_err(|e| e.to_string())?;
        let os = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "darwin" } else { "linux" };
        let a = curl(&[("url", &format!("{CLI}wowsimcli_{os}_{}.zip", if cfg!(target_arch = "aarch64") { "arm64" } else { "amd64" }))])?;
        if a.code != 200 { return Err(format!("GitHub answered {} for the wowsims release", a.code)) }
        let zip = at.join("wowsimcli.zip");
        std::fs::write(&zip, &a.body).map_err(|e| e.to_string())?;
        // tar reads zip files on Windows and macOS
        let r = if cfg!(target_os = "linux") { Command::new("unzip").args(["-oq", "wowsimcli.zip"]).current_dir(&at).output() } else { Command::new("tar").args(["-xf", "wowsimcli.zip"]).current_dir(&at).output() }.map_err(|e| format!("cannot unpack the release: {e}"))?;
        if !r.status.success() { return Err(format!("cannot unpack the release: {}", String::from_utf8_lossy(&r.stderr).trim())) }
        let exe = at.join(if cfg!(windows) { "wowsimcli.exe" } else { "wowsimcli" });
        let version = Command::new(&exe).arg("version").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        let _ = std::fs::remove_file(&zip);
        Ok(Wowsims { at, exe, version, alone: false })
    }
    /// DPS of a character with the Adaptive rotation, and its standard error.
    fn ask(&self, s: &Setup, fights: u64) -> Result<(f64, f64), String> {
        let (at, exe) = (&self.at, &self.exe);
        let mut q: Value = serde_json::from_str(crate::class::REQUEST).unwrap();
        let p = &mut q["raid"]["parties"][0]["players"][0];
        p["race"] = json!(format!("Race{}", s.race.replace(' ', "")));
        p["talents_string"] = json!(s.talents);
        p["equipment"]["items"] = s.gear.iter().map(|g| { let mut o = json!({}); if g.id > 0 { o["id"] = json!(g.id) } if g.ench > 0 { o["enchant"] = json!(g.ench) } if g.sfx > 1 { o["random_suffix"] = json!(g.sfx) } o }).collect();
        crate::class::dress(p, s);
        q["encounter"]["duration"] = json!(s.encounter.duration); q["encounter"]["duration_variation"] = json!(s.encounter.variation);
        let (e, on) = (&s.encounter, |n: u32| s.encounter.areas >> (n - 1) & 1 == 1);
        q["encounter"]["targets"][0]["mob_type"] = json!(e.mob_type); q["encounter"]["targets"][0]["creature_family"] = json!(e.family);
        q["encounter"]["area_types"] = json!((1..=10).filter(|n| on(*n)).collect::<Vec<u32>>());
        q["encounter"]["time_of_day"] = json!((11..=12).find(|n| on(*n)).unwrap_or(0)); q["encounter"]["in_water"] = json!(on(13));
        q["sim_options"] = json!({"iterations": fights, "random_seed": 11});
        let (i, o) = (at.join("in.json"), at.join("out.json"));
        std::fs::write(&i, q.to_string()).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&o);
        let mut c = Command::new(exe);
        if self.alone { c.env("GOMAXPROCS", "1"); }
        let r = c.arg("sim").arg("--infile").arg(&i).arg("--outfile").arg(&o).output().map_err(|e| format!("cannot run wowsims: {e}"))?;
        let t: Value = std::fs::read_to_string(&o).ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or_else(|| format!("wowsims gave no result: {}", String::from_utf8_lossy(&r.stderr).trim().chars().take(300).collect::<String>()))?;
        let d = &t["raidMetrics"]["dps"];
        let Some(there) = d["avg"].as_f64() else { return Err(format!("wowsims gave no result: {}", t["error"])) };
        Ok((there, d["stdev"].as_f64().unwrap_or(30.0) / (fights as f64).sqrt()))
    }
}
/// For the repository: writes newer game data into `to`, and says what changed. None: what this program was built with is
/// still current.
pub fn take(to: &str) -> Result<Option<String>, String> {
    let old = data().json.clone();
    let Some(c) = update()? else { return Ok(None) };
    let d = data();
    if d.json == old { return Ok(None) }
    for (n, t) in [("db", &d.json[0]), ("tips", &d.json[1]), ("talents", &d.json[2]), ("meta", &serde_json::to_string_pretty(&serde_json::to_value(&d.meta).unwrap()).unwrap())] { std::fs::write(format!("{to}/{n}.json"), t).map_err(|e| e.to_string())? }
    let mut o = String::new();
    for (h, v) in [("Abilities, talents and buffs", &c.spells), ("Changed, but not read by the simulator", &c.unread), ("Items", &c.items)] { if !v.is_empty() { o += &format!("{h}\n{}\n", v.iter().map(|x| format!("- {x}\n")).collect::<String>()) } }
    if c.more > 0 { o += &format!("and {} more items\n", c.more) }
    Ok(Some(if o.is_empty() { "Texts or icons only\n".into() } else { o }))
}
/// Fights a second on one core, here and in the newest wowsims, for the default character of the class with the Adaptive
/// rotation. The time wowsims needs to start is left out: it is timed with few and with many fights.
pub fn speed() -> Result<String, String> {
    let mut wow = Wowsims::newest()?; wow.alone = true;
    let mut s = presets::default_setup();
    s.apl = presets::ADAPTIVE.into(); crate::class::as_wowsims(&mut s);
    let time = |n: u64| { let t = std::time::Instant::now(); wow.ask(&s, n).map(|r| (t.elapsed().as_secs_f64(), r)) };
    time(100)?; // the first start reads the file from the disk
    let (few, many) = (1000, 9000);
    let mut there = (0f64, 0f64, 0f64); // fights a second, DPS, spread of one fight
    for _ in 0..3 { let ((a, _), (b, (dps, se))) = (time(few)?, time(many)?); there = (there.0.max((many - few) as f64 / (b - a)), dps, se * (many as f64).sqrt()) }
    let f = Fighter::new(&s)?; let r = Ready::new(&f);
    let row = |what: &str, (rate, dps, sd): (f64, f64, f64)| format!("{what:<34}{rate:>9.0} fights/s   {dps:8.2} DPS   spread of one fight {sd:5.1}\n");
    let (n, mut lanes, mut exact) = (400_000u64, (0f64, 0f64, 0f64), (0f64, 0f64, 0f64));
    for _ in 0..3 {
        let (t, mut m, mut q) = (std::time::Instant::now(), 0f64, 0f64);
        r.batches(1, 0, n / 16, |_, x| { m += x as f64; q += (x as f64).powi(2) });
        let (rate, k) = (n as f64 / t.elapsed().as_secs_f64(), (n / 16) as f64);
        lanes = (lanes.0.max(rate), m / k, ((q / k - (m / k).powi(2)) * 16.0).sqrt());
        let (t, k, mut m, mut q) = (std::time::Instant::now(), (n / 4) as f64, 0f64, 0f64);
        r.exact(1, 0, n / 4, &mut crate::engine::Detail::default(), &mut [0.0; crate::engine::NA], |x| { m += x as f64; q += (x as f64).powi(2) });
        exact = (exact.0.max(k / t.elapsed().as_secs_f64()), m / k, (q / k - (m / k).powi(2)).sqrt());
    }
    Ok(format!("{}, {} s, one core, best of 3\n{}{}{}{:.0} times the fights, {:.0} times as fast to the same error bar", crate::class::NAME, s.encounter.duration,
        row("feralsim, sixteen at a time", lanes), row("feralsim, every hit rolled", exact), row(&format!("wowsims {}", wow.version), there),
        lanes.0 / there.0, lanes.0 / there.0 * (there.2 / lanes.2).powi(2)))
}
/// For the repository: lets the newest wowsims simulate the characters of the reference file again.
pub fn reference(file: &str) -> Result<String, String> {
    let wow = Wowsims::newest()?;
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(file).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let mut worst = 0f64;
    for c in v.as_array_mut().ok_or("not a list")? {
        let mut s: Setup = serde_json::from_value(c["setup"].clone()).map_err(|e| e.to_string())?;
        s.apl = presets::ADAPTIVE.into(); crate::class::as_wowsims(&mut s);
        let (dps, se) = wow.ask(&s, 12_000)?;
        worst = worst.max((dps / c["dps"].as_f64().unwrap_or(dps) - 1.0).abs());
        c["dps"] = json!(dps); c["se"] = json!(se);
    }
    std::fs::write(file, v.to_string()).map_err(|e| e.to_string())?;
    Ok(format!("{}: {} characters, up to {:.2}% from before", wow.version, v.as_array().map_or(0, |v| v.len()), 100.0 * worst))
}
/// Simulates the user's character and a dozen others in the newest wowsims release and here.
pub fn compare_with_wowsims(b: &str) -> Result<Value, String> {
    let mine: Option<Setup> = serde_json::from_str::<Value>(b).ok().and_then(|v| serde_json::from_value(v["setup"].clone()).ok());
    set(|s| s.check = None);
    job("Getting the newest wowsims release", move || verify(mine).map(|v| set(|s| s.check = Some(v))))
}
pub fn verify(mine: Option<Setup>) -> Result<Value, String> {
    let wow = Wowsims::newest()?;

    #[derive(Deserialize)] struct Case { setup: Setup }
    let cases: Vec<Case> = serde_json::from_str(crate::class::REFERENCE).unwrap();
    let mut v: Vec<(String, Setup)> = presets::TALENTS.iter().map(|(n, t)| { let mut s = presets::default_setup(); s.talents = (*t).into(); (format!("Default {NAME}, {n}"), s) }).collect();
    if let Some(m) = mine {
        // gear, talents and race of the user against their kind of boss in the standard raid: what each buff does was checked separately
        let mut s = presets::default_setup(); s.gear = m.gear; s.talents = m.talents; s.race = m.race; s.encounter.duration = m.encounter.duration.clamp(60.0, 300.0);
        (s.encounter.mob_type, s.encounter.family, s.encounter.areas) = (m.encounter.mob_type, m.encounter.family, m.encounter.areas);
        v.insert(0, ("Your gear, talents and race".into(), s));
    }
    let extra: Vec<Setup> = cases.into_iter().map(|c| c.setup).filter(|s| Fighter::new(s).is_ok()).collect();
    for (k, s) in extra.into_iter().rev().take(9).enumerate() { v.push((format!("Random character {}", k + 1), s)) }
    let total = v.len();
    let mut rows = vec![];
    for (n, (name, mut s)) in v.into_iter().enumerate() {
        set(|x| x.busy = format!("Simulating in wowsims and here, {} of {total}", n + 1));
        s.apl = presets::ADAPTIVE.into(); crate::class::as_wowsims(&mut s);
        let f = Fighter::new(&s)?;
        let mut here = 0.0;
        Ready::new(&f).batches(11, 0, 1000, |_, x| here += x as f64 / 1000.0);
        let (there, se) = wow.ask(&s, 6000)?;
        rows.push(json!({"name": name, "here": here, "there": there, "se": se}));
    }
    Ok(json!({"version": wow.version, "when": now(), "rows": rows}))
}
