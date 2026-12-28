//! The local web server: the page, and what `api` answers. Listens on this machine only.
use crate::api;
use crate::data::db;
use serde_json::json;
use std::io::Read;
use std::sync::Arc;
use tiny_http::{Header, Method, Request, Response, Server};

const UI: &str = include_str!("../ui/index.html");
/// The 3D views, made from ui/src; the page fetches it when one is opened.
const SCENE: &str = include_str!("../ui/scene.js");

fn reply(r: Request, code: u16, ty: &str, body: impl Into<Vec<u8>>) {
    let h = |a: &str, b: &str| Header::from_bytes(a.as_bytes(), b.as_bytes()).unwrap();
    let _ = r.respond(Response::from_data(body.into()).with_status_code(code).with_header(h("Content-Type", ty)).with_header(h("Cache-Control", "no-store")));
}
pub fn serve(port: u16, open: bool) -> Result<(), String> {
    let sv = Arc::new(Server::http(("127.0.0.1", port)).map_err(|e| format!("cannot listen on port {port}: {e}"))?);
    let url = format!("http://localhost:{port}");
    println!("feralsim is running at {url}  ({} threads). Ctrl-C stops it.", crate::work::cores());
    db();
    crate::update::watch();
    if open { let (c, a): (&str, &[&str]) = if cfg!(target_os = "macos") { ("open", &[]) } else if cfg!(windows) { ("cmd", &["/C", "start"]) } else { ("xdg-open", &[]) }; let _ = std::process::Command::new(c).args(a).arg(&url).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn(); }
    let hs: Vec<_> = (0..6).map(|_| { let sv = sv.clone(); std::thread::spawn(move || { while let Ok(r) = sv.recv() { handle(r, port) } }) }).collect();
    for h in hs { let _ = h.join(); }
    Ok(())
}
fn handle(mut r: Request, port: u16) {
    // another web page must not be able to talk to this server through the browser
    let get = |n: &str| r.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(n)).map(|h| h.value.as_str().to_string());
    let local = |h: &str| [format!("localhost:{port}"), format!("127.0.0.1:{port}")].iter().any(|x| x == h);
    if !get("Host").map_or(false, |h| local(&h)) || !get("Origin").map_or(true, |o| local(o.trim_start_matches("http://"))) { return reply(r, 403, "text/plain", "this server answers local pages only") }
    let url = r.url().split('?').next().unwrap_or("").to_string();
    let path = url.strip_prefix("/api/").unwrap_or("");
    if *r.method() == Method::Get {
        match url.as_str() { "/" => return reply(r, 200, "text/html; charset=utf-8", UI), "/scene.js" => return reply(r, 200, "text/javascript; charset=utf-8", SCENE), _ => {} }
        if let Some(f) = api::file(path) { return reply(r, 200, "application/json; charset=utf-8", f) }
    }
    let mut b = String::new();
    if r.as_reader().take(16 << 20).read_to_string(&mut b).is_err() { return reply(r, 400, "text/plain", "unreadable body") }
    let v = match (r.method(), path) {
        (Method::Get, "data") => Ok(crate::update::status()), (Method::Get, "logs") => Ok(crate::logs::status()), (Method::Get, "logs/data") => Ok(crate::logs::data()),
        (_, "data/check") => crate::update::check_now(), (_, "data/auto") => crate::update::auto(&b), (_, "data/reset") => crate::update::reset(), (_, "data/verify") => crate::update::compare_with_wowsims(&b),
        (_, "logs/key") => crate::logs::set_key(&b), (_, "logs/get") => crate::logs::start(&b), (_, "logs/stop") => Ok(crate::logs::stop()), (_, "logs/sim") => crate::logs::simulate(&b),
        _ => match api::call(path, &b) { Some(v) => v, None => return reply(r, 404, "text/plain", "not found") },
    };
    match v { Ok(v) => reply(r, 200, "application/json; charset=utf-8", v.to_string()), Err(e) => reply(r, 400, "application/json", json!({"error": e}).to_string()) }
}
