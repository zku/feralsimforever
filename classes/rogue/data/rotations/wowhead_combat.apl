# After Wowhead's Combat guide, for Sinister Strike, Backstab and Venom: Slice and Dice with as few points as possible,
# every other point into Eviscerate, Shank whenever it is ready.
let slice_early = 0                 # put Slice and Dice up again when it has this many seconds left
let rush_max_energy = 50            # Adrenaline Rush at this much energy or less
let use_backstab = dagger and behind

blade_flurry
items
racial
potion
vanish if garrote.remains = 0 and time >= 1 and energy >= cost.garrote and cp < 5
garrote if garrote.remains = 0 and cp < 5
slice_and_dice if slice.remains <= slice_early and fight.left > 3
shank
adrenaline_rush if energy <= rush_max_energy and slice.remains > 0
tea if energy <= 15 and rush.remains = 0 and (talent.adrenaline_rush = 0 or rush.cd > 0)
cold_blood if cp >= 5 and energy >= cost.eviscerate
eviscerate if cp >= 5 or use_backstab and cp >= 4
eviscerate if cp >= 3 and fight.left <= 3
backstab if use_backstab
sinister_strike if not use_backstab
