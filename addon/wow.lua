-- A small stand-in for the game: enough of its functions to run the addon outside of it, and to work out where everything would be.
local W = { frames = {}, now = 1000, gear = {}, class = "DRUID", class_name = "Druid", race = { "Tauren", "Tauren" }, faction = "Horde", nodes = {}, tip = nil }
local width = function(text, size) return #text * size * 0.5 end
function W.measure(f) width = f end

local function plain(t) return (tostring(t or ""):gsub("|c%x%x%x%x%x%x%x%x", ""):gsub("|r", "")) end
local M = {}
M.__index = M
local function new(kind, parent)
    local o = setmetatable({ kind = kind, parent = parent, points = {}, kids = {}, scripts = {}, shown = true, w = 0, h = 0, text = "", layer = "ARTWORK" }, M)
    if parent then parent.kids[#parent.kids + 1] = o end
    return o
end
local AT = { TOPLEFT = { 0, 0 }, TOP = { 0.5, 0 }, TOPRIGHT = { 1, 0 }, LEFT = { 0, 0.5 }, CENTER = { 0.5, 0.5 }, RIGHT = { 1, 0.5 }, BOTTOMLEFT = { 0, 1 }, BOTTOM = { 0.5, 1 }, BOTTOMRIGHT = { 1, 1 } }
function M:SetPoint(p, a, b, c, d)
    assert(AT[p], "no such point: " .. tostring(p))
    local rel, rp, x, y = self.parent, p, 0, 0
    if type(a) == "table" then rel = a; if type(b) == "string" then rp, x, y = b, c or 0, d or 0 else x, y = b or 0, c or 0 end
    elseif type(a) == "number" then x, y = a, b or 0 end
    assert(rel ~= self and AT[rp])
    self.points[p] = { rel, rp, x, y }
end
function M:SetAllPoints() self.points = {}; self:SetPoint("TOPLEFT"); self:SetPoint("BOTTOMRIGHT") end
function M:ClearAllPoints() self.points = {} end
function M:SetSize(w, h) self.w, self.h = w, h end
function M:SetWidth(w) self.w = w end
function M:SetHeight(h) self.h = h end
--- left, top, right, bottom, measured from the top left of the screen
function M:Rect()
    if not self.parent then return 0, 0, 1366, 768 end
    local w, h = self.w, self.h
    if self.kind == "FontString" then
        if h == 0 then h = self.size * 1.2 end
        if w == 0 then w = width(plain(self.text), self.size) end
    end
    local xs, ys = {}, {}
    for p, a in pairs(self.points) do
        local l, t, r, b = a[1]:Rect()
        xs[AT[p][1]] = l + (r - l) * AT[a[2]][1] + a[3]
        ys[AT[p][2]] = t + (b - t) * AT[a[2]][2] - a[4]
    end
    local function span(at, size)
        if at[0] and at[1] then return at[0], at[1] end
        if at[0] then return at[0], at[0] + size end
        if at[1] then return at[1] - size, at[1] end
        assert(at[0.5], "a region without a place: " .. self.kind .. " " .. plain(self.text))
        return at[0.5] - size / 2, at[0.5] + size / 2
    end
    local l, r = span(xs, w)
    local t, b = span(ys, h)
    return l, t, r, b
end
function M:GetWidth() if not next(self.points) then return self.w end local l, _, r = self:Rect(); return r - l end
function M:GetHeight() if not next(self.points) then return self.h end local _, t, _, b = self:Rect(); return b - t end
function M:GetLeft() return (self:Rect()) end
function M:GetRight() return (select(3, self:Rect())) end
-- the game counts from the bottom of the screen
function M:GetTop() return 768 - select(2, self:Rect()) end
function M:GetBottom() return 768 - select(4, self:Rect()) end
function M:GetObjectType() return self.kind end
function M:GetChildren() local t = {}; for _, k in ipairs(self.kids) do if k.kind ~= "Texture" and k.kind ~= "FontString" then t[#t + 1] = k end end; return unpack(t) end
function M:GetTextWidth() return width(self.text, 12) end
function M:GetTextHeight() return 12 end
function M:GetStringWidth() return width(plain(self.text), self.size) end
function M:GetEffectiveScale() return 1 end
function M:GetFrameLevel() return self.level or 1 end
function M:SetFrameLevel(n) self.level = n end
function M:SetScript(k, f) self.scripts[k] = f end
function M:Run(k, ...) if self.scripts[k] then return self.scripts[k](self, ...) end end
function M:Click() self:Run("OnClick", "LeftButton") end
function M:IsShown() return self.shown end
function M:Show() if not self.shown then self.shown = true; self:Run("OnShow") end end
function M:Hide() self.shown = false end
function M:SetShown(s) if s then self:Show() else self:Hide() end end
function M:CreateTexture(_, layer) local t = new("Texture", self); t.layer = layer or "ARTWORK"; return t end
function M:CreateFontString(_, layer) local t = new("FontString", self); t.layer, t.size = layer, 12; return t end
function M:SetFont(path, size) assert(path and size); self.font, self.size = path, size; return true end
function M:SetText(t) self.text = tostring(t == nil and "" or t); self:Run("OnTextChanged", false) end
function M:GetText() return self.text end
function M:SetTextColor(r, g, b) assert(r and g and b); self.color = { r, g, b } end
function M:SetVertexColor(r, g, b, a) assert(r and g and b); self.color, self.alpha = { r, g, b }, a or 1 end
function M:SetTexture(t) self.texture = t end
function M:SetGradient(way, a, b) assert(way == "HORIZONTAL" or way == "VERTICAL"); self.gradient = { way, a, b } end
function M:SetJustifyH(j) self.justify = j end
function M:SetDrawLayer(l, n) self.layer, self.sub = l, n end
function M:SetScrollChild(c) c:SetPoint("TOPLEFT", self, "TOPLEFT"); self.child = c end
function M:SetWordWrap(w) self.wrap = w end
for _, f in ipairs { "SetShadowColor", "SetShadowOffset", "SetSpacing", "SetTexCoord", "EnableMouse", "EnableMouseWheel", "SetMovable", "SetToplevel", "SetClampedToScreen", "RegisterForDrag", "SetFrameStrata", "SetMultiLine", "SetAutoFocus", "SetMaxLetters", "SetMaxBytes", "HighlightText", "SetFocus", "ClearFocus", "StartMoving", "StopMovingOrSizing" } do M[f] = function() end end
function M:RegisterEvent(e) self.events = self.events or {}; self.events[e] = true end
function M:Paste(text) for i = 1, #text do self:Run("OnChar", text:sub(i, i)) end; self:Run("OnUpdate") end
-- the tooltip
function M:IsForbidden() return false end
function M:SetOwner() self.lines = {} end
function M:AddDoubleLine(l, r, ...) assert(select("#", ...) == 6); self.lines[#self.lines + 1] = { plain(l), plain(r) } end
function M:SetHyperlink(l) self.link = l; if W.hook then W.hook(self, { hyperlink = l }) end end

UIParent = new("Frame")
function CreateFrame(kind, name, parent)
    local f = new(kind, parent or UIParent)
    if name then _G[name] = f end
    W.frames[#W.frames + 1] = f
    return f
end
CharacterFrame = CreateFrame("Frame"); CharacterFrame:SetSize(540, 424); CharacterFrame:SetPoint("TOPLEFT", 16, -116); CharacterFrame:Hide()
WSECharacterFrameButton = CreateFrame("Button", nil, CharacterFrame); WSECharacterFrameButton:SetSize(60, 22); WSECharacterFrameButton:SetPoint("TOPRIGHT", CharacterFrame, "BOTTOMRIGHT", 0, 0)
C_Timer = { After = function(_, f) f() end }
GameTooltip = CreateFrame("GameTooltip"); GameTooltip:SetPoint("CENTER"); GameTooltip:Hide(); GameTooltip.lines = {}
UISpecialFrames, SlashCmdList, tinsert, date, unpack = {}, {}, table.insert, os.date, unpack or table.unpack
STANDARD_TEXT_FONT = "Fonts\\FRIZQT__.TTF"
Enum = { TooltipDataType = { Item = 0 } }
TooltipDataProcessor = { AddTooltipPostCall = function(_, f) W.hook = f end }
C_Item = { GetItemIconByID = function(i) return i end, GetItemInfo = function() end, GetItemInfoInstant = function(l) local i = tonumber(l:match("item:(%d+)")); return i, "", "", W.kinds and W.kinds[i] or "INVTYPE_HEAD" end }
-- the bags are one list; what is picked up lies on the cursor, and changes places with what was worn
W.bags, W.guid, W.combat = {}, nil, false
local cursor
C_Container = { GetContainerNumSlots = function(b) return b == 0 and 40 or 0 end, GetContainerItemLink = function(b, p) return b == 0 and W.bags[p] or nil end, PickupContainerItem = function(_, p) cursor = p end }
function ClearCursor() cursor = nil end
function EquipCursorItem(slot) assert(cursor and not W.combat); W.bags[cursor], W.gear[slot] = W.gear[slot], W.bags[cursor]; cursor = nil; W.fire("PLAYER_EQUIPMENT_CHANGED") end
function InCombatLockdown() return W.combat end
function UnitExists() return W.guid ~= nil end
function UnitGUID() return W.guid end
function UnitName() return W.target end
function UnitIsDead() return false end
C_AddOns = { GetAddOnMetadata = function() return "test" end }
function CreateColor(r, g, b, a) return { r, g, b, a } end
function GetLocale() return "enUS" end
function GetTime() return W.now end
function GetInventoryItemLink(_, slot) return W.gear[slot] end
function UnitClass() return W.class_name, W.class end
function UnitRace() return W.race[1], W.race[2] end
function UnitFactionGroup() return W.faction end
function UnitLevel() return 60 end
function IsModifiedClick() return false end
C_ClassTalents = { GetActiveConfigID = function() return 1 end }
C_Traits = { GetConfigInfo = function() return { treeIDs = { 1 } } end, GetTreeNodes = function() local t = {}; for i in ipairs(W.nodes) do t[i] = i end; return t end,
    GetNodeInfo = function(_, n) return { currentRank = W.nodes[n][2], activeEntry = { entryID = n } } end, GetEntryInfo = function(_, e) return { definitionID = W.nodes[e][1] } end }

--- Loads the addon the way the game does, in the order of its .toc.
function W.load(dir)
    local ns = {}
    for line in io.lines(dir .. "/FeralSim.toc") do
        line = line:gsub("%s+$", "")
        if line:match("%.lua$") then assert(loadfile(dir .. "/" .. line))("FeralSim", ns) end
    end
    W.fire("PLAYER_LOGIN")
    return ns
end
function W.fire(event, ...) for _, f in ipairs(W.frames) do if f.events and f.events[event] then f:Run("OnEvent", event, ...) end end end
return W
