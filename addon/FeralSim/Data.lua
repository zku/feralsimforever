-- Reads the text of the web page: "FS1", then base64 of a deflated list with one fact per line (see rankings() in ui/index.html).
local _, ns = ...
local floor, byte, char, concat = math.floor, string.byte, string.char, table.concat

local function unbase64(text)
    local value, out, n = {}, {}, 0
    for i = 0, 63 do value[byte("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/", i + 1)] = i end
    local acc, have = 0, 0
    for i = 1, #text do
        local v = value[byte(text, i)]
        if v then
            acc, have = acc * 64 + v, have + 6
            if have >= 8 then
                have = have - 8
                local p = 2 ^ have
                n = n + 1
                out[n] = floor(acc / p)
                acc = acc % p
            end
        end
    end
    return out
end

-- Inflate (RFC 1951), with nothing but arithmetic. `src` is a list of bytes.
local LEN, LEN_BITS, DIST, DIST_BITS = {}, {}, {}, {}
do
    local base = 3
    for i = 0, 27 do
        local bits = i < 8 and 0 or floor(i / 4) - 1
        LEN[i], LEN_BITS[i], base = base, bits, base + 2 ^ bits
    end
    LEN[28], LEN_BITS[28] = 258, 0
    base = 1
    for i = 0, 29 do
        local bits = i < 4 and 0 or floor(i / 2) - 1
        DIST[i], DIST_BITS[i], base = base, bits, base + 2 ^ bits
    end
end

-- code lengths -> symbols by code: [length][code]
local function codes(lengths, count)
    local per, first, tree, code = {}, {}, {}, 0
    for i = 1, 15 do per[i], tree[i] = 0, {} end
    for i = 0, count - 1 do local l = lengths[i] or 0; if l > 0 then per[l] = per[l] + 1 end end
    for l = 1, 15 do first[l] = code; code = (code + per[l]) * 2 end
    for i = 0, count - 1 do
        local l = lengths[i] or 0
        if l > 0 then tree[l][first[l]] = i; first[l] = first[l] + 1 end
    end
    return tree
end

local function inflate(src)
    local out, n, pos, acc, have = {}, 0, 1, 0, 0
    local function bits(count)
        while have < count do
            local b = src[pos]
            if not b then error("cut off") end
            acc, have, pos = acc + b * 2 ^ have, have + 8, pos + 1
        end
        local p = 2 ^ count
        local v = acc % p
        acc, have = (acc - v) / p, have - count
        return v
    end
    local function symbol(tree)
        local code = 0
        for l = 1, 15 do
            code = code * 2 + bits(1)
            local s = tree[l][code]
            if s then return s end
        end
        error("not a code")
    end
    repeat
        local last, kind = bits(1), bits(2)
        if kind == 0 then
            bits(have % 8)
            local count = bits(16)
            bits(16)
            for _ = 1, count do n = n + 1; out[n] = bits(8) end
        elseif kind == 3 then
            error("not a block")
        else
            local lit, dist
            if kind == 1 then
                local l, d = {}, {}
                for i = 0, 287 do l[i] = i < 144 and 8 or i < 256 and 9 or i < 280 and 7 or 8 end
                for i = 0, 29 do d[i] = 5 end
                lit, dist = codes(l, 288), codes(d, 30)
            else
                local nlit, ndist, nlen = bits(5) + 257, bits(5) + 1, bits(4) + 4
                local order, l = { 16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15 }, {}
                for i = 1, nlen do l[order[i]] = bits(3) end
                local tree, all, i = codes(l, 19), {}, 0
                while i < nlit + ndist do
                    local s = symbol(tree)
                    if s < 16 then
                        all[i] = s; i = i + 1
                    else
                        local v, times = 0, 0
                        if s == 16 then v, times = all[i - 1], 3 + bits(2) elseif s == 17 then times = 3 + bits(3) else times = 11 + bits(7) end
                        for _ = 1, times do all[i] = v; i = i + 1 end
                    end
                end
                local d = {}
                for k = 0, ndist - 1 do d[k] = all[nlit + k] end
                lit, dist = codes(all, nlit), codes(d, ndist)
            end
            while true do
                local s = symbol(lit)
                if s < 256 then
                    n = n + 1; out[n] = s
                elseif s == 256 then
                    break
                else
                    local len = LEN[s - 257] + bits(LEN_BITS[s - 257])
                    local e = symbol(dist)
                    local from = n - (DIST[e] + bits(DIST_BITS[e]))
                    if from < 0 then error("too far back") end
                    for k = 1, len do out[n + k] = out[from + k] end
                    n = n + len
                end
            end
        end
    until last == 1
    local parts = {}
    for i = 1, n do parts[i] = char(out[i]) end
    return concat(parts)
end

--- What a text of the web page holds, which begins with `kind`, or nil and what is wrong with it.
function ns.Unpack(text, kind)
    text = text:gsub("%s+", "")
    if text:sub(1, 3) ~= kind then return nil, "This text is not from the web page. Copy the whole text there." end
    local ok, plain = pcall(function() return inflate(unbase64(text:sub(4))) end)
    if not ok or plain:sub(-4) ~= "\nend" then return nil, "The text is not complete. Copy it again on the web page." end
    return plain
end

--- The rankings in a text, or nil and what is wrong with it.
function ns.Read(text)
    text = (text or ""):gsub("%s+", "")
    if text == "" then return nil, "There is no text." end
    if text:sub(1, 1) == "{" then return nil, "This is a character. Paste it into the web page, and bring back the rankings from there." end
    local plain, wrong = ns.Unpack(text, "FS1")
    if not plain then return nil, wrong end
    local d = { items = {}, slots = {}, suffix = {}, sources = {}, text = text }
    local slot, id = -1, 0
    for line in plain:gmatch("[^\n]+") do
        local key, rest = line:match("^(%S+) ?(.*)$")
        if key == "feralsim" then
            if rest ~= "1" then return nil, "The web page is newer than this addon. Get the new addon there." end
        elseif key == "slots" then
            d.labels = {}
            for l in rest:gmatch("[^|]+") do d.labels[#d.labels + 1] = l end
        elseif key == "g" then
            slot = slot + 1
            local i, s, e = rest:match("^(%d+)%.(%d+)%.(%d+)$")
            d.slots[slot] = { worn = { id = tonumber(i), sfx = tonumber(s), ench = tonumber(e) }, rows = {} }
        elseif key == "r" then
            local empty, list = rest:match("^(%S+) ?(.*)$")
            local rows, at = d.slots[slot].rows, 0
            d.slots[slot].empty = (tonumber(empty) or 0) / 10
            for step, sfx, v in list:gmatch("(%w+)%.?(%w*):(%-?%d+)") do
                at, v, sfx = at + tonumber(step, 36), v / 10, sfx ~= "" and tonumber(sfx, 36) or 0
                local r = rows[at]
                if not r then r = { best = v, sfx = sfx, by = {} }; rows[at] = r end
                if v > r.best then r.best, r.sfx = v, sfx end
                r.by[sfx] = v
            end
        elseif key == "f" then
            local i, name = rest:match("^(%d+) (.*)$")
            d.suffix[tonumber(i)] = name
        elseif key == "s" then
            d.sources[#d.sources + 1] = rest
        elseif key == "i" then
            local step, q, src, name = rest:match("^(%w+) (%d+) (%d+) (.*)$")
            id = id + tonumber(step, 36)
            d.items[id] = { name = name, q = tonumber(q), src = d.sources[tonumber(src) + 1] }
        elseif key ~= "end" then
            d[key] = tonumber(rest) or rest
        end
    end
    -- two rings, or two trinkets, are one list
    d.groups, d.of = {}, {}
    local k = 0
    while k <= slot do
        local label, g = d.labels[k + 1]
        if label:find(" 1$") then g = { label = label:gsub(" 1$", "s"), k, k + 1 }; k = k + 1 else g = { label = label, k } end
        d.groups[#d.groups + 1] = g
        for _, s in ipairs(g) do
            for i in pairs(d.slots[s].rows) do
                local o = d.of[i] or {}
                d.of[i] = o
                if o[#o] ~= g then o[#o + 1] = g end
            end
        end
        k = k + 1
    end
    -- of two, what stands in the weaker slot is the one to replace
    for _, g in ipairs(d.groups) do
        table.sort(g, function(a, b) local x, y = d.slots[a].empty, d.slots[b].empty; if x ~= y then return x > y end return a < b end)
    end
    return d
end

local PVP = "PvP rank"
--- What an item adds over an empty slot, and with which suffix; `exact` is false when its own suffix was not tried.
function ns.Worth(g, id, sfx)
    if not id or id == 0 then return 0, 0, true end
    for _, k in ipairs(g) do
        local s = ns.data.slots[k]
        local r = s.rows[id]
        if r then
            -- 1: the web page was told that its suffix adds nothing
            local v = sfx and (r.by[sfx] or r.by[1])
            if v then return v - s.empty, r.by[sfx] and sfx or 0, true end
            return r.best - s.empty, r.sfx, r.by[0] ~= nil
        end
    end
end

--- The list of a group, best first: { id, sfx, worth, rank, up, worn }. `up` is the difference to what would be replaced.
function ns.List(g)
    local version = (ns.stamp or 0) * 2 + (FeralSimDB.noPvp and 1 or 0)
    if g.list and g.version == version then return g.list, g end
    local list, seen, wornIds, low = {}, {}, {}, nil
    g.known = true
    for _, k in ipairs(g) do
        local w = ns.worn[k] or { id = 0 }
        local v = ns.Worth(g, w.id, w.sfx)
        if v then if not low or v < low then low, g.weak = v, w end else g.known = false end
        if w.id ~= 0 then wornIds[w.id] = w end
    end
    -- an item that is not in the rankings cannot be compared: then what was worn at the export has to do
    if not low then low, g.weak = -ns.data.slots[g[1]].empty, ns.data.slots[g[1]].worn end
    for _, k in ipairs(g) do
        for id in pairs(ns.data.slots[k].rows) do
            local item, worn = ns.data.items[id], wornIds[id]
            if not seen[id] and (worn or not (FeralSimDB.noPvp and item.src == PVP)) then
                seen[id] = true
                local v, sfx = ns.Worth(g, id, worn and worn.sfx)
                list[#list + 1] = { id = id, sfx = sfx, worth = v, up = v - low, worn = worn and true or false, name = item.name .. (ns.data.suffix[sfx] and " " .. ns.data.suffix[sfx] or ""), q = item.q, src = item.src }
            end
        end
    end
    table.sort(list, function(a, b) if a.worth ~= b.worth then return a.worth > b.worth end return a.id < b.id end)
    -- the best one that is not worn yet
    g.mine, g.top = nil, nil
    for i, r in ipairs(list) do
        -- equal ones share a rank
        r.rank = i > 1 and list[i - 1].worth - r.worth < 0.05 and list[i - 1].rank or i
        if not r.worn and not g.top then g.top = r end
        if r.worn and r.id == (g.weak and g.weak.id) then g.mine = r.rank end
    end
    g.list, g.version, g.low, g.gain = list, version, low, g.top and math.max(0, g.top.up) or 0
    return list, g
end

--- Where an item stands in a group: DPS over what would be replaced, rank, how many there are, worn, exact.
function ns.Place(g, id, sfx)
    local list = ns.List(g)
    local v, _, exact = ns.Worth(g, id, sfx)
    if not v then return end
    local rank, worn = 1, false
    for _, k in ipairs(g) do local w = ns.worn[k]; if w and w.id == id and (not sfx or w.sfx == sfx) then worn = true end end
    for _, r in ipairs(list) do if r.id ~= id and r.worth - v >= 0.05 then rank = rank + 1 end end
    return v - g.low, rank, #list, worn, exact
end

function ns.Nth(n)
    local t = n % 100
    return n .. ((t < 11 or t > 13) and ({ "st", "nd", "rd" })[n % 10] or "th")
end

function ns.Signed(v)
    if math.abs(v) < 0.05 then return "0.0" end
    return ("%+.1f"):format(v)
end
