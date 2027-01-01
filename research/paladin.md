# Retribution paladin

[All research](README.md)

## Compared with wowsims

Version 1.0.174:

- The two builds in their default gear: 901.1 against 901.6, and 846.2 against 845.4. With all consumables, or against undead, up to 0.3% apart.
- 40 characters with random gear, talents, race and fight length: 0.25% on average, 1.2% at most. The largest ones are builds with little mana, where one cast more or less counts.
- 74 items with effects, one at a time: within 0.5%.
- 63 sets with all their pieces: within 0.2%, except four that no raider wears (Bloodmail Regalia 0.5%, Defias Enforcer's Garb 1.0%, Green Dragon Mail 1.2%, The Gladiator 1.4%).
- Consumables one at a time: within 0.4 DPS, except the grenade (2.4 less here) and Dragonbreath Chili (1.5 less).

The engine that plays sixteen fights at a time and the one that rolls every hit agree within 0.1% for the builds, 0.16% for 120 random characters with random mistakes, and 0.3% for every item.

Not modelled, besides what the [readme](../README.md#what-it-isnt) lists: healing and Holy Wrath, items that only work in one zone, the second use that Rumination can give a cast, and changing to the Manual Crowd Pummeler.

## Builds and rotations

Retribution with a two-hander, or a one-hander and shield: all five seals, both of its builds (Unsealed Wrath, and Holy Shock with 25 points in Holy), and spell power, which works on more than half of its damage.

- Seal of Command and Seal of Righteousness take turns with Unsealed Wrath: every landed swing stores a copy of its seal, up to three, and the next swing under another seal uses them up. The page shows them as *(Echo)*.
- *You keep on the boss*, under *Fight and buffs*, is your judgement: the Crusader (the default), Wisdom, Light or none. Its seal goes up before the pull, and Holy Strike and swings keep it on the boss.
- The fight starts 25 yards away, as in wowsims: Judgement comes first, then the run in. This can be switched off.
- Mana counts: the five second rule, Judgement of Wisdom, Sanctified Judgement, potions and runes.
- The best cycle is three swings under Seal of Command and one under Seal of Righteousness, as wowsims and the guides say for slow weapons. For faster ones some guides recommend two or three swings under Seal of Righteousness and one under Seal of Command. The simulator finds the first cycle ahead for every two-hander with a speed of 2.2 or slower, and about level at 2.0 to 2.1. Only one-handers of 1.6 or faster want the other one.
- At 180 s in wowsims' best Phase 1 set, with raid buffs and no consumables: Unsealed Wrath 907 (tuned), 901 (Adaptive), 895 (Method), 885 (Icy Veins), 803 with one seal all the time; Holy Shock in the same gear 854, 835, not made for it, 840, 852. The lists are our reading of each guide.
- The tuned lists were found by the simulator and are short. The one for Unsealed Wrath has eight rules that matter.

## What real paladins do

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

Why more than 100%, where cat reaches about 100%:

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
