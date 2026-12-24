// Unified 4-in-1 MeshForge -> Roblox Studio Bridge Plugin (UI + Anim + VFX + 3D Models + Live Auto-Sync)
// Install once: Save as %LOCALAPPDATA%\Roblox\Plugins\MeshForgeStudioBridge.lua (MUST be .lua for Studio!)

/// Configuration options for generating the unified Roblox Studio Bridge plugin (zero hardcoded IDs or URLs).
#[derive(Debug, Clone)]
pub struct RobloxPluginOptions {
    /// Optional Roblox image asset URL (`rbxassetid://...`) for toolbar icons; empty = clean text button.
    pub logo_id: String,
    /// Default local MeshForge bridge URL shown in the plugin input box.
    pub default_url: String,
}

impl Default for RobloxPluginOptions {
    fn default() -> Self {
        Self {
            logo_id: String::new(),
            default_url: "http://127.0.0.1:3131".into(),
        }
    }
}

pub fn build_unified_roblox_plugin_luau() -> String {
    build_unified_roblox_plugin_luau_ex(&RobloxPluginOptions::default())
}

pub fn build_unified_roblox_plugin_luau_ex(opts: &RobloxPluginOptions) -> String {
    let safe_logo = opts.logo_id.replace('\\', "\\\\").replace('"', "\\\"");
    let safe_url = opts.default_url.replace('\\', "\\\\").replace('"', "\\\"");
    let tpl = r#"-- =====================================================================
-- MeshForge Studio Bridge — Unified Roblox Studio Plugin (4-in-1)
-- One plugin for EVERYTHING: UI + Animations + VFX + 3D Models + Auto-Sync
-- Install: Save as %LOCALAPPDATA%\Roblox\Plugins\MeshForgeStudioBridge.lua
--          (IMPORTANT: Roblox Studio only auto-loads .lua / .rbxm local plugins!)
-- Enable:  Game Settings -> Security -> Allow HTTP Requests
-- =====================================================================
local HttpService = game:GetService("HttpService")
local LOGO_ID = "__MF_LOGO_ID__"
local DEFAULT_URL = "__MF_DEFAULT_URL__"
local toolbar = plugin:CreateToolbar("MeshForge")

local panelBtn = toolbar:CreateButton(
    "MeshForge Bridge",
    "Open unified MeshForge Studio Bridge (Zero-HTTP UI Auto-Import + Assets)",
    LOGO_ID
)
local syncNowBtn = toolbar:CreateButton(
    "Import UI",
    "1-Click Zero-HTTP native .rbxmx import of staged MeshForge UI into StarterGui",
    LOGO_ID
)
local syncAnimBtn = toolbar:CreateButton(
    "Sync Anim",
    "1-Click pull active MeshForge Animation onto selected/target NPC",
    LOGO_ID
)
local syncModelBtn = toolbar:CreateButton(
    "Sync 3D",
    "1-Click pull active MeshForge 3D Model into Workspace",
    LOGO_ID
)

local widgetInfo = DockWidgetPluginGuiInfo.new(
    Enum.InitialDockState.Float, false, false, 320, 500, 280, 360
)
local widget = plugin:CreateDockWidgetPluginGui("MeshForgeStudioBridgeWidget", widgetInfo)
widget.Title = "MeshForge Studio Bridge"

local bg = Instance.new("ScrollingFrame", widget)
bg.Size = UDim2.fromScale(1, 1)
bg.CanvasSize = UDim2.fromOffset(0, 0)
bg.AutomaticCanvasSize = Enum.AutomaticSize.Y
bg.ScrollBarThickness = 5
bg.BackgroundColor3 = Color3.fromRGB(14, 18, 26)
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

-- Branded Header Banner with 3D MeshForge Logo
local header = Instance.new("Frame", bg)
header.LayoutOrder = nextOrd()
header.Size = UDim2.new(1, 0, 0, 52)
header.BackgroundColor3 = Color3.fromRGB(22, 28, 42)
header.BorderSizePixel = 0
Instance.new("UICorner", header).CornerRadius = UDim.new(0, 8)
local hStroke = Instance.new("UIStroke", header)
hStroke.Color = Color3.fromRGB(0, 200, 255)
hStroke.Transparency = 0.55
hStroke.Thickness = 1.5

local logoImg = Instance.new("ImageLabel", header)
logoImg.Size = UDim2.fromOffset(42, 42)
logoImg.Position = UDim2.new(0, 6, 0.5, -21)
logoImg.BackgroundTransparency = 1
logoImg.Image = LOGO_ID
logoImg.ScaleType = Enum.ScaleType.Fit

local titleLbl = Instance.new("TextLabel", header)
titleLbl.Size = UDim2.new(1, -58, 0, 22)
titleLbl.Position = UDim2.fromOffset(54, 6)
titleLbl.BackgroundTransparency = 1
titleLbl.Text = "MeshForge Studio Bridge"
titleLbl.TextColor3 = Color3.fromRGB(240, 248, 255)
titleLbl.TextXAlignment = Enum.TextXAlignment.Left
titleLbl.Font = Enum.Font.GothamBold
titleLbl.TextSize = 14

local subLbl = Instance.new("TextLabel", header)
subLbl.Size = UDim2.new(1, -58, 0, 18)
subLbl.Position = UDim2.fromOffset(54, 27)
subLbl.BackgroundTransparency = 1
subLbl.Text = "UI • Anim • VFX • 3D Models (1-Click)"
subLbl.TextColor3 = Color3.fromRGB(56, 212, 255)
subLbl.TextXAlignment = Enum.TextXAlignment.Left
subLbl.Font = Enum.Font.Gotham
subLbl.TextSize = 11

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

local urlBox = mkInput("MeshForge URL (loopback)", DEFAULT_URL)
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
-- Zero-HTTP Native .rbxmx Local Importer & Auto-Watch Loop (No port 3131, No HttpService required!)
local localAutoWatch = true
local lastManifestRev = ""

local function readManifest()
    local ok, objs = pcall(function() return game:GetObjects("rbxasset://meshforge_import/manifest.rbxmx") end)
    if not ok or type(objs) ~= "table" or #objs == 0 then return nil end
    local folder = objs[1]
    local revVal = folder:FindFirstChild("Revision")
    local uriVal = folder:FindFirstChild("StudioUri")
    local slugVal = folder:FindFirstChild("Slug")
    local info = {
        rev = (revVal and revVal:IsA("StringValue")) and revVal.Value or "",
        uri = (uriVal and uriVal:IsA("StringValue")) and uriVal.Value or "rbxasset://meshforge_import/latest.rbxmx",
        slug = (slugVal and slugVal:IsA("StringValue")) and slugVal.Value or "meshforge_ui",
    }
    folder:Destroy()
    return info
end

local function importStagedLocalUI(explicitUri, revTag)
    local StarterGui = game:GetService("StarterGui")
    local ChangeHistoryService = game:GetService("ChangeHistoryService")
    local uri = explicitUri
    if not uri or uri == "" then
        local m = readManifest()
        if m and m.uri ~= "" then
            uri = m.uri
            revTag = revTag or m.rev
        else
            uri = "rbxasset://meshforge_import/latest.rbxmx"
        end
    end
    local ok, objs = pcall(function() return game:GetObjects(uri) end)
    if not ok or type(objs) ~= "table" or #objs == 0 then
        statusLbl.Text = "No staged UI found. Run: meshforge roblox-ui-import <file.uidsl>"
        return false
    end
    local names = {}
    for _, o in ipairs(objs) do
        local ex = StarterGui:FindFirstChild(o.Name)
        if ex then ex:Destroy() end
        o.Parent = StarterGui
        table.insert(names, o.Name .. "(" .. #o:GetDescendants() .. ")")
    end
    pcall(function() ChangeHistoryService:SetWaypoint("MeshForge Import UI") end)
    local msg = "Imported -> " .. table.concat(names, ", ") .. (revTag and revTag ~= "" and (" [" .. revTag .. "]") or "")
    statusLbl.Text = msg
    print("[MeshForge UI Importer] " .. msg)
    return true
end

do
    local initM = readManifest()
    if initM and initM.rev ~= "" then
        lastManifestRev = initM.rev
    end
end

local localAutoBtn = mkBtn(bg, "Auto-Import UI (Zero-HTTP): ON", Color3.fromRGB(16, 185, 129), 34, function() end)
localAutoBtn.LayoutOrder = nextOrd()
localAutoBtn.Activated:Connect(function()
    localAutoWatch = not localAutoWatch
    localAutoBtn.Text = localAutoWatch and "Auto-Import UI (Zero-HTTP): ON" or "Auto-Import UI (Zero-HTTP): OFF"
    localAutoBtn.BackgroundColor3 = localAutoWatch and Color3.fromRGB(16, 185, 129) or Color3.fromRGB(36, 46, 66)
end)

local localImportBtn = mkBtn(bg, "Import Staged UI Now (Zero-HTTP .rbxmx)", Color3.fromRGB(14, 148, 224), 34, function()
    importStagedLocalUI(nil, nil)
end)
localImportBtn.LayoutOrder = nextOrd()

task.spawn(function()
    while pluginAlive do
        task.wait(0.6)
        if not pluginAlive then break end
        if localAutoWatch then
            local m = readManifest()
            if m and m.rev ~= "" and m.rev ~= lastManifestRev then
                lastManifestRev = m.rev
                importStagedLocalUI(m.uri, m.rev)
            end
        end
    end
end)

-- Optional HTTP Sync (legacy)
local autoSync = false
local lastUiVer, lastSceneVer = "", ""

local syncBtn = mkBtn(bg, "Live HTTP Sync: OFF", Color3.fromRGB(36, 46, 66), 28, function() end)
syncBtn.LayoutOrder = nextOrd()
syncBtn.Activated:Connect(function()
    autoSync = not autoSync
    syncBtn.Text = autoSync and "Live HTTP Sync: ON" or "Live HTTP Sync: OFF"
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
syncNowBtn.Click:Connect(function() importStagedLocalUI(nil, nil) end)
syncAnimBtn.Click:Connect(function() pullAndRun("/api/anim/roblox.luau?target=" .. enc(targetBox.Text), "Live Anim synced!") end)
syncModelBtn.Click:Connect(function() pullAndRun("/api/model/roblox.luau?target=" .. enc(targetBox.Text), "Live 3D Model synced!") end)

print("[MeshForge Studio Bridge] Loaded in Plugins toolbar -> MeshForge (Zero-HTTP UI Auto-Import: ON)")
"#;
    tpl.replace("__MF_LOGO_ID__", &safe_logo)
        .replace("__MF_DEFAULT_URL__", &safe_url)
}
