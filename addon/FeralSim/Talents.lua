-- Talents as the text the web page knows, e.g. "0500032-05-3": the rank of every talent, tree by tree.
-- The game names a talent by its TraitDefinition; the lists of them in the order of wowsims, and the way to read the ranks, come from the
-- WowSims Exporter (https://github.com/wowsims/exporter, MIT licence, Copyright (c) 2022 General Wrex; authors generalwrex, namreeb,
-- coolmodi, riotdog, polynomix), tools/gen_forever_talents.py.
local _, ns = ...
ns.trees = {
    DRUID = {
        { 134384, 134385, 134386, 134392, 134388, 134390, 134387, 134389, 134391, 134393, 134394, 142590, 134395, 134396, 134397, 134398 }, -- Balance
        { 134399, 134400, 134404, 134401, 134402, 134403, 134406, 134409, 134405, 134407, 134413, 134410, 134412, 134408, 134416, 134411, 134414, 134415, 134417, 145859 }, -- Feral Combat
        { 134418, 134419, 134383, 134381, 134380, 134378, 134377, 134379, 134376, 134375, 134373, 134382, 134372, 134370, 134374, 134371 }, -- Restoration
    },
    PALADIN = {
        { 134830, 145961, 134828, 142623, 134829, 134822, 134820, 134824, 135234, 134819, 142625, 134825, 142624, 134818, 145962, 134816, 134815 }, -- Holy
        { 134827, 135151, 135163, 135162, 135157, 135150, 135158, 142626, 135155, 142630, 135159, 135161, 135164, 135153, 135152, 142631, 142627 }, -- Protection
        { 135237, 135236, 135235, 135233, 135231, 135232, 134826, 135226, 135229, 135228, 135230, 135227, 145960, 135224, 135223, 142634, 135222 }, -- Retribution
    },
    ROGUE = {
        { 135272, 135253, 135252, 135251, 135247, 135269, 135250, 135248, 135246, 135244, 135245, 135243, 145964, 135242, 135241, 135240, 135239 }, -- Assassination
        { 135238, 135271, 145370, 135249, 135268, 135267, 135262, 135266, 135265, 135289, 135263, 138268, 135256, 135260, 145965, 135258, 135257, 135270, 135254 }, -- Combat
        { 135281, 135291, 135290, 135275, 135286, 135279, 135287, 135285, 135273, 135282, 135283, 135284, 142619, 135277, 135276, 135278, 135280, 142618 }, -- Subtlety
    },
}

local function config()
    if C_ClassTalents and C_ClassTalents.GetActiveConfigID then return C_ClassTalents.GetActiveConfigID() end
    if C_SpecializationInfo and C_SpecializationInfo.GetCombatConfigIDForSpecGroup then
        return C_SpecializationInfo.GetCombatConfigIDForSpecGroup(C_SpecializationInfo.GetActiveSpecGroup and C_SpecializationInfo.GetActiveSpecGroup() or 1)
    end
end

--- "" when the game does not tell.
function ns.Talents()
    local trees, id = ns.trees[select(2, UnitClass("player"))], C_Traits and config()
    local info = id and C_Traits.GetConfigInfo(id)
    if not trees or not info or not info.treeIDs then return "" end
    local ranks = {}
    for _, tree in ipairs(info.treeIDs) do
        for _, n in ipairs(C_Traits.GetTreeNodes(tree)) do
            local node = C_Traits.GetNodeInfo(id, n)
            local rank = node and (node.currentRank or node.ranksPurchased) or 0
            local entry = rank > 0 and node.activeEntry and C_Traits.GetEntryInfo(id, node.activeEntry.entryID)
            if entry and entry.definitionID then ranks[entry.definitionID] = rank end
        end
    end
    local text = {}
    for t, list in ipairs(trees) do
        local s = {}
        for i, d in ipairs(list) do s[i] = ranks[d] or 0 end
        text[t] = table.concat(s):gsub("0+$", "")
    end
    return (table.concat(text, "-"):gsub("%-+$", ""))
end
