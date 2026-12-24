// Universal Layer-1 Roblox Scene Layout & Smooth Terrain Assembler (.luau)
// Deduplicates repeated instances (uploads/loads each unique model once), exports Lighting + PointLights
// + ProximityPrompt anchors, and optionally compiles `terrain` objects into `Terrain:FillBlock` voxels.

use serde_json::Value;

use meshforge_engine::math::Vec3;
use meshforge_engine::scene::SceneEngine;
use meshforge_engine::textures::hex_to_rgb_f32;
use super::safe_name;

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

/// Compile any `terrain` meshes in the scene into a Roblox Studio `workspace.Terrain:FillBlock` Luau script.
pub fn build_roblox_terrain_luau(engine: &SceneEngine, grid_res: usize) -> String {
    let u_scale = engine.studs_scale();
    let terrains: Vec<_> = engine
        .state
        .objects
        .iter()
        .filter(|o| o.visible && !o.is_ref && o.kind == "terrain")
        .collect();
    if terrains.is_empty() {
        return String::new();
    }
    let g = grid_res.clamp(8, 32);
    let mut out = String::with_capacity(4096);
    out.push_str("-- MeshForge -> Roblox Smooth Terrain Compiler (Terrain:FillBlock)\n");
    out.push_str("local Terrain = workspace.Terrain\n");
    for t_obj in terrains {
        let mesh = engine.get_object_mesh(t_obj);
        if mesh.positions.is_empty() { continue; }
        let wm = engine.rest_world_matrix(&t_obj.id);
        let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        let mut pts = Vec::with_capacity(mesh.positions.len());
        for &vp in &mesh.positions {
            let wp = wm.transform_point(Vec3::from_arr(vp));
            let r = Vec3::new(-wp.x * u_scale, wp.y * u_scale, -wp.z * u_scale);
            mn = mn.min(r);
            mx = mx.max(r);
            pts.push(r);
        }
        let span_x = (mx.x - mn.x).max(4.0);
        let span_z = (mx.z - mn.z).max(4.0);
        let span_y = (mx.y - mn.y).max(1.0);
        let cell_x = span_x / g as f32;
        let cell_z = span_z / g as f32;
        let mut heights = vec![f32::MIN; g * g];
        for p in &pts {
            let ix = (((p.x - mn.x) / span_x) * (g - 1) as f32).round().clamp(0.0, (g - 1) as f32) as usize;
            let iz = (((p.z - mn.z) / span_z) * (g - 1) as f32).round().clamp(0.0, (g - 1) as f32) as usize;
            let idx = iz * g + ix;
            if p.y > heights[idx] { heights[idx] = p.y; }
        }
        out.push_str(&format!("-- Terrain '{}' ({}x{} cells, {:.1}x{:.1} studs)\n", t_obj.id, g, g, span_x, span_z));
        for iz in 0..g {
            for ix in 0..g {
                let h_val = heights[iz * g + ix];
                if !h_val.is_finite() || h_val <= f32::MIN * 0.5 { continue; }
                let cx = mn.x + (ix as f32 + 0.5) * cell_x;
                let cz = mn.z + (iz as f32 + 0.5) * cell_z;
                let h_norm = ((h_val - mn.y) / span_y).clamp(0.0, 1.0);
                let col_h = (h_val - mn.y + 4.0).max(4.0);
                let cy = h_val - col_h * 0.5;
                // Slope estimate from neighbor cells
                let h_l = if ix > 0 && heights[iz * g + ix - 1].is_finite() { heights[iz * g + ix - 1] } else { h_val };
                let h_r = if ix + 1 < g && heights[iz * g + ix + 1].is_finite() { heights[iz * g + ix + 1] } else { h_val };
                let slope = ((h_r - h_l).abs() / (cell_x * 2.0).max(0.1)).atan().to_degrees();
                let mat = if slope > 38.0 {
                    "Rock"
                } else if h_norm > 0.82 {
                    "Snow"
                } else if h_norm < 0.12 {
                    "Sand"
                } else {
                    "Grass"
                };
                out.push_str(&format!(
                    "Terrain:FillBlock(CFrame.new({:.2}, {:.2}, {:.2}), Vector3.new({:.2}, {:.2}, {:.2}), Enum.Material.{})\n",
                    cx, cy, cz, cell_x + 1.0, col_h, cell_z + 1.0, mat
                ));
            }
        }
    }
    out
}

/// Compile a full deduplicated Roblox scene/map layout script:
/// - Unique model templates loaded/cached ONCE (`InsertService:LoadAsset` or `ReplicatedStorage`/`Shared.AssetIds`)
/// - All repeated instances cloned & placed with exact CFrame + scale
/// - Scene `PointLight`s, `Lighting` mood, `ProximityPrompt` anchors, and optional Smooth Terrain voxels!
pub fn build_roblox_scene_layout_luau(
    engine: &SceneEngine,
    scene_name: &str,
    instances: &[Value],
    include_terrain: bool,
) -> String {
    let sname = safe_name(if scene_name.is_empty() { "MeshForgeScene" } else { scene_name });
    let u_scale = engine.studs_scale();

    // Collect deduplicated model catalog from explicit instances array
    let mut catalog: Vec<(String, String)> = Vec::new(); // (model_name, mesh_id)
    let mut inst_rows = String::new();
    for (idx, it) in instances.iter().enumerate() {
        let model = it.get("model").or_else(|| it.get("name")).and_then(|v| v.as_str()).unwrap_or("Prop");
        let mid = it.get("mesh_id").or_else(|| it.get("asset_id")).and_then(|v| v.as_str()).unwrap_or("");
        if !catalog.iter().any(|(m, _)| m == model) {
            catalog.push((model.to_string(), mid.to_string()));
        }
        let pos = it.get("pos").or_else(|| it.get("p")).or_else(|| it.get("position")).and_then(|v| v.as_array()).map(|a| {
            [
                a.first().and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                a.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                a.get(2).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
            ]
        }).unwrap_or([0.0; 3]);
        let rot = it.get("rot").or_else(|| it.get("r")).or_else(|| it.get("rotation")).and_then(|v| v.as_array()).map(|a| {
            [
                a.first().and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                a.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                a.get(2).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
            ]
        }).unwrap_or([0.0; 3]);
        let sc = it.get("scale").or_else(|| it.get("s")).and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
        let prompt = it.get("prompt").and_then(|v| v.as_str()).unwrap_or("");
        let label = it.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| format!("{}_{}", model, idx + 1));
        inst_rows.push_str(&format!(
            "\t{{ id = {}, model = {}, p = {{{:.2}, {:.2}, {:.2}}}, r = {{{:.2}, {:.2}, {:.2}}}, s = {:.3}, prompt = {} }},\n",
            luau_str(&label), luau_str(model),
            pos[0], pos[1], pos[2], rot[0], rot[1], rot[2], sc, luau_str(prompt),
        ));
    }

    let mut cat_rows = String::new();
    for (m, aid) in &catalog {
        cat_rows.push_str(&format!("\t[{}] = {},\n", luau_str(m), luau_str(aid)));
    }

    // Export scene point/spot lights
    let mut light_rows = String::new();
    for l in &engine.state.lights {
        if l.intensity <= 0.0 || l.kind == "dir" { continue; }
        let [r, g, b] = hex_to_rgb_f32(&l.color);
        let p = [-l.pos[0] * u_scale, l.pos[1] * u_scale, -l.pos[2] * u_scale];
        light_rows.push_str(&format!(
            "\t{{ n = {}, p = {{{:.2}, {:.2}, {:.2}}}, c = Color3.fromRGB({}, {}, {}), i = {:.2}, rng = {:.1} }},\n",
            luau_str(&l.id), p[0], p[1], p[2],
            (r * 255.0).round() as u8, (g * 255.0).round() as u8, (b * 255.0).round() as u8,
            l.intensity.clamp(0.1, 8.0), (l.intensity * 10.0).clamp(8.0, 48.0),
        ));
    }

    // Export ProximityPrompt anchors from scene sockets containing "prompt"
    let mut prompt_rows = String::new();
    for sk in &engine.state.sockets {
        if sk.id.to_lowercase().contains("prompt") {
            let wp = engine.resolve_anchor_world_pos_at(&sk.id, 0.0).unwrap_or(Vec3::from_arr(sk.pos));
            prompt_rows.push_str(&format!(
                "\t{{ n = {}, p = {{{:.2}, {:.2}, {:.2}}} }},\n",
                luau_str(&sk.id), -wp.x * u_scale, wp.y * u_scale, -wp.z * u_scale,
            ));
        }
    }

    let terrain_code = if include_terrain {
        build_roblox_terrain_luau(engine, 16)
    } else {
        String::new()
    };

    let clock_time = match engine.state.env.to_lowercase().as_str() {
        "night" | "night_moon" | "cosmic_horizon" | "void" => "22.5",
        "sunset" | "roblox_twilight" => "17.6",
        _ => "13.5",
    };

    format!(
        r#"-- MeshForge Deduplicated Roblox Scene / Map Layout Assembler
-- Scene: {sname} | Unique Models: {ucnt} | Instances: {icnt}
local InsertService = game:GetService("InsertService")
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local Lighting = game:GetService("Lighting")

local SCENE_NAME = {sname_q}
local MODEL_CATALOG: {{ [string]: string }} = {{
{cat_rows}}}
local INSTANCES = {{
{inst_rows}}}
local LIGHTS = {{
{light_rows}}}
local PROMPT_ANCHORS = {{
{prompt_rows}}}

-- Optional AssetIds.luau & anti-429 MaterialLibrary.luau lookup
local assetIds: {{ [string]: string }} = {{}}
local materialLib: any = nil
do
    local shared = ReplicatedStorage:FindFirstChild("Shared")
    local mod = shared and shared:FindFirstChild("AssetIds")
    if mod and mod:IsA("ModuleScript") then
        local ok, tbl = pcall(require, mod)
        if ok and type(tbl) == "table" then assetIds = tbl end
    end
    local mlMod = shared and shared:FindFirstChild("MaterialLibrary")
    if mlMod and mlMod:IsA("ModuleScript") then
        local ok, lib = pcall(require, mlMod)
        if ok and type(lib) == "table" then
            materialLib = lib
            if type(lib.InitTemplates) == "function" then pcall(lib.InitTemplates) end
        end
    end
end

local old = workspace:FindFirstChild(SCENE_NAME)
if old then old:Destroy() end
local sceneFolder = Instance.new("Folder")
sceneFolder.Name = SCENE_NAME
sceneFolder.Parent = workspace

-- Load each unique model template ONCE (zero duplicate LoadAsset calls!)
local templates: {{ [string]: Instance }} = {{}}
for mname, rawId in pairs(MODEL_CATALOG) do
    local idStr = if rawId ~= "" then rawId else (assetIds[mname .. "_Mesh"] or "")
    local num = tonumber(string.match(idStr, "%d+") or "")
    if num then
        local ok, loaded = pcall(function() return InsertService:LoadAsset(num) end)
        if ok and loaded then templates[mname] = loaded end
    end
    if not templates[mname] then
        local existing = ReplicatedStorage:FindFirstChild(mname, true) or workspace:FindFirstChild(mname, true)
        if existing then templates[mname] = existing end
    end
end

local spawned = 0
for _, it in ipairs(INSTANCES) do
    local tpl = templates[it.model]
    if tpl then
        local clone = tpl:Clone()
        clone.Name = it.id
        local cf = CFrame.new(it.p[1], it.p[2], it.p[3]) * CFrame.Angles(math.rad(it.r[1]), math.rad(it.r[2]), math.rad(it.r[3]))
        if clone:IsA("Model") then
            if math.abs(it.s - 1.0) > 1e-3 then pcall(function() clone:ScaleTo(clone:GetScale() * it.s) end) end
            clone:PivotTo(cf)
        elseif clone:IsA("BasePart") then
            clone.Size = clone.Size * it.s
            clone.CFrame = cf
        end
        if it.prompt ~= "" then
            local host = if clone:IsA("Model") then (clone.PrimaryPart or clone:FindFirstChildWhichIsA("BasePart", true)) else clone
            if host and host:IsA("BasePart") then
                local pp = Instance.new("ProximityPrompt")
                pp.ActionText = it.prompt
                pp.ObjectText = it.id
                pp.Parent = host
            end
        end
        if materialLib and type(materialLib.ApplyToModel) == "function" then
            pcall(materialLib.ApplyToModel, clone)
        end
        clone.Parent = sceneFolder
        spawned += 1
    end
end

if #LIGHTS > 0 then
    local lf = Instance.new("Folder")
    lf.Name = "SceneLights"
    lf.Parent = sceneFolder
    for _, ld in ipairs(LIGHTS) do
        local p = Instance.new("Part")
        p.Name = ld.n
        p.Size = Vector3.new(0.5, 0.5, 0.5)
        p.Position = Vector3.new(ld.p[1], ld.p[2], ld.p[3])
        p.Anchored = true; p.CanCollide = false; p.Transparency = 1
        local pl = Instance.new("PointLight")
        pl.Color = ld.c; pl.Brightness = ld.i; pl.Range = ld.rng; pl.Parent = p
        p.Parent = lf
    end
end

if #PROMPT_ANCHORS > 0 then
    local pf = Instance.new("Folder")
    pf.Name = "PromptAnchors"
    pf.Parent = sceneFolder
    for _, pa in ipairs(PROMPT_ANCHORS) do
        local p = Instance.new("Part")
        p.Name = pa.n
        p.Size = Vector3.new(1, 1, 1)
        p.Position = Vector3.new(pa.p[1], pa.p[2], pa.p[3])
        p.Anchored = true; p.CanCollide = false; p.Transparency = 1
        local pp = Instance.new("ProximityPrompt")
        pp.ActionText = "Interact"
        pp.ObjectText = pa.n
        pp.Parent = p
        p.Parent = pf
    end
end

Lighting.ClockTime = {clock_time}
{terrain_code}
print(string.format("[MeshForge Scene] Mounted %s (%d instances, %d unique templates)", SCENE_NAME, spawned, {ucnt}))
"#,
        sname = sname,
        sname_q = luau_str(&sname),
        ucnt = catalog.len(),
        icnt = instances.len(),
        cat_rows = cat_rows,
        inst_rows = inst_rows,
        light_rows = light_rows,
        prompt_rows = prompt_rows,
        clock_time = clock_time,
        terrain_code = terrain_code,
    )
}
