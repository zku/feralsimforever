-- The page of the bosses in the window, and the small reminder when one is targeted.
local _, ns = ...
local C = ns.C
local W, LEFT, RH = 860, 236, 18
local page, list, rows, note, chosen, toast
local shut = {}

local function icon(id) return id and id ~= 0 and (C_Item.GetItemIconByID(id)) or 134400 end
local function link(w) return ("item:%d::::::::60::::%s"):format(w.id, w.sfx > 1 and "1:" .. w.sfx or "") end
local function hint(f, get)
    f:SetScript("OnEnter", function() local w = get(); if w and w.id ~= 0 then GameTooltip:SetOwner(f, "ANCHOR_RIGHT"); GameTooltip:SetHyperlink(link(w)); GameTooltip:Show() end end)
    f:SetScript("OnLeave", function() GameTooltip:Hide() end)
end
local function picture(parent, size)
    local p = CreateFrame("Frame", nil, parent)
    p:SetSize(size, size)
    p.icon = p:CreateTexture(nil, "ARTWORK"); p.icon:SetPoint("TOPLEFT", 1, -1); p.icon:SetPoint("BOTTOMRIGHT", -1, 1); p.icon:SetTexCoord(0.08, 0.92, 0.08, 0.92)
    p.edge = ns.Edge(p, C.line)
    return p
end
--- One swap: the new item, and small beside it what it replaces.
local function swapRow(parent, width, height)
    local r = CreateFrame("Button", nil, parent)
    r:SetSize(width, height)
    ns.Fill(r, C.row):SetAllPoints()
    r.tint = ns.Fade(r, "HORIZONTAL", C.gold, 0.18, C.gold, 0, "BORDER"); r.tint:SetPoint("TOPLEFT"); r.tint:SetPoint("BOTTOMLEFT"); r.tint:SetWidth(width * 0.5)
    r.pic = picture(r, height - 6); r.pic:SetPoint("LEFT", 5, 0)
    r.name = ns.Text(r, 13); r.name:SetPoint("LEFT", r.pic, "RIGHT", 8, 0)
    r.note = ns.Text(r, 11, C.dim, "RIGHT"); r.note:SetPoint("RIGHT", -8, 0)
    r.name:SetPoint("RIGHT", r.note, "LEFT", -8, 0)
    hint(r, function() return r.want end)
    function r.Fill(m)
        local i, away = ns.Named(m.want), not ns.Find(m.want)
        local color = C.quality[i.q] or C.text
        r.want = m.want
        r.pic.icon:SetTexture(icon(m.want.id)); r.pic.edge(color)
        r.name:SetText(i.name); r.name:SetTextColor(unpack(away and C.dim or color))
        ns.Refade(r.tint, "HORIZONTAL", color, away and 0.05 or 0.2, color, 0)
        local old = m.have.id ~= 0 and (ns.raid.items[m.have.sfx > 0 and m.have.id .. "." .. m.have.sfx or tostring(m.have.id)] or ns.data and ns.data.items[m.have.id])
        r.note:SetText(away and "not in your bags" or old and "for " .. old.name or ns.SLOT[m.slot]:lower())
        r.note:SetTextColor(unpack(away and C.red or C.dim))
        return not away
    end
    return r
end

function ns.PaintRaid()
    if not page then return end
    local r = ns.raid
    page:SetShown(ns.page == "bosses")
    if ns.page ~= "bosses" then return end
    page.empty:SetShown(r == nil); page.full:SetShown(r ~= nil)
    if not r then return end
    chosen = chosen or r.bosses[1]
    local n, zone = 0, nil
    for _, l in ipairs(list) do l:Hide() end
    for _, b in ipairs(r.bosses) do
        if b.raid ~= zone then
            zone = b.raid; n = n + 1
            local l = list[n]; l.boss = nil; l:Show(); l.on:Hide(); l.mark:Hide()
            l.name:SetText(zone); l.name:SetTextColor(unpack(C.off)); l.up:SetText("")
        end
        n = n + 1
        local l, on = list[n], b == chosen
        l.boss = b; l:Show(); l.on:SetShown(on); l.mark:SetShown(on)
        l.name:SetText(b.name); l.name:SetTextColor(unpack(on and C.text or C.dim))
        l.up:SetText(b.swaps and ns.Signed(b.gain) or "")
    end
    page.title:SetText(chosen.name)
    page.gain:SetText(chosen.swaps and ns.Signed(chosen.gain) .. " DPS over your usual set" or "Your usual set is best")
    page.gain:SetTextColor(unpack(chosen.swaps and C.green or C.dim))
    local todo, can = ns.Missing(chosen.set), false
    for i, row in ipairs(rows) do
        row:SetShown(todo[i] ~= nil)
        if todo[i] then can = row.Fill(todo[i]) or can end
    end
    page.said:SetText(#todo == 0 and "You wear all of it." or #todo == 1 and "One item to change" or #todo .. " items to change")
    page.said:SetTextColor(unpack(#todo == 0 and C.green or C.text))
    page.on:SetShown(can)
end

function ns.MakeRaidPage(win)
    page = CreateFrame("Frame", nil, win); page:SetAllPoints()
    page.full = CreateFrame("Frame", nil, page); page.full:SetAllPoints()
    list = {}
    for i = 1, 26 do
        local l = CreateFrame("Button", nil, page.full)
        l:SetSize(LEFT, RH); l:SetPoint("TOPLEFT", 16, -68 - (i - 1) * RH)
        l.on = ns.Fade(l, "HORIZONTAL", C.gold, 0.26, C.gold, 0, "BORDER"); l.on:SetAllPoints()
        l.mark = ns.Fill(l, C.gold, "ARTWORK"); l.mark:SetPoint("TOPLEFT"); l.mark:SetPoint("BOTTOMLEFT"); l.mark:SetWidth(2)
        l.name = ns.Text(l, 12.5, C.dim); l.name:SetPoint("LEFT", 9, 0)
        l.up = ns.Text(l, 12, C.green, "RIGHT"); l.up:SetPoint("RIGHT", -8, 0)
        local over = ns.Fill(l, C.text, "HIGHLIGHT", 0.05); over:SetAllPoints()
        l:SetScript("OnClick", function() if l.boss then chosen = l.boss; ns.PaintRaid() end end)
        list[i] = l
    end
    local X, width = 16 + LEFT + 20, W - LEFT - 52
    page.title = ns.Text(page.full, 18); page.title:SetPoint("TOPLEFT", X, -72)
    page.gain = ns.Text(page.full, 13, C.green); page.gain:SetPoint("TOPLEFT", X, -98)
    page.said = ns.Text(page.full, 13); page.said:SetPoint("TOPLEFT", X, -128)
    rows = {}
    for i = 1, 11 do rows[i] = swapRow(page.full, width, 27); rows[i]:SetPoint("TOPLEFT", X, -148 - (i - 1) * 28) end
    page.on = ns.Button(page.full, "Put it on", 120, 28, true, function() ns.PutOn(chosen.set) end); page.on:SetPoint("BOTTOMLEFT", X, 16)
    ns.Button(page.full, "Your usual set", 120, 28, false, function() ns.PutOn(ns.raid.usual) end):SetPoint("LEFT", page.on, "RIGHT", 10, 0)
    ns.Check(page.full, "Remind me when I target a boss", function() return not FeralSimDB.quiet end, function(v) FeralSimDB.quiet = not v or nil end):SetPoint("BOTTOMRIGHT", -16, 21)
    page.empty = CreateFrame("Frame", nil, page); page.empty:SetAllPoints()
    local t = ns.Text(page.empty, 18); t:SetPoint("TOPLEFT", 40, -110); t:SetText("The best set for every boss")
    for i, s in ipairs { "Export here, and import it on the web page. Your bags go along.", "Open the tab Raid there, and What to wear. It finds the best set for each boss.", "Press Copy for the addon, and take the text over with Import." } do
        local nr = ns.Text(page.empty, 17, C.gold); nr:SetPoint("TOPLEFT", 40, -114 - i * 36); nr:SetText(tostring(i))
        local l = ns.Text(page.empty, 14, C.dim); l:SetPoint("LEFT", nr, "LEFT", 26, 0); l:SetText(s)
    end
end

-- ---------------------------------------------------------------- the reminder

local function makeToast()
    toast = CreateFrame("Frame", "FeralSimReminder", UIParent)
    toast:SetSize(340, 120)
    local at = FeralSimDB.at
    if at then toast:SetPoint("TOPLEFT", UIParent, "BOTTOMLEFT", at[1], at[2]) else toast:SetPoint("TOP", 0, -150) end
    toast:SetFrameStrata("HIGH"); toast:SetClampedToScreen(true); toast:SetMovable(true); toast:EnableMouse(true); toast:RegisterForDrag("LeftButton")
    toast:SetScript("OnDragStart", toast.StartMoving)
    toast:SetScript("OnDragStop", function() toast:StopMovingOrSizing(); FeralSimDB.at = { toast:GetLeft(), toast:GetTop() } end)
    ns.Fill(toast, C.bg, nil, 0.96):SetAllPoints()
    ns.Edge(toast, C.line)
    local bar = ns.Fade(toast, "HORIZONTAL", C.green, 1, C.gold, 1, "ARTWORK"); bar:SetPoint("TOPLEFT"); bar:SetPoint("TOPRIGHT"); bar:SetHeight(2)
    toast.gain = ns.Text(toast, 13, C.green, "RIGHT"); toast.gain:SetPoint("TOPRIGHT", -12, -14)
    toast.name = ns.Text(toast, 15); toast.name:SetPoint("TOPLEFT", 12, -12); toast.name:SetPoint("RIGHT", toast.gain, "LEFT", -8, 0)
    toast.rows = {}
    for i = 1, 6 do toast.rows[i] = swapRow(toast, 316, 27); toast.rows[i]:SetPoint("TOPLEFT", 12, -38 - (i - 1) * 28) end
    toast.on = ns.Button(toast, "Put it on", 100, 26, true, function() ns.PutOn(toast.boss.set) end); toast.on:SetPoint("BOTTOMLEFT", 12, 11)
    toast.no = ns.Button(toast, "Not now", 84, 26, false, function() shut[toast.boss.id] = true; toast:Hide() end); toast.no:SetPoint("LEFT", toast.on, "RIGHT", 8, 0)
    toast.more = ns.Text(toast, 12, C.dim, "RIGHT"); toast.more:SetPoint("BOTTOMRIGHT", -12, 18)
    toast:Hide()
end

--- Shows what to change for the targeted boss, or hides the reminder when nothing is left to do.
function ns.Remind(new)
    local b = new and ns.Target() or toast and toast:IsShown() and toast.boss
    if not b or FeralSimDB.quiet or InCombatLockdown() or shut[b.id] then if toast and (InCombatLockdown() or not b) then toast:Hide() end return end
    local todo, can = ns.Missing(b.set), false
    for _, m in ipairs(todo) do can = can or ns.Find(m.want) ~= nil end
    if not can then if toast then toast:Hide() end return end
    if not toast then makeToast() end
    toast.boss = b
    toast.name:SetText(b.name)
    toast.gain:SetText(b.swaps and ns.Signed(b.gain) .. " DPS" or "back to your usual set")
    toast.gain:SetTextColor(unpack(b.swaps and C.green or C.dim))
    local n = math.min(#todo, #toast.rows)
    for i, row in ipairs(toast.rows) do row:SetShown(i <= n); if i <= n then row.Fill(todo[i]) end end
    toast.more:SetText(#todo > n and "and " .. #todo - n .. " more" or "")
    toast:SetHeight(38 + n * 28 + 46)
    toast:Show()
end
