# wowsims/forever's own rotation, which picks its lines by talents and weapons. In front of the boss it uses Sinister Strike instead of Backstab.

let use_slice = talent.improved_slice_and_dice = 3
let use_backstab = dagger and behind and talent.mutilate = 0 and talent.hemorrhage = 0
let ending = fight.left <= 6
let ghostly_away = talent.ghostly_strike = 0 or ghostly.cd > 0

garrote if cp < 5 and garrote.remains = 0
vanish if garrote.remains = 0 and energy >= cost.garrote and cp < 5 and time >= 1
vanish if talent.ghostly_strike and garrote.remains = 0 and ghostly.cd > 0 and ghostly.window = 0
preparation if ghostly_away and (talent.premeditation = 0 or premeditation.cd > 0) and (talent.cold_blood = 0 or cold_blood.cd > 0) and (talent.blade_flurry = 0 or flurry.cd > 0)
  and energy <= 75 and shank.cd > 0 and (talent.death_mark = 0 or rupture.remains > 0)
racial if talent.blade_flurry = 0 or flurry.remains > 0 or rush.remains > 0
items if slice.remains > 0 or mark.remains > 0
blade_flurry if slice.remains > 0 or mark.remains > 0
shank if energy <= 80 and (talent.boot_knife = 0 or cp <= 3)
adrenaline_rush if energy <= 50 and slice.remains > 0
potion if talent.blade_flurry = 0 or flurry.remains > 0
tea if energy <= 15 and talent.death_mark = 0 and cp < 5
tea if energy <= 25 and talent.death_mark and garrote.remains <= 5 and rupture.remains <= 5
tea if energy <= 25 and fight.left <= 20
premeditation if cp <= 3
death_mark if cp >= 4 and not ending
rupture if (talent.blood_splatter or talent.hemorrhage) and (cp >= 4 or talent.death_mark = 0 and cp >= 3) and rupture.remains = 0 and not ending and talent.flawless_execution = 0
slice_and_dice if use_slice and slice.remains = 0 and not ending and (cp <= 3 or talent.death_mark = 0)
cold_blood if (cp >= 5 or talent.mutilate and cp >= 4) and energy >= cost.eviscerate
eviscerate if (cp >= 5 or cp >= 4 and use_backstab or cp >= 3 and (talent.mutilate or ending) or cold_blood)
  and (talent.death_mark = 0 or talent.flawless_execution or ending) and (talent.serrated_blades = 0 or rupture.remains >= 3 or talent.flawless_execution)
ghostly_strike if cp < 5 and garrote.remains <= 4
backstab if use_backstab and cp < 5 and ghostly.window = 0
mutilate if cp < 5
hemorrhage if (cp < 5 or energy >= 75) and (garrote.remains >= 6 or talent.ghostly_strike = 0 or energy >= 75)
sinister_strike if talent.mutilate = 0 and talent.hemorrhage = 0 and not use_backstab and cp < 5
