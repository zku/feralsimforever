-- lua5.1 addon/test.lua <rankings from the web page>...: runs the addon with them, outside of the game.
local dir = arg[0]:match("^(.*)/[^/]*$") or "."
local INV = { [0] = 1, 2, 3, 15, 5, 9, 10, 6, 7, 8, 11, 12, 13, 14, 16, 17, 18 }
local NAMES = { DRUID = "Druid", ROGUE = "Rogue", PALADIN = "Paladin" }
local function item(id, sfx, ench) return ("|cffffffff|Hitem:%d:%s:::::::60::::%s|h[x]|h|r"):format(id, ench and ench ~= 0 and ench or "", sfx and sfx > 1 and "1:" .. sfx or "") end
local function tip(link) GameTooltip:SetOwner(); GameTooltip:SetHyperlink(link); return GameTooltip.lines end
local function near(a, b) return math.abs(a - b) < 0.011 end

assert(#arg > 0, "no rankings given")
for _, file in ipairs(arg) do
    local f = assert(io.open(file)); local text = f:read("*a"); f:close()
    FeralSimDB = nil
    local W = dofile(dir .. "/wow.lua")
    local ns = W.load(dir .. "/FeralSim")
    local start = os.clock()
    local d = assert(ns.Read(text))
    local took = os.clock() - start
    W.class, W.class_name = d.class, NAMES[d.class]
    W.race = d.race == "Undead" and { "Undead", "Scourge" } or { d.race, (d.race:gsub(" ", "")) }
    for k = 0, 16 do local w = d.slots[k].worn; if w.id ~= 0 then W.gear[INV[k]] = item(w.id, w.sfx, w.ench) end end

    -- before anything is there, the window explains itself; the text is pasted into it
    SlashCmdList.FERALSIM("")
    assert(not ns.data and #tip(item(d.slots[0].worn.id)) == 0)
    ns.OpenImport()
    local edit; for _, x in ipairs(W.frames) do if x.scripts.OnChar then edit = x end end
    edit:Paste(text:sub(1, #text - 400)); assert(not ns.data, "half a text was taken")
    W.now = W.now + 1; edit:Paste('{"class":"druid"}'); assert(not ns.data)
    W.now = W.now + 1; edit:Paste("  " .. text .. "\n"); assert(ns.data, "the text was not taken")
    assert(ns.Changed() == 0 and #ns.data.groups >= 14)
    -- the button under the character window opens and closes it, and stands beside the one of WoWSims
    local shown = FeralSimWindow:IsShown(); FeralSimCharacterButton:Click(); assert(FeralSimWindow:IsShown() ~= shown); FeralSimCharacterButton:Click()
    assert(FeralSimCharacterButton:GetRight() == WSECharacterFrameButton:GetLeft() - 2 and FeralSimCharacterButton:GetTop() == WSECharacterFrameButton:GetTop())

    -- every item of a slot is in its list, in order, and what the web page said is what the tooltip says
    local items, tips = 0, 0
    for _, g in ipairs(ns.data.groups) do
        local list = ns.List(g)
        for i, r in ipairs(list) do
            assert(i == 1 or list[i - 1].worth >= r.worth); items = items + 1
            assert(ns.data.items[r.id] and #r.name > 0)
            if #g == 1 and not r.worn then assert(near(r.up, ns.data.slots[g[1]].rows[r.id].best), "another difference than on the page") end
            if i % 9 == 1 then
                local lines = tip(item(r.id, r.sfx)); assert(#lines == 2 * #ns.data.of[r.id], r.name)
                local said = table.concat(lines[1], " ") .. (lines[3] and table.concat(lines[3], " ") or "")
                assert(r.worn and said:find("worn") or said:find(ns.Signed(r.up), 1, true) or #g == 2, r.name .. ": " .. said); tips = tips + 1
            end
        end
        assert(g.gain >= 0 and (g.mine or not g.weak or g.weak.id == 0 or not g.known), g.label)
    end

    -- a new item in a slot: it is worn, and everything is compared with it
    local g = ns.data.groups[10]
    local first, second = ns.List(g)[1], ns.List(g)[2]
    if first.worn then first, second = second, first end
    local before = first.up
    W.gear[INV[g[1]]] = item(first.id, first.sfx); W.fire("PLAYER_EQUIPMENT_CHANGED")
    assert(ns.Changed() == 1)
    local lines = tip(item(first.id, first.sfx)); assert(lines[1][2] == "worn")
    for _, r in ipairs(ns.List(g)) do if r.id == second.id then assert(near(r.up, (second.worn and 0 or second.up) - before)) end end
    assert(tip(item(second.id, second.sfx))[1][2]:find("about") or second.worn and true)

    -- rings: swapping the two changes nothing; the weaker one is the one to beat
    for i = 11, 12 do
        local r = ns.data.groups[i]; local a, b = INV[10 + (i - 11) * 2], INV[11 + (i - 11) * 2]
        local up = ns.List(r)[1].up
        W.gear[a], W.gear[b] = W.gear[b], W.gear[a]; W.fire("PLAYER_EQUIPMENT_CHANGED")
        assert(ns.Changed() == 1 and near(ns.List(r)[1].up, up), r.label)
    end
    -- without the PvP rewards the lists get shorter, but what is worn stays
    local all = #ns.List(g); FeralSimDB.noPvp = true
    assert(#ns.List(g) < all)
    for _, r in ipairs(ns.List(g)) do assert(r.src ~= "PvP rank" or r.worn) end
    FeralSimDB.noPvp = nil

    -- the talents come out the way the web page has them
    local want = d.talents
    for t, tree in ipairs(ns.trees[d.class]) do
        local n, part = 0, 0
        for s in (want .. "---"):gmatch("([^-]*)-") do part = part + 1; if part == t then for c in s:gmatch("%d") do n = n + 1; if c ~= "0" then W.nodes[#W.nodes + 1] = { tree[n], tonumber(c) } end end end end
    end
    for _, x in ipairs(ns.data.groups) do for _, r in ipairs(ns.List(x)) do assert(not r.worn or not x.top or x.top.id ~= r.id) end end
    assert(ns.Talents() == want, ns.Talents() .. " is not " .. want)
    -- the character as it was at the export, for the page to import
    for k = 0, 16 do local w = d.slots[k].worn; W.gear[INV[k]] = w.id ~= 0 and item(w.id, w.sfx, w.ench) or nil end
    W.bags = { item(11815), item(22321), item(13212) }
    local out = io.open(file .. ".json", "w"); out:write(ns.Export()); out:close()
    -- after a reload the last rankings are there again, and nothing but them is kept
    local kept, gear, class, shown_ = 0, W.gear, W.class, W.class_name
    for _, v in pairs(FeralSimDB) do kept = kept + #tostring(v) end
    assert(kept < #text + 100, "more is kept than the last rankings")
    W = dofile(dir .. "/wow.lua"); W.gear, W.class, W.class_name = gear, class, shown_
    ns = W.load(dir .. "/FeralSim")
    assert(ns.data and ns.data.dps == d.dps and ns.Changed() == 0, "the rankings did not outlast a reload")
    print(("ok: %s, %d bytes read in %.2f s, %d places, %d tooltips"):format(d.class:lower(), #text, took, items, tips))
end
