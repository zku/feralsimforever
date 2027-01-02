# feralsim

A very fast DPS simulator for WoW Forever. It covers feral druid (cat), rogue and retribution paladin.

**Try it in your browser: [cat](https://zku.github.io/feralsimforever/), [rogue](https://zku.github.io/feralsimforever/rogue/), [paladin](https://zku.github.io/feralsimforever/paladin/).** Nothing to install.

On your own computer it is about twice as fast. You need [Rust](https://rustup.rs) 1.90 or newer:

    cargo run --release     # builds it, and opens http://localhost:7373

## What it is

You pick or import your gear, talents, buffs and rotation, and see your DPS and what every other item, talent point or buff would change. A simulated fight takes a few microseconds, so the answers are there as you click, and a search through every item in the game takes 20 seconds to a minute on two cores.

It has two primary goals, and neither is traded for the other:

**Blazing fast, always.** High throughput is why this simulator exists. Every new feature has to leave the engine as fast as it was, and every class gets an engine that plays sixteen fights at once.

**As accurate as the best.** The reference is [wowsims/forever](https://github.com/wowsims/forever), and we aim to behave like it. We differ only where wowsims has a bug or where something here is closer to the game, and then we [say so](research/README.md). Default characters are within 0.1% of wowsims. Items, buffs and ability numbers come from there too, and update by themselves.

## What it isn't

- **Not a simulator for every class.** There are no plans to cover them all. For the others, use wowsims.
- **Not a raid simulator.** One player against one boss: no second target, no threat, nothing that the boss does to you, no trinket pets, and no weapon swaps except cat's Manual Crowd Pummeler at the pull.

## Speed

Fights of 180 seconds per second, on one core of a 2.1 GHz Xeon, with the same character and rotation everywhere. In brackets: how many times as many as wowsims.

| | wowsims 1.0.184 | feralsim on your computer | feralsim in the browser | computer against browser |
|---|---|---|---|---|
| Cat | 1,160 | 211,000 (182 times) | 125,000 (108 times) | 1.7 times |
| Rogue | 1,550 | 119,000 (77 times) | 55,000 (36 times) | 2.2 times |
| Paladin | 1,470 | 147,000 (100 times) | 79,000 (54 times) | 1.9 times |

And how much sooner the result is as precise as that of wowsims:

| | on your computer | in the browser |
|---|---|---|
| Cat | 640 times | 380 times |
| Rogue | 170 times | 80 times |
| Paladin | 1,300 times | 710 times |

On a processor without AVX-512 the program plays 168,000, 94,000 and 119,000 fights. The browser was V8 15.6, the engine of Chrome. Both use every core, the browser up to 16. `feralsim rogue speed` measures your own computer.

Precision is what counts when you compare two items. Each fight here says more, because luck that does not change the course of a fight is averaged out instead of rolled.

Where the speed comes from:

- **Sixteen fights at once.** They run in lockstep in the lanes of the processor's vector unit, without branches for a single fight.
- **Averages in place of dice.** A white crit or a high damage roll changes nothing that follows, so it counts with its average. What sets off something else is rolled.
- **Rotations are compiled.** A rotation becomes a table of ranges. One look finds the button to press, or the moment when the next one opens, and the time in between is skipped. In the browser a rotation even becomes machine code of its own.
- **The same luck for everybody.** Two sets of gear play the same fights with the same rolls, so their difference is clear after a few thousand fights.
- **Losers leave early.** A search drops hopeless candidates after 16 fights and spends the time on the close ones.

## What else it does

- **Find the best**: gear, enchants, talents and rotation together, from every item in the game or only from what you own, with conditions such as a speed enchant on the boots.
- **Better rotations**: tunes the numbers of a rotation. The tuned ones are included, beside those of wowsims and the guides.
- **Simpler rotations**: finds the best rotation with fewer rules to remember. Cat loses 2 of 1,022 DPS going from 15 rules to 9: [see both lists side by side](research/fewer-rules.md).
- **Gear**: every item ranked twice, for what you wear now and for when everything else is BiS, and the best set there is, with and without raids, for your race, talents, buffs and boss.
- **Loot**: where you get something better than what you wear: each raid boss, dungeons, reputation, crafted items, quests, vendors and PvP.
- **Raid**: what to wear for each boss from the items you own. Bonuses against demons, in forests and so on count.
- **Real mistakes**: shows what slow reactions and wrong buttons cost, and finds the best gear for a player who makes them.
- **Why is it better?** Two characters side by side, with the difference split by ability.
- **An [addon](addon/README.md)**: your own DPS numbers on every item tooltip in the game, and a reminder to change gear before a boss.

The [guide](docs/guide.md) explains all of it.

## Read more

- [Research](research/README.md): how close it is to wowsims, item by item, and what 2,664 ranked kills of real players show
- [Guide](docs/guide.md): what the tabs and buttons do
- [Working on it](docs/developing.md): files, commands and tests

## Credits

Game data and mechanics come from [wowsims/forever](https://github.com/wowsims/forever) (MIT, see `LICENSE-wowsims`); the code is our own. The 3D views use [three.js](https://threejs.org) (MIT, see `LICENSE-three`).

MIT, see `LICENSE`. Not affiliated with or endorsed by Blizzard Entertainment.
