# For Hemorrhage with Seal Fate. Found by this simulator's own search.
let slice_early = 0.5               # put Slice and Dice up again when it has this many seconds left
let slice_max_cp = 1                # the most combo points for that
let rupture_cp = 4                  # combo points for Rupture
let rupture_min_fight_left = 7.5    # no new Rupture when the boss dies sooner than this (s)
let shank_max_energy = 80           # Shank at this much energy or less
let tea_max_energy = 13             # Thistle Tea at this much energy or less
let ghostly_garrote_left = 4        # Ghostly Strike when Garrote has this many seconds left
let cold_blood_cp = 5               # combo points for Cold Blood and the Eviscerate after it
let eviscerate_cp = 5               # combo points to Eviscerate
let eviscerate_energy = 50          # energy to Eviscerate
let eviscerate_min_rupture_left = 3  # Eviscerate only while Rupture still has this many seconds
let hemorrhage_energy_with_5 = 86   # energy to Hemorrhage even at 5 combo points
let last_cp = 3                     # combo points for a last Eviscerate before the boss dies
let last_fight_left = 4.5           # Eviscerate instead of the rest when the boss dies within this (s)

garrote if cp < 5 and garrote.remains = 0
vanish if garrote.remains = 0 and energy >= cost.garrote and cp < 5 and time >= 1
vanish if garrote.remains = 0 and ghostly.cd > 0 and ghostly.window = 0
racial
items if slice.remains > 0
shank if energy <= shank_max_energy
potion
tea if energy <= tea_max_energy
premeditation if cp <= 3
slice_and_dice if slice.remains <= slice_early and cp <= slice_max_cp and fight.left > 6
eviscerate if cp >= last_cp and fight.left <= last_fight_left
rupture if cp >= rupture_cp and rupture.remains = 0 and fight.left > rupture_min_fight_left
slice_and_dice if slice.remains <= slice_early and fight.left > 6
cold_blood if cp >= cold_blood_cp and energy >= cost.eviscerate and rupture.remains > 0
eviscerate if cold_blood
eviscerate if cp >= eviscerate_cp and energy >= eviscerate_energy and rupture.remains >= eviscerate_min_rupture_left
ghostly_strike if cp < 5 and garrote.remains <= ghostly_garrote_left
hemorrhage if (cp < 5 or energy >= hemorrhage_energy_with_5) and (garrote.remains >= 6 or energy >= 75)
