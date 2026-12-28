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
