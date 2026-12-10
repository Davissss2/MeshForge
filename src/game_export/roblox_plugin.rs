// Unified 4-in-1 MeshForge -> Roblox Studio Bridge Plugin (UI + Anim + VFX + 3D Models + Live Auto-Sync)
// Install once: Save as %LOCALAPPDATA%\Roblox\Plugins\MeshForgeStudioBridge.luau

pub fn build_unified_roblox_plugin_luau() -> String {
    r#"-- =====================================================================
-- MeshForge Studio Bridge — Unified Roblox Studio Plugin
-- One plugin for EVERYTHING: UI + Animations + VFX + 3D Models + Auto-Sync
-- Install: Save as %LOCALAPPDATA%\Roblox\Plugins\MeshForgeStudioBridge.luau
-- Enable:  Game Settings -> Security -> Allow HTTP Requests
-- =====================================================================
local HttpService = game:GetService("HttpService")
local toolbar = plugin:CreateToolbar("MeshForge")

local panelBtn = toolbar:CreateButton(
    "Studio Bridge",
    "Open unified MeshForge Bridge (UI, Animations, VFX & 3D Models)",
    "rbxassetid://6031094678"
)
local syncNowBtn = toolbar:CreateButton(
    "Sync Active UI",
    "1-Click pull active MeshForge UI into StarterGui",
    "rbxassetid://6031280882"
)
local syncAnimBtn = toolbar:CreateButton(
    "Sync Anim",
    "1-Click pull active MeshForge Animation onto selected/target NPC",
    "rbxassetid://6034287594"
)
local syncModelBtn = toolbar:CreateButton(
    "Sync 3D/VFX",
    "1-Click pull active MeshForge 3D Model into Workspace",
    "rbxassetid://6022668888"
)

local widgetInfo = DockWidgetPluginGuiInfo.new(
    Enum.InitialDockState.Float, false, false, 310, 460, 270, 340
)
local widget = plugin:CreateDockWidgetPluginGui("MeshForgeStudioBridgeWidget", widgetInfo)
widget.Title = "MeshForge Studio Bridge (4-in-1)"

local bg = Instance.new("ScrollingFrame", widget)
bg.Size = UDim2.fromScale(1, 1)
bg.CanvasSize = UDim2.fromOffset(0, 0)
bg.AutomaticCanvasSize = Enum.AutomaticSize.Y
bg.ScrollBarThickness = 5
bg.BackgroundColor3 = Color3.fromRGB(16, 19, 26)
bg.BorderSizePixel = 0

local layout = Instance.new("UIListLayout", bg)
layout.Padding = UDim.new(0, 7)
layout.HorizontalAlignment = Enum.HorizontalAlignment.Center
layout.SortOrder = Enum.SortOrder.LayoutOrder

local pad = Instance.new("UIPadding", bg)
pad.PaddingTop = UDim.new(0, 10)
pad.PaddingBottom = UDim.new(0, 12)
pad.PaddingLeft = UDim.new(0, 10)
pad.PaddingRight = UDim.new(0, 10)

local order = 0
local function nextOrd() order += 1 return order end

local function mkInput(placeholder, defVal)
    local tb = Instance.new("TextBox", bg)
    tb.LayoutOrder = nextOrd()
    tb.Size = UDim2.new(1, 0, 0, 28)
    tb.BackgroundColor3 = Color3.fromRGB(26, 31, 42)
    tb.TextColor3 = Color3.fromRGB(235, 242, 255)
    tb.PlaceholderColor3 = Color3.fromRGB(120, 134, 156)
    tb.PlaceholderText = placeholder
    tb.Text = defVal
    tb.ClearTextOnFocus = false
    tb.Font = Enum.Font.Code
    tb.TextSize = 12
    Instance.new("UICorner", tb).CornerRadius = UDim.new(0, 6)
    return tb
end

local urlBox = mkInput("MeshForge URL (127.0.0.1:3131)", "http://127.0.0.1:3131")
local targetBox = mkInput("Target NPC / Part (blank = Selection)", "Noob")

local statusLbl = Instance.new("TextLabel", bg)
statusLbl.LayoutOrder = nextOrd()
statusLbl.Size = UDim2.new(1, 0, 0, 34)
statusLbl.BackgroundTransparency = 1
statusLbl.TextColor3 = Color3.fromRGB(148, 163, 184)
statusLbl.TextWrapped = true
statusLbl.Font = Enum.Font.Gotham
statusLbl.TextSize = 11
statusLbl.Text = "Ready. Run `meshforge ui` (port 3131) -> 1-click UI, Anim, VFX & 3D import."

local function cleanBaseUrl()
    local u = string.gsub(urlBox.Text or "", "%s+", "")
    u = string.gsub(u, "/+$", "")
    return u
end

local function isLoopbackUrl(u)
    return string.match(u, "^http://127%.0%.0%.1[:/]?%d*$") ~= nil
        or string.match(u, "^http://localhost[:/]?%d*$") ~= nil
end

local function enc(s)
    return HttpService:UrlEncode(string.gsub(s or "", "^%s*(.-)%s*$", "%1"))
end

local function pullAndRun(endpoint, doneMsg)
    local base = cleanBaseUrl()
    if not isLoopbackUrl(base) then
        statusLbl.Text = "Blocked: only 127.0.0.1 / localhost MeshForge allowed."
        warn("[MeshForge Bridge] Refusing non-loopback URL:", base)
        return false
    end
    local url = base .. endpoint
    statusLbl.Text = "Syncing " .. endpoint .. " ..."
    local ok, src = pcall(function() return HttpService:GetAsync(url) end)
    if not ok then
        statusLbl.Text = "HTTP error (enable HttpRequests & start meshforge): " .. tostring(src)
        warn("[MeshForge Bridge]", src)
        return false
    end
    local fn, err = loadstring(src)
    if not fn then
        statusLbl.Text = "Luau compile error: " .. tostring(err)
        warn("[MeshForge Bridge]", err)
        return false
    end
    local rok, rerr = pcall(fn)
    if rok then
        statusLbl.Text = doneMsg or ("Synced: " .. endpoint)
        return true
    else
        statusLbl.Text = "Runtime error: " .. tostring(rerr)
        warn("[MeshForge Bridge]", rerr)
        return false
    end
end

local function mkBtn(parent, txt, col, h, cb)
    local b = Instance.new("TextButton", parent)
    b.Size = UDim2.new(1, 0, 0, h or 30)
    b.BackgroundColor3 = col
    b.TextColor3 = Color3.fromRGB(255, 255, 255)
    b.Font = Enum.Font.GothamBold
    b.TextSize = 12
    b.Text = txt
    Instance.new("UICorner", b).CornerRadius = UDim.new(0, 6)
    b.Activated:Connect(cb)
    return b
end

-- Live Auto-Sync Watch Loop (UI + Scene unified version counter, stopped cleanly on unload)
local pluginAlive = true
plugin.Unloading:Connect(function() pluginAlive = false end)
local autoSync = false
local lastUiVer, lastSceneVer = "", ""

local syncBtn = mkBtn(bg, "Live Auto-Sync: OFF", Color3.fromRGB(36, 46, 66), 32, function() end)
syncBtn.LayoutOrder = nextOrd()
syncBtn.Activated:Connect(function()
    autoSync = not autoSync
    syncBtn.Text = autoSync and "Live Auto-Sync: ON (Watching MeshForge)" or "Live Auto-Sync: OFF"
    syncBtn.BackgroundColor3 = autoSync and Color3.fromRGB(22, 163, 74) or Color3.fromRGB(36, 46, 66)
end)

task.spawn(function()
    while pluginAlive do
        task.wait(1.5)
        if not pluginAlive then break end
        if autoSync then
            local base = cleanBaseUrl()
            if isLoopbackUrl(base) then
                local ok, raw = pcall(function() return HttpService:GetAsync(base .. "/api/roblox/version") end)
                if ok and type(raw) == "string" and #raw > 0 then
                    local okJ, data = pcall(function() return HttpService:JSONDecode(raw) end)
                    if okJ and type(data) == "table" then
                        local u = tostring(data.ui or "")
                        local s = tostring(data.scene or "")
                        if u ~= "" and u ~= lastUiVer then
                            if lastUiVer ~= "" then pullAndRun("/api/ui/roblox.luau", "Auto-Synced Live UI!") end
                            lastUiVer = u
                        end
                        if s ~= "" and s ~= lastSceneVer then
                            lastSceneVer = s
                        end
                    end
                end
            end
        end
    end
end)

-- 4 Primary Live Sync Row (2x2 Grid)
local grid = Instance.new("Frame", bg)
grid.LayoutOrder = nextOrd()
grid.Size = UDim2.new(1, 0, 0, 72)
grid.BackgroundTransparency = 1
local gl = Instance.new("UIGridLayout", grid)
gl.CellSize = UDim2.new(0.485, 0, 0, 32)
gl.CellPadding = UDim2.new(0.03, 0, 0, 6)

mkBtn(grid, "Sync Live UI", Color3.fromRGB(14, 148, 224), 32, function()
    pullAndRun("/api/ui/roblox.luau", "Live UI imported -> StarterGui!")
end)
mkBtn(grid, "Sync Live Anim", Color3.fromRGB(124, 58, 237), 32, function()
    pullAndRun("/api/anim/roblox.luau?target=" .. enc(targetBox.Text), "Live Anim imported -> AnimSaves!")
end)
mkBtn(grid, "Sync Live VFX", Color3.fromRGB(234, 88, 12), 32, function()
    pullAndRun("/api/vfx/roblox.luau?target=" .. enc(targetBox.Text), "Live VFX spawned!")
end)
mkBtn(grid, "Sync 3D Model", Color3.fromRGB(16, 163, 108), 32, function()
    pullAndRun("/api/model/roblox.luau?target=" .. enc(targetBox.Text), "Live 3D Model imported!")
end)

-- Category Tabs: UI | Anim | VFX | 3D
local tabRow = Instance.new("Frame", bg)
tabRow.LayoutOrder = nextOrd()
tabRow.Size = UDim2.new(1, 0, 0, 28)
tabRow.BackgroundTransparency = 1
local tl = Instance.new("UIListLayout", tabRow)
tl.FillDirection = Enum.FillDirection.Horizontal
tl.Padding = UDim.new(0, 4)

local presetList = Instance.new("Frame", bg)
presetList.LayoutOrder = nextOrd()
presetList.Size = UDim2.new(1, 0, 0, 0)
presetList.AutomaticSize = Enum.AutomaticSize.Y
presetList.BackgroundTransparency = 1
local pl = Instance.new("UIListLayout", presetList)
pl.Padding = UDim.new(0, 6)

local PRESETS = {
    UI = {
        { lbl = "Food Simulator Store", col = Color3.fromRGB(18, 178, 240), ep = function() return "/api/ui/roblox.luau?template=food_store" end },
        { lbl = "Roblox Store (Animated)", col = Color3.fromRGB(234, 138, 12), ep = function() return "/api/ui/roblox.luau?template=roblox_store" end },
        { lbl = "Anime Emerald Inventory", col = Color3.fromRGB(46, 184, 34), ep = function() return "/api/ui/roblox.luau?template=anime_inventory" end },
        { lbl = "Action Boss HUD", col = Color3.fromRGB(214, 38, 84), ep = function() return "/api/ui/roblox.luau?template=boss_hud" end },
    },
    Anim = {
        { lbl = "Dance (R6/R15)", col = Color3.fromRGB(139, 92, 246), ep = function() return "/api/anim/roblox.luau?preset=roblox_r6&anim=dance&target=" .. enc(targetBox.Text) end },
        { lbl = "3-Hit Combo", col = Color3.fromRGB(220, 38, 38), ep = function() return "/api/anim/roblox.luau?preset=roblox_r6&anim=combo&target=" .. enc(targetBox.Text) end },
        { lbl = "Sword Slash", col = Color3.fromRGB(234, 88, 12), ep = function() return "/api/anim/roblox.luau?preset=roblox_r6&anim=slash&target=" .. enc(targetBox.Text) end },
        { lbl = "Walk Cycle", col = Color3.fromRGB(14, 165, 233), ep = function() return "/api/anim/roblox.luau?preset=roblox_r6&anim=walk&target=" .. enc(targetBox.Text) end },
        { lbl = "Hero Jump", col = Color3.fromRGB(22, 163, 74), ep = function() return "/api/anim/roblox.luau?preset=roblox_r6&anim=jump&target=" .. enc(targetBox.Text) end },
        { lbl = "Friendly Wave", col = Color3.fromRGB(202, 138, 4), ep = function() return "/api/anim/roblox.luau?preset=roblox_r6&anim=wave&target=" .. enc(targetBox.Text) end },
    },
    VFX = {
        { lbl = "Anime Aura (On Target)", col = Color3.fromRGB(14, 165, 233), ep = function() return "/api/vfx/roblox.luau?template=aura&target=" .. enc(targetBox.Text) end },
        { lbl = "Inferno Fireball", col = Color3.fromRGB(234, 88, 12), ep = function() return "/api/vfx/roblox.luau?template=fireball&target=" .. enc(targetBox.Text) end },
        { lbl = "Thunderstrike Lightning", col = Color3.fromRGB(59, 130, 246), ep = function() return "/api/vfx/roblox.luau?template=lightning&target=" .. enc(targetBox.Text) end },
        { lbl = "Arcane Portal", col = Color3.fromRGB(147, 51, 234), ep = function() return "/api/vfx/roblox.luau?template=portal&target=" .. enc(targetBox.Text) end },
        { lbl = "Sanctuary Heal Aura", col = Color3.fromRGB(22, 163, 74), ep = function() return "/api/vfx/roblox.luau?template=heal&target=" .. enc(targetBox.Text) end },
    },
    ["3D"] = {
        { lbl = "Runic Sword (Equip Right Arm)", col = Color3.fromRGB(234, 138, 12), ep = function() return "/api/model/roblox.luau?preset=sword&name=RunicSword&scale=0.85&target=" .. enc(targetBox.Text) .. "&attach=" .. enc("Right Arm") end },
        { lbl = "Runic Sword (Ground)", col = Color3.fromRGB(180, 83, 9), ep = function() return "/api/model/roblox.luau?preset=sword&name=RunicSword&target=" .. enc(targetBox.Text) end },
        { lbl = "Sci-Fi Cargo Crate", col = Color3.fromRGB(14, 165, 233), ep = function() return "/api/model/roblox.luau?preset=crate&name=SciFiCrate&target=" .. enc(targetBox.Text) end },
        { lbl = "Crystal Mana Potion", col = Color3.fromRGB(147, 51, 234), ep = function() return "/api/model/roblox.luau?preset=crystal_potion&name=CrystalPotion&target=" .. enc(targetBox.Text) end },
        { lbl = "Retro Space Rocket", col = Color3.fromRGB(220, 38, 38), ep = function() return "/api/model/roblox.luau?preset=rocket&name=RetroRocket&target=" .. enc(targetBox.Text) end },
    },
}

local tabBtns = {}
local function showTab(cat)
    for k, tb in pairs(tabBtns) do
        tb.BackgroundColor3 = (k == cat) and Color3.fromRGB(37, 99, 235) or Color3.fromRGB(30, 36, 48)
    end
    for _, ch in ipairs(presetList:GetChildren()) do
        if ch:IsA("GuiObject") then ch:Destroy() end
    end
    for _, item in ipairs(PRESETS[cat] or {}) do
        mkBtn(presetList, item.lbl, item.col, 30, function()
            pullAndRun(item.ep(), "Imported: " .. item.lbl)
        end)
    end
end

for _, cat in ipairs({ "UI", "Anim", "VFX", "3D" }) do
    local tb = Instance.new("TextButton", tabRow)
    tb.Size = UDim2.new(0.24, 0, 1, 0)
    tb.BackgroundColor3 = Color3.fromRGB(30, 36, 48)
    tb.TextColor3 = Color3.fromRGB(240, 246, 255)
    tb.Font = Enum.Font.GothamBold
    tb.TextSize = 12
    tb.Text = cat
    Instance.new("UICorner", tb).CornerRadius = UDim.new(0, 6)
    tb.Activated:Connect(function() showTab(cat) end)
    tabBtns[cat] = tb
end
showTab("UI")

panelBtn.Click:Connect(function() widget.Enabled = not widget.Enabled end)
syncNowBtn.Click:Connect(function() pullAndRun("/api/ui/roblox.luau", "Live UI synced!") end)
syncAnimBtn.Click:Connect(function() pullAndRun("/api/anim/roblox.luau?target=" .. enc(targetBox.Text), "Live Anim synced!") end)
syncModelBtn.Click:Connect(function() pullAndRun("/api/model/roblox.luau?target=" .. enc(targetBox.Text), "Live 3D Model synced!") end)
"#
    .to_string()
}
