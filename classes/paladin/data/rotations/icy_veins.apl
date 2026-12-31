# Icy Veins' Retribution guide for WoW Forever, December 2026: https://www.icy-veins.com/wow-forever/retribution-paladin-melee-dps-pve-rotation-cooldowns-abilities
# With Unsealed Wrath the seals change places below a weapon speed of 3; with Holy Shock it is Seal of Righteousness all the time,
# unless the weapon is very slow.
let slow = weapon.speed >= 3
let twist = talent.unsealed_wrath
let back = seal.missing or seal.crusader and crusader.remains > 0

command if back and talent.command and (twist or slow)
righteousness if back and not (talent.command and (twist or slow))
righteousness if twist and slow and seal.command and echo.command >= 3
command if twist and slow and seal.righteousness and echo.righteousness >= 1
command if twist and not slow and seal.righteousness and echo.righteousness >= 3
righteousness if twist and not slow and seal.command and echo.command >= 1
righteousness if not twist and seal.righteousness and seal.remains < 10 and consecration.cd > 1.5 and strike.cd > 1.5 and shock.cd > 1.5 and judge.cd > 0
hammer
consecration
judge
strike
shock
exorcism
