# For Combat with Sinister Strike, Backstab or Venom. Found by this simulator's own search; wowsims/forever agrees with it.
# Unlike every guide it uses Eviscerate from 1 combo point on: with Flawless Execution that costs 20 energy, half a
# Sinister Strike, and Ruthlessness gives the point back in 6 of 10 cases.
let slice_early = 0.5               # put Slice and Dice up again when it has this many seconds left
let slice_max_cp = 4                # with at most this many combo points
let slice_min_fight_left = 10       # no new Slice and Dice when the boss dies sooner than this (s)
let shank_max_energy = 65           # Shank at this much energy or less
let rush_max_energy = 25            # Adrenaline Rush at this much energy or less
let tea_max_energy = 15             # Thistle Tea at this much energy or less
let eviscerate_cp = 1               # combo points to Eviscerate
let eviscerate_energy = 30          # energy to Eviscerate
let last_fight_left = 10            # below this many seconds everything goes into Eviscerate
let use_backstab = dagger and behind

garrote if cp < 5 and garrote.remains = 0
vanish if garrote.remains = 0 and energy >= cost.garrote and cp < 5 and time >= 1
racial if flurry.remains > 0 or rush.remains > 0
items if slice.remains > 0
blade_flurry if slice.remains > 0
shank if energy <= shank_max_energy
adrenaline_rush if energy <= rush_max_energy and slice.remains > 0
potion if flurry.remains > 0
tea if energy <= tea_max_energy
slice_and_dice if slice.remains <= slice_early and cp <= slice_max_cp and fight.left > slice_min_fight_left
cold_blood if cp >= 5 and energy >= cost.eviscerate
eviscerate if fight.left <= last_fight_left
eviscerate if cp >= eviscerate_cp and energy >= eviscerate_energy and slice.remains > 0
slice_and_dice if slice.remains <= slice_early and fight.left > slice_min_fight_left
backstab if use_backstab and cp < 5
sinister_strike if not use_backstab and cp < 5
