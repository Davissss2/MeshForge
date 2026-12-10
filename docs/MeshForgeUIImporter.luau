-- =====================================================================
-- MeshForge UI Transformer — Roblox Studio Live-Sync Plugin
-- Install: Save as %LOCALAPPDATA%\Roblox\Plugins\MeshForgeUIImporter.luau
-- Enable:  Game Settings -> Security -> Allow HTTP Requests
-- =====================================================================
local HttpService = game:GetService("HttpService")
local toolbar = plugin:CreateToolbar("MeshForge UI")

local liveBtn = toolbar:CreateButton(
    "Transform Live UI",
    "Pull & compile the active MeshForge UI directly into responsive animated Roblox StarterGui",
    "rbxassetid://6031280882"
)
local panelBtn = toolbar:CreateButton(
    "Transformer Panel",
    "Open MeshForge -> Roblox UI Transformer & Live Auto-Sync Panel",
    "rbxassetid://6031094678"
)

local widgetInfo = DockWidgetPluginGuiInfo.new(
    Enum.InitialDockState.Float, false, false, 290, 380, 250, 280
)
local widget = plugin:CreateDockWidgetPluginGui("MeshForgeUIWidget", widgetInfo)
widget.Title = "MeshForge -> Roblox UI Transformer"

local bg = Instance.new("Frame", widget)
bg.Size = UDim2.fromScale(1, 1)
bg.BackgroundColor3 = Color3.fromRGB(18, 21, 28)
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
urlBox.BackgroundColor3 = Color3.fromRGB(28, 33, 45)
urlBox.TextColor3 = Color3.fromRGB(235, 242, 255)
urlBox.Text = "http://127.0.0.1:3131"
urlBox.Font = Enum.Font.Code
urlBox.TextSize = 13
Instance.new("UICorner", urlBox).CornerRadius = UDim.new(0, 6)

local statusLbl = Instance.new("TextLabel", bg)
statusLbl.Size = UDim2.new(1, 0, 0, 38)
statusLbl.BackgroundTransparency = 1
statusLbl.TextColor3 = Color3.fromRGB(148, 163, 184)
statusLbl.TextWrapped = true
statusLbl.Font = Enum.Font.Gotham
statusLbl.TextSize = 12
statusLbl.Text = "Run `meshforge` (port 3131) -> transform ANY AI UI into native responsive Roblox StarterGui!"

local function cleanBaseUrl()
    local u = string.gsub(urlBox.Text or "", "%s+", "")
    u = string.gsub(u, "/+$", "")
    return u
end

local function isLoopbackUrl(u)
    return string.match(u, "^http://127%.0%.0%.1[:/]?%d*$") ~= nil
        or string.match(u, "^http://localhost[:/]?%d*$") ~= nil
end

local function pullAndRun(endpoint)
    local base = cleanBaseUrl()
    if not isLoopbackUrl(base) then
        statusLbl.Text = "Blocked: only local 127.0.0.1 / localhost MeshForge server is allowed."
        warn("[MeshForge Transformer] Refusing non-loopback URL:", base)
        return
    end
    local url = base .. endpoint
    statusLbl.Text = "Transforming " .. endpoint .. " ..."
    local ok, src = pcall(function() return HttpService:GetAsync(url) end)
    if not ok then
        statusLbl.Text = "HTTP error (enable HttpRequests & start meshforge): " .. tostring(src)
        warn("[MeshForge Transformer]", src)
        return
    end
    local fn, err = loadstring(src)
    if not fn then
        statusLbl.Text = "Luau compile error: " .. tostring(err)
        warn("[MeshForge Transformer]", err)
        return
    end
    local rok, rerr = pcall(fn)
    if rok then
        statusLbl.Text = "Transformed into StarterGui! Press Play (F5) & tap G to preview animations."
    else
        statusLbl.Text = "Runtime error: " .. tostring(rerr)
        warn("[MeshForge Transformer]", rerr)
    end
end

liveBtn.Click:Connect(function() pullAndRun("/api/ui/roblox.luau") end)
panelBtn.Click:Connect(function() widget.Enabled = not widget.Enabled end)

-- Figma-Style Live Auto-Sync Watch Loop (cleanly stopped on plugin.Unloading)
local pluginAlive = true
plugin.Unloading:Connect(function() pluginAlive = false end)
local autoSync = false
local lastVer = ""
local syncBtn = Instance.new("TextButton", bg)
syncBtn.Size = UDim2.new(1, 0, 0, 34)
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
    while pluginAlive do
        task.wait(1.5)
        if not pluginAlive then break end
        if autoSync then
            local base = cleanBaseUrl()
            if isLoopbackUrl(base) then
                local ok, ver = pcall(function() return HttpService:GetAsync(base .. "/api/ui/version") end)
                if ok and ver ~= "" and ver ~= lastVer then
                    lastVer = ver
                    pullAndRun("/api/ui/roblox.luau")
                end
            end
        end
    end
end)

local templates = {
    { id = "food_store", label = "Transform: Food Simulator Store", col = Color3.fromRGB(18, 178, 240) },
    { id = "roblox_store", label = "Transform: Roblox Store (Animated)", col = Color3.fromRGB(234, 138, 12) },
    { id = "anime_inventory", label = "Transform: Anime Emerald Inventory", col = Color3.fromRGB(46, 204, 34) },
    { id = "armory_shop_hud", label = "Transform: Armory Shop HUD", col = Color3.fromRGB(22, 122, 208) },
    { id = "boss_hud", label = "Transform: Action Boss HUD", col = Color3.fromRGB(220, 38, 84) },
    { id = "rpg_bag", label = "Transform: RPG Inventory Bag", col = Color3.fromRGB(168, 108, 38) },
    { id = "item_card_hero", label = "Transform: Hero Loot Card", col = Color3.fromRGB(14, 165, 233) },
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
