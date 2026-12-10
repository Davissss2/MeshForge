// Direct Figma-Style Roblox Studio UI Importer (.luau Command Bar + Live-Sync Studio Plugin + Animated .rbxmx)

use std::collections::HashMap;
use crate::textures::hex_to_rgb_f32;
use super::engine_export::grid_start_y;
use super::types::UiGridSpec;

fn luau_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '⏣' | '¤' => out.push_str("R$"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn xml_esc(s: &str) -> String {
    s.replace('⏣', "R$")
        .replace('¤', "R$")
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn luau_c3(hex: &str, fallback: &str) -> String {
    let [r, g, b] = hex_to_rgb_f32(if hex.is_empty() { fallback } else { hex });
    format!("Color3.fromRGB({}, {}, {})", (r * 255.0).round() as u8, (g * 255.0).round() as u8, (b * 255.0).round() as u8)
}

fn rbx_xml_c3(hex: &str, fallback: &str) -> String {
    let [r, g, b] = hex_to_rgb_f32(if hex.is_empty() { fallback } else { hex });
    format!("<R>{:.3}</R><G>{:.3}</G><B>{:.3}</B>", r, g, b)
}

fn rbx_scale_udim2(xs: f32, ys: f32) -> String {
    format!("<XS>{:.5}</XS><XO>0</XO><YS>{:.5}</YS><YO>0</YO>", xs, ys)
}

fn safe_ident(s: &str, idx: usize) -> String {
    let clean: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if clean.is_empty() { format!("Layer_{}", idx + 1) } else { clean }
}

pub(super) const UI_ANIMATOR_LUAU: &str = r#"-- MeshForge Auto-Generated Roblox UI Animator (TweenService + RunService)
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
"#;

pub fn build_roblox_import_luau(spec: &UiGridSpec, sheet_w: u32, sheet_h: u32) -> String {
    build_roblox_import_luau_with_assets(spec, sheet_w, sheet_h, &HashMap::new())
}

pub fn build_roblox_import_luau_with_assets(
    spec: &UiGridSpec,
    sheet_w: u32,
    sheet_h: u32,
    asset_map: &HashMap<String, String>,
) -> String {
    let sw = sheet_w.max(1) as f32;
    let sh = sheet_h.max(1) as f32;
    let aspect = sw / sh;
    let mut out = String::with_capacity(9600);

    out.push_str(&format!(
        r#"-- =====================================================================
-- MeshForge 1-Click Responsive Roblox Studio UI Importer (Zero-Slop)
-- UI: {title} ({w}x{h}) | Press Play (F5) & tap G to toggle animations!
-- =====================================================================
local StarterGui = game:GetService("StarterGui")
local ChangeHistoryService = game:GetService("ChangeHistoryService")
pcall(function() ChangeHistoryService:SetWaypoint("Before MeshForge UI Import") end)

local GUI_NAME = {gui_name}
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
root.BackgroundColor3 = {root_bg}
root.BackgroundTransparency = {root_trans}
root.BorderSizePixel = 0
root.Parent = gui

local aspect = Instance.new("UIAspectRatioConstraint")
aspect.AspectRatio = {aspect:.4}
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
        g.Color = ColorSequence.new({{
            ColorSequenceKeypoint.new(0.00, Color3.fromRGB(255, 42, 128)),
            ColorSequenceKeypoint.new(0.20, Color3.fromRGB(124, 58, 237)),
            ColorSequenceKeypoint.new(0.40, Color3.fromRGB(37, 99, 235)),
            ColorSequenceKeypoint.new(0.60, Color3.fromRGB(0, 236, 255)),
            ColorSequenceKeypoint.new(0.80, Color3.fromRGB(52, 245, 76)),
            ColorSequenceKeypoint.new(1.00, Color3.fromRGB(255, 224, 36)),
        }})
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

"#,
        title = spec.title,
        w = sheet_w,
        h = sheet_h,
        gui_name = luau_str(&spec.title),
        root_bg = luau_c3(&spec.theme.outer_bg, "#5c3318"),
        root_trans = if matches!(spec.theme.name.as_str(), "roblox_sim" | "anime_emerald") { "1" } else { "0" },
        aspect = aspect,
    ));

    // Grid cards (if any)
    let cols = spec.cols.clamp(1, 12);
    let cw = spec.cell_w.clamp(96, 512) as f32;
    let ch = spec.cell_h.clamp(96, 512) as f32;
    let gap = spec.gap.clamp(2, 32) as f32;
    let pad = spec.padding.clamp(6, 48) as f32;
    let gy0 = grid_start_y(spec) as f32;

    for (idx, card) in spec.cards.iter().enumerate() {
        let (c, r) = ((idx as u32 % cols) as f32, (idx as u32 / cols) as f32);
        let x = (pad + c * (cw + gap)) / sw;
        let y = (gy0 + r * (ch + gap)) / sh;
        let brd = card.rarity.as_deref().unwrap_or(&spec.theme.card_border);
        out.push_str(&format!(
            "do\n  local f = makeEl(\"Frame\", \"Card_{:02}\", {:.5}, {:.5}, {:.5}, {:.5}, {})\n  f.BackgroundColor3 = Color3.fromRGB(255,255,255)\n  addCorner(f, 8)\n  addStroke(f, {}, 3, Enum.ApplyStrokeMode.Border)\n  addGrad(f, {}, {}, false)\n  local b = Instance.new(\"TextLabel\")\n  b.Name = \"Badge\"\n  b.Position = UDim2.fromScale(0.06, 0.05)\n  b.Size = UDim2.fromScale(0.60, 0.20)\n  b.BackgroundTransparency = 1\n  b.Text = {}\n  b.Font = Enum.Font.FredokaOne\n  b.TextColor3 = {}\n  b.TextScaled = true\n  b.TextXAlignment = Enum.TextXAlignment.Left\n  b.Parent = f\n  addStroke(b, Color3.fromRGB(16,8,4), 2)\nend\n",
            idx + 1, x, y, cw / sw, ch / sh, idx + 2,
            luau_c3(brd, "#4cc0ff"),
            luau_c3(&spec.theme.card_bg_top, "#167ad0"),
            luau_c3(&spec.theme.card_bg_bot, "#084b96"),
            luau_str(&card.badge),
            luau_c3(&spec.theme.badge_fg, "#ffffff"),
        ));
    }

    // Freeform layers
    for (idx, l) in spec.layers.iter().enumerate() {
        if !l.visible { continue; }
        let lname = safe_ident(&l.id, idx);
        let (xs, ys, ws, hs) = (l.x as f32 / sw, l.y as f32 / sh, l.w as f32 / sw, l.h as f32 / sh);
        let z = idx + 10;
        let stroke = if l.stroke_px > 0 { l.stroke_px } else { 3 };
        let rad = if l.radius_px > 0 { l.radius_px } else { 4 };
        let is_rb = l.pattern == "rainbow";

        match l.kind.as_str() {
            "panel" if l.id.to_lowercase().contains("search") => {
                out.push_str(&format!(
                    "do\n  local tb = makeEl(\"TextBox\", {}, {:.5}, {:.5}, {:.5}, {:.5}, {})\n  tb.BackgroundColor3 = {}\n  tb.PlaceholderText = {}\n  tb.Text = \"\"\n  tb.Font = Enum.Font.FredokaOne\n  tb.TextColor3 = Color3.fromRGB(235, 255, 235)\n  tb.PlaceholderColor3 = {}\n  tb.TextScaled = true\n  tb.TextXAlignment = Enum.TextXAlignment.Left\n  tb.ClearTextOnFocus = false\n  addCorner(tb, {})\n  addStroke(tb, {}, {}, Enum.ApplyStrokeMode.Border)\n  local pad = Instance.new(\"UIPadding\", tb)\n  pad.PaddingLeft = UDim.new(0, 10); pad.PaddingRight = UDim.new(0, 8)\nend\n",
                    luau_str(&lname), xs, ys, ws, hs, z,
                    luau_c3(&l.bg_top, "#082208"), luau_str(&l.text), luau_c3(&l.fg, "#749c74"),
                    rad, luau_c3(&l.border, "#28881e"), stroke
                ));
            }
            "panel" => {
                out.push_str(&format!(
                    "do\n  local f = makeEl(\"Frame\", {}, {:.5}, {:.5}, {:.5}, {:.5}, {})\n  f.BackgroundColor3 = Color3.fromRGB(255,255,255)\n  addCorner(f, {})\n  addStroke(f, {}, {}, Enum.ApplyStrokeMode.Border)\n  addGrad(f, {}, {}, {})\n",
                    luau_str(&lname), xs, ys, ws, hs, z, rad,
                    luau_c3(&l.border, &spec.theme.card_border), stroke,
                    luau_c3(&l.bg_top, &spec.theme.card_bg_top), luau_c3(&l.bg_bot, &spec.theme.card_bg_bot),
                    if is_rb { "true" } else { "false" },
                ));
                if l.pattern == "studs" {
                    out.push_str("  addStudOverlay(f)\n");
                }
                if !l.pattern.is_empty() {
                    out.push_str(&format!("  f:SetAttribute(\"Pattern\", {})\n", luau_str(&l.pattern)));
                }
                if !l.anim.is_empty() {
                    out.push_str(&format!("  f:SetAttribute(\"Anim\", {})\n", luau_str(&l.anim)));
                }
                if !l.text.is_empty() {
                    out.push_str(&format!(
                        "  local lbl = Instance.new(\"TextLabel\", f)\n  lbl.Name = \"Label\"\n  lbl.Position = UDim2.fromScale(0.05, 0.14)\n  lbl.Size = UDim2.fromScale(0.90, 0.72)\n  lbl.BackgroundTransparency = 1\n  lbl.Text = {}\n  lbl.Font = Enum.Font.FredokaOne\n  lbl.TextColor3 = {}\n  lbl.TextScaled = true\n  lbl.TextXAlignment = Enum.TextXAlignment.Left\n  lbl.ZIndex = {}\n  addStroke(lbl, Color3.fromRGB(16,8,4), 2)\n",
                        luau_str(&l.text), luau_c3(&l.fg, "#ffffff"), z + 1
                    ));
                }
                if !l.sub_text.is_empty() {
                    out.push_str(&format!(
                        "  local st = Instance.new(\"TextLabel\")\n  st.Name = \"SubTag\"\n  st.Position = UDim2.fromScale(0.62, 0.08)\n  st.Size = UDim2.fromScale(0.34, 0.30)\n  st.BackgroundTransparency = 1\n  st.Text = {}\n  st.Font = Enum.Font.FredokaOne\n  st.TextColor3 = {}\n  st.TextScaled = true\n  st.TextXAlignment = Enum.TextXAlignment.Right\n  st.ZIndex = {}\n  st.Parent = f\n  addStroke(st, Color3.fromRGB(16,8,4), 2)\n",
                        luau_str(&l.sub_text), luau_c3(&l.fg, "#ffffff"), z + 1
                    ));
                }
                out.push_str("end\n");
            }
            "button" => {
                out.push_str(&format!(
                    "do\n  local b = makeEl(\"TextButton\", {}, {:.5}, {:.5}, {:.5}, {:.5}, {})\n  b.BackgroundColor3 = Color3.fromRGB(255,255,255)\n  b.AutoButtonColor = false\n  b.Text = {}\n  b.Font = Enum.Font.FredokaOne\n  b.TextColor3 = {}\n  b.TextScaled = true\n  addCorner(b, {})\n  addStroke(b, {}, {}, Enum.ApplyStrokeMode.Border)\n  addGrad(b, {}, {}, {})\n  addGloss(b)\n  local pad = Instance.new(\"UIPadding\", b)\n  pad.PaddingLeft = UDim.new(0, 6); pad.PaddingRight = UDim.new(0, 6); pad.PaddingTop = UDim.new(0, 4); pad.PaddingBottom = UDim.new(0, 4)\n",
                    luau_str(&lname), xs, ys, ws, hs, z,
                    luau_str(&l.text), luau_c3(&l.fg, "#ffffff"), rad,
                    luau_c3(&l.border, "#140b06"), stroke,
                    luau_c3(&l.bg_top, "#ffe033"), luau_c3(&l.bg_bot, "#ef8608"),
                    if is_rb { "true" } else { "false" },
                ));
                if !l.anim.is_empty() {
                    out.push_str(&format!("  b:SetAttribute(\"Anim\", {})\n", luau_str(&l.anim)));
                }
                out.push_str("end\n");
            }
            "text" | "badge" => {
                let is_badge = l.kind == "badge";
                out.push_str(&format!(
                    "do\n  local t = makeEl(\"TextLabel\", {}, {:.5}, {:.5}, {:.5}, {:.5}, {})\n  t.BackgroundTransparency = {}\n  t.Text = {}\n  t.Font = Enum.Font.FredokaOne\n  t.TextColor3 = {}\n  t.TextScaled = true\n  t.TextXAlignment = Enum.TextXAlignment.{}\n  addStroke(t, {}, 2.5)\n",
                    luau_str(&lname), xs, ys, ws, hs, z,
                    if is_badge { "0" } else { "1" },
                    luau_str(&l.text), luau_c3(&l.fg, "#ffffff"),
                    if is_badge { "Center" } else { "Left" },
                    luau_c3(&l.accent, "#140b06"),
                ));
                if is_badge {
                    out.push_str(&format!(
                        "  t.BackgroundColor3 = Color3.fromRGB(255,255,255)\n  addCorner(t, {})\n  addGrad(t, {}, {}, false)\n",
                        rad, luau_c3(&l.bg_top, "#0ea5e9"), luau_c3(&l.bg_bot, "#0369a1")
                    ));
                }
                out.push_str("end\n");
            }
            "bar" => {
                let pct = l.value.clamp(0.0, 1.0);
                out.push_str(&format!(
                    "do\n  local tr = makeEl(\"Frame\", {}, {:.5}, {:.5}, {:.5}, {:.5}, {})\n  tr.BackgroundColor3 = Color3.fromRGB(16, 22, 34)\n  addCorner(tr, {})\n  addStroke(tr, {}, 2, Enum.ApplyStrokeMode.Border)\n  local fl = Instance.new(\"Frame\", tr)\n  fl.Name = \"Fill\"\n  fl.Size = UDim2.fromScale({:.3}, 1)\n  fl.BackgroundColor3 = {}\n  fl.BorderSizePixel = 0\n  addCorner(fl, {})\nend\n",
                    luau_str(&lname), xs, ys, ws, hs, z, rad,
                    luau_c3(&l.border, "#334155"), pct, luau_c3(&l.accent, "#22d3ee"), rad
                ));
            }
            "icon3d" | "image" => {
                let preset_name = l.preset.as_deref().unwrap_or("icon");
                let icon_file = format!("icons/layer_{:02}_{}.png", idx + 1, lname);
                let live_rbx = asset_map
                    .get(&l.id)
                    .or_else(|| asset_map.get(preset_name))
                    .map(|s| s.as_str())
                    .unwrap_or("");
                let fallback_col = if preset_name.contains("clover") { "Color3.fromRGB(72, 245, 38)" } else if preset_name.contains("basket") { "Color3.fromRGB(239, 32, 44)" } else { "Color3.fromRGB(56, 189, 248)" };
                out.push_str(&format!(
                    "do\n  local ic = makeEl(\"ImageLabel\", {}, {:.5}, {:.5}, {:.5}, {:.5}, {})\n  ic.BackgroundTransparency = 1\n  ic.ScaleType = Enum.ScaleType.Fit\n  ic:SetAttribute(\"MeshForgePreset\", {})\n  ic:SetAttribute(\"MeshForgeIconFile\", {})\n  ic.Image = {}\n",
                    luau_str(&lname), xs, ys, ws, hs, z,
                    luau_str(preset_name), luau_str(&icon_file), luau_str(live_rbx)
                ));
                if live_rbx.is_empty() {
                    out.push_str(&format!(
                        "  -- Tip: run `meshforge roblox-push` with ROBLOX_API_KEY to auto-populate rbxassetid:// here!\n  local dot = Instance.new(\"Frame\", ic)\n  dot.Name = \"PlaceholderGlow\"\n  dot.AnchorPoint = Vector2.new(0.5, 0.5)\n  dot.Position = UDim2.fromScale(0.5, 0.5)\n  dot.Size = UDim2.fromScale(0.72, 0.72)\n  dot.BackgroundColor3 = {}\n  dot.BorderSizePixel = 0\n  addCorner(dot, 99)\n  addStroke(dot, Color3.fromRGB(12, 24, 8), 2, Enum.ApplyStrokeMode.Border)\n",
                        fallback_col
                    ));
                }
                if !l.anim.is_empty() {
                    out.push_str(&format!("  ic:SetAttribute(\"Anim\", {})\n", luau_str(&l.anim)));
                }
                out.push_str("end\n");
            }
            _ => {}
        }
    }

    // Embed full TweenService + RunService UIAnimator LocalScript!
    out.push_str("\nlocal animator = Instance.new(\"LocalScript\")\nanimator.Name = \"UIAnimator\"\nanimator.Source = [[\n");
    out.push_str(UI_ANIMATOR_LUAU);
    out.push_str("]]\nanimator.Parent = gui\n\npcall(function() ChangeHistoryService:SetWaypoint(\"After MeshForge UI Import\") end)\nprint(\"[MeshForge] Imported animated UI -> StarterGui.\" .. GUI_NAME .. \" (Press Play & tap G to toggle!)\")\n");
    out
}

pub fn build_roblox_studio_plugin_luau() -> String {
    r#"-- =====================================================================
-- MeshForge Figma-Style UI Importer — Roblox Studio Plugin
-- Install: Save as %LOCALAPPDATA%\Roblox\Plugins\MeshForgeUIImporter.luau
-- Enable:  Game Settings -> Security -> Allow HTTP Requests (for Live Sync)
-- =====================================================================
local HttpService = game:GetService("HttpService")
local toolbar = plugin:CreateToolbar("MeshForge UI")

local liveBtn = toolbar:CreateButton(
    "Import Live UI",
    "Pull the active animated UI directly from MeshForge Studio (127.0.0.1:3131)",
    "rbxassetid://6031280882"
)
local panelBtn = toolbar:CreateButton(
    "UI Templates",
    "Open MeshForge UI Template Importer Panel",
    "rbxassetid://6031094678"
)

local widgetInfo = DockWidgetPluginGuiInfo.new(
    Enum.InitialDockState.Float, false, false, 280, 320, 240, 260
)
local widget = plugin:CreateDockWidgetPluginGui("MeshForgeUIWidget", widgetInfo)
widget.Title = "MeshForge UI Importer"

local bg = Instance.new("Frame", widget)
bg.Size = UDim2.fromScale(1, 1)
bg.BackgroundColor3 = Color3.fromRGB(20, 23, 31)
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
urlBox.BackgroundColor3 = Color3.fromRGB(30, 35, 48)
urlBox.TextColor3 = Color3.fromRGB(235, 242, 255)
urlBox.Text = "http://127.0.0.1:3131"
urlBox.Font = Enum.Font.Code
urlBox.TextSize = 13
Instance.new("UICorner", urlBox).CornerRadius = UDim.new(0, 6)

local statusLbl = Instance.new("TextLabel", bg)
statusLbl.Size = UDim2.new(1, 0, 0, 36)
statusLbl.BackgroundTransparency = 1
statusLbl.TextColor3 = Color3.fromRGB(148, 163, 184)
statusLbl.TextWrapped = true
statusLbl.Font = Enum.Font.Gotham
statusLbl.TextSize = 12
statusLbl.Text = "Run `meshforge serve` and click any template to import animated UI!"

local function pullAndRun(endpoint)
    local url = urlBox.Text .. endpoint
    statusLbl.Text = "Fetching " .. url .. " ..."
    local ok, src = pcall(function() return HttpService:GetAsync(url) end)
    if not ok then
        statusLbl.Text = "HTTP error (enable HttpRequests & start meshforge serve): " .. tostring(src)
        warn("[MeshForge Plugin]", src)
        return
    end
    local fn, err = loadstring(src)
    if not fn then
        statusLbl.Text = "Luau compile error: " .. tostring(err)
        warn("[MeshForge Plugin]", err)
        return
    end
    local rok, rerr = pcall(fn)
    if rok then
        statusLbl.Text = "Imported into StarterGui! Press Play (F5) to test animations."
    else
        statusLbl.Text = "Runtime error: " .. tostring(rerr)
        warn("[MeshForge Plugin]", rerr)
    end
end

liveBtn.Click:Connect(function() pullAndRun("/api/ui/roblox.luau") end)
panelBtn.Click:Connect(function() widget.Enabled = not widget.Enabled end)

-- Figma-Style Live Auto-Sync Watch Loop (auto-imports whenever AI or Studio updates the UI!)
local autoSync = false
local lastVer = ""
local syncBtn = Instance.new("TextButton", bg)
syncBtn.Size = UDim2.new(1, 0, 0, 32)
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
    { id = "roblox_store", label = "Import Roblox Store (Animated)", col = Color3.fromRGB(234, 138, 12) },
    { id = "anime_inventory", label = "Import Anime Emerald Inventory", col = Color3.fromRGB(46, 204, 34) },
    { id = "armory_shop_hud", label = "Import Armory Shop HUD", col = Color3.fromRGB(22, 122, 208) },
    { id = "boss_hud", label = "Import Action Boss HUD", col = Color3.fromRGB(220, 38, 84) },
    { id = "rpg_bag", label = "Import RPG Inventory Bag", col = Color3.fromRGB(168, 108, 38) },
    { id = "item_card_hero", label = "Import Hero Loot Card", col = Color3.fromRGB(14, 165, 233) },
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

pub(super) fn build_roblox_ui_rbxmx_animated(spec: &UiGridSpec, sheet_w: u32, sheet_h: u32) -> String {
    let sw = sheet_w.max(1) as f32;
    let sh = sheet_h.max(1) as f32;
    let aspect = sw / sh;
    let mut children = String::new();
    let cols = spec.cols.clamp(1, 12);
    let cw = spec.cell_w.clamp(96, 512) as f32;
    let ch = spec.cell_h.clamp(96, 512) as f32;
    let gap = spec.gap.clamp(2, 32) as f32;
    let pad = spec.padding.clamp(6, 48) as f32;
    let gy0 = grid_start_y(spec) as f32;

    for (idx, card) in spec.cards.iter().enumerate() {
        let (c, r) = ((idx as u32 % cols) as f32, (idx as u32 / cols) as f32);
        let x = (pad + c * (cw + gap)) / sw;
        let y = (gy0 + r * (ch + gap)) / sh;
        let brd = card.rarity.as_deref().unwrap_or(&spec.theme.card_border);
        children.push_str(&format!(
            "      <Item class=\"Frame\"><Properties>\
            <string name=\"Name\">Card_{idx:02}</string>\
            <UDim2 name=\"Position\">{pos}</UDim2>\
            <UDim2 name=\"Size\">{sz}</UDim2>\
            <Color3 name=\"BackgroundColor3\">{bg}</Color3>\
            <int name=\"BorderSizePixel\">0</int></Properties>\
            <Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0</S><O>8</O></UDim></Properties></Item>\
            <Item class=\"UIStroke\"><Properties><Color3 name=\"Color\">{bc}</Color3><float name=\"Thickness\">3</float></Properties></Item>\
            <Item class=\"TextLabel\"><Properties>\
            <string name=\"Name\">Badge</string>\
            <UDim2 name=\"Position\">{bpos}</UDim2>\
            <UDim2 name=\"Size\">{bsz}</UDim2>\
            <float name=\"BackgroundTransparency\">1</float>\
            <string name=\"Text\">{badge}</string>\
            <Color3 name=\"TextColor3\">{fg}</Color3>\
            <bool name=\"TextScaled\">true</bool></Properties></Item>\
            </Item>\n",
            idx = idx + 1, pos = rbx_scale_udim2(x, y), sz = rbx_scale_udim2(cw / sw, ch / sh),
            bg = rbx_xml_c3(&spec.theme.card_bg_top, "#167ad0"), bc = rbx_xml_c3(brd, "#4cc0ff"),
            bpos = rbx_scale_udim2(0.06, 0.05), bsz = rbx_scale_udim2(0.55, 0.22),
            badge = xml_esc(&card.badge), fg = rbx_xml_c3(&spec.theme.badge_fg, "#ffffff")
        ));
    }

    for (idx, l) in spec.layers.iter().enumerate() {
        if !l.visible { continue; }
        let cls = match l.kind.as_str() {
            "button" => "TextButton",
            "text" | "badge" => "TextLabel",
            "icon3d" | "image" => "ImageLabel",
            _ => "Frame",
        };
        let bg = if l.bg_top.is_empty() { &spec.theme.card_bg_top } else { &l.bg_top };
        let brd = if l.border.is_empty() { &spec.theme.card_border } else { &l.border };
        let fg = if l.fg.is_empty() { "#ffffff" } else { &l.fg };
        let rad = if l.radius_px > 0 { l.radius_px } else { 4 };
        let stroke = if l.stroke_px > 0 { l.stroke_px } else { 3 };
        let bg_trans = if matches!(l.kind.as_str(), "text" | "icon3d" | "image") { 1.0 } else { 0.0 };
        let text_prop = if matches!(cls, "TextButton" | "TextLabel") {
            format!("<string name=\"Text\">{}</string><Color3 name=\"TextColor3\">{}</Color3><bool name=\"TextScaled\">true</bool>", xml_esc(&l.text), rbx_xml_c3(fg, "#ffffff"))
        } else {
            String::new()
        };
        let extras = if matches!(l.kind.as_str(), "panel" | "button" | "badge") {
            format!(
                "<Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0</S><O>{rad}</O></UDim></Properties></Item>\
                <Item class=\"UIStroke\"><Properties><Color3 name=\"Color\">{bc}</Color3><float name=\"Thickness\">{stroke}</float></Properties></Item>",
                rad = rad, bc = rbx_xml_c3(brd, "#140b06"), stroke = stroke
            )
        } else {
            String::new()
        };
        children.push_str(&format!(
            "      <Item class=\"{cls}\"><Properties>\
            <string name=\"Name\">{name}</string>\
            <UDim2 name=\"Position\">{pos}</UDim2>\
            <UDim2 name=\"Size\">{sz}</UDim2>\
            <Color3 name=\"BackgroundColor3\">{bg}</Color3>\
            <float name=\"BackgroundTransparency\">{bt}</float>\
            <int name=\"BorderSizePixel\">0</int>\
            <int name=\"ZIndex\">{z}</int>\
            {text_prop}</Properties>{extras}</Item>\n",
            cls = cls, name = xml_esc(&safe_ident(&l.id, idx)),
            pos = rbx_scale_udim2(l.x as f32 / sw, l.y as f32 / sh),
            sz = rbx_scale_udim2(l.w as f32 / sw, l.h as f32 / sh),
            bg = rbx_xml_c3(bg, "#167ad0"), bt = bg_trans, z = idx + 10,
            text_prop = text_prop, extras = extras
        ));
    }

    format!(
        "<roblox version=\"4\">\n  <Item class=\"ScreenGui\"><Properties>\
        <string name=\"Name\">{title}</string><bool name=\"ResetOnSpawn\">false</bool><bool name=\"IgnoreGuiInset\">true</bool></Properties>\n\
        <Item class=\"Frame\"><Properties>\
        <string name=\"Name\">RootCanvas</string>\
        <Vector2 name=\"AnchorPoint\"><X>0.5</X><Y>0.5</Y></Vector2>\
        <UDim2 name=\"Position\"><XS>0.5</XS><XO>0</XO><YS>0.5</YS><YO>0</YO></UDim2>\
        <UDim2 name=\"Size\"><XS>0.76</XS><XO>0</XO><YS>0.82</YS><YO>0</YO></UDim2>\
        <Color3 name=\"BackgroundColor3\">{bg}</Color3>\
        <int name=\"BorderSizePixel\">0</int></Properties>\n\
        <Item class=\"UIAspectRatioConstraint\"><Properties><float name=\"AspectRatio\">{aspect:.4}</float></Properties></Item>\n\
        <Item class=\"UICorner\"><Properties><UDim name=\"CornerRadius\"><S>0</S><O>10</O></UDim></Properties></Item>\n\
        <Item class=\"UIStroke\"><Properties><Color3 name=\"Color\">{bc}</Color3><float name=\"Thickness\">4</float></Properties></Item>\n\
{children}    </Item>\n\
        <Item class=\"LocalScript\"><Properties>\
        <string name=\"Name\">UIAnimator</string>\
        <ProtectedString name=\"Source\"><![CDATA[{anim}]]></ProtectedString></Properties></Item>\n\
  </Item>\n</roblox>\n",
        title = xml_esc(&spec.title),
        bg = rbx_xml_c3(&spec.theme.outer_bg, "#5c3318"),
        bc = rbx_xml_c3(&spec.theme.outer_border_hi, "#140b06"),
        aspect = aspect,
        children = children,
        anim = UI_ANIMATOR_LUAU,
    )
}
