// MeshForge -> Roblox Responsive Animation Runtime (UIAnimator LocalScript + Live-Sync Studio Plugin)

pub(super) const UI_ANIMATOR_LUAU: &str = r#"-- MeshForge Transformed Roblox UI Controller & Animator (Responsive + TweenService)
local TweenService = game:GetService("TweenService")
local RunService = game:GetService("RunService")
local UserInputService = game:GetService("UserInputService")
local Lighting = game:GetService("Lighting")

local gui = script.Parent
local root = gui:WaitForChild("RootCanvas")
local rootScale = root:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", root)

local events = gui:FindFirstChild("StoreEvents")
if not events then
    events = Instance.new("Folder")
    events.Name = "StoreEvents"
    events.Parent = gui
    local actEv = Instance.new("BindableEvent")
    actEv.Name = "ActionTriggered"
    actEv.Parent = events
    local tabEv = Instance.new("BindableEvent")
    tabEv.Name = "TabChanged"
    tabEv.Parent = events
end

-- Responsive Viewport Breakpoint Scaling (Phone / Tablet / Desktop / 4K)
local function updateResponsiveScale()
    local cam = workspace.CurrentCamera
    if not cam then return end
    local vp = cam.ViewportSize
    local baseScale = 1.0
    if vp.X < 640 or vp.Y < 420 then
        baseScale = 1.08 -- boost readability & mobile tap targets
    elseif vp.X > 2200 then
        baseScale = 1.06
    end
    root:SetAttribute("BaseScale", baseScale)
    if root.Visible then
        rootScale.Scale = baseScale
    end
end
task.defer(function()
    updateResponsiveScale()
    if workspace.CurrentCamera then
        workspace.CurrentCamera:GetPropertyChangedSignal("ViewportSize"):Connect(updateResponsiveScale)
    end
end)

-- Collect interactive & animated components across the real nested Roblox hierarchy
local rainbows, bobbers, pulsers, shines, tabButtons, cascadeCards = {}, {}, {}, {}, {}, {}

for _, obj in ipairs(root:GetDescendants()) do
    local anim = obj:GetAttribute("Anim") or ""
    local pat = obj:GetAttribute("Pattern") or ""
    local kind = obj:GetAttribute("MFKind") or ""

    if pat == "rainbow" or anim == "rainbow" then
        local grad = obj:FindFirstChildOfClass("UIGradient")
        if grad then table.insert(rainbows, grad) end
    end
    if anim == "bob" and obj:IsA("GuiObject") then
        table.insert(bobbers, { obj = obj, basePos = obj.Position, phase = #bobbers * 0.8 })
    end
    if string.sub(obj.Name, 1, 5) == "card_" or string.sub(obj.Name, 1, 5) == "slot_" then
        local cs = obj:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", obj)
        table.insert(cascadeCards, { obj = obj, scale = cs })
    end

    if obj:IsA("TextButton") then
        local sc = obj:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", obj)
        local shine = obj:FindFirstChild("ShineSweep")
        if shine then table.insert(shines, { frame = shine, phase = #shines * 0.9 }) end

        obj.MouseEnter:Connect(function()
            TweenService:Create(sc, TweenInfo.new(0.14, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = 1.06 }):Play()
            if shine then
                shine.Position = UDim2.fromScale(-0.6, 0)
                TweenService:Create(shine, TweenInfo.new(0.45, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Position = UDim2.fromScale(1.4, 0) }):Play()
            end
        end)
        obj.MouseLeave:Connect(function()
            TweenService:Create(sc, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Scale = 1.0 }):Play()
        end)
        obj.MouseButton1Down:Connect(function()
            TweenService:Create(sc, TweenInfo.new(0.08, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Scale = 0.92 }):Play()
        end)
        obj.MouseButton1Up:Connect(function()
            TweenService:Create(sc, TweenInfo.new(0.16, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = 1.04 }):Play()
        end)

        if anim == "pulse" then
            table.insert(pulsers, { scale = sc, phase = #pulsers * 0.65 })
        end

        local lname = string.lower(obj.Name)
        if lname == "btn_close" or lname == "close" then
            obj.Activated:Connect(function() gui:SetAttribute("Open", false) end)
        elseif string.sub(lname, 1, 4) == "tab_" then
            table.insert(tabButtons, obj)
            obj.Activated:Connect(function()
                for _, tb in ipairs(tabButtons) do
                    local st = tb:FindFirstChildOfClass("UIStroke")
                    if st then
                        TweenService:Create(st, TweenInfo.new(0.18), {
                            Color = (tb == obj) and Color3.fromRGB(255, 255, 255) or Color3.fromRGB(20, 11, 6),
                            Thickness = (tb == obj) and 4 or 3,
                        }):Play()
                    end
                end
                events.TabChanged:Fire(obj.Name)
            end)
        else
            local origText = obj.Text
            obj.Activated:Connect(function()
                events.ActionTriggered:Fire(obj.Name)
                if string.find(lname, "buy") or string.find(lname, "equip") or string.find(lname, "pickup") or string.find(lname, "display") then
                    obj.Text = string.find(lname, "equip") and "EQUIPPED!"
                        or (string.find(lname, "pickup") and "CLAIMED!")
                        or (string.find(lname, "display") and "ACTIVE!")
                        or "BOUGHT!"
                    TweenService:Create(sc, TweenInfo.new(0.14, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = 1.12 }):Play()
                    task.delay(0.65, function()
                        obj.Text = origText
                        TweenService:Create(sc, TweenInfo.new(0.15), { Scale = 1.0 }):Play()
                    end)
                end
            end)
        end
    elseif obj:IsA("TextBox") and string.find(string.lower(obj.Name), "search") then
        obj:GetPropertyChangedSignal("Text"):Connect(function()
            local q = string.lower(obj.Text or "")
            for _, entry in ipairs(cascadeCards) do
                local match = (q == "") or string.find(string.lower(entry.obj.Name), q, 1, true) ~= nil
                if not match then
                    for _, d in ipairs(entry.obj:GetDescendants()) do
                        if (d:IsA("TextLabel") and string.find(string.lower(d.Text), q, 1, true))
                            or (d:GetAttribute("MeshForgePreset") and string.find(string.lower(tostring(d:GetAttribute("MeshForgePreset"))), q, 1, true)) then
                            match = true
                            break
                        end
                    end
                end
                entry.obj.Visible = match
            end
        end)
    elseif kind == "radial" then
        -- Live Radial Gauge API: set attribute Value (0..1) to animate ring smoothly!
        local function applyRadial()
            local v = math.clamp(tonumber(obj:GetAttribute("Value")) or 0.75, 0, 1)
            local rFill = obj:FindFirstChild("RightClip") and obj.RightClip:FindFirstChild("Fill")
            local lFill = obj:FindFirstChild("LeftClip") and obj.LeftClip:FindFirstChild("Fill")
            if rFill then rFill.Rotation = math.min(v * 360, 180) end
            if lFill then lFill.Rotation = math.max(v * 360 - 180, 0) end
        end
        applyRadial()
        obj:GetAttributeChangedSignal("Value"):Connect(applyRadial)
    elseif kind == "bar" then
        -- Live Progress Bar API: set attribute Value (0..1) to tween fill smoothly!
        obj:GetAttributeChangedSignal("Value"):Connect(function()
            local v = math.clamp(tonumber(obj:GetAttribute("Value")) or 0, 0, 1)
            local fl = obj:FindFirstChild("Fill")
            if fl then
                TweenService:Create(fl, TweenInfo.new(0.24, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Size = UDim2.fromScale(v, 1) }):Play()
            end
        end)
    end
end

-- Modal Open / Close with CanvasGroup Fade + Back.Out Pop + Staggered Card Cascade + Optional Blur
local isOpen = true
local function setOpen(openState)
    isOpen = openState
    local base = tonumber(root:GetAttribute("BaseScale")) or 1.0
    local blur = Lighting:FindFirstChild("MeshForgeUIBlur")
    if openState then
        root.Visible = true
        rootScale.Scale = base * 0.78
        if root:IsA("CanvasGroup") then
            root.GroupTransparency = 1
            TweenService:Create(root, TweenInfo.new(0.24, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { GroupTransparency = 0 }):Play()
        end
        TweenService:Create(rootScale, TweenInfo.new(0.36, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = base }):Play()
        if not blur then
            blur = Instance.new("BlurEffect")
            blur.Name = "MeshForgeUIBlur"
            blur.Size = 0
            blur.Parent = Lighting
        end
        TweenService:Create(blur, TweenInfo.new(0.25), { Size = 10 }):Play()
        -- Staggered card entrance cascade
        for i, entry in ipairs(cascadeCards) do
            if i <= 20 then
                entry.scale.Scale = 0.86
                task.delay(i * 0.025, function()
                    TweenService:Create(entry.scale, TweenInfo.new(0.26, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = 1.0 }):Play()
                end)
            end
        end
    else
        if blur then TweenService:Create(blur, TweenInfo.new(0.18), { Size = 0 }):Play() end
        if root:IsA("CanvasGroup") then
            TweenService:Create(root, TweenInfo.new(0.18, Enum.EasingStyle.Quad, Enum.EasingDirection.In), { GroupTransparency = 1 }):Play()
        end
        local tw = TweenService:Create(rootScale, TweenInfo.new(0.20, Enum.EasingStyle.Quad, Enum.EasingDirection.In), { Scale = base * 0.80 })
        tw:Play()
        tw.Completed:Connect(function()
            if not isOpen then root.Visible = false end
        end)
    end
end

gui:SetAttribute("Open", true)
gui:GetAttributeChangedSignal("Open"):Connect(function()
    setOpen(gui:GetAttribute("Open") == true)
end)
task.defer(function() setOpen(true) end)

-- Press G in Playtest to toggle Open/Close animation
UserInputService.InputBegan:Connect(function(input, gp)
    if gp then return end
    if input.KeyCode == Enum.KeyCode.G then
        gui:SetAttribute("Open", not isOpen)
    end
end)

-- 60 FPS Ambient Juice Loop (Rainbow Shimmer, Floating 3D Icons, Pulsing CTAs, Periodic Shine Sweep)
local t = 0
local nextShine = 2.2
RunService.RenderStepped:Connect(function(dt)
    t += dt
    for _, grad in ipairs(rainbows) do
        local u = (t * 0.42) % 1
        grad.Offset = Vector2.new((u * 2) - 1, 0)
    end
    for _, b in ipairs(bobbers) do
        local dy = math.sin(t * 2.8 + b.phase) * 0.032
        b.obj.Position = UDim2.new(b.basePos.X.Scale, b.basePos.X.Offset, b.basePos.Y.Scale + dy, b.basePos.Y.Offset)
        b.obj.Rotation = math.sin(t * 2.0 + b.phase) * 3.5
    end
    for _, p in ipairs(pulsers) do
        local s = 1.0 + math.max(0, math.sin(t * 2.4 + p.phase)) * 0.025
        if p.scale.Scale >= 0.99 and p.scale.Scale <= 1.035 then
            p.scale.Scale = s
        end
    end
    if t >= nextShine then
        nextShine = t + 3.2
        for i, sh in ipairs(shines) do
            task.delay(i * 0.12, function()
                sh.frame.Position = UDim2.fromScale(-0.6, 0)
                TweenService:Create(sh.frame, TweenInfo.new(0.55, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Position = UDim2.fromScale(1.4, 0) }):Play()
            end)
        end
    end
end)
"#;

pub fn build_roblox_studio_plugin_luau() -> String {
    r#"-- =====================================================================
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

local function pullAndRun(endpoint)
    local url = urlBox.Text .. endpoint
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

-- Figma-Style Live Auto-Sync Watch Loop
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
"#
    .to_string()
}
