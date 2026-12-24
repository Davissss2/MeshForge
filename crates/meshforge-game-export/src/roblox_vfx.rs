// 1-Command Self-Contained Roblox Studio AAA Multi-Layer VFX Importer (.luau)
// Compiles MeshForge VfxStack / EmitterDef / VFX templates into native Roblox
// ParticleEmitter (Grid4x4 Flipbook + VelocityParallel Sparks + Ground Ring) + Beams + PointLight + Client Controller.

use meshforge_engine::scene::SceneEngine;
use meshforge_engine::textures::hex_to_rgb_f32;
use meshforge_engine::vfx::{vfx_template_stack, VfxStack};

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

fn rgb_u8(hex: &str) -> (u8, u8, u8) {
    let c = hex_to_rgb_f32(hex);
    (
        (c[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[2].clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn stack_palette_and_flavor(stack: &VfxStack) -> ((u8, u8, u8), (u8, u8, u8), (u8, u8, u8), &'static str) {
    let mut c1 = (255u8, 120u8, 24u8);
    let mut c2 = (255u8, 232u8, 110u8);
    let mut c3 = (255u8, 255u8, 240u8);
    let mut flavor = "aura";
    for l in &stack.layers {
        if !l.enabled || l.blend == "distort" {
            continue;
        }
        c1 = rgb_u8(&l.c1);
        c2 = rgb_u8(&l.c2);
        c3 = l.c3.as_deref().map(rgb_u8).unwrap_or((
            c2.0.saturating_add(45),
            c2.1.saturating_add(45),
            c2.2.saturating_add(45),
        ));
        let p = l.pattern.as_str();
        flavor = if p == "flames" || p == "fire" {
            "fire"
        } else if p == "bolt" || p == "arc_bolt" || p == "ridged" || p == "lightning" {
            "lightning"
        } else if p == "swirl" || p == "vortex" || p == "caustic" {
            "portal"
        } else if p == "slash" || p == "arc" || p == "trail" {
            "slash"
        } else if p == "rune" || p == "magic_circle" {
            "heal"
        } else {
            "aura"
        };
        break;
    }
    (c1, c2, c3, flavor)
}

/// Compile a MeshForge scene's VFX stack (or named VFX template) into a self-contained Roblox Studio Luau importer.
pub fn export_scene_roblox_vfx_luau(
    engine: &SceneEngine,
    template_opt: Option<&str>,
    target_opt: &str,
    texture_opt: &str,
    spawn_pos: [f32; 3],
    scale: f32,
) -> (String, String) {
    let stack = if let Some(t) = template_opt.filter(|s| !s.is_empty()) {
        vfx_template_stack(t, t)
    } else if let Some(st) = engine.state.vfx_stacks.values().next() {
        st.clone()
    } else {
        vfx_template_stack("aura", "aura")
    };

    let (c1, c2, c3, flavor) = stack_palette_and_flavor(&stack);
    let dur = stack.duration.clamp(0.4, 4.0);
    let is_add = stack.blend != "alpha";
    let safe_id = stack.id.replace(['\r', '\n'], " ");
    let sc = scale.clamp(0.25, 6.0);

    // Extra emitter overrides if scene explicitly defines particle emitters
    let (emit_rate, spark_rate, spread_deg) = if let Some(em) = engine.state.emitters.first() {
        (
            (em.count as f32 * 0.22).clamp(4.0, 14.0),
            (em.count as f32 * 0.45).clamp(10.0, 28.0),
            em.spread_deg.clamp(15.0, 180.0),
        )
    } else {
        match flavor {
            "fire" => (9.0, 18.0, 50.0),
            "lightning" => (7.0, 24.0, 180.0),
            "portal" => (6.0, 16.0, 180.0),
            "slash" => (8.0, 20.0, 85.0),
            "heal" => (6.0, 16.0, 40.0),
            _ => (7.0, 18.0, 55.0),
        }
    };

    let mut out = String::with_capacity(6144);
    out.push_str(&format!(
        "-- MeshForge Roblox AAA Multi-Layer VFX Importer (Flipbook 4x4 + VelocityParallel Sparks + Beams + PointLight)\n\
         -- VFX: {} | Flavor: {} | Target: {} | Scale: {:.2}\n\
         local VFX_NAME = {}\n\
         local FLAVOR = {}\n\
         local TARGET_NAME = {}\n\
         local TEXTURE_RAW = {}\n\
         local SPAWN_POS = Vector3.new({:.2}, {:.2}, {:.2})\n\
         local SCALE = {:.3}\n\
         local DURATION = {:.3}\n\
         local LIGHT_EMISSION = {}\n\
         local CORE_RATE = {:.1}\n\
         local SPARK_RATE = {:.1}\n\
         local SPREAD = {:.1}\n\
         local C1 = Color3.fromRGB({}, {}, {})\n\
         local C2 = Color3.fromRGB({}, {}, {})\n\
         local C3 = Color3.fromRGB({}, {}, {})\n\n",
        safe_id, flavor, if target_opt.is_empty() { "<auto>" } else { target_opt }, sc,
        luau_str(&safe_id),
        luau_str(flavor),
        luau_str(target_opt),
        luau_str(texture_opt),
        spawn_pos[0], spawn_pos[1], spawn_pos[2],
        sc, dur,
        if is_add { "1" } else { "0.25" },
        emit_rate, spark_rate, spread_deg,
        c1.0, c1.1, c1.2,
        c2.0, c2.1, c2.2,
        c3.0, c3.1, c3.2,
    ));
    out.push_str(ROBLOX_VFX_RUNTIME);
    (safe_id, out)
}

const ROBLOX_VFX_RUNTIME: &str = r#"local InsertService = game:GetService("InsertService")
local Selection = game:GetService("Selection")

local function resolveImg(raw)
    if type(raw) ~= "string" or raw == "" then return "" end
    if string.sub(raw, 1, 6) == "decal:" then
        local did = tonumber(string.sub(raw, 7))
        if did then
            local ok, m = pcall(function() return InsertService:LoadAsset(did) end)
            if ok and m then
                local d = m:FindFirstChildOfClass("Decal") or m:FindFirstChildWhichIsA("Decal", true)
                local tex = d and d.Texture or ""
                m:Destroy()
                if tex ~= "" then return tex end
            end
        end
        return ""
    end
    if string.match(raw, "^%d+$") then return "rbxassetid://" .. raw end
    return raw
end

local function findTargetAnchor()
    if TARGET_NAME ~= "" then
        local t = workspace:FindFirstChild(TARGET_NAME, true)
        if t then
            if t:IsA("BasePart") then return t, t.Parent end
            if t:IsA("Model") then
                local hrp = t:FindFirstChild("HumanoidRootPart") or t.PrimaryPart or t:FindFirstChildWhichIsA("BasePart", true)
                if hrp then return hrp, t end
            end
        end
    end
    for _, sel in ipairs(Selection:Get()) do
        if sel:IsA("BasePart") then return sel, sel.Parent end
        if sel:IsA("Model") then
            local hrp = sel:FindFirstChild("HumanoidRootPart") or sel.PrimaryPart or sel:FindFirstChildWhichIsA("BasePart", true)
            if hrp then return hrp, sel end
        end
    end
    return nil, workspace
end

local hostPart, hostContainer = findTargetAnchor()
local vfxFolderName = "MeshForgeVFX_" .. VFX_NAME
local old = (hostContainer or workspace):FindFirstChild(vfxFolderName)
if old then old:Destroy() end

local anchor = Instance.new("Part")
anchor.Name = vfxFolderName
anchor.Size = Vector3.new(0.5, 0.5, 0.5)
anchor.Transparency = 1
anchor.CanCollide = false
anchor.CanQuery = false
anchor.CanTouch = false
anchor.CastShadow = false
anchor.Massless = true
if hostPart then
    anchor.Anchored = false
    anchor.CFrame = hostPart.CFrame
    anchor.Parent = hostContainer
    local weld = Instance.new("WeldConstraint")
    weld.Part0 = hostPart
    weld.Part1 = anchor
    weld.Parent = anchor
else
    anchor.Anchored = true
    anchor.CFrame = CFrame.new(SPAWN_POS)
    anchor.Parent = workspace
end

anchor:SetAttribute("VFXEnabled", true)
anchor:SetAttribute("VFXScale", SCALE)
anchor:SetAttribute("VFXFlavor", FLAVOR)
anchor:SetAttribute("TriggerBurst", false)

local colorSeq = ColorSequence.new({
    ColorSequenceKeypoint.new(0.0, C2),
    ColorSequenceKeypoint.new(0.45, C1),
    ColorSequenceKeypoint.new(1.0, C1),
})

local resolvedTex = resolveImg(TEXTURE_RAW)
if resolvedTex == "" then
    warn("[MeshForge VFX] Missing Grid4x4 Flipbook texture ID (stock Roblox .dds fallbacks are disabled). Upload the generated *_flipbook_4x4.png or pass upload_assets=true.")
end

-- Layer 1: Core Energy / Flame / Flipbook 4x4 ParticleEmitter (Neutral #FFFFFF flipbook tinted by ColorSequence)
local core = Instance.new("ParticleEmitter")
core.Name = "CoreFlipbook"
core.Texture = resolvedTex
core.FlipbookLayout = Enum.ParticleFlipbookLayout.Grid4x4
core.FlipbookMode = Enum.ParticleFlipbookMode.Loop
core.FlipbookFramerate = NumberRange.new(14, 18)
core.Color = colorSeq
core.LightEmission = math.min(LIGHT_EMISSION, 0.85)
core.LightInfluence = 0
core.Brightness = 1.45
core.Rate = CORE_RATE
core.Lifetime = NumberRange.new(DURATION * 0.35, DURATION * 0.65)
core.Speed = NumberRange.new(1.4 * SCALE, 3.4 * SCALE)
core.SpreadAngle = Vector2.new(SPREAD, SPREAD)
core.RotSpeed = NumberRange.new(-75, 75)
core.Rotation = NumberRange.new(0, 360)
core.Drag = 2.2
core.EmissionDirection = Enum.NormalId.Top
core.Size = NumberSequence.new({
    NumberSequenceKeypoint.new(0.0, 0.55 * SCALE),
    NumberSequenceKeypoint.new(0.35, 1.45 * SCALE),
    NumberSequenceKeypoint.new(1.0, 0.12 * SCALE),
})
core.Transparency = NumberSequence.new({
    NumberSequenceKeypoint.new(0.0, 0.88),
    NumberSequenceKeypoint.new(0.25, 0.42),
    NumberSequenceKeypoint.new(0.75, 0.62),
    NumberSequenceKeypoint.new(1.0, 1.0),
})
core.Parent = anchor

-- Layer 2: VelocityParallel Anime Energy Sparks (uses real flipbook/custom asset — zero stock .dds fallback!)
local sparks = Instance.new("ParticleEmitter")
sparks.Name = "EnergySparks"
sparks.Texture = resolvedTex
sparks.FlipbookLayout = Enum.ParticleFlipbookLayout.Grid4x4
sparks.FlipbookMode = Enum.ParticleFlipbookMode.OneShot
sparks.Orientation = Enum.ParticleOrientation.VelocityParallel
sparks.Color = ColorSequence.new(C3, C1)
sparks.LightEmission = 1
sparks.LightInfluence = 0
sparks.Brightness = 2.6
sparks.Rate = SPARK_RATE
sparks.Lifetime = NumberRange.new(0.32, 0.75)
sparks.Speed = NumberRange.new(6.0 * SCALE, 12.0 * SCALE)
sparks.SpreadAngle = Vector2.new(180, 180)
sparks.Drag = 3.8
sparks.Squash = NumberSequence.new({
    NumberSequenceKeypoint.new(0.0, 1.0),
    NumberSequenceKeypoint.new(1.0, 2.0),
})
sparks.Size = NumberSequence.new({
    NumberSequenceKeypoint.new(0.0, 0.18 * SCALE),
    NumberSequenceKeypoint.new(0.45, 0.11 * SCALE),
    NumberSequenceKeypoint.new(1.0, 0.0),
})
sparks.Transparency = NumberSequence.new({
    NumberSequenceKeypoint.new(0.0, 0.05),
    NumberSequenceKeypoint.new(0.7, 0.28),
    NumberSequenceKeypoint.new(1.0, 1.0),
})
sparks.Parent = anchor

-- Layer 3: Ground Aura / Shockwave Ring (VelocityPerpendicular at feet)
local feetAtt = Instance.new("Attachment")
feetAtt.Name = "GroundRingAttachment"
feetAtt.Position = Vector3.new(0, hostPart and -2.6 or -2.2, 0)
feetAtt.Parent = anchor

local ring = Instance.new("ParticleEmitter")
ring.Name = "GroundAuraRing"
ring.Texture = resolvedTex
ring.FlipbookLayout = Enum.ParticleFlipbookLayout.Grid4x4
ring.FlipbookMode = Enum.ParticleFlipbookMode.OneShot
ring.Orientation = Enum.ParticleOrientation.VelocityPerpendicular
ring.Color = ColorSequence.new(C2, C1)
ring.LightEmission = 0.85
ring.LightInfluence = 0
ring.Brightness = 1.5
ring.Rate = 2.2
ring.Lifetime = NumberRange.new(0.95, 1.25)
ring.Speed = NumberRange.new(0.04, 0.08)
ring.EmissionDirection = Enum.NormalId.Top
ring.Size = NumberSequence.new({
    NumberSequenceKeypoint.new(0.0, 1.1 * SCALE),
    NumberSequenceKeypoint.new(0.65, 3.2 * SCALE),
    NumberSequenceKeypoint.new(1.0, 4.0 * SCALE),
})
ring.Transparency = NumberSequence.new({
    NumberSequenceKeypoint.new(0.0, 0.65),
    NumberSequenceKeypoint.new(0.45, 0.42),
    NumberSequenceKeypoint.new(1.0, 1.0),
})
ring.Parent = feetAtt

-- Layer 4: Twin Helical Scrolling Energy Beams
local function makeRibbon(name, radius, yBot, yTop, curve)
    local a0 = Instance.new("Attachment")
    a0.Name = name .. "_A0"
    a0.Position = Vector3.new(radius, yBot, 0)
    a0.Parent = anchor
    local a1 = Instance.new("Attachment")
    a1.Name = name .. "_A1"
    a1.Position = Vector3.new(-radius, yTop, 0)
    a1.Parent = anchor
    local bm = Instance.new("Beam")
    bm.Name = name
    bm.Attachment0 = a0
    bm.Attachment1 = a1
    bm.Color = ColorSequence.new(C2, C1)
    bm.LightEmission = 0.9
    bm.LightInfluence = 0
    bm.Brightness = 1.75
    bm.FaceCamera = true
    bm.CurveSize0 = curve * SCALE
    bm.CurveSize1 = -curve * SCALE
    bm.Width0 = 0.14 * SCALE
    bm.Width1 = 0.44 * SCALE
    bm.TextureSpeed = 2.4
    bm.TextureLength = 2.0
    bm.Transparency = NumberSequence.new({
        NumberSequenceKeypoint.new(0.0, 0.96),
        NumberSequenceKeypoint.new(0.3, 0.35),
        NumberSequenceKeypoint.new(0.75, 0.45),
        NumberSequenceKeypoint.new(1.0, 1.0),
    })
    bm.Parent = anchor
end
makeRibbon("EnergyRibbonA", 2.3 * SCALE, -2.0 * SCALE, 2.0 * SCALE, 2.6)
makeRibbon("EnergyRibbonB", -2.3 * SCALE, -1.6 * SCALE, 2.3 * SCALE, -2.6)

-- Layer 5: Pulsing PointLight + Client Orbit/Burst Controller
local light = Instance.new("PointLight")
light.Name = "VFXLight"
light.Color = C1
light.Brightness = 1.35
light.Range = 13 * SCALE
light.Parent = anchor

local ctrl = Instance.new("Script")
ctrl.Name = "MeshForgeVFXController"
ctrl.RunContext = Enum.RunContext.Client
ctrl.Source = [[local RunService = game:GetService("RunService")
local anchor = script.Parent
local light = anchor:FindFirstChild("VFXLight")
local a0 = anchor:FindFirstChild("EnergyRibbonA_A0")
local a1 = anchor:FindFirstChild("EnergyRibbonA_A1")
local b0 = anchor:FindFirstChild("EnergyRibbonB_A0")
local b1 = anchor:FindFirstChild("EnergyRibbonB_A1")
local baseR = a0 and a0.Position.X or 2.3
local t = 0

local function setEnabled(on)
    for _, d in ipairs(anchor:GetDescendants()) do
        if d:IsA("ParticleEmitter") or d:IsA("Beam") or d:IsA("PointLight") then
            d.Enabled = on
        end
    end
end

anchor:GetAttributeChangedSignal("VFXEnabled"):Connect(function()
    setEnabled(anchor:GetAttribute("VFXEnabled") ~= false)
end)

anchor:GetAttributeChangedSignal("TriggerBurst"):Connect(function()
    if anchor:GetAttribute("TriggerBurst") == true then
        anchor:SetAttribute("TriggerBurst", false)
        for _, d in ipairs(anchor:GetDescendants()) do
            if d:IsA("ParticleEmitter") then
                d:Emit(d.Name == "EnergySparks" and 28 or 10)
            end
        end
    end
end)

local conn = RunService.RenderStepped:Connect(function(dt)
    if not anchor.Parent then return end
    if anchor:GetAttribute("VFXEnabled") == false then return end
    t += dt
    local sc = tonumber(anchor:GetAttribute("VFXScale")) or 1.0
    local r = math.abs(baseR) * sc
    local ang = t * 2.8
    if a0 and a1 then
        a0.Position = Vector3.new(math.cos(ang) * r, -2.1 * sc, math.sin(ang) * r)
        a1.Position = Vector3.new(math.cos(ang + math.pi) * r, 2.2 * sc, math.sin(ang + math.pi) * r)
    end
    if b0 and b1 then
        local ang2 = -t * 2.2 + 1.57
        b0.Position = Vector3.new(math.cos(ang2) * r * 0.9, -1.7 * sc, math.sin(ang2) * r * 0.9)
        b1.Position = Vector3.new(math.cos(ang2 + math.pi) * r * 0.9, 2.4 * sc, math.sin(ang2 + math.pi) * r * 0.9)
    end
    if light then
        light.Brightness = 2.0 + math.sin(t * 7.5) * 0.65
    end
end)
anchor.Destroying:Connect(function() if conn then conn:Disconnect() end end)
]]
ctrl.Parent = anchor

print(string.format(
    "MESHFORGE VFX IMPORT OK -> %s (flavor=%s, texture=%s, host=%s)",
    anchor:GetFullName(), FLAVOR, resolvedTex ~= "" and resolvedTex or "<MISSING>", hostPart and hostPart:GetFullName() or "Workspace"
))
"#;
