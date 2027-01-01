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
      search.rs, must.rs   bulk ranking, the search and its rules
      api.rs, work.rs      what the page asks for, and how it is spread over the cores
      logs.rs              Warcraft Logs: fetching, reading and simulating parses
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

Every change to an engine is timed on GitHub (`.github/speed.mjs`), and a version that is more than 5% slower than the commit in `.github/speed-from` is not published. Both are built the same way and take turns on the same machine, with two characters per class. When an engine gets faster, put the new commit into that file, so that it stays that fast. Accuracy is no way to pay for speed: `verify` has to agree as before.

On your own computer `feralsim rogue speed` times a class against wowsims, and `node .github/speed.mjs <old program> <new program>` two versions against each other.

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
    for c in druid rogue paladin; do
      cargo build --release -p feralsim-web --features $c --target wasm32-unknown-unknown
      cp target/wasm32-unknown-unknown/release/feralsim_web.wasm $c.wasm
    done
    node web/build.mjs druid.wasm rogue.wasm paladin.wasm dist

`dist` can be served by any web server. GitHub's cannot send the headers that shared memory needs, so every core gets a copy of the module and work travels as messages (`shared/work.rs`, `web/site/`). A request is split into shares that one copy puts together. A search is led by one copy, which hands out pieces and goes on when the answers arrive.

## The 3D view

The 3D code of *Watch it think* is only fetched when that view is opened, and the search records what it tries only while somebody watches: over eight searches there was no measurable difference (2.38 microseconds per fight without, 2.37 with).

To change it: `cd ui/src && npm install && npm run build`, then build the program again.
