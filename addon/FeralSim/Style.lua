-- Colours, fonts and the few building blocks of the window.
local _, ns = ...
local WHITE = "Interface\\Buttons\\WHITE8X8"
local function hex(s) return { tonumber(s:sub(1, 2), 16) / 255, tonumber(s:sub(3, 4), 16) / 255, tonumber(s:sub(5, 6), 16) / 255 } end
local C = {
    bg = hex "0f0e13", head = hex "1d1c27", line = hex "323041", button = hex "21202d", over = hex "2d2b3c", row = hex "16161f", odd = hex "121219",
    text = hex "ece9f2", dim = hex "8f8ba1", off = hex "5c5969", dark = hex "17130a",
    gold = hex "f8c548", green = hex "33d6a6", purple = hex "b17ef4", red = hex "ea6a6a", blue = hex "8cbdff",
}
C.quality = { [0] = hex "8f8ba1", C.text, hex "3ddc5a", hex "459eff", hex "bf6bff", hex "ff9a3d" }
ns.C = C

--- Expressway, if an addon has registered it, else the narrow font of the game.
function ns.Font()
    if ns.font then return ns.font end
    local lsm = LibStub and LibStub("LibSharedMedia-3.0", true)
    if lsm then
        for name, path in pairs(lsm:HashTable("font") or {}) do
            if name:lower() == "expressway" then ns.font = path; return path end
        end
    end
    -- the narrow font has only Latin letters
    local latin = ({ enUS = 1, enGB = 1, deDE = 1, frFR = 1, esES = 1, esMX = 1, itIT = 1, ptBR = 1 })[GetLocale()]
    ns.font = latin and "Fonts\\ARIALN.TTF" or STANDARD_TEXT_FONT
    return ns.font
end

function ns.Text(parent, size, color, justify)
    local t = parent:CreateFontString(nil, "OVERLAY")
    if not t:SetFont(ns.Font(), size, "") then t:SetFont(STANDARD_TEXT_FONT, size, "") end
    t:SetTextColor(unpack(color or C.text))
    t:SetShadowColor(0, 0, 0, 0.9)
    t:SetShadowOffset(1, -1)
    t:SetJustifyH(justify or "LEFT")
    t:SetWordWrap(false)
    return t
end

function ns.Fill(parent, color, layer, alpha)
    local t = parent:CreateTexture(nil, layer or "BACKGROUND")
    t:SetTexture(WHITE)
    t:SetVertexColor(color[1], color[2], color[3], alpha or 1)
    return t
end

--- `way` is HORIZONTAL (from the left) or VERTICAL (from the bottom).
function ns.Fade(parent, way, from, a, to, b, layer)
    local t = parent:CreateTexture(nil, layer or "BORDER")
    t:SetTexture(WHITE)
    ns.Refade(t, way, from, a, to, b)
    return t
end
function ns.Refade(t, way, from, a, to, b) t:SetGradient(way, CreateColor(from[1], from[2], from[3], a), CreateColor(to[1], to[2], to[3], b)) end

--- A frame of one pixel around `f`; returns a function that colours it.
function ns.Edge(f, color)
    local e = {}
    for i, p in ipairs { { "TOPLEFT", "TOPRIGHT" }, { "BOTTOMLEFT", "BOTTOMRIGHT" }, { "TOPLEFT", "BOTTOMLEFT" }, { "TOPRIGHT", "BOTTOMRIGHT" } } do
        local t = ns.Fill(f, color, "BORDER")
        t:SetDrawLayer("BORDER", 7)
        t:SetPoint(p[1]); t:SetPoint(p[2])
        if i < 3 then t:SetHeight(1) else t:SetWidth(1) end
        e[i] = t
    end
    return function(c) for _, t in ipairs(e) do t:SetVertexColor(c[1], c[2], c[3], 1) end end
end

function ns.Button(parent, label, width, height, gold, click)
    local b = CreateFrame("Button", nil, parent)
    b:SetSize(width, height)
    local bg = ns.Fill(b, gold and C.gold or C.button)
    bg:SetAllPoints()
    local edge = ns.Edge(b, gold and C.gold or C.line)
    b.text = ns.Text(b, 13, gold and C.dark or C.text, "CENTER")
    if gold then b.text:SetShadowOffset(0, 0) end
    b.text:SetPoint("CENTER")
    b.text:SetText(label)
    b:SetScript("OnEnter", function() if gold then bg:SetVertexColor(1, 0.84, 0.42) else bg:SetVertexColor(unpack(C.over)); edge(C.off) end end)
    b:SetScript("OnLeave", function() if gold then bg:SetVertexColor(unpack(C.gold)) else bg:SetVertexColor(unpack(C.button)); edge(C.line) end end)
    b:SetScript("OnClick", click)
    return b
end

--- A box with a coloured bar on the left: label, big value and a remark.
function ns.Card(parent, label, color, width)
    local c = CreateFrame("Button", nil, parent)
    c:SetSize(width, 50)
    ns.Fill(c, C.row):SetAllPoints()
    ns.Fade(c, "VERTICAL", color, 0.16, color, 0, "BACKGROUND"):SetAllPoints()
    ns.Edge(c, C.line)
    local bar = ns.Fill(c, color, "ARTWORK")
    bar:SetPoint("TOPLEFT", 1, -1); bar:SetPoint("BOTTOMLEFT", 1, 1); bar:SetWidth(2)
    c.label = ns.Text(c, 10, C.dim)
    c.label:SetPoint("TOPLEFT", 12, -9)
    c.label:SetText(label)
    c.value = ns.Text(c, 17, color)
    c.value:SetPoint("BOTTOMLEFT", 12, 8)
    c.note = ns.Text(c, 11, C.dim, "RIGHT")
    c.note:SetPoint("BOTTOMRIGHT", -10, 10)
    c.note:SetPoint("LEFT", c.value, "RIGHT", 8, 0)
    return c
end

function ns.Check(parent, label, get, set)
    local b = CreateFrame("Button", nil, parent)
    b:SetHeight(18)
    local box = CreateFrame("Frame", nil, b)
    box:SetSize(15, 15); box:SetPoint("LEFT")
    ns.Fill(box, C.button):SetAllPoints()
    ns.Edge(box, C.line)
    local on = ns.Fill(box, C.gold, "ARTWORK")
    on:SetPoint("TOPLEFT", 4, -4); on:SetPoint("BOTTOMRIGHT", -4, 4)
    local t = ns.Text(b, 12, C.dim)
    t:SetPoint("LEFT", box, "RIGHT", 7, 0)
    t:SetText(label)
    b:SetWidth(24 + t:GetStringWidth())
    on:SetShown(get() and true or false)
    b:SetScript("OnClick", function() set(not get()); on:SetShown(get() and true or false) end)
    return b
end
