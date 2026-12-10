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
        local hovered = false

        obj.MouseEnter:Connect(function()
            hovered = true
            obj:SetAttribute("_Hovered", true)
            TweenService:Create(sc, TweenInfo.new(0.14, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = 1.06 }):Play()
            if shine then
                shine.Position = UDim2.fromScale(-0.6, 0)
                TweenService:Create(shine, TweenInfo.new(0.45, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Position = UDim2.fromScale(1.4, 0) }):Play()
            end
        end)
        obj.MouseLeave:Connect(function()
            hovered = false
            obj:SetAttribute("_Hovered", false)
            TweenService:Create(sc, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Scale = 1.0 }):Play()
        end)
        obj.MouseButton1Down:Connect(function()
            TweenService:Create(sc, TweenInfo.new(0.08, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Scale = 0.92 }):Play()
        end)
        obj.MouseButton1Up:Connect(function()
            TweenService:Create(sc, TweenInfo.new(0.16, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = hovered and 1.04 or 1.0 }):Play()
        end)

        if anim == "pulse" then
            table.insert(pulsers, { obj = obj, scale = sc, phase = #pulsers * 0.65 })
        end

        if kind == "toggle" then
            obj.Activated:Connect(function()
                local chk = not (obj:GetAttribute("Checked") == true)
                obj:SetAttribute("Checked", chk)
                local kn = obj:FindFirstChild("Knob")
                if kn then
                    TweenService:Create(kn, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {
                        Position = UDim2.fromScale(chk and 0.52 or 0.06, 0.12)
                    }):Play()
                end
                TweenService:Create(obj, TweenInfo.new(0.16), {
                    BackgroundColor3 = chk and Color3.fromRGB(34, 197, 94) or Color3.fromRGB(51, 65, 85)
                }):Play()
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
                                Color = (tb == obj) and Color3.fromRGB(255, 255, 255) or Color3.fromRGB(20, 11, 6),
                                Thickness = (tb == obj) and 4 or 3,
                            }):Play()
                        end
                    end
                    events.TabChanged:Fire(obj.Name)
                end)
            else
                local lblObj = obj:FindFirstChild("Label")
                local function getBtnText() return (lblObj and lblObj:IsA("TextLabel")) and lblObj.Text or obj.Text end
                local function setBtnText(s) if lblObj and lblObj:IsA("TextLabel") then lblObj.Text = s else obj.Text = s end end
                local origText = getBtnText()
                obj.Activated:Connect(function()
                    events.ActionTriggered:Fire(obj.Name)
                    if string.find(lname, "buy") or string.find(lname, "equip") or string.find(lname, "pickup") or string.find(lname, "display") then
                        setBtnText(string.find(lname, "equip") and "EQUIPPED!"
                            or (string.find(lname, "pickup") and "CLAIMED!")
                            or (string.find(lname, "display") and "ACTIVE!")
                            or "BOUGHT!")
                        TweenService:Create(sc, TweenInfo.new(0.14, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = 1.12 }):Play()
                        task.delay(0.65, function()
                            if obj.Parent then
                                setBtnText(origText)
                                TweenService:Create(sc, TweenInfo.new(0.15), { Scale = 1.0 }):Play()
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

-- Interactive Simulator Store State (Coins, XP, Hotbar, Category Tabs, Floating Toasts)
local coins = 633637.2
local xpPct = 0.56
local xpLevel = 29
local selectedHotbar = 3
local coinsLbl = root:FindFirstChild("header_coins_txt", true)
local xpBar = root:FindFirstChild("xp_progress_bar", true)
local xpPctLbl = root:FindFirstChild("xp_pct_lbl", true)
local xpLvlLbl = root:FindFirstChild("xp_lvl_lbl", true)
local modalFrame = root:FindFirstChild("store_modal_frame", true)
local hasHudDock = root:FindFirstChild("hotbar_slot_1", true) ~= nil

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
    st.Color = Color3.fromRGB(11, 18, 32); st.Thickness = 3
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
        TweenService:Create(cs, TweenInfo.new(0.22, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = 1.0 }):Play()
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

-- Category Tab Catalog (Food / Swords / Boosts — reads real uploaded Asset_* attributes from MeshForge!)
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
                    TweenService:Create(cs, TweenInfo.new(0.22, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = 1.0 }):Play()
                end
            end)
        end
    end
end

-- Interactive 6-Slot Hotbar
local hotbarSlots = {}
for i = 1, 6 do
    local sl = root:FindFirstChild("hotbar_slot_" .. tostring(i), true)
    if sl and sl:IsA("GuiObject") then
        hotbarSlots[i] = sl
        sl.Active = true
        sl.InputBegan:Connect(function(inp)
            if inp.UserInputType == Enum.UserInputType.MouseButton1 or inp.UserInputType == Enum.UserInputType.Touch then
                selectedHotbar = i
                for idx, s in ipairs(hotbarSlots) do
                    local g = s:FindFirstChildOfClass("UIGradient")
                    if g then
                        g.Color = (idx == i)
                            and ColorSequence.new(Color3.fromRGB(124, 240, 38), Color3.fromRGB(30, 184, 12))
                            or ColorSequence.new(Color3.fromRGB(200, 210, 222), Color3.fromRGB(134, 146, 162))
                    end
                    local sc = s:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", s)
                    TweenService:Create(sc, TweenInfo.new(0.18, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = (idx == i) and 1.10 or 1.0 }):Play()
                end
            end
        end)
    end
end

-- Wire Store Nav, +, Buy & Category Tabs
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

-- Modal Open / Close with CanvasGroup Fade + Back.Out Pop + Staggered Card Cascade + Optional Blur
local isModal = gui:GetAttribute("IsModal") ~= false
local isOpen = true
local modalScale = modalFrame and (modalFrame:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", modalFrame)) or rootScale
local function setOpen(openState)
    isOpen = openState
    local base = tonumber(root:GetAttribute("BaseScale")) or 1.0
    local blur = Lighting:FindFirstChild("MeshForgeUIBlur")
    local targetPanel = (hasHudDock and modalFrame) or root
    local targetScale = (hasHudDock and modalFrame) and modalScale or rootScale
    local targetBase = (hasHudDock and modalFrame) and 1.0 or base
    if openState then
        targetPanel.Visible = true
        for _, tb in ipairs(tabButtons) do if hasHudDock then tb.Visible = true end end
        targetScale.Scale = targetBase * 0.80
        if targetPanel:IsA("CanvasGroup") then
            targetPanel.GroupTransparency = 1
            TweenService:Create(targetPanel, TweenInfo.new(0.24, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { GroupTransparency = 0 }):Play()
        end
        TweenService:Create(targetScale, TweenInfo.new(0.36, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = targetBase }):Play()
        if isModal then
            if not blur then
                blur = Instance.new("BlurEffect")
                blur.Name = "MeshForgeUIBlur"
                blur.Size = 0
                blur.Parent = Lighting
            end
            TweenService:Create(blur, TweenInfo.new(0.25), { Size = 10 }):Play()
        end
        -- Staggered card entrance cascade
        for i, entry in ipairs(cascadeCards) do
            if i <= 20 then
                entry.scale.Scale = 0.86
                task.delay(i * 0.03, function()
                    if entry.obj.Parent then
                        TweenService:Create(entry.scale, TweenInfo.new(0.26, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = 1.0 }):Play()
                    end
                end)
            end
        end
    else
        if isModal and blur then TweenService:Create(blur, TweenInfo.new(0.18), { Size = 0 }):Play() end
        if targetPanel:IsA("CanvasGroup") then
            TweenService:Create(targetPanel, TweenInfo.new(0.18, Enum.EasingStyle.Quad, Enum.EasingDirection.In), { GroupTransparency = 1 }):Play()
        end
        local tw = TweenService:Create(targetScale, TweenInfo.new(0.20, Enum.EasingStyle.Quad, Enum.EasingDirection.In), { Scale = targetBase * 0.80 })
        tw:Play()
        tw.Completed:Connect(function()
            if not isOpen then
                targetPanel.Visible = false
                for _, tb in ipairs(tabButtons) do if hasHudDock then tb.Visible = false end end
            end
        end)
    end
end

gui:SetAttribute("Open", true)
gui:GetAttributeChangedSignal("Open"):Connect(function()
    setOpen(gui:GetAttribute("Open") == true)
end)
task.defer(function() setOpen(true) end)

-- Press G to toggle Store Open/Close, or keys 1-6 to switch Hotbar slot!
local numKeys = { Enum.KeyCode.One, Enum.KeyCode.Two, Enum.KeyCode.Three, Enum.KeyCode.Four, Enum.KeyCode.Five, Enum.KeyCode.Six }
local inputConn = UserInputService.InputBegan:Connect(function(input, gp)
    if gp then return end
    if isModal and input.KeyCode == Enum.KeyCode.G then
        gui:SetAttribute("Open", not isOpen)
    end
    for i, kc in ipairs(numKeys) do
        if input.KeyCode == kc and hotbarSlots[i] then
            selectedHotbar = i
            for idx, s in ipairs(hotbarSlots) do
                local g = s:FindFirstChildOfClass("UIGradient")
                if g then
                    g.Color = (idx == i)
                        and ColorSequence.new(Color3.fromRGB(124, 240, 38), Color3.fromRGB(30, 184, 12))
                        or ColorSequence.new(Color3.fromRGB(200, 210, 222), Color3.fromRGB(134, 146, 162))
                end
                local sc = s:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", s)
                TweenService:Create(sc, TweenInfo.new(0.18, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = (idx == i) and 1.10 or 1.0 }):Play()
            end
        end
    end
end)

-- 60 FPS Ambient Juice Loop (skips work when closed/hidden; cleans up on Destroy)
local t = 0
local nextShine = 2.2
local renderConn = RunService.RenderStepped:Connect(function(dt)
    if not gui.Parent or not root.Visible then return end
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
end)

gui.Destroying:Connect(function()
    if renderConn then renderConn:Disconnect() end
    if inputConn then inputConn:Disconnect() end
    if isModal then
        local blur = Lighting:FindFirstChild("MeshForgeUIBlur")
        if blur then blur:Destroy() end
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
"#
    .to_string()
}
