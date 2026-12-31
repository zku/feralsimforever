# For Unsealed Wrath. Found by this simulator's own search.
# Three swings under Seal of Command, one under Seal of Righteousness, and again. Each swing stores a copy of its seal; the
# first swing under the other seal uses the copies up.
let copies = 3                      # copies of Seal of Command before the one swing under Seal of Righteousness
let consecration_mana = 900         # Consecration only with this much mana, so that the seals never wait; 1300 in fights of five minutes

rune if mana.missing >= 1500
potion if mana.missing >= 2250
judge
hammer
strike
# the judgement you keep on the boss is on: back to the seal you fight with
command if seal.missing or seal.crusader and crusader.remains > 0
command if not seal.command and echo.righteousness >= 1
# the last swing under Seal of Command comes before the next Judgement, so that Judgement still uses it
righteousness if not seal.righteousness and echo.command >= copies and judge.after_swing >= 0
exorcism if mana >= 600
consecration if mana >= consecration_mana
