-- =====================================================================
-- MeshForge 1-Click Responsive Roblox Studio UI Importer (Zero-Slop)
-- UI: Anime Emerald Inventory (1024x600) | Press Play (F5) & tap G to toggle animations!
-- =====================================================================
local StarterGui = game:GetService("StarterGui")
local ChangeHistoryService = game:GetService("ChangeHistoryService")
pcall(function() ChangeHistoryService:SetWaypoint("Before MeshForge UI Import") end)

local GUI_NAME = "Anime Emerald Inventory"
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
root.BackgroundColor3 = Color3.fromRGB(7, 31, 7)
root.BackgroundTransparency = 1
root.BorderSizePixel = 0
root.Parent = gui

local aspect = Instance.new("UIAspectRatioConstraint")
aspect.AspectRatio = 1.7067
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
  local f = makeEl("Frame", "back_neon_edge", 0.07031, 0.90000, 0.44922, 0.04667, 10)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(6, 22, 6), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(62, 240, 30), Color3.fromRGB(30, 184, 16), false)
end
do
  local f = makeEl("Frame", "back_dark_slab", 0.06641, 0.89000, 0.46875, 0.04333, 11)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(7, 12, 7), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(7, 12, 7), Color3.fromRGB(3, 6, 3), false)
end
do
  local f = makeEl("Frame", "main_window", 0.05469, 0.11333, 0.88086, 0.79333, 12)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 8)
  addStroke(f, Color3.fromRGB(70, 245, 36), 4, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(20, 84, 16), Color3.fromRGB(7, 32, 7), false)
  f:SetAttribute("Pattern", "halftone")
end
do
  local f = makeEl("Frame", "anime_ribbon", 0.02539, 0.06000, 0.39844, 0.12000, 13)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(6, 22, 6), 4, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(246, 255, 40), Color3.fromRGB(46, 232, 24), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local t = makeEl("TextLabel", "anime_title", 0.13281, 0.09000, 0.23438, 0.07000, 14)
  t.BackgroundTransparency = 1
  t.Text = "ANIME"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(6, 22, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "ribbon_sparkle", 0.41406, 0.03667, 0.04688, 0.08000, 15)
  t.BackgroundTransparency = 1
  t.Text = "✦"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(30, 58, 95), 2.5)
end
do
  local t = makeEl("TextLabel", "ico_money", 0.47070, 0.13667, 0.02930, 0.05333, 16)
  t.BackgroundTransparency = 1
  t.Text = "$"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(6, 22, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "ico_lock", 0.50586, 0.13667, 0.03320, 0.05333, 17)
  t.BackgroundTransparency = 1
  t.Text = "🔒"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(255, 255, 255)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(6, 22, 6), 2.5)
end
do
  local tb = makeEl("TextBox", "search_box", 0.55273, 0.13000, 0.27344, 0.06667, 18)
  tb.BackgroundColor3 = Color3.fromRGB(8, 34, 8)
  tb.PlaceholderText = "Search......"
  tb.Text = ""
  tb.Font = Enum.Font.FredokaOne
  tb.TextColor3 = Color3.fromRGB(235, 255, 235)
  tb.PlaceholderColor3 = Color3.fromRGB(116, 156, 116)
  tb.TextScaled = true
  tb.TextXAlignment = Enum.TextXAlignment.Left
  tb.ClearTextOnFocus = false
  addCorner(tb, 4)
  addStroke(tb, Color3.fromRGB(40, 136, 30), 2, Enum.ApplyStrokeMode.Border)
  local pad = Instance.new("UIPadding", tb)
  pad.PaddingLeft = UDim.new(0, 10); pad.PaddingRight = UDim.new(0, 8)
end
do
  local b = makeEl("TextButton", "btn_close", 0.89258, 0.04667, 0.07422, 0.10333, 19)
  b.BackgroundColor3 = Color3.fromRGB(255,255,255)
  b.AutoButtonColor = false
  b.Text = "X"
  b.Font = Enum.Font.FredokaOne
  b.TextColor3 = Color3.fromRGB(255, 255, 255)
  b.TextScaled = true
  addCorner(b, 4)
  addStroke(b, Color3.fromRGB(20, 4, 10), 3, Enum.ApplyStrokeMode.Border)
  addGrad(b, Color3.fromRGB(255, 42, 84), Color3.fromRGB(196, 13, 46), false)
  addGloss(b)
  local pad = Instance.new("UIPadding", b)
  pad.PaddingLeft = UDim.new(0, 6); pad.PaddingRight = UDim.new(0, 6); pad.PaddingTop = UDim.new(0, 4); pad.PaddingBottom = UDim.new(0, 4)
  b:SetAttribute("Anim", "hover")
end
do
  local f = makeEl("Frame", "inspect_box", 0.07227, 0.22333, 0.25977, 0.57667, 20)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 8)
  addStroke(f, Color3.fromRGB(36, 134, 26), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(8, 36, 8), Color3.fromRGB(4, 18, 4), false)
end
do
  local ic = makeEl("ImageLabel", "inspect_3d", 0.10156, 0.23333, 0.20117, 0.25333, 21)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "armory_263")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_12_inspect_3d.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
  ic:SetAttribute("Anim", "bob")
end
do
  local t = makeEl("TextLabel", "stat_l_0", 0.08984, 0.49333, 0.12695, 0.03333, 22)
  t.BackgroundTransparency = 1
  t.Text = "Attack"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(242, 255, 242)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(6, 22, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "stat_v_0", 0.23633, 0.49333, 0.08398, 0.03333, 23)
  t.BackgroundTransparency = 1
  t.Text = "9,420"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(216, 255, 102)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(6, 22, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "stat_l_1", 0.08984, 0.53333, 0.12695, 0.03333, 24)
  t.BackgroundTransparency = 1
  t.Text = "Power"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(242, 255, 242)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(6, 22, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "stat_v_1", 0.23633, 0.53333, 0.08398, 0.03333, 25)
  t.BackgroundTransparency = 1
  t.Text = "S+"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(216, 255, 102)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(6, 22, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "stat_l_2", 0.08984, 0.57333, 0.12695, 0.03333, 26)
  t.BackgroundTransparency = 1
  t.Text = "Speed"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(242, 255, 242)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(6, 22, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "stat_v_2", 0.23633, 0.57333, 0.08398, 0.03333, 27)
  t.BackgroundTransparency = 1
  t.Text = "185"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(216, 255, 102)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(6, 22, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "stat_l_3", 0.08984, 0.61333, 0.12695, 0.03333, 28)
  t.BackgroundTransparency = 1
  t.Text = "Crit"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(242, 255, 242)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(6, 22, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "stat_v_3", 0.23633, 0.61333, 0.08398, 0.03333, 29)
  t.BackgroundTransparency = 1
  t.Text = "42%"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(216, 255, 102)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(6, 22, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "stat_l_4", 0.08984, 0.65333, 0.12695, 0.03333, 30)
  t.BackgroundTransparency = 1
  t.Text = "Luck"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(242, 255, 242)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(6, 22, 6), 2.5)
end
do
  local t = makeEl("TextLabel", "stat_v_4", 0.23633, 0.65333, 0.08398, 0.03333, 31)
  t.BackgroundTransparency = 1
  t.Text = "2.5x"
  t.Font = Enum.Font.FredokaOne
  t.TextColor3 = Color3.fromRGB(216, 255, 102)
  t.TextScaled = true
  t.TextXAlignment = Enum.TextXAlignment.Left
  addStroke(t, Color3.fromRGB(6, 22, 6), 2.5)
end
do
  local b = makeEl("TextButton", "btn_display", 0.12109, 0.70667, 0.16211, 0.07333, 32)
  b.BackgroundColor3 = Color3.fromRGB(255,255,255)
  b.AutoButtonColor = false
  b.Text = "Display"
  b.Font = Enum.Font.FredokaOne
  b.TextColor3 = Color3.fromRGB(255, 255, 255)
  b.TextScaled = true
  addCorner(b, 4)
  addStroke(b, Color3.fromRGB(14, 56, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(b, Color3.fromRGB(238, 255, 40), Color3.fromRGB(98, 226, 16), false)
  addGloss(b)
  local pad = Instance.new("UIPadding", b)
  pad.PaddingLeft = UDim.new(0, 6); pad.PaddingRight = UDim.new(0, 6); pad.PaddingTop = UDim.new(0, 4); pad.PaddingBottom = UDim.new(0, 4)
  b:SetAttribute("Anim", "pulse")
end
do
  local f = makeEl("Frame", "inv_counter", 0.07227, 0.81667, 0.25977, 0.06667, 33)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 8)
  addStroke(f, Color3.fromRGB(34, 120, 24), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(8, 34, 8), Color3.fromRGB(4, 17, 4), false)
  local lbl = Instance.new("TextLabel", f)
  lbl.Name = "Label"
  lbl.Position = UDim2.fromScale(0.05, 0.14)
  lbl.Size = UDim2.fromScale(0.90, 0.72)
  lbl.BackgroundTransparency = 1
  lbl.Text = "Inventory: 15/75"
  lbl.Font = Enum.Font.FredokaOne
  lbl.TextColor3 = Color3.fromRGB(255, 255, 255)
  lbl.TextScaled = true
  lbl.TextXAlignment = Enum.TextXAlignment.Left
  lbl.ZIndex = 34
  addStroke(lbl, Color3.fromRGB(16,8,4), 2)
end
do
  local f = makeEl("Frame", "grid_tray", 0.34766, 0.22333, 0.57031, 0.57667, 34)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 8)
  addStroke(f, Color3.fromRGB(28, 110, 20), 3, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(4, 19, 4), Color3.fromRGB(2, 9, 2), false)
end
do
  local f = makeEl("Frame", "slot_01", 0.36133, 0.24000, 0.09961, 0.14667, 35)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local ic = makeEl("ImageLabel", "slot_ic_01", 0.37109, 0.24833, 0.08008, 0.13000, 36)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "armory_263")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_27_slot_ic_01.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
end
do
  local f = makeEl("Frame", "slot_02", 0.47070, 0.24000, 0.09961, 0.14667, 37)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local ic = makeEl("ImageLabel", "slot_ic_02", 0.48047, 0.24833, 0.08008, 0.13000, 38)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "armory_56")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_29_slot_ic_02.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
end
do
  local f = makeEl("Frame", "slot_03", 0.58008, 0.24000, 0.09961, 0.14667, 39)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local ic = makeEl("ImageLabel", "slot_ic_03", 0.58984, 0.24833, 0.08008, 0.13000, 40)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "armory_78")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_31_slot_ic_03.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
end
do
  local f = makeEl("Frame", "slot_04", 0.68945, 0.24000, 0.09961, 0.14667, 41)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local ic = makeEl("ImageLabel", "slot_ic_04", 0.69922, 0.24833, 0.08008, 0.13000, 42)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "armory_35")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_33_slot_ic_04.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
end
do
  local f = makeEl("Frame", "slot_05", 0.79883, 0.24000, 0.09961, 0.14667, 43)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local ic = makeEl("ImageLabel", "slot_ic_05", 0.80859, 0.24833, 0.08008, 0.13000, 44)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "armory_43")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_35_slot_ic_05.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
end
do
  local f = makeEl("Frame", "slot_06", 0.36133, 0.40333, 0.09961, 0.14667, 45)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local ic = makeEl("ImageLabel", "slot_ic_06", 0.37109, 0.41167, 0.08008, 0.13000, 46)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "armory_33")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_37_slot_ic_06.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
end
do
  local f = makeEl("Frame", "slot_07", 0.47070, 0.40333, 0.09961, 0.14667, 47)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local ic = makeEl("ImageLabel", "slot_ic_07", 0.48047, 0.41167, 0.08008, 0.13000, 48)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "armory_41")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_39_slot_ic_07.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
end
do
  local f = makeEl("Frame", "slot_08", 0.58008, 0.40333, 0.09961, 0.14667, 49)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local ic = makeEl("ImageLabel", "slot_ic_08", 0.58984, 0.41167, 0.08008, 0.13000, 50)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "armory_75")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_41_slot_ic_08.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
end
do
  local f = makeEl("Frame", "slot_09", 0.68945, 0.40333, 0.09961, 0.14667, 51)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local ic = makeEl("ImageLabel", "slot_ic_09", 0.69922, 0.41167, 0.08008, 0.13000, 52)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "armory_345")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_43_slot_ic_09.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
end
do
  local f = makeEl("Frame", "slot_10", 0.79883, 0.40333, 0.09961, 0.14667, 53)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local ic = makeEl("ImageLabel", "slot_ic_10", 0.80859, 0.41167, 0.08008, 0.13000, 54)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "armory_342")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_45_slot_ic_10.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
end
do
  local f = makeEl("Frame", "slot_11", 0.36133, 0.56667, 0.09961, 0.14667, 55)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local ic = makeEl("ImageLabel", "slot_ic_11", 0.37109, 0.57500, 0.08008, 0.13000, 56)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "armory_212")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_47_slot_ic_11.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
end
do
  local f = makeEl("Frame", "slot_12", 0.47070, 0.56667, 0.09961, 0.14667, 57)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local ic = makeEl("ImageLabel", "slot_ic_12", 0.48047, 0.57500, 0.08008, 0.13000, 58)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "armory_218")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_49_slot_ic_12.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
end
do
  local f = makeEl("Frame", "slot_13", 0.58008, 0.56667, 0.09961, 0.14667, 59)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local ic = makeEl("ImageLabel", "slot_ic_13", 0.58984, 0.57500, 0.08008, 0.13000, 60)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "armory_134")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_51_slot_ic_13.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
end
do
  local f = makeEl("Frame", "slot_14", 0.68945, 0.56667, 0.09961, 0.14667, 61)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local ic = makeEl("ImageLabel", "slot_ic_14", 0.69922, 0.57500, 0.08008, 0.13000, 62)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "armory_390")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_53_slot_ic_14.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
end
do
  local f = makeEl("Frame", "slot_15", 0.79883, 0.56667, 0.09961, 0.14667, 63)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 4)
  addStroke(f, Color3.fromRGB(88, 245, 44), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(216, 246, 58), Color3.fromRGB(30, 150, 22), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local ic = makeEl("ImageLabel", "slot_ic_15", 0.80859, 0.57500, 0.08008, 0.13000, 64)
  ic.BackgroundTransparency = 1
  ic.ScaleType = Enum.ScaleType.Fit
  ic:SetAttribute("MeshForgePreset", "pixel_cannon")
  ic:SetAttribute("MeshForgeIconFile", "icons/layer_55_slot_ic_15.png")
  ic.Image = ""
  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!
  local dot = Instance.new("Frame", ic)
  dot.Name = "PlaceholderGlow"
  dot.AnchorPoint = Vector2.new(0.5, 0.5)
  dot.Position = UDim2.fromScale(0.5, 0.5)
  dot.Size = UDim2.fromScale(0.72, 0.72)
  dot.BackgroundColor3 = Color3.fromRGB(56, 189, 248)
  dot.BorderSizePixel = 0
  addCorner(dot, 99)
  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)
end
do
  local f = makeEl("Frame", "slot_peek_1", 0.36133, 0.73000, 0.09961, 0.05667, 65)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 3)
  addStroke(f, Color3.fromRGB(56, 152, 32), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(134, 168, 40), Color3.fromRGB(24, 88, 16), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local f = makeEl("Frame", "slot_peek_2", 0.47070, 0.73000, 0.09961, 0.05667, 66)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 3)
  addStroke(f, Color3.fromRGB(56, 152, 32), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(134, 168, 40), Color3.fromRGB(24, 88, 16), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local f = makeEl("Frame", "slot_peek_3", 0.58008, 0.73000, 0.09961, 0.05667, 67)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 3)
  addStroke(f, Color3.fromRGB(56, 152, 32), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(134, 168, 40), Color3.fromRGB(24, 88, 16), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local f = makeEl("Frame", "slot_peek_4", 0.68945, 0.73000, 0.09961, 0.05667, 68)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 3)
  addStroke(f, Color3.fromRGB(56, 152, 32), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(134, 168, 40), Color3.fromRGB(24, 88, 16), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local f = makeEl("Frame", "slot_peek_5", 0.79883, 0.73000, 0.09961, 0.05667, 69)
  f.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(f, 3)
  addStroke(f, Color3.fromRGB(56, 152, 32), 2, Enum.ApplyStrokeMode.Border)
  addGrad(f, Color3.fromRGB(134, 168, 40), Color3.fromRGB(24, 88, 16), false)
  f:SetAttribute("Pattern", "stripes")
end
do
  local b = makeEl("TextButton", "btn_equip_best", 0.55273, 0.81333, 0.17578, 0.07333, 70)
  b.BackgroundColor3 = Color3.fromRGB(255,255,255)
  b.AutoButtonColor = false
  b.Text = "Equip Best"
  b.Font = Enum.Font.FredokaOne
  b.TextColor3 = Color3.fromRGB(255, 255, 255)
  b.TextScaled = true
  addCorner(b, 4)
  addStroke(b, Color3.fromRGB(14, 56, 6), 3, Enum.ApplyStrokeMode.Border)
  addGrad(b, Color3.fromRGB(236, 255, 40), Color3.fromRGB(94, 224, 16), false)
  addGloss(b)
  local pad = Instance.new("UIPadding", b)
  pad.PaddingLeft = UDim.new(0, 6); pad.PaddingRight = UDim.new(0, 6); pad.PaddingTop = UDim.new(0, 4); pad.PaddingBottom = UDim.new(0, 4)
  b:SetAttribute("Anim", "pulse")
end
do
  local b = makeEl("TextButton", "btn_pickup_all", 0.74219, 0.81333, 0.17578, 0.07333, 71)
  b.BackgroundColor3 = Color3.fromRGB(255,255,255)
  b.AutoButtonColor = false
  b.Text = "Pick Up All"
  b.Font = Enum.Font.FredokaOne
  b.TextColor3 = Color3.fromRGB(255, 255, 255)
  b.TextScaled = true
  addCorner(b, 4)
  addStroke(b, Color3.fromRGB(44, 6, 10), 3, Enum.ApplyStrokeMode.Border)
  addGrad(b, Color3.fromRGB(255, 48, 64), Color3.fromRGB(194, 14, 30), false)
  addGloss(b)
  local pad = Instance.new("UIPadding", b)
  pad.PaddingLeft = UDim.new(0, 6); pad.PaddingRight = UDim.new(0, 6); pad.PaddingTop = UDim.new(0, 4); pad.PaddingBottom = UDim.new(0, 4)
  b:SetAttribute("Anim", "hover")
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
