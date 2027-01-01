# Fewer rules

[All research](README.md)

The cat rotation with the most DPS here has 15 rules. With 9 it does 1,020 DPS in place of 1,022. This is what changes:

| | Tuned Shred, 15 rules, **1,022 DPS** | 9 rules, **1,020 DPS** |
|---|---|---|
| **Ravage** | in Prowl | the same |
| **Faerie Fire** | not on the boss | the same |
| **Ferocious Bite** | the boss dies within 1.5 s, 2+ combo points | *gone* |
| **Ferocious Bite** | one of these four:<br>5 points, Rip 3+ s left, 70+ energy<br>5 points, Rip 3+ s left, 38+ energy with Clearcasting<br>4+ points, Rip 5+ s left, 72+ energy<br>4+ points, Rip 5+ s left, 45+ energy with Clearcasting | 4+ points, Rip 3+ s left, 55+ energy |
| **Shifting Power** | 53 energy or less | 55 energy or less |
| **Thistle Tea** | 15 energy or less | the same |
| **Demonic Rune** | 1,500+ mana missing, Thistle Tea on cooldown | *gone* |
| **Ferocious Bite** | the boss dies in less than 8 s, 4+ points | the same |
| **Shred** | Clearcasting is up | *gone* |
| **Rip** | not on the boss, 5 points, the boss lives 8+ s | not on the boss, 4+ points |
| **Rip** | not on the boss, 4+ points, the boss lives 8+ s, less than 48 energy | *gone* |
| **Rake** | not on the boss, the boss lives more than 3 s | the same |
| **Innervate** | less than 1,400 mana, 30 energy or less, no Clearcasting, the boss lives 15+ s | *gone* |
| **Shred** | fewer than 5 points | the same |
| **Shred** | 100+ energy | *gone* |

You press the first line that applies, from the top. That is 10 numbers to remember in place of 26, and one way to decide on a Bite in place of four. With the slips of an average player the short list is even 1 DPS ahead, 976 against 975.

<details><summary>Both as text, to paste into the Rotation tab</summary>

9 rules:

```
ravage
ff if ff.missing
bite if rip.remains >= 3 and energy >= 55 and cp >= 4
shift if energy <= 55
tea if energy <= 15
bite if fight.left < 8 and cp >= 4
rip if rip.missing and cp >= 4
rake if rake.missing and fight.left > 3
shred if cp <= 4
```

Tuned Shred, as it stands in the simulator. Two of its 17 lines do nothing for this character, a Mana Potion and a Claw from the front:

```
# Method's Shred list with its numbers set by this simulator's own search (Cat talents, default gear, 180 s).
let shift_max_energy = 53                   # Shifting Power at this much energy or less
let bite_energy_with_4 = 72                 # energy to Bite with 4 combo points
let bite_energy_with_5 = 70                 # energy to Bite with 5 combo points
let bite_energy_with_4_clearcasting = 45    # with 4 points while Clearcasting is up
let bite_energy_with_5_clearcasting = 38    # with 5 points while Clearcasting is up
let bite_min_rip_left = 3                   # Bite only while Rip still has this many seconds
let bite_min_rip_left_with_4 = 5            # the same with only 4 combo points
let rip_min_fight_left = 8                  # no new Rip when the boss dies sooner than this (s)
let rake_min_fight_left = 3                 # no new Rake when the boss dies sooner than this (s)
let final_bite_min_cp = 2                   # combo points for a last Bite before the boss dies
let final_bite_fight_left = 1.5             # the last Bite when the boss dies within this (s)
let rip_with_4_below_energy = 48            # Rip with 4 points if there is less energy than this
let shred_energy_with_5 = 100               # Shred even at 5 combo points from this much energy
let bite_ready = cp >= 5 and rip.remains >= bite_min_rip_left and (energy >= bite_energy_with_5 or clearcasting and energy >= bite_energy_with_5_clearcasting)
    or cp >= 4 and rip.remains >= bite_min_rip_left_with_4 and (energy >= bite_energy_with_4 or clearcasting and energy >= bite_energy_with_4_clearcasting)

ravage if stealth
ff if ff.missing
bite if fight.left <= final_bite_fight_left and cp >= final_bite_min_cp
bite if bite_ready
shift if energy <= shift_max_energy
tea if energy <= 15
rune if mana.missing >= 1500 and tea.cd > 0
potion if mana < 1400 and mana.missing >= 2250 and fight.left >= 15
bite if cp >= 4 and fight.left < rip_min_fight_left
shred if clearcasting
rip if cp >= 5 and rip.missing and fight.left >= rip_min_fight_left
rip if cp >= 4 and rip.missing and fight.left >= rip_min_fight_left and energy < rip_with_4_below_energy
rake if rake.missing and fight.left > rake_min_fight_left
innervate if mana < 1400 and energy <= 30 and not clearcasting and fight.left >= 15
shred if cp < 5
shred if energy >= shred_energy_with_5
claw if not behind
```

</details>

## How it is found

*Make it easier* looks for the best rotation with every number of rules, for the character as it is: gear, talents, buffs, fight length. It starts from yours and from the best of the others, and takes out what does nothing for this character. Then it leaves out whatever costs the least DPS for how hard it is to remember: a rule, a condition, or one of two ways to meet it. The numbers are set again for each length, to values that are easy to keep in mind.

## What each length costs

The default cat in full raid buffs, over 180 s:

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
