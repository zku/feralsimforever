-- What to wear for each boss: the plan from the web page, what is missing for it, and changing into it.
local _, ns = ...
local INV = { [0] = 1, 2, 3, 15, 5, 9, 10, 6, 7, 8, 11, 12, 13, 14, 16, 17, 18 }
ns.SLOT = { [0] = "Head", "Neck", "Shoulder", "Back", "Chest", "Wrist", "Hands", "Waist", "Legs", "Feet", "Ring", "Ring", "Trinket", "Trinket", "Main hand", "Off hand", "Ranged" }

--- Reads the plan: the usual set, and for every boss the set, what it adds and the numbers of the creatures.
function ns.ReadRaid(text)
    local plain, wrong = ns.Unpack(text, "FSR")
    if not plain then return nil, wrong end
    local r = { bosses = {}, items = {}, of = {}, named = {}, text = text }
    local zone, boss
    for line in plain:gmatch("[^\n]+") do
        local key, rest = line:match("^(%S+) ?(.*)$")
        if key == "feralsim-raid" then
            if rest ~= "1" then return nil, "The web page is newer than this addon. Get the new addon there." end
        elseif key == "class" then r.class = rest
        elseif key == "time" then r.time = tonumber(rest)
        elseif key == "z" then zone = rest
        elseif key == "b" then
            local id, gain, npcs, name = rest:match("^(%d+) (%-?%d+) (%S+) (.*)$")
            boss = { id = tonumber(id), gain = tonumber(gain) / 10, name = name, raid = zone }
            r.bosses[#r.bosses + 1] = boss
            for n in npcs:gmatch("%d+") do r.of[tonumber(n)] = boss end
            r.named[name] = boss
        elseif key == "w" then
            local set, k = {}, 0
            for i, s in rest:gmatch("(%d+)%.?(%d*)") do set[k] = { id = tonumber(i), sfx = tonumber(s) or 0 }; k = k + 1 end
            if k ~= 17 then return nil, "The text is not complete. Copy it again on the web page." end
            if boss then boss.set = set else r.usual = set end
        elseif key == "i" then
            local i, q, name = rest:match("^(%S+) (%d+) (.*)$")
            r.items[i] = { q = tonumber(q), name = name }
        end
    end
    for _, b in ipairs(r.bosses) do b.swaps = b.set ~= nil; b.set = b.set or r.usual end
    return r
end
function ns.Named(w) return ns.raid.items[w.sfx > 0 and w.id .. "." .. w.sfx or tostring(w.id)] or { q = 1, name = "item " .. w.id } end

local function same(a, b) return a.id == b.id and (a.sfx < 2 or b.sfx < 2 or a.sfx == b.sfx) end
--- What of a set is not worn: { slot, want, have }. Two rings, or two trinkets, can be on either side.
function ns.Missing(set)
    ns.ReadGear()
    local out = {}
    local function check(k, have) if set[k].id ~= 0 and not same(set[k], ns.worn[have]) then out[#out + 1] = { slot = have, want = set[k], have = ns.worn[have] } end end
    for k = 0, 16 do
        if k == 10 or k == 12 then
            local turned = (same(set[k], ns.worn[k + 1]) or same(set[k + 1], ns.worn[k])) and not same(set[k], ns.worn[k]) and not same(set[k + 1], ns.worn[k + 1])
            check(k, turned and k + 1 or k); check(k + 1, turned and k or k + 1)
        elseif k ~= 11 and k ~= 13 then check(k, k) end
    end
    return out
end

--- Calls `f` with bag, place and link of everything in the bags that can be worn.
local function bags(f)
    for bag = 0, 4 do
        for place = 1, C_Container.GetContainerNumSlots(bag) or 0 do
            local link = C_Container.GetContainerItemLink(bag, place)
            local kind = link and select(4, C_Item.GetItemInfoInstant(link))
            if kind and kind ~= "" and kind ~= "INVTYPE_BAG" and kind ~= "INVTYPE_NON_EQUIP_IGNORE" and kind ~= "INVTYPE_BODY" and kind ~= "INVTYPE_TABARD" then f(bag, place, link) end
        end
    end
end
function ns.Find(want)
    local b, p
    bags(function(bag, place, link)
        local id, _, bonus = ns.Link(link)
        if not b and id == want.id and same(want, { id = id, sfx = ns.Suffix(bonus) }) then b, p = bag, place end
    end)
    return b, p
end
--- The items in the bags for the export, each one once.
function ns.Bags()
    local out, seen = {}, {}
    bags(function(_, _, link)
        local id, _, bonus = ns.Link(link)
        local s = ('{"id":%d%s}'):format(id, #bonus > 0 and ',"b":[' .. table.concat(bonus, ",") .. "]" or "")
        if not seen[s] then seen[s] = true; out[#out + 1] = s end
    end)
    return table.concat(out, ",")
end

--- Puts on what of a set is in the bags. The game allows it only outside of combat.
function ns.PutOn(set)
    if InCombatLockdown() then return end
    local todo = ns.Missing(set)
    local function on(m)
        local b, p = ns.Find(m.want)
        if not b or InCombatLockdown() then return end
        ClearCursor()
        C_Container.PickupContainerItem(b, p)
        EquipCursorItem(INV[m.slot])
        ClearCursor()
    end
    for _, m in ipairs(todo) do
        -- the hand has to be free first when a two-hander goes away
        if m.slot == 15 then C_Timer.After(0.6, function() on(m) end) else on(m) end
    end
end

--- The boss that is targeted, if the game tells who it is.
function ns.Target()
    if not ns.raid or not UnitExists("target") then return end
    local function open(v) return v ~= nil and not (issecretvalue and issecretvalue(v)) end
    local guid = UnitGUID("target")
    local b = open(guid) and ns.raid.of[tonumber(guid:match("^%a+%-%d+%-%d+%-%d+%-%d+%-(%d+)")) or 0]
    if not b then local n = UnitName("target"); b = open(n) and ns.raid.named[n] end
    local dead = UnitIsDead("target")
    return b and not (open(dead) and dead) and b or nil
end
