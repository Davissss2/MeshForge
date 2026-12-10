-- =====================================================================
-- MeshForge -> Roblox Responsive UI Transformer (Nested Component Tree)
-- UI: Roblox Simulator Store (1120x720) | Nodes: 58 (Nested: 57, MaxDepth: 6, Scrolls: 0)
-- Paste in Roblox Studio Command Bar & press Enter -> Press Play (F5) + G!
-- =====================================================================
local StarterGui = game:GetService("StarterGui")
local ChangeHistoryService = game:GetService("ChangeHistoryService")
pcall(function() ChangeHistoryService:SetWaypoint("Before MeshForge UI Transform") end)

local GUI_NAME = "Roblox Simulator Store"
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
root.BackgroundColor3 = Color3.fromRGB(99, 54, 25)
root.BackgroundTransparency = 1
root.BorderSizePixel = 0
root.Parent = gui

Instance.new("UIAspectRatioConstraint", root).AspectRatio = 1.5556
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
  local n_0 = makeEl("Frame", "store_modal_frame", root, 0.04286, 0.04167, 0.91429, 0.91667, 1)
  n_0.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
  addCorner(n_0, 6)
  addStroke(n_0, Color3.fromRGB(20, 11, 6), 4, Enum.ApplyStrokeMode.Border)
  addGrad(n_0, Color3.fromRGB(104, 58, 27), Color3.fromRGB(69, 36, 14), false)
  addStudOverlay(n_0)
  n_0:SetAttribute("Pattern", "studs")
  do
    local n_1 = makeEl("Frame", "store_header", n_0, 0.00781, 0.01212, 0.98438, 0.10000, 2)
    n_1.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    addCorner(n_1, 6)
    addStroke(n_1, Color3.fromRGB(20, 11, 6), 4, Enum.ApplyStrokeMode.Border)
    addGrad(n_1, Color3.fromRGB(255, 207, 43), Color3.fromRGB(239, 130, 10), false)
    addStudOverlay(n_1)
    n_1:SetAttribute("Pattern", "studs")
    do
      local n_2 = makeEl("ImageLabel", "header_basket", n_1, 0.00595, 0.03030, 0.06151, 0.93939, 3)
      n_2.BackgroundTransparency = 1; n_2.ScaleType = Enum.ScaleType.Fit
      Instance.new("UIAspectRatioConstraint", n_2).AspectRatio = 1
      n_2:SetAttribute("MeshForgePreset", "shop_basket"); n_2:SetAttribute("MeshForgeIconFile", "icons/layer_03_header_basket.png")
      n_2.Image = ""
      local dot = makeEl("Frame", "IconPlaceholder", n_2, 0.14, 0.14, 0.72, 0.72, 3)
      dot.BackgroundColor3 = Color3.fromRGB(239, 32, 44); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
      n_2:SetAttribute("Anim", "bob")
    end
    do
      local n_3 = makeEl("TextLabel", "header_title", n_1, 0.07540, 0.24242, 0.21825, 0.60606, 4)
      n_3.BackgroundTransparency = 1
      n_3.Text = "Store"
      n_3.Font = Enum.Font.FredokaOne
      n_3.TextColor3 = Color3.fromRGB(255, 255, 255)
      n_3.TextScaled = true
      n_3.TextXAlignment = Enum.TextXAlignment.Left
      addStroke(n_3, Color3.fromRGB(20, 11, 6), 2.2)
    end
    do
      local n_4 = makeEl("TextButton", "tab_seeds", n_1, 0.43651, 0.13636, 0.14683, 0.72727, 5)
      n_4.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      n_4.AutoButtonColor = false
      n_4.ClipsDescendants = true
      n_4.Text = ""
      addCorner(n_4, 6)
      addStroke(n_4, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
      addGrad(n_4, Color3.fromRGB(176, 50, 230), Color3.fromRGB(122, 20, 189), false)
      addGloss(n_4)
      addShine(n_4)
      local blbl = makeEl("TextLabel", "Label", n_4, 0.06, 0.12, 0.88, 0.76, 7)
      blbl.BackgroundTransparency = 1; blbl.Text = "Seeds"; blbl.Font = Enum.Font.FredokaOne
      blbl.TextColor3 = Color3.fromRGB(255, 255, 255); blbl.TextScaled = true
      addStroke(blbl, Color3.fromRGB(16,8,4), 1.8)
      n_4:SetAttribute("Anim", "hover")
    end
    do
      local n_5 = makeEl("TextButton", "tab_gears", n_1, 0.59127, 0.13636, 0.14683, 0.72727, 6)
      n_5.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      n_5.AutoButtonColor = false
      n_5.ClipsDescendants = true
      n_5.Text = ""
      addCorner(n_5, 6)
      addStroke(n_5, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
      addGrad(n_5, Color3.fromRGB(12, 126, 194), Color3.fromRGB(8, 78, 138), false)
      addGloss(n_5)
      addShine(n_5)
      local blbl = makeEl("TextLabel", "Label", n_5, 0.06, 0.12, 0.88, 0.76, 8)
      blbl.BackgroundTransparency = 1; blbl.Text = "Gears"; blbl.Font = Enum.Font.FredokaOne
      blbl.TextColor3 = Color3.fromRGB(255, 255, 255); blbl.TextScaled = true
      addStroke(blbl, Color3.fromRGB(16,8,4), 1.8)
      n_5:SetAttribute("Anim", "hover")
    end
    do
      local n_6 = makeEl("TextButton", "tab_sheckles", n_1, 0.74603, 0.13636, 0.18452, 0.72727, 7)
      n_6.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      n_6.AutoButtonColor = false
      n_6.ClipsDescendants = true
      n_6.Text = ""
      addCorner(n_6, 6)
      addStroke(n_6, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
      addGrad(n_6, Color3.fromRGB(255, 210, 43), Color3.fromRGB(232, 120, 8), false)
      addGloss(n_6)
      addShine(n_6)
      local blbl = makeEl("TextLabel", "Label", n_6, 0.06, 0.12, 0.88, 0.76, 9)
      blbl.BackgroundTransparency = 1; blbl.Text = "Sheckles"; blbl.Font = Enum.Font.FredokaOne
      blbl.TextColor3 = Color3.fromRGB(16, 22, 32); blbl.TextScaled = true
      addStroke(blbl, Color3.fromRGB(16,8,4), 1.8)
      n_6:SetAttribute("Anim", "hover")
    end
    do
      local n_7 = makeEl("TextButton", "btn_close", n_1, 0.93849, 0.13636, 0.05159, 0.72727, 8)
      n_7.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      n_7.AutoButtonColor = false
      n_7.ClipsDescendants = true
      n_7.Text = ""
      addCorner(n_7, 6)
      addStroke(n_7, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
      addGrad(n_7, Color3.fromRGB(224, 36, 36), Color3.fromRGB(153, 27, 27), false)
      addGloss(n_7)
      addShine(n_7)
      local blbl = makeEl("TextLabel", "Label", n_7, 0.06, 0.12, 0.88, 0.76, 10)
      blbl.BackgroundTransparency = 1; blbl.Text = "X"; blbl.Font = Enum.Font.FredokaOne
      blbl.TextColor3 = Color3.fromRGB(255, 255, 255); blbl.TextScaled = true
      addStroke(blbl, Color3.fromRGB(16,8,4), 1.8)
      n_7:SetAttribute("Anim", "hover")
    end
  end
  do
    local n_8 = makeEl("Frame", "inner_tray", n_0, 0.01758, 0.12424, 0.96484, 0.85758, 9)
    n_8.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    addCorner(n_8, 6)
    addStroke(n_8, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
    addGrad(n_8, Color3.fromRGB(86, 46, 20), Color3.fromRGB(61, 30, 11), false)
    addStudOverlay(n_8)
    n_8:SetAttribute("Pattern", "studs")
    do
      local n_9 = makeEl("Frame", "sec_luck_bg", n_8, 0.01012, 0.02120, 0.97166, 0.09187, 10)
      n_9.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_9, 5)
      addStroke(n_9, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
      addGrad(n_9, Color3.fromRGB(210, 255, 43), Color3.fromRGB(111, 212, 0), false)
      addStudOverlay(n_9)
      n_9:SetAttribute("Pattern", "studs")
      do
        local n_10 = makeEl("TextLabel", "sec_luck_title", n_9, 0.01667, 0.26923, 0.37500, 0.61538, 11)
        n_10.BackgroundTransparency = 1
        n_10.Text = "Server Luck"
        n_10.Font = Enum.Font.FredokaOne
        n_10.TextColor3 = Color3.fromRGB(255, 255, 255)
        n_10.TextScaled = true
        n_10.TextXAlignment = Enum.TextXAlignment.Left
        addStroke(n_10, Color3.fromRGB(20, 11, 6), 2.2)
      end
    end
    do
      local n_11 = makeEl("Frame", "luck_grid_bg", n_8, 0.01012, 0.12721, 0.97166, 0.42403, 12)
      n_11.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_11, 4)
      addStroke(n_11, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
      addGrad(n_11, Color3.fromRGB(66, 33, 14), Color3.fromRGB(45, 22, 9), false)
      addStudOverlay(n_11)
      n_11:SetAttribute("Pattern", "studs")
      do
        local n_12 = makeEl("Frame", "card_luck_1", n_11, 0.01042, 0.03750, 0.48333, 0.45000, 13)
        n_12.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        addCorner(n_12, 5)
        addStroke(n_12, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
        addGrad(n_12, Color3.fromRGB(207, 255, 46), Color3.fromRGB(75, 196, 0), false)
        addStudOverlay(n_12)
        n_12:SetAttribute("Pattern", "studs")
        do
          local n_13 = makeEl("Frame", "ibox_luck_1", n_12, 0.02155, 0.09259, 0.18966, 0.81481, 14)
          n_13.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
          addCorner(n_13, 4)
          addStroke(n_13, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
          addGrad(n_13, Color3.fromRGB(26, 12, 6), Color3.fromRGB(11, 5, 3), false)
          do
            local n_14 = makeEl("ImageLabel", "clover_luck_1", n_13, 0.04545, 0.04545, 0.90909, 0.90909, 15)
            n_14.BackgroundTransparency = 1; n_14.ScaleType = Enum.ScaleType.Fit
            Instance.new("UIAspectRatioConstraint", n_14).AspectRatio = 1
            n_14:SetAttribute("MeshForgePreset", "lucky_clover"); n_14:SetAttribute("MeshForgeIconFile", "icons/layer_15_clover_luck_1.png")
            n_14.Image = ""
            local dot = makeEl("Frame", "IconPlaceholder", n_14, 0.14, 0.14, 0.72, 0.72, 15)
            dot.BackgroundColor3 = Color3.fromRGB(72, 245, 38); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
            n_14:SetAttribute("Anim", "bob")
          end
        end
        do
          local n_15 = makeEl("TextLabel", "title_luck_1", n_12, 0.23276, 0.12963, 0.75000, 0.24074, 16)
          n_15.BackgroundTransparency = 1
          n_15.Text = "Server Luck"
          n_15.Font = Enum.Font.FredokaOne
          n_15.TextColor3 = Color3.fromRGB(255, 255, 255)
          n_15.TextScaled = true
          n_15.TextXAlignment = Enum.TextXAlignment.Left
          addStroke(n_15, Color3.fromRGB(20, 11, 6), 2.2)
        end
        do
          local n_16 = makeEl("TextLabel", "dur_luck_1", n_12, 0.23276, 0.44444, 0.34483, 0.16667, 17)
          n_16.BackgroundTransparency = 1
          n_16.Text = "(10 mins)"
          n_16.Font = Enum.Font.FredokaOne
          n_16.TextColor3 = Color3.fromRGB(255, 255, 255)
          n_16.TextScaled = true
          n_16.TextXAlignment = Enum.TextXAlignment.Left
          addStroke(n_16, Color3.fromRGB(20, 11, 6), 2.2)
        end
        do
          local n_17 = makeEl("TextLabel", "mult_luck_1", n_12, 0.23276, 0.68519, 0.34483, 0.20370, 18)
          n_17.BackgroundTransparency = 1
          n_17.Text = "1x > 2x"
          n_17.Font = Enum.Font.FredokaOne
          n_17.TextColor3 = Color3.fromRGB(255, 255, 255)
          n_17.TextScaled = true
          n_17.TextXAlignment = Enum.TextXAlignment.Left
          addStroke(n_17, Color3.fromRGB(20, 11, 6), 2.2)
        end
        do
          local n_18 = makeEl("TextButton", "btn_buy_luck_1", n_12, 0.66810, 0.48148, 0.30603, 0.40741, 19)
          n_18.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
          n_18.AutoButtonColor = false
          n_18.ClipsDescendants = true
          n_18.Text = ""
          addCorner(n_18, 5)
          addStroke(n_18, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
          addGrad(n_18, Color3.fromRGB(255, 224, 51), Color3.fromRGB(239, 134, 8), false)
          addGloss(n_18)
          addShine(n_18)
          local blbl = makeEl("TextLabel", "Label", n_18, 0.06, 0.12, 0.88, 0.76, 21)
          blbl.BackgroundTransparency = 1; blbl.Text = "R$ 500"; blbl.Font = Enum.Font.FredokaOne
          blbl.TextColor3 = Color3.fromRGB(16, 22, 32); blbl.TextScaled = true
          addStroke(blbl, Color3.fromRGB(16,8,4), 1.8)
          n_18:SetAttribute("Anim", "pulse")
        end
      end
      do
        local n_19 = makeEl("Frame", "card_luck_2", n_11, 0.50625, 0.03750, 0.48333, 0.45000, 20)
        n_19.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        addCorner(n_19, 5)
        addStroke(n_19, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
        addGrad(n_19, Color3.fromRGB(255, 226, 43), Color3.fromRGB(245, 124, 8), false)
        addStudOverlay(n_19)
        n_19:SetAttribute("Pattern", "studs")
        do
          local n_20 = makeEl("Frame", "ibox_luck_2", n_19, 0.02155, 0.09259, 0.18966, 0.81481, 21)
          n_20.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
          addCorner(n_20, 4)
          addStroke(n_20, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
          addGrad(n_20, Color3.fromRGB(26, 12, 6), Color3.fromRGB(11, 5, 3), false)
          do
            local n_21 = makeEl("ImageLabel", "clover_luck_2", n_20, 0.04545, 0.04545, 0.90909, 0.90909, 22)
            n_21.BackgroundTransparency = 1; n_21.ScaleType = Enum.ScaleType.Fit
            Instance.new("UIAspectRatioConstraint", n_21).AspectRatio = 1
            n_21:SetAttribute("MeshForgePreset", "lucky_clover"); n_21:SetAttribute("MeshForgeIconFile", "icons/layer_22_clover_luck_2.png")
            n_21.Image = ""
            local dot = makeEl("Frame", "IconPlaceholder", n_21, 0.14, 0.14, 0.72, 0.72, 22)
            dot.BackgroundColor3 = Color3.fromRGB(72, 245, 38); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
            n_21:SetAttribute("Anim", "bob")
          end
        end
        do
          local n_22 = makeEl("TextLabel", "title_luck_2", n_19, 0.23276, 0.12963, 0.75000, 0.24074, 23)
          n_22.BackgroundTransparency = 1
          n_22.Text = "Gold Server Luck"
          n_22.Font = Enum.Font.FredokaOne
          n_22.TextColor3 = Color3.fromRGB(255, 255, 255)
          n_22.TextScaled = true
          n_22.TextXAlignment = Enum.TextXAlignment.Left
          addStroke(n_22, Color3.fromRGB(20, 11, 6), 2.2)
        end
        do
          local n_23 = makeEl("TextLabel", "dur_luck_2", n_19, 0.23276, 0.44444, 0.34483, 0.16667, 24)
          n_23.BackgroundTransparency = 1
          n_23.Text = "(10 mins)"
          n_23.Font = Enum.Font.FredokaOne
          n_23.TextColor3 = Color3.fromRGB(255, 255, 255)
          n_23.TextScaled = true
          n_23.TextXAlignment = Enum.TextXAlignment.Left
          addStroke(n_23, Color3.fromRGB(20, 11, 6), 2.2)
        end
        do
          local n_24 = makeEl("TextLabel", "mult_luck_2", n_19, 0.23276, 0.68519, 0.34483, 0.20370, 25)
          n_24.BackgroundTransparency = 1
          n_24.Text = "1x > 4x"
          n_24.Font = Enum.Font.FredokaOne
          n_24.TextColor3 = Color3.fromRGB(255, 255, 255)
          n_24.TextScaled = true
          n_24.TextXAlignment = Enum.TextXAlignment.Left
          addStroke(n_24, Color3.fromRGB(20, 11, 6), 2.2)
        end
        do
          local n_25 = makeEl("TextButton", "btn_buy_luck_2", n_19, 0.66810, 0.48148, 0.30603, 0.40741, 26)
          n_25.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
          n_25.AutoButtonColor = false
          n_25.ClipsDescendants = true
          n_25.Text = ""
          addCorner(n_25, 5)
          addStroke(n_25, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
          addGrad(n_25, Color3.fromRGB(194, 255, 43), Color3.fromRGB(69, 191, 0), false)
          addGloss(n_25)
          addShine(n_25)
          local blbl = makeEl("TextLabel", "Label", n_25, 0.06, 0.12, 0.88, 0.76, 28)
          blbl.BackgroundTransparency = 1; blbl.Text = "R$ 500"; blbl.Font = Enum.Font.FredokaOne
          blbl.TextColor3 = Color3.fromRGB(16, 22, 32); blbl.TextScaled = true
          addStroke(blbl, Color3.fromRGB(16,8,4), 1.8)
          n_25:SetAttribute("Anim", "pulse")
        end
      end
      do
        local n_26 = makeEl("Frame", "card_luck_3", n_11, 0.01042, 0.52083, 0.48333, 0.45000, 27)
        n_26.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        addCorner(n_26, 5)
        addStroke(n_26, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
        addGrad(n_26, Color3.fromRGB(224, 68, 255), Color3.fromRGB(124, 26, 212), false)
        addStudOverlay(n_26)
        n_26:SetAttribute("Pattern", "studs")
        do
          local n_27 = makeEl("Frame", "ibox_luck_3", n_26, 0.02155, 0.09259, 0.18966, 0.81481, 28)
          n_27.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
          addCorner(n_27, 4)
          addStroke(n_27, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
          addGrad(n_27, Color3.fromRGB(26, 12, 6), Color3.fromRGB(11, 5, 3), false)
          do
            local n_28 = makeEl("ImageLabel", "clover_luck_3", n_27, 0.04545, 0.04545, 0.90909, 0.90909, 29)
            n_28.BackgroundTransparency = 1; n_28.ScaleType = Enum.ScaleType.Fit
            Instance.new("UIAspectRatioConstraint", n_28).AspectRatio = 1
            n_28:SetAttribute("MeshForgePreset", "lucky_clover"); n_28:SetAttribute("MeshForgeIconFile", "icons/layer_29_clover_luck_3.png")
            n_28.Image = ""
            local dot = makeEl("Frame", "IconPlaceholder", n_28, 0.14, 0.14, 0.72, 0.72, 29)
            dot.BackgroundColor3 = Color3.fromRGB(72, 245, 38); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
            n_28:SetAttribute("Anim", "bob")
          end
        end
        do
          local n_29 = makeEl("TextLabel", "title_luck_3", n_26, 0.23276, 0.12963, 0.75000, 0.24074, 30)
          n_29.BackgroundTransparency = 1
          n_29.Text = "Void Server Luck"
          n_29.Font = Enum.Font.FredokaOne
          n_29.TextColor3 = Color3.fromRGB(255, 255, 255)
          n_29.TextScaled = true
          n_29.TextXAlignment = Enum.TextXAlignment.Left
          addStroke(n_29, Color3.fromRGB(20, 11, 6), 2.2)
        end
        do
          local n_30 = makeEl("TextLabel", "dur_luck_3", n_26, 0.23276, 0.44444, 0.34483, 0.16667, 31)
          n_30.BackgroundTransparency = 1
          n_30.Text = "(10 mins)"
          n_30.Font = Enum.Font.FredokaOne
          n_30.TextColor3 = Color3.fromRGB(255, 255, 255)
          n_30.TextScaled = true
          n_30.TextXAlignment = Enum.TextXAlignment.Left
          addStroke(n_30, Color3.fromRGB(20, 11, 6), 2.2)
        end
        do
          local n_31 = makeEl("TextLabel", "mult_luck_3", n_26, 0.23276, 0.68519, 0.34483, 0.20370, 32)
          n_31.BackgroundTransparency = 1
          n_31.Text = "1x > 6x"
          n_31.Font = Enum.Font.FredokaOne
          n_31.TextColor3 = Color3.fromRGB(255, 255, 255)
          n_31.TextScaled = true
          n_31.TextXAlignment = Enum.TextXAlignment.Left
          addStroke(n_31, Color3.fromRGB(20, 11, 6), 2.2)
        end
        do
          local n_32 = makeEl("TextButton", "btn_buy_luck_3", n_26, 0.66810, 0.48148, 0.30603, 0.40741, 33)
          n_32.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
          n_32.AutoButtonColor = false
          n_32.ClipsDescendants = true
          n_32.Text = ""
          addCorner(n_32, 5)
          addStroke(n_32, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
          addGrad(n_32, Color3.fromRGB(194, 255, 43), Color3.fromRGB(69, 191, 0), false)
          addGloss(n_32)
          addShine(n_32)
          local blbl = makeEl("TextLabel", "Label", n_32, 0.06, 0.12, 0.88, 0.76, 35)
          blbl.BackgroundTransparency = 1; blbl.Text = "R$ 500"; blbl.Font = Enum.Font.FredokaOne
          blbl.TextColor3 = Color3.fromRGB(16, 22, 32); blbl.TextScaled = true
          addStroke(blbl, Color3.fromRGB(16,8,4), 1.8)
          n_32:SetAttribute("Anim", "pulse")
        end
      end
      do
        local n_33 = makeEl("Frame", "card_luck_4", n_11, 0.50625, 0.52083, 0.48333, 0.45000, 34)
        n_33.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        addCorner(n_33, 5)
        addStroke(n_33, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
        addGrad(n_33, Color3.fromRGB(255, 42, 120), Color3.fromRGB(0, 232, 255), true)
        n_33:SetAttribute("Pattern", "rainbow")
        n_33:SetAttribute("Anim", "rainbow")
        do
          local n_34 = makeEl("Frame", "ibox_luck_4", n_33, 0.02155, 0.09259, 0.18966, 0.81481, 35)
          n_34.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
          addCorner(n_34, 4)
          addStroke(n_34, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
          addGrad(n_34, Color3.fromRGB(26, 12, 6), Color3.fromRGB(11, 5, 3), false)
          do
            local n_35 = makeEl("ImageLabel", "clover_luck_4", n_34, 0.04545, 0.04545, 0.90909, 0.90909, 36)
            n_35.BackgroundTransparency = 1; n_35.ScaleType = Enum.ScaleType.Fit
            Instance.new("UIAspectRatioConstraint", n_35).AspectRatio = 1
            n_35:SetAttribute("MeshForgePreset", "lucky_clover"); n_35:SetAttribute("MeshForgeIconFile", "icons/layer_36_clover_luck_4.png")
            n_35.Image = ""
            local dot = makeEl("Frame", "IconPlaceholder", n_35, 0.14, 0.14, 0.72, 0.72, 36)
            dot.BackgroundColor3 = Color3.fromRGB(72, 245, 38); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
            n_35:SetAttribute("Anim", "bob")
          end
        end
        do
          local n_36 = makeEl("TextLabel", "title_luck_4", n_33, 0.23276, 0.12963, 0.75000, 0.24074, 37)
          n_36.BackgroundTransparency = 1
          n_36.Text = "Rainbow Server Luck"
          n_36.Font = Enum.Font.FredokaOne
          n_36.TextColor3 = Color3.fromRGB(255, 255, 255)
          n_36.TextScaled = true
          n_36.TextXAlignment = Enum.TextXAlignment.Left
          addStroke(n_36, Color3.fromRGB(20, 11, 6), 2.2)
        end
        do
          local n_37 = makeEl("TextLabel", "dur_luck_4", n_33, 0.23276, 0.44444, 0.34483, 0.16667, 38)
          n_37.BackgroundTransparency = 1
          n_37.Text = "(10 mins)"
          n_37.Font = Enum.Font.FredokaOne
          n_37.TextColor3 = Color3.fromRGB(255, 255, 255)
          n_37.TextScaled = true
          n_37.TextXAlignment = Enum.TextXAlignment.Left
          addStroke(n_37, Color3.fromRGB(20, 11, 6), 2.2)
        end
        do
          local n_38 = makeEl("TextLabel", "mult_luck_4", n_33, 0.23276, 0.68519, 0.34483, 0.20370, 39)
          n_38.BackgroundTransparency = 1
          n_38.Text = "1x > 8x"
          n_38.Font = Enum.Font.FredokaOne
          n_38.TextColor3 = Color3.fromRGB(255, 255, 255)
          n_38.TextScaled = true
          n_38.TextXAlignment = Enum.TextXAlignment.Left
          addStroke(n_38, Color3.fromRGB(20, 11, 6), 2.2)
        end
        do
          local n_39 = makeEl("TextButton", "btn_buy_luck_4", n_33, 0.66810, 0.48148, 0.30603, 0.40741, 40)
          n_39.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
          n_39.AutoButtonColor = false
          n_39.ClipsDescendants = true
          n_39.Text = ""
          addCorner(n_39, 5)
          addStroke(n_39, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
          addGrad(n_39, Color3.fromRGB(194, 255, 43), Color3.fromRGB(69, 191, 0), false)
          addGloss(n_39)
          addShine(n_39)
          local blbl = makeEl("TextLabel", "Label", n_39, 0.06, 0.12, 0.88, 0.76, 42)
          blbl.BackgroundTransparency = 1; blbl.Text = "R$ 500"; blbl.Font = Enum.Font.FredokaOne
          blbl.TextColor3 = Color3.fromRGB(16, 22, 32); blbl.TextScaled = true
          addStroke(blbl, Color3.fromRGB(16,8,4), 1.8)
          n_39:SetAttribute("Anim", "pulse")
        end
      end
    end
    do
      local n_40 = makeEl("Frame", "sec_seeds_bg", n_8, 0.01012, 0.57244, 0.97166, 0.09187, 41)
      n_40.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_40, 5)
      addStroke(n_40, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
      addGrad(n_40, Color3.fromRGB(224, 68, 255), Color3.fromRGB(155, 20, 212), false)
      addStudOverlay(n_40)
      n_40:SetAttribute("Pattern", "studs")
      do
        local n_41 = makeEl("TextLabel", "sec_seeds_title", n_40, 0.01667, 0.26923, 0.25000, 0.61538, 42)
        n_41.BackgroundTransparency = 1
        n_41.Text = "Seeds"
        n_41.Font = Enum.Font.FredokaOne
        n_41.TextColor3 = Color3.fromRGB(255, 255, 255)
        n_41.TextScaled = true
        n_41.TextXAlignment = Enum.TextXAlignment.Left
        addStroke(n_41, Color3.fromRGB(20, 11, 6), 2.2)
      end
    end
    do
      local n_42 = makeEl("Frame", "seeds_grid_bg", n_8, 0.01012, 0.67845, 0.97166, 0.21555, 43)
      n_42.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_42, 4)
      addStroke(n_42, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
      addGrad(n_42, Color3.fromRGB(66, 33, 14), Color3.fromRGB(45, 22, 9), false)
      addStudOverlay(n_42)
      n_42:SetAttribute("Pattern", "studs")
      do
        local n_43 = makeEl("Frame", "card_seed_secret", n_42, 0.01042, 0.06557, 0.48333, 0.86885, 44)
        n_43.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        addCorner(n_43, 5)
        addStroke(n_43, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
        addGrad(n_43, Color3.fromRGB(60, 62, 71), Color3.fromRGB(23, 24, 31), false)
        local st = makeEl("TextLabel", "SubTag", n_43, 0.62, 0.08, 0.34, 0.30, 45)
        st.BackgroundTransparency = 1; st.Text = "Secret"; st.Font = Enum.Font.FredokaOne
        st.TextColor3 = Color3.fromRGB(255, 255, 255); st.TextScaled = true; st.TextXAlignment = Enum.TextXAlignment.Right
        addStroke(st, Color3.fromRGB(16,8,4), 2)
        do
          local n_44 = makeEl("Frame", "ibox_seed_secret", n_43, 0.02155, 0.09434, 0.18534, 0.81132, 45)
          n_44.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
          addCorner(n_44, 4)
          addStroke(n_44, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
          addGrad(n_44, Color3.fromRGB(20, 11, 6), Color3.fromRGB(8, 4, 2), false)
          do
            local n_45 = makeEl("ImageLabel", "clover_seed_secret", n_44, 0.04651, 0.04651, 0.90698, 0.90698, 46)
            n_45.BackgroundTransparency = 1; n_45.ScaleType = Enum.ScaleType.Fit
            Instance.new("UIAspectRatioConstraint", n_45).AspectRatio = 1
            n_45:SetAttribute("MeshForgePreset", "lucky_clover"); n_45:SetAttribute("MeshForgeIconFile", "icons/layer_46_clover_seed_secret.png")
            n_45.Image = ""
            local dot = makeEl("Frame", "IconPlaceholder", n_45, 0.14, 0.14, 0.72, 0.72, 46)
            dot.BackgroundColor3 = Color3.fromRGB(72, 245, 38); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
            n_45:SetAttribute("Anim", "bob")
          end
        end
        do
          local n_46 = makeEl("TextLabel", "title_seed_secret", n_43, 0.23276, 0.13208, 0.47414, 0.24528, 47)
          n_46.BackgroundTransparency = 1
          n_46.Text = "Seed Name"
          n_46.Font = Enum.Font.FredokaOne
          n_46.TextColor3 = Color3.fromRGB(255, 255, 255)
          n_46.TextScaled = true
          n_46.TextXAlignment = Enum.TextXAlignment.Left
          addStroke(n_46, Color3.fromRGB(20, 11, 6), 2.2)
        end
        do
          local n_47 = makeEl("TextButton", "btn_buy_seed_secret", n_43, 0.66810, 0.47170, 0.30603, 0.41509, 48)
          n_47.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
          n_47.AutoButtonColor = false
          n_47.ClipsDescendants = true
          n_47.Text = ""
          addCorner(n_47, 5)
          addStroke(n_47, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
          addGrad(n_47, Color3.fromRGB(255, 224, 51), Color3.fromRGB(239, 134, 8), false)
          addGloss(n_47)
          addShine(n_47)
          local blbl = makeEl("TextLabel", "Label", n_47, 0.06, 0.12, 0.88, 0.76, 50)
          blbl.BackgroundTransparency = 1; blbl.Text = "R$ 500"; blbl.Font = Enum.Font.FredokaOne
          blbl.TextColor3 = Color3.fromRGB(16, 22, 32); blbl.TextScaled = true
          addStroke(blbl, Color3.fromRGB(16,8,4), 1.8)
          n_47:SetAttribute("Anim", "pulse")
        end
      end
      do
        local n_48 = makeEl("Frame", "card_seed_god", n_42, 0.50625, 0.06557, 0.48333, 0.86885, 49)
        n_48.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        addCorner(n_48, 5)
        addStroke(n_48, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
        addGrad(n_48, Color3.fromRGB(60, 62, 71), Color3.fromRGB(23, 24, 31), false)
        local st = makeEl("TextLabel", "SubTag", n_48, 0.62, 0.08, 0.34, 0.30, 50)
        st.BackgroundTransparency = 1; st.Text = "God"; st.Font = Enum.Font.FredokaOne
        st.TextColor3 = Color3.fromRGB(255, 255, 255); st.TextScaled = true; st.TextXAlignment = Enum.TextXAlignment.Right
        addStroke(st, Color3.fromRGB(16,8,4), 2)
        do
          local n_49 = makeEl("Frame", "ibox_seed_god", n_48, 0.02155, 0.09434, 0.18534, 0.81132, 50)
          n_49.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
          addCorner(n_49, 4)
          addStroke(n_49, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
          addGrad(n_49, Color3.fromRGB(20, 11, 6), Color3.fromRGB(8, 4, 2), false)
          do
            local n_50 = makeEl("ImageLabel", "clover_seed_god", n_49, 0.04651, 0.04651, 0.90698, 0.90698, 51)
            n_50.BackgroundTransparency = 1; n_50.ScaleType = Enum.ScaleType.Fit
            Instance.new("UIAspectRatioConstraint", n_50).AspectRatio = 1
            n_50:SetAttribute("MeshForgePreset", "lucky_clover"); n_50:SetAttribute("MeshForgeIconFile", "icons/layer_51_clover_seed_god.png")
            n_50.Image = ""
            local dot = makeEl("Frame", "IconPlaceholder", n_50, 0.14, 0.14, 0.72, 0.72, 51)
            dot.BackgroundColor3 = Color3.fromRGB(72, 245, 38); addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
            n_50:SetAttribute("Anim", "bob")
          end
        end
        do
          local n_51 = makeEl("TextLabel", "title_seed_god", n_48, 0.23276, 0.13208, 0.47414, 0.24528, 52)
          n_51.BackgroundTransparency = 1
          n_51.Text = "Seed Name"
          n_51.Font = Enum.Font.FredokaOne
          n_51.TextColor3 = Color3.fromRGB(255, 255, 255)
          n_51.TextScaled = true
          n_51.TextXAlignment = Enum.TextXAlignment.Left
          addStroke(n_51, Color3.fromRGB(20, 11, 6), 2.2)
        end
        do
          local n_52 = makeEl("TextLabel", "sub_seed_god", n_48, 0.23276, 0.69811, 0.34483, 0.18868, 53)
          n_52.BackgroundTransparency = 1
          n_52.Text = "1x Seed"
          n_52.Font = Enum.Font.FredokaOne
          n_52.TextColor3 = Color3.fromRGB(255, 255, 255)
          n_52.TextScaled = true
          n_52.TextXAlignment = Enum.TextXAlignment.Left
          addStroke(n_52, Color3.fromRGB(20, 11, 6), 2.2)
        end
        do
          local n_53 = makeEl("TextButton", "btn_buy_seed_god", n_48, 0.66810, 0.47170, 0.30603, 0.41509, 54)
          n_53.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
          n_53.AutoButtonColor = false
          n_53.ClipsDescendants = true
          n_53.Text = ""
          addCorner(n_53, 5)
          addStroke(n_53, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
          addGrad(n_53, Color3.fromRGB(255, 224, 51), Color3.fromRGB(239, 134, 8), false)
          addGloss(n_53)
          addShine(n_53)
          local blbl = makeEl("TextLabel", "Label", n_53, 0.06, 0.12, 0.88, 0.76, 56)
          blbl.BackgroundTransparency = 1; blbl.Text = "R$ 500"; blbl.Font = Enum.Font.FredokaOne
          blbl.TextColor3 = Color3.fromRGB(16, 22, 32); blbl.TextScaled = true
          addStroke(blbl, Color3.fromRGB(16,8,4), 1.8)
          n_53:SetAttribute("Anim", "pulse")
        end
      end
    end
    do
      local n_54 = makeEl("Frame", "sec_gamepasses_bg", n_8, 0.01012, 0.90813, 0.97166, 0.07774, 55)
      n_54.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_54, 5)
      addStroke(n_54, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
      addGrad(n_54, Color3.fromRGB(255, 226, 43), Color3.fromRGB(242, 146, 10), false)
      addStudOverlay(n_54)
      n_54:SetAttribute("Pattern", "studs")
      do
        local n_55 = makeEl("TextLabel", "sec_gamepasses_title", n_54, 0.01667, 0.27273, 0.33333, 0.59091, 56)
        n_55.BackgroundTransparency = 1
        n_55.Text = "Gamepasses"
        n_55.Font = Enum.Font.FredokaOne
        n_55.TextColor3 = Color3.fromRGB(255, 255, 255)
        n_55.TextScaled = true
        n_55.TextXAlignment = Enum.TextXAlignment.Left
        addStroke(n_55, Color3.fromRGB(20, 11, 6), 2.2)
      end
    end
    do
      local n_56 = makeEl("Frame", "scroll_track", n_8, 0.98785, 0.02473, 0.00810, 0.95406, 57)
      n_56.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
      addCorner(n_56, 3)
      addStroke(n_56, Color3.fromRGB(20, 11, 6), 2, Enum.ApplyStrokeMode.Border)
      addGrad(n_56, Color3.fromRGB(42, 20, 8), Color3.fromRGB(28, 13, 4), false)
      do
        local n_57 = makeEl("Frame", "scroll_thumb", n_56, 0.00000, 0.01852, 1.00000, 0.38889, 58)
        n_57.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
        addCorner(n_57, 3)
        addStroke(n_57, Color3.fromRGB(20, 11, 6), 1, Enum.ApplyStrokeMode.Border)
        addGrad(n_57, Color3.fromRGB(176, 116, 66), Color3.fromRGB(124, 72, 32), false)
      end
    end
  end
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
