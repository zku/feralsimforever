# Adaptive Cat, after the default rotation of wowsims/forever.
# Bite spare combo points while Rip runs, pool for it, shift at 53 energy or less.
let shift_max_energy = 53                   # Shifting Power at this much energy or less
let bite_min_cp = 4                         # combo points to Bite with
let bite_min_rip_left = 4                   # Bite only while Rip still has this many seconds
let rip_min_fight_left = 8                  # no new Rip when the boss dies sooner than this (s)
# energy a Bite waits for: 65 with two points in Blood Frenzy, 85 with one, 75 with none; 60 at 5 combo points
let bite_ready = clearcasting and energy >= 45
    or not clearcasting and (talent.blood_frenzy = 0 and energy >= 75 or talent.blood_frenzy = 1 and energy >= 85
    or talent.blood_frenzy >= 2 and energy >= 65 or (cp >= 5 or talent.blood_frenzy >= 2 and not talent.shredding_attacks) and energy >= 60)
# at 4 points, one more builder and the Rip after it both fit
let builder_and_rip_fit = fight.left >= 9 and (talent.shredding_attacks and energy >= cost.shred and energy + 10 >= cost.shred + cost.rip
    or not talent.shredding_attacks and energy >= cost.claw and energy + 10 >= cost.claw + cost.rip)

ff if ff.missing
ravage if stealth
bite if fight.left <= 1 and cp >= 2
bite if talent.predatory_discipline and talent.blood_frenzy and cp >= bite_min_cp and rip.remains >= bite_min_rip_left and bite_ready
bite if talent.predatory_discipline and not talent.blood_frenzy and cp >= 5 and rip.remains >= 4 and bite_ready
shift if energy <= shift_max_energy
bite if bleed_immune and cp >= 5
tea if energy <= 15
rune if mana.missing >= 1500 and tea.cd > 0
potion if mana < 1400 and mana.missing >= 2250 and fight.left >= 15
bite if cp >= 5 and (talent.predatory_discipline or energy <= 55) and fight.left < rip_min_fight_left
shred if clearcasting
rip if cp >= 5 and rip.missing and fight.left >= rip_min_fight_left
rip if cp >= 4 and rip.missing and fight.left >= rip_min_fight_left and not builder_and_rip_fit
rake if rake.missing and fight.left > 3
innervate if mana < 1400 and energy <= 30 and not clearcasting and fight.left >= 15
pool if talent.predatory_discipline and talent.blood_frenzy and cp >= bite_min_cp and rip.remains >= bite_min_rip_left and not bite_ready
pool if talent.predatory_discipline and not talent.blood_frenzy and cp >= 5 and rip.remains >= 4 and not bite_ready
shred if talent.shredding_attacks and (cp < 4 or energy >= 60)
claw if not talent.shredding_attacks and (cp < 4 or energy >= 60)
claw if not behind
