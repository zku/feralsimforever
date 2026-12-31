# feralsim

A DPS simulator for WoW Forever: the feral druid (cat), the rogue and the retribution paladin. Rust engine, runs on your machine, opens in your browser.

**Try it without installing anything: [cat](https://zku.github.io/feralsimforever/), [rogue](https://zku.github.io/feralsimforever/rogue/), [paladin](https://zku.github.io/feralsimforever/paladin/).** The page runs the same engine inside your browser. It gives the same results, at about a quarter of the speed, and leaves out the comparison with real logs.

The program itself:

    cargo run --release          # builds, starts http://localhost:7373 and opens it

Needs Rust 1.90 or newer ([rustup.rs](https://rustup.rs)). The build targets the CPU it runs on, so build it on the machine you use it on.
Switch between the classes at the top of the page; each has its own address and keeps its own character.
`--port 8000` picks another port, `--no-open` keeps the browser closed.

## What it does

- **Gear**: pick a slot and every item shows its simulated DPS difference for your character.
- **Talents, Rotation, Fight and buffs**: every change is simulated at once. Beside each talent stands what its last point is worth, or what a first one would add.
- **Find the best**
  - Searches every item in the game: climbs to the best gear, enchants, talents and rotation, from a Shred and a Claw build, and can tune the rotation's numbers too. *Keep all* leaves every item as it is, to find the talents and rotation for the gear you wear.
  - *Must have*: talents, items, enchants or a minimum of a stat that every result has to have, such as 2 of 2 in Feral Swiftness or a speed enchant on the boots. The search finds the best of everything else around it.
  - *Items: only those on my list*: the same search for the items in your bags, or for choosing between a few. Every combination of them with what you wear is tried. Put items on the list with the + on the Gear tab, or paste a bag export of the addon.
- **The boss**: choose one of the 23 by its portrait, or set creature type, subtype and biomes by hand, and items that do more there count as such. See *The boss and the place*.
- **Raid**: what every boss drops that is better for you, and the best set for each boss from the items you own. See *The raid, boss by boss*.
- **What each buff and consumable is worth** on your character: on its tile, and ranked under *Buff values*.
- **Real logs**: feral rankings from Warcraft Logs, matched to your gear: how their DPS is spread, which talents they ran, and how much of the simulated DPS they reached.
- **An addon for the game**: your own rankings on the tooltip of every item. See *The addon for the game*.
- **Why is it better?** Any two characters side by side: which abilities gain or lose, how often each is used and what it hits for, and which uptimes, wasted resources and stats differ. See *Where the difference comes from*.
- **Watch it think**, beside a running search: every character it tries as a dot, the best one in the middle.
- **How well do you play?** Flawless, good, average or sloppy, or each mistake by itself: slow reactions, dead time after a button, Shifting Power late, bleeds noticed late or refreshed too early, wrong buttons. Every result, *Find the best* included, is then for a player like that. The rogue and the paladin have late cooldowns, Judgements and seals instead. *What mistakes cost* shows what to practise first. The levels are estimates, not measured from players; flawless is the default.
- **Make it easier**, on the Rotation tab: the same rotation with fewer rules to keep in mind. See *Rotations*.
- **Stat weights, breakdown, fight log.**
- Hover an item for its tooltip and what it does for you, or a talent for what one point more or less is worth.

Icons are loaded by your browser from Wowhead's image server. Without internet the frames stay empty and everything else works. About 400 of the newest items have no icon in the data and show a typical one of their kind.

*Import* takes the text of the [addon](#the-addon-for-the-game), of the [WowSims Exporter](https://www.curseforge.com/wow/addons/wowsimsexporter) addon or a wowsims JSON export, shows what is in it and lets you choose what to take over: everything, or only the items and enchants, so that soloing talents stay out. Items it does not know are named. The WowSims Exporter does not say which random suffix an item has ("of the Tiger"): Forever keeps it among the bonus ids of the item link. So the import asks for it, and remembers the answer for the next time. An item without its suffix is marked on the Gear tab. The addon's bag export goes on the list of items to compare. The item box takes any text with item ids or names.

## The druid

Its rotations, at 180 s with the default gear and the Shred build: Tuned Shred 859.8, Conquest Capped 857.1, Method's Shred list 855.6, wowsims Adaptive 853.6, wowtbc.gg 852.4, Wowhead 846.8, a bare Shred and bleeds list 840.7. The Claw build is about 50 DPS behind with either list that supports it.
The lists are my reading of each guide, written in this simulator's language. They live in `classes/druid/data/rotations`.

How well it agrees with wowsims:

- Default cat: 853.5 against 852.7.
- 40 characters with random gear, randomly learned talents, race and fight length: 0.08% apart on average, 0.25% at most, with up to 0.2% of that being noise in the reference.
- 219 items with special effects, one at a time: 214 agree within 0.3%. The other five are four trinkets that summon a pet, which are not modelled and say so in the item list, and Barbaric Belt, whose rage use the reference presses and this one does not. The 32 below item level 40, such as Manual Crowd Pummeler and Idol of Shifting Tides, agree within 0.6%.
- Talents: all 52 one at a time, and every rank in between of the 20 that change a cat's damage. All agree; the other 32 change nothing in either simulator.
- Buffs and consumables: what each one adds or costs, within about 1 DPS, and all 174 pairs tried for what stacks. Juju Flurry could not be compared, because wowsims' rotation never uses it.
- Weapon enchant procs, all set bonuses, boss types, boss armor and fighting from the front were checked the same way.
- Explosives and the Manual Crowd Pummeler at the pull: within 1 DPS of what they add in wowsims, from 60 to 300 s, except SAF-T Clever Dynamite over 60 s, which adds 1.6 DPS less here.

*Open with the Manual Crowd Pummeler* wears it for the first 30 s, for its 50% attack speed, and then changes to the weapon in the gear, which takes 1.5 s. It has Superior Impact on it, and costs a good deal of attack power, because its own damage is low.

### What real cats do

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

Three fights are missing, because their talents could not be read. On bosses that stand still the damage of each ability agrees as well: on Ancient of Decay, Shred and Rip do what the simulator says, white hits 4% more, and Rake 7 to 11% more. On Gharalis, Onyxia and Time-Lost Battalion the cat has to move and wait.

What they do:

- **Talents**: nearly all play the Shred build. 379 of the 887 take a second point in Nature's Reach, most of them instead of Feral Charge. With the best gear in the logs that is worth 12 DPS; it is now one of the ready-made builds. 98 leave Leader of the Pack to another druid in the group, which costs nothing if there is one.
- **Mighty Rage Potion**: 750 drink it, 38 Major Frenzy Potion. For a cat it adds 1 to 2 DPS more, so the full raid set now has it.
- **Explosives**: 617 use them, 543 of these Goblin Sapper Charge. On the boss alone the sapper adds 6 DPS over 100 s and 3 over 180 s, SAF-T Clever Dynamite 8 and 7, both together 10 and 8.
- **Manual Crowd Pummeler**: 256 start with it and change weapons when its haste ends. In the logs they do about 50 DPS more than the others while it lasts, and 20 less in the first 10 s. In the simulator the opening adds 5 DPS over 100 s with the best weapons, 10 with The Unstoppable Force.
- **Flask**: 633 had Flask of Natural Aggression, which adds about 17 DPS and only works in Hyjal and the Barrow Deeps. The full raid set now has it.
- **Thistle Tea** is used in 831 fights, runes in fewer than 40.
- **Finishers**: 90% of all Rips have 5 combo points, 80% of all Bites too, at 65 energy in the middle. That is close to what the rotations here do.
- **What they lose**: they press Shifting Power every 9.5 s where 8.2 s would be possible, and spend a third of their Clearcasting on Rake, Rip or Bite.

What changed because of it: explosives and the Pummeler for the cat, the third build, the potion and the flask, and logs that begin with the Pummeler are read as such. Before that, those fights looked 7% too good.

How far to trust it: rankings hold each player's best kill, so this is how good evenings go. The simulated character has every buff and consumable, the flask only if the player had it, and no explosives.

## The rogue

Both hands with their own weapons and enchants, all three trees, Stealth openers, and seven builds from wowsims (Combat with Sinister Strike, Backstab or Venom, Mutilate, Hemorrhage, and Death Mark with or without Slice and Dice).

- Poisons are set under *Fight and buffs*. *Automatic* puts Instant and Deadly Poison on the hand where they do more for the build.
- *Find the best* picks weapons that fit the talents, so that Mutilate is judged with two daggers and not with the swords you wear.
- The Adaptive rotation is wowsims' own, translated line by line. It picks its lines by your talents and weapons.
- The other rotations: my reading of Wowhead's Combat, Assassination and Subtlety guides, and four that this simulator tuned, one for each way to play. Every rotation is meant for its own talents; Adaptive and *Find the best* choose for you.
- At 180 s in good Phase 1 gear with full buffs and consumables: Combat with Sinister Strike 1188 (tuned), 1142 (Adaptive), 1132 (Wowhead); Venom 1213, 1154, 1150; Mutilate 1155, 1151, 1143; Hemorrhage 1211, 1202, 1175; Death Mark 1306, 1289, 1252. The tuned Combat list gains by using Eviscerate from one combo point on, because with Flawless Execution it costs only 20 energy, half a Sinister Strike, and Ruthlessness gives the point back in 6 of 10 cases. wowsims' own simulator agrees (Sinister Strike 977 to 1014, Venom 995 to 1051 with its preset gear). Players who react slowly or make many mistakes gain nothing from it.
- The best off-hand depends on the build. Quel'Shalla beats Rumination by 5 to 7 DPS for Death Mark and Hemorrhage, and by about 1 for Combat; with less hit from the other gear, Rumination is 2 to 3 ahead for Combat. wowsims gives the same differences. Extra attacks of the main hand can set off Windfury, those of the off hand cannot.
- Explosives (Goblin Sapper Charge, Dense Dynamite, SAF-T Clever Dynamite) are thrown when nothing else can be pressed. On one target they add 4 to 8 DPS over 180 s and 7 to 11 over 60 s. The player has to be able to use them: the first two need Engineering.
- It was compared with 889 real fights, see *What real rogues do* below.
- It has an engine of its own (`classes/rogue/src/engine.rs`), which plays sixteen fights at a time like the cat's (`classes/rogue/src/lanes.rs`): about 100,000 fights a second on one core. The cat does about 175,000, because a rogue has two weapons, poisons and extra attacks to look after. The two rogue engines agree within 0.05% for all builds and within 0.2% for every item, talent and kind of fight that was compared.

How well it agrees with wowsims (version 1.0.167):

- The seven builds in the default gear: 0.15% apart at most.
- 16 characters with random gear, race and fight length: 0.4% at most, most of them within 0.15%.
- All 107 enchants, 23 kinds of weapon, and 107 talent changes, one at a time: within 0.5%, except one point less in Dirty Deeds, where wowsims' rotation stops using Ghostly Strike and this one does not.
- 134 items with effects and set bonuses from item level 55 up: within 0.4%, except the full Madcap's Outfit (0.6%) and the druid set Wildheart Raiment, whose bonus is not counted for a rogue.
- A gnome does up to 1.2% more or 0.5% less here, because Eureka! is used at once and not saved up for.

Not modelled besides what is listed below: Expose Armor kept up in place of the warriors' Sunder Armor is possible in your own rotation, but not part of Adaptive; Riposte, Setup, Remorseless Attacks and Improved Kidney Shot do nothing here.

### What real rogues do

889 ranked kills from Warcraft Logs (Onyxia, Bandalar and Old Gloomlurker, about 300 for each tree, December 2026), each simulated with the player's own gear, talents and fight length.

| Build | Fights | Real DPS of the median player, against the simulated |
|---|---|---|
| Death Mark | 288 | 105% |
| Mutilate with Venom and Seal Fate | 277 | 101% |
| Combat with Venom | 216 | 102% |
| Combat with Adrenaline Rush | 84 | 104% |
| Hemorrhage with Seal Fate | 18 | 97% |

The other 6 fights had other talents.

What they do in the fight:

- **They follow the guides.** Mutilate uses Eviscerate at 3 to 4 combo points, Combat at 5. Death Mark builds use Death Mark and Rupture at 4 to 5 and leave Slice and Dice out. The others press Slice and Dice with 1 to 3 points. Button presses per minute, the share of each ability, and hits, crits and glancing blows are close to the simulated ones.
- **Nobody plays Backstab**, and no common build is missing from the presets. The most common talents are those of the presets.
- **Combat players save up 5 combo points**, while the simulator recommends Eviscerate from 1 point on. The hits in the logs support the idea (about 409 damage with 1 point and 1,536 with 5, after armor, and Ruthlessness gives the point back about 60% of the time), but no raid has shown it yet.
- **Explosives are common**: 570 of the 889 use Goblin Sapper Charge, 410 Dense Dynamite, 63 SAF-T Clever Dynamite. Much of what they do is damage to adds. On the boss alone they are worth 4 to 8 DPS over 180 s.
- **Items**: nobody wears an item or enchant that is marked here as not in the game yet. Elemental Sharpening Stones, Juju Power and Might, Elixir of the Mongoose, Major Frenzy Potion and the Natural flasks are all in real use.

What changed because of it: explosives were added, and four talents that were misread from logs (Flawless Execution, Lightning Reflexes, Relentless Strikes and Dual Wield Specialization) are now read correctly. Before that, Mutilate looked 20% too weak.

How far to trust it: rankings hold each player's best kill, so this is how good evenings go. Above 100% means that the fight added something, such as adds or a second target for Blade Flurry, which is not simulated. 18 Hemorrhage fights are too few to say much. The logs themselves are not kept here, only these totals.

## The paladin

Retribution with a two-hander, or a one-hander and shield: all five seals, both of its builds (Unsealed Wrath, and Holy Shock with 25 points in Holy), and spell power, which works on more than half of its damage.

- Seal of Command and Seal of Righteousness take turns with Unsealed Wrath: every landed swing stores a copy of its seal, up to three, and the next swing under another seal uses them up. The page shows them as *(Echo)*.
- *You keep on the boss*, under *Fight and buffs*, is your judgement: the Crusader (the default), Wisdom, Light or none. Its seal goes up before the pull, and Holy Strike and swings keep it on the boss.
- The fight starts 25 yards away, as in wowsims: Judgement comes first, then the run in. This can be switched off.
- Mana counts: the five second rule, Judgement of Wisdom, Sanctified Judgement, potions and runes.
- The best cycle is three swings under Seal of Command and one under Seal of Righteousness, as wowsims and the guides say for slow weapons. For faster ones some guides recommend two or three swings under Seal of Righteousness and one under Seal of Command. The simulator finds the first cycle ahead for every two-hander with a speed of 2.2 or slower, and about level at 2.0 to 2.1. Only one-handers of 1.6 or faster want the other one.
- At 180 s in wowsims' best Phase 1 set, with raid buffs and no consumables: Unsealed Wrath 907 (tuned), 901 (Adaptive), 895 (Method), 885 (Icy Veins), 803 with one seal all the time; Holy Shock in the same gear 854, 835, not made for it, 840, 852. The lists are my reading of each guide.
- The tuned lists were found by the simulator and are short. The one for Unsealed Wrath has eight rules that matter.

How well it agrees with wowsims (version 1.0.174):

- The two builds in their default gear: 901.1 against 901.6, and 846.2 against 845.4. With all consumables, or against undead, up to 0.3% apart.
- 40 characters with random gear, talents, race and fight length: 0.25% on average, 1.2% at most. The largest ones are builds with little mana, where one cast more or less counts.
- 74 items with effects, one at a time: within 0.5%.
- 63 sets with all their pieces: within 0.2%, except four that no raider wears (Bloodmail Regalia 0.5%, Defias Enforcer's Garb 1.0%, Green Dragon Mail 1.2%, The Gladiator 1.4%).
- Consumables one at a time: within 0.4 DPS, except the grenade (2.4 less here) and Dragonbreath Chili (1.5 less).

One core simulates about 113,000 fights a second, sixteen at a time. The two paladin engines agree within 0.1% for the builds, 0.16% for 120 random characters with random mistakes, and 0.3% for every item.

Not modelled besides what is listed below: healing and Holy Wrath, items that only work in one zone, the second use that Rumination can give a cast, and changing to the Manual Crowd Pummeler.

### What real paladins do

885 ranked Retribution kills from Warcraft Logs (nine bosses, about 100 each, December 2026). The 839 with Unsealed Wrath were simulated with the player's own gear, talents and fight length, and with the buffs and consumables that the log shows.

| Boss | Fights | Real DPS of the median player, against the simulated |
|---|---|---|
| Bandalar | 93 | 139% |
| Old Gloomlurker | 95 | 126% |
| Kathris the Haunted | 91 | 121% |
| Ancient of Decay | 99 | 115% |
| Anara Chillwind | 88 | 112% |
| Sylvestris Dusksong | 97 | 111% |
| Gharalis the Abyssal | 88 | 107% |
| Onyxia | 91 | 106% |
| Time-Lost Battalion | 97 | 99% |

Why more than 100%, where the cat reaches about 100%:

- **Luck.** Rankings hold the best kills out of a great many, and a paladin's damage varies more than a cat's: one fight of 76 s lands 9% above or below the average as a rule. On Ancient of Decay and Anara Chillwind, which have no other targets, the median ranked kill is 1.5 to 1.7 of these spreads above the simulated average. Those players had about a quarter more Seal of Command and Windfury hits than average. In the longest fights the difference is smallest.
- **Other targets.** Consecration hits everything around, and 40% of all damage went to something other than the boss. Only the boss is simulated.
- **Not bigger hits.** Hits of the same ability are 1 to 4% bigger than simulated on most bosses. Gharalis takes about 20% more Holy damage than other bosses.

What the logs confirm: Seal of Command answers 40% of landed swings with a weapon of speed 3.6, which is 7 times a minute. Windfury answers 21% of Holy Strikes and Judgements of Command, and none of 2,825 Judgements of Righteousness and Hammers of Wrath. Stored copies of Seal of Righteousness always hit: 1, 2 or 3 copies gave as many hits in 2,793 of 2,802 cases.

What players do:

- **They change seals as the simulator recommends**: 92% of the changes to Seal of Righteousness come with 3 stored copies, and 84% go back after one landed swing.
- 95% play Unsealed Wrath, most of them with the talents of the preset. The 42 with Holy Shock do as well as the others on the same bosses.
- Judgement is pressed every 8.0 s at the median, right as it is ready, Holy Strike nearly so. Consecration comes 5 to 6 times a minute, where 7 would be possible.
- 79% wear at least four pieces of the Soulforge set for its spell power.
- 99% have the Flask of Supreme Power, 94% the Greater Arcane Elixir, 93% the Elixir of the Mongoose, 93% spell power food. Only 1% drink the Elixir of Holy Power as well, which adds about 14 DPS.
- 63% drink a Major Spellblasting Potion. The Major Frenzy Potion adds about 1 DPS more, and from three minutes on a Mana Potion adds more than either.

What changed because of it: the effect of four Soulforge pieces was missing (65 spell power for 10 s, set off by swings and spells; about 1% DPS), and two talents that were misread from logs (Divine Strength and Turn Evil) are now read correctly. While at it, the Arathi Basin leather sets got their 1% crit, for the druid and the rogue too.

The logs themselves are not kept here, only these totals.

## Rotations

The Rotation tab shows the list in plain words beside its text, with your talents and costs filled in and the lines that can never apply in grey, with the reason. Rotations saved with the shorter names of earlier versions (`left`, `last_rake`, `funded`, ...) are translated when they are loaded.

### Fewer rules

*Make it easier* looks for the best rotation with every number of rules, for the character as it is: gear, talents, buffs, fight length. It starts from yours and from the best of the others, and takes out what does nothing for this character. Then it leaves out whatever costs the least DPS for how hard it is to remember: a rule, a condition, or one of two ways to meet it. The numbers are set again for each length, to values that are easy to keep in mind.

It pays more than one would think. The default cat in full raid buffs, over 180 s:

| Rules | Played flawlessly | By an average player |
|---|---|---|
| Tuned Shred, the 15 that apply | 1022 | 975 |
| 10 | 1021 | 977 |
| 9 | 1020 | 976 |
| 8 | 1017 | 973 |
| 7 | 1012 | 969 |
| 6 | 994 | 953 |
| 5 | 978 | 938 |

The search itself plays like a good player with a few mistakes, because some short lists only work for a machine. Both columns are then played as they say. The lists are made for one length of fight, but do not depend much on it: the 9 rules above, played flawlessly, lose 3 DPS at 80 s and 10 at 300 s. That fewer rules also mean fewer mistakes is not counted.

## Accuracy

wowsims/forever is the reference; the differences given for each class are the DPS of this simulator against it.

The tests repeat part of this against `classes/*/data/reference.json`.

wowsims itself is a model of the game. Where it is wrong, this is wrong too.

Items with random suffixes: the character sheets of 60 characters wearing them are identical in both, DPS within 0.15%.

Characters that cannot exist (a talent build that cannot be learned, an item in the wrong slot, a unique item twice) are refused with the reason, by the importer, the simulator and the searches.

## Speed

One core of a 2.1 GHz Xeon, wowsims' default cat, 180 s fight:

| | fights per second | spread of one fight |
|---|---|---|
| feralsim, comparisons (AVX-512) | 182,000 | 15.5 DPS |
| feralsim, comparisons (AVX2) | 121,000 | 15.5 DPS |
| feralsim, every hit rolled | 50,000 | 29.2 DPS |
| wowsims/forever, native Go | 1,015 | 29 DPS |
| WarlockSIM, Node, its own warlock builds | 1,350 | not comparable |

That is 180 times the fights, and each fight says 3.5 times as much, because hits that do not change the course of the fight (white crits, bleed ticks that crit, high or low damage rolls) count with their expected damage. For the same error bar it is about 640 times faster than wowsims.

On the two cores of that machine, 59,049 gear combinations are ranked in 2.7 s, and the search over the whole phase 1 item list with talents and rotations takes about 20 s, 45 s when it also tunes the rotation's numbers.

Why it is fast:

- Sixteen fights run in lockstep, one per SIMD lane (`classes/*/src/lanes.rs`). No branches per fight; rare events go through a slow path.
- A rotation is compiled to a table of ranges. One pass finds the action to press and, when there is none, the moment one opens, so idle time is skipped.
- Bleeds are paid out when something about them changes, not tick by tick.
- All candidates play the same fights with the same luck. Two sets are compared by their paired difference, whose error is about 0.02 DPS after 16,000 fights.
- Hopeless candidates are dropped after 16 fights, the rest get four times as many each round.

## Real logs

The tab asks once for a Warcraft Logs API client ID and secret, which are free: create a client at <https://www.warcraftlogs.com/api/clients/> and opt in to the new API limits at <https://forever.warcraftlogs.com/profile>. Key and parses stay on your computer, in `%APPDATA%\feralsim` on Windows and `~/.config/feralsim` elsewhere. Requests go through the `curl` that Windows, macOS and Linux bring along.

- Every parse is simulated with its own gear, enchants, talents and fight length, and with your race, buffs, consumables, fight settings and rotation (or Adaptive, whichever does more), because rankings do not say what each raid had. Suffixes of random items ("of the Tiger") are not in the rankings, so those items are simulated without them.
- Expect real DPS below the simulated: moving, target swaps, late buffs and lag are not simulated. Above 100% means the fight itself adds damage.
- Rankings hold the best kill of each player, so they are better than an average evening.
- The format was taken from the API's schema and from open source tools that read Forever logs, and tested against a stand-in, not against the live site. `sample.json` in that folder keeps the start of the first answer, without names, in case something does not fit.

## The addon for the game

`addon/FeralSim` shows on every item in the game how much DPS it would add for you, and where it ranks: in your bags, on the boss, in a loot roll, or behind a link in the chat.

```
feralsim                     +6.2 DPS
2nd of 175            yours is 9th
```

1. Put the folder `FeralSim` into `Interface/AddOns` of the game, from here or from [FeralSim.zip](https://zku.github.io/feralsimforever/FeralSim.zip). `/feralsim` or the button under the character window opens it.
2. *Export* gives your gear, enchants, random suffixes and talents as text. Paste it into *Import* on the web page.
3. Look over rotation, buffs and fight there, then press *Export* and *Rank every item*. It tries every item of Phase 1 from item level 50 in every slot, with the enchant you have there: 256 fights each, 1,024 for the 40 best of a slot and what you wear, and 4,096 for the 14 best. A number far down the list can be off by about half a DPS, the leaders by 0.2.
4. *Import* in the addon takes the text, 45 to 65 kB.

The window has the ranked list of every slot, with where each item comes from, a search by item, boss or place, and a switch that leaves out the rewards of the PvP ranks.

**For each boss**: *Bosses* in the window has the sets from the tab *Raid* of the web page. When you target a boss outside of combat and have something better for him in your bags, a small window says what, and puts it on with a click. *Not now* keeps it quiet about that boss until you log in again. *Export* has what is in your bags, not in the bank, and *Import* on the web page offers to put it on your list.

- The addon simulates nothing, it only sorts. It always compares with what you wear at the moment. When that is no longer what you exported, the numbers are "about" right: a new item mostly shifts the others by less than 1 DPS, but breaking a set or losing hit can shift some by 6 to 20. The window says how many items have changed; export again when you can.
- Rings and trinkets are one list, compared with the weaker of your two. A one-hander of a rogue has a line for each hand.
- Random suffixes that are never the best choice are not tried. Such an item says "at most", which is the number of its best suffix.
- The last rankings you imported are kept for each character, until you import others.
- It uses the font Expressway if one of your addons provides it, else the narrow font of the game.
- The way to read talents comes from the WowSims Exporter (MIT licence).

`lua5.1 addon/test.lua <rankings>` and `lua5.1 addon/test_raid.lua <sets>` run the addon outside of the game with texts from the web page; `addon/wow.lua` stands in for the game.

## The boss and the place

Some items are better against one kind of creature or in one kind of place: Hand of Justice gives three times as many extra attacks against dwarves, Heart of Wyrmthalak three times the damage against orcs, Cleansed Vilebranch Medallion 28 attack power more in forests. *Fight and buffs* has the bosses of Hyjal Summit, the Barrow Deeps and Onyxia's Lair, and choosing one sets three things, which can also be set by hand:

- **Type**: beast, demon, dragonkin, elemental, giant, humanoid, mechanical or undead.
- **Subtype**: one of 20 kinds, such as orc, dwarf, elf, plant, winged or aquatic.
- **Biomes**: forest and grassland, mountainous, snowy, desert, swamp, wasteland, haunted, cavernous, volcanic, stronghold or city. A room can be several, and those of the whole raid count in every room. Day, night and standing in water are extra, since they are not part of a boss.

The page says which of your items are stronger there, and every ranking counts it, the one for the addon too. With nothing set, none of these bonuses count.

Where it comes from: items, rooms and their biomes are in the game files that wowsims/forever publishes. Where and how much more an effect does is read from its text in the game, so new items come with the data updates. Types and subtypes of the bosses are from guides and from real logs, by what the bonuses did there. Not certain is the room of Umbrinoth. Bandalar, a Keeper of the Grove, is no plant: in real logs Rotcleaver, three times as strong against plants, hits him for a median of 143 (49 hits), as it does Onyxia (140), and the Ancient of Decay for 426. Nor is he an elf: Prism of Duality, three times as strong against elves, hits him for a median of 147 (19 hits), and Anara Chillwind, a night elf, for 468 (11 hits). Time-Lost Battalion is three bosses of different types, so it sets none. The portraits are loaded from the picture server of Warcraft Logs; without them each boss shows its first letter.

Compared with wowsims, with and without the right enemy or place, in 18 cases from the medallion to a sword that wants snow: the gains differ by at most 1.1 DPS. One effect is rounded off: bleeds set off Bolt's Charged Eyeball too, and for the druid that is part of its chance on hits, 14.9% in place of 11.3%.

## The raid, boss by boss

The tab *Raid* shows the 23 bosses with their items above them, as high as the DPS they add.

- **Loot by boss**: everything the raids drop is tried on your character, 512 fights each and 4,096 for what comes close to what you wear. Below each boss stands how many drops are better. *I have it* wears an item and keeps the old one on your list. Who drops what is from the data of wowsims/forever; Sonya Darkhallow's loot is in the Cache of the Warden there, Del'lynar Songwood's in Del'lynar's Effects.
- **What to wear**: takes what you wear and the items on your list, and first finds the best set for a fight without type and biome, one swap after the other. It starts from what you wear and from every set bonus you could put together. From there it does the same for every boss, and takes back what is worth less than 1 DPS there. Items from the list are tried with the enchant you wear in that slot.

*Copy for the addon* takes the sets into the game.

## Where the difference comes from

A number like +12 DPS does not say why. This table does: it plays both characters for up to 200,000 fights each, with the same luck, and splits the difference by ability. It opens from

- *Why?* beside the difference your last change made, on the right of every tab,
- *Why?* beside each result of *Find the best*,
- *Compare* beside the breakdown, against another rotation, other talents or a character you saved,
- *Compare* beside a parse in *Real logs*.

One sentence names what gains and what loses most, and whether that is because it is used more often or hits harder. Below it every ability has its DPS on both sides, how often it is used and what one use does. Differences too small to be sure of are added up in one line, so the lines always add up to the total. Then follow uptimes, procs, wasted resources and stats, only those that differ. *Use the other* takes the other character over.

## The search in 3D

*Watch it think* draws every character the search tries. The 3D code is only fetched when that view is opened, and the search records what it tries only while somebody watches: over eight searches there was no measurable difference (2.38 microseconds per fight without, 2.37 with).

To change it: `cd ui/src && npm install && npm run build`, then build the program again.

## Staying up to date

wowsims/forever checks the game for hotfixes every hour and publishes its data on GitHub. This program looks there at every start and every three hours, fetches what changed and swaps it in: items, enchants, sets, consumables, tooltips, and the numbers of each class's abilities, talents and raid buffs. *Game data* at the top right shows when that happened and what changed, and has the switch for it.

- New data is tried before it is used. If a file cannot be read, a spell is gone, or the default cat suddenly does half or double, the old data stays and the panel says why.
- *Compare with wowsims* downloads the newest release of their command-line program and simulates your character and eleven others in both. On 27 December 2026 the largest difference was 0.12%.
- What an update cannot do is change how something works: a new talent, a new kind of effect, a reworked ability. The panel lists changes this program does not read, and the comparison shows whether they matter. Then the code has to follow. About 30 items have effects written by hand (`data/by_hand.json`); changes to those are listed the same way.

`feralsim convert <wowsims checkout>` makes the built-in data anew.

## Not modelled

More than one target (so no second target for Blade Flurry), pets from trinkets, weapon swapping (except for the druid's Manual Crowd Pummeler at the pull), threat, and anything the boss does to you.

## Files

    classes/druid/       everything that is particular to the druid; classes/rogue/ and classes/paladin/ are the same for those:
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
    tools/oracle.go      the program that made the reference results

The shared files are compiled once for every class, against that class's own files (`classes/*/src/lib.rs`). So the compiler sees one class at a time, and none pays for the others in speed.

To add a class: a folder in `classes/` with the files above, a line in `src/classes.rs`, `Cargo.toml` and `web/Cargo.toml`, and its name in `src/server.rs`, `web/src/lib.rs`, `web/build.mjs` and the two workflows.

Command line: `feralsim bench [fights] [setup.json]`, `feralsim rotations [setup.json]`, `feralsim tune rotation.apl [setup.json]`, `feralsim update`, `feralsim verify [setup.json]`. With a class in front, such as `feralsim rogue verify`, they work on that class; without one, on the druid.

## Credits

How Warcraft Logs numbers Forever's talents was learned from [Comparity](https://github.com/Nibbelz/Comparity). Game data and mechanics come from [wowsims/forever](https://github.com/wowsims/forever), MIT licensed, see `LICENSE-wowsims`. No code was taken from it or from [WarlockSIM](https://github.com/XNWLK/WarlockSIM). The 3D views use [three.js](https://threejs.org), MIT licensed, see `LICENSE-three`.

## Starting over

`Reset` at the top puts the whole character back to the defaults, or only its buffs, consumables and fight, and can be undone until the page is reloaded. The page keeps your last character between versions. Find the best does not change consumables or buffs.

## Consumables

Food and drinks give one buff (Well Fed), so only one of them counts; Dragonbreath Chili goes beside it. For each stat the strongest elixir, scroll or Juju counts. Explosives are thrown when nothing else can be pressed, in Cat Form too. Weapon oils are not simulated.

## Enchants in Find the best

Enchants that another one beats in every stat are dropped first; about one to twelve per slot remain. Items and enchants are then changed one at a time, and what came close is tried in every combination. On three characters this found the same enchants as simulating all 54,000 to 415,000 combinations. Phase 1 or all phases can be chosen, and enchants can be left alone.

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

## Licence

MIT, see `LICENSE`. The parts from others are listed above.

Not affiliated with or endorsed by Blizzard Entertainment.
