# A baseline: Slice and Dice, then Eviscerate with whatever builds combo points here.

items
racial
potion
adrenaline_rush if energy <= 50
blade_flurry
shank if energy <= 80
slice_and_dice if slice.missing and fight.left > 6
eviscerate if cp = 5
mutilate if cp < 5
backstab if talent.hemorrhage = 0
hemorrhage
sinister_strike if talent.mutilate = 0
