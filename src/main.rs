//! The program: commands, and the web page with the simulator behind it.
mod classes;
mod server;

use classes::CLASSES;

const HELP: &str = "feralsim [--port 7373] [--no-open]   start the web page
feralsim bench [fights] [setup.json]
feralsim rotations [setup.json]
feralsim tune rotation.apl [setup.json]
feralsim update   fetch newer game data
feralsim verify [setup.json]   compare the DPS with the newest wowsims release
feralsim speed   compare the speed with it
With a class in front (druid, rogue or paladin), such as `feralsim rogue speed`, a command is for that class.";

fn main() {
    let mut a: Vec<String> = std::env::args().collect();
    for c in &CLASSES { (c.load)() }
    // `feralsim rogue <command>` is the same command for that class
    let named = a.get(1).and_then(|x| CLASSES.iter().find(|c| c.name == x));
    if named.is_some() { a.remove(1); }
    if (named.unwrap_or(&CLASSES[0]).run)(&a) { return }
    let port = a.iter().position(|x| x == "--port").and_then(|i| a.get(i + 1)).and_then(|p| p.parse().ok()).unwrap_or(7373);
    if matches!(a.get(1).map(|s| s.as_str()), Some("help" | "--help" | "-h")) { println!("{HELP}") }
    else if let Err(e) = server::serve(port, !a.iter().any(|x| x == "--no-open")) { eprintln!("{e}"); std::process::exit(1) }
}
