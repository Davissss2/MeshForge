// MeshForge Production Roblox UI Extensions:
// 1) Component Factory (`Builder.CreateCard`, `CreatePill`, `ShowToast`, `BindMotion`, + `component <Name>`)
// 2) Specialized Compilers: `mode=prompt` (ProximityPromptService) & `mode=surface_gui` (3D Diegetic SurfaceGui)

use meshforge_engine::textures::hex_to_rgb_f32;
use super::roblox_script::{luau_c3, luau_str, safe_ident, RobloxUiExportOptions};
use super::types::UiGridSpec;

/// Emit `--!strict` reusable component factory helpers on `Builder` (when `polaris_module = true`).
pub(super) fn emit_polaris_component_factory(spec: &UiGridSpec) -> String {
    let (font_url, font_weight) = spec.resolve_roblox_font_face();
    let card_top = luau_c3(&spec.theme.card_bg_top, "#fff6e5");
    let card_bot = luau_c3(&spec.theme.card_bg_bot, "#f3dec0");
    let brd = luau_c3(spec.theme.harmonic_stroke_hex(), "#2c150b");
    let fg = luau_c3(&spec.theme.badge_fg, "#3a1c0e");
    let acc = luau_c3(&spec.theme.card_corner_accent, "#ffb830");
    let shc = luau_c3(spec.theme.cartoon_shadow_hex(), "#3a1c0e");

    let mut out = format!(
        r#"
local _TweenService = game:GetService("TweenService")
local _Debris = game:GetService("Debris")
local _FactoryFont = Font.new({font_url}, {font_weight})

local function _fLuma(c: Color3): number
	return 0.299 * c.R + 0.587 * c.G + 0.114 * c.B
end

local function _fCorner(p: Instance, r: number)
	local c = Instance.new("UICorner"); c.CornerRadius = UDim.new(math.clamp(r, 0, 0.5), 0); c.Parent = p
end

local function _fStroke(p: Instance, col: Color3, th: number, mode: Enum.ApplyStrokeMode)
	local maxTh = if mode == Enum.ApplyStrokeMode.Contextual then 0.08 else 0.025
	local s = Instance.new("UIStroke"); s.Color = col; s.Thickness = math.clamp(th, 0.004, maxTh)
	s.LineJoinMode = Enum.LineJoinMode.Round; s.ApplyStrokeMode = mode
	pcall(function() s.StrokeSizingMode = Enum.StrokeSizingMode.ScaledSize end)
	s.Parent = p
end

function Builder.BindMotion(btn: GuiButton)
	local sc = btn:FindFirstChildOfClass("UIScale") or Instance.new("UIScale", btn)
	btn.MouseEnter:Connect(function()
		_TweenService:Create(sc, TweenInfo.new(0.14, Enum.EasingStyle.Back, Enum.EasingDirection.Out), {{ Scale = 1.05 }}):Play()
	end)
	btn.MouseLeave:Connect(function()
		_TweenService:Create(sc, TweenInfo.new(0.14, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {{ Scale = 1.0 }}):Play()
	end)
	btn.MouseButton1Down:Connect(function()
		_TweenService:Create(sc, TweenInfo.new(0.07, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {{ Scale = 0.93 }}):Play()
	end)
	btn.MouseButton1Up:Connect(function()
		_TweenService:Create(sc, TweenInfo.new(0.16, Enum.EasingStyle.Back, Enum.EasingDirection.Out), {{ Scale = 1.04 }}):Play()
	end)
end

function Builder.CreateCard(parent: Instance, opts: {{ [string]: any }}?): Frame
	local o = opts or {{}}
	local card = Instance.new("Frame")
	card.Name = tostring(o.name or "Card")
	card.AnchorPoint = Vector2.new(0.5, 0.5)
	card.Size = o.size or UDim2.fromScale(1, 1)
	card.BackgroundColor3 = Color3.fromRGB(255, 255, 255)
	card.BorderSizePixel = 0
	card.LayoutOrder = tonumber(o.layoutOrder) or 1
	card.Parent = parent
	_fCorner(card, tonumber(o.radius) or 0.14)
	_fStroke(card, o.border or {brd}, 0.042, Enum.ApplyStrokeMode.Border)
	local grad = Instance.new("UIGradient"); grad.Rotation = 90
	grad.Color = ColorSequence.new(o.bgTop or {card_top}, o.bgBot or {card_bot}); grad.Parent = card

	if o.asset and o.asset ~= "" then
		local ic = Instance.new("ImageLabel")
		ic.Name = "Icon"; ic.AnchorPoint = Vector2.new(0.5, 0.5); ic.Position = UDim2.fromScale(0.5, 0.36)
		ic.Size = UDim2.fromScale(0.58, 0.44); ic.BackgroundTransparency = 1; ic.ScaleType = Enum.ScaleType.Fit
		ic.Image = tostring(o.asset); ic.Parent = card
		Instance.new("UIAspectRatioConstraint", ic).AspectRatio = 1
	end

	local title = Instance.new("TextLabel")
	title.Name = "Title"; title.AnchorPoint = Vector2.new(0.5, 0.5); title.Position = UDim2.fromScale(0.5, 0.66)
	title.Size = UDim2.fromScale(0.88, 0.18); title.BackgroundTransparency = 1; title.FontFace = _FactoryFont
	title.Text = tostring(o.title or o.text or "Item"); title.TextColor3 = o.fg or {fg}; title.TextScaled = true; title.Parent = card
	if _fLuma(title.TextColor3) >= 0.35 then _fStroke(title, {brd}, 0.04, Enum.ApplyStrokeMode.Contextual) end

	if o.sub and o.sub ~= "" then
		local sub = Instance.new("TextLabel")
		sub.Name = "Subtitle"; sub.AnchorPoint = Vector2.new(0.5, 0.5); sub.Position = UDim2.fromScale(0.5, 0.80)
		sub.Size = UDim2.fromScale(0.84, 0.13); sub.BackgroundTransparency = 1; sub.FontFace = _FactoryFont
		sub.Text = tostring(o.sub); sub.TextColor3 = o.subColor or {fg}; sub.TextScaled = true; sub.Parent = card
	end

	if o.cta and o.cta ~= "" then
		local btn = Instance.new("TextButton")
		btn.Name = "ActionBtn"; btn.AnchorPoint = Vector2.new(0.5, 0.5); btn.Position = UDim2.fromScale(0.5, 0.90)
		btn.Size = UDim2.fromScale(0.82, 0.18); btn.BackgroundColor3 = o.accent or {acc}; btn.AutoButtonColor = false
		btn.FontFace = _FactoryFont; btn.Text = tostring(o.cta); btn.TextColor3 = o.ctaFg or {fg}; btn.TextScaled = true; btn.Parent = card
		_fCorner(btn, 0.32); _fStroke(btn, {brd}, 0.045, Enum.ApplyStrokeMode.Border)
		Builder.BindMotion(btn)
		if type(o.onClick) == "function" then btn.Activated:Connect(o.onClick) end
	end
	return card
end

function Builder.CreatePill(parent: Instance, opts: {{ [string]: any }}?): Frame
	local o = opts or {{}}
	local pill = Instance.new("Frame")
	pill.Name = tostring(o.name or "Pill")
	pill.AnchorPoint = Vector2.new(0.5, 0.5)
	pill.Size = o.size or UDim2.fromScale(0.28, 0.86)
	pill.BackgroundColor3 = o.bg or {acc}; pill.BorderSizePixel = 0
	pill.LayoutOrder = tonumber(o.layoutOrder) or 1; pill.Parent = parent
	_fCorner(pill, 0.5); _fStroke(pill, o.border or {brd}, 0.045, Enum.ApplyStrokeMode.Border)
	local lbl = Instance.new("TextLabel")
	lbl.Name = "Label"; lbl.AnchorPoint = Vector2.new(0.5, 0.5); lbl.Position = UDim2.fromScale(0.5, 0.5)
	lbl.Size = UDim2.fromScale(0.86, 0.72); lbl.BackgroundTransparency = 1; lbl.FontFace = _FactoryFont
	lbl.Text = tostring(o.text or "0"); lbl.TextColor3 = o.fg or {fg}; lbl.TextScaled = true; lbl.Parent = pill
	if _fLuma(lbl.TextColor3) >= 0.35 then _fStroke(lbl, {brd}, 0.04, Enum.ApplyStrokeMode.Contextual) end
	return pill
end

function Builder.ShowToast(gui: Instance, msg: string, opts: {{ [string]: any }}?): Frame
	local o = opts or {{}}
	local dur = tonumber(o.duration) or 2.4
	local toast = Instance.new("Frame")
	toast.Name = "MeshForgeToast"; toast.AnchorPoint = Vector2.new(0.5, 0.5)
	toast.Position = UDim2.fromScale(0.5, -0.08); toast.Size = UDim2.fromScale(0.34, 0.065)
	toast.BackgroundColor3 = o.bg or {shc}; toast.BorderSizePixel = 0; toast.ZIndex = 90; toast.Parent = gui
	_fCorner(toast, 0.5); _fStroke(toast, o.accent or {acc}, 0.048, Enum.ApplyStrokeMode.Border)
	local lbl = Instance.new("TextLabel")
	lbl.AnchorPoint = Vector2.new(0.5, 0.5); lbl.Position = UDim2.fromScale(0.5, 0.5)
	lbl.Size = UDim2.fromScale(0.90, 0.72); lbl.BackgroundTransparency = 1; lbl.FontFace = _FactoryFont
	lbl.Text = msg; lbl.TextColor3 = o.fg or Color3.fromRGB(255, 255, 255); lbl.TextScaled = true; lbl.ZIndex = 91; lbl.Parent = toast
	_TweenService:Create(toast, TweenInfo.new(0.24, Enum.EasingStyle.Back, Enum.EasingDirection.Out), {{ Position = UDim2.fromScale(0.5, 0.09) }}):Play()
	task.delay(dur, function()
		if toast.Parent then
			_TweenService:Create(toast, TweenInfo.new(0.22, Enum.EasingStyle.Quad, Enum.EasingDirection.In), {{ Position = UDim2.fromScale(0.5, -0.08) }}):Play()
			_Debris:AddItem(toast, 0.26)
		end
	end)
	return toast
end
"#,
        font_url = luau_str(font_url),
        font_weight = font_weight,
        brd = brd,
        card_top = card_top,
        card_bot = card_bot,
        fg = fg,
        acc = acc,
        shc = shc,
    );

    // Emit custom `component <Name>` constructors declared in DSL
    for (idx, l) in spec.layers.iter().enumerate() {
        let Some(ref comp) = l.component_name else { continue; };
        let fn_name = safe_ident(comp, idx);
        let c_top = luau_c3(&l.bg_top, &spec.theme.card_bg_top);
        let c_bot = luau_c3(&l.bg_bot, &spec.theme.card_bg_bot);
        let c_brd = luau_c3(if l.border.is_empty() { spec.theme.harmonic_stroke_hex() } else { &l.border }, "#2c150b");
        let c_fg = luau_c3(&l.fg, "#ffffff");
        out.push_str(&format!(
            r#"
function Builder.Create{fn_name}(parent: Instance, opts: {{ [string]: any }}?): Frame
	local o = opts or {{}}
	o.name = o.name or {comp_str}
	o.title = o.title or o.text or {def_txt}
	o.sub = o.sub or {def_sub}
	o.bgTop = o.bgTop or {c_top}
	o.bgBot = o.bgBot or {c_bot}
	o.border = o.border or {c_brd}
	o.fg = o.fg or {c_fg}
	return Builder.CreateCard(parent, o)
end
"#,
            fn_name = fn_name,
            comp_str = luau_str(comp),
            def_txt = luau_str(&l.text),
            def_sub = luau_str(&l.sub_text),
            c_top = c_top,
            c_bot = c_bot,
            c_brd = c_brd,
            c_fg = c_fg,
        ));
    }

    out
}

/// Compile `mode=prompt` into an ultra-compact `--!strict` ProximityPromptService custom prompt module/script
/// with full Keyboard + Touch (tap/hold button) + Gamepad glyph support and compact single-row sizing.
pub(super) fn build_roblox_prompt_luau(spec: &UiGridSpec, opts: &RobloxUiExportOptions) -> String {
    let (font_url, font_weight) = spec.resolve_roblox_font_face();
    let card_l = spec.layers.first();
    let top_hex = card_l.map(|l| l.bg_top.as_str()).filter(|s| !s.is_empty()).unwrap_or(&spec.theme.card_bg_top);
    let bot_hex = card_l.map(|l| l.bg_bot.as_str()).filter(|s| !s.is_empty()).unwrap_or(&spec.theme.card_bg_bot);
    let brd_hex = card_l.map(|l| l.border.as_str()).filter(|s| !s.is_empty()).unwrap_or(spec.theme.harmonic_stroke_hex());
    let acc_hex = card_l.map(|l| l.accent.as_str()).filter(|s| !s.is_empty()).unwrap_or(&spec.theme.card_corner_accent);
    let fg_hex = card_l.map(|l| l.fg.as_str()).filter(|s| !s.is_empty()).unwrap_or(&spec.theme.badge_fg);
    let [fr, fg_c, fb] = hex_to_rgb_f32(fg_hex);
    let fg_dark = (0.299 * fr + 0.587 * fg_c + 0.114 * fb) < 0.35;
    let compact_mode = opts.compact || spec.layout_mode.to_lowercase().contains("compact");

    let header = if opts.polaris_module {
        "--!strict\n-- MeshForge Custom ProximityPrompt Controller (Scale-Only, Touch+Gamepad+Compact, Polaris Module)\nlocal PromptUI = {}\n\nfunction PromptUI.Init()\n"
    } else {
        "--!strict\n-- MeshForge Custom ProximityPrompt Controller (Scale-Only, Touch+Gamepad+Compact)\n"
    };
    let footer = if opts.polaris_module {
        "\nend\n\nreturn PromptUI\n"
    } else {
        "\nprint(\"[MeshForge PromptUI] Custom ProximityPromptService active\")\n"
    };

    format!(
        r#"{header}local ProximityPromptService = game:GetService("ProximityPromptService")
local UserInputService = game:GetService("UserInputService")
local TweenService = game:GetService("TweenService")
local Players = game:GetService("Players")

local THEME_FONT = Font.new({font_url}, {font_weight})
local BG_TOP = {bg_top}
local BG_BOT = {bg_bot}
local BORDER_COL = {brd}
local ACCENT_COL = {acc}
local FG_COL = {fg}
local SKIP_TEXT_STROKE = {skip_stroke}
local FORCE_COMPACT = {compact}

local GAMEPAD_GLYPHS: {{ [Enum.KeyCode]: string }} = {{
	[Enum.KeyCode.ButtonX] = "X",
	[Enum.KeyCode.ButtonY] = "Y",
	[Enum.KeyCode.ButtonA] = "A",
	[Enum.KeyCode.ButtonB] = "B",
	[Enum.KeyCode.ButtonR1] = "RB",
	[Enum.KeyCode.ButtonL1] = "LB",
	[Enum.KeyCode.ButtonR2] = "RT",
	[Enum.KeyCode.ButtonL2] = "LT",
}}

local function resolveKeyText(prompt: ProximityPrompt, inputType: Enum.ProximityPromptInputType?): string
	local isTouch = inputType == Enum.ProximityPromptInputType.Touch or (inputType == nil and UserInputService.TouchEnabled and not UserInputService.KeyboardEnabled)
	if isTouch then
		return if prompt.HoldDuration > 0 then "HOLD" else "TAP"
	end
	local isGamepad = inputType == Enum.ProximityPromptInputType.Gamepad or (inputType == nil and UserInputService.GamepadEnabled and not UserInputService.KeyboardEnabled)
	if isGamepad then
		return GAMEPAD_GLYPHS[prompt.GamepadKeyCode] or string.gsub(prompt.GamepadKeyCode.Name, "^Button", "")
	end
	return prompt.KeyboardKeyCode.Name
end

local activeGuis: {{ [ProximityPrompt]: BillboardGui }} = {{}}

local function makePromptGui(prompt: ProximityPrompt, inputType: Enum.ProximityPromptInputType?): BillboardGui
	local isCompact = FORCE_COMPACT or prompt.ObjectText == ""
	local bb = Instance.new("BillboardGui")
	bb.Name = "MeshForgePrompt"
	bb.AlwaysOnTop = true
	bb.Active = true
	bb.ClipsDescendants = false
	bb.Size = if isCompact then UDim2.fromScale(3.55, 0.98) else UDim2.fromScale(4.35, 1.24)
	bb.StudsOffset = Vector3.new(0, 2.1, 0)
	bb.Adornee = prompt.Parent

	local card = Instance.new("Frame")
	card.Name = "Card"; card.AnchorPoint = Vector2.new(0.5, 0.5); card.Position = UDim2.fromScale(0.5, 0.5)
	card.Size = UDim2.fromScale(0.94, 0.88); card.BackgroundColor3 = Color3.fromRGB(255, 255, 255); card.BorderSizePixel = 0; card.Parent = bb
	local cr = Instance.new("UICorner"); cr.CornerRadius = UDim.new(if isCompact then 0.34 else 0.26, 0); cr.Parent = card
	local st = Instance.new("UIStroke"); st.Color = BORDER_COL; st.Thickness = 0.05; st.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
	pcall(function() st.StrokeSizingMode = Enum.StrokeSizingMode.ScaledSize end); st.Parent = card
	local gr = Instance.new("UIGradient"); gr.Rotation = 90; gr.Color = ColorSequence.new(BG_TOP, BG_BOT); gr.Parent = card
	local sc = Instance.new("UIScale"); sc.Scale = 0.72; sc.Parent = card

	local key = Instance.new("Frame")
	key.Name = "Keycap"; key.AnchorPoint = Vector2.new(0.5, 0.5); key.Position = UDim2.fromScale(if isCompact then 0.16 else 0.17, 0.5)
	key.Size = UDim2.fromScale(if isCompact then 0.24 else 0.22, 0.70); key.BackgroundColor3 = ACCENT_COL; key.BorderSizePixel = 0; key.Parent = card
	Instance.new("UIAspectRatioConstraint", key).AspectRatio = 1
	local kcr = Instance.new("UICorner"); kcr.CornerRadius = UDim.new(0.28, 0); kcr.Parent = key
	local kst = Instance.new("UIStroke"); kst.Color = BORDER_COL; kst.Thickness = 0.06; kst.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
	pcall(function() kst.StrokeSizingMode = Enum.StrokeSizingMode.ScaledSize end); kst.Parent = key

	local klbl = Instance.new("TextLabel")
	klbl.Name = "KeyLabel"; klbl.AnchorPoint = Vector2.new(0.5, 0.5); klbl.Position = UDim2.fromScale(0.5, 0.5); klbl.Size = UDim2.fromScale(0.84, 0.78)
	klbl.BackgroundTransparency = 1; klbl.FontFace = THEME_FONT; klbl.Text = resolveKeyText(prompt, inputType)
	klbl.TextColor3 = FG_COL; klbl.TextScaled = true; klbl.Parent = key

	local act = Instance.new("TextLabel")
	act.Name = "Action"; act.AnchorPoint = Vector2.new(0.5, 0.5); act.Position = UDim2.fromScale(0.62, if isCompact then 0.50 else 0.37)
	act.Size = UDim2.fromScale(0.66, if isCompact then 0.58 else 0.42); act.BackgroundTransparency = 1; act.FontFace = THEME_FONT
	act.Text = if prompt.ActionText ~= "" then prompt.ActionText else "Interact"
	act.TextColor3 = FG_COL; act.TextScaled = true; act.TextXAlignment = Enum.TextXAlignment.Left; act.Parent = card
	if not SKIP_TEXT_STROKE then
		local ts = Instance.new("UIStroke"); ts.Color = BORDER_COL; ts.Thickness = 0.04; ts.ApplyStrokeMode = Enum.ApplyStrokeMode.Contextual
		pcall(function() ts.StrokeSizingMode = Enum.StrokeSizingMode.ScaledSize end); ts.Parent = act
	end

	if not isCompact then
		local obj = Instance.new("TextLabel")
		obj.Name = "Object"; obj.AnchorPoint = Vector2.new(0.5, 0.5); obj.Position = UDim2.fromScale(0.62, 0.73)
		obj.Size = UDim2.fromScale(0.66, 0.28); obj.BackgroundTransparency = 1; obj.FontFace = THEME_FONT
		obj.Text = prompt.ObjectText; obj.TextColor3 = FG_COL; obj.TextTransparency = 0.2; obj.TextScaled = true
		obj.TextXAlignment = Enum.TextXAlignment.Left; obj.Parent = card
	end

	local holdBar = Instance.new("Frame")
	holdBar.Name = "HoldFill"; holdBar.AnchorPoint = Vector2.new(0, 1); holdBar.Position = UDim2.fromScale(0.04, 0.96)
	holdBar.Size = UDim2.fromScale(0, 0.09); holdBar.BackgroundColor3 = ACCENT_COL; holdBar.BorderSizePixel = 0; holdBar.Parent = card
	local hcr = Instance.new("UICorner"); hcr.CornerRadius = UDim.new(0.5, 0); hcr.Parent = holdBar

	-- Interactive Touch / Click hit-target so mobile & mouse users can tap/hold the custom prompt
	local hitBtn = Instance.new("TextButton")
	hitBtn.Name = "TouchHit"; hitBtn.AnchorPoint = Vector2.new(0.5, 0.5); hitBtn.Position = UDim2.fromScale(0.5, 0.5)
	hitBtn.Size = UDim2.fromScale(1, 1); hitBtn.BackgroundTransparency = 1; hitBtn.Text = ""; hitBtn.Active = true; hitBtn.ZIndex = 10; hitBtn.Parent = card
	local holding = false
	hitBtn.InputBegan:Connect(function(inp)
		if inp.UserInputType == Enum.UserInputType.Touch or inp.UserInputType == Enum.UserInputType.MouseButton1 then
			holding = true
			prompt:InputHoldBegin()
		end
	end)
	hitBtn.InputEnded:Connect(function(inp)
		if holding and (inp.UserInputType == Enum.UserInputType.Touch or inp.UserInputType == Enum.UserInputType.MouseButton1) then
			holding = false
			prompt:InputHoldEnd()
		end
	end)

	local pg = Players.LocalPlayer and Players.LocalPlayer:FindFirstChildOfClass("PlayerGui")
	bb.Parent = pg or game:GetService("StarterGui")
	TweenService:Create(sc, TweenInfo.new(0.16, Enum.EasingStyle.Back, Enum.EasingDirection.Out), {{ Scale = 1.0 }}):Play()
	return bb
end

ProximityPromptService.PromptShown:Connect(function(prompt, inputType)
	if prompt.Style ~= Enum.ProximityPromptStyle.Custom then return end
	if activeGuis[prompt] then activeGuis[prompt]:Destroy() end
	activeGuis[prompt] = makePromptGui(prompt, inputType)
end)

ProximityPromptService.PromptHidden:Connect(function(prompt)
	local g = activeGuis[prompt]
	if g then g:Destroy(); activeGuis[prompt] = nil end
end)

ProximityPromptService.PromptButtonHoldBegan:Connect(function(prompt)
	local g = activeGuis[prompt]
	local fill = g and g:FindFirstChild("HoldFill", true)
	if fill and fill:IsA("Frame") and prompt.HoldDuration > 0 then
		TweenService:Create(fill, TweenInfo.new(prompt.HoldDuration, Enum.EasingStyle.Linear), {{ Size = UDim2.fromScale(0.92, 0.09) }}):Play()
	end
end)

ProximityPromptService.PromptButtonHoldEnded:Connect(function(prompt)
	local g = activeGuis[prompt]
	local fill = g and g:FindFirstChild("HoldFill", true)
	if fill and fill:IsA("Frame") then
		TweenService:Create(fill, TweenInfo.new(0.12), {{ Size = UDim2.fromScale(0, 0.09) }}):Play()
	end
end)
{footer}"#,
        header = header,
        footer = footer,
        font_url = luau_str(font_url),
        font_weight = font_weight,
        bg_top = luau_c3(top_hex, "#fff6e5"),
        bg_bot = luau_c3(bot_hex, "#f3dec0"),
        brd = luau_c3(brd_hex, "#2c150b"),
        acc = luau_c3(acc_hex, "#ffb830"),
        fg = luau_c3(fg_hex, "#3a1c0e"),
        skip_stroke = if fg_dark { "true" } else { "false" },
        compact = if compact_mode { "true" } else { "false" },
    )
}
