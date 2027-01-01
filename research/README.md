# Research

How close the simulator is to wowsims and to real raids, and what we learned on the way.

| | |
|---|---|
| [Feral druid](druid.md) | agreement with wowsims, rotations, 890 real fights |
| [Rogue](rogue.md) | agreement with wowsims, builds and rotations, 889 real fights |
| [Retribution paladin](paladin.md) | agreement with wowsims, builds and rotations, 885 real fights |
| [Bosses](bosses.md) | type, subtype and biome of each boss, and how we know |
| [Fewer rules](fewer-rules.md) | what a rotation loses when it gets shorter |

## How it was compared

**With wowsims.** The same character goes through both simulators: first the default ones, then characters with random gear, talents, race and fight length, then every item with an effect, every talent and every consumable by itself. The differences given are the DPS of this simulator against theirs. The tests repeat part of this on every change, against `classes/*/data/reference.json`, which holds results of the newest wowsims release. `feralsim rogue verify` compares a class with that release on your own computer.

Characters in items with random suffixes: 60 character sheets are identical in both, DPS within 0.15%.

**With real fights.** Ranked kills from Warcraft Logs, December 2026. Each was simulated with the player's own gear, talents and fight length. Rankings hold each player's best kill, so they show how good evenings go. Only totals are kept here, no logs and no names. How Warcraft Logs numbers Forever's talents was learned from [Comparity](https://github.com/Nibbelz/Comparity).

## When we differ from wowsims

Agreeing with wowsims is the goal. Where wowsims has a bug, or something here is closer to the game, we differ and say so on the page of the class. The differences known today are small simplifications on our side, and they are listed there.
