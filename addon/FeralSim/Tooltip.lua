-- Two lines on the tooltip of every item that is in the rankings.
local _, ns = ...
local GREEN, RED, GOLD, DIM = { 0.2, 0.84, 0.65 }, { 0.93, 0.42, 0.42 }, { 0.97, 0.77, 0.28 }, { 0.62, 0.6, 0.69 }
local NAME = "|cffece9f2feral|r|cfff8c548sim|r"

-- in a raid the game may keep a value from addons
local function open(v) return v ~= nil and not (issecretvalue and issecretvalue(v)) end

function ns.Tip(tooltip, link)
    if not ns.data or not ns.worn then return end
    local id, _, bonus = ns.Link(link)
    local groups = id and ns.data.of[id]
    if not groups then return end
    local sfx = ns.Suffix(bonus)
    local about = ns.Changed() > 0 and "about " or ""
    for i, g in ipairs(groups) do
        local up, rank, count, worn, exact = ns.Place(g, id, sfx ~= 0 and sfx or nil)
        if up then
            -- a weapon for either hand has two places
            local title = #groups > 1 and ("%s |cff9e99b0%s|r"):format(i == 1 and NAME or "", g.label:lower()) or NAME
            if worn then
                tooltip:AddDoubleLine(title, "worn", 1, 1, 1, unpack(GOLD))
            else
                local color = up >= 0.05 and GREEN or up <= -0.05 and RED or DIM
                tooltip:AddDoubleLine(title, (exact and about or "at most ") .. ns.Signed(up) .. " DPS", 1, 1, 1, unpack(color))
            end
            local r, gr, b = unpack(DIM)
            local place = exact and ("%s of %d"):format(ns.Nth(rank), count) or "with another suffix"
            local right = worn and (g.gain >= 0.05 and ("best is %s"):format(ns.Signed(g.gain)) or "nothing better") or g.mine and ("yours is %s"):format(ns.Nth(g.mine)) or not g.known and "yours is not ranked" or ""
            tooltip:AddDoubleLine(place, right, r, gr, b, r, gr, b)
        end
    end
end

function ns.HookTooltips()
    TooltipDataProcessor.AddTooltipPostCall(Enum.TooltipDataType.Item, function(tooltip, data)
        if not tooltip or not tooltip.AddDoubleLine or tooltip:IsForbidden() then return end
        local link
        if TooltipUtil and TooltipUtil.GetDisplayedItem and tooltip.GetPrimaryTooltipData then
            local ok, _, l = pcall(TooltipUtil.GetDisplayedItem, tooltip)
            link = ok and l or nil
        end
        if not open(link) then link = data and data.hyperlink end
        if not open(link) then
            link = data and data.id
            if not open(link) then return end
            link = "item:" .. link
        end
        ns.Tip(tooltip, link)
    end)
end
