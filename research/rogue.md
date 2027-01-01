# Rogue

[All research](README.md)

## Compared with wowsims

Version 1.0.167:

- The seven builds in the default gear: 0.15% apart at most.
- 16 characters with random gear, race and fight length: 0.4% at most, most of them within 0.15%.
- All 107 enchants, 23 kinds of weapon, and 107 talent changes, one at a time: within 0.5%, except one point less in Dirty Deeds, where wowsims' rotation stops using Ghostly Strike and this one does not.
- 134 items with effects and set bonuses from item level 55 up: within 0.4%, except the full Madcap's Outfit (0.6%) and the druid set Wildheart Raiment, whose bonus is not counted for a rogue.
- A gnome does up to 1.2% more or 0.5% less here, because Eureka! is used at once and not saved up for.

Not modelled, besides what the [readme](../README.md#what-it-isnt) lists: Expose Armor kept up in place of the warriors' Sunder Armor is possible in your own rotation, but not part of Adaptive; Riposte, Setup, Remorseless Attacks and Improved Kidney Shot do nothing here.

The engine that plays sixteen fights at a time and the one that rolls every hit agree within 0.05% for all builds, and within 0.2% for every item, talent and kind of fight that was compared.

## Builds and rotations

Both hands with their own weapons and enchants, all three trees, Stealth openers, and seven builds from wowsims (Combat with Sinister Strike, Backstab or Venom, Mutilate, Hemorrhage, and Death Mark with or without Slice and Dice).

- Poisons are set under *Fight and buffs*. *Automatic* puts Instant and Deadly Poison on the hand where they do more for the build.
- *Find the best* picks weapons that fit the talents, so that Mutilate is judged with two daggers and not with the swords you wear.
- The Adaptive rotation is wowsims' own, translated line by line. It picks its lines by your talents and weapons.
- The other rotations: our reading of Wowhead's Combat, Assassination and Subtlety guides, and four that this simulator tuned, one for each way to play. Every rotation is meant for its own talents; Adaptive and *Find the best* choose for you.
- At 180 s in good Phase 1 gear with full buffs and consumables, with the builds of wowsims: Combat with Sinister Strike 1188 (tuned), 1142 (Adaptive), 1132 (Wowhead); Venom 1213, 1154, 1150; Mutilate 1155, 1151, 1143; Hemorrhage 1211, 1202, 1175; Death Mark 1306, 1289, 1252. The tuned Combat list gains by using Eviscerate from one combo point on, because with Flawless Execution it costs only 20 energy, half a Sinister Strike, and Ruthlessness gives the point back in 6 of 10 cases. wowsims' own simulator agrees (Sinister Strike 977 to 1014, Venom 995 to 1051 with its preset gear). Players who react slowly or make many mistakes gain nothing from it.
- The talent presets are the best builds that this simulator finds for each way to play, mostly wowsims' with two to six points moved. Combat gains 5 DPS with Sinister Strike and 10 with Venom by taking Blood Splatter and more Vile Poisons instead of Cold Blood and Vigor; Hemorrhage and Backstab gain 2. Mutilate gains up to 8 with 2 of 3 points in Improved Slice and Dice and the second one in Vigor, but loses 2 to 4 in the very best gear. Death Mark is best as wowsims has it.
- The best off-hand depends on the build. Quel'Shalla beats Rumination by 5 to 7 DPS for Death Mark and Hemorrhage, and by about 1 for Combat; with less hit from the other gear, Rumination is 2 to 3 ahead for Combat. wowsims gives the same differences. Extra attacks of the main hand can set off Windfury, those of the off hand cannot.
- Explosives (Goblin Sapper Charge, Dense Dynamite, SAF-T Clever Dynamite) are thrown when nothing else can be pressed. On one target they add 4 to 8 DPS over 180 s and 7 to 11 over 60 s. The player has to be able to use them: the first two need Engineering.

## What real rogues do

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
