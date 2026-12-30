# After the single target priority of Wowhead's Forever feral guide: bleeds first, Bite only to finish.
let shift_max_energy = 50                   # Shifting Power at this much energy or less

ff if ff.missing
ravage if stealth
bite if fight.left <= 3 and cp >= 4
bite if fight.left <= 1 and cp >= 2
rake if rake.missing and fight.left >= 6
rip if cp >= 5 and rip.missing and fight.left >= 6
shred if clearcasting
shift if energy <= shift_max_energy
tea if energy <= 15
rune if mana.missing >= 1500 and tea.cd > 0
potion if mana < 1400 and mana.missing >= 2250 and fight.left >= 15
innervate if mana < 1400 and energy <= 30 and not clearcasting and fight.left >= 15
shred if cp < 5
shred if energy >= 90
claw if not behind
