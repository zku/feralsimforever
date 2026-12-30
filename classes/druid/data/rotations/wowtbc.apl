# After the priority on wowtbc.gg's Forever feral page: Bite whenever it does not delay the next Rip.
let shift_max_energy = 59                   # Shifting Power at this much energy or less
let bite_min_rip_left = 5                   # Bite only while Rip still has this many seconds

ff if ff.missing
ravage if stealth
bite if fight.left <= 1 and cp >= 2
shred if clearcasting
shift if energy <= shift_max_energy
tea if energy <= 15
rune if mana.missing >= 1500 and tea.cd > 0
potion if mana < 1400 and mana.missing >= 2250 and fight.left >= 15
rip if cp >= 5 and rip.missing and fight.left >= 6
rake if rake.missing and fight.left > 3
innervate if mana < 1400 and energy <= 30 and not clearcasting and fight.left >= 15
bite if cp >= 5 and (rip.remains >= bite_min_rip_left or fight.left < 6)
shred if cp < 5
shred if energy >= 90
claw if not behind
