# wowsims/forever's default rotations for Retribution, both in one: with Unsealed Wrath it twists Seal of Command
# and Seal of Righteousness; with Holy Shock, or without either, it keeps one seal up.

# the judgement you keep on the boss comes before the seal you fight with
let judged = not (seal.crusader and crusader.missing)
# after a Judgement, wait a moment before the next seal or Holy Strike
let ready = judge.cd <= judge.full_cd - 0.2 and judged
let twist = talent.unsealed_wrath and talent.command
# time for a new seal while everything else is on cooldown
let calm = consecration.cd >= gcd.full and shock.cd >= gcd.full and strike.cd >= gcd.full and (not undead_or_demon or exorcism.cd >= gcd.full)

# mana, when all of it fits
rune if mana.missing >= 1500
potion if mana.missing >= 2250

judge if not seal.fury

# with Holy Shock
consecration if talent.holy_shock and not seal.crusader
command if talent.holy_shock and judged and (not seal.command or seal.remains <= 10 and calm)
righteousness if talent.holy_shock and not talent.command and judged and (not seal.righteousness or seal.remains <= 10 and calm)
strike if talent.holy_shock and not seal.crusader
favor if shock.cd <= 0 and not seal.crusader
shock if not seal.crusader
hammer if hammer.cast = 0 or swing.ago < 0.2
exorcism if talent.holy_shock and not seal.crusader

# with Unsealed Wrath: three swings under Seal of Command, one under Seal of Righteousness
strike if ready and not seal.crusader
command if twist and not seal.command and echo.righteousness >= 1 and ready
command if twist and (seal.missing or seal.crusader) and echo.command < 3 and echo.righteousness < 1 and ready
righteousness if twist and not seal.righteousness and echo.command >= 3 and (not seal.command or judge.after_swing >= gcd.full) and ready
# without it: one seal, all the time
command if not twist and (not seal.command or seal.after_swing <= 0) and ready
righteousness if not talent.command and (not seal.righteousness or seal.after_swing <= 0) and ready
consecration if mana >= 0.1 * mana.max and not seal.crusader
exorcism if mana >= 0.1 * mana.max and not seal.crusader
