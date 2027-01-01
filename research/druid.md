# Feral druid

[All research](README.md)

## Compared with wowsims

- Default cat: 853.5 against 852.7.
- 40 characters with random gear, randomly learned talents, race and fight length: 0.08% apart on average, 0.25% at most, with up to 0.2% of that being noise in the reference.
- 219 items with special effects, one at a time: 214 agree within 0.3%. The other five are four trinkets that summon a pet, which are not modelled and say so in the item list, and Barbaric Belt, whose rage use the reference presses and this one does not. The 32 below item level 40, such as Manual Crowd Pummeler and Idol of Shifting Tides, agree within 0.6%.
- Talents: all 52 one at a time, and every rank in between of the 20 that change a cat's damage. All agree; the other 32 change nothing in either simulator.
- Buffs and consumables: what each one adds or costs, within about 1 DPS, and all 174 pairs tried for what stacks. Juju Flurry could not be compared, because wowsims' rotation never uses it.
- Weapon enchant procs, all set bonuses, boss types, boss armor and fighting from the front were checked the same way.
- Explosives and the Manual Crowd Pummeler at the pull: within 1 DPS of what they add in wowsims, from 60 to 300 s, except SAF-T Clever Dynamite over 60 s, which adds 1.6 DPS less here.
- Weapon and trinket effects that count against one type of creature or in one biome: see [bosses](bosses.md).
- Bleeds set off Bolt's Charged Eyeball too. For cat that is rounded into its chance on hits, 14.9% in place of 11.3%.

## Rotations

At 180 s with the default gear and the Shred build: Tuned Shred 859.8, Conquest Capped 857.1, Method's Shred list 855.6, wowsims Adaptive 853.6, wowtbc.gg 852.4, Wowhead 846.8, a bare Shred and bleeds list 840.7. The Claw build is about 50 DPS behind with either list that supports it.
The lists are our reading of each guide, written in this simulator's language. They live in `classes/druid/data/rotations`.

*Open with the Manual Crowd Pummeler* wears it for the first 30 s, for its 50% attack speed, and then changes to the weapon in the gear, which takes 1.5 s. It has Superior Impact on it, and costs a good deal of attack power, because its own damage is low.

How much a shorter rotation costs: [fewer rules](fewer-rules.md).

## What real cats do

890 ranked kills from Warcraft Logs (nine bosses, about 100 each, December 2026), each simulated with the player's own gear, talents and fight length.

| Boss | Fights | Real DPS of the median player, against the simulated |
|---|---|---|
| Bandalar | 99 | 105% |
| Anara Chillwind | 89 | 103% |
| Ancient of Decay | 100 | 101% |
| Old Gloomlurker | 100 | 100% |
| Sylvestris Dusksong | 100 | 96% |
| Kathris the Haunted | 99 | 94% |
| Gharalis the Abyssal | 100 | 87% |
| Onyxia | 100 | 85% |
| Time-Lost Battalion | 100 | 84% |

Three fights are missing, because their talents could not be read. On bosses that stand still the damage of each ability agrees as well: on Ancient of Decay, Shred and Rip do what the simulator says, white hits 4% more, and Rake 7 to 11% more. On Gharalis, Onyxia and Time-Lost Battalion cat has to move and wait.

What they do:

- **Talents**: nearly all play the Shred build. 379 of the 887 take a second point in Nature's Reach, most of them instead of Feral Charge. With the best gear in the logs that is worth 12 DPS; the ready-made Shred build has both points, and two more in Furor instead of Feral Swiftness (1 DPS). The one with Feral Charge is there as well. 98 leave Leader of the Pack to another druid in the group, which costs nothing if there is one.
- **Mighty Rage Potion**: 750 drink it, 38 Major Frenzy Potion. For a cat it adds 1 to 2 DPS more, so the full raid set now has it.
- **Explosives**: 617 use them, 543 of these Goblin Sapper Charge. On the boss alone the sapper adds 6 DPS over 100 s and 3 over 180 s, SAF-T Clever Dynamite 8 and 7, both together 10 and 8.
- **Manual Crowd Pummeler**: 256 start with it and change weapons when its haste ends. In the logs they do about 50 DPS more than the others while it lasts, and 20 less in the first 10 s. In the simulator the opening adds 5 DPS over 100 s with the best weapons, 10 with The Unstoppable Force.
- **Flask**: 633 had Flask of Natural Aggression, which adds about 17 DPS and only works in Hyjal and the Barrow Deeps. The full raid set now has it.
- **Thistle Tea** is used in 831 fights, runes in fewer than 40.
- **Finishers**: 90% of all Rips have 5 combo points, 80% of all Bites too, at 65 energy in the middle. That is close to what the rotations here do.
- **What they lose**: they press Shifting Power every 9.5 s where 8.2 s would be possible, and spend a third of their Clearcasting on Rake, Rip or Bite.

What changed because of it: explosives and the Pummeler for cat, the third build, the potion and the flask, and logs that begin with the Pummeler are read as such. Before that, those fights looked 7% too good.

How far to trust it: rankings hold each player's best kill, so this is how good evenings go. The simulated character has every buff and consumable, the flask only if the player had it, and no explosives.
