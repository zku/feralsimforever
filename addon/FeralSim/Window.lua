-- The window: every slot on the left, its ranked items on the right; and the boxes for the two texts.
local name, ns = ...
local C = ns.C
local SITE = "https://zku.github.io/feralsimforever/"
local W, H, LEFT, ROWS, ROW_H = 860, 549, 176, 14, 25
local win, slots, rows, cards, dialog, search, bar, thumb, empty, body
local picked, offset, shown = nil, 0, {}

local function link(r) return ("item:%d::::::::60::::%s"):format(r.id, r.sfx and r.sfx > 1 and "1:" .. r.sfx or "") end
local function icon(id) return id and id ~= 0 and (C_Item.GetItemIconByID(id)) or 134400 end
local function when(t)
    if date("%Y%m%d", t) == date("%Y%m%d") then return "today " .. date("%H:%M", t) end
    return date("%d.%m.%Y %H:%M", t)
end

local function filter()
    local list, q = ns.List(picked), search:GetText():lower()
    if q == "" then shown = list return end
    shown = {}
    for _, r in ipairs(list) do if r.name:lower():find(q, 1, true) or (r.src or ""):lower():find(q, 1, true) then shown[#shown + 1] = r end end
end

local function paintRows()
    offset = math.max(0, math.min(offset, #shown - ROWS))
    for i, row in ipairs(rows) do
        local r = shown[offset + i]
        row.item = r
        row:SetShown(r ~= nil)
        if r then
            local color = C.quality[r.q] or C.text
            local tint = r.worn and C.gold or color
            row.bg:SetVertexColor(unpack((offset + i) % 2 == 0 and C.odd or C.row))
            row.bar:SetVertexColor(unpack(tint))
            ns.Refade(row.tint, "HORIZONTAL", tint, r.worn and 0.3 or 0.2, tint, 0)
            row.rank:SetText(r.rank)
            row.rank:SetTextColor(unpack(r.worn and C.gold or C.dim))
            row.icon:SetTexture(icon(r.id))
            row.edge(color)
            row.name:SetText(r.name)
            row.name:SetTextColor(unpack(color))
            row.src:SetText(r.src ~= "Drop" and r.src or "")
            row.up:SetText(r.worn and "worn" or ns.Signed(r.up))
            row.up:SetTextColor(unpack(r.worn and C.gold or r.up >= 0.05 and C.green or r.up <= -0.05 and C.red or C.dim))
        end
    end
    local more = #shown > ROWS
    bar:SetShown(more)
    if more then
        local h = bar:GetHeight()
        thumb:SetHeight(math.max(24, h * ROWS / #shown))
        thumb:ClearAllPoints()
        thumb:SetPoint("TOP", 0, -(h - thumb:GetHeight()) * offset / (#shown - ROWS))
    end
end

function ns.Paint()
    if not win or not win:IsShown() then return end
    local d = ns.data
    local bosses = ns.page == "bosses"
    win.turn.text:SetText(bosses and "Items" or "Bosses")
    ns.PaintRaid()
    body:SetShown(d ~= nil and not bosses); empty:SetShown(d == nil and not bosses)
    if bosses then
        win.state:Hide(); win.dot:Hide()
        win.sub:SetText(ns.raid and "What to wear for each boss, worked out " .. when(ns.raid.time) or "What to wear for each boss")
        return
    end
    win.state:SetShown(d ~= nil); win.dot:SetShown(d ~= nil)
    if not d then win.sub:SetText("Your own rankings, on every item") return end
    win.sub:SetText(("%s, %.1f DPS%s, ranked %s"):format(d.class:sub(1, 1) .. d.class:sub(2):lower(), d.dps, d.boss and " against " .. d.boss or "", when(d.time)))
    local n = ns.Changed()
    win.state:SetText(n == 0 and "Matches your gear" or n == 1 and "1 item changed since" or n .. " items changed since")
    win.state:SetTextColor(unpack(n == 0 and C.green or C.gold)); win.dot:SetVertexColor(unpack(n == 0 and C.green or C.gold))
    local most
    for _, g in ipairs(d.groups) do ns.List(g); if not most or g.gain > most.gain then most = g end end
    picked = picked or most
    for i, s in ipairs(slots) do
        local g = d.groups[i]
        s.group = g
        s:SetShown(g ~= nil)
        if g then
            local on, w = g == picked, g.weak
            local item = w and d.items[w.id]
            s.on:SetShown(on); s.mark:SetShown(on)
            s.label:SetText(g.label)
            s.label:SetTextColor(unpack(on and C.text or C.dim))
            s.icon:SetTexture(icon(w and w.id)); s.icon:SetShown(w ~= nil and w.id ~= 0)
            s.edge(item and C.quality[item.q] or C.line)
            local best = g.gain < 0.05
            s.gain:SetText(best and (#g.list > 0 and "best" or "") or ns.Signed(g.gain))
            s.gain:SetTextColor(unpack(best and C.gold or C.green))
        end
    end
    local list = ns.List(picked)
    cards.mine.value:SetText(picked.mine and ns.Nth(picked.mine) or "not ranked")
    cards.mine.note:SetText(picked.mine and "of " .. #list or "")
    cards.best.value:SetText(list[1] and (picked.gain < 0.05 and "yours" or ns.Signed(picked.gain)) or "")
    cards.best.note:SetText(list[1] and picked.gain >= 0.05 and picked.top.name or "")
    cards.most.value:SetText(ns.Signed(most.gain))
    cards.most.note:SetText(most.label)
    cards.most.group = most
    filter()
    win.count:SetText(#shown == 1 and "1 item" or #shown .. " items")
    paintRows()
end

local function pick(g)
    picked, offset = g, 0
    ns.Paint()
end

-- ---------------------------------------------------------------- the texts

local function box(parent, w, h, inset)
    local f = CreateFrame("Frame", nil, parent)
    f:SetSize(w, h)
    ns.Fill(f, C.row):SetAllPoints()
    ns.Edge(f, C.line)
    local s = CreateFrame("ScrollFrame", nil, f)
    s:SetPoint("TOPLEFT", 8, -inset); s:SetPoint("BOTTOMRIGHT", -8, inset)
    local e = CreateFrame("EditBox", nil, s)
    e:SetMultiLine(true); e:SetAutoFocus(false); e:SetMaxLetters(0)
    e:SetWidth(w - 16); e:SetHeight(h - 2 * inset)
    e:SetFont(ns.Font(), 12, "")
    e:SetTextColor(unpack(C.dim))
    e:SetScript("OnEscapePressed", function() dialog:Hide() end)
    s:SetScrollChild(e)
    f:EnableMouse(true)
    f:SetScript("OnMouseDown", function() e:SetFocus() end)
    f.edit = e
    return f
end

local function makeDialog()
    dialog = CreateFrame("Frame", nil, win)
    dialog:SetPoint("TOPLEFT", 1, -60); dialog:SetPoint("BOTTOMRIGHT", -1, 1)
    dialog:SetFrameLevel(win:GetFrameLevel() + 50)
    dialog:EnableMouse(true); dialog:EnableMouseWheel(true)
    dialog:SetScript("OnMouseWheel", function() end)
    ns.Fill(dialog, C.bg):SetAllPoints()
    dialog.title = ns.Text(dialog, 18); dialog.title:SetPoint("TOPLEFT", 40, -34)
    dialog.what = ns.Text(dialog, 13, C.dim); dialog.what:SetPoint("TOPLEFT", 40, -62)
    dialog.what:SetWidth(W - 80); dialog.what:SetWordWrap(true); dialog.what:SetSpacing(4)
    dialog.box = box(dialog, W - 80, 210, 8); dialog.box:SetPoint("TOPLEFT", 40, -128)
    dialog.say = ns.Text(dialog, 13, C.red); dialog.say:SetPoint("TOPLEFT", 40, -352); dialog.say:SetWidth(W - 80); dialog.say:SetWordWrap(true)
    dialog.site = box(dialog, 330, 28, 7); dialog.site:SetPoint("BOTTOMLEFT", 40, 34)
    dialog.close = ns.Button(dialog, "Close", 100, 28, false, function() dialog:Hide() end)
    dialog.close:SetPoint("BOTTOMRIGHT", -40, 34)
    local e = dialog.site.edit
    e:SetScript("OnEditFocusGained", function() e:HighlightText() end)
    e:SetScript("OnTextChanged", function(_, user) if user then e:SetText(e.fixed); e:HighlightText() end end)

    -- a pasted text arrives letter by letter within one frame. The box keeps only its start: laying out all of it would take seconds
    local edit, got, n, at = dialog.box.edit, {}, 0, nil
    local function done(self)
        self:SetScript("OnUpdate", nil)
        if dialog.fixed then self:SetText(dialog.fixed); self:HighlightText() return end
        local text = table.concat(got, "", 1, n)
        if n < 20 then return end
        self:SetText(""); self:ClearFocus()
        if text:match("^%s*FSR") then
            local r, wrong = ns.ReadRaid(text)
            if r then r, wrong = ns.AcceptRaid(r) end
            if not r then dialog.say:SetText(wrong) return end
            FeralSimDB.raid = text:gsub("%s+", "")
            dialog:Hide(); ns.page = "bosses"; ns.Paint()
            return
        end
        local d, wrong = ns.Read(text)
        if d then d, wrong = ns.Accept(d) end
        if d then
            FeralSimDB.text, picked, offset = d.text, nil, 0
            ns.page = "items"
            dialog:Hide(); search:SetText("")
        else
            dialog.say:SetText(wrong)
        end
    end
    edit:SetScript("OnChar", function(self, c)
        if at ~= GetTime() then got, n, at = {}, 0, GetTime(); self:SetScript("OnUpdate", done) end
        n = n + 1; got[n] = c
    end)
end

local function open(title, what, fixed)
    if not dialog then makeDialog() end
    dialog.title:SetText(title); dialog.what:SetText(what); dialog.say:SetText("")
    dialog.fixed = fixed
    local e, s = dialog.box.edit, dialog.site.edit
    local _, class = UnitClass("player")
    s.fixed = SITE .. (class == "ROGUE" and "rogue/" or class == "PALADIN" and "paladin/" or "")
    s:SetText(s.fixed)
    e:SetMaxBytes(fixed and 0 or 2500)
    e:SetText(fixed or "")
    dialog:Show()
    e:SetFocus()
    if fixed then e:HighlightText() end
end

function ns.OpenExport()
    open("Export your character", "Copy this text with Ctrl+C, and paste it on the web page under Import. It has what you wear and what is in your bags. From there, bring back the rankings from Export, or your sets for the bosses from the tab Raid.", ns.Export())
end
function ns.OpenImport()
    open("Import from the web page", "The rankings from Export there, or your sets for the bosses from the tab Raid. Click into the box and press Ctrl+V. The game may stand still for a moment.", nil)
end

--- Takes over the sets for the bosses, if they are for this class.
function ns.AcceptRaid(r)
    local shown_, class = UnitClass("player")
    if r.class ~= class then return nil, ("These sets are for a %s, and you are a %s."):format(r.class:lower(), shown_:lower()) end
    ns.raid = r
    return r
end

--- Takes over rankings that were read, if they are for this class.
function ns.Accept(d)
    local shown_, class = UnitClass("player")
    if d.class ~= class then return nil, ("These rankings are for a %s, and you are a %s."):format(d.class:lower(), shown_:lower()) end
    ns.data = d
    ns.worn = nil
    ns.ReadGear()
    ns.Paint()
    return d
end

-- ---------------------------------------------------------------- building it

local function make()
    win = CreateFrame("Frame", "FeralSimWindow", UIParent)
    win:SetSize(W, H)
    win:SetPoint("CENTER")
    win:SetFrameStrata("HIGH"); win:SetToplevel(true); win:SetClampedToScreen(true)
    win:SetMovable(true); win:EnableMouse(true); win:RegisterForDrag("LeftButton")
    win:SetScript("OnDragStart", win.StartMoving)
    win:SetScript("OnDragStop", win.StopMovingOrSizing)
    tinsert(UISpecialFrames, "FeralSimWindow")
    ns.Fill(win, C.bg):SetAllPoints()
    ns.Edge(win, C.line)
    local head = ns.Fade(win, "VERTICAL", C.bg, 1, C.head, 1, "BACKGROUND")
    head:SetDrawLayer("BACKGROUND", 1)
    head:SetPoint("TOPLEFT", 1, -2); head:SetPoint("TOPRIGHT", -1, -2); head:SetHeight(58)
    local a, b = ns.Fade(win, "HORIZONTAL", C.green, 1, C.gold, 1, "ARTWORK"), ns.Fade(win, "HORIZONTAL", C.gold, 1, C.purple, 1, "ARTWORK")
    a:SetPoint("TOPLEFT"); a:SetSize(W / 2, 2); b:SetPoint("TOPRIGHT"); b:SetSize(W / 2, 2)

    local title = ns.Text(win, 19)
    title:SetPoint("TOPLEFT", 16, -13); title:SetText("feral|cfff8c548sim|r")
    win.sub = ns.Text(win, 12, C.dim); win.sub:SetPoint("TOPLEFT", 16, -37)
    win.dot = ns.Fill(win, C.green, "ARTWORK"); win.dot:SetSize(6, 6); win.dot:SetPoint("LEFT", win.sub, "RIGHT", 14, 0)
    win.state = ns.Text(win, 12, C.green); win.state:SetPoint("LEFT", win.dot, "RIGHT", 6, 0)
    local x = CreateFrame("Button", nil, win)
    x:SetSize(24, 24); x:SetPoint("TOPRIGHT", -8, -12)
    x.text = ns.Text(x, 15, C.dim, "CENTER"); x.text:SetPoint("CENTER"); x.text:SetText("X")
    x:SetScript("OnEnter", function() x.text:SetTextColor(unpack(C.text)) end)
    x:SetScript("OnLeave", function() x.text:SetTextColor(unpack(C.dim)) end)
    x:SetScript("OnClick", function() win:Hide() end)
    local import = ns.Button(win, "Import", 84, 24, true, ns.OpenImport); import:SetPoint("TOPRIGHT", -42, -14)
    local export = ns.Button(win, "Export", 84, 24, false, ns.OpenExport); export:SetPoint("RIGHT", import, "LEFT", -8, 0)

    win.turn = ns.Button(win, "Bosses", 84, 24, false, function() ns.page = ns.page == "bosses" and "items" or "bosses"; ns.Paint() end); win.turn:SetPoint("RIGHT", export, "LEFT", -8, 0)
    ns.MakeRaidPage(win)
    body = CreateFrame("Frame", nil, win); body:SetAllPoints()

    slots = {}
    for i = 1, 15 do
        local s = CreateFrame("Button", nil, body)
        s:SetSize(LEFT, 30); s:SetPoint("TOPLEFT", 16, -68 - (i - 1) * 31)
        ns.Fill(s, C.row):SetAllPoints()
        s.on = ns.Fade(s, "HORIZONTAL", C.gold, 0.26, C.gold, 0, "BORDER"); s.on:SetAllPoints()
        s.mark = ns.Fill(s, C.gold, "ARTWORK"); s.mark:SetPoint("TOPLEFT"); s.mark:SetPoint("BOTTOMLEFT"); s.mark:SetWidth(2)
        local p = CreateFrame("Frame", nil, s); p:SetSize(22, 22); p:SetPoint("LEFT", 7, 0)
        s.icon = p:CreateTexture(nil, "ARTWORK"); s.icon:SetPoint("TOPLEFT", 1, -1); s.icon:SetPoint("BOTTOMRIGHT", -1, 1); s.icon:SetTexCoord(0.08, 0.92, 0.08, 0.92)
        s.edge = ns.Edge(p, C.line)
        s.label = ns.Text(s, 13, C.dim); s.label:SetPoint("LEFT", p, "RIGHT", 8, 0)
        s.gain = ns.Text(s, 12, C.green, "RIGHT"); s.gain:SetPoint("RIGHT", -8, 0)
        local over = ns.Fill(s, C.text, "HIGHLIGHT", 0.05); over:SetAllPoints()
        s:SetScript("OnClick", function() pick(s.group) end)
        s:SetScript("OnEnter", function()
            local w = s.group.weak
            if w and w.id ~= 0 then GameTooltip:SetOwner(s, "ANCHOR_LEFT"); GameTooltip:SetHyperlink(link(w)); GameTooltip:Show() end
        end)
        s:SetScript("OnLeave", function() GameTooltip:Hide() end)
        slots[i] = s
    end

    local X, width = 16 + LEFT + 14, W - 16 - LEFT - 14 - 16
    local cw = (width - 16) / 3
    cards = { mine = ns.Card(body, "YOURS", C.gold, cw), best = ns.Card(body, "BEST IN THIS SLOT", C.green, cw), most = ns.Card(body, "MOST TO GAIN", C.blue, cw) }
    cards.mine:SetPoint("TOPLEFT", X, -68)
    cards.best:SetPoint("LEFT", cards.mine, "RIGHT", 8, 0)
    cards.most:SetPoint("LEFT", cards.best, "RIGHT", 8, 0)
    cards.most:SetScript("OnClick", function(self) if self.group then pick(self.group) end end)

    local function column(text, x_, justify)
        local t = ns.Text(body, 10, C.dim, justify)
        if justify == "RIGHT" then t:SetPoint("TOPRIGHT", body, "TOPLEFT", X + x_, -127) else t:SetPoint("TOPLEFT", X + x_, -127) end
        t:SetText(text)
    end
    local rw = width - 12
    column("RANK", 38, "RIGHT"); column("ITEM", 74); column("WHERE FROM", 350); column("DPS", rw - 10, "RIGHT")
    local area = CreateFrame("Frame", nil, body)
    area:SetPoint("TOPLEFT", X, -142); area:SetSize(width, ROWS * ROW_H)
    area:EnableMouseWheel(true)
    area:SetScript("OnMouseWheel", function(_, d) offset = offset - d * 3; paintRows() end)
    rows = {}
    for i = 1, ROWS do
        local r = CreateFrame("Button", nil, area)
        r:SetSize(rw, ROW_H - 1); r:SetPoint("TOPLEFT", 0, -(i - 1) * ROW_H)
        r.bg = ns.Fill(r, C.row); r.bg:SetAllPoints()
        r.tint = ns.Fade(r, "HORIZONTAL", C.gold, 0.2, C.gold, 0, "BORDER"); r.tint:SetPoint("TOPLEFT"); r.tint:SetPoint("BOTTOMLEFT"); r.tint:SetWidth(rw * 0.5)
        r.bar = ns.Fill(r, C.gold, "ARTWORK"); r.bar:SetPoint("TOPLEFT"); r.bar:SetPoint("BOTTOMLEFT"); r.bar:SetWidth(2)
        r.rank = ns.Text(r, 13, C.dim, "RIGHT"); r.rank:SetPoint("RIGHT", r, "LEFT", 38, 0)
        local p = CreateFrame("Frame", nil, r); p:SetSize(19, 19); p:SetPoint("LEFT", 47, 0)
        r.icon = p:CreateTexture(nil, "ARTWORK"); r.icon:SetPoint("TOPLEFT", 1, -1); r.icon:SetPoint("BOTTOMRIGHT", -1, 1); r.icon:SetTexCoord(0.08, 0.92, 0.08, 0.92)
        r.edge = ns.Edge(p, C.line)
        r.name = ns.Text(r, 13); r.name:SetPoint("LEFT", 74, 0); r.name:SetWidth(270)
        r.src = ns.Text(r, 12, C.dim); r.src:SetPoint("LEFT", 350, 0); r.src:SetWidth(rw - 350 - 62)
        r.up = ns.Text(r, 13, C.green, "RIGHT"); r.up:SetPoint("RIGHT", -10, 0)
        local over = ns.Fill(r, C.text, "HIGHLIGHT", 0.05); over:SetAllPoints()
        r:SetScript("OnEnter", function() GameTooltip:SetOwner(r, "ANCHOR_RIGHT"); GameTooltip:SetHyperlink(link(r.item)); GameTooltip:Show() end)
        r:SetScript("OnLeave", function() GameTooltip:Hide() end)
        -- shift puts the item into the chat, ctrl tries it on
        r:SetScript("OnClick", function() if IsModifiedClick() then local _, l = C_Item.GetItemInfo(link(r.item)); if l then HandleModifiedItemClick(l) end end end)
        rows[i] = r
    end
    bar = CreateFrame("Frame", nil, area); bar:SetPoint("TOPRIGHT"); bar:SetSize(6, ROWS * ROW_H - 1)
    ns.Fill(bar, C.row):SetAllPoints()
    thumb = CreateFrame("Button", nil, bar); thumb:SetSize(6, 40); thumb:SetPoint("TOP")
    ns.Fill(thumb, C.gold, "ARTWORK", 0.85):SetAllPoints()
    thumb:SetScript("OnMouseDown", function()
        local y, from = select(2, GetCursorPosition()), offset
        thumb:SetScript("OnUpdate", function()
            if not IsMouseButtonDown("LeftButton") then thumb:SetScript("OnUpdate", nil) return end
            local room = (bar:GetHeight() - thumb:GetHeight()) * bar:GetEffectiveScale()
            local to = math.floor(from + (y - select(2, GetCursorPosition())) / room * (#shown - ROWS) + 0.5)
            if to ~= offset then offset = to; paintRows() end
        end)
    end)

    local field = CreateFrame("Frame", nil, body); field:SetSize(210, 26); field:SetPoint("BOTTOMLEFT", X, 16)
    ns.Fill(field, C.button):SetAllPoints(); ns.Edge(field, C.line)
    search = CreateFrame("EditBox", nil, field)
    search:SetPoint("TOPLEFT", 9, 0); search:SetPoint("BOTTOMRIGHT", -9, 0)
    search:SetAutoFocus(false); search:SetFont(ns.Font(), 13, ""); search:SetTextColor(unpack(C.text))
    local hint = ns.Text(field, 13, C.off); hint:SetPoint("LEFT", 9, 0); hint:SetText("Item, boss or place")
    search:SetScript("OnTextChanged", function() hint:SetShown(search:GetText() == ""); offset = 0; if ns.data and picked then ns.Paint() end end)
    search:SetScript("OnEscapePressed", function() if search:GetText() == "" then search:ClearFocus() else search:SetText("") end end)
    search:SetScript("OnEnterPressed", function() search:ClearFocus() end)
    ns.Check(body, "Leave out PvP rank rewards", function() return FeralSimDB.noPvp end, function(v) FeralSimDB.noPvp = v; ns.Paint() end):SetPoint("LEFT", field, "RIGHT", 16, 0)
    win.count = ns.Text(body, 12, C.dim, "RIGHT"); win.count:SetPoint("BOTTOMRIGHT", -16, 23)

    empty = CreateFrame("Frame", nil, win); empty:SetAllPoints()
    local t = ns.Text(empty, 18); t:SetPoint("TOPLEFT", 40, -110); t:SetText("Bring your rankings into the game")
    for i, s in ipairs { { "1", "Export copies your gear, enchants and talents as text." }, { "2", "Import it on the web page, look over buffs and rotation, and press Rank every item." }, { "3", "Import takes the rankings. From then on every item says how much DPS it adds." } } do
        local nr = ns.Text(empty, 17, C.gold); nr:SetPoint("TOPLEFT", 40, -114 - i * 36); nr:SetText(s[1])
        local l = ns.Text(empty, 14, C.dim); l:SetPoint("LEFT", nr, "LEFT", 26, 0); l:SetText(s[2])
    end
    ns.Button(empty, "Export", 120, 30, true, ns.OpenExport):SetPoint("TOPLEFT", 40, -272)
    ns.Button(empty, "Import", 120, 30, false, ns.OpenImport):SetPoint("TOPLEFT", 170, -272)
    win:SetScript("OnShow", function() ns.ReadGear(); ns.Paint() end)
    win:Hide()
end

function FeralSim_Toggle()
    if not win then make() end
    win:SetShown(not win:IsShown())
end

--- A small button under the character window, left of the ones that WoWSims puts there.
local function characterButton()
    if not CharacterFrame then return end
    local b = CreateFrame("Button", "FeralSimCharacterButton", CharacterFrame, "UIPanelButtonTemplate")
    b:SetText("feralsim")
    b:SetSize(b:GetTextWidth() + 15, b:GetTextHeight() + 10)
    b:SetFrameLevel(CharacterFrame:GetFrameLevel() + 10)
    local function place()
        local left, bottom, right = nil, CharacterFrame:GetBottom(), CharacterFrame:GetRight()
        for _, o in ipairs({ CharacterFrame:GetChildren() }) do
            if o ~= b and o:IsShown() and o:GetObjectType() == "Button" and bottom and o:GetTop() and math.abs(o:GetTop() - bottom) < 4 and right - o:GetRight() < 200 then
                left = math.min(left or right, o:GetLeft())
            end
        end
        b:ClearAllPoints()
        b:SetPoint("TOPRIGHT", CharacterFrame, "BOTTOMRIGHT", left and left - right - 2 or 0, 0)
    end
    place()
    -- the others find their place when the window opens
    b:SetScript("OnShow", function() C_Timer.After(0, place) end)
    b:SetScript("OnClick", FeralSim_Toggle)
    b:SetScript("OnEnter", function() GameTooltip:SetOwner(b, "ANCHOR_RIGHT"); GameTooltip:SetText("Your rankings for every slot"); GameTooltip:Show() end)
    b:SetScript("OnLeave", function() GameTooltip:Hide() end)
end

-- ---------------------------------------------------------------- start

local f = CreateFrame("Frame")
f:RegisterEvent("PLAYER_LOGIN")
f:RegisterEvent("PLAYER_ENTERING_WORLD")
f:RegisterEvent("PLAYER_EQUIPMENT_CHANGED")
f:RegisterEvent("PLAYER_TARGET_CHANGED")
f:RegisterEvent("PLAYER_REGEN_DISABLED")
f:SetScript("OnEvent", function(_, event)
    if event == "PLAYER_LOGIN" then
        FeralSimDB = FeralSimDB or {}
        ns.version = C_AddOns.GetAddOnMetadata(name, "Version")
        local d = FeralSimDB.text and ns.Read(FeralSimDB.text)
        if d then ns.Accept(d) end
        local r = FeralSimDB.raid and ns.ReadRaid(FeralSimDB.raid)
        if r then ns.AcceptRaid(r) end
        ns.HookTooltips()
        characterButton()
    elseif event == "PLAYER_TARGET_CHANGED" then
        if ns.raid then ns.Remind(true) end
    elseif event == "PLAYER_REGEN_DISABLED" then
        if ns.raid then ns.Remind() end
    elseif ns.ReadGear() then
        ns.Paint()
        if ns.raid then ns.Remind() end
    end
end)
SLASH_FERALSIM1 = "/feralsim"
SLASH_FERALSIM2 = "/fsim"
SlashCmdList.FERALSIM = FeralSim_Toggle
