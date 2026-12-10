-- =====================================================================
-- MeshForge -> Roblox Responsive UI Transformer (Nested Component Tree)
-- UI: Anime Emerald Inventory (1024x600) | Nodes: 62 (Nested: 56, MaxDepth: 4, Scrolls: 1)
-- Paste in Roblox Studio Command Bar & press Enter -> Press Play (F5) + G!
-- =====================================================================
local StarterGui = game:GetService("StarterGui")
local ChangeHistoryService = game:GetService("ChangeHistoryService")
pcall(function() ChangeHistoryService:SetWaypoint("Before MeshForge UI Transform") end)

local GUI_NAME = "Anime Emerald Inventory"
local existing = StarterGui:FindFirstChild(GUI_NAME)
if existing then existing:Destroy() end

local gui = Instance.new("ScreenGui")
gui.Name = GUI_NAME
gui.ResetOnSpawn = false
gui.IgnoreGuiInset = true
gui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
gui:SetAttribute("IsModal", true)
gui.Parent = StarterGui

local root = Instance.new("CanvasGroup")
root.Name = "RootCanvas"
root.AnchorPoint = Vector2.new(0.5, 0.5)
root.Position = UDim2.fromScale(0.5, 0.5)
root.Size = UDim2.fromScale(0.80, 0.85)
root.BackgroundColor3 = Color3.fromRGB(7, 31, 7)
root.BackgroundTransparency = 1
root.BorderSizePixel = 0
root.Parent = gui

Instance.new("UIAspectRatioConstraint", root).AspectRatio = 1.7067
local sizeLim = Instance.new("UISizeConstraint", root)
sizeLim.MinSize = Vector2.new(340, 220)
sizeLim.MaxSize = Vector2.new(1260, 840)
Instance.new("UICorner", root).CornerRadius = UDim.new(0, 10)

local function addCorner(parent, px)
    if px and px > 0 then
        if px >= 99 then
            Instance.new("UICorner", parent).CornerRadius = UDim.new(0.5, 0)
        else
            Instance.new("UICorner", parent).CornerRadius = UDim.new(0, px)
        end
    end
end
local function addStroke(parent, col, thick, mode)
    local s = Instance.new("UIStroke", parent)
    s.Color = col; s.Thickness = thick or 3; s.LineJoinMode = Enum.LineJoinMode.Round
    if mode then s.ApplyStrokeMode = mode end
end
local function addPad(parent, px, py)
    local p = Instance.new("UIPadding", parent)
    p.PaddingLeft = UDim.new(0, px); p.PaddingRight = UDim.new(0, px)
    p.PaddingTop = UDim.new(0, py); p.PaddingBottom = UDim.new(0, py)
end
local function addStudOverlay(parent)
    local ov = Instance.new("ImageLabel", parent)
    ov.Name = "StudTexture"; ov.Size = UDim2.fromScale(1, 1); ov.BackgroundTransparency = 1
    ov.Image = "rbxassetid://6372755229"; ov.ImageTransparency = 0.85
    ov.ScaleType = Enum.ScaleType.Tile; ov.TileSize = UDim2.fromOffset(22, 22); ov.ZIndex = parent.ZIndex
end
local function addGloss(parent)
    local gl = Instance.new("Frame", parent)
    gl.Name = "TopGloss"; gl.Size = UDim2.fromScale(1, 0.28); gl.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    gl.BackgroundTransparency = 0.82; gl.BorderSizePixel = 0; gl.ZIndex = parent.ZIndex + 1; addCorner(gl, 5)
end
local function addShine(parent)
    local sh = Instance.new("Frame", parent)
    sh.Name = "ShineSweep"; sh.Position = UDim2.fromScale(-0.6, 0); sh.Size = UDim2.fromScale(0.32, 1.4)
    sh.AnchorPoint = Vector2.new(0, 0.15); sh.Rotation = 18; sh.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    sh.BackgroundTransparency = 0.65; sh.BorderSizePixel = 0; sh.ZIndex = parent.ZIndex + 1
    local g = Instance.new("UIGradient", sh)
    g.Transparency = NumberSequence.new({ NumberSequenceKeypoint.new(0, 1), NumberSequenceKeypoint.new(0.5, 0.35), NumberSequenceKeypoint.new(1, 1) })
end
local function addGrad(parent, topCol, botCol, isRainbow)
    local g = Instance.new("UIGradient", parent)
    if isRainbow then
        g.Rotation = 12
        g.Color = ColorSequence.new({
            ColorSequenceKeypoint.new(0.00, Color3.fromRGB(255, 42, 128)),
            ColorSequenceKeypoint.new(0.20, Color3.fromRGB(124, 58, 237)),
            ColorSequenceKeypoint.new(0.40, Color3.fromRGB(37, 99, 235)),
            ColorSequenceKeypoint.new(0.60, Color3.fromRGB(0, 236, 255)),
            ColorSequenceKeypoint.new(0.80, Color3.fromRGB(52, 245, 76)),
            ColorSequenceKeypoint.new(1.00, Color3.fromRGB(255, 224, 36)),
        })
    else
        g.Rotation = 90; g.Color = ColorSequence.new(topCol, botCol)
    end
end
local function makeEl(cls, name, parent, x, y, w, h, z)
    local el = Instance.new(cls)
    el.Name = name; el.Position = UDim2.fromScale(x, y); el.Size = UDim2.fromScale(w, h)
    el.BorderSizePixel = 0; el.ZIndex = z; el.Parent = parent
    return el
end

do
  local n_0 = makeEl("Frame", "back_neon_edge", root, 0.07031, 0.90000, 0.44922, 0.04667, 1)
  n_0.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
  addCorner(n_0, 4)
  addStroke(n_0, Color3.fromRGB(6, 22, 6), 2, Enum.ApplyStrokeMode.Border)
  addGrad(n_0, Color3.fromRGB(62, 240, 30), Color3.fromRGB(30, 184, 16), false)
end
do
  local n_1 = makeEl("Frame", "back_dark_slab", root, 0.06641, 0.89000, 0.46875, 0.04333, 2)
  n_1.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
  addCorner(n_1, 4)
  addStroke(n_1, Color3.fromRGB(7, 12, 7), 2, Enum.ApplyStrokeMode.Border)
  addGrad(n_1, Color3.fromRGB(7, 12, 7), Color3.fromRGB(3, 6, 3), false)
end
do
  local n_2 = makeEl("Frame", "main_window", root, 0.05469, 0.11333, 0.88086, 0.79333, 3)
  n_2.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
  addCorner(n_2, 8)
  addStroke(n_2, Color3.fromRGB(70, 245, 36), 4, Enum.ApplyStrokeMode.Border)
  addGrad(n_2, Color3.fromRGB(20, 84, 16), Color3.fromRGB(7, 32, 7), false)
  n_2:SetAttribute("Pattern", "halftone")
  do
    local n_6 = makeEl("TextLabel", "ico_money", n_2, 0.47228, 0.02941, 0.03326, 0.06723, 7)
    n_6.BackgroundTransparency = 1
    n_6.Text = "$"
    n_6.Font = Enum.Font.FredokaOne
    n_6.TextColor3 = Color3.fromRGB(255, 255, 255)
    n_6.TextScaled = true
    n_6.TextXAlignment = Enum.TextXAlignment.Left
    addStroke(n_6, Color3.fromRGB(6, 22, 6), 2.2)
  end
  do
    local n_7 = makeEl("TextLabel", "ico_lock", n_2, 0.51220, 0.02941, 0.03769, 0.06723, 8)
    n_7.BackgroundTransparency = 1
    n_7.Text = "🔒"
    n_7.Font = Enum.Font.FredokaOne
    n_7.TextColor3 = Color3.fromRGB(255, 255, 255)
    n_7.TextScaled = true
    n_7.TextXAlignment = Enum.TextXAlignment.Left
    addStroke(n_7, Color3.fromRGB(6, 22, 6), 2.2)
  end
  do
    local n_8 = makeEl("TextBox", "search_box", n_2, 0.56541, 0.02101, 0.31042, 0.08403, 9)
    n_8.BackgroundColor3 = Color3.fromRGB(8, 34, 8)
    n_8.PlaceholderText = "Search......"
    n_8.Text = ""
    n_8.Font = Enum.Font.FredokaOne
    n_8.TextColor3 = Color3.fromRGB(238, 255, 238)
    n_8.PlaceholderColor3 = Color3.fromRGB(116, 156, 116)
    n_8.TextScaled = true
    n_8.TextXAlignment = Enum.TextXAlignment.Left
    n_8.ClearTextOnFocus = false
    addCorner(n_8, 4)
    addStroke(n_8, Color3.fromRGB(40, 136, 30), 2, Enum.ApplyStrokeMode.Border)
    addPad(n_8, 10, 4)
  end
  do
    local n_10 = makeEl("Frame", "inspect_box", n_2, 0.01996, 0.13866, 0.29490, 0.72689, 11)
    n_10.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    addCorner(n_10, 8)
    addStroke(n_10, Color3.fromRGB(36, 134, 26), 3, Enum.ApplyStrokeMode.Border)
    addGrad(n_10, Color3.fromRGB(8, 36, 8), Color3.fromRGB(4, 18, 4), false)
    do
      local n_11 = makeEl("ImageLabel", "inspect_3d", n_10, 0.11278, 0.01734, 0.77444, 0.43931, 12)
      n_11.BackgroundTransparency = 1; n_11.ScaleType = Enum.ScaleType.Fit
      Instance.new("UIAspectRatioConstraint", n_11).AspectRatio = 1
      n_11:SetAttribute("MeshForgePreset", "armory_263"); n_11:SetAttribute("MeshForgeIconFile", "icons/layer_12_inspect_3d.png")
      n_11.Image = ""
      local dot = makeEl("Frame", "IconPlaceholder", n_11, 0.14, 0.14, 0.72, 0.72, 12)
      dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      n_11:SetAttribute("Anim", "bob")
    end
    do
      local n_12 = makeEl("TextLabel", "stat_l_0", n_10, 0.06767, 0.46821, 0.48872, 0.05780, 13)
      n_12.BackgroundTransparency = 1
      n_12.Text = "Attack"
      n_12.Font = Enum.Font.FredokaOne
      n_12.TextColor3 = Color3.fromRGB(242, 255, 242)
      n_12.TextScaled = true
      n_12.TextXAlignment = Enum.TextXAlignment.Left
      addStroke(n_12, Color3.fromRGB(6, 22, 6), 2.2)
    end
    do
      local n_13 = makeEl("TextLabel", "stat_v_0", n_10, 0.63158, 0.46821, 0.32331, 0.05780, 14)
      n_13.BackgroundTransparency = 1
      n_13.Text = "9,420"
      n_13.Font = Enum.Font.FredokaOne
      n_13.TextColor3 = Color3.fromRGB(216, 255, 102)
      n_13.TextScaled = true
      n_13.TextXAlignment = Enum.TextXAlignment.Left
      addStroke(n_13, Color3.fromRGB(6, 22, 6), 2.2)
    end
    do
      local n_14 = makeEl("TextLabel", "stat_l_1", n_10, 0.06767, 0.53757, 0.48872, 0.05780, 15)
      n_14.BackgroundTransparency = 1
      n_14.Text = "Power"
      n_14.Font = Enum.Font.FredokaOne
      n_14.TextColor3 = Color3.fromRGB(242, 255, 242)
      n_14.TextScaled = true
      n_14.TextXAlignment = Enum.TextXAlignment.Left
      addStroke(n_14, Color3.fromRGB(6, 22, 6), 2.2)
    end
    do
      local n_15 = makeEl("TextLabel", "stat_v_1", n_10, 0.63158, 0.53757, 0.32331, 0.05780, 16)
      n_15.BackgroundTransparency = 1
      n_15.Text = "S+"
      n_15.Font = Enum.Font.FredokaOne
      n_15.TextColor3 = Color3.fromRGB(216, 255, 102)
      n_15.TextScaled = true
      n_15.TextXAlignment = Enum.TextXAlignment.Left
      addStroke(n_15, Color3.fromRGB(6, 22, 6), 2.2)
    end
    do
      local n_16 = makeEl("TextLabel", "stat_l_2", n_10, 0.06767, 0.60694, 0.48872, 0.05780, 17)
      n_16.BackgroundTransparency = 1
      n_16.Text = "Speed"
      n_16.Font = Enum.Font.FredokaOne
      n_16.TextColor3 = Color3.fromRGB(242, 255, 242)
      n_16.TextScaled = true
      n_16.TextXAlignment = Enum.TextXAlignment.Left
      addStroke(n_16, Color3.fromRGB(6, 22, 6), 2.2)
    end
    do
      local n_17 = makeEl("TextLabel", "stat_v_2", n_10, 0.63158, 0.60694, 0.32331, 0.05780, 18)
      n_17.BackgroundTransparency = 1
      n_17.Text = "185"
      n_17.Font = Enum.Font.FredokaOne
      n_17.TextColor3 = Color3.fromRGB(216, 255, 102)
      n_17.TextScaled = true
      n_17.TextXAlignment = Enum.TextXAlignment.Left
      addStroke(n_17, Color3.fromRGB(6, 22, 6), 2.2)
    end
    do
      local n_18 = makeEl("TextLabel", "stat_l_3", n_10, 0.06767, 0.67630, 0.48872, 0.05780, 19)
      n_18.BackgroundTransparency = 1
      n_18.Text = "Crit"
      n_18.Font = Enum.Font.FredokaOne
      n_18.TextColor3 = Color3.fromRGB(242, 255, 242)
      n_18.TextScaled = true
      n_18.TextXAlignment = Enum.TextXAlignment.Left
      addStroke(n_18, Color3.fromRGB(6, 22, 6), 2.2)
    end
    do
      local n_19 = makeEl("TextLabel", "stat_v_3", n_10, 0.63158, 0.67630, 0.32331, 0.05780, 20)
      n_19.BackgroundTransparency = 1
      n_19.Text = "42%"
      n_19.Font = Enum.Font.FredokaOne
      n_19.TextColor3 = Color3.fromRGB(216, 255, 102)
      n_19.TextScaled = true
      n_19.TextXAlignment = Enum.TextXAlignment.Left
      addStroke(n_19, Color3.fromRGB(6, 22, 6), 2.2)
    end
    do
      local n_20 = makeEl("TextLabel", "stat_l_4", n_10, 0.06767, 0.74566, 0.48872, 0.05780, 21)
      n_20.BackgroundTransparency = 1
      n_20.Text = "Luck"
      n_20.Font = Enum.Font.FredokaOne
      n_20.TextColor3 = Color3.fromRGB(242, 255, 242)
      n_20.TextScaled = true
      n_20.TextXAlignment = Enum.TextXAlignment.Left
      addStroke(n_20, Color3.fromRGB(6, 22, 6), 2.2)
    end
    do
      local n_21 = makeEl("TextLabel", "stat_v_4", n_10, 0.63158, 0.74566, 0.32331, 0.05780, 22)
      n_21.BackgroundTransparency = 1
      n_21.Text = "2.5x"
      n_21.Font = Enum.Font.FredokaOne
      n_21.TextColor3 = Color3.fromRGB(216, 255, 102)
      n_21.TextScaled = true
      n_21.TextXAlignment = Enum.TextXAlignment.Left
      addStroke(n_21, Color3.fromRGB(6, 22, 6), 2.2)
    end
    do
      local n_22 = makeEl("TextButton", "btn_display", n_10, 0.18797, 0.83815, 0.62406, 0.12717, 23)
      n_22.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      n_22.AutoButtonColor = false
      n_22.ClipsDescendants = true
      n_22.Text = ""
      addCorner(n_22, 4)
      addStroke(n_22, Color3.fromRGB(14, 56, 6), 3, Enum.ApplyStrokeMode.Border)
      addGrad(n_22, Color3.fromRGB(238, 255, 40), Color3.fromRGB(98, 226, 16), false)
      addGloss(n_22)
      addShine(n_22)
      local blbl = makeEl("TextLabel", "Label", n_22, 0.06, 0.12, 0.88, 0.76, 25)
      blbl.BackgroundTransparency = 1; blbl.Text = "Display"; blbl.Font = Enum.Font.FredokaOne
      blbl.TextColor3 = Color3.fromRGB(16, 22, 32); blbl.TextScaled = true
      addStroke(blbl, Color3.fromRGB(16,8,4), 1.8)
      n_22:SetAttribute("Anim", "pulse")
    end
  end
  do
    local n_23 = makeEl("Frame", "inv_counter", n_2, 0.01996, 0.88655, 0.29490, 0.08403, 24)
    n_23.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    addCorner(n_23, 8)
    addStroke(n_23, Color3.fromRGB(34, 120, 24), 2, Enum.ApplyStrokeMode.Border)
    addGrad(n_23, Color3.fromRGB(8, 34, 8), Color3.fromRGB(4, 17, 4), false)
    local lbl = makeEl("TextLabel", "Label", n_23, 0.05, 0.14, 0.90, 0.72, 25)
    lbl.BackgroundTransparency = 1; lbl.Text = "Inventory: 15/75"; lbl.Font = Enum.Font.FredokaOne
    lbl.TextColor3 = Color3.fromRGB(255, 255, 255); lbl.TextScaled = true; lbl.TextXAlignment = Enum.TextXAlignment.Left
    addStroke(lbl, Color3.fromRGB(16,8,4), 2)
  end
  do
    local n_24 = makeEl("ScrollingFrame", "grid_tray", n_2, 0.33259, 0.13866, 0.64745, 0.72689, 25)
    n_24.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    addCorner(n_24, 8)
    addStroke(n_24, Color3.fromRGB(28, 110, 20), 3, Enum.ApplyStrokeMode.Border)
    addGrad(n_24, Color3.fromRGB(4, 19, 4), Color3.fromRGB(2, 9, 2), false)
    n_24.CanvasSize = UDim2.fromScale(0, 0)
    n_24.AutomaticCanvasSize = Enum.AutomaticSize.Y
    n_24.ScrollBarThickness = 6
    n_24.ScrollBarImageColor3 = Color3.fromRGB(28, 110, 20)
    n_24.ClipsDescendants = true
    do
      local n_25 = makeEl("Frame", "slot_01", n_24, 0.02397, 0.02890, 0.17466, 0.25434, 26)
      n_25.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_25, 4)
      addStroke(n_25, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_25, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
      n_25:SetAttribute("Pattern", "stripes")
      do
        local n_26 = makeEl("ImageLabel", "slot_ic_01", n_25, 0.09804, 0.05682, 0.80392, 0.88636, 27)
        n_26.BackgroundTransparency = 1; n_26.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", n_26).AspectRatio = 1
        n_26:SetAttribute("MeshForgePreset", "armory_263"); n_26:SetAttribute("MeshForgeIconFile", "icons/layer_27_slot_ic_01.png")
        n_26.Image = ""
        local dot = makeEl("Frame", "IconPlaceholder", n_26, 0.14, 0.14, 0.72, 0.72, 27)
        dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      end
    end
    do
      local n_27 = makeEl("Frame", "slot_02", n_24, 0.21575, 0.02890, 0.17466, 0.25434, 28)
      n_27.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_27, 4)
      addStroke(n_27, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_27, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
      n_27:SetAttribute("Pattern", "stripes")
      do
        local n_28 = makeEl("ImageLabel", "slot_ic_02", n_27, 0.09804, 0.05682, 0.80392, 0.88636, 29)
        n_28.BackgroundTransparency = 1; n_28.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", n_28).AspectRatio = 1
        n_28:SetAttribute("MeshForgePreset", "armory_56"); n_28:SetAttribute("MeshForgeIconFile", "icons/layer_29_slot_ic_02.png")
        n_28.Image = ""
        local dot = makeEl("Frame", "IconPlaceholder", n_28, 0.14, 0.14, 0.72, 0.72, 29)
        dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      end
    end
    do
      local n_29 = makeEl("Frame", "slot_03", n_24, 0.40753, 0.02890, 0.17466, 0.25434, 30)
      n_29.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_29, 4)
      addStroke(n_29, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_29, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
      n_29:SetAttribute("Pattern", "stripes")
      do
        local n_30 = makeEl("ImageLabel", "slot_ic_03", n_29, 0.09804, 0.05682, 0.80392, 0.88636, 31)
        n_30.BackgroundTransparency = 1; n_30.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", n_30).AspectRatio = 1
        n_30:SetAttribute("MeshForgePreset", "armory_78"); n_30:SetAttribute("MeshForgeIconFile", "icons/layer_31_slot_ic_03.png")
        n_30.Image = ""
        local dot = makeEl("Frame", "IconPlaceholder", n_30, 0.14, 0.14, 0.72, 0.72, 31)
        dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      end
    end
    do
      local n_31 = makeEl("Frame", "slot_04", n_24, 0.59932, 0.02890, 0.17466, 0.25434, 32)
      n_31.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_31, 4)
      addStroke(n_31, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_31, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
      n_31:SetAttribute("Pattern", "stripes")
      do
        local n_32 = makeEl("ImageLabel", "slot_ic_04", n_31, 0.09804, 0.05682, 0.80392, 0.88636, 33)
        n_32.BackgroundTransparency = 1; n_32.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", n_32).AspectRatio = 1
        n_32:SetAttribute("MeshForgePreset", "armory_35"); n_32:SetAttribute("MeshForgeIconFile", "icons/layer_33_slot_ic_04.png")
        n_32.Image = ""
        local dot = makeEl("Frame", "IconPlaceholder", n_32, 0.14, 0.14, 0.72, 0.72, 33)
        dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      end
    end
    do
      local n_33 = makeEl("Frame", "slot_05", n_24, 0.79110, 0.02890, 0.17466, 0.25434, 34)
      n_33.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_33, 4)
      addStroke(n_33, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_33, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
      n_33:SetAttribute("Pattern", "stripes")
      do
        local n_34 = makeEl("ImageLabel", "slot_ic_05", n_33, 0.09804, 0.05682, 0.80392, 0.88636, 35)
        n_34.BackgroundTransparency = 1; n_34.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", n_34).AspectRatio = 1
        n_34:SetAttribute("MeshForgePreset", "armory_43"); n_34:SetAttribute("MeshForgeIconFile", "icons/layer_35_slot_ic_05.png")
        n_34.Image = ""
        local dot = makeEl("Frame", "IconPlaceholder", n_34, 0.14, 0.14, 0.72, 0.72, 35)
        dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      end
    end
    do
      local n_35 = makeEl("Frame", "slot_06", n_24, 0.02397, 0.31214, 0.17466, 0.25434, 36)
      n_35.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_35, 4)
      addStroke(n_35, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_35, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
      n_35:SetAttribute("Pattern", "stripes")
      do
        local n_36 = makeEl("ImageLabel", "slot_ic_06", n_35, 0.09804, 0.05682, 0.80392, 0.88636, 37)
        n_36.BackgroundTransparency = 1; n_36.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", n_36).AspectRatio = 1
        n_36:SetAttribute("MeshForgePreset", "armory_33"); n_36:SetAttribute("MeshForgeIconFile", "icons/layer_37_slot_ic_06.png")
        n_36.Image = ""
        local dot = makeEl("Frame", "IconPlaceholder", n_36, 0.14, 0.14, 0.72, 0.72, 37)
        dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      end
    end
    do
      local n_37 = makeEl("Frame", "slot_07", n_24, 0.21575, 0.31214, 0.17466, 0.25434, 38)
      n_37.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_37, 4)
      addStroke(n_37, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_37, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
      n_37:SetAttribute("Pattern", "stripes")
      do
        local n_38 = makeEl("ImageLabel", "slot_ic_07", n_37, 0.09804, 0.05682, 0.80392, 0.88636, 39)
        n_38.BackgroundTransparency = 1; n_38.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", n_38).AspectRatio = 1
        n_38:SetAttribute("MeshForgePreset", "armory_41"); n_38:SetAttribute("MeshForgeIconFile", "icons/layer_39_slot_ic_07.png")
        n_38.Image = ""
        local dot = makeEl("Frame", "IconPlaceholder", n_38, 0.14, 0.14, 0.72, 0.72, 39)
        dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      end
    end
    do
      local n_39 = makeEl("Frame", "slot_08", n_24, 0.40753, 0.31214, 0.17466, 0.25434, 40)
      n_39.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_39, 4)
      addStroke(n_39, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_39, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
      n_39:SetAttribute("Pattern", "stripes")
      do
        local n_40 = makeEl("ImageLabel", "slot_ic_08", n_39, 0.09804, 0.05682, 0.80392, 0.88636, 41)
        n_40.BackgroundTransparency = 1; n_40.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", n_40).AspectRatio = 1
        n_40:SetAttribute("MeshForgePreset", "armory_75"); n_40:SetAttribute("MeshForgeIconFile", "icons/layer_41_slot_ic_08.png")
        n_40.Image = ""
        local dot = makeEl("Frame", "IconPlaceholder", n_40, 0.14, 0.14, 0.72, 0.72, 41)
        dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      end
    end
    do
      local n_41 = makeEl("Frame", "slot_09", n_24, 0.59932, 0.31214, 0.17466, 0.25434, 42)
      n_41.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_41, 4)
      addStroke(n_41, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_41, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
      n_41:SetAttribute("Pattern", "stripes")
      do
        local n_42 = makeEl("ImageLabel", "slot_ic_09", n_41, 0.09804, 0.05682, 0.80392, 0.88636, 43)
        n_42.BackgroundTransparency = 1; n_42.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", n_42).AspectRatio = 1
        n_42:SetAttribute("MeshForgePreset", "armory_345"); n_42:SetAttribute("MeshForgeIconFile", "icons/layer_43_slot_ic_09.png")
        n_42.Image = ""
        local dot = makeEl("Frame", "IconPlaceholder", n_42, 0.14, 0.14, 0.72, 0.72, 43)
        dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      end
    end
    do
      local n_43 = makeEl("Frame", "slot_10", n_24, 0.79110, 0.31214, 0.17466, 0.25434, 44)
      n_43.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_43, 4)
      addStroke(n_43, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_43, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
      n_43:SetAttribute("Pattern", "stripes")
      do
        local n_44 = makeEl("ImageLabel", "slot_ic_10", n_43, 0.09804, 0.05682, 0.80392, 0.88636, 45)
        n_44.BackgroundTransparency = 1; n_44.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", n_44).AspectRatio = 1
        n_44:SetAttribute("MeshForgePreset", "armory_342"); n_44:SetAttribute("MeshForgeIconFile", "icons/layer_45_slot_ic_10.png")
        n_44.Image = ""
        local dot = makeEl("Frame", "IconPlaceholder", n_44, 0.14, 0.14, 0.72, 0.72, 45)
        dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      end
    end
    do
      local n_45 = makeEl("Frame", "slot_11", n_24, 0.02397, 0.59538, 0.17466, 0.25434, 46)
      n_45.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_45, 4)
      addStroke(n_45, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_45, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
      n_45:SetAttribute("Pattern", "stripes")
      do
        local n_46 = makeEl("ImageLabel", "slot_ic_11", n_45, 0.09804, 0.05682, 0.80392, 0.88636, 47)
        n_46.BackgroundTransparency = 1; n_46.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", n_46).AspectRatio = 1
        n_46:SetAttribute("MeshForgePreset", "armory_212"); n_46:SetAttribute("MeshForgeIconFile", "icons/layer_47_slot_ic_11.png")
        n_46.Image = ""
        local dot = makeEl("Frame", "IconPlaceholder", n_46, 0.14, 0.14, 0.72, 0.72, 47)
        dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      end
    end
    do
      local n_47 = makeEl("Frame", "slot_12", n_24, 0.21575, 0.59538, 0.17466, 0.25434, 48)
      n_47.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_47, 4)
      addStroke(n_47, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_47, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
      n_47:SetAttribute("Pattern", "stripes")
      do
        local n_48 = makeEl("ImageLabel", "slot_ic_12", n_47, 0.09804, 0.05682, 0.80392, 0.88636, 49)
        n_48.BackgroundTransparency = 1; n_48.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", n_48).AspectRatio = 1
        n_48:SetAttribute("MeshForgePreset", "armory_218"); n_48:SetAttribute("MeshForgeIconFile", "icons/layer_49_slot_ic_12.png")
        n_48.Image = ""
        local dot = makeEl("Frame", "IconPlaceholder", n_48, 0.14, 0.14, 0.72, 0.72, 49)
        dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      end
    end
    do
      local n_49 = makeEl("Frame", "slot_13", n_24, 0.40753, 0.59538, 0.17466, 0.25434, 50)
      n_49.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_49, 4)
      addStroke(n_49, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_49, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
      n_49:SetAttribute("Pattern", "stripes")
      do
        local n_50 = makeEl("ImageLabel", "slot_ic_13", n_49, 0.09804, 0.05682, 0.80392, 0.88636, 51)
        n_50.BackgroundTransparency = 1; n_50.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", n_50).AspectRatio = 1
        n_50:SetAttribute("MeshForgePreset", "armory_134"); n_50:SetAttribute("MeshForgeIconFile", "icons/layer_51_slot_ic_13.png")
        n_50.Image = ""
        local dot = makeEl("Frame", "IconPlaceholder", n_50, 0.14, 0.14, 0.72, 0.72, 51)
        dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      end
    end
    do
      local n_51 = makeEl("Frame", "slot_14", n_24, 0.59932, 0.59538, 0.17466, 0.25434, 52)
      n_51.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_51, 4)
      addStroke(n_51, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_51, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
      n_51:SetAttribute("Pattern", "stripes")
      do
        local n_52 = makeEl("ImageLabel", "slot_ic_14", n_51, 0.09804, 0.05682, 0.80392, 0.88636, 53)
        n_52.BackgroundTransparency = 1; n_52.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", n_52).AspectRatio = 1
        n_52:SetAttribute("MeshForgePreset", "armory_390"); n_52:SetAttribute("MeshForgeIconFile", "icons/layer_53_slot_ic_14.png")
        n_52.Image = ""
        local dot = makeEl("Frame", "IconPlaceholder", n_52, 0.14, 0.14, 0.72, 0.72, 53)
        dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      end
    end
    do
      local n_53 = makeEl("Frame", "slot_15", n_24, 0.79110, 0.59538, 0.17466, 0.25434, 54)
      n_53.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_53, 4)
      addStroke(n_53, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_53, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
      n_53:SetAttribute("Pattern", "stripes")
      do
        local n_54 = makeEl("ImageLabel", "slot_ic_15", n_53, 0.09804, 0.05682, 0.80392, 0.88636, 55)
        n_54.BackgroundTransparency = 1; n_54.ScaleType = Enum.ScaleType.Fit
        Instance.new("UIAspectRatioConstraint", n_54).AspectRatio = 1
        n_54:SetAttribute("MeshForgePreset", "pixel_cannon"); n_54:SetAttribute("MeshForgeIconFile", "icons/layer_55_slot_ic_15.png")
        n_54.Image = ""
        local dot = makeEl("Frame", "IconPlaceholder", n_54, 0.14, 0.14, 0.72, 0.72, 55)
        dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      end
    end
    do
      local n_55 = makeEl("Frame", "slot_peek_1", n_24, 0.02397, 0.87861, 0.17466, 0.09827, 56)
      n_55.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_55, 3)
      addStroke(n_55, Color3.fromRGB(56, 152, 32), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_55, Color3.fromRGB(134, 168, 40), Color3.fromRGB(24, 88, 16), false)
      n_55:SetAttribute("Pattern", "stripes")
    end
    do
      local n_56 = makeEl("Frame", "slot_peek_2", n_24, 0.21575, 0.87861, 0.17466, 0.09827, 57)
      n_56.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_56, 3)
      addStroke(n_56, Color3.fromRGB(56, 152, 32), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_56, Color3.fromRGB(134, 168, 40), Color3.fromRGB(24, 88, 16), false)
      n_56:SetAttribute("Pattern", "stripes")
    end
    do
      local n_57 = makeEl("Frame", "slot_peek_3", n_24, 0.40753, 0.87861, 0.17466, 0.09827, 58)
      n_57.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_57, 3)
      addStroke(n_57, Color3.fromRGB(56, 152, 32), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_57, Color3.fromRGB(134, 168, 40), Color3.fromRGB(24, 88, 16), false)
      n_57:SetAttribute("Pattern", "stripes")
    end
    do
      local n_58 = makeEl("Frame", "slot_peek_4", n_24, 0.59932, 0.87861, 0.17466, 0.09827, 59)
      n_58.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_58, 3)
      addStroke(n_58, Color3.fromRGB(56, 152, 32), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_58, Color3.fromRGB(134, 168, 40), Color3.fromRGB(24, 88, 16), false)
      n_58:SetAttribute("Pattern", "stripes")
    end
    do
      local n_59 = makeEl("Frame", "slot_peek_5", n_24, 0.79110, 0.87861, 0.17466, 0.09827, 60)
      n_59.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_59, 3)
      addStroke(n_59, Color3.fromRGB(56, 152, 32), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_59, Color3.fromRGB(134, 168, 40), Color3.fromRGB(24, 88, 16), false)
      n_59:SetAttribute("Pattern", "stripes")
    end
  end
  do
    local n_60 = makeEl("TextButton", "btn_equip_best", n_2, 0.56541, 0.88235, 0.19956, 0.09244, 61)
    n_60.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    n_60.AutoButtonColor = false
    n_60.ClipsDescendants = true
    n_60.Text = ""
    addCorner(n_60, 4)
    addStroke(n_60, Color3.fromRGB(14, 56, 6), 3, Enum.ApplyStrokeMode.Border)
    addGrad(n_60, Color3.fromRGB(236, 255, 40), Color3.fromRGB(94, 224, 16), false)
    addGloss(n_60)
    addShine(n_60)
    local blbl = makeEl("TextLabel", "Label", n_60, 0.06, 0.12, 0.88, 0.76, 63)
    blbl.BackgroundTransparency = 1; blbl.Text = "Equip Best"; blbl.Font = Enum.Font.FredokaOne
    blbl.TextColor3 = Color3.fromRGB(16, 22, 32); blbl.TextScaled = true
    addStroke(blbl, Color3.fromRGB(16,8,4), 1.8)
    n_60:SetAttribute("Anim", "pulse")
  end
  do
    local n_61 = makeEl("TextButton", "btn_pickup_all", n_2, 0.78049, 0.88235, 0.19956, 0.09244, 62)
    n_61.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    n_61.AutoButtonColor = false
    n_61.ClipsDescendants = true
    n_61.Text = ""
    addCorner(n_61, 4)
    addStroke(n_61, Color3.fromRGB(44, 6, 10), 3, Enum.ApplyStrokeMode.Border)
    addGrad(n_61, Color3.fromRGB(255, 48, 64), Color3.fromRGB(194, 14, 30), false)
    addGloss(n_61)
    addShine(n_61)
    local blbl = makeEl("TextLabel", "Label", n_61, 0.06, 0.12, 0.88, 0.76, 64)
    blbl.BackgroundTransparency = 1; blbl.Text = "Pick Up All"; blbl.Font = Enum.Font.FredokaOne
    blbl.TextColor3 = Color3.fromRGB(255, 255, 255); blbl.TextScaled = true
    addStroke(blbl, Color3.fromRGB(16,8,4), 1.8)
    n_61:SetAttribute("Anim", "hover")
  end
end
do
  local n_3 = makeEl("Frame", "anime_ribbon", root, 0.02539, 0.06000, 0.39844, 0.12000, 4)
  n_3.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
  addCorner(n_3, 4)
  addStroke(n_3, Color3.fromRGB(6, 22, 6), 4, Enum.ApplyStrokeMode.Border)
  addGrad(n_3, Color3.fromRGB(246, 255, 40), Color3.fromRGB(46, 232, 24), false)
  n_3:SetAttribute("Pattern", "stripes")
  do
    local n_4 = makeEl("TextLabel", "anime_title", n_3, 0.26961, 0.25000, 0.58824, 0.58333, 5)
    n_4.BackgroundTransparency = 1
    n_4.Text = "ANIME"
    n_4.Font = Enum.Font.FredokaOne
    n_4.TextColor3 = Color3.fromRGB(255, 255, 255)
    n_4.TextScaled = true
    n_4.TextXAlignment = Enum.TextXAlignment.Left
    addStroke(n_4, Color3.fromRGB(6, 22, 6), 2.2)
  end
end
do
  local n_5 = makeEl("TextLabel", "ribbon_sparkle", root, 0.41406, 0.03667, 0.04688, 0.08000, 6)
  n_5.BackgroundTransparency = 1
  n_5.Text = "✦"
  n_5.Font = Enum.Font.FredokaOne
  n_5.TextColor3 = Color3.fromRGB(255, 255, 255)
  n_5.TextScaled = true
  n_5.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(n_5, Color3.fromRGB(30, 58, 95), 2.2)
  n_5:SetAttribute("Anim", "bob")
end
do
  local n_9 = makeEl("TextButton", "btn_close", root, 0.89258, 0.04667, 0.07422, 0.10333, 10)
  n_9.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
  n_9.AutoButtonColor = false
  n_9.ClipsDescendants = true
  n_9.Text = ""
  addCorner(n_9, 4)
  addStroke(n_9, Color3.fromRGB(20, 4, 10), 3, Enum.ApplyStrokeMode.Border)
  addGrad(n_9, Color3.fromRGB(255, 42, 84), Color3.fromRGB(196, 13, 46), false)
  addGloss(n_9)
  addShine(n_9)
  local blbl = makeEl("TextLabel", "Label", n_9, 0.06, 0.12, 0.88, 0.76, 12)
  blbl.BackgroundTransparency = 1; blbl.Text = "X"; blbl.Font = Enum.Font.FredokaOne
  blbl.TextColor3 = Color3.fromRGB(255, 255, 255); blbl.TextScaled = true
  addStroke(blbl, Color3.fromRGB(16,8,4), 1.8)
  n_9:SetAttribute("Anim", "hover")
end

local animator = Instance.new("LocalScript")
animator.Name = "UIAnimator"
animator.Source = [[
-- MeshForge Transformed Roblox UI Controller & Animator (Responsive + TweenService)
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

-- Modal Open / Close with CanvasGroup Fade + Back.Out Pop + Staggered Card Cascade + Optional Blur
local isModal = gui:GetAttribute("IsModal") ~= false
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
                task.delay(i * 0.025, function()
                    if entry.obj.Parent then
                        TweenService:Create(entry.scale, TweenInfo.new(0.26, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = 1.0 }):Play()
                    end
                end)
            end
        end
    else
        if isModal and blur then TweenService:Create(blur, TweenInfo.new(0.18), { Size = 0 }):Play() end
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

-- Press G in Playtest to toggle Open/Close animation (modal UIs)
local inputConn = UserInputService.InputBegan:Connect(function(input, gp)
    if gp or not isModal then return end
    if input.KeyCode == Enum.KeyCode.G then
        gui:SetAttribute("Open", not isOpen)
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
]]
animator.Parent = gui

pcall(function() ChangeHistoryService:SetWaypoint("After MeshForge UI Transform") end)
print("[MeshForge Transformer] Built responsive animated UI -> StarterGui." .. GUI_NAME)
