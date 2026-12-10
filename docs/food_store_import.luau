-- =====================================================================
-- MeshForge -> Roblox Responsive UI Transformer (Nested Component Tree)
-- UI: Food Simulator Store (1280x720) | Nodes: 64 (Nested: 48, MaxDepth: 4, Scrolls: 0)
-- Paste in Roblox Studio Command Bar & press Enter -> Press Play (F5) + G!
-- =====================================================================
local StarterGui = game:GetService("StarterGui")
local ChangeHistoryService = game:GetService("ChangeHistoryService")
pcall(function() ChangeHistoryService:SetWaypoint("Before MeshForge UI Transform") end)

local GUI_NAME = "Food Simulator Store"
local existing = StarterGui:FindFirstChild(GUI_NAME)
if existing then existing:Destroy() end

local gui = Instance.new("ScreenGui")
gui.Name = GUI_NAME
gui.ResetOnSpawn = false
gui.IgnoreGuiInset = true
gui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
gui:SetAttribute("IsModal", true)
gui.Parent = StarterGui

local root = Instance.new("Frame")
root.Name = "RootCanvas"
root.AnchorPoint = Vector2.new(0.5, 0.5)
root.Position = UDim2.fromScale(0.5, 0.5)
root.Size = UDim2.fromScale(0.94, 0.94)
root.BackgroundColor3 = Color3.fromRGB(99, 54, 25)
root.BackgroundTransparency = 1
root.BorderSizePixel = 0
root.Parent = gui

Instance.new("UIAspectRatioConstraint", root).AspectRatio = 1.7778
local sizeLim = Instance.new("UISizeConstraint", root)
sizeLim.MinSize = Vector2.new(340, 220)
sizeLim.MaxSize = Vector2.new(1600, 900)
Instance.new("UICorner", root).CornerRadius = UDim.new(0, 10)

local InsertService = game:GetService("InsertService")
local _imgCache = {}
local function resolveImg(raw)
    if not raw or raw == "" then return "" end
    if _imgCache[raw] then return _imgCache[raw] end
    if string.sub(raw, 1, 6) == "decal:" then
        local id = tonumber(string.sub(raw, 7))
        if id then
            local ok, m = pcall(function() return InsertService:LoadAsset(id) end)
            if ok and m then
                local d = m:FindFirstChildOfClass("Decal")
                local tex = d and d.Texture or ""
                m:Destroy()
                _imgCache[raw] = tex
                return tex
            end
        end
        return ""
    end
    if string.match(raw, "^%d+$") then
        local u = "rbxassetid://" .. raw
        _imgCache[raw] = u
        return u
    end
    _imgCache[raw] = raw
    return raw
end

local function addCorner(parent, px)
    if px and px > 0 then
        Instance.new("UICorner", parent).CornerRadius = px >= 99 and UDim.new(0.5, 0) or UDim.new(0, px)
    end
end
local function addInnerRim(parent, rad)
    local rim = Instance.new("Frame", parent)
    rim.Name = "InnerRim"; rim.AnchorPoint = Vector2.new(0.5, 0.5); rim.Position = UDim2.fromScale(0.5, 0.5)
    rim.Size = UDim2.new(1, -5, 1, -5); rim.BackgroundTransparency = 1; rim.BorderSizePixel = 0; rim.ZIndex = parent.ZIndex + 1
    addCorner(rim, math.max(2, (rad or 6) - 2))
    local st = Instance.new("UIStroke", rim)
    st.Color = Color3.fromRGB(255, 255, 255); st.Thickness = 2.2; st.Transparency = 0.12; st.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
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
    ov.Image = "rbxassetid://6372755229"; ov.ImageTransparency = 0.84
    ov.ScaleType = Enum.ScaleType.Tile; ov.TileSize = UDim2.fromOffset(24, 24); ov.ZIndex = parent.ZIndex
end
local function addWatermark(parent, name, url, z)
    local u = resolveImg(url)
    if u == "" then return end
    local wm = Instance.new("ImageLabel", parent)
    wm.Name = name; wm.Position = UDim2.fromScale(-0.02, 0.34); wm.Size = UDim2.fromScale(0.30, 0.78)
    wm.BackgroundTransparency = 1; wm.ScaleType = Enum.ScaleType.Fit; wm.Image = u
    wm.ImageTransparency = 0.52; wm.ImageColor3 = Color3.fromRGB(15, 15, 25); wm.Rotation = -12; wm.ZIndex = z
    Instance.new("UIAspectRatioConstraint", wm).AspectRatio = 1
end
local function addGloss(parent)
    local gl = Instance.new("Frame", parent)
    gl.Name = "TopGloss"; gl.Size = UDim2.fromScale(1, 0.30); gl.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    gl.BackgroundTransparency = 0.80; gl.BorderSizePixel = 0; gl.ZIndex = parent.ZIndex + 1; addCorner(gl, 5)
end
local function addShine(parent)
    local sh = Instance.new("Frame", parent)
    sh.Name = "ShineSweep"; sh.Position = UDim2.fromScale(-0.6, 0); sh.Size = UDim2.fromScale(0.32, 1.4)
    sh.AnchorPoint = Vector2.new(0, 0.15); sh.Rotation = 18; sh.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
    sh.BackgroundTransparency = 0.62; sh.BorderSizePixel = 0; sh.ZIndex = parent.ZIndex + 1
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
local function mkBtn(nm, p, x, y, w, h, z, txt, c1, c2, brd, rad, sw, rb, pat, an)
    local b = makeEl("TextButton", nm, p, x, y, w, h, z)
    b.BackgroundColor3 = Color3.fromRGB(255,255,255); b.AutoButtonColor = false; b.ClipsDescendants = true; b.Text = ""
    addCorner(b, rad); addStroke(b, brd, sw, Enum.ApplyStrokeMode.Border); addGrad(b, c1, c2, rb)
    if pat == "studs" then addStudOverlay(b) end
    addGloss(b); addShine(b); addInnerRim(b, rad)
    local l = makeEl("TextLabel", "Label", b, 0.06, 0.12, 0.88, 0.76, z + 3)
    l.BackgroundTransparency = 1; l.Text = txt; l.Font = Enum.Font.FredokaOne; l.TextColor3 = Color3.fromRGB(255,255,255); l.TextScaled = true
    addStroke(l, Color3.fromRGB(11,18,32), 2.5)
    if an ~= "" then b:SetAttribute("Anim", an) end
    return b
end
local function mkTxt(nm, p, x, y, w, h, z, txt, fg, outc, al, isB, c1, c2, rad, an)
    local t = makeEl("TextLabel", nm, p, x, y, w, h, z)
    t.BackgroundTransparency = isB and 0 or 1; t.Text = txt; t.Font = Enum.Font.FredokaOne
    t.TextColor3 = fg; t.TextScaled = true; t.TextXAlignment = al
    addStroke(t, outc, 2.4)
    if isB then t.BackgroundColor3 = Color3.fromRGB(255,255,255); addCorner(t, rad); addGrad(t, c1, c2, false) end
    if an ~= "" then t:SetAttribute("Anim", an) end
    return t
end
local function mkImg(nm, p, x, y, w, h, z, pr, icf, rawUrl, fc, an)
    local im = makeEl("ImageLabel", nm, p, x, y, w, h, z)
    im.BackgroundTransparency = 1; im.ScaleType = Enum.ScaleType.Fit
    Instance.new("UIAspectRatioConstraint", im).AspectRatio = 1
    im:SetAttribute("MeshForgePreset", pr); im:SetAttribute("MeshForgeIconFile", icf)
    local u = resolveImg(rawUrl)
    im.Image = u
    if u == "" then
        local dot = makeEl("Frame", "IconPlaceholder", im, 0.14, 0.14, 0.72, 0.72, z)
        dot.BackgroundColor3 = fc; addCorner(dot, 99); addStroke(dot, Color3.fromRGB(12,24,8), 2, Enum.ApplyStrokeMode.Border)
    end
    if an ~= "" then im:SetAttribute("Anim", an) end
    return im
end
local function mkBar(nm, p, x, y, w, h, z, pct, acc, brd, rad, txt, fg)
    local b = makeEl("Frame", nm, p, x, y, w, h, z)
    b.BackgroundColor3 = Color3.fromRGB(22, 30, 46); b.ClipsDescendants = true
    b:SetAttribute("MFKind", "bar"); b:SetAttribute("Value", pct)
    addCorner(b, rad); addStroke(b, brd, 3, Enum.ApplyStrokeMode.Border); addInnerRim(b, rad)
    local fl = makeEl("Frame", "Fill", b, 0, 0, pct, 1, z + 1)
    fl.BackgroundColor3 = acc; addCorner(fl, rad); addGloss(fl)
    if txt ~= "" then
        local lb = makeEl("TextLabel", "Label", b, 0.04, 0.1, 0.92, 0.8, z + 2)
        lb.BackgroundTransparency = 1; lb.Text = txt; lb.Font = Enum.Font.FredokaOne; lb.TextColor3 = fg; lb.TextScaled = true; lb.TextXAlignment = Enum.TextXAlignment.Left
        addStroke(lb, Color3.fromRGB(10,12,18), 1.6)
    end
    return b
end
gui:SetAttribute("Asset_cartoon_coin", resolveImg("rbxassetid://83286746841097"))
gui:SetAttribute("Asset_cartoon_sword", resolveImg("rbxassetid://117331635654404"))
gui:SetAttribute("Asset_food_apple", resolveImg("rbxassetid://121482999237760"))
gui:SetAttribute("Asset_food_bananas", resolveImg("rbxassetid://121180156376403"))
gui:SetAttribute("Asset_food_blueberries", resolveImg("rbxassetid://99857770286878"))
gui:SetAttribute("Asset_food_cookie", resolveImg("rbxassetid://134692717516650"))
gui:SetAttribute("Asset_shop_basket", resolveImg("rbxassetid://116783995864384"))

do
  mkBtn("nav_sell", root, 0.14062, 0.03056, 0.21563, 0.07778, 1, "Sell", Color3.fromRGB(106, 230, 30), Color3.fromRGB(24, 168, 10), Color3.fromRGB(11, 18, 32), 10, 4, false, "studs", "hover")
end
do
  mkBtn("nav_base", root, 0.37187, 0.02500, 0.25625, 0.08889, 2, "Base", Color3.fromRGB(12, 126, 194), Color3.fromRGB(8, 78, 138), Color3.fromRGB(11, 18, 32), 10, 4, false, "studs", "hover")
end
do
  mkBtn("nav_buy", root, 0.64375, 0.03056, 0.21563, 0.07778, 3, "Buy", Color3.fromRGB(255, 200, 36), Color3.fromRGB(232, 120, 8), Color3.fromRGB(11, 18, 32), 10, 4, false, "studs", "hover")
end
do
  local n_3 = makeEl("Frame", "store_modal_frame", root, 0.11563, 0.15833, 0.76875, 0.51389, 4); n_3.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(n_3, 14); addStroke(n_3, Color3.fromRGB(11, 18, 32), 5, Enum.ApplyStrokeMode.Border); addGrad(n_3, Color3.fromRGB(36, 198, 255), Color3.fromRGB(9, 120, 212), false)
  addInnerRim(n_3, 14)
  addStudOverlay(n_3)
  n_3:SetAttribute("Pattern", "studs")
  do
    local n_4 = makeEl("Frame", "store_header", n_3, 0.00813, 0.02162, 0.98374, 0.16757, 5); n_4.BackgroundTransparency = 1
    do
      mkImg("header_basket", n_4, 0.01446, 0.06452, 0.05579, 0.87097, 6, "shop_basket", "icons/layer_06_header_basket.png", "rbxassetid://116783995864384", Color3.fromRGB(239, 32, 44), "bob")
    end
    do
      mkTxt("header_title", n_4, 0.08058, 0.16129, 0.17562, 0.67742, 7, "Store", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
    end
    do
      mkImg("header_coin", n_4, 0.63636, 0.14516, 0.04339, 0.67742, 8, "cartoon_coin", "icons/layer_08_header_coin.png", "rbxassetid://83286746841097", Color3.fromRGB(56, 189, 248), "bob")
    end
    do
      mkTxt("header_coins_txt", n_4, 0.68388, 0.19355, 0.18388, 0.61290, 9, "633,637.2", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Right, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
    end
    do
      mkBtn("btn_add_coins", n_4, 0.88017, 0.11290, 0.04959, 0.77419, 10, "+", Color3.fromRGB(76, 224, 30), Color3.fromRGB(22, 156, 10), Color3.fromRGB(11, 18, 32), 8, 3, false, "", "hover")
    end
    do
      mkBtn("btn_close", n_4, 0.93802, 0.11290, 0.04959, 0.77419, 11, "X", Color3.fromRGB(242, 48, 66), Color3.fromRGB(168, 14, 30), Color3.fromRGB(11, 18, 32), 8, 3, false, "", "hover")
    end
  end
  do
    local n_11 = makeEl("Frame", "store_inner_grid", n_3, 0.01220, 0.20000, 0.97561, 0.76757, 12); n_11.BackgroundColor3 = Color3.fromRGB(255,255,255)
    addCorner(n_11, 10); addStroke(n_11, Color3.fromRGB(11, 18, 32), 3, Enum.ApplyStrokeMode.Border); addGrad(n_11, Color3.fromRGB(244, 249, 255), Color3.fromRGB(232, 242, 255), false)
    do
      local n_12 = makeEl("Frame", "card_apple", n_11, 0.01042, 0.03521, 0.48333, 0.46479, 13); n_12.BackgroundColor3 = Color3.fromRGB(255,255,255)
      addCorner(n_12, 10); addStroke(n_12, Color3.fromRGB(11, 18, 32), 4, Enum.ApplyStrokeMode.Border); addGrad(n_12, Color3.fromRGB(255, 52, 136), Color3.fromRGB(214, 12, 40), false)
      n_12.ClipsDescendants = true
      addWatermark(n_12, "watermark_apple", "rbxassetid://121482999237760", 14)
      addInnerRim(n_12, 10)
      addStudOverlay(n_12)
      n_12:SetAttribute("Pattern", "studs")
      do
        mkTxt("title_apple", n_12, 0.03448, 0.07576, 0.56034, 0.25758, 14, "Apple", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
      end
      do
        mkImg("coin_apple", n_12, 0.03448, 0.36364, 0.07328, 0.25758, 15, "cartoon_coin", "icons/layer_15_coin_apple.png", "rbxassetid://83286746841097", Color3.fromRGB(56, 189, 248), "")
      end
      do
        mkTxt("price_apple", n_12, 0.12069, 0.37879, 0.30172, 0.22727, 16, "3412", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
      end
      do
        mkTxt("stat_apple", n_12, 0.03448, 0.69697, 0.38793, 0.21212, 17, "+500 HP", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
      end
      do
        mkImg("icon_apple", n_12, 0.65948, 0.03030, 0.29741, 0.60606, 18, "food_apple", "icons/layer_18_icon_apple.png", "rbxassetid://121482999237760", Color3.fromRGB(56, 189, 248), "bob")
      end
      do
        mkBtn("btn_buy_apple", n_12, 0.55603, 0.60606, 0.41379, 0.31818, 19, "Buy", Color3.fromRGB(124, 240, 38), Color3.fromRGB(34, 184, 12), Color3.fromRGB(11, 18, 32), 8, 3, false, "", "pulse")
      end
    end
    do
      local n_19 = makeEl("Frame", "card_bananas", n_11, 0.50625, 0.03521, 0.48333, 0.46479, 20); n_19.BackgroundColor3 = Color3.fromRGB(255,255,255)
      addCorner(n_19, 10); addStroke(n_19, Color3.fromRGB(11, 18, 32), 4, Enum.ApplyStrokeMode.Border); addGrad(n_19, Color3.fromRGB(255, 222, 36), Color3.fromRGB(235, 126, 14), false)
      n_19.ClipsDescendants = true
      addWatermark(n_19, "watermark_bananas", "rbxassetid://121180156376403", 21)
      addInnerRim(n_19, 10)
      addStudOverlay(n_19)
      n_19:SetAttribute("Pattern", "studs")
      do
        mkTxt("title_bananas", n_19, 0.03448, 0.07576, 0.56034, 0.25758, 21, "Bananas", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
      end
      do
        mkImg("coin_bananas", n_19, 0.03448, 0.36364, 0.07328, 0.25758, 22, "cartoon_coin", "icons/layer_22_coin_bananas.png", "rbxassetid://83286746841097", Color3.fromRGB(56, 189, 248), "")
      end
      do
        mkTxt("price_bananas", n_19, 0.12069, 0.37879, 0.30172, 0.22727, 23, "3412", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
      end
      do
        mkTxt("stat_bananas", n_19, 0.03448, 0.69697, 0.38793, 0.21212, 24, "+500 HP", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
      end
      do
        mkImg("icon_bananas", n_19, 0.65948, 0.03030, 0.29741, 0.60606, 25, "food_bananas", "icons/layer_25_icon_bananas.png", "rbxassetid://121180156376403", Color3.fromRGB(56, 189, 248), "bob")
      end
      do
        mkBtn("btn_buy_bananas", n_19, 0.55603, 0.60606, 0.41379, 0.31818, 26, "Buy", Color3.fromRGB(124, 240, 38), Color3.fromRGB(34, 184, 12), Color3.fromRGB(11, 18, 32), 8, 3, false, "", "pulse")
      end
    end
    do
      local n_26 = makeEl("Frame", "card_cookie", n_11, 0.01042, 0.52817, 0.48333, 0.46479, 27); n_26.BackgroundColor3 = Color3.fromRGB(255,255,255)
      addCorner(n_26, 10); addStroke(n_26, Color3.fromRGB(11, 18, 32), 4, Enum.ApplyStrokeMode.Border); addGrad(n_26, Color3.fromRGB(242, 166, 59), Color3.fromRGB(186, 86, 18), false)
      n_26.ClipsDescendants = true
      addWatermark(n_26, "watermark_cookie", "rbxassetid://134692717516650", 28)
      addInnerRim(n_26, 10)
      addStudOverlay(n_26)
      n_26:SetAttribute("Pattern", "studs")
      do
        mkTxt("title_cookie", n_26, 0.03448, 0.07576, 0.56034, 0.25758, 28, "Cookie", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
      end
      do
        mkImg("coin_cookie", n_26, 0.03448, 0.36364, 0.07328, 0.25758, 29, "cartoon_coin", "icons/layer_29_coin_cookie.png", "rbxassetid://83286746841097", Color3.fromRGB(56, 189, 248), "")
      end
      do
        mkTxt("price_cookie", n_26, 0.12069, 0.37879, 0.30172, 0.22727, 30, "3412", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
      end
      do
        mkTxt("stat_cookie", n_26, 0.03448, 0.69697, 0.38793, 0.21212, 31, "+500 HP", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
      end
      do
        mkImg("icon_cookie", n_26, 0.65948, 0.03030, 0.29741, 0.60606, 32, "food_cookie", "icons/layer_32_icon_cookie.png", "rbxassetid://134692717516650", Color3.fromRGB(56, 189, 248), "bob")
      end
      do
        mkBtn("btn_buy_cookie", n_26, 0.55603, 0.60606, 0.41379, 0.31818, 33, "Buy", Color3.fromRGB(124, 240, 38), Color3.fromRGB(34, 184, 12), Color3.fromRGB(11, 18, 32), 8, 3, false, "", "pulse")
      end
    end
    do
      local n_33 = makeEl("Frame", "card_blueberries", n_11, 0.50625, 0.52817, 0.48333, 0.46479, 34); n_33.BackgroundColor3 = Color3.fromRGB(255,255,255)
      addCorner(n_33, 10); addStroke(n_33, Color3.fromRGB(11, 18, 32), 4, Enum.ApplyStrokeMode.Border); addGrad(n_33, Color3.fromRGB(164, 62, 242), Color3.fromRGB(88, 16, 212), false)
      n_33.ClipsDescendants = true
      addWatermark(n_33, "watermark_blueberries", "rbxassetid://99857770286878", 35)
      addInnerRim(n_33, 10)
      addStudOverlay(n_33)
      n_33:SetAttribute("Pattern", "studs")
      do
        mkTxt("title_blueberries", n_33, 0.03448, 0.07576, 0.56034, 0.25758, 35, "Blueberries", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
      end
      do
        mkImg("coin_blueberries", n_33, 0.03448, 0.36364, 0.07328, 0.25758, 36, "cartoon_coin", "icons/layer_36_coin_blueberries.png", "rbxassetid://83286746841097", Color3.fromRGB(56, 189, 248), "")
      end
      do
        mkTxt("price_blueberries", n_33, 0.12069, 0.37879, 0.30172, 0.22727, 37, "3412", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
      end
      do
        mkTxt("stat_blueberries", n_33, 0.03448, 0.69697, 0.38793, 0.21212, 38, "+500 HP", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
      end
      do
        mkImg("icon_blueberries", n_33, 0.65948, 0.03030, 0.29741, 0.60606, 39, "food_blueberries", "icons/layer_39_icon_blueberries.png", "rbxassetid://99857770286878", Color3.fromRGB(56, 189, 248), "bob")
      end
      do
        mkBtn("btn_buy_blueberries", n_33, 0.55603, 0.60606, 0.41379, 0.31818, 40, "Buy", Color3.fromRGB(124, 240, 38), Color3.fromRGB(34, 184, 12), Color3.fromRGB(11, 18, 32), 8, 3, false, "", "pulse")
      end
    end
  end
end
do
  mkBtn("tab_food", root, 0.11563, 0.68889, 0.24688, 0.05833, 41, "Food", Color3.fromRGB(124, 240, 38), Color3.fromRGB(36, 186, 14), Color3.fromRGB(11, 18, 32), 8, 3, false, "", "hover")
end
do
  mkBtn("tab_swords", root, 0.37656, 0.68889, 0.24688, 0.05833, 42, "Swords", Color3.fromRGB(198, 208, 220), Color3.fromRGB(130, 142, 158), Color3.fromRGB(11, 18, 32), 8, 3, false, "", "hover")
end
do
  mkBtn("tab_boosts", root, 0.63750, 0.68889, 0.24688, 0.05833, 43, "Boosts", Color3.fromRGB(198, 208, 220), Color3.fromRGB(130, 142, 158), Color3.fromRGB(11, 18, 32), 8, 3, false, "", "hover")
end
do
  local n_43 = makeEl("Frame", "hotbar_slot_1", root, 0.23750, 0.77222, 0.07500, 0.13333, 44); n_43.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(n_43, 10); addStroke(n_43, Color3.fromRGB(11, 18, 32), 4, Enum.ApplyStrokeMode.Border); addGrad(n_43, Color3.fromRGB(200, 210, 222), Color3.fromRGB(134, 146, 162), false)
  Instance.new("UIAspectRatioConstraint", n_43).AspectRatio = 1
  addInnerRim(n_43, 10)
  addStudOverlay(n_43)
  n_43:SetAttribute("Pattern", "studs")
  do
    mkTxt("hotbar_num_1", n_43, 0.08333, 0.04167, 0.29167, 0.27083, 45, "1", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
  end
  do
    mkImg("hotbar_ic_1", n_43, 0.14583, 0.14583, 0.75000, 0.75000, 46, "cartoon_sword", "icons/layer_46_hotbar_ic_1.png", "rbxassetid://117331635654404", Color3.fromRGB(56, 189, 248), "")
  end
end
do
  local n_46 = makeEl("Frame", "hotbar_slot_2", root, 0.32656, 0.77222, 0.07500, 0.13333, 47); n_46.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(n_46, 10); addStroke(n_46, Color3.fromRGB(11, 18, 32), 4, Enum.ApplyStrokeMode.Border); addGrad(n_46, Color3.fromRGB(200, 210, 222), Color3.fromRGB(134, 146, 162), false)
  Instance.new("UIAspectRatioConstraint", n_46).AspectRatio = 1
  addInnerRim(n_46, 10)
  addStudOverlay(n_46)
  n_46:SetAttribute("Pattern", "studs")
  do
    mkTxt("hotbar_num_2", n_46, 0.08333, 0.04167, 0.29167, 0.27083, 48, "2", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
  end
  do
    mkImg("hotbar_ic_2", n_46, 0.14583, 0.14583, 0.75000, 0.75000, 49, "cartoon_sword", "icons/layer_49_hotbar_ic_2.png", "rbxassetid://117331635654404", Color3.fromRGB(56, 189, 248), "")
  end
end
do
  local n_49 = makeEl("Frame", "hotbar_slot_3", root, 0.41563, 0.77222, 0.07500, 0.13333, 50); n_49.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(n_49, 10); addStroke(n_49, Color3.fromRGB(11, 18, 32), 4, Enum.ApplyStrokeMode.Border); addGrad(n_49, Color3.fromRGB(124, 240, 38), Color3.fromRGB(30, 184, 12), false)
  Instance.new("UIAspectRatioConstraint", n_49).AspectRatio = 1
  addInnerRim(n_49, 10)
  addStudOverlay(n_49)
  n_49:SetAttribute("Pattern", "studs")
  do
    mkTxt("hotbar_num_3", n_49, 0.08333, 0.04167, 0.29167, 0.27083, 51, "3", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
  end
  do
    mkImg("hotbar_ic_3", n_49, 0.14583, 0.14583, 0.75000, 0.75000, 52, "cartoon_sword", "icons/layer_52_hotbar_ic_3.png", "rbxassetid://117331635654404", Color3.fromRGB(56, 189, 248), "")
  end
end
do
  local n_52 = makeEl("Frame", "hotbar_slot_4", root, 0.50469, 0.77222, 0.07500, 0.13333, 53); n_52.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(n_52, 10); addStroke(n_52, Color3.fromRGB(11, 18, 32), 4, Enum.ApplyStrokeMode.Border); addGrad(n_52, Color3.fromRGB(200, 210, 222), Color3.fromRGB(134, 146, 162), false)
  Instance.new("UIAspectRatioConstraint", n_52).AspectRatio = 1
  addInnerRim(n_52, 10)
  addStudOverlay(n_52)
  n_52:SetAttribute("Pattern", "studs")
  do
    mkTxt("hotbar_num_4", n_52, 0.08333, 0.04167, 0.29167, 0.27083, 54, "4", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
  end
  do
    mkImg("hotbar_ic_4", n_52, 0.14583, 0.14583, 0.75000, 0.75000, 55, "cartoon_sword", "icons/layer_55_hotbar_ic_4.png", "rbxassetid://117331635654404", Color3.fromRGB(56, 189, 248), "")
  end
end
do
  local n_55 = makeEl("Frame", "hotbar_slot_5", root, 0.59375, 0.77222, 0.07500, 0.13333, 56); n_55.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(n_55, 10); addStroke(n_55, Color3.fromRGB(11, 18, 32), 4, Enum.ApplyStrokeMode.Border); addGrad(n_55, Color3.fromRGB(200, 210, 222), Color3.fromRGB(134, 146, 162), false)
  Instance.new("UIAspectRatioConstraint", n_55).AspectRatio = 1
  addInnerRim(n_55, 10)
  addStudOverlay(n_55)
  n_55:SetAttribute("Pattern", "studs")
  do
    mkTxt("hotbar_num_5", n_55, 0.08333, 0.04167, 0.29167, 0.27083, 57, "5", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
  end
  do
    mkImg("hotbar_ic_5", n_55, 0.14583, 0.14583, 0.75000, 0.75000, 58, "cartoon_sword", "icons/layer_58_hotbar_ic_5.png", "rbxassetid://117331635654404", Color3.fromRGB(56, 189, 248), "")
  end
end
do
  local n_58 = makeEl("Frame", "hotbar_slot_6", root, 0.68281, 0.77222, 0.07500, 0.13333, 59); n_58.BackgroundColor3 = Color3.fromRGB(255,255,255)
  addCorner(n_58, 10); addStroke(n_58, Color3.fromRGB(11, 18, 32), 4, Enum.ApplyStrokeMode.Border); addGrad(n_58, Color3.fromRGB(200, 210, 222), Color3.fromRGB(134, 146, 162), false)
  Instance.new("UIAspectRatioConstraint", n_58).AspectRatio = 1
  addInnerRim(n_58, 10)
  addStudOverlay(n_58)
  n_58:SetAttribute("Pattern", "studs")
  do
    mkTxt("hotbar_num_6", n_58, 0.08333, 0.04167, 0.29167, 0.27083, 60, "6", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
  end
  do
    mkImg("hotbar_ic_6", n_58, 0.14583, 0.14583, 0.75000, 0.75000, 61, "cartoon_sword", "icons/layer_61_hotbar_ic_6.png", "rbxassetid://117331635654404", Color3.fromRGB(56, 189, 248), "")
  end
end
do
  mkTxt("xp_pct_lbl", root, 0.01406, 0.93333, 0.06094, 0.04167, 62, "56%", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
end
do
  mkBar("xp_progress_bar", root, 0.07969, 0.93889, 0.83281, 0.03333, 63, 0.560, Color3.fromRGB(94, 230, 28), Color3.fromRGB(11, 18, 32), 12, "", Color3.fromRGB(255, 255, 255))
end
do
  mkTxt("xp_lvl_lbl", root, 0.92031, 0.93333, 0.06719, 0.04167, 64, "lv. 29", Color3.fromRGB(255, 255, 255), Color3.fromRGB(11, 18, 32), Enum.TextXAlignment.Left, false, Color3.fromRGB(14, 165, 233), Color3.fromRGB(3, 105, 161), 10, "")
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
]]
animator.Parent = gui

pcall(function() ChangeHistoryService:SetWaypoint("After MeshForge UI Transform") end)
print("[MeshForge Transformer] Built responsive animated UI -> StarterGui." .. GUI_NAME)
