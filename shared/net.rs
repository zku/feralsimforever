//! Requests through the `curl` that comes with Windows 10, macOS and Linux, so no TLS library has to be built; and the
//! folder this program keeps its files in.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
pub fn dir() -> PathBuf {
    let base = std::env::var_os("FERALSIM_DIR").map(PathBuf::from).or_else(|| std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("feralsim")))
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config").join("feralsim"))).unwrap_or_else(|| PathBuf::from("."));
    let _ = std::fs::create_dir_all(&base);
    base
}
/// Written beside the target and renamed over it, so a crash never leaves half a file. Readable by the user alone.
pub fn save(p: &Path, s: &str) -> Result<(), String> {
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    let t = p.with_extension("new");
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); }
    o.open(&t).and_then(|mut f| f.write_all(s.as_bytes())).and_then(|_| std::fs::rename(&t, p)).map_err(|e| format!("cannot write {}: {e}", p.display()))
}
pub struct Answer { pub code: u32, pub body: Vec<u8>, pub etag: String }
impl Answer { pub fn text(&self) -> String { String::from_utf8_lossy(&self.body).into_owned() } }
/// One request, described by curl options. They go through curl's standard input, never on the command line, where other
/// programs could read a secret.
pub fn curl(lines: &[(&str, &str)]) -> Result<Answer, String> {
    let q = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "").replace('\t', "\\t");
    let mut c = String::from("silent\nshow-error\nlocation\nmax-time = 180\nuser-agent = \"feralsim\"\ndump-header = \"-\"\n");
    for (k, v) in lines { c += &format!("{k} = \"{}\"\n", q(v)) }
    let mut p = Command::new("curl").args(["--config", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("cannot run curl: {e}"))?;
    p.stdin.take().unwrap().write_all(c.as_bytes()).map_err(|e| e.to_string())?;
    let o = p.wait_with_output().map_err(|e| e.to_string())?;
    if !o.status.success() { return Err(format!("no connection: {}", String::from_utf8_lossy(&o.stderr).trim())) }
    split(&o.stdout).ok_or_else(|| "an answer that is not HTTP".into())
}
/// Headers and body. A proxy and every redirect put a block of headers of their own in front.
fn split(mut b: &[u8]) -> Option<Answer> {
    let mut r = None;
    while b.starts_with(b"HTTP/") {
        let e = b.windows(4).position(|w| w == b"\r\n\r\n")?;
        let h = String::from_utf8_lossy(&b[..e]).into_owned();
        let code: u32 = h.split_whitespace().nth(1)?.parse().ok()?;
        let etag = h.lines().find_map(|l| l.split_once(':').filter(|x| x.0.eq_ignore_ascii_case("etag"))).map_or(String::new(), |x| x.1.trim().into());
        b = &b[e + 4..];
        r = Some((code, etag));
        // the last block's body could itself look like headers only if nothing more was announced
        if !(100..200).contains(&code) && !(300..304).contains(&code) && !(307..309).contains(&code) && !(code == 200 && h.contains("onnection established") | h.contains("onnection Established")) { break }
    }
    r.map(|(code, etag)| Answer { code, body: b.to_vec(), etag })
}
#[cfg(test)]
#[test]
fn answers_are_split() {
    let a = split(b"HTTP/1.1 200 Connection Established\r\n\r\nHTTP/2 302\r\nlocation: x\r\n\r\nHTTP/2 200 \r\nETag: \"abc\"\r\n\r\nHTTP/1 is text").unwrap();
    assert_eq!((a.code, a.text().as_str(), a.etag.as_str()), (200, "HTTP/1 is text", "\"abc\""));
    assert_eq!(split(b"HTTP/1.1 304 Not Modified\r\n\r\n").unwrap().code, 304);
}
