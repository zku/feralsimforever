# After Wowhead's Subtlety guide. Garrote stays up through Ghostly Strike, with Vanish as the way out when it misses.
# With Death Mark: that before Rupture, and no Slice and Dice. Without: Slice and Dice, Rupture, then Eviscerate.
let finish_cp = 4                   # combo points for Death Mark, Rupture and Eviscerate
let ghostly_garrote_left = 3        # Ghostly Strike when Garrote has this many seconds left

premeditation if cp <= 3
items
racial
potion
garrote if garrote.remains = 0 and cp < 5
vanish if garrote.remains = 0 and time >= 1 and ghostly.cd > 0 and ghostly.window = 0 and energy >= cost.garrote and cp < 5
preparation if vanish.cd > 0 and premeditation.cd > 0 and shank.cd > 0
death_mark if cp >= finish_cp
slice_and_dice if talent.death_mark = 0 and slice.missing and fight.left > 3
rupture if cp >= finish_cp and rupture.remains = 0 and fight.left > 6
cold_blood if cp >= 5 and energy >= cost.eviscerate
eviscerate if talent.death_mark = 0 and cp >= finish_cp and rupture.remains > 0
eviscerate if cp >= 3 and fight.left <= 4
tea if energy <= 25 and (mark.remains > 0 or talent.death_mark = 0)
shank if cp <= 3 or talent.boot_knife = 0
ghostly_strike if garrote.remains <= ghostly_garrote_left and cp < 5
hemorrhage if cp < 5 or energy >= 75
