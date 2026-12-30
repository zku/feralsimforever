# After Conquest Capped's Forever feral guide: Bite at 70 energy with 5 points, open with Ravage when Prowl is on.
let shift_max_energy = 55                   # Shifting Power at this much energy or less
let bite_energy_with_5 = 70                 # energy to Bite with 5 combo points
let bite_energy_with_5_clearcasting = 40    # with 5 points while Clearcasting is up
let bite_min_rip_left = 3                   # Bite only while Rip still has this many seconds

ravage if stealth
ff if ff.missing
bite if fight.left <= 1 and cp >= 2
bite if cp >= 5 and rip.remains >= bite_min_rip_left and (energy >= bite_energy_with_5 or clearcasting and energy >= bite_energy_with_5_clearcasting)
shift if energy <= shift_max_energy
tea if energy <= 15
rune if mana.missing >= 1500 and tea.cd > 0
potion if mana < 1400 and mana.missing >= 2250 and fight.left >= 15
bite if cp >= 4 and fight.left < 6
shred if clearcasting
rip if cp >= 5 and rip.missing and fight.left >= 6
rake if rake.missing and fight.left > 3
innervate if mana < 1400 and energy <= 30 and not clearcasting and fight.left >= 15
shred if cp < 5
shred if energy >= 90
claw if not behind
