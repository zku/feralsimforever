# Working on it

## Files

classes/druid/       everything that is particular to druid; classes/rogue/ and classes/paladin/ are the same for those:
      src/class.rs         what the shared files have to know about the class
      src/engine.rs        one fight at a time: every hit rolled, the breakdown and the log
      src/lanes.rs         sixteen fights at a time, used by every comparison
      src/stats.rs         character sheet, talents, effects
      src/apl.rs           the words a rotation can use
      src/presets.rs       builds and rotations to choose from
      src/tests.rs         checks against wowsims and between the two engines
      data/                items, enchants, sets, consumables, talents, rotations, reference results
      page.js              what the page says about the class
    shared/              what is the same for every class:
      rules.rs             the rotation language
      simd.rs              what the engines for sixteen fights have in common: numbers side by side, dice, the look at the rotation
      jit.rs               in browsers only: a rotation as machine code
      search.rs, must.rs   bulk ranking, the search and its rules
      api.rs, work.rs      what the page asks for, and how it is spread over the cores
      convert.rs           makes the data from the files of wowsims (golit.rs reads the ones that are Go source)
      update.rs            fetches new data, checks it, and compares with the newest wowsims release
    src/                 the program: command line, local web server, and the list of classes (classes.rs)
    ui/index.html        the page, for every class
    ui/src/              the 3D view of a search; ui/scene.js is built from it
    web/                 the version for browsers
    addon/               the addon, and a stand-in for the game to test it
    research/, docs/     what was found out, and how things work

The shared files are compiled once for every class, against that class's own files (`classes/*/src/lib.rs`). So the compiler sees one class at a time, and none pays for the others in speed.

To add a class: a folder in `classes/` with the files above, a line in `src/classes.rs`, `Cargo.toml` and `web/Cargo.toml`, and its name in `src/server.rs`, `web/src/lib.rs`, `web/build.mjs` and the two workflows.

## Commands

    feralsim rogue speed                    fights a second, here and in the newest wowsims
    feralsim rogue verify [setup.json]      DPS here and in the newest wowsims
    feralsim rogue rotations [setup.json]   every rotation with every build
    feralsim rogue tune x.apl [setup.json]  better numbers for a rotation
    feralsim rogue update                   fetch newer game data
    feralsim rogue convert <wowsims checkout>   make the built-in data anew

The class comes first; without one it is druid. `speed` and `verify` download the command-line program that wowsims releases.

## Speed comes first

Every change to an engine is timed on GitHub, the program by `.github/speed.mjs` and the version for browsers by `.github/speed-web.mjs`, and a version that is more than 5% slower than the commit in `.github/speed-from` is not published. Both are built the same way and take turns on the same machine, with two or three characters per class. When an engine gets faster, put the new commit into that file, so that it stays that fast. Accuracy is no way to pay for speed: `verify` has to agree as before.

On your own computer `feralsim rogue speed` times a class against wowsims, and `node .github/speed.mjs <old program> <new program>` two versions against each other; `.github/speed-web.mjs` does that with two folders of wasm files. Take a Node with a V8 like that of current browsers for it: Node 22 compiles rotations much worse than Chrome does.

## Talent presets

`node .github/builds.mjs http://localhost:7391/ rogue` checks with a running program whether the presets on the tab *Talents* are still the best builds: for each way to play it looks for the best gear, and then for a better build among all that have its key talents. Worth doing when game data changes a talent or a rotation gets better. It takes up to ten minutes per class on two cores.

## Gear sets

`feralsim rogue sets` finds the best gear for each talent preset, with and without raids, and writes `classes/rogue/data/sets.json`. The page starts from it. GitHub runs it when it takes over new game data; run it yourself after you change a talent preset or a rotation.

## Tests

`cargo test --release -p druid -p rogue -p paladin` runs them. On GitHub they run for every change (`.github/workflows/tests.yml`), side by side:

- the tests of each class on Linux, and on Windows the program is built and started once and has to simulate the default character of every class;
- the versions for browsers, which `web/check.mjs` compares with the program;
- the page of each class, in the browser version and in the program: `.github/open.mjs` opens it in Chrome and uses it, and hands its rankings to the addon.

If all is well, the page is published. What the simulators are made of is remembered: when only the page or the addon changes, their tests are not repeated and nothing is built again but the program around them.

`.github/workflows/data.yml` looks for new game data in wowsims at every push and, when GitHub starts it, every hour (it leaves out many of these runs). What passes the tests is committed and published; if something does not, it opens an issue and the last good data stays. When the DPS of the reference characters changes with the game, the newest wowsims simulates them again and both have to agree.

## The version for browsers

`web/` compiles a class to WebAssembly, without the shared files that need a computer around them (see `shared/mod.rs`). Each class becomes a module of its own.

    rustup target add wasm32-unknown-unknown
    mkdir wasm
    for c in druid rogue paladin; do for k in "" -relaxed; do
      RUSTFLAGS="-C target-feature=+simd128${k:+,+relaxed-simd}" cargo build --release -p feralsim-web --features $c --target wasm32-unknown-unknown --target-dir target/web$k
      cp target/web$k/wasm32-unknown-unknown/release/feralsim_web.wasm wasm/$c$k.wasm
    done; done
    node web/build.mjs wasm dist

Every class is there twice: for every browser with SIMD, and with the instructions of newer ones (relaxed SIMD), which the page takes where it can. Both give the same numbers to the last bit, and `web/check.mjs` makes sure of it.

`dist` can be served by any web server. GitHub's cannot send the headers that shared memory needs, so every core gets a copy of the module and work travels as messages (`shared/work.rs`, `web/site/`). A request is split into shares that one copy puts together. A search is led by one copy, which hands out pieces and goes on when the answers arrive.

What makes it fast, besides what makes the program fast:

- A browser has sixteen registers of four numbers each. So a batch of sixteen fights is played in parts of eight (cat) or four (rogue and paladin), set in each `class.rs`. Every fight has its own dice, so that changes no result.
- The look at the rotation took most of the time. A rotation that is used for 24 batches or more is written as a small WebAssembly function, which the browser compiles (`shared/jit.rs`). Without that the same sums are done from tables.
- Constants come from memory (`fk!`, `ik!`), and a few numbers are hidden from Rust's compiler (`seen`), because what it makes of them costs browsers several instructions instead of one.

## The 3D view

The 3D code of *Watch it think* is only fetched when that view is opened, and the search records what it tries only while somebody watches: over eight searches there was no measurable difference (2.38 microseconds per fight without, 2.37 with).

To change it: `cd ui/src && npm install && npm run build`, then build the program again.
