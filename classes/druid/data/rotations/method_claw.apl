# Hybrid cat, after the Claw priority of Method's Forever feral guide. Made for Ferocity and the Claw idol.
# Shred only under Clearcasting, Claw otherwise.
let shift_max_energy = 53                   # Shifting Power at this much energy or less
let bite_energy_with_4 = 90                 # energy to Bite with 4 combo points
let bite_energy_with_5 = 70                 # energy to Bite with 5 combo points
let bite_energy_with_5_clearcasting = 35    # with 5 points while Clearcasting is up
let bite_min_rip_left = 4                   # Bite only while Rip still has this many seconds

ff if ff.missing
ravage if stealth
bite if fight.left <= 1 and cp >= 2
shift if energy <= shift_max_energy
tea if energy <= 15
rune if mana.missing >= 1500 and tea.cd > 0
potion if mana < 1400 and mana.missing >= 2250 and fight.left >= 15
bite if cp >= 5 and clearcasting and energy >= bite_energy_with_5_clearcasting and rip.remains >= bite_min_rip_left
shred if clearcasting
bite if cp >= 5 and fight.left < 6
rip if cp >= 5 and rip.missing and fight.left >= 6
rake if rake.missing and fight.left > 3
innervate if mana < 1400 and energy <= 30 and not clearcasting and fight.left >= 15
bite if cp >= 5 and energy >= bite_energy_with_5 and rip.remains >= bite_min_rip_left
bite if cp >= 4 and energy >= bite_energy_with_4 and rip.remains >= bite_min_rip_left
claw if cp < 5
claw if energy >= 90
