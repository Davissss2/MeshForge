// MeshForge Hybrid 75% Native + 25% Light-Mesh Roblox Polaris VFX Module Compiler (`VfxPack.luau`)
// Exposes `VfxPack.Play(name, cframe, scale?, opts?)`:
//   - 75% Native: Grid4x4 Flipbook ParticleEmitter (accepts external Nano Banana flipbooks, ZERO stock .dds),
//     stacked scrolling Beams, Trail, VelocityParallel anime sparks, PointLight, Camera Shake & Debris cleanup
//   - 25% Light Accent Meshes (`vfx_arc`, `vfx_ring`, `vfx_dome`) with SurfaceAppearance AlphaMode=Transparency

use std::collections::HashMap;

use meshforge_engine::scene::SceneEngine;
use meshforge_engine::textures::hex_to_rgb_f32;
use meshforge_engine::vfx::vfx_template_stack;

fn luau_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            '\r' => {}
            _ => o.push(c),
        }
    }
    o.push('"');
    o
}

fn c3_hex(hex: &str) -> String {
    let c = hex_to_rgb_f32(hex);
    format!(
        "Color3.fromRGB({}, {}, {})",
        (c[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[2].clamp(0.0, 1.0) * 255.0).round() as u8
    )
}

#[derive(Clone, Debug, Default)]
pub struct RobloxVfxPackOptions {
    pub textures: HashMap<String, String>,     // effect_name -> rbxassetid://... (Nano Banana or MeshForge flipbook)
    pub accent_meshes: HashMap<String, String>,// "vfx_arc" | "vfx_ring" | "vfx_dome" -> rbxassetid://...
    pub accent_alpha_tex: String,              // optional SurfaceAppearance ColorMap for accent meshes
    pub default_shake: f32,                    // camera shake impulse (0..1)
}

/// Compile a `--!strict` Polaris `VfxPack.luau` module with `VfxPack.Play(name, cframe, scale, opts)`.
pub fn build_roblox_vfx_pack_luau(
    engine: &SceneEngine,
    primary_template: Option<&str>,
    primary_texture: &str,
    opts: &RobloxVfxPackOptions,
) -> String {
    let mut presets_luau = String::new();
    let mut names: Vec<String> = vec![
        "fireball".into(), "slash".into(), "shockwave".into(), "lightning".into(),
        "portal".into(), "holy".into(), "ice".into(), "ground_slam".into(),
    ];
    for k in engine.state.vfx_stacks.keys() {
        if !names.contains(k) { names.push(k.clone()); }
    }
    for k in opts.textures.keys() {
        if !names.contains(k) { names.push(k.clone()); }
    }
    if let Some(pt) = primary_template.filter(|s| !s.is_empty()) {
        if !names.iter().any(|n| n == pt) { names.push(pt.to_string()); }
    }

    for name in &names {
        let stack = engine.state.vfx_stacks.get(name).cloned()
            .unwrap_or_else(|| vfx_template_stack(name, name));
        let mut c1 = "#ff5500";
        let mut c2 = "#ffee77";
        let mut c3 = "#ffffff";
        for l in &stack.layers {
            if l.enabled && l.blend != "distort" {
                c1 = &l.c1;
                c2 = &l.c2;
                c3 = l.c3.as_deref().unwrap_or("#ffffff");
                break;
            }
        }
        let tex = opts.textures.get(name).map(|s| s.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(primary_texture);
        let accent_kind = if name.contains("slash") { "vfx_arc" }
            else if name.contains("slam") || name.contains("shock") || name.contains("portal") { "vfx_ring" }
            else { "vfx_dome" };
        let shake = if name.contains("slam") || name.contains("shock") || name.contains("fire") {
            opts.default_shake.max(0.35)
        } else {
            opts.default_shake.max(0.15)
        };
        presets_luau.push_str(&format!(
            "\t[{nm}] = {{ c1 = {c1}, c2 = {c2}, c3 = {c3}, dur = {dur:.2}, tex = {tex}, accent = {acc}, shake = {sh:.2} }},\n",
            nm = luau_str(name),
            c1 = c3_hex(c1), c2 = c3_hex(c2), c3 = c3_hex(c3),
            dur = stack.duration.clamp(0.4, 4.0),
            tex = luau_str(tex),
            acc = luau_str(accent_kind),
            sh = shake,
        ));
    }

    let arc_id = opts.accent_meshes.get("vfx_arc").map(|s| s.as_str()).unwrap_or("");
    let ring_id = opts.accent_meshes.get("vfx_ring").map(|s| s.as_str()).unwrap_or("");
    let dome_id = opts.accent_meshes.get("vfx_dome").map(|s| s.as_str()).unwrap_or("");

    format!(
        r#"--!strict
-- MeshForge Hybrid Roblox VFX Pack (75% Native Particle/Beam/Trail/Sparks + 25% Light Accent Meshes)
-- Usage: local VfxPack = require(ReplicatedStorage.Shared.VfxPack); VfxPack.Play("fireball", hrp.CFrame, 1.2)
local Debris = game:GetService("Debris")
local TweenService = game:GetService("TweenService")
local RunService = game:GetService("RunService")
local Players = game:GetService("Players")
local AssetService = game:GetService("AssetService")

export type VfxPreset = {{
	c1: Color3,
	c2: Color3,
	c3: Color3,
	dur: number,
	tex: string,
	accent: string,
	shake: number,
}}

export type PlayOpts = {{
	texture: string?,
	accentMeshId: string?,
	duration: number?,
	shake: number?,
	parent: Instance?,
	trailTarget: BasePart?,
}}

local VfxPack = {{}}

local ACCENT_MESHES: {{ [string]: string }} = {{
	vfx_arc = {arc_id},
	vfx_ring = {ring_id},
	vfx_dome = {dome_id},
}}
local ACCENT_ALPHA_TEX = {accent_tex}

local PRESETS: {{ [string]: VfxPreset }} = {{
{presets}}}

local function triggerCameraShake(intensity: number, dur: number)
	if intensity <= 0.01 or not RunService:IsClient() then return end
	local lp = Players.LocalPlayer
	local hum = lp and lp.Character and lp.Character:FindFirstChildOfClass("Humanoid")
	if not hum then return end
	task.spawn(function()
		local elapsed = 0
		while elapsed < dur and hum.Parent do
			local dt = RunService.RenderStepped:Wait()
			elapsed += dt
			local decay = math.max(0, 1 - elapsed / dur)
			local mag = intensity * decay * 0.9
			hum.CameraOffset = Vector3.new((math.random() - 0.5) * mag, (math.random() - 0.5) * mag, 0)
		end
		if hum.Parent then hum.CameraOffset = Vector3.zero end
	end)
end

function VfxPack.Register(name: string, preset: VfxPreset)
	PRESETS[name] = preset
end

function VfxPack.Play(name: string, cframe: CFrame, scale: number?, opts: PlayOpts?): BasePart
	local o = (opts or {{}}) :: PlayOpts
	local p = PRESETS[name] or PRESETS["fireball"]
	local sc = math.clamp(scale or 1.0, 0.2, 8.0)
	local dur = o.duration or p.dur
	local tex = if o.texture and o.texture ~= "" then o.texture else p.tex

	local root = Instance.new("Part")
	root.Name = "MFVfx_" .. name
	root.Size = Vector3.new(0.4, 0.4, 0.4)
	root.CFrame = cframe
	root.Anchored = true
	root.CanCollide = false
	root.CanQuery = false
	root.CanTouch = false
	root.Transparency = 1
	root.Parent = o.parent or workspace

	-- 1. Core Grid4x4 Flipbook ParticleEmitter (0 stock .dds fallbacks)
	local core = Instance.new("ParticleEmitter")
	core.Name = "CoreFlipbook"; core.Texture = tex
	core.FlipbookLayout = Enum.ParticleFlipbookLayout.Grid4x4
	core.FlipbookMode = Enum.ParticleFlipbookMode.OneShot
	core.Color = ColorSequence.new({{ ColorSequenceKeypoint.new(0, p.c2), ColorSequenceKeypoint.new(0.5, p.c1), ColorSequenceKeypoint.new(1, p.c1) }})
	core.LightEmission = 0.85; core.LightInfluence = 0; core.Brightness = 1.6
	core.Rate = 0; core.Lifetime = NumberRange.new(dur * 0.35, dur * 0.65)
	core.Speed = NumberRange.new(1.5 * sc, 4.0 * sc); core.SpreadAngle = Vector2.new(180, 180)
	core.Size = NumberSequence.new({{ NumberSequenceKeypoint.new(0, 0.6 * sc), NumberSequenceKeypoint.new(0.35, 1.8 * sc), NumberSequenceKeypoint.new(1, 0.1 * sc) }})
	core.Transparency = NumberSequence.new({{ NumberSequenceKeypoint.new(0, 0.1), NumberSequenceKeypoint.new(0.7, 0.45), NumberSequenceKeypoint.new(1, 1) }})
	core.Parent = root
	core:Emit(14)

	-- 2. VelocityParallel Anime Sparks
	local sparks = Instance.new("ParticleEmitter")
	sparks.Name = "VelocitySparks"; sparks.Texture = tex
	sparks.FlipbookLayout = Enum.ParticleFlipbookLayout.Grid4x4
	sparks.Orientation = Enum.ParticleOrientation.VelocityParallel
	sparks.Color = ColorSequence.new(p.c3, p.c1); sparks.LightEmission = 1; sparks.Brightness = 2.6
	sparks.Rate = 0; sparks.Lifetime = NumberRange.new(0.25, 0.55)
	sparks.Speed = NumberRange.new(8 * sc, 16 * sc); sparks.SpreadAngle = Vector2.new(180, 180); sparks.Drag = 4.5
	sparks.Squash = NumberSequence.new(1.2, 2.2); sparks.Size = NumberSequence.new(0.18 * sc, 0)
	sparks.Parent = root
	sparks:Emit(26)

	-- 3. Stacked Scrolling Energy Beam
	local a0 = Instance.new("Attachment"); a0.Position = Vector3.new(-1.8 * sc, 0, 0); a0.Parent = root
	local a1 = Instance.new("Attachment"); a1.Position = Vector3.new(1.8 * sc, 0, 0); a1.Parent = root
	local beam = Instance.new("Beam")
	beam.Attachment0 = a0; beam.Attachment1 = a1; beam.Texture = tex; beam.TextureSpeed = 3.2
	beam.Color = ColorSequence.new(p.c2, p.c1); beam.LightEmission = 1; beam.FaceCamera = true
	beam.CurveSize0 = 1.6 * sc; beam.CurveSize1 = -1.6 * sc; beam.Width0 = 0.25 * sc; beam.Width1 = 0.65 * sc
	beam.Transparency = NumberSequence.new({{ NumberSequenceKeypoint.new(0, 0.9), NumberSequenceKeypoint.new(0.3, 0.2), NumberSequenceKeypoint.new(1, 1) }})
	beam.Parent = root

	-- 4. Optional Trail (when trailTarget provided or slash/dash burst)
	local trailHost = o.trailTarget or root
	local t0 = Instance.new("Attachment"); t0.Position = Vector3.new(0, 0.5 * sc, 0); t0.Parent = trailHost
	local t1 = Instance.new("Attachment"); t1.Position = Vector3.new(0, -0.5 * sc, 0); t1.Parent = trailHost
	local trail = Instance.new("Trail")
	trail.Attachment0 = t0; trail.Attachment1 = t1; trail.Color = ColorSequence.new(p.c3, p.c1)
	trail.LightEmission = 1; trail.Lifetime = 0.28; trail.Transparency = NumberSequence.new(0.15, 1)
	trail.Parent = trailHost
	Debris:AddItem(t0, dur + 0.5); Debris:AddItem(t1, dur + 0.5); Debris:AddItem(trail, dur + 0.5)

	-- 5. PointLight Flash
	local light = Instance.new("PointLight")
	light.Color = p.c1; light.Brightness = 3.2; light.Range = 14 * sc; light.Parent = root
	TweenService:Create(light, TweenInfo.new(dur * 0.75, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {{ Brightness = 0 }}):Play()

	-- 6. 25% Light Accent Mesh (`vfx_arc` / `vfx_ring` / `vfx_dome`) with SurfaceAppearance AlphaMode=Transparency
	local meshId = o.accentMeshId or ACCENT_MESHES[p.accent] or ""
	if meshId ~= "" then
		local okMp, mp = pcall(function() return AssetService:CreateMeshPartAsync(Content.fromUri(meshId)) end)
		local accent: BasePart
		if okMp and mp then
			accent = mp
		else
			local fb = Instance.new("Part")
			local sm = Instance.new("SpecialMesh")
			sm.MeshType = Enum.MeshType.FileMesh; sm.MeshId = meshId
			if ACCENT_ALPHA_TEX ~= "" then sm.TextureId = ACCENT_ALPHA_TEX elseif tex ~= "" then sm.TextureId = tex end
			sm.Parent = fb
			accent = fb
		end
		accent.Name = "Accent_" .. p.accent; accent.CFrame = cframe
		accent.Size = Vector3.new(1.2, 1.2, 1.2) * sc; accent.Anchored = true; accent.CanCollide = false; accent.CastShadow = false
		accent.Material = Enum.Material.Neon; accent.Color = p.c2; accent.Transparency = 0.25; accent.Parent = root
		if accent:IsA("MeshPart") then
			local sa = Instance.new("SurfaceAppearance")
			sa.AlphaMode = Enum.AlphaMode.Transparency
			if ACCENT_ALPHA_TEX ~= "" then sa.ColorMap = ACCENT_ALPHA_TEX elseif tex ~= "" then sa.ColorMap = tex end
			sa.Parent = accent
		end
		TweenService:Create(accent, TweenInfo.new(dur * 0.55, Enum.EasingStyle.Cubic, Enum.EasingDirection.Out), {{
			Size = Vector3.new(3.8, 3.8, 3.8) * sc,
			Transparency = 1,
		}}):Play()
	end

	-- 7. Camera Shake & Debris Cleanup
	triggerCameraShake(o.shake or p.shake, math.min(0.42, dur * 0.4))
	Debris:AddItem(root, dur + 0.6)
	return root
end

return VfxPack
"#,
        arc_id = luau_str(arc_id),
        ring_id = luau_str(ring_id),
        dome_id = luau_str(dome_id),
        accent_tex = luau_str(&opts.accent_alpha_tex),
        presets = presets_luau,
    )
}
