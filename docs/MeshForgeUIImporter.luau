-- =====================================================================
-- MeshForge Figma-Style UI Importer — Roblox Studio Plugin
-- Install: Save as %LOCALAPPDATA%\Roblox\Plugins\MeshForgeUIImporter.luau
-- Enable:  Game Settings -> Security -> Allow HTTP Requests (for Live Sync)
-- =====================================================================
local HttpService = game:GetService("HttpService")
local toolbar = plugin:CreateToolbar("MeshForge UI")

local liveBtn = toolbar:CreateButton(
    "Import Live UI",
    "Pull the active animated UI directly from MeshForge Studio (127.0.0.1:3131)",
    "rbxassetid://6031280882"
)
local panelBtn = toolbar:CreateButton(
    "UI Templates",
    "Open MeshForge UI Template Importer Panel",
    "rbxassetid://6031094678"
)

local widgetInfo = DockWidgetPluginGuiInfo.new(
    Enum.InitialDockState.Float, false, false, 280, 320, 240, 260
)
local widget = plugin:CreateDockWidgetPluginGui("MeshForgeUIWidget", widgetInfo)
widget.Title = "MeshForge UI Importer"

local bg = Instance.new("Frame", widget)
bg.Size = UDim2.fromScale(1, 1)
bg.BackgroundColor3 = Color3.fromRGB(20, 23, 31)
bg.BorderSizePixel = 0

local layout = Instance.new("UIListLayout", bg)
layout.Padding = UDim.new(0, 8)
layout.HorizontalAlignment = Enum.HorizontalAlignment.Center

local pad = Instance.new("UIPadding", bg)
pad.PaddingTop = UDim.new(0, 12)
pad.PaddingLeft = UDim.new(0, 12)
pad.PaddingRight = UDim.new(0, 12)

local urlBox = Instance.new("TextBox", bg)
urlBox.Size = UDim2.new(1, 0, 0, 30)
urlBox.BackgroundColor3 = Color3.fromRGB(30, 35, 48)
urlBox.TextColor3 = Color3.fromRGB(235, 242, 255)
urlBox.Text = "http://127.0.0.1:3131"
urlBox.Font = Enum.Font.Code
urlBox.TextSize = 13
Instance.new("UICorner", urlBox).CornerRadius = UDim.new(0, 6)

local statusLbl = Instance.new("TextLabel", bg)
statusLbl.Size = UDim2.new(1, 0, 0, 36)
statusLbl.BackgroundTransparency = 1
statusLbl.TextColor3 = Color3.fromRGB(148, 163, 184)
statusLbl.TextWrapped = true
statusLbl.Font = Enum.Font.Gotham
statusLbl.TextSize = 12
statusLbl.Text = "Run `meshforge serve` and click any template to import animated UI!"

local function pullAndRun(endpoint)
    local url = urlBox.Text .. endpoint
    statusLbl.Text = "Fetching " .. url .. " ..."
    local ok, src = pcall(function() return HttpService:GetAsync(url) end)
    if not ok then
        statusLbl.Text = "HTTP error (enable HttpRequests & start meshforge serve): " .. tostring(src)
        warn("[MeshForge Plugin]", src)
        return
    end
    local fn, err = loadstring(src)
    if not fn then
        statusLbl.Text = "Luau compile error: " .. tostring(err)
        warn("[MeshForge Plugin]", err)
        return
    end
    local rok, rerr = pcall(fn)
    if rok then
        statusLbl.Text = "Imported into StarterGui! Press Play (F5) to test animations."
    else
        statusLbl.Text = "Runtime error: " .. tostring(rerr)
        warn("[MeshForge Plugin]", rerr)
    end
end

liveBtn.Click:Connect(function() pullAndRun("/api/ui/roblox.luau") end)
panelBtn.Click:Connect(function() widget.Enabled = not widget.Enabled end)

-- Figma-Style Live Auto-Sync Watch Loop (auto-imports whenever AI or Studio updates the UI!)
local autoSync = false
local lastVer = ""
local syncBtn = Instance.new("TextButton", bg)
syncBtn.Size = UDim2.new(1, 0, 0, 32)
syncBtn.BackgroundColor3 = Color3.fromRGB(36, 46, 66)
syncBtn.TextColor3 = Color3.fromRGB(220, 235, 255)
syncBtn.Font = Enum.Font.GothamBold
syncBtn.TextSize = 13
syncBtn.Text = "Live Auto-Sync: OFF"
Instance.new("UICorner", syncBtn).CornerRadius = UDim.new(0, 6)
syncBtn.Activated:Connect(function()
    autoSync = not autoSync
    syncBtn.Text = autoSync and "Live Auto-Sync: ON (Watching AI)" or "Live Auto-Sync: OFF"
    syncBtn.BackgroundColor3 = autoSync and Color3.fromRGB(22, 163, 74) or Color3.fromRGB(36, 46, 66)
end)
task.spawn(function()
    while true do
        task.wait(1.5)
        if autoSync then
            local ok, ver = pcall(function() return HttpService:GetAsync(urlBox.Text .. "/api/ui/version") end)
            if ok and ver ~= "" and ver ~= lastVer then
                lastVer = ver
                pullAndRun("/api/ui/roblox.luau")
            end
        end
    end
end)

local templates = {
    { id = "roblox_store", label = "Import Roblox Store (Animated)", col = Color3.fromRGB(234, 138, 12) },
    { id = "anime_inventory", label = "Import Anime Emerald Inventory", col = Color3.fromRGB(46, 204, 34) },
    { id = "armory_shop_hud", label = "Import Armory Shop HUD", col = Color3.fromRGB(22, 122, 208) },
    { id = "boss_hud", label = "Import Action Boss HUD", col = Color3.fromRGB(220, 38, 84) },
    { id = "rpg_bag", label = "Import RPG Inventory Bag", col = Color3.fromRGB(168, 108, 38) },
    { id = "item_card_hero", label = "Import Hero Loot Card", col = Color3.fromRGB(14, 165, 233) },
}

for _, tpl in ipairs(templates) do
    local b = Instance.new("TextButton", bg)
    b.Size = UDim2.new(1, 0, 0, 34)
    b.BackgroundColor3 = tpl.col
    b.TextColor3 = Color3.fromRGB(255, 255, 255)
    b.Font = Enum.Font.FredokaOne
    b.TextSize = 15
    b.Text = tpl.label
    Instance.new("UICorner", b).CornerRadius = UDim.new(0, 6)
    b.Activated:Connect(function()
        pullAndRun("/api/ui/roblox.luau?template=" .. tpl.id)
    end)
end
