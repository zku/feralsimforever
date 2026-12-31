-- What the character wears, read from item links, and its export for the web page.
local _, ns = ...
-- the order of the web page, which is the one of wowsims
local SLOTS = { [0] = 1, 2, 3, 15, 5, 9, 10, 6, 7, 8, 11, 12, 13, 14, 16, 17, 18 }

--- Item, enchant and bonus ids of a link. Forever keeps a random suffix among the bonus ids:
--- item:id:enchant:gem:gem:gem:gem:suffix:unique:level:spec:modifiers:context:count:bonus:bonus...
function ns.Link(link)
    local s = link and link:match("item:([%-%d:]+)")
    if not s then return end
    local f = {}
    for x in (s .. ":"):gmatch("([^:]*):") do f[#f + 1] = tonumber(x) or 0 end
    local bonus = {}
    for i = 1, f[13] or 0 do bonus[i] = f[13 + i] end
    return f[1], f[2] or 0, bonus
end

--- The bonus id that is a random suffix, 0 without one.
function ns.Suffix(bonus)
    for _, b in ipairs(bonus or {}) do if ns.data and ns.data.suffix[b] then return b end end
    -- other suffixes, which were not worth ranking, lie in the same range
    for _, b in ipairs(bonus or {}) do if b >= 12718 and b <= 13300 then return b end end
    return 0
end

--- Reads the worn items; true if one is another than before.
function ns.ReadGear()
    local worn, new = {}, false
    for k = 0, 16 do
        local id, ench, bonus = ns.Link(GetInventoryItemLink("player", SLOTS[k]))
        worn[k] = { id = id or 0, ench = ench or 0, sfx = ns.Suffix(bonus), bonus = bonus or {} }
        local old = ns.worn and ns.worn[k]
        new = new or not old or old.id ~= worn[k].id or old.sfx ~= worn[k].sfx or old.ench ~= worn[k].ench
    end
    if new then ns.worn, ns.stamp = worn, (ns.stamp or 0) + 1 end
    return new
end

--- In how many slots another item is worn than at the export.
function ns.Changed()
    local n = 0
    for k = 0, 16 do
        local then_, now = ns.data.slots[k].worn, ns.worn[k]
        local other = then_.id ~= now.id
        -- two rings that swapped fingers are the same rings
        if other and k >= 10 and k <= 13 then other = ns.data.slots[k % 2 == 0 and k + 1 or k - 1].worn.id ~= now.id end
        if other then n = n + 1 end
    end
    return n
end

local function race()
    local shown, file = UnitRace("player")
    local all = ((file or "") .. (shown or "")):lower():gsub("[^a-z]", "")
    if all:find("skyborne") then
        if all:find("highorder") then return "HighOrderSkyborne" elseif all:find("windshaper") then return "WindshaperSkyborne" end
        return UnitFactionGroup("player") == "Horde" and "WindshaperSkyborne" or "HighOrderSkyborne"
    end
    return file == "Scourge" and "Undead" or file
end

--- The character and what is in the bags as text for the web page. It has the shape of the WowSims Exporter's text, and beside it the bonus ids, which hold
--- the random suffixes. No name and no realm: the page has no use for them.
function ns.Export()
    ns.ReadGear()
    local items, bonus = {}, {}
    for k = 0, 16 do
        local w = ns.worn[k]
        items[#items + 1] = w.id == 0 and "null" or ('{"id":%d%s}'):format(w.id, w.ench ~= 0 and (',"enchant":%d'):format(w.ench) or "")
        bonus[#bonus + 1] = "[" .. table.concat(w.bonus, ",") .. "]"
    end
    return ('{"version":"feralsim %s","flavor":"forever","class":"%s","race":"%s","level":%d,"talents":"%s","gear":{"items":[%s]},"bonus_ids":[%s],"bags":[%s]}'):format(
        ns.version, select(2, UnitClass("player")):lower(), race() or "", UnitLevel("player"), ns.Talents(), table.concat(items, ","), table.concat(bonus, ","), ns.Bags())
end
