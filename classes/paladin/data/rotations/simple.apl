# One seal, and everything as soon as it is ready. Works with any talents; what is not learned is left out.
judge
hammer
command if seal.remains <= 1 or seal.crusader and crusader.remains > 0
righteousness if not talent.command and (seal.remains <= 1 or seal.crusader and crusader.remains > 0)
strike
shock if not seal.crusader
exorcism
consecration
