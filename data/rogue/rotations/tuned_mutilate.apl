# For Mutilate. Found by this simulator's own search.
let slice_min_fight_left = 15       # no new Slice and Dice when the boss dies sooner than this (s)
let slice_max_cp = 4                # Slice and Dice with at most this many combo points
let shank_max_energy = 75           # Shank at this much energy or less
let tea_max_energy = 12             # Thistle Tea at this much energy or less
let cold_blood_cp = 4               # combo points for Cold Blood and the Eviscerate after it
let eviscerate_cp = 2               # combo points to Eviscerate
let eviscerate_min_slice_left = 1   # Eviscerate only while Slice and Dice still has this many seconds
let last_fight_left = 12            # below this many seconds everything goes into Eviscerate

garrote if cp < 5 and garrote.remains = 0
vanish if garrote.remains = 0 and energy >= cost.garrote and cp < 5 and time >= 1
racial
items if slice.remains > 0
shank if energy <= shank_max_energy
potion
tea if energy <= tea_max_energy
slice_and_dice if slice.remains = 0 and cp <= slice_max_cp and fight.left > slice_min_fight_left
cold_blood if cp >= cold_blood_cp and energy >= cost.eviscerate
eviscerate if cold_blood
eviscerate if fight.left <= last_fight_left
eviscerate if cp >= eviscerate_cp and slice.remains >= eviscerate_min_slice_left
slice_and_dice if slice.remains = 0 and fight.left > slice_min_fight_left
mutilate if cp < 5
