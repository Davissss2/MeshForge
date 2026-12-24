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

const UI_ANIMATOR_CORE_TOP: &str = r#"-- MeshForge Transformed Roblox UI Controller & Animator (Responsive + Declarative Motion, Menus, Tabs, Widgets)
local TweenService = game:GetService("TweenService")
local RunService = game:GetService("RunService")
local UserInputService = game:GetService("UserInputService")
local GuiService = game:GetService("GuiService")
local Lighting = game:GetService("Lighting")

local gui = script.Parent
if not gui or not gui:IsA("LayerCollector") then return end
local root = gui:FindFirstChild("RootCanvas") or gui:FindFirstChildWhichIsA("GuiObject")
local isDirectHud = (gui:FindFirstChild("RootCanvas") == nil) and (gui:GetAttribute("IsModal") == false)
local rootScale = (root and not isDirectHud) and (root:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", root)) or nil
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

local function readTag(obj, attrName, childName)
    local a = obj:GetAttribute(attrName)
    if a ~= nil and tostring(a) ~= "" then return tostring(a) end
    local sv = obj:FindFirstChild(childName)
    if sv and sv:IsA("StringValue") then return sv.Value end
    return ""
end

local function parseHexColor(hex, fallback)
    if typeof(hex) == "Color3" then return hex end
    local s = tostring(hex or ""):gsub("^#", "")
    if #s >= 6 then
        local r = tonumber(string.sub(s, 1, 2), 16)
        local g = tonumber(string.sub(s, 3, 4), 16)
        local b = tonumber(string.sub(s, 5, 6), 16)
        if r and g and b then return Color3.fromRGB(r, g, b) end
    end
    return fallback
end

local function hasLayoutParent(obj)
    local p = obj.Parent
    return p ~= nil and p:FindFirstChildWhichIsA("UIGridStyleLayout") ~= nil
end

-- Declarative Motion & Tween Helpers (Hover / Press / Open)
local function tweenScale(sc, target, dur, style)
    local tw = TweenService:Create(sc, TweenInfo.new(dur or 0.14, style or Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Scale = target })
    tw:Play()
    return tw
end

local function applyRadialSweep(obj, frac)
    local v = math.clamp(frac or 0, 0, 1)
    local rClip = obj:FindFirstChild("RightClip")
    local lClip = obj:FindFirstChild("LeftClip")
    local rFill = rClip and rClip:FindFirstChild("Fill")
    local lFill = lClip and lClip:FindFirstChild("Fill")
    if rClip and rClip:IsA("GuiObject") then rClip.Visible = v > 0.001 end
    if lClip and lClip:IsA("GuiObject") then lClip.Visible = v > 0.5 end
    if rFill then
        local rg = rFill:FindFirstChild("RadialGrad") or rFill:FindFirstChildOfClass("UIGradient")
        if rg and rg:IsA("UIGradient") then rg.Rotation = math.min(v * 360, 180) end
    end
    if lFill then
        local lg = lFill:FindFirstChild("RadialGrad") or lFill:FindFirstChildOfClass("UIGradient")
        if lg and lg:IsA("UIGradient") then lg.Rotation = 180 + math.max(v * 360 - 180, 0) end
    end
end

local function applyDisabledVisual(btn)
    local st = readTag(btn, "MFState", "_MFState")
    local dis = (btn:GetAttribute("Disabled") == true) or (string.lower(st) == "disabled")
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

local function bindHoverPress(btn, shine, hoverScale, pressScale, tiltOnHover)
    local sc = btn:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", btn)
    local hScale = tonumber(btn:GetAttribute("HoverScale")) or hoverScale or 1.06
    local pScale = tonumber(btn:GetAttribute("PressScale")) or pressScale or 0.92
    local baseRot = btn.Rotation
    local hovered = false
    applyDisabledVisual(btn)
    table.insert(cleanupConns, btn:GetAttributeChangedSignal("Disabled"):Connect(function() applyDisabledVisual(btn) end))
    table.insert(cleanupConns, btn:GetAttributeChangedSignal("MFState"):Connect(function() applyDisabledVisual(btn) end))
    table.insert(cleanupConns, btn.MouseEnter:Connect(function()
        if btn:GetAttribute("Disabled") == true or btn:GetAttribute("MFState") == "disabled" then return end
        hovered = true
        btn:SetAttribute("_Hovered", true)
        if btn:GetAttribute("MFState") ~= "active" then btn:SetAttribute("MFState", "hover") end
        tweenScale(sc, hScale, 0.14, Enum.EasingStyle.Back)
        if tiltOnHover then
            TweenService:Create(btn, TweenInfo.new(0.14, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Rotation = baseRot + 2.2 }):Play()
        end
        if shine then
            shine.Position = UDim2.fromScale(-0.5, 0.5)
            TweenService:Create(shine, TweenInfo.new(0.45, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Position = UDim2.fromScale(1.5, 0.5) }):Play()
        end
    end))
    table.insert(cleanupConns, btn.MouseLeave:Connect(function()
        hovered = false
        btn:SetAttribute("_Hovered", false)
        if btn:GetAttribute("Disabled") ~= true and btn:GetAttribute("MFState") ~= "active" then btn:SetAttribute("MFState", "normal") end
        tweenScale(sc, 1.0, 0.16, Enum.EasingStyle.Quad)
        if tiltOnHover then
            TweenService:Create(btn, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Rotation = baseRot }):Play()
        end
    end))
    table.insert(cleanupConns, btn.MouseButton1Down:Connect(function()
        if btn:GetAttribute("Disabled") == true or btn:GetAttribute("MFState") == "disabled" then return end
        tweenScale(sc, pScale, 0.08, Enum.EasingStyle.Quad)
    end))
    table.insert(cleanupConns, btn.MouseButton1Up:Connect(function()
        if btn:GetAttribute("Disabled") == true or btn:GetAttribute("MFState") == "disabled" then return end
        tweenScale(sc, hovered and (hScale - 0.02) or 1.0, 0.16, Enum.EasingStyle.Back)
    end))
    return sc
end

local function playOpenTween(panel, sc, baseScale, openState)
    if openState then
        panel.Visible = true
        sc.Scale = baseScale * 0.90
        if panel:IsA("CanvasGroup") then
            panel.GroupTransparency = 1
            TweenService:Create(panel, TweenInfo.new(0.22, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { GroupTransparency = 0 }):Play()
        end
        return tweenScale(sc, baseScale, 0.26, Enum.EasingStyle.Back)
    else
        if panel:IsA("CanvasGroup") then
            TweenService:Create(panel, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.In), { GroupTransparency = 1 }):Play()
        end
        local tw = TweenService:Create(sc, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.In), { Scale = baseScale * 0.90 })
        tw:Play()
        return tw
    end
end

-- Responsive Viewport Breakpoint Scaling (Phone / Tablet / Desktop / 4K)
local function updateResponsiveScale()
    if not root or isDirectHud or not rootScale then return end
    local cam = workspace.CurrentCamera
    if not cam then return end
    local vp = cam.ViewportSize
    local baseScale = (vp.X > 2200) and 1.06 or 1.0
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

-- Tab Group & Declarative Action Registry
local tabPagesByGroup = {} -- [group] = { { page = string, obj = GuiObject } }
local tabBtnsByGroup = {}  -- [group] = { { page = string, btn = GuiButton } }
local hotkeyBindings = {}  -- { { key = Enum.KeyCode, fn = () -> () } }
local touchHiddenNodes = {}

local function switchTabGroup(groupName, pageId)
    local gKey = (groupName and groupName ~= "") and groupName or "default"
    local pages = tabPagesByGroup[gKey]
    if not pages then
        for k, list in pairs(tabPagesByGroup) do
            for _, item in ipairs(list) do
                if string.lower(item.page) == string.lower(pageId) then
                    gKey = k
                    pages = list
                    break
                end
            end
            if pages then break end
        end
    end
    local btns = tabBtnsByGroup[gKey]
    if btns then
        if not btns._stylesCached then
            btns._stylesCached = true
            for _, entry in ipairs(btns) do
                local bg = entry.btn:FindFirstChild("BgFill")
                local gr = (bg and bg:FindFirstChildOfClass("UIGradient")) or entry.btn:FindFirstChildOfClass("UIGradient")
                local st = entry.btn:FindFirstChild("BorderStroke") or entry.btn:FindFirstChildOfClass("UIStroke")
                local isInitVis = false
                if pages then
                    for _, item in ipairs(pages) do
                        if string.lower(item.page) == string.lower(entry.page) and item.obj.Visible then isInitVis = true; break end
                    end
                end
                if isInitVis and not btns._activeGrad and gr then btns._activeGrad = gr.Color; btns._activeStroke = st and st.Color or nil
                elseif not isInitVis and not btns._inactiveGrad and gr then btns._inactiveGrad = gr.Color; btns._inactiveStroke = st and st.Color or nil end
            end
        end
    end
    if pages then
        for _, item in ipairs(pages) do
            local show = (string.lower(item.page) == string.lower(pageId))
            item.obj.Visible = show
            if show then
                local sc = item.obj:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", item.obj)
                sc.Scale = 0.96
                tweenScale(sc, 1.0, 0.20, Enum.EasingStyle.Back)
            end
        end
    end
    if btns then
        for _, entry in ipairs(btns) do
            local active = (string.lower(entry.page) == string.lower(pageId))
            entry.btn:SetAttribute("MFState", active and "active" or "normal")
            local bg = entry.btn:FindFirstChild("BgFill")
            local gr = (bg and bg:FindFirstChildOfClass("UIGradient")) or entry.btn:FindFirstChildOfClass("UIGradient")
            if gr and btns._activeGrad and btns._inactiveGrad then
                gr.Color = active and btns._activeGrad or btns._inactiveGrad
            end
            local st = entry.btn:FindFirstChild("BorderStroke") or entry.btn:FindFirstChildOfClass("UIStroke")
            if st and st:IsA("UIStroke") then
                local origCol = st:GetAttribute("_OrigColor")
                if origCol == nil then
                    origCol = st.Color
                    st:SetAttribute("_OrigColor", origCol)
                end
                local targetCol = active and (btns._activeStroke or Color3.fromRGB(255, 255, 255)) or (btns._inactiveStroke or origCol)
                TweenService:Create(st, TweenInfo.new(0.16), { Color = targetCol }):Play()
            end
            local sc = entry.btn:FindFirstChildOfClass("UIScale")
            if sc then tweenScale(sc, active and 1.04 or 1.0, 0.16, Enum.EasingStyle.Back) end
        end
    end
    events.TabChanged:Fire(gKey, pageId)
end

local function updateTouchVisibility()
    local isTouchOnly = UserInputService.TouchEnabled and not UserInputService.KeyboardEnabled
    for _, obj in ipairs(touchHiddenNodes) do
        if obj.Parent then obj.Visible = not isTouchOnly end
    end
end

-- Collect interactive & animated components across ALL children of gui (supports both RootCanvas & direct-HUD!)
local rainbows, bobbers, floaters, pulsers, spinners, shakers, glowPulsers, shines, tabButtons, cascadeCards = {}, {}, {}, {}, {}, {}, {}, {}, {}, {}

local function executeAction(actionStr, sourceBtn)
    if not actionStr or actionStr == "" then return false end
    local low = string.lower(actionStr)
    if low == "close" then
        gui:SetAttribute("Open", false)
        return true
    elseif string.sub(low, 1, 5) == "open:" then
        local target = string.sub(actionStr, 6)
        local peer = gui.Parent and gui.Parent:FindFirstChild(target)
        if peer and peer:IsA("ScreenGui") then
            peer:SetAttribute("Open", true)
        elseif target == gui.Name then
            gui:SetAttribute("Open", true)
        end
        return true
    elseif string.sub(low, 1, 7) == "toggle:" then
        local target = string.sub(actionStr, 8)
        local peer = gui.Parent and gui.Parent:FindFirstChild(target)
        if peer and peer:IsA("ScreenGui") then
            peer:SetAttribute("Open", not (peer:GetAttribute("Open") == true))
        elseif target == gui.Name then
            gui:SetAttribute("Open", not (gui:GetAttribute("Open") == true))
        end
        return true
    elseif string.sub(low, 1, 4) == "tab:" then
        local rest = string.sub(actionStr, 5)
        local grp, pg = string.match(rest, "^([^:]+):(.+)$")
        if grp and pg then
            switchTabGroup(grp, pg)
        else
            local ownGrp = readTag(sourceBtn, "MFTabGroup", "_MFTabGroup")
            switchTabGroup(ownGrp ~= "" and ownGrp or "default", rest)
        end
        return true
    end
    return false
end

for _, obj in ipairs(gui:GetDescendants()) do
    if not obj:IsA("GuiObject") then continue end
    local anim = string.lower(readTag(obj, "Anim", "_MFAnim"))
    local pat = string.lower(readTag(obj, "Pattern", "_MFPattern"))
    local kind = string.lower(readTag(obj, "MFKind", "_MFKind"))
    local action = readTag(obj, "MFAction", "_MFAction")
    local tabGroup = readTag(obj, "MFTabGroup", "_MFTabGroup")
    local tabPage = readTag(obj, "MFTabPage", "_MFTabPage")
    local hotkey = readTag(obj, "MFHotkey", "_MFHotkey")

    if obj:GetAttribute("HideOnTouch") == true or readTag(obj, "HideOnTouch", "_MFHideOnTouch") == "true" then
        table.insert(touchHiddenNodes, obj)
    end
    if tabPage ~= "" then
        local g = (tabGroup ~= "") and tabGroup or "default"
        tabPagesByGroup[g] = tabPagesByGroup[g] or {}
        table.insert(tabPagesByGroup[g], { page = tabPage, obj = obj })
    end

    if pat == "rainbow" or anim == "rainbow" then
        local bg = obj:FindFirstChild("BgFill")
        local grad = obj:FindFirstChildOfClass("UIGradient") or (bg and bg:FindFirstChildOfClass("UIGradient"))
        if grad then table.insert(rainbows, grad) end
    end
    if anim == "bob" then
        local layManaged = hasLayoutParent(obj)
        local sc = layManaged and (obj:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", obj)) or nil
        table.insert(bobbers, { obj = obj, basePos = obj.Position, baseRot = obj.Rotation, phase = #bobbers * 0.8, layManaged = layManaged, scale = sc })
    elseif anim == "float" then
        local layManaged = hasLayoutParent(obj)
        table.insert(floaters, { obj = obj, basePos = obj.Position, baseRot = obj.Rotation, phase = #floaters * 0.9, layManaged = layManaged })
    elseif anim == "spin" or anim == "rotate" then
        table.insert(spinners, { obj = obj, baseRot = obj.Rotation, speed = 90 })
    elseif anim == "shake" then
        table.insert(shakers, { obj = obj, baseRot = obj.Rotation, phase = #shakers * 0.7 })
    elseif anim == "glow_pulse" then
        local st = obj:FindFirstChild("BorderStroke") or obj:FindFirstChildOfClass("UIStroke")
        if st and st:IsA("UIStroke") then
            table.insert(glowPulsers, { stroke = st, baseTr = st.Transparency, phase = #glowPulsers * 0.8 })
        end
    end
    if anim == "pulse" and not obj:IsA("GuiButton") then
        local ps = obj:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", obj)
        local inward = layManaged or (obj.Size.X.Scale >= 0.88)
        table.insert(pulsers, { obj = obj, scale = ps, phase = #pulsers * 0.65, inward = inward })
    end
    if string.sub(obj.Name, 1, 5) == "card_" or string.sub(obj.Name, 1, 5) == "slot_" then
        local cs = obj:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", obj)
        table.insert(cascadeCards, { obj = obj, scale = cs })
    end

    if obj:IsA("GuiButton") then
        local shine = obj:FindFirstChild("ShineSweep", true)
        if shine and shine:IsA("GuiObject") and (shine.Parent == obj or (shine.Parent and shine.Parent.Parent == obj)) then
            table.insert(shines, { frame = shine, phase = #shines * 0.9 })
        else
            shine = nil
        end
        local isHoverPreset = (anim == "hover")
        local sc = bindHoverPress(obj, shine, isHoverPreset and 1.09 or 1.06, 0.92, isHoverPreset)

        if anim == "pulse" then
            local inward = layManaged or (obj.Size.X.Scale >= 0.88)
            table.insert(pulsers, { obj = obj, scale = sc, phase = #pulsers * 0.65, inward = inward })
        end

        if string.sub(string.lower(action), 1, 4) == "tab:" then
            local rest = string.sub(action, 5)
            local grp, pg = string.match(rest, "^([^:]+):(.+)$")
            local g = grp or (tabGroup ~= "" and tabGroup or "default")
            local p = pg or rest
            tabBtnsByGroup[g] = tabBtnsByGroup[g] or {}
            table.insert(tabBtnsByGroup[g], { page = p, btn = obj })
        end

        if kind == "toggle" then
            local initChk = obj:GetAttribute("Checked")
            if initChk == nil then
                initChk = (string.lower(readTag(obj, "Checked", "_MFChecked")) == "true")
                obj:SetAttribute("Checked", initChk)
            end
            local onCol = parseHexColor(obj:GetAttribute("CheckedColor") or readTag(obj, "CheckedColor", "_MFCheckedColor"), Color3.fromRGB(34, 197, 94))
            local offCol = parseHexColor(obj:GetAttribute("UncheckedColor") or readTag(obj, "UncheckedColor", "_MFUncheckedColor"), Color3.fromRGB(51, 65, 85))
            table.insert(cleanupConns, obj.Activated:Connect(function()
                local chk = not (obj:GetAttribute("Checked") == true)
                obj:SetAttribute("Checked", chk)
                local trk = obj:FindFirstChild("Track") or obj
                local kn = trk:FindFirstChild("Knob")
                if kn and kn:IsA("GuiObject") then
                    TweenService:Create(kn, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {
                        Position = UDim2.fromScale(chk and 0.73 or 0.27, 0.5)
                    }):Play()
                end
                if trk:IsA("GuiObject") then
                    TweenService:Create(trk, TweenInfo.new(0.16), { BackgroundColor3 = chk and onCol or offCol }):Play()
                end
                events.ActionTriggered:Fire(obj.Name, chk)
            end))
        else
            local lname = string.lower(obj.Name)
            local isClose = (string.lower(action) == "close") or lname == "btn_close" or lname == "close" or obj:FindFirstChild("CloseIcon") ~= nil
            if isClose then
                local fn = function() gui:SetAttribute("Open", false); events.ActionTriggered:Fire(obj.Name) end
                table.insert(cleanupConns, obj.Activated:Connect(fn))
            elseif action ~= "" then
                local fn = function()
                    executeAction(action, obj)
                    events.ActionTriggered:Fire(obj.Name, action)
                end
                table.insert(cleanupConns, obj.Activated:Connect(fn))
                if hotkey ~= "" then
                    local okK, kc = pcall(function() return (Enum.KeyCode :: any)[hotkey] end)
                    if okK and kc then table.insert(hotkeyBindings, { key = kc, fn = fn }) end
                end
            elseif string.sub(lname, 1, 4) == "tab_" then
                table.insert(tabButtons, obj)
                table.insert(cleanupConns, obj.Activated:Connect(function()
                    for _, tb in ipairs(tabButtons) do
                        local st = tb:FindFirstChild("BorderStroke") or tb:FindFirstChildOfClass("UIStroke")
                        if st and st:IsA("UIStroke") then
                            local origCol = st:GetAttribute("_OrigColor")
                            if origCol == nil then
                                origCol = st.Color
                                st:SetAttribute("_OrigColor", origCol)
                            end
                            TweenService:Create(st, TweenInfo.new(0.18), {
                                Color = (tb == obj) and Color3.fromRGB(255, 255, 255) or origCol,
                                Thickness = (tb == obj) and 0.052 or 0.04,
                            }):Play()
                        end
                    end
                    local convPage = string.sub(lname, 5)
                    if tabPagesByGroup["default"] then switchTabGroup("default", convPage) end
                    events.TabChanged:Fire(obj.Name)
                end))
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
                local fn = function()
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
                end
                table.insert(cleanupConns, obj.Activated:Connect(fn))
                if hotkey ~= "" then
                    local okK, kc = pcall(function() return (Enum.KeyCode :: any)[hotkey] end)
                    if okK and kc then table.insert(hotkeyBindings, { key = kc, fn = fn }) end
                end
            end
        end
    elseif obj:IsA("TextBox") and string.find(string.lower(obj.Name), "search") then
        table.insert(cleanupConns, obj:GetPropertyChangedSignal("Text"):Connect(function()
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
        end))
    elseif kind == "slider" then
        -- Live Interactive Slider (Mouse + Touch drag + Value attribute sync)
        local trk = obj:FindFirstChild("Track") or obj
        local fl = trk:FindFirstChild("Fill")
        local kn = trk:FindFirstChild("Knob")
        if obj:GetAttribute("Value") == nil then
            local sv = tonumber(readTag(obj, "Value", "_MFValue"))
            if sv then obj:SetAttribute("Value", sv) end
        end
        local function applySliderVisual(r)
            r = math.clamp(r, 0, 1)
            if fl and fl:IsA("GuiObject") then
                fl.AnchorPoint = Vector2.new(0, 0.5)
                fl.Position = UDim2.fromScale(0, 0.5)
                fl.Size = UDim2.fromScale(r, 1)
            end
            if kn and kn:IsA("GuiObject") then
                kn.Position = UDim2.fromScale(r, 0.5)
            end
        end
        local function setSliderFromX(absX)
            if not trk:IsA("GuiObject") then return end
            local w = trk.AbsoluteSize.X
            if w <= 1 then return end
            local r = math.clamp((absX - trk.AbsolutePosition.X) / w, 0, 1)
            obj:SetAttribute("Value", r)
            applySliderVisual(r)
            events.ActionTriggered:Fire(obj.Name, r)
        end
        local dragging = false
        if trk:IsA("GuiObject") then
            trk.Active = true
            table.insert(cleanupConns, trk.InputBegan:Connect(function(inp)
                if inp.UserInputType == Enum.UserInputType.MouseButton1 or inp.UserInputType == Enum.UserInputType.Touch then
                    dragging = true
                    setSliderFromX(inp.Position.X)
                end
            end))
            table.insert(cleanupConns, UserInputService.InputChanged:Connect(function(inp)
                if dragging and (inp.UserInputType == Enum.UserInputType.MouseMovement or inp.UserInputType == Enum.UserInputType.Touch) then
                    setSliderFromX(inp.Position.X)
                end
            end))
            table.insert(cleanupConns, UserInputService.InputEnded:Connect(function(inp)
                if inp.UserInputType == Enum.UserInputType.MouseButton1 or inp.UserInputType == Enum.UserInputType.Touch then
                    dragging = false
                end
            end))
        end
        table.insert(cleanupConns, obj:GetAttributeChangedSignal("Value"):Connect(function()
            applySliderVisual(tonumber(obj:GetAttribute("Value")) or 0)
        end))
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
            table.insert(cleanupConns, vp.ChildAdded:Connect(function() task.defer(frameViewport) end))
            table.insert(cleanupConns, RunService.RenderStepped:Connect(function(dt)
                if obj:GetAttribute("_Hovered") == true then
                    yaw += dt * 1.45
                    frameViewport()
                end
            end))
        end
    elseif kind == "radial" then
        -- Live Radial Gauge API: set attribute Value (0..1) to sweep ring cleanly!
        local initV = tonumber(obj:GetAttribute("Value")) or tonumber(readTag(obj, "Value", "_MFValue")) or 0.75
        applyRadialSweep(obj, initV)
        table.insert(cleanupConns, obj:GetAttributeChangedSignal("Value"):Connect(function()
            applyRadialSweep(obj, tonumber(obj:GetAttribute("Value")) or 0)
        end))
    elseif kind == "bar" then
        -- Live Progress Bar API: set attribute Value (0..1) to tween fill smoothly (keeping AnchorPoint=(0,0.5) Position=(0,0.5))!
        table.insert(cleanupConns, obj:GetAttributeChangedSignal("Value"):Connect(function()
            local v = math.clamp(tonumber(obj:GetAttribute("Value")) or 0, 0, 1)
            local fl = obj:FindFirstChild("Fill")
            if fl and fl:IsA("GuiObject") then
                fl.AnchorPoint = Vector2.new(0, 0.5)
                TweenService:Create(fl, TweenInfo.new(0.24, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {
                    Size = UDim2.fromScale(v, 1),
                    Position = UDim2.fromScale(0, 0.5),
                }):Play()
            end
        end))
    end
    if kind == "cooldown_radial" then
        -- Live Cooldown Radial Micro-Controller (runs independently of GuiButton so TextButton cooldowns wire cleanly!)
        local cdLbl = obj:FindFirstChild("CooldownLabel")
        local cdConn = nil
        local initV = tonumber(obj:GetAttribute("Value")) or tonumber(readTag(obj, "Value", "_MFValue")) or 0
        applyRadialSweep(obj, initV)
        table.insert(cleanupConns, obj:GetAttributeChangedSignal("CooldownDuration"):Connect(function()
            local dur = tonumber(obj:GetAttribute("CooldownDuration")) or 0
            if cdConn then cdConn:Disconnect(); cdConn = nil end
            if dur <= 0.01 then
                obj:SetAttribute("Disabled", false)
                applyRadialSweep(obj, 0)
                if cdLbl and cdLbl:IsA("TextLabel") then cdLbl.Text = "" end
                return
            end
            obj:SetAttribute("Disabled", true)
            local tEnd = os.clock() + dur
            cdConn = RunService.Heartbeat:Connect(function()
                local rem = math.max(0, tEnd - os.clock())
                local frac = rem / dur
                obj:SetAttribute("Value", frac)
                applyRadialSweep(obj, frac)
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
        end))
    end
end
updateTouchVisibility()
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
-- Modal Open / Close with Race-Safe Generation Token + Backdrop Click-to-Close + Escape + Blur + Gamepad Focus Cleanup
local isModal = gui:GetAttribute("IsModal") ~= false
local inlineBd = gui:FindFirstChild("ModalBackdrop")
local isFullBleedModal = inlineBd ~= nil
local bdGui = (isModal and not isFullBleedModal and gui.Parent) and (gui.Parent:FindFirstChild(gui.Name .. "_Backdrop") or gui.Parent:WaitForChild(gui.Name .. "_Backdrop", 2)) or nil
local backdrop = (bdGui and (bdGui:FindFirstChild("ModalBackdrop") or bdGui:WaitForChild("ModalBackdrop", 1))) or inlineBd
local modalFrame = root and root:FindFirstChild("store_modal_frame", true) or nil
local hasHudDock = root and (root:FindFirstChild("hotbar_slot_1", true) ~= nil) or false
local modalScale = modalFrame and (modalFrame:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", modalFrame)) or rootScale
local edgeDockedSiblings = {}
if isFullBleedModal then
    for _, ch in ipairs(gui:GetChildren()) do
        if ch:IsA("GuiObject") and ch ~= root and ch ~= backdrop then
            table.insert(edgeDockedSiblings, ch)
        end
    end
end
local isOpen = false
local modalGen = 0

local function setOpen(openState)
    if not root or isDirectHud then
        isOpen = openState
        return
    end
    modalGen += 1
    local gen = modalGen
    isOpen = openState
    local base = tonumber(root:GetAttribute("BaseScale")) or 1.0
    local blur = Lighting:FindFirstChild("MeshForgeUIBlur")
    local targetPanel = (hasHudDock and modalFrame) or root
    local targetScale = (hasHudDock and modalFrame) and modalScale or (rootScale or targetPanel:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", targetPanel))
    local targetBase = (hasHudDock and modalFrame) and 1.0 or base
    if openState then
        if backdrop and backdrop:IsA("GuiObject") then
            backdrop.Visible = isModal
            if isModal and not isFullBleedModal then
                backdrop.BackgroundTransparency = 1
                TweenService:Create(backdrop, TweenInfo.new(0.20, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { BackgroundTransparency = 0.45 }):Play()
            end
        end
        for _, sib in ipairs(edgeDockedSiblings) do sib.Visible = true end
        for _, tb in ipairs(tabButtons) do if hasHudDock then tb.Visible = true end end
        playOpenTween(targetPanel, targetScale, targetBase, true)
        if isModal and not isFullBleedModal then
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
                    if entry.obj.Parent and modalGen == gen then
                        tweenScale(entry.scale, 1.0, 0.24, Enum.EasingStyle.Back)
                    end
                end)
            end
        end
    else
        pcall(function() GuiService.SelectedObject = nil end)
        if isModal and blur then TweenService:Create(blur, TweenInfo.new(0.18), { Size = 0 }):Play() end
        if backdrop and backdrop:IsA("GuiObject") and backdrop.Visible and not isFullBleedModal then
            TweenService:Create(backdrop, TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.In), { BackgroundTransparency = 1 }):Play()
        end
        local tw = playOpenTween(targetPanel, targetScale, targetBase, false)
        tw.Completed:Connect(function()
            if modalGen == gen and not isOpen then
                if backdrop and backdrop:IsA("GuiObject") then backdrop.Visible = false end
                for _, sib in ipairs(edgeDockedSiblings) do sib.Visible = false end
                targetPanel.Visible = false
                for _, tb in ipairs(tabButtons) do if hasHudDock then tb.Visible = false end end
            end
        end)
    end
end

if backdrop and backdrop:IsA("GuiObject") and isModal and not isFullBleedModal then
    table.insert(cleanupConns, backdrop.InputBegan:Connect(function(inp)
        if isOpen and (inp.UserInputType == Enum.UserInputType.MouseButton1 or inp.UserInputType == Enum.UserInputType.Touch) then
            gui:SetAttribute("Open", false)
        end
    end))
end
"#;

const UI_ANIMATOR_INIT_HIDDEN: &str = r#"
isOpen = false
if backdrop and backdrop:IsA("GuiObject") then backdrop.Visible = false end
if root and not isDirectHud then root.Visible = false end
gui:SetAttribute("Open", false)
table.insert(cleanupConns, gui:GetAttributeChangedSignal("Open"):Connect(function()
    setOpen(gui:GetAttribute("Open") == true)
end))
"#;

const UI_ANIMATOR_INIT_DEFAULT: &str = r#"
isOpen = if root then root.Visible else true
gui:SetAttribute("Open", isOpen)
table.insert(cleanupConns, gui:GetAttributeChangedSignal("Open"):Connect(function()
    setOpen(gui:GetAttribute("Open") == true)
end))
if isOpen and not isDirectHud then
    task.defer(function() setOpen(true) end)
elseif backdrop and backdrop:IsA("GuiObject") then
    backdrop.Visible = false
end
"#;

const UI_ANIMATOR_CORE_TAIL: &str = r#"
-- Hotkeys + Escape/ButtonB-to-close + optional modal toggle keybind (opt-in via gui:SetAttribute("ToggleKey", "M"))
table.insert(cleanupConns, UserInputService.InputBegan:Connect(function(input, gp)
    if isModal and isOpen and (input.KeyCode == Enum.KeyCode.Escape or input.KeyCode == Enum.KeyCode.ButtonB) then
        gui:SetAttribute("Open", false)
        return
    end
    if gp then return end
    for _, hk in ipairs(hotkeyBindings) do
        if input.KeyCode == hk.key then hk.fn() end
    end
    local tk = gui:GetAttribute("ToggleKey")
    if isModal and type(tk) == "string" and tk ~= "" then
        local okKey, kc = pcall(function() return (Enum.KeyCode :: any)[tk] end)
        if okKey and kc and input.KeyCode == kc then
            gui:SetAttribute("Open", not isOpen)
        end
    end
end))

-- 60 FPS Ambient Juice Loop (supports bob, float, pulse, rainbow, shine, spin, shake, glow_pulse; cleans up on Destroy)
local t = 0
local nextShine = 2.2
table.insert(cleanupConns, RunService.RenderStepped:Connect(function(dt)
    if not gui.Parent then return end
    if not isDirectHud and root and not root.Visible then return end
    t += dt
    for _, grad in ipairs(rainbows) do
        local u = (t * 0.42) % 1
        grad.Offset = Vector2.new((u * 2) - 1, 0)
    end
    for _, b in ipairs(bobbers) do
        if b.obj.Parent then
            if b.layManaged then
                b.obj.Rotation = b.baseRot + math.sin(t * 2.4 + b.phase) * 2.2
                if b.scale and not b.obj:GetAttribute("_Hovered") then
                    b.scale.Scale = 1.0 + math.sin(t * 2.8 + b.phase) * 0.025
                end
            else
                local dy = math.sin(t * 2.8 + b.phase) * 0.010
                b.obj.Position = UDim2.fromScale(b.basePos.X.Scale, b.basePos.Y.Scale + dy)
                b.obj.Rotation = b.baseRot + math.sin(t * 2.0 + b.phase) * 2.2
            end
        end
    end
    for _, f in ipairs(floaters) do
        if f.obj.Parent then
            if f.layManaged then
                f.obj.Rotation = f.baseRot + math.sin(t * 1.8 + f.phase) * 2.6
            else
                local dx = math.cos(t * 1.5 + f.phase) * 0.006
                local dy = math.sin(t * 2.2 + f.phase) * 0.009
                f.obj.Position = UDim2.fromScale(f.basePos.X.Scale + dx, f.basePos.Y.Scale + dy)
            end
        end
    end
    for _, p in ipairs(pulsers) do
        if p.obj.Parent and not p.obj:GetAttribute("_Hovered") then
            if p.inward then
                p.scale.Scale = 0.988 + math.sin(t * 2.4 + p.phase) * 0.012
            else
                p.scale.Scale = 1.0 + math.max(0, math.sin(t * 2.4 + p.phase)) * 0.032
            end
        end
    end
    for _, sp in ipairs(spinners) do
        if sp.obj.Parent then
            sp.obj.Rotation = (sp.baseRot + t * sp.speed) % 360
        end
    end
    for _, sh in ipairs(shakers) do
        if sh.obj.Parent then
            local cyc = (t + sh.phase) % 2.8
            if cyc < 0.36 then
                sh.obj.Rotation = sh.baseRot + math.sin(cyc * 44) * 5.0 * (1 - cyc / 0.36)
            else
                sh.obj.Rotation = sh.baseRot
            end
        end
    end
    for _, gp in ipairs(glowPulsers) do
        if gp.stroke.Parent then
            gp.stroke.Transparency = math.clamp(gp.baseTr + (0.5 + 0.5 * math.sin(t * 3.0 + gp.phase)) * 0.45, 0, 0.92)
        end
    end
    if #shines > 0 and t >= nextShine then
        nextShine = t + 3.0
        for i, sh in ipairs(shines) do
            task.delay(i * 0.12, function()
                if sh.frame.Parent and (isDirectHud or (root and root.Visible)) then
                    sh.frame.Position = UDim2.fromScale(-0.5, 0.5)
                    TweenService:Create(sh.frame, TweenInfo.new(0.55, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), { Position = UDim2.fromScale(1.5, 0.5) }):Play()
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
    meshforge_game_export::build_unified_roblox_plugin_luau()
}
