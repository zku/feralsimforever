# For Death Mark. Found by this simulator's own search.
let mark_cp = 4                     # combo points for Death Mark
let rupture_cp = 2                  # combo points for Rupture
let rupture_early = 0               # put Rupture up again when it has this many seconds left
let rupture_min_fight_left = 11.5   # no new Rupture when the boss dies sooner than this (s)
let mark_min_fight_left = 6         # no new Death Mark when the boss dies sooner than this (s)
let shank_max_energy = 75           # Shank at this much energy or less
let shank_max_cp = 4                # and at this many combo points or fewer
let tea_max_energy = 15             # Thistle Tea at this much energy or less
let ghostly_garrote_left = 2        # Ghostly Strike when Garrote has this many seconds left
let hemorrhage_energy = 20          # energy to Hemorrhage outside of Death Mark
let hemorrhage_energy_with_5 = 95   # energy to Hemorrhage even at 5 combo points
let last_cp = 4                     # combo points for a last Eviscerate before the boss dies
let last_fight_left = 6.5           # Eviscerate instead of the rest when the boss dies within this (s)

garrote if cp < 5 and garrote.remains = 0
vanish if garrote.remains = 0 and energy >= cost.garrote and cp < 5 and time >= 1
vanish if garrote.remains = 0 and ghostly.cd > 0 and ghostly.window = 0
preparation if ghostly.cd > 0 and premeditation.cd > 0 and energy <= 75 and shank.cd > 0 and rupture.remains > 0
racial
items if mark.remains > 0
shank if energy <= shank_max_energy and cp <= shank_max_cp
potion
tea if energy <= tea_max_energy and mark.remains > 0
tea if energy <= tea_max_energy and fight.left <= 20
premeditation if cp <= 3
death_mark if cp >= mark_cp and fight.left > mark_min_fight_left
eviscerate if cp >= last_cp and fight.left <= last_fight_left
rupture if cp >= rupture_cp and rupture.remains <= rupture_early and fight.left > rupture_min_fight_left
ghostly_strike if cp < 5 and garrote.remains <= ghostly_garrote_left
hemorrhage if (cp < 5 or energy >= hemorrhage_energy_with_5) and (mark.remains > 0 or energy >= hemorrhage_energy) and (garrote.remains >= 6 or energy >= 75)
