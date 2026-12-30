# The least you can do: two bleeds, Shred, and Shifting Power when low. A baseline to measure the others against.
let shift_max_energy = 50                   # Shifting Power at this much energy or less

ff if ff.missing
shift if energy <= shift_max_energy
rip if cp >= 5 and rip.missing and fight.left >= 6
rake if rake.missing and fight.left > 3
innervate if mana < 1400 and energy <= 30 and fight.left >= 15
bite if cp >= 5 and fight.left < 6
shred
claw if not behind
