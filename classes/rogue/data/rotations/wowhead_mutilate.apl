# After Wowhead's Assassination guide: Slice and Dice with as few points as possible, Eviscerate from 3 points on, Shank
# whenever it is ready. The first Cold Blood goes with 4 points, later ones with 5.
let slice_early = 0                 # put Slice and Dice up again when it has this many seconds left
let eviscerate_cp = 3               # combo points to Eviscerate

items
racial
potion
vanish if garrote.remains = 0 and time >= 1 and energy >= cost.garrote and cp < 5
garrote if garrote.remains = 0 and cp < 5
slice_and_dice if slice.remains <= slice_early and fight.left > 3
shank
tea if energy <= 15
cold_blood if energy >= cost.eviscerate and (cp >= 5 or cp >= 4 and time <= 20)
eviscerate if cp >= eviscerate_cp
mutilate
