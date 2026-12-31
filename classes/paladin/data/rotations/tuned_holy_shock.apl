# For Holy Shock, or any build without Unsealed Wrath. Found by this simulator's own search.
let seal_early = 1                  # a new seal this long before the old one ends (s)
let consecration_mana = 310         # keep this much mana for the seal

# Seal of Command wants a slow weapon; below 2 seconds Seal of Righteousness does more
let slow = talent.command and weapon.speed >= 2
let due = seal.remains <= seal_early or seal.crusader and crusader.remains > 0

rune if mana.missing >= 1500
potion if mana.missing >= 2250
judge
hammer
# also once the judgement you keep on the boss is on: back to the seal you fight with
command if slow and due
righteousness if not slow and due
exorcism if mana >= 300
strike
favor if shock.cd <= 0 and not seal.crusader
shock if not seal.crusader
consecration if mana >= consecration_mana
