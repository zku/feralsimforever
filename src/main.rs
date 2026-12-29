mod api;
mod class;
mod cli;
mod apl;
mod data;
mod engine;
mod lanes;
mod convert;
mod golit;
mod logs;
mod must;
mod net;
mod presets;
mod rules;
mod search;
mod server;
mod stats;
mod update;
mod work;
#[cfg(test)]
mod tests;


fn main() {
    let mut a: Vec<String> = std::env::args().collect();
    update::load();
    roguesim::update::load();
    // `feralsim rogue <command>` is the same command for the rogue
    let done = if a.get(1).is_some_and(|x| x == "rogue") { a.remove(1); roguesim::cli::run(&a) } else { cli::run(&a) };
    if done { return }
    match a.get(1).map(|s| s.as_str()) {
        x => {
            let port = a.iter().position(|x| x == "--port").and_then(|i| a.get(i + 1)).and_then(|p| p.parse().ok()).unwrap_or(7373);
            if matches!(x, Some("help" | "--help" | "-h")) { println!("feralsim [--port 7373] [--no-open]   start the web page\nferalsim bench [fights] [setup.json]\nferalsim rotations [setup.json]\nferalsim tune rotation.apl [setup.json]\nferalsim update   fetch newer game data\nferalsim verify [setup.json]   compare with the newest wowsims release") }
            else if let Err(e) = server::serve(port, !a.iter().any(|x| x == "--no-open")) { eprintln!("{e}"); std::process::exit(1) }
        }
    }
}
