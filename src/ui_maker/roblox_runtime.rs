// MeshForge -> Roblox Responsive Animation Runtime (UIAnimator LocalScript + Live-Sync Studio Plugin)

use super::types::UiGridSpec;

/// Returns true only when `spec` is the `food_store` simulator demo template.
pub(super) fn is_food_store_spec(spec: &UiGridSpec) -> bool {
    spec.title.eq_ignore_ascii_case("Food Simulator Store")
        || spec.layers.iter().any(|l| l.id == "card_apple" || l.id == "tab_food")
}

/// Builds the UIAnimator LocalScript tailored to `spec`:
/// - Clean declarative hover/press/open tween helpers on every UI
/// - Gates the `food_store` demo catalog (Apple/Bananas/Cookie) strictly to `food_store` specs!
/// Builds the UIAnimator LocalScript tailored to `spec` and `start_hidden`.
/// When `start_hidden = true`, initializes `isOpen = false`, sets `Open = false`, hides `ModalBackdrop`,
/// and skips `task.defer(function() setOpen(true) end)` so modals stay closed on Play.
pub(super) fn build_ui_animator_luau_ex(spec: &UiGridSpec, start_hidden: bool) -> String {
    let init_block = if start_hidden {
        UI_ANIMATOR_INIT_HIDDEN
    } else {
        UI_ANIMATOR_INIT_DEFAULT
    };
    let mut out = String::with_capacity(
        UI_ANIMATOR_CORE_TOP.len() + UI_ANIMATOR_CORE_MID.len() + init_block.len() + UI_ANIMATOR_CORE_TAIL.len() + 256,
    );
    out.push_str(UI_ANIMATOR_CORE_TOP);
    if is_food_store_spec(spec) {
        out.push_str(UI_ANIMATOR_FOOD_STORE_ADDON);
    }
    out.push_str(UI_ANIMATOR_CORE_MID);
    out.push_str(init_block);
    out.push_str(UI_ANIMATOR_CORE_TAIL);
    out
}

const UI_ANIMATOR_CORE_TOP: &str = r#"-- MeshForge Transformed Roblox UI Controller & Animator (Responsive + Declarative Tween Helpers)
local TweenService = game:GetService("TweenService")
local RunService = game:GetService("RunService")
local UserInputService = game:GetService("UserInputService")
local Lighting = game:GetService("Lighting")

local gui = script.Parent
local root = gui:WaitForChild("RootCanvas")
local rootScale = root:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", root)
local cleanupConns = {}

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

-- Declarative Motion & Tween Helpers (Hover / Press / Open)
local function tweenScale(sc, target, dur, style)
    local tw = TweenService:Create(sc, TweenInfo.new(dur or 0.14, style or Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Scale = target })
    tw:Play()
    return tw
end

local function applyDisabledVisual(btn)
    local dis = (btn:GetAttribute("Disabled") == true) or (btn:GetAttribute("MFState") == "disabled")
    btn.Active = not dis
    if btn:IsA("GuiButton") then btn.AutoButtonColor = false end
    local targetTr = dis and 0.45 or 0
    if btn:IsA("CanvasGroup") then
        TweenService:Create(btn, TweenInfo.new(0.14), { GroupTransparency = targetTr }):Play()
    else
        for _, d in ipairs(btn:GetDescendants()) do
            if d:IsA("TextLabel") then
                TweenService:Create(d, TweenInfo.new(0.14), { TextTransparency = dis and 0.45 or 0 }):Play()
            elseif d:IsA("ImageLabel") then
                TweenService:Create(d, TweenInfo.new(0.14), { ImageTransparency = dis and 0.50 or 0 }):Play()
            end
        end
    end
    return dis
end

local function bindHoverPress(btn, shine, hoverScale, pressScale)
    local sc = btn:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", btn)
    local hScale = tonumber(btn:GetAttribute("HoverScale")) or hoverScale or 1.06
    local pScale = tonumber(btn:GetAttribute("PressScale")) or pressScale or 0.92
    local hovered = false
    applyDisabledVisual(btn)
    btn:GetAttributeChangedSignal("Disabled"):Connect(function() applyDisabledVisual(btn) end)
    btn:GetAttributeChangedSignal("MFState"):Connect(function() applyDisabledVisual(btn) end)
    btn.MouseEnter:Connect(function()
        if btn:GetAttribute("Disabled") == true or btn:GetAttribute("MFState") == "disabled" then return end
        hovered = true
        btn:SetAttribute("_Hovered", true)
        btn:SetAttribute("MFState", "hover")
        tweenScale(sc, hScale, 0.14, Enum.EasingStyle.Back)
        if shine then
            shine.Position = UDim2.fromScale(-0.6, 0)
            TweenService:Create(shine, TweenInfo.new(0.45, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Position = UDim2.fromScale(1.4, 0) }):Play()
        end
    end)
    btn.MouseLeave:Connect(function()
        hovered = false
        btn:SetAttribute("_Hovered", false)
        if btn:GetAttribute("Disabled") ~= true then btn:SetAttribute("MFState", "normal") end
        tweenScale(sc, 1.0, 0.16, Enum.EasingStyle.Quad)
    end)
    btn.MouseButton1Down:Connect(function()
        if btn:GetAttribute("Disabled") == true or btn:GetAttribute("MFState") == "disabled" then return end
        btn:SetAttribute("MFState", "press")
        tweenScale(sc, pScale, 0.08, Enum.EasingStyle.Quad)
    end)
    btn.MouseButton1Up:Connect(function()
        if btn:GetAttribute("Disabled") == true or btn:GetAttribute("MFState") == "disabled" then return end
        btn:SetAttribute("MFState", hovered and "hover" or "normal")
        tweenScale(sc, hovered and (hScale - 0.02) or 1.0, 0.16, Enum.EasingStyle.Back)
    end)
    return sc
end

local function playOpenTween(panel, sc, baseScale, openState)
    if openState then
        panel.Visible = true
        sc.Scale = baseScale * 0.92
        if panel:IsA("CanvasGroup") then
            panel.GroupTransparency = 1
            TweenService:Create(panel, TweenInfo.new(0.22, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { GroupTransparency = 0 }):Play()
        end
        return tweenScale(sc, baseScale, 0.28, Enum.EasingStyle.Back)
    else
        if panel:IsA("CanvasGroup") then
            TweenService:Create(panel, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.In), { GroupTransparency = 1 }):Play()
        end
        local tw = TweenService:Create(sc, TweenInfo.new(0.18, Enum.EasingStyle.Quad, Enum.EasingDirection.In), { Scale = baseScale * 0.92 })
        tw:Play()
        return tw
    end
end

-- Responsive Viewport Breakpoint Scaling (Phone / Tablet / Desktop / 4K)
local function updateResponsiveScale()
    local cam = workspace.CurrentCamera
    if not cam then return end
    local vp = cam.ViewportSize
    local baseScale = 1.0
    if vp.X > 2200 then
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
        table.insert(cleanupConns, workspace.CurrentCamera:GetPropertyChangedSignal("ViewportSize"):Connect(updateResponsiveScale))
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
        table.insert(bobbers, { obj = obj, basePos = obj.Position, baseRot = obj.Rotation, phase = #bobbers * 0.8 })
    end
    if string.sub(obj.Name, 1, 5) == "card_" or string.sub(obj.Name, 1, 5) == "slot_" then
        local cs = obj:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", obj)
        table.insert(cascadeCards, { obj = obj, scale = cs })
    end

    if obj:IsA("GuiButton") then
        local shine = obj:FindFirstChild("ShineSweep")
        if shine then table.insert(shines, { frame = shine, phase = #shines * 0.9 }) end
        local sc = bindHoverPress(obj, shine, 1.06, 0.92)

        if anim == "pulse" then
            table.insert(pulsers, { obj = obj, scale = sc, phase = #pulsers * 0.65 })
        end

        if kind == "toggle" then
            obj.Activated:Connect(function()
                local chk = not (obj:GetAttribute("Checked") == true)
                obj:SetAttribute("Checked", chk)
                local trk = obj:FindFirstChild("Track") or obj
                local kn = trk:FindFirstChild("Knob")
                if kn then
                    TweenService:Create(kn, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {
                        Position = UDim2.fromScale(chk and 0.73 or 0.27, 0.5)
                    }):Play()
                end
                if trk:IsA("GuiObject") then
                    TweenService:Create(trk, TweenInfo.new(0.16), {
                        BackgroundColor3 = chk and Color3.fromRGB(34, 197, 94) or Color3.fromRGB(51, 65, 85)
                    }):Play()
                end
                events.ActionTriggered:Fire(obj.Name)
            end)
        else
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
                                Color = (tb == obj) and Color3.fromRGB(255, 255, 255) or Color3.fromRGB(44, 21, 11),
                                Thickness = (tb == obj) and 0.052 or 0.04,
                            }):Play()
                        end
                    end
                    events.TabChanged:Fire(obj.Name)
                end)
            else
                local lblObj = obj:FindFirstChild("Label")
                local isTextBtn = obj:IsA("TextButton")
                local function getBtnText()
                    if lblObj and lblObj:IsA("TextLabel") then return lblObj.Text end
                    return isTextBtn and obj.Text or ""
                end
                local function setBtnText(s)
                    if lblObj and lblObj:IsA("TextLabel") then
                        lblObj.Text = s
                    elseif isTextBtn then
                        obj.Text = s
                    end
                end
                local origText = getBtnText()
                obj.Activated:Connect(function()
                    events.ActionTriggered:Fire(obj.Name)
                    if string.find(lname, "buy") or string.find(lname, "equip") or string.find(lname, "pickup") or string.find(lname, "display") then
                        setBtnText(string.find(lname, "equip") and "EQUIPPED!"
                            or (string.find(lname, "pickup") and "CLAIMED!")
                            or (string.find(lname, "display") and "ACTIVE!")
                            or "BOUGHT!")
                        tweenScale(sc, 1.12, 0.14, Enum.EasingStyle.Back)
                        task.delay(0.65, function()
                            if obj.Parent then
                                setBtnText(origText)
                                tweenScale(sc, 1.0, 0.15, Enum.EasingStyle.Quad)
                            end
                        end)
                    end
                end)
            end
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
    elseif kind == "cooldown_radial" then
        -- Live Cooldown Radial Micro-Controller: set attribute `CooldownDuration` (seconds) to run smooth radial sweep!
        local rClip = obj:FindFirstChild("RightClip")
        local lClip = obj:FindFirstChild("LeftClip")
        local rFill = rClip and rClip:FindFirstChild("Fill")
        local lFill = lClip and lClip:FindFirstChild("Fill")
        local cdLbl = obj:FindFirstChild("CooldownLabel")
        local cdConn = nil
        local function setRadialFrac(v)
            v = math.clamp(v, 0, 1)
            if rClip then rClip.Visible = v > 0.001 end
            if lClip then lClip.Visible = v > 0.5 end
            if rFill then rFill.Rotation = math.min(v * 360, 180) end
            if lFill then lFill.Rotation = math.max(v * 360 - 180, 0) end
        end
        setRadialFrac(tonumber(obj:GetAttribute("Value")) or 0)
        obj:GetAttributeChangedSignal("CooldownDuration"):Connect(function()
            local dur = tonumber(obj:GetAttribute("CooldownDuration")) or 0
            if cdConn then cdConn:Disconnect(); cdConn = nil end
            if dur <= 0.01 then
                obj:SetAttribute("Disabled", false)
                setRadialFrac(0)
                if cdLbl and cdLbl:IsA("TextLabel") then cdLbl.Text = "" end
                return
            end
            obj:SetAttribute("Disabled", true)
            local tEnd = os.clock() + dur
            cdConn = RunService.Heartbeat:Connect(function()
                local rem = math.max(0, tEnd - os.clock())
                local frac = rem / dur
                obj:SetAttribute("Value", frac)
                setRadialFrac(frac)
                if cdLbl and cdLbl:IsA("TextLabel") then
                    cdLbl.Text = rem > 0.05 and string.format("%.1fs", rem) or ""
                end
                if rem <= 0 then
                    if cdConn then cdConn:Disconnect(); cdConn = nil end
                    obj:SetAttribute("Disabled", false)
                    local sc = obj:FindFirstChildOfClass("UIScale")
                    if sc then tweenScale(sc, 1.10, 0.14, Enum.EasingStyle.Back); task.delay(0.16, function() if sc.Parent then tweenScale(sc, 1.0, 0.14) end end) end
                end
            end)
        end)
    elseif kind == "viewport" or kind == "viewport_card" then
        -- Live 3D Viewport Micro-Controller: auto-frames child Model/BasePart & spins smoothly on hover!
        local vp = if obj:IsA("ViewportFrame") then obj else obj:FindFirstChild("Viewport")
        if vp and vp:IsA("ViewportFrame") then
            local cam = vp:FindFirstChildOfClass("Camera") or Instance.new("Camera")
            cam.FieldOfView = 38
            cam.Parent = vp
            vp.CurrentCamera = cam
            local yaw = 0.45
            local function frameViewport()
                local mdl = vp:FindFirstChildOfClass("Model") or vp:FindFirstChildOfClass("BasePart")
                if not mdl then return end
                local cf, sz
                if mdl:IsA("Model") then cf, sz = mdl:GetBoundingBox() else cf, sz = mdl.CFrame, mdl.Size end
                local rad = math.max(sz.X, sz.Y, sz.Z, 0.5) * 0.5
                local dist = rad * 2.65
                cam.CFrame = CFrame.lookAt(cf.Position + Vector3.new(math.sin(yaw) * dist, rad * 0.42, math.cos(yaw) * dist), cf.Position)
            end
            frameViewport()
            vp.ChildAdded:Connect(function() task.defer(frameViewport) end)
            table.insert(cleanupConns, RunService.RenderStepped:Connect(function(dt)
                if obj:GetAttribute("_Hovered") == true then
                    yaw += dt * 1.45
                    frameViewport()
                end
            end))
        end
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
                TweenService:Create(fl, TweenInfo.new(0.24, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Size = UDim2.fromScale(v, 1), Position = UDim2.fromScale(v * 0.5, 0.5) }):Play()
            end
        end)
    end
end
"#;

const UI_ANIMATOR_FOOD_STORE_ADDON: &str = r#"
-- Food Store Template Interactive Simulator State (Coins, XP, Hotbar, Category Tabs, Floating Toasts)
local coins = 633637.2
local xpPct = 0.56
local xpLevel = 29
local selectedHotbar = 3
local coinsLbl = root:FindFirstChild("header_coins_txt", true)
local xpBar = root:FindFirstChild("xp_progress_bar", true)
local xpPctLbl = root:FindFirstChild("xp_pct_lbl", true)
local xpLvlLbl = root:FindFirstChild("xp_lvl_lbl", true)

local function fmtCoins(n)
    local whole = math.floor(n)
    local dec = math.floor((n - whole) * 10 + 0.5)
    local s = tostring(whole)
    local k
    repeat s, k = string.gsub(s, "^(-?%d+)(%d%d%d)", "%1,%2") until k == 0
    return dec > 0 and (s .. "." .. tostring(dec)) or s
end

local function spawnToast(msg, col, anchorObj)
    local toast = Instance.new("TextLabel")
    toast.Name = "FloatingToast"
    toast.BackgroundTransparency = 1
    toast.Font = Enum.Font.FredokaOne
    toast.Text = msg
    toast.TextColor3 = col or Color3.fromRGB(166, 255, 61)
    toast.TextScaled = true
    toast.Size = UDim2.fromScale(0.24, 0.055)
    toast.AnchorPoint = Vector2.new(0.5, 0.5)
    if anchorObj and anchorObj:IsA("GuiObject") then
        local ap = anchorObj.AbsolutePosition + anchorObj.AbsoluteSize * 0.5
        local rp = root.AbsolutePosition
        local rs = root.AbsoluteSize
        local rx = rs.X > 1 and math.clamp((ap.X - rp.X) / rs.X, 0.12, 0.88) or 0.5
        local ry = rs.Y > 1 and math.clamp((ap.Y - rp.Y) / rs.Y, 0.12, 0.85) or 0.45
        toast.Position = UDim2.fromScale(rx, ry)
    else
        toast.Position = UDim2.fromScale(0.5, 0.42)
    end
    toast.ZIndex = 200
    local st = Instance.new("UIStroke", toast)
    st.Color = Color3.fromRGB(20, 16, 14)
    pcall(function() st.StrokeSizingMode = Enum.StrokeSizingMode.ScaledSize end)
    st.Thickness = 0.045
    toast.Parent = root
    TweenService:Create(toast, TweenInfo.new(0.75, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {
        Position = UDim2.fromScale(toast.Position.X.Scale, toast.Position.Y.Scale - 0.09),
        TextTransparency = 1,
    }):Play()
    TweenService:Create(st, TweenInfo.new(0.75), { Transparency = 1 }):Play()
    task.delay(0.8, function() if toast.Parent then toast:Destroy() end end)
end

local function addCoins(delta, anchorObj, tag)
    coins = math.max(0, coins + delta)
    if coinsLbl and coinsLbl:IsA("TextLabel") then
        coinsLbl.Text = fmtCoins(coins)
        local cs = coinsLbl:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", coinsLbl)
        cs.Scale = 1.18
        tweenScale(cs, 1.0, 0.22, Enum.EasingStyle.Back)
    end
    if tag then
        spawnToast(tag, delta >= 0 and Color3.fromRGB(134, 255, 76) or Color3.fromRGB(255, 224, 56), anchorObj)
    end
end

local function gainXp(amount)
    xpPct += amount
    if xpPct >= 1.0 then
        xpPct -= 1.0
        xpLevel += 1
        spawnToast("LEVEL UP! lv. " .. tostring(xpLevel), Color3.fromRGB(255, 224, 56), xpBar)
    end
    if xpBar then xpBar:SetAttribute("Value", xpPct) end
    if xpPctLbl and xpPctLbl:IsA("TextLabel") then xpPctLbl.Text = tostring(math.floor(xpPct * 100 + 0.5)) .. "%" end
    if xpLvlLbl and xpLvlLbl:IsA("TextLabel") then xpLvlLbl.Text = "lv. " .. tostring(xpLevel) end
end

local function getAsset(k) return gui:GetAttribute("Asset_" .. k) or "" end
local tabCatalog = {
    tab_food = {
        { id = "apple",       title = "Apple",       price = "3412", stat = "+500 HP",   c1 = Color3.fromRGB(255, 52, 136), c2 = Color3.fromRGB(214, 12, 40),  icon = getAsset("food_apple") },
        { id = "bananas",     title = "Bananas",     price = "3412", stat = "+500 HP",   c1 = Color3.fromRGB(255, 222, 36), c2 = Color3.fromRGB(235, 126, 14), icon = getAsset("food_bananas") },
        { id = "cookie",      title = "Cookie",      price = "3412", stat = "+500 HP",   c1 = Color3.fromRGB(242, 166, 59), c2 = Color3.fromRGB(186, 86, 18),  icon = getAsset("food_cookie") },
        { id = "blueberries", title = "Blueberries", price = "3412", stat = "+500 HP",   c1 = Color3.fromRGB(164, 62, 242), c2 = Color3.fromRGB(88, 16, 212),  icon = getAsset("food_blueberries") },
    },
    tab_swords = {
        { id = "apple",       title = "Frost Blade",  price = "12500", stat = "+180 DMG", c1 = Color3.fromRGB(48, 206, 255), c2 = Color3.fromRGB(14, 96, 224),  icon = getAsset("cartoon_sword") },
        { id = "bananas",     title = "Solar Saber",  price = "24000", stat = "+340 DMG", c1 = Color3.fromRGB(255, 190, 32), c2 = Color3.fromRGB(224, 82, 14),  icon = getAsset("cartoon_sword") },
        { id = "cookie",      title = "Lava Katana",  price = "48000", stat = "+620 DMG", c1 = Color3.fromRGB(255, 68, 52),  c2 = Color3.fromRGB(168, 14, 24),  icon = getAsset("cartoon_sword") },
        { id = "blueberries", title = "Void Reaver",  price = "95000", stat = "+1.2K DMG",c1 = Color3.fromRGB(148, 48, 255), c2 = Color3.fromRGB(62, 10, 168),  icon = getAsset("cartoon_sword") },
    },
    tab_boosts = {
        { id = "apple",       title = "2x Coins",     price = "5000",  stat = "15 mins",  c1 = Color3.fromRGB(255, 214, 42), c2 = Color3.fromRGB(224, 134, 10), icon = getAsset("cartoon_coin") },
        { id = "bananas",     title = "2x Luck",      price = "7500",  stat = "15 mins",  c1 = Color3.fromRGB(92, 240, 42),  c2 = Color3.fromRGB(22, 168, 18),  icon = getAsset("cartoon_coin") },
        { id = "cookie",      title = "Speed +50%",   price = "4000",  stat = "10 mins",  c1 = Color3.fromRGB(52, 214, 255), c2 = Color3.fromRGB(16, 118, 214), icon = getAsset("shop_basket") },
        { id = "blueberries", title = "Mega XP x3",   price = "9900",  stat = "20 mins",  c1 = Color3.fromRGB(232, 62, 255), c2 = Color3.fromRGB(132, 16, 212), icon = getAsset("cartoon_coin") },
    },
}

local function switchStoreCategory(tabName)
    local items = tabCatalog[tabName]
    if not items then return end
    for _, tb in ipairs(tabButtons) do
        local g = tb:FindFirstChildOfClass("UIGradient")
        if g then
            if string.lower(tb.Name) == tabName then
                g.Color = ColorSequence.new(Color3.fromRGB(124, 240, 38), Color3.fromRGB(36, 186, 14))
            else
                g.Color = ColorSequence.new(Color3.fromRGB(198, 208, 220), Color3.fromRGB(130, 142, 158))
            end
        end
    end
    for i, item in ipairs(items) do
        local card = root:FindFirstChild("card_" .. item.id, true)
        if card then
            local g = card:FindFirstChildOfClass("UIGradient")
            if g then g.Color = ColorSequence.new(item.c1, item.c2) end
            local tl = card:FindFirstChild("title_" .. item.id, true)
            if tl and tl:IsA("TextLabel") then tl.Text = item.title end
            local pl = card:FindFirstChild("price_" .. item.id, true)
            if pl and pl:IsA("TextLabel") then pl.Text = item.price end
            local sl = card:FindFirstChild("stat_" .. item.id, true)
            if sl and sl:IsA("TextLabel") then sl.Text = item.stat end
            if item.icon ~= "" then
                local ic = card:FindFirstChild("icon_" .. item.id, true)
                if ic and ic:IsA("ImageLabel") then ic.Image = item.icon end
                local wm = card:FindFirstChild("watermark_" .. item.id, true)
                if wm and wm:IsA("ImageLabel") then wm.Image = item.icon end
            end
            local cs = card:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", card)
            cs.Scale = 0.90
            task.delay((i - 1) * 0.03, function()
                if card.Parent then
                    tweenScale(cs, 1.0, 0.22, Enum.EasingStyle.Back)
                end
            end)
        end
    end
end

local hotbarSlots = {}
local function selectHotbar(i)
    selectedHotbar = i
    for idx, s in ipairs(hotbarSlots) do
        local g = s:FindFirstChildOfClass("UIGradient")
        if g then
            g.Color = (idx == i)
                and ColorSequence.new(Color3.fromRGB(124, 240, 38), Color3.fromRGB(30, 184, 12))
                or ColorSequence.new(Color3.fromRGB(200, 210, 222), Color3.fromRGB(134, 146, 162))
        end
        local sc = s:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", s)
        tweenScale(sc, (idx == i) and 1.10 or 1.0, 0.18, Enum.EasingStyle.Back)
    end
end
for i = 1, 6 do
    local sl = root:FindFirstChild("hotbar_slot_" .. tostring(i), true)
    if sl and sl:IsA("GuiObject") then
        hotbarSlots[i] = sl
        sl.Active = true
        sl.InputBegan:Connect(function(inp)
            if inp.UserInputType == Enum.UserInputType.MouseButton1 or inp.UserInputType == Enum.UserInputType.Touch then
                selectHotbar(i)
            end
        end)
    end
end

local numKeys = { Enum.KeyCode.One, Enum.KeyCode.Two, Enum.KeyCode.Three, Enum.KeyCode.Four, Enum.KeyCode.Five, Enum.KeyCode.Six }
table.insert(cleanupConns, UserInputService.InputBegan:Connect(function(input, gp)
    if gp then return end
    for i, kc in ipairs(numKeys) do
        if input.KeyCode == kc and hotbarSlots[i] then
            selectHotbar(i)
        end
    end
end))

events.TabChanged.Event:Connect(function(tname)
    switchStoreCategory(string.lower(tname))
end)
events.ActionTriggered.Event:Connect(function(aname)
    local l = string.lower(aname)
    local btnObj = root:FindFirstChild(aname, true)
    if l == "btn_add_coins" then
        addCoins(10000, btnObj, "+10,000 Coins!")
    elseif l == "nav_sell" then
        addCoins(2500, btnObj, "Sold! +2,500")
    elseif l == "nav_base" then
        spawnToast("Teleporting to Base!", Color3.fromRGB(80, 226, 255), btnObj)
    elseif l == "nav_buy" then
        gui:SetAttribute("Open", not (gui:GetAttribute("Open") == true))
    elseif string.sub(l, 1, 8) == "btn_buy_" then
        local cid = string.sub(l, 9)
        local pl = root:FindFirstChild("price_" .. cid, true)
        local sl = root:FindFirstChild("stat_" .. cid, true)
        local price = (pl and pl:IsA("TextLabel") and tonumber(pl.Text)) or 3412
        local statTxt = (sl and sl:IsA("TextLabel") and sl.Text) or "+500 HP"
        if coins >= price then
            addCoins(-price, btnObj, statTxt .. " (-" .. tostring(price) .. ")")
            gainXp(0.08)
        else
            spawnToast("Not enough coins!", Color3.fromRGB(255, 86, 86), btnObj)
        end
    end
end)
"#;

const UI_ANIMATOR_CORE_MID: &str = r#"
-- Modal Open / Close with Declarative Open Tween + Staggered Card Cascade + Optional Blur
local isModal = gui:GetAttribute("IsModal") ~= false
local bdGui = gui.Parent and gui.Parent:FindFirstChild(gui.Name .. "_Backdrop")
local backdrop = (bdGui and bdGui:FindFirstChild("ModalBackdrop")) or gui:FindFirstChild("ModalBackdrop")
local modalFrame = root:FindFirstChild("store_modal_frame", true)
local hasHudDock = root:FindFirstChild("hotbar_slot_1", true) ~= nil
local modalScale = modalFrame and (modalFrame:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", modalFrame)) or rootScale
local isOpen = false
local function setOpen(openState)
    isOpen = openState
    local base = tonumber(root:GetAttribute("BaseScale")) or 1.0
    local blur = Lighting:FindFirstChild("MeshForgeUIBlur")
    local targetPanel = (hasHudDock and modalFrame) or root
    local targetScale = (hasHudDock and modalFrame) and modalScale or rootScale
    local targetBase = (hasHudDock and modalFrame) and 1.0 or base
    if openState then
        if backdrop and backdrop:IsA("GuiObject") then backdrop.Visible = isModal end
        for _, tb in ipairs(tabButtons) do if hasHudDock then tb.Visible = true end end
        playOpenTween(targetPanel, targetScale, targetBase, true)
        if isModal then
            if not blur then
                blur = Instance.new("BlurEffect")
                blur.Name = "MeshForgeUIBlur"
                blur.Size = 0
                blur.Parent = Lighting
            end
            TweenService:Create(blur, TweenInfo.new(0.25), { Size = 10 }):Play()
        end
        for i, entry in ipairs(cascadeCards) do
            if i <= 20 then
                entry.scale.Scale = 0.92
                task.delay(i * 0.025, function()
                    if entry.obj.Parent then
                        tweenScale(entry.scale, 1.0, 0.24, Enum.EasingStyle.Back)
                    end
                end)
            end
        end
    else
        if isModal and blur then TweenService:Create(blur, TweenInfo.new(0.18), { Size = 0 }):Play() end
        local tw = playOpenTween(targetPanel, targetScale, targetBase, false)
        tw.Completed:Connect(function()
            if not isOpen then
                if backdrop and backdrop:IsA("GuiObject") then backdrop.Visible = false end
                targetPanel.Visible = false
                for _, tb in ipairs(tabButtons) do if hasHudDock then tb.Visible = false end end
            end
        end)
    end
end
"#;

const UI_ANIMATOR_INIT_HIDDEN: &str = r#"
isOpen = false
if backdrop and backdrop:IsA("GuiObject") then backdrop.Visible = false end
root.Visible = false
gui:SetAttribute("Open", false)
gui:GetAttributeChangedSignal("Open"):Connect(function()
    setOpen(gui:GetAttribute("Open") == true)
end)
"#;

const UI_ANIMATOR_INIT_DEFAULT: &str = r#"
isOpen = root.Visible
gui:SetAttribute("Open", isOpen)
gui:GetAttributeChangedSignal("Open"):Connect(function()
    setOpen(gui:GetAttribute("Open") == true)
end)
if isOpen then
    task.defer(function() setOpen(true) end)
elseif backdrop and backdrop:IsA("GuiObject") then
    backdrop.Visible = false
end
"#;

const UI_ANIMATOR_CORE_TAIL: &str = r#"
-- Optional modal toggle keybind (opt-in via gui:SetAttribute("ToggleKey", "M") so gameplay keys like G are never hijacked)
table.insert(cleanupConns, UserInputService.InputBegan:Connect(function(input, gp)
    if gp then return end
    local tk = gui:GetAttribute("ToggleKey")
    if isModal and type(tk) == "string" and tk ~= "" then
        local okKey, kc = pcall(function() return (Enum.KeyCode :: any)[tk] end)
        if okKey and kc and input.KeyCode == kc then
            gui:SetAttribute("Open", not isOpen)
        end
    end
end))

-- 60 FPS Ambient Juice Loop (skips work when closed/hidden; cleans up on Destroy)
local t = 0
local nextShine = 2.2
table.insert(cleanupConns, RunService.RenderStepped:Connect(function(dt)
    if not gui.Parent or not root.Visible then return end
    t += dt
    for _, grad in ipairs(rainbows) do
        local u = (t * 0.42) % 1
        grad.Offset = Vector2.new((u * 2) - 1, 0)
    end
    for _, b in ipairs(bobbers) do
        local dy = math.sin(t * 2.8 + b.phase) * 0.010
        b.obj.Position = UDim2.fromScale(b.basePos.X.Scale, b.basePos.Y.Scale + dy)
        b.obj.Rotation = b.baseRot + math.sin(t * 2.0 + b.phase) * 2.2
    end
    for _, p in ipairs(pulsers) do
        if not p.obj:GetAttribute("_Hovered") then
            local s = 1.0 + math.max(0, math.sin(t * 2.4 + p.phase)) * 0.025
            p.scale.Scale = s
        end
    end
    if t >= nextShine then
        nextShine = t + 3.2
        for i, sh in ipairs(shines) do
            task.delay(i * 0.12, function()
                if sh.frame.Parent and root.Visible then
                    sh.frame.Position = UDim2.fromScale(-0.6, 0)
                    TweenService:Create(sh.frame, TweenInfo.new(0.55, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Position = UDim2.fromScale(1.4, 0) }):Play()
                end
            end)
        end
    end
end))

gui.Destroying:Connect(function()
    for _, c in ipairs(cleanupConns) do
        if c and c.Connected then c:Disconnect() end
    end
    if isModal then
        local blur = Lighting:FindFirstChild("MeshForgeUIBlur")
        if blur then blur:Destroy() end
    end
end)
"#;

pub fn build_roblox_studio_plugin_luau() -> String {
    crate::game_export::build_unified_roblox_plugin_luau()
}
