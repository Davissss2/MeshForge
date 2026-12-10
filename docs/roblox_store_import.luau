-- =====================================================================
-- MeshForge 1-Click Responsive Roblox Studio UI Importer (Zero-Slop)
-- UI: Roblox Simulator Store (1120x720) | Press Play (F5) & tap G to toggle animations!
-- =====================================================================
local StarterGui = game:GetService("StarterGui")
local ChangeHistoryService = game:GetService("ChangeHistoryService")
pcall(function() ChangeHistoryService:SetWaypoint("Before MeshForge UI Import") end)

local GUI_NAME = "Roblox Simulator Store"
local existing = StarterGui:FindFirstChild(GUI_NAME)
if existing then existing:Destroy() end

local gui = Instance.new("ScreenGui")
gui.Name = GUI_NAME
gui.ResetOnSpawn = false
gui.IgnoreGuiInset = true
gui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
gui.Parent = StarterGui

local root = Instance.new("Frame")
root.Name = "RootCanvas"
root.AnchorPoint = Vector2.new(0.5, 0.5)
root.Position = UDim2.fromScale(0.5, 0.5)
root.Size = UDim2.fromScale(0.78, 0.84)
root.BackgroundColor3 = Color3.fromRGB(99, 54, 25)
root.BackgroundTransparency = 1
root.BorderSizePixel = 0
root.Parent = gui

local aspect = Instance.new("UIAspectRatioConstraint")
aspect.AspectRatio = 1.5556
aspect.Parent = root

local sizeLim = Instance.new("UISizeConstraint")
sizeLim.MinSize = Vector2.new(340, 220)
sizeLim.MaxSize = Vector2.new(1240, 820)
sizeLim.Parent = root

local rootCorner = Instance.new("UICorner")
rootCorner.CornerRadius = UDim.new(0, 10)
rootCorner.Parent = root

local function addCorner(parent, px)
    if px and px > 0 then
        local c = Instance.new("UICorner")
        c.CornerRadius = UDim.new(0, px)
        c.Parent = parent
    end
end

local function addStroke(parent, col, thick, mode)
    local s = Instance.new("UIStroke")
    s.Color = col
    s.Thickness = thick or 3
    s.LineJoinMode = Enum.LineJoinMode.Round
    if mode then s.ApplyStrokeMode = mode end
    s.Parent = parent
end

local function addStudOverlay(parent)
    local ov = Instance.new("ImageLabel")
    ov.Name = "StudTexture"
    ov.Size = UDim2.fromScale(1, 1)
    ov.BackgroundTransparency = 1
    ov.Image = "rbxassetid://6372755229"
    ov.ImageTransparency = 0.84
    ov.ScaleType = Enum.ScaleType.Tile
    ov.TileSize = UDim2.fromOffset(22, 22)
    ov.ZIndex = parent.ZIndex
    ov.Parent = parent
end

local function addGloss(parent)
    local gl = Instance.new("Frame")
    gl.Name = "TopGloss"
    gl.Size = UDim2.fromScale(1, 0.26)
    gl.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    gl.BackgroundTransparency = 0.82
    gl.BorderSizePixel = 0
    gl.ZIndex = parent.ZIndex
    gl.Parent = parent
    addCorner(gl, 5)
end

local function addGrad(parent, topCol, botCol, isRainbow)
    local g = Instance.new("UIGradient")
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
        g.Rotation = 90
        g.Color = ColorSequence.new(topCol, botCol)
    end
    g.Parent = parent
end

local function makeEl(cls, name, x, y, w, h, z)
    local el = Instance.new(cls)
    el.Name = name
    el.Position = UDim2.fromScale(x, y)
    el.Size = UDim2.fromScale(w, h)
    el.BorderSizePixel = 0
    el.ZIndex = z
    el.Parent = root
    return el
end

do
  local f = makeEl("Frame", "store_modal_frame", 0.04286, 0.04167, 0.91429, 0.91667, 10)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 6)
  addStroke(f, Color3.fromRGB(20, 11, 6), 4, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(104, 58, 27), Color3.fromRGB(69, 36, 14), false)
  addStudOverlay(f)
  f:SetAttribute("Pattern", "studs")
end
do
  local f = makeEl("Frame", "store_header", 0.05000, 0.05278, 0.90000, 0.09167, 11)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 6)
  addStroke(f, Color3.fromRGB(20, 11, 6), 4, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(255, 207, 43), Color3.fromRGB(239, 130, 10), false)
  addStudOverlay(f)
  f:SetAttribute("Pattern", "studs")
end
do
  local ic = makeEl("ImageLabel", "header_basket", 0.05536, 0.05556, 0.05536, 0.08611, 12)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "shop_basket")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_03_header_basket.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(239, 32, 44)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
  ic:SetAttribute("Anim", "bob")
end
do
  local t = makeEl("TextLabel", "header_title", 0.11786, 0.07500, 0.19643, 0.05556, 13)
  t.BackgroundTransparency = 1
  t.Text = "Store"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local b = makeEl("TextButton", "tab_seeds", 0.44286, 0.06528, 0.13214, 0.06667, 14)
  b.BackgroundColor3 = Color3.fromRGB(255,255,255)
  b.AutoButtonColor = false
  b.Text = "Seeds"
  b.Font = Enum.Font.FredokaOne
  b.TextColor3 = Color3.fromRGB(255, 255, 255)
  b.TextScaled = true
  addCorner(b, 6)
  addStroke(b, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(b, Color3.fromRGB(212, 84, 255), Color3.fromRGB(141, 30, 212), false)
  addGloss(b)
  local pad = Instance.new("UIPadding", b)
  pad.PaddingLeft = UDim.new(0, 6); pad.PaddingRight = UDim.new(0, 6); pad.PaddingTop = UDim.new(0, 4); pad.PaddingBottom = UDim.new(0, 4)
  b:SetAttribute("Anim", "hover")
end
do
  local b = makeEl("TextButton", "tab_gears", 0.58214, 0.06528, 0.13214, 0.06667, 15)
  b.BackgroundColor3 = Color3.fromRGB(255,255,255)
  b.AutoButtonColor = false
  b.Text = "Gears"
  b.Font = Enum.Font.FredokaOne
  b.TextColor3 = Color3.fromRGB(255, 255, 255)
  b.TextScaled = true
  addCorner(b, 6)
  addStroke(b, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(b, Color3.fromRGB(56, 200, 255), Color3.fromRGB(18, 120, 220), false)
  addGloss(b)
  local pad = Instance.new("UIPadding", b)
  pad.PaddingLeft = UDim.new(0, 6); pad.PaddingRight = UDim.new(0, 6); pad.PaddingTop = UDim.new(0, 4); pad.PaddingBottom = UDim.new(0, 4)
  b:SetAttribute("Anim", "hover")
end
do
  local b = makeEl("TextButton", "tab_sheckles", 0.72143, 0.06528, 0.16607, 0.06667, 16)
  b.BackgroundColor3 = Color3.fromRGB(255,255,255)
  b.AutoButtonColor = false
  b.Text = "Sheckles"
  b.Font = Enum.Font.FredokaOne
  b.TextColor3 = Color3.fromRGB(255, 255, 255)
  b.TextScaled = true
  addCorner(b, 6)
  addStroke(b, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(b, Color3.fromRGB(255, 210, 43), Color3.fromRGB(232, 120, 8), false)
  addGloss(b)
  local pad = Instance.new("UIPadding", b)
  pad.PaddingLeft = UDim.new(0, 6); pad.PaddingRight = UDim.new(0, 6); pad.PaddingTop = UDim.new(0, 4); pad.PaddingBottom = UDim.new(0, 4)
  b:SetAttribute("Anim", "hover")
end
do
  local b = makeEl("TextButton", "btn_close", 0.89464, 0.06528, 0.04643, 0.06667, 17)
  b.BackgroundColor3 = Color3.fromRGB(255,255,255)
  b.AutoButtonColor = false
  b.Text = "X"
  b.Font = Enum.Font.FredokaOne
  b.TextColor3 = Color3.fromRGB(255, 255, 255)
  b.TextScaled = true
  addCorner(b, 6)
  addStroke(b, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(b, Color3.fromRGB(255, 61, 50), Color3.fromRGB(185, 28, 28), false)
  addGloss(b)
  local pad = Instance.new("UIPadding", b)
  pad.PaddingLeft = UDim.new(0, 6); pad.PaddingRight = UDim.new(0, 6); pad.PaddingTop = UDim.new(0, 4); pad.PaddingBottom = UDim.new(0, 4)
  b:SetAttribute("Anim", "hover")
end
do
  local f = makeEl("Frame", "inner_tray", 0.05893, 0.15556, 0.88214, 0.78611, 18)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 6)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(86, 46, 20), Color3.fromRGB(61, 30, 11), false)
  addStudOverlay(f)
  f:SetAttribute("Pattern", "studs")
end
do
  local f = makeEl("Frame", "sec_luck_bg", 0.06786, 0.17222, 0.85714, 0.07222, 19)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 5)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(210, 255, 43), Color3.fromRGB(111, 212, 0), false)
  addStudOverlay(f)
  f:SetAttribute("Pattern", "studs")
end
do
  local t = makeEl("TextLabel", "sec_luck_title", 0.08214, 0.19167, 0.32143, 0.04444, 20)
  t.BackgroundTransparency = 1
  t.Text = "Server Luck"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local f = makeEl("Frame", "luck_grid_bg", 0.06786, 0.25556, 0.85714, 0.33333, 21)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(66, 33, 14), Color3.fromRGB(45, 22, 9), false)
  addStudOverlay(f)
  f:SetAttribute("Pattern", "studs")
end
do
  local f = makeEl("Frame", "card_luck_1", 0.07679, 0.26806, 0.41429, 0.15000, 22)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 5)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(207, 255, 46), Color3.fromRGB(75, 196, 0), false)
  addStudOverlay(f)
  f:SetAttribute("Pattern", "studs")
end
do
  local f = makeEl("Frame", "ibox_luck_1", 0.08571, 0.28194, 0.07857, 0.12222, 23)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(26, 12, 6), Color3.fromRGB(11, 5, 3), false)
end
do
  local ic = makeEl("ImageLabel", "clover_luck_1", 0.08929, 0.28750, 0.07143, 0.11111, 24)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "lucky_clover")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_15_clover_luck_1.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(72, 245, 38)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
  ic:SetAttribute("Anim", "bob")
end
do
  local t = makeEl("TextLabel", "title_luck_1", 0.17321, 0.28750, 0.31071, 0.03611, 25)
  t.BackgroundTransparency = 1
  t.Text = "Server Luck"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "dur_luck_1", 0.17321, 0.33472, 0.14286, 0.02500, 26)
  t.BackgroundTransparency = 1
  t.Text = "(10 mins)"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "mult_luck_1", 0.17321, 0.37083, 0.14286, 0.03056, 27)
  t.BackgroundTransparency = 1
  t.Text = "1x > 2x"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local b = makeEl("TextButton", "btn_buy_luck_1", 0.35357, 0.34028, 0.12679, 0.06111, 28)
  b.BackgroundColor3 = Color3.fromRGB(255,255,255)
  b.AutoButtonColor = false
  b.Text = "R$ 500"
  b.Font = Enum.Font.FredokaOne
  b.TextColor3 = Color3.fromRGB(255, 255, 255)
  b.TextScaled = true
  addCorner(b, 5)
  addStroke(b, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(b, Color3.fromRGB(255, 224, 51), Color3.fromRGB(239, 134, 8), false)
  addGloss(b)
  local pad = Instance.new("UIPadding", b)
  pad.PaddingLeft = UDim.new(0, 6); pad.PaddingRight = UDim.new(0, 6); pad.PaddingTop = UDim.new(0, 4); pad.PaddingBottom = UDim.new(0, 4)
  b:SetAttribute("Anim", "pulse")
end
do
  local f = makeEl("Frame", "card_luck_2", 0.50179, 0.26806, 0.41429, 0.15000, 29)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 5)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(255, 226, 43), Color3.fromRGB(245, 124, 8), false)
  addStudOverlay(f)
  f:SetAttribute("Pattern", "studs")
end
do
  local f = makeEl("Frame", "ibox_luck_2", 0.51071, 0.28194, 0.07857, 0.12222, 30)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(26, 12, 6), Color3.fromRGB(11, 5, 3), false)
end
do
  local ic = makeEl("ImageLabel", "clover_luck_2", 0.51429, 0.28750, 0.07143, 0.11111, 31)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "lucky_clover")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_22_clover_luck_2.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(72, 245, 38)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
  ic:SetAttribute("Anim", "bob")
end
do
  local t = makeEl("TextLabel", "title_luck_2", 0.59821, 0.28750, 0.31071, 0.03611, 32)
  t.BackgroundTransparency = 1
  t.Text = "Gold Server Luck"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "dur_luck_2", 0.59821, 0.33472, 0.14286, 0.02500, 33)
  t.BackgroundTransparency = 1
  t.Text = "(10 mins)"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "mult_luck_2", 0.59821, 0.37083, 0.14286, 0.03056, 34)
  t.BackgroundTransparency = 1
  t.Text = "1x > 4x"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local b = makeEl("TextButton", "btn_buy_luck_2", 0.77857, 0.34028, 0.12679, 0.06111, 35)
  b.BackgroundColor3 = Color3.fromRGB(255,255,255)
  b.AutoButtonColor = false
  b.Text = "R$ 500"
  b.Font = Enum.Font.FredokaOne
  b.TextColor3 = Color3.fromRGB(255, 255, 255)
  b.TextScaled = true
  addCorner(b, 5)
  addStroke(b, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(b, Color3.fromRGB(194, 255, 43), Color3.fromRGB(69, 191, 0), false)
  addGloss(b)
  local pad = Instance.new("UIPadding", b)
  pad.PaddingLeft = UDim.new(0, 6); pad.PaddingRight = UDim.new(0, 6); pad.PaddingTop = UDim.new(0, 4); pad.PaddingBottom = UDim.new(0, 4)
  b:SetAttribute("Anim", "pulse")
end
do
  local f = makeEl("Frame", "card_luck_3", 0.07679, 0.42917, 0.41429, 0.15000, 36)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 5)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(224, 68, 255), Color3.fromRGB(124, 26, 212), false)
  addStudOverlay(f)
  f:SetAttribute("Pattern", "studs")
end
do
  local f = makeEl("Frame", "ibox_luck_3", 0.08571, 0.44306, 0.07857, 0.12222, 37)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(26, 12, 6), Color3.fromRGB(11, 5, 3), false)
end
do
  local ic = makeEl("ImageLabel", "clover_luck_3", 0.08929, 0.44861, 0.07143, 0.11111, 38)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "lucky_clover")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_29_clover_luck_3.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(72, 245, 38)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
  ic:SetAttribute("Anim", "bob")
end
do
  local t = makeEl("TextLabel", "title_luck_3", 0.17321, 0.44861, 0.31071, 0.03611, 39)
  t.BackgroundTransparency = 1
  t.Text = "Void Server Luck"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "dur_luck_3", 0.17321, 0.49583, 0.14286, 0.02500, 40)
  t.BackgroundTransparency = 1
  t.Text = "(10 mins)"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "mult_luck_3", 0.17321, 0.53194, 0.14286, 0.03056, 41)
  t.BackgroundTransparency = 1
  t.Text = "1x > 6x"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local b = makeEl("TextButton", "btn_buy_luck_3", 0.35357, 0.50139, 0.12679, 0.06111, 42)
  b.BackgroundColor3 = Color3.fromRGB(255,255,255)
  b.AutoButtonColor = false
  b.Text = "R$ 500"
  b.Font = Enum.Font.FredokaOne
  b.TextColor3 = Color3.fromRGB(255, 255, 255)
  b.TextScaled = true
  addCorner(b, 5)
  addStroke(b, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(b, Color3.fromRGB(194, 255, 43), Color3.fromRGB(69, 191, 0), false)
  addGloss(b)
  local pad = Instance.new("UIPadding", b)
  pad.PaddingLeft = UDim.new(0, 6); pad.PaddingRight = UDim.new(0, 6); pad.PaddingTop = UDim.new(0, 4); pad.PaddingBottom = UDim.new(0, 4)
  b:SetAttribute("Anim", "pulse")
end
do
  local f = makeEl("Frame", "card_luck_4", 0.50179, 0.42917, 0.41429, 0.15000, 43)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 5)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(255, 42, 120), Color3.fromRGB(0, 232, 255), true)
  f:SetAttribute("Pattern", "rainbow")
  f:SetAttribute("Anim", "rainbow")
end
do
  local f = makeEl("Frame", "ibox_luck_4", 0.51071, 0.44306, 0.07857, 0.12222, 44)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(26, 12, 6), Color3.fromRGB(11, 5, 3), false)
end
do
  local ic = makeEl("ImageLabel", "clover_luck_4", 0.51429, 0.44861, 0.07143, 0.11111, 45)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "lucky_clover")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_36_clover_luck_4.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(72, 245, 38)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
  ic:SetAttribute("Anim", "bob")
end
do
  local t = makeEl("TextLabel", "title_luck_4", 0.59821, 0.44861, 0.31071, 0.03611, 46)
  t.BackgroundTransparency = 1
  t.Text = "Rainbow Server Luck"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "dur_luck_4", 0.59821, 0.49583, 0.14286, 0.02500, 47)
  t.BackgroundTransparency = 1
  t.Text = "(10 mins)"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "mult_luck_4", 0.59821, 0.53194, 0.14286, 0.03056, 48)
  t.BackgroundTransparency = 1
  t.Text = "1x > 8x"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local b = makeEl("TextButton", "btn_buy_luck_4", 0.77857, 0.50139, 0.12679, 0.06111, 49)
  b.BackgroundColor3 = Color3.fromRGB(255,255,255)
  b.AutoButtonColor = false
  b.Text = "R$ 500"
  b.Font = Enum.Font.FredokaOne
  b.TextColor3 = Color3.fromRGB(255, 255, 255)
  b.TextScaled = true
  addCorner(b, 5)
  addStroke(b, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(b, Color3.fromRGB(194, 255, 43), Color3.fromRGB(69, 191, 0), false)
  addGloss(b)
  local pad = Instance.new("UIPadding", b)
  pad.PaddingLeft = UDim.new(0, 6); pad.PaddingRight = UDim.new(0, 6); pad.PaddingTop = UDim.new(0, 4); pad.PaddingBottom = UDim.new(0, 4)
  b:SetAttribute("Anim", "pulse")
end
do
  local f = makeEl("Frame", "sec_seeds_bg", 0.06786, 0.60556, 0.85714, 0.07222, 50)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 5)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(224, 68, 255), Color3.fromRGB(155, 20, 212), false)
  addStudOverlay(f)
  f:SetAttribute("Pattern", "studs")
end
do
  local t = makeEl("TextLabel", "sec_seeds_title", 0.08214, 0.62500, 0.21429, 0.04444, 51)
  t.BackgroundTransparency = 1
  t.Text = "Seeds"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local f = makeEl("Frame", "seeds_grid_bg", 0.06786, 0.68889, 0.85714, 0.16944, 52)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(66, 33, 14), Color3.fromRGB(45, 22, 9), false)
  addStudOverlay(f)
  f:SetAttribute("Pattern", "studs")
end
do
  local f = makeEl("Frame", "card_seed_secret", 0.07679, 0.70000, 0.41429, 0.14722, 53)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 5)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(60, 62, 71), Color3.fromRGB(23, 24, 31), false)
  local st = Instance.new("TextLabel")
  st.Name = "SubTag"
  st.Position = UDim2.fromScale(0.62, 0.08)
  st.Size = UDim2.fromScale(0.34, 0.30)
  st.BackgroundTransparency = 1
  st.Text = "Secret"
  st.Font = Enum.Font.FredokaOne
  st.TextColor3 = Color3.fromRGB(255, 255, 255)
  st.TextScaled = true
  st.TextXAlignment = Enum.TextXAlignment.Right
  st.ZIndex = 54
  st.Parent = f
  addStroke(st, Color3.fromRGB(16,8,4), 2)
end
do
  local f = makeEl("Frame", "ibox_seed_secret", 0.08571, 0.71389, 0.07679, 0.11944, 54)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(20, 11, 6), Color3.fromRGB(8, 4, 2), false)
end
do
  local ic = makeEl("ImageLabel", "clover_seed_secret", 0.08929, 0.71944, 0.06964, 0.10833, 55)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "lucky_clover")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_46_clover_seed_secret.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(72, 245, 38)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
  ic:SetAttribute("Anim", "bob")
end
do
  local t = makeEl("TextLabel", "title_seed_secret", 0.17321, 0.71944, 0.19643, 0.03611, 56)
  t.BackgroundTransparency = 1
  t.Text = "Seed Name"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local b = makeEl("TextButton", "btn_buy_seed_secret", 0.35357, 0.76944, 0.12679, 0.06111, 57)
  b.BackgroundColor3 = Color3.fromRGB(255,255,255)
  b.AutoButtonColor = false
  b.Text = "R$ 500"
  b.Font = Enum.Font.FredokaOne
  b.TextColor3 = Color3.fromRGB(255, 255, 255)
  b.TextScaled = true
  addCorner(b, 5)
  addStroke(b, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(b, Color3.fromRGB(255, 224, 51), Color3.fromRGB(239, 134, 8), false)
  addGloss(b)
  local pad = Instance.new("UIPadding", b)
  pad.PaddingLeft = UDim.new(0, 6); pad.PaddingRight = UDim.new(0, 6); pad.PaddingTop = UDim.new(0, 4); pad.PaddingBottom = UDim.new(0, 4)
  b:SetAttribute("Anim", "pulse")
end
do
  local f = makeEl("Frame", "card_seed_god", 0.50179, 0.70000, 0.41429, 0.14722, 58)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 5)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(60, 62, 71), Color3.fromRGB(23, 24, 31), false)
  local st = Instance.new("TextLabel")
  st.Name = "SubTag"
  st.Position = UDim2.fromScale(0.62, 0.08)
  st.Size = UDim2.fromScale(0.34, 0.30)
  st.BackgroundTransparency = 1
  st.Text = "God"
  st.Font = Enum.Font.FredokaOne
  st.TextColor3 = Color3.fromRGB(255, 255, 255)
  st.TextScaled = true
  st.TextXAlignment = Enum.TextXAlignment.Right
  st.ZIndex = 59
  st.Parent = f
  addStroke(st, Color3.fromRGB(16,8,4), 2)
end
do
  local f = makeEl("Frame", "ibox_seed_god", 0.51071, 0.71389, 0.07679, 0.11944, 59)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(20, 11, 6), Color3.fromRGB(8, 4, 2), false)
end
do
  local ic = makeEl("ImageLabel", "clover_seed_god", 0.51429, 0.71944, 0.06964, 0.10833, 60)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "lucky_clover")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_51_clover_seed_god.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(72, 245, 38)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
  ic:SetAttribute("Anim", "bob")
end
do
  local t = makeEl("TextLabel", "title_seed_god", 0.59821, 0.71944, 0.19643, 0.03611, 61)
  t.BackgroundTransparency = 1
  t.Text = "Seed Name"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "sub_seed_god", 0.59821, 0.80278, 0.14286, 0.02778, 62)
  t.BackgroundTransparency = 1
  t.Text = "1x Seed"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local b = makeEl("TextButton", "btn_buy_seed_god", 0.77857, 0.76944, 0.12679, 0.06111, 63)
  b.BackgroundColor3 = Color3.fromRGB(255,255,255)
  b.AutoButtonColor = false
  b.Text = "R$ 500"
  b.Font = Enum.Font.FredokaOne
  b.TextColor3 = Color3.fromRGB(255, 255, 255)
  b.TextScaled = true
  addCorner(b, 5)
  addStroke(b, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(b, Color3.fromRGB(255, 224, 51), Color3.fromRGB(239, 134, 8), false)
  addGloss(b)
  local pad = Instance.new("UIPadding", b)
  pad.PaddingLeft = UDim.new(0, 6); pad.PaddingRight = UDim.new(0, 6); pad.PaddingTop = UDim.new(0, 4); pad.PaddingBottom = UDim.new(0, 4)
  b:SetAttribute("Anim", "pulse")
end
do
  local f = makeEl("Frame", "sec_gamepasses_bg", 0.06786, 0.86944, 0.85714, 0.06111, 64)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 5)
  addStroke(f, Color3.fromRGB(20, 11, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(255, 226, 43), Color3.fromRGB(242, 146, 10), false)
  addStudOverlay(f)
  f:SetAttribute("Pattern", "studs")
end
do
  local t = makeEl("TextLabel", "sec_gamepasses_title", 0.08214, 0.88611, 0.28571, 0.03611, 65)
  t.BackgroundTransparency = 1
  t.Text = "Gamepasses"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(20, 11, 6), 2.5)
end
do
  local f = makeEl("Frame", "scroll_track", 0.93036, 0.17500, 0.00714, 0.75000, 66)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 3)
  addStroke(f, Color3.fromRGB(20, 11, 6), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(42, 20, 8), Color3.fromRGB(28, 13, 4), false)
end
do
  local f = makeEl("Frame", "scroll_thumb", 0.93036, 0.18889, 0.00714, 0.29167, 67)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 3)
  addStroke(f, Color3.fromRGB(20, 11, 6), 1, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(176, 116, 66), Color3.fromRGB(124, 72, 32), false)
end

local animator = Instance.new("LocalScript")
animator.Name = "UIAnimator"
animator.Source = [[
-- MeshForge Auto-Generated Roblox UI Animator (TweenService + RunService)
local TweenService = game:GetService("TweenService")
local RunService = game:GetService("RunService")
local UserInputService = game:GetService("UserInputService")

local gui = script.Parent
local root = gui:WaitForChild("RootCanvas")
local rootScale = root:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", root)

local events = gui:FindFirstChild("StoreEvents")
if not events then
    events = Instance.new("Folder")
    events.Name = "StoreEvents"
    events.Parent = gui
    local buyEv = Instance.new("BindableEvent")
    buyEv.Name = "PurchaseRequested"
    buyEv.Parent = events
    local tabEv = Instance.new("BindableEvent")
    tabEv.Name = "TabChanged"
    tabEv.Parent = events
end

local isOpen = true
local function setOpen(openState)
    isOpen = openState
    if openState then
        root.Visible = true
        rootScale.Scale = 0.78
        TweenService:Create(rootScale, TweenInfo.new(0.36, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = 1 }):Play()
    else
        local tw = TweenService:Create(rootScale, TweenInfo.new(0.20, Enum.EasingStyle.Quad, Enum.EasingDirection.In), { Scale = 0.80 })
        tw:Play()
        tw.Completed:Connect(function()
            if not isOpen then root.Visible = false end
        end)
    end
end

-- Pop-in entrance when player joins
task.defer(function() setOpen(true) end)

-- Press G to toggle Store open/close in Playtest
UserInputService.InputBegan:Connect(function(input, gp)
    if gp then return end
    if input.KeyCode == Enum.KeyCode.G then
        setOpen(not isOpen)
    end
end)

local rainbows = {}
local bobbers = {}
local pulsers = {}
local tabButtons = {}

for _, obj in ipairs(root:GetDescendants()) do
    local anim = obj:GetAttribute("Anim") or ""
    local pat = obj:GetAttribute("Pattern") or ""

    if pat == "rainbow" or anim == "rainbow" then
        local grad = obj:FindFirstChildOfClass("UIGradient")
        if grad then table.insert(rainbows, grad) end
    end

    if anim == "bob" and (obj:IsA("GuiObject")) then
        table.insert(bobbers, { obj = obj, basePos = obj.Position, phase = #bobbers * 0.85 })
    end

    if obj:IsA("TextButton") then
        local sc = obj:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", obj)
        obj.MouseEnter:Connect(function()
            TweenService:Create(sc, TweenInfo.new(0.14, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = 1.06 }):Play()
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
            table.insert(pulsers, { scale = sc, phase = #pulsers * 0.7 })
        end

        if obj.Name == "btn_close" then
            obj.Activated:Connect(function() setOpen(false) end)
        elseif string.sub(obj.Name, 1, 4) == "tab_" then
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
        elseif string.sub(obj.Name, 1, 8) == "btn_buy_" or obj.Name == "btn_equip_best" or obj.Name == "btn_pickup_all" or obj.Name == "btn_display" then
            local origText = obj.Text
            obj.Activated:Connect(function()
                events.PurchaseRequested:Fire(obj.Name)
                obj.Text = (obj.Name == "btn_equip_best" and "EQUIPPED!")
                    or (obj.Name == "btn_pickup_all" and "CLAIMED!")
                    or (obj.Name == "btn_display" and "SHOWN!")
                    or "BOUGHT!"
                TweenService:Create(sc, TweenInfo.new(0.14, Enum.EasingStyle.Back, Enum.EasingDirection.Out), { Scale = 1.12 }):Play()
                task.delay(0.65, function()
                    obj.Text = origText
                    TweenService:Create(sc, TweenInfo.new(0.15), { Scale = 1.0 }):Play()
                end)
            end)
        end
    elseif obj:IsA("TextBox") and string.find(string.lower(obj.Name), "search") then
        obj:GetPropertyChangedSignal("Text"):Connect(function()
            local q = string.lower(obj.Text or "")
            for _, child in ipairs(root:GetChildren()) do
                if string.sub(child.Name, 1, 5) == "slot_" or string.sub(child.Name, 1, 5) == "card_" then
                    local nm = string.lower(child.Name .. " " .. tostring(child:GetAttribute("MeshForgePreset") or ""))
                    child.Visible = (q == "" or string.find(nm, q, 1, true) ~= nil)
                end
            end
        end)
    end
end

local t = 0
RunService.RenderStepped:Connect(function(dt)
    t += dt
    for _, grad in ipairs(rainbows) do
        local u = (t * 0.45) % 1
        grad.Offset = Vector2.new((u * 2) - 1, 0)
    end
    for _, b in ipairs(bobbers) do
        local dy = math.sin(t * 2.8 + b.phase) * 0.006
        b.obj.Position = UDim2.new(b.basePos.X.Scale, b.basePos.X.Offset, b.basePos.Y.Scale + dy, b.basePos.Y.Offset)
        b.obj.Rotation = math.sin(t * 2.0 + b.phase) * 3.5
    end
    for _, p in ipairs(pulsers) do
        local s = 1.0 + math.max(0, math.sin(t * 2.4 + p.phase)) * 0.025
        if p.scale.Scale >= 0.99 and p.scale.Scale <= 1.04 then
            p.scale.Scale = s
        end
    end
end)
]]
animator.Parent = gui

pcall(function() ChangeHistoryService:SetWaypoint("After MeshForge UI Import") end)
print("[MeshForge] Imported animated UI -> StarterGui." .. GUI_NAME .. " (Press Play & tap G to toggle!)")
