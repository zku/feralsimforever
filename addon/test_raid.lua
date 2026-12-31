-- lua5.1 addon/test_raid.lua <sets from the web page>: the page of the bosses and the reminder, outside of the game.
local dir = arg[0]:match("^(.*)/[^/]*$") or "."
local INV = { [0] = 1, 2, 3, 15, 5, 9, 10, 6, 7, 8, 11, 12, 13, 14, 16, 17, 18 }
local NAMES = { DRUID = "Druid", ROGUE = "Rogue", PALADIN = "Paladin" }
local function item(w) return ("|cffffffff|Hitem:%d::::::::60::::%s|h[x]|h|r"):format(w.id, w.sfx > 1 and "1:" .. w.sfx or "") end
local f = assert(io.open(arg[1])); local text = f:read("*a"); f:close()
FeralSimDB = nil
local W = dofile(dir .. "/wow.lua")
local ns = W.load(dir .. "/FeralSim")
local r = assert(ns.ReadRaid(text))
W.class, W.class_name = r.class, NAMES[r.class]
assert(#r.bosses == 23 and r.usual and next(r.items))
FeralSim_Toggle(); ns.OpenImport()
local edit; for _, x in ipairs(W.frames) do if x.kind == "EditBox" and x.scripts.OnChar then edit = x end end
assert(not ns.ReadRaid(text:sub(1, #text - 40)), "half a text was taken")
W.now = W.now + 1; edit:Paste(text .. "\n"); assert(ns.raid and ns.page == "bosses" and FeralSimDB.raid, "the sets were not taken")

-- the usual set is worn, and everything else of all the sets lies in the bags
local own = {}
for k = 0, 16 do local w = r.usual[k]; if w.id ~= 0 then W.gear[INV[k]] = item(w); own[w.id] = true end end
for _, b in ipairs(r.bosses) do for k = 0, 16 do local w = b.set[k]; if w.id ~= 0 and not own[w.id] then own[w.id] = true; W.bags[#W.bags + 1] = item(w) end end end
W.fire("PLAYER_EQUIPMENT_CHANGED")
local npc = {}; for n, b in pairs(ns.raid.of) do npc[b.id] = n end
local function target(b) W.guid = b and ("Creature-0-4170-2856-12-%d-00004F1A2B"):format(npc[b.id]); W.target = b and b.name; W.fire("PLAYER_TARGET_CHANGED") end
local function up() return FeralSimReminder and FeralSimReminder:IsShown() or false end
local swaps, last = 0, nil
for _, b in ipairs(ns.raid.bosses) do
    local todo = ns.Missing(b.set)
    target(b)
    assert(up() == (#todo > 0), b.name)
    if #todo > 0 then
        assert(FeralSimReminder.name.text == b.name)
        FeralSimReminder.on:Click(); swaps = swaps + #todo
        assert(#ns.Missing(b.set) == 0, b.name .. ": not everything was put on"); assert(not up(), "the reminder stays")
        last = b
    end
end
assert(swaps > 0 and last)
-- somebody else, combat and "not now" keep it quiet
ns.PutOn(ns.raid.usual); assert(#ns.Missing(ns.raid.usual) == 0)
local some; for _, b in ipairs(ns.raid.bosses) do if b.swaps then some = b end end
W.guid, W.target = "Creature-0-1-2-3-99-0", "Critter"; W.fire("PLAYER_TARGET_CHANGED"); assert(not up())
W.combat = true; target(some); assert(not up()); W.combat = false
target(some); assert(up()); W.combat = true; W.fire("PLAYER_REGEN_DISABLED"); assert(not up()); W.combat = false
target(some); FeralSimReminder.no:Click(); target(some); assert(not up())
-- the bags are in the export
local out = ns.Export(); assert(out:find('"bags":[{"id":', 1, true))
-- and after a reload it is all there
local gear, bags = W.gear, W.bags
W = dofile(dir .. "/wow.lua"); W.gear, W.bags, W.class, W.class_name = gear, bags, r.class, NAMES[r.class]
ns = W.load(dir .. "/FeralSim"); assert(ns.raid and #ns.raid.bosses == 23)
print(("ok: %s, sets for 23 bosses in %d bytes, %d swaps made"):format(r.class:lower(), #text, swaps))
