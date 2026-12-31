# Method's Retribution guide for WoW Forever, November 2026: https://www.method.gg/wow-forever/class-guides/retribution-paladin/rotation-and-playstyle
# Its priorities in its order; it leaves open how much mana Consecration may cost.
command if seal.missing or seal.crusader and crusader.remains > 0
judge
hammer
strike
exorcism
righteousness if seal.command and echo.command >= 3
command if seal.righteousness and echo.righteousness >= 1
consecration if mana >= 600
