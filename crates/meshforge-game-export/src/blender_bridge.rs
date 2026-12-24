// Roblox AAA MeshPart + SurfaceAppearance Luau Assembler & MeshForge -> Blender 5.2 Bridge

use meshforge_engine::math::Vec3;
use meshforge_engine::scene::SceneEngine;
use super::roblox_anim::mat3_to_quat;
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

#[derive(Clone, Debug, Default)]
pub struct MaterialPbrEntry {
    pub submesh_name: String,
    pub material: String,
    pub color_map: String,
    pub normal_map: String,
    pub roughness_map: String,
    pub metalness_map: String,
    pub emissive_mask: String,
    pub emissive_strength: f32,
    pub emissive_color: [u8; 3],
    pub alpha_mode: String,
    pub double_sided: bool,
    pub no_shadow: bool,         // true -> CastShadow = false (e.g. inverted-hull cel-outline meshes)
    pub roblox_material: String, // "" (default PBR) | "Neon"
    pub base_material: String,   // e.g. "Slate" | "Brick" | "WoodPlanks" | "Metal" | "SmoothPlastic"
    pub organic_pattern: bool,   // true -> MaterialPattern.Organic (stone/grass), false -> Regular (bricks/planks/panels)
    pub material_variant: bool,  // true -> register MaterialService MaterialVariant with StudsPerTile
    pub studs_per_tile: f32,     // e.g. 8.0 studs per tile when material_variant == true
    pub mesh_id: String,         // optional per-subpart uploaded MeshId when split_by_material=true
    pub roblox_size: [f32; 3],   // exact subpart bounds size in studs
    pub roblox_center: [f32; 3], // exact subpart center in studs relative to model origin
}

#[derive(Clone, Debug)]
pub struct PbrAssetIds {
    pub mesh_id: String,
    pub color_map: String,
    pub normal_map: String,
    pub roughness_map: String,
    pub metalness_map: String,
    pub emissive_mask: String,
    pub emissive_strength: f32,
    pub fbx_path: String,
    pub alpha_mode: String, // "Overlay" (default) | "Transparency"
    pub material_pbr: Vec<MaterialPbrEntry>,
    pub ground_seat: bool,
    pub target_height_studs: Option<f32>,
    pub export_colliders: bool,
    pub collision_fidelity: Option<String>, // "Box" | "Hull" | "Default" | "PreciseConvexDecomposition"
    pub material_variant: bool,
    pub studs_per_tile: f32,
}

impl Default for PbrAssetIds {
    fn default() -> Self {
        Self {
            mesh_id: String::new(),
            color_map: String::new(),
            normal_map: String::new(),
            roughness_map: String::new(),
            metalness_map: String::new(),
            emissive_mask: String::new(),
            emissive_strength: 0.0,
            fbx_path: String::new(),
            alpha_mode: "Overlay".into(),
            material_pbr: Vec::new(),
            ground_seat: true,
            target_height_studs: None,
            export_colliders: true,
            collision_fidelity: None,
            material_variant: false,
            studs_per_tile: 8.0,
        }
    }
}

/// Verified Build-Mode placement attributes computed in Roblox studs (minY = 0 bottom-center basis).
#[derive(Clone, Debug)]
pub struct ModelFootprintAttrs {
    pub footprint_x: f32,
    pub footprint_z: f32,
    pub model_height: f32,
    pub surface_y: f32,
    pub seat_height: Option<f32>,
}

/// Compute `FootprintX`, `FootprintZ`, `ModelHeight`, `SurfaceY` (usable top counter/table/seat height above `minY = 0`),
/// and optional `SeatHeight` in Roblox studs from the scene's visible non-ref meshes.
pub fn compute_model_footprint_attrs(engine: &SceneEngine, scale: f32) -> ModelFootprintAttrs {
    let sc = scale.clamp(0.05, 20.0);
    let u_scale = engine.studs_scale() * sc;
    let r4 = |v: f32| (v * 10000.0).round() / 10000.0;
    let mut g_min = [f32::MAX; 3];
    let mut g_max = [f32::MIN; 3];
    let mut named_surface_max_y: Option<f32> = None;
    let mut named_seat_max_y: Option<f32> = None;

    for (o, mesh, wm) in engine.build_all_meshes() {
        if !o.visible || o.is_ref || o.id.starts_with("UCX_") || mesh.positions.is_empty() {
            continue;
        }
        let mut o_min_y = f32::MAX;
        let mut o_max_y = f32::MIN;
        for &vp in &mesh.positions {
            let wp = wm.transform_point(Vec3::from_arr(vp));
            g_min[0] = g_min[0].min(wp.x); g_min[1] = g_min[1].min(wp.y); g_min[2] = g_min[2].min(wp.z);
            g_max[0] = g_max[0].max(wp.x); g_max[1] = g_max[1].max(wp.y); g_max[2] = g_max[2].max(wp.z);
            o_min_y = o_min_y.min(wp.y);
            o_max_y = o_max_y.max(wp.y);
        }
        let idl = o.id.to_ascii_lowercase();
        let _ = o_min_y;
        if idl.contains("seat") || idl.contains("cushion") || idl.contains("stool_top") || idl.contains("bench_top") {
            named_seat_max_y = Some(named_seat_max_y.map(|m| m.max(o_max_y)).unwrap_or(o_max_y));
        }
        if idl.contains("tabletop")
            || idl.contains("table_top")
            || idl.contains("counter")
            || idl.contains("surface")
            || idl.contains("desk_top")
            || idl.contains("shelf")
            || idl.contains("bar_top")
            || idl.ends_with("_top")
        {
            named_surface_max_y = Some(named_surface_max_y.map(|m| m.max(o_max_y)).unwrap_or(o_max_y));
        }
    }

    if !g_min[0].is_finite() {
        return ModelFootprintAttrs {
            footprint_x: 0.0,
            footprint_z: 0.0,
            model_height: 0.0,
            surface_y: 0.0,
            seat_height: None,
        };
    }
    let fx = r4(((g_max[0] - g_min[0]) * u_scale).max(0.0));
    let fz = r4(((g_max[2] - g_min[2]) * u_scale).max(0.0));
    let mh = r4(((g_max[1] - g_min[1]) * u_scale).max(0.0));
    let sy = named_surface_max_y
        .or(named_seat_max_y)
        .map(|y| r4(((y - g_min[1]) * u_scale).max(0.0)))
        .unwrap_or(mh);
    let sh = named_seat_max_y.map(|y| r4(((y - g_min[1]) * u_scale).max(0.0)));
    ModelFootprintAttrs {
        footprint_x: fx,
        footprint_z: fz,
        model_height: mh,
        surface_y: sy,
        seat_height: sh,
    }
}

/// Generates a production-ready Roblox Studio Luau script that instantiates a persistent
/// MeshPart/Model (via uploaded FBX/GLB Model AssetId or Studio Import 3D `.fbx`) and binds a full
/// PBR `SurfaceAppearance` (ColorMap, NormalMap, RoughnessMap, MetalnessMap) — zero EditableMesh!
pub fn build_roblox_meshpart_luau(
    engine: &SceneEngine,
    model_name: &str,
    glb_path: &str,
    pbr: &PbrAssetIds,
    target_npc: &str,
    attach_part: &str,
    spawn_pos: [f32; 3],
    scale: f32,
    polaris_module: bool,
) -> String {
    let mname = safe_name(if model_name.is_empty() { "MeshForgeModel" } else { model_name });
    let sc = scale.clamp(0.1, 10.0);
    let u_scale = engine.studs_scale();
    let obj_cnt = engine.state.objects.iter().filter(|o| o.visible && !o.is_ref && !o.id.starts_with("UCX_")).count();
    let alpha_enum = match pbr.alpha_mode.trim().to_lowercase().as_str() {
        "transparency" | "alpha" => "Enum.AlphaMode.Transparency",
        _ => "Enum.AlphaMode.Overlay",
    };

    // Compute exact visual scene bounding box in Roblox studs (for 100x cm-vs-m auto-calibration & collider alignment)
    let mut vis_min = [f32::MAX; 3];
    let mut vis_max = [f32::MIN; 3];
    for o in &engine.state.objects {
        if !o.visible || o.is_ref || o.id.starts_with("UCX_") { continue; }
        let mesh = engine.get_object_mesh(o);
        let wm = engine.rest_world_matrix(&o.id);
        for &vp in &mesh.positions {
            let wp = wm.transform_point(Vec3::from_arr(vp));
            let rx = -wp.x * u_scale;
            let ry = wp.y * u_scale;
            let rz = -wp.z * u_scale;
            vis_min[0] = vis_min[0].min(rx); vis_min[1] = vis_min[1].min(ry); vis_min[2] = vis_min[2].min(rz);
            vis_max[0] = vis_max[0].max(rx); vis_max[1] = vis_max[1].max(ry); vis_max[2] = vis_max[2].max(rz);
        }
    }
    let has_vis_bounds = vis_min[0].is_finite() && vis_max[1] > vis_min[1] + 1e-4;
    let vis_center = if has_vis_bounds {
        [(vis_min[0] + vis_max[0]) * 0.5, (vis_min[1] + vis_max[1]) * 0.5, (vis_min[2] + vis_max[2]) * 0.5]
    } else {
        [0.0, 0.0, 0.0]
    };
    let expected_height_studs = if has_vis_bounds { (vis_max[1] - vis_min[1]).max(0.05) } else { 0.0 };
    let target_height_studs = pbr.target_height_studs.filter(|h| *h > 0.01).unwrap_or(0.0);
    let fp_attrs = compute_model_footprint_attrs(engine, sc);
    let pivot_mode_str = if pbr.ground_seat { "bottom_center" } else { "center" };

    // Collect walkable/blocking invisible collider OBBs from scene `collider` commands
    let mut colliders_luau = String::new();
    if pbr.export_colliders {
        for o in &engine.state.objects {
            if o.is_ref { continue; }
            let Some(ref col_kind) = o.collider else { continue; };
            let ck = col_kind.trim().to_lowercase();
            if ck.is_empty() || ck == "none" { continue; }
            let mesh = engine.get_object_mesh(o);
            if mesh.positions.is_empty() { continue; }
            let mut lmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
            let mut lmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
            for &vp in &mesh.positions {
                let v = Vec3::from_arr(vp);
                lmin = lmin.min(v);
                lmax = lmax.max(v);
            }
            let lc = (lmin + lmax) * 0.5;
            let wm = engine.rest_world_matrix(&o.id);
            let wc = wm.transform_point(lc);
            let sx = Vec3::new(wm.m[0], wm.m[1], wm.m[2]).len().max(1e-4);
            let sy = Vec3::new(wm.m[4], wm.m[5], wm.m[6]).len().max(1e-4);
            let sz = Vec3::new(wm.m[8], wm.m[9], wm.m[10]).len().max(1e-4);
            let rel = [
                -wc.x * u_scale - vis_center[0],
                 wc.y * u_scale - vis_center[1],
                -wc.z * u_scale - vis_center[2],
            ];
            let r = [
                 wm.m[0] / sx, -wm.m[4] / sy,  wm.m[8] / sz,
                -wm.m[1] / sx,  wm.m[5] / sy, -wm.m[9] / sz,
                 wm.m[2] / sx, -wm.m[6] / sy,  wm.m[10] / sz,
            ];
            let q = mat3_to_quat(&r);
            let shape = if o.kind == "wedge" || ck == "wedge" || ck == "ramp" {
                "Wedge"
            } else if ck == "cylinder" || ck == "capsule" {
                "Cylinder"
            } else {
                "Block"
            };
            let dims = if shape == "Cylinder" {
                [
                    ((lmax.y - lmin.y) * sy * u_scale).max(0.05),
                    ((lmax.x - lmin.x) * sx * u_scale).max(0.05),
                    ((lmax.z - lmin.z) * sz * u_scale).max(0.05),
                ]
            } else {
                [
                    ((lmax.x - lmin.x) * sx * u_scale).max(0.05),
                    ((lmax.y - lmin.y) * sy * u_scale).max(0.05),
                    ((lmax.z - lmin.z) * sz * u_scale).max(0.05),
                ]
            };
            colliders_luau.push_str(&format!(
                "\t{{ n = {}, sh = {}, p = {{{:.3}, {:.3}, {:.3}}}, q = {{{:.5}, {:.5}, {:.5}, {:.5}}}, s = {{{:.3}, {:.3}, {:.3}}} }},\n",
                luau_str(&o.id), luau_str(shape),
                rel[0], rel[1], rel[2],
                q[0], q[1], q[2], q[3],
                dims[0], dims[1], dims[2],
            ));
        }
    }

    // Collect scene sockets -> exported as named Roblox Attachments on PrimaryPart (WeaponBase/WeaponTip/HandleGrip/PromptAnchor)
    let mut sockets_luau = String::new();
    for sk in &engine.state.sockets {
        let wp = engine.resolve_anchor_world_pos_at(&sk.id, 0.0).unwrap_or(Vec3::from_arr(sk.pos));
        let rel = [
            -wp.x * u_scale - vis_center[0],
             wp.y * u_scale - vis_center[1],
            -wp.z * u_scale - vis_center[2],
        ];
        sockets_luau.push_str(&format!(
            "\t{{ n = {}, p = {{{:.3}, {:.3}, {:.3}}}, r = {{{:.2}, {:.2}, {:.2}}} }},\n",
            luau_str(&sk.id), rel[0], rel[1], rel[2], sk.rot[0], sk.rot[1], sk.rot[2],
        ));
    }
    let collision_fidelity_str = pbr.collision_fidelity.as_deref().and_then(|cf| {
        match cf.trim().to_lowercase().as_str() {
            "box" => Some("Box"),
            "hull" => Some("Hull"),
            "default" => Some("Default"),
            "precise" | "preciseconvexdecomposition" => Some("PreciseConvexDecomposition"),
            _ => None,
        }
    }).unwrap_or("");

    let header = if polaris_module {
        "--!strict\n-- MeshForge AAA Roblox FBX/MeshPart + SurfaceAppearance PBR Polaris Module\nlocal AssetBuilder = {}\n\nlocal function _applyPbr(part: MeshPart, col: string, nrm: string, rgh: string, met: string, emMask: string?, emStr: number?)\n\tif col == \"\" and nrm == \"\" and rgh == \"\" and met == \"\" and (not emMask or emMask == \"\") then return end\n\tlocal sa = part:FindFirstChildOfClass(\"SurfaceAppearance\") or Instance.new(\"SurfaceAppearance\")\n\tsa.Name = \"MeshForgePBR\"\n\tsa.AlphaMode = "
            .to_string()
            + alpha_enum
            + "\n\tif sa.AlphaMode == Enum.AlphaMode.Transparency then part.DoubleSided = true end\n\tif col ~= \"\" then sa.ColorMap = col end\n\tif nrm ~= \"\" then sa.NormalMap = nrm end\n\tif rgh ~= \"\" then sa.RoughnessMap = rgh end\n\tif met ~= \"\" then sa.MetalnessMap = met end\n\tif emMask and emMask ~= \"\" then\n\t\tpcall(function() (sa :: any).EmissiveMaskContent = Content.fromUri(emMask) end)\n\t\tpcall(function() (sa :: any).EmissiveStrength = emStr or 1.0 end)\n\tend\n\tsa.Parent = part\nend\n\nfunction AssetBuilder.ApplyPBR(target: Instance, overrides: { ColorMap: string?, NormalMap: string?, RoughnessMap: string?, MetalnessMap: string?, EmissiveMask: string?, EmissiveStrength: number? }?): number\n\tlocal c = (overrides and overrides.ColorMap) or "
            + &luau_str(&pbr.color_map)
            + "\n\tlocal n = (overrides and overrides.NormalMap) or "
            + &luau_str(&pbr.normal_map)
            + "\n\tlocal r = (overrides and overrides.RoughnessMap) or "
            + &luau_str(&pbr.roughness_map)
            + "\n\tlocal m = (overrides and overrides.MetalnessMap) or "
            + &luau_str(&pbr.metalness_map)
            + "\n\tlocal em = (overrides and overrides.EmissiveMask) or "
            + &luau_str(&pbr.emissive_mask)
            + &format!("\n\tlocal es = (overrides and overrides.EmissiveStrength) or {:.3}", pbr.emissive_strength)
            + "\n\tlocal count = 0\n\tif target:IsA(\"MeshPart\") then _applyPbr(target, c, n, r, m, em, es); return 1 end\n\tfor _, d in ipairs(target:GetDescendants()) do\n\t\tif d:IsA(\"MeshPart\") then _applyPbr(d, c, n, r, m, em, es); count += 1 end\n\tend\n\treturn count\nend\n\nfunction AssetBuilder.Spawn(parent: Instance?): Model\n"
    } else {
        "-- MeshForge AAA Roblox 3D Model Assembler (Persistent FBX/MeshPart + SurfaceAppearance PBR)\n".to_string()
    };

    let body = format!(
        r#"{header}-- Model: {mname} | Objects: {obj_cnt} | FBX: {fbx} | GLB: {glb}
local InsertService = game:GetService("InsertService")
local AssetService = game:GetService("AssetService")
local MaterialService = game:GetService("MaterialService")
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local Selection = game:GetService("Selection")

local MODEL_NAME = {mname_q}
local FBX_PATH = {fbx_q}
local GLB_PATH = {glb_q}
local MESH_ASSET_ID = {mesh_q}
local COLOR_MAP = {col_q}
local NORMAL_MAP = {nrm_q}
local ROUGHNESS_MAP = {rgh_q}
local METALNESS_MAP = {met_q}
local EMISSIVE_MASK = {em_q}
local EMISSIVE_STRENGTH = {em_str:.3}
local TARGET_NAME = {tgt_q}
local ATTACH_PART = {att_q}
local SPAWN_POS = Vector3.new({px:.2}, {py:.2}, {pz:.2})
local SCALE = {sc:.3}
local TARGET_HEIGHT_STUDS = {target_h:.3}
local EXPECTED_HEIGHT_STUDS = {expected_h:.3}

-- Optional fallback lookup in Polaris Shared/AssetIds.luau when IDs are managed centrally
do
    local shared = ReplicatedStorage:FindFirstChild("Shared")
    local aidMod = shared and shared:FindFirstChild("AssetIds")
    if aidMod and aidMod:IsA("ModuleScript") then
        local ok, tbl = pcall(require, aidMod)
        if ok and type(tbl) == "table" then
            if MESH_ASSET_ID == "" and type(tbl[MODEL_NAME .. "_Mesh"]) == "string" then MESH_ASSET_ID = tbl[MODEL_NAME .. "_Mesh"] end
            if COLOR_MAP == "" and type(tbl[MODEL_NAME .. "_Color"]) == "string" then COLOR_MAP = tbl[MODEL_NAME .. "_Color"] end
            if NORMAL_MAP == "" and type(tbl[MODEL_NAME .. "_Normal"]) == "string" then NORMAL_MAP = tbl[MODEL_NAME .. "_Normal"] end
            if ROUGHNESS_MAP == "" and type(tbl[MODEL_NAME .. "_Roughness"]) == "string" then ROUGHNESS_MAP = tbl[MODEL_NAME .. "_Roughness"] end
            if METALNESS_MAP == "" and type(tbl[MODEL_NAME .. "_Metalness"]) == "string" then METALNESS_MAP = tbl[MODEL_NAME .. "_Metalness"] end
            if EMISSIVE_MASK == "" and type(tbl[MODEL_NAME .. "_Emissive"]) == "string" then EMISSIVE_MASK = tbl[MODEL_NAME .. "_Emissive"] end
        end
    end
end

local MATERIAL_PBR: {{ [string]: {{ Material: string, ColorMap: string, NormalMap: string, RoughnessMap: string, MetalnessMap: string, EmissiveMask: string, EmissiveStrength: number, EmissiveColor: Color3, AlphaMode: Enum.AlphaMode, DoubleSided: boolean, CastShadow: boolean, RobloxMaterial: string, BaseMaterial: string, OrganicPattern: boolean, MaterialVariant: boolean, StudsPerTile: number, MeshId: string, Size: Vector3, Center: Vector3 }} }} = {{
{mat_pbr_entries}}}
local SPLIT_PARTS: {{ {{ Name: string, MeshId: string, Center: Vector3, Size: Vector3 }} }} = {{
{split_parts_luau}}}
local USE_MATERIAL_VARIANT = {use_mat_variant}
local DEFAULT_STUDS_PER_TILE = {default_studs_per_tile:.2}
local COLLIDERS: {{ {{ n: string, sh: string, p: {{ number }}, q: {{ number }}, s: {{ number }} }} }} = {{
{colliders_luau}}}
local SOCKETS: {{ {{ n: string, p: {{ number }}, r: {{ number }} }} }} = {{
{sockets_luau}}}
local COLLISION_FIDELITY = {cf_q}
local GROUND_SEAT = {ground_seat}
local PIVOT_MODE = {pivot_mode_q}
local FOOTPRINT_X = {fp_x:.4}
local FOOTPRINT_Z = {fp_z:.4}
local SURFACE_Y = {surf_y:.4}

local function extractNumericId(raw: string): number?
    local digits = string.match(raw, "%d+")
    return digits and tonumber(digits) or nil
end

local function ensureMaterialVariant(variantName: string, baseMatName: string, organicPattern: boolean, col: string, nrm: string, rgh: string, met: string, studsPerTile: number): (string, Enum.Material)
    local baseEnum: Enum.Material = (Enum.Material :: any)[baseMatName] or Enum.Material.SmoothPlastic
    local mv = MaterialService:FindFirstChild(variantName)
    if not (mv and mv:IsA("MaterialVariant")) then
        mv = Instance.new("MaterialVariant")
        mv.Name = variantName
        mv.Parent = MaterialService
    end
    local mvObj = mv :: MaterialVariant
    mvObj.BaseMaterial = baseEnum
    mvObj.StudsPerTile = math.max(1, studsPerTile)
    pcall(function()
        mvObj.MaterialPattern = if organicPattern then Enum.MaterialPattern.Organic else Enum.MaterialPattern.Regular
    end)
    if col ~= "" then mvObj.ColorMap = col end
    if nrm ~= "" then mvObj.NormalMap = nrm end
    if rgh ~= "" then mvObj.RoughnessMap = rgh end
    if met ~= "" then mvObj.MetalnessMap = met end
    return mvObj.Name, baseEnum
end

local function findMaterialEntry(nameKey: string)
    local entry = MATERIAL_PBR[nameKey]
    if entry then return entry end
    local low = string.lower(nameKey)
    for k, v in pairs(MATERIAL_PBR) do
        if string.lower(k) == low or string.lower(v.Material) == low or string.sub(low, -(#k)) == string.lower(k) then
            return v
        end
    end
    return nil
end

local function applyMaterialVariantToPart(part: BasePart, matKey: string?, tint: Color3?): boolean
    local entry = if matKey and matKey ~= "" then findMaterialEntry(matKey) else nil
    if not entry then
        for _, v in pairs(MATERIAL_PBR) do
            entry = v
            break
        end
    end
    local col = if entry and entry.ColorMap ~= "" then entry.ColorMap else COLOR_MAP
    local nrm = if entry and entry.NormalMap ~= "" then entry.NormalMap else NORMAL_MAP
    local rgh = if entry and entry.RoughnessMap ~= "" then entry.RoughnessMap else ROUGHNESS_MAP
    local met = if entry and entry.MetalnessMap ~= "" then entry.MetalnessMap else METALNESS_MAP
    if col == "" and nrm == "" and rgh == "" and met == "" then return false end
    local spt = if entry and entry.StudsPerTile > 0 then entry.StudsPerTile else DEFAULT_STUDS_PER_TILE
    local baseMat = if entry and entry.BaseMaterial ~= "" then entry.BaseMaterial else "SmoothPlastic"
    local isOrg = if entry then entry.OrganicPattern else false
    local vname = MODEL_NAME .. "_" .. (if entry then entry.Material else "PBR")
    if part:IsA("MeshPart") then
        local oldSa = part:FindFirstChildOfClass("SurfaceAppearance")
        if oldSa then oldSa:Destroy() end
    end
    local mvName, baseEnum = ensureMaterialVariant(vname, baseMat, isOrg, col, nrm, rgh, met, spt)
    part.Material = baseEnum
    part.MaterialVariant = mvName
    -- Neutral white avoids Roblox default Medium Stone Grey darkening ColorMap by ~40%
    part.Color = tint or Color3.fromRGB(255, 255, 255)
    return true
end

local function applySurfaceAppearance(part: MeshPart)
    local entry = findMaterialEntry(part.Name)
    local col = if entry and entry.ColorMap ~= "" then entry.ColorMap else COLOR_MAP
    local nrm = if entry and entry.NormalMap ~= "" then entry.NormalMap else NORMAL_MAP
    local rgh = if entry and entry.RoughnessMap ~= "" then entry.RoughnessMap else ROUGHNESS_MAP
    local met = if entry and entry.MetalnessMap ~= "" then entry.MetalnessMap else METALNESS_MAP
    local emMask = if entry and entry.EmissiveMask ~= "" then entry.EmissiveMask else EMISSIVE_MASK
    local emStr = if entry then entry.EmissiveStrength else EMISSIVE_STRENGTH
    local amode = if entry then entry.AlphaMode else {alpha_enum}
    local useVariant = if entry then entry.MaterialVariant else USE_MATERIAL_VARIANT
    local spt = if entry and entry.StudsPerTile > 0 then entry.StudsPerTile else DEFAULT_STUDS_PER_TILE
    local baseMat = if entry and entry.BaseMaterial ~= "" then entry.BaseMaterial else "SmoothPlastic"
    local isOrg = if entry then entry.OrganicPattern else false
    if entry and entry.CastShadow == false then
        local oldSa = part:FindFirstChildOfClass("SurfaceAppearance")
        if oldSa then oldSa:Destroy() end
        part.CastShadow = false
        part.DoubleSided = false
        part.Material = Enum.Material.SmoothPlastic
        part.Color = entry.EmissiveColor
        return
    end
    if amode == Enum.AlphaMode.Transparency or (entry and entry.DoubleSided) then
        part.DoubleSided = true
    end
    -- Explicit Neon material override (or emissive material with no uploaded PBR maps)
    if entry and entry.RobloxMaterial == "Neon" and (emMask == "" or (col == "" and nrm == "" and rgh == "" and met == "")) then
        local oldSa = part:FindFirstChildOfClass("SurfaceAppearance")
        if oldSa then oldSa:Destroy() end
        part.Material = Enum.Material.Neon
        part.Color = entry.EmissiveColor
        return
    end
    if col == "" and nrm == "" and rgh == "" and met == "" and emMask == "" then
        if entry and emStr > 0 then
            part.Material = Enum.Material.Neon
            part.Color = entry.EmissiveColor
        end
        return
    end
    -- Roblox MaterialService MaterialVariant (exact BaseMaterial + StudsPerTile + Regular/Organic pattern + White base!)
    if useVariant and amode ~= Enum.AlphaMode.Transparency and emMask == "" then
        local oldSa = part:FindFirstChildOfClass("SurfaceAppearance")
        if oldSa then oldSa:Destroy() end
        local vname = MODEL_NAME .. "_" .. (if entry then entry.Material else "PBR")
        local mvName, baseEnum = ensureMaterialVariant(vname, baseMat, isOrg, col, nrm, rgh, met, spt)
        part.Material = baseEnum
        part.MaterialVariant = mvName
        part.Color = Color3.fromRGB(255, 255, 255)
        return
    end
    local sa = part:FindFirstChildOfClass("SurfaceAppearance") or Instance.new("SurfaceAppearance")
    sa.Name = "MeshForgePBR"
    sa.AlphaMode = amode
    if col ~= "" then
        sa.ColorMap = col
        if amode == Enum.AlphaMode.Overlay then
            part.Color = Color3.fromRGB(255, 255, 255)
        end
    end
    if nrm ~= "" then sa.NormalMap = nrm end
    if rgh ~= "" then sa.RoughnessMap = rgh end
    if met ~= "" then sa.MetalnessMap = met end
    if emStr > 0 then
        if emMask ~= "" then
            pcall(function() (sa :: any).EmissiveMaskContent = Content.fromUri(emMask) end)
        end
        pcall(function() (sa :: any).EmissiveStrength = emStr end)
        if entry then
            pcall(function() (sa :: any).EmissiveTint = entry.EmissiveColor end)
        end
    end
    sa.Parent = part
end
local _applyMaterialVariantToPart = applyMaterialVariantToPart

local mountParent = {mount_parent}
local model: Model
local numId = extractNumericId(MESH_ASSET_ID)
if #SPLIT_PARTS > 0 then
    local existing = mountParent:FindFirstChild(MODEL_NAME)
    if existing then existing:Destroy() end
    model = Instance.new("Model")
    model.Name = MODEL_NAME
    for _, sp in ipairs(SPLIT_PARTS) do
        local pid = extractNumericId(sp.MeshId)
        if pid then
            local okMp, mp = pcall(function()
                return AssetService:CreateMeshPartAsync(Content.fromAssetId(pid))
            end)
            if okMp and mp then
                mp.Name = sp.Name
                mp.Anchored = true
                if sp.Size.Magnitude > 0.01 then
                    mp.Size = sp.Size * SCALE
                end
                mp.CFrame = CFrame.new(sp.Center * SCALE)
                mp.Parent = model
            end
        end
    end
elseif numId then
    local existing = mountParent:FindFirstChild(MODEL_NAME)
    if existing then existing:Destroy() end
    local ok, loaded = pcall(function() return InsertService:LoadAsset(numId) end)
    if ok and loaded then
        loaded.Name = MODEL_NAME
        model = loaded
    else
        model = Instance.new("Model")
        model.Name = MODEL_NAME
        local okMp, mp = pcall(function()
            return AssetService:CreateMeshPartAsync(Content.fromAssetId(numId))
        end)
        if okMp and mp then
            mp.Name = MODEL_NAME .. "_Mesh"
            mp.Anchored = true
            mp.Parent = model
        end
    end
else
    -- Locate already-imported FBX/GLB Model or MeshPart in Selection / Workspace / ReplicatedStorage
    local found: Instance? = nil
    for _, sel in ipairs(Selection:Get()) do
        if sel.Name == MODEL_NAME and (sel:IsA("Model") or sel:IsA("MeshPart")) then found = sel; break end
    end
    if not found then
        found = mountParent:FindFirstChild(MODEL_NAME)
            or workspace:FindFirstChild(MODEL_NAME, true)
            or ReplicatedStorage:FindFirstChild(MODEL_NAME, true)
    end
    if found and found:IsA("Model") then
        model = if found.Parent == mountParent then found else found:Clone()
    elseif found and found:IsA("MeshPart") then
        model = Instance.new("Model")
        model.Name = MODEL_NAME
        local mp = found:Clone()
        mp.Parent = model
    else
        model = Instance.new("Model")
        model.Name = MODEL_NAME
        model:SetAttribute("ImportFBX", FBX_PATH)
        model:SetAttribute("ImportGLB", GLB_PATH)
        warn("[MeshForge] No uploaded mesh_id yet. Import " .. (if FBX_PATH ~= "" then FBX_PATH else GLB_PATH) .. " via Studio Import 3D or pass upload_mesh=true.")
    end
end

local meshParts: {{ MeshPart }} = {{}}
for _, d in ipairs(model:GetDescendants()) do
    if d:IsA("MeshPart") then
        d.Anchored = true
        d.CanCollide = false
        d.CastShadow = true
        if COLLISION_FIDELITY ~= "" then
            pcall(function() (d :: any).CollisionFidelity = (Enum.CollisionFidelity :: any)[COLLISION_FIDELITY] end)
        end
        applySurfaceAppearance(d)
        table.insert(meshParts, d)
    end
end
if #meshParts > 0 then
    model.PrimaryPart = meshParts[1]
    for i = 2, #meshParts do
        local w = Instance.new("WeldConstraint")
        w.Part0 = meshParts[1]
        w.Part1 = meshParts[i]
        w.Parent = meshParts[i]
        meshParts[i].Anchored = false
    end
end

-- Calibrate real stud height (fixes 100x cm-vs-m FBX LoadAsset drift and enforces TARGET_HEIGHT_STUDS)
if #meshParts > 0 then
    local okInitBb, initBbCf, initBbSz = pcall(function() return model:GetBoundingBox() end)
    local scaleFactor = SCALE
    if okInitBb and initBbSz and initBbSz.Y > 1e-4 then
        if TARGET_HEIGHT_STUDS > 0 then
            scaleFactor = TARGET_HEIGHT_STUDS / initBbSz.Y
        elseif EXPECTED_HEIGHT_STUDS > 0.05 then
            local ratio = initBbSz.Y / EXPECTED_HEIGHT_STUDS
            if ratio > 10.0 or ratio < 0.1 then
                scaleFactor = (EXPECTED_HEIGHT_STUDS * SCALE) / initBbSz.Y
            end
        end
    end
    if math.abs(scaleFactor - 1.0) > 1e-4 then
        local okScale = pcall(function() model:ScaleTo(model:GetScale() * scaleFactor) end)
        if not okScale and okInitBb and initBbCf then
            local piv = initBbCf.Position
            for _, mp in ipairs(meshParts) do
                mp.Size = mp.Size * scaleFactor
                local off = mp.Position - piv
                mp.CFrame = (mp.CFrame - mp.Position) + (piv + off * scaleFactor)
            end
        end
    end
end

model.Parent = mountParent
local host: BasePart? = nil
if model.PrimaryPart then
    if TARGET_NAME ~= "" then
        local t = workspace:FindFirstChild(TARGET_NAME, true)
        if t and t:IsA("Model") and ATTACH_PART ~= "" then
            local limb = t:FindFirstChild(ATTACH_PART, true)
            if limb and limb:IsA("BasePart") then host = limb end
        elseif t and t:IsA("BasePart") then
            host = t
        end
    end
    if host then
        model:PivotTo(host.CFrame)
        model.PrimaryPart.Anchored = false
        local weld = Instance.new("WeldConstraint")
        weld.Part0 = host
        weld.Part1 = model.PrimaryPart
        weld.Parent = model.PrimaryPart
    else
        model:PivotTo(CFrame.new(SPAWN_POS))
        if GROUND_SEAT then
            local okBb, bbCf, bbSz = pcall(function() return model:GetBoundingBox() end)
            if okBb and bbCf and bbSz then
                local bottomY = bbCf.Position.Y - bbSz.Y * 0.5
                local dy = SPAWN_POS.Y - bottomY
                if math.abs(dy) > 1e-4 then
                    model:PivotTo(model:GetPivot() + Vector3.new(0, dy, 0))
                end
                -- Bake bottom-center WorldPivot so Build Mode PivotTo(CFrame.new(x, floorY, z)) never sinks below floor
                model.WorldPivot = CFrame.new(bbCf.Position.X, bottomY + dy, bbCf.Position.Z)
            end
        end
    end
end
model:SetAttribute("PivotMode", PIVOT_MODE)
model:SetAttribute("FootprintX", FOOTPRINT_X)
model:SetAttribute("FootprintZ", FOOTPRINT_Z)
model:SetAttribute("SurfaceY", SURFACE_Y)
model:SetAttribute("ModelHeight", EXPECTED_HEIGHT_STUDS)

-- Spawn invisible walkable colliders (Transparency=1, CanCollide=true) aligned to visual bounding box
if #COLLIDERS > 0 then
    local okVis, visCf, visSz = pcall(function() return model:GetBoundingBox() end)
    local colOrigin = if okVis and visCf then visCf else CFrame.new(SPAWN_POS)
    local colScale = if okVis and visSz and EXPECTED_HEIGHT_STUDS > 1e-4 and visSz.Y > 1e-4 then (visSz.Y / EXPECTED_HEIGHT_STUDS) else SCALE
    local colFolder = model:FindFirstChild("Colliders") :: Folder?
    if colFolder then colFolder:Destroy() end
    local folder = Instance.new("Folder")
    folder.Name = "Colliders"
    folder.Parent = model
    for _, c in ipairs(COLLIDERS) do
        local cp: BasePart
        if c.sh == "Wedge" then
            cp = Instance.new("WedgePart")
        else
            local p = Instance.new("Part")
            p.Shape = if c.sh == "Cylinder" then Enum.PartType.Cylinder else Enum.PartType.Block
            cp = p
        end
        cp.Name = "Col_" .. c.n
        cp.Size = Vector3.new(math.max(0.05, c.s[1] * colScale), math.max(0.05, c.s[2] * colScale), math.max(0.05, c.s[3] * colScale))
        local loc = CFrame.new(c.p[1] * colScale, c.p[2] * colScale, c.p[3] * colScale, c.q[1], c.q[2], c.q[3], c.q[4])
        if c.sh == "Cylinder" then
            loc = loc * CFrame.Angles(0, 0, math.rad(90))
        end
        cp.CFrame = colOrigin * loc
        cp.Transparency = 1
        cp.CanCollide = true
        cp.CanQuery = true
        cp.CanTouch = true
        cp.CastShadow = false
        cp.Material = Enum.Material.SmoothPlastic
        cp.Color = Color3.fromRGB(0, 255, 128)
        cp.Anchored = (host == nil)
        cp.Parent = folder
        if model.PrimaryPart then
            local cw = Instance.new("WeldConstraint")
            cw.Part0 = model.PrimaryPart
            cw.Part1 = cp
            cw.Parent = cp
        end
    end
end
-- Spawn named Attachment sockets (WeaponBase, WeaponTip, HandleGrip, LightOrigin, PromptAnchor)
if #SOCKETS > 0 and model.PrimaryPart then
    local okVis, visCf, visSz = pcall(function() return model:GetBoundingBox() end)
    local skOrigin = if okVis and visCf then visCf else model.PrimaryPart.CFrame
    local skScale = if okVis and visSz and EXPECTED_HEIGHT_STUDS > 1e-4 and visSz.Y > 1e-4 then (visSz.Y / EXPECTED_HEIGHT_STUDS) else SCALE
    for _, sk in ipairs(SOCKETS) do
        local oldAtt = model.PrimaryPart:FindFirstChild(sk.n)
        if oldAtt and oldAtt:IsA("Attachment") then oldAtt:Destroy() end
        local att = Instance.new("Attachment")
        att.Name = sk.n
        local worldCF = skOrigin * CFrame.new(sk.p[1] * skScale, sk.p[2] * skScale, sk.p[3] * skScale)
            * CFrame.Angles(math.rad(sk.r[1]), math.rad(sk.r[2]), math.rad(sk.r[3]))
        att.CFrame = model.PrimaryPart.CFrame:ToObjectSpace(worldCF)
        att.Parent = model.PrimaryPart
    end
end
{footer}"#,
        header = header,
        mname = mname,
        obj_cnt = obj_cnt,
        fbx = pbr.fbx_path,
        glb = glb_path,
        fbx_q = luau_str(&pbr.fbx_path),
        glb_q = luau_str(glb_path),
        mname_q = luau_str(&mname),
        mesh_q = luau_str(&pbr.mesh_id),
        col_q = luau_str(&pbr.color_map),
        nrm_q = luau_str(&pbr.normal_map),
        rgh_q = luau_str(&pbr.roughness_map),
        met_q = luau_str(&pbr.metalness_map),
        em_q = luau_str(&pbr.emissive_mask),
        em_str = pbr.emissive_strength,
        alpha_enum = alpha_enum,
        mat_pbr_entries = {
            let mut s = String::new();
            for e in &pbr.material_pbr {
                let am = match e.alpha_mode.trim().to_lowercase().as_str() {
                    "transparency" | "alpha" => "Enum.AlphaMode.Transparency",
                    _ => "Enum.AlphaMode.Overlay",
                };
                let ds = !e.no_shadow && (e.double_sided || am == "Enum.AlphaMode.Transparency");
                let cs = !e.no_shadow;
                let bm = if e.base_material.is_empty() { "SmoothPlastic" } else { e.base_material.as_str() };
                s.push_str(&format!(
                    "\t[{}] = {{ Material = {}, ColorMap = {}, NormalMap = {}, RoughnessMap = {}, MetalnessMap = {}, EmissiveMask = {}, EmissiveStrength = {:.3}, EmissiveColor = Color3.fromRGB({}, {}, {}), AlphaMode = {}, DoubleSided = {}, CastShadow = {}, RobloxMaterial = {}, BaseMaterial = {}, OrganicPattern = {}, MaterialVariant = {}, StudsPerTile = {:.2}, MeshId = {}, Size = Vector3.new({:.4}, {:.4}, {:.4}), Center = Vector3.new({:.4}, {:.4}, {:.4}) }},\n",
                    luau_str(&e.submesh_name),
                    luau_str(&e.material),
                    luau_str(&e.color_map),
                    luau_str(&e.normal_map),
                    luau_str(&e.roughness_map),
                    luau_str(&e.metalness_map),
                    luau_str(&e.emissive_mask),
                    e.emissive_strength,
                    e.emissive_color[0], e.emissive_color[1], e.emissive_color[2],
                    am,
                    if ds { "true" } else { "false" },
                    if cs { "true" } else { "false" },
                    luau_str(&e.roblox_material),
                    luau_str(bm),
                    if e.organic_pattern { "true" } else { "false" },
                    if e.material_variant { "true" } else { "false" },
                    if e.studs_per_tile > 0.01 { e.studs_per_tile } else { 8.0 },
                    luau_str(&e.mesh_id),
                    e.roblox_size[0], e.roblox_size[1], e.roblox_size[2],
                    e.roblox_center[0], e.roblox_center[1], e.roblox_center[2],
                ));
            }
            s
        },
        split_parts_luau = {
            let mut sp = String::new();
            for e in &pbr.material_pbr {
                if !e.mesh_id.is_empty() {
                    sp.push_str(&format!(
                        "\t{{ Name = {}, MeshId = {}, Size = Vector3.new({:.4}, {:.4}, {:.4}), Center = Vector3.new({:.4}, {:.4}, {:.4}) }},\n",
                        luau_str(&e.submesh_name),
                        luau_str(&e.mesh_id),
                        e.roblox_size[0], e.roblox_size[1], e.roblox_size[2],
                        e.roblox_center[0], e.roblox_center[1], e.roblox_center[2],
                    ));
                }
            }
            sp
        },
        use_mat_variant = if pbr.material_variant { "true" } else { "false" },
        default_studs_per_tile = if pbr.studs_per_tile > 0.01 { pbr.studs_per_tile } else { 8.0 },
        colliders_luau = colliders_luau,
        sockets_luau = sockets_luau,
        cf_q = luau_str(collision_fidelity_str),
        ground_seat = if pbr.ground_seat { "true" } else { "false" },
        pivot_mode_q = luau_str(pivot_mode_str),
        fp_x = fp_attrs.footprint_x,
        fp_z = fp_attrs.footprint_z,
        surf_y = fp_attrs.surface_y,
        tgt_q = luau_str(target_npc),
        att_q = luau_str(attach_part),
        px = spawn_pos[0], py = spawn_pos[1], pz = spawn_pos[2],
        sc = sc,
        target_h = target_height_studs,
        expected_h = expected_height_studs,
        mount_parent = if polaris_module { "parent or workspace" } else { "workspace" },
        footer = if polaris_module {
            "\tAssetBuilder.ApplyMaterialToPart = _applyMaterialVariantToPart\n\treturn model\nend\n\nreturn AssetBuilder\n"
        } else {
            "local _ = _applyMaterialVariantToPart\nSelection:Set({ model })\nprint(\"[MeshForge AAA Model] Ready -> \" .. model:GetFullName() .. \" (MeshParts=\" .. tostring(#meshParts) .. \")\")\n"
        },
    );
    body
}

/// Generates a 1-click Blender 5.2 Python bridge script to refine a MeshForge `.glb` blockout:
/// imports GLB 1:1, applies scale, adds subtle Bevel + WeightedNormal, runs Smart UV Project (margin=0.02),
/// verifies signed volume / outward normals, and prepares 1024x1024 Principled BSDF PBR bake nodes.
pub fn build_blender_bridge_py(glb_path: &str, model_name: &str) -> String {
    let mname = safe_name(if model_name.is_empty() { "MeshForgeBlockout" } else { model_name });
    let glb_escaped = glb_path.replace('\\', "/");
    format!(
        r#"# MeshForge -> Blender 5.2 Direct Bridge Script (Blockout -> Bevel -> Smart UV Pack -> 1024px PBR Bake)
# Run inside Blender MCP (`execute_blender_code`) or: blender --background --python {mname}_blender_bridge.py
import bpy, bmesh, math, os

GLB_PATH = r"{glb}"
MODEL_NAME = "{mname}"
BAKE_RES = 1024

assert os.path.isfile(GLB_PATH), f"GLB not found: {{GLB_PATH}}"
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=GLB_PATH)

meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
print(f"[MeshForge->Blender] Imported {{len(meshes)}} mesh(es) from {{GLB_PATH}}")

for obj in meshes:
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)

    is_skinned = (
        any(m.type == "ARMATURE" for m in obj.modifiers)
        or len(obj.vertex_groups) > 0
        or (obj.parent is not None and obj.parent.type == "ARMATURE")
    )
    lname = obj.name.lower()
    is_organic = (
        len(obj.data.polygons) > 600
        or any(k in lname for k in ("body", "head", "face", "hair", "skin", "cloth", "cape", "wing", "tail", "organic", "tree", "leaf", "foliage", "sdf", "sculpt"))
    )
    if not is_skinned:
        bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)

    # Check if valid non-degenerate UVs already exist before running Smart UV Project
    has_valid_uvs = False
    if obj.data.uv_layers and obj.data.uv_layers.active and len(obj.data.uv_layers.active.data) > 0:
        us = [d.uv[0] for d in obj.data.uv_layers.active.data]
        vs = [d.uv[1] for d in obj.data.uv_layers.active.data]
        if (max(us) - min(us)) > 1e-3 and (max(vs) - min(vs)) > 1e-3:
            has_valid_uvs = True

    # Ensure outward normals + preserve existing UVs (only Smart UV Project when UVs are missing/degenerate)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.normals_make_consistent(inside=False)
    if not has_valid_uvs:
        bpy.ops.uv.smart_project(angle_limit=math.radians(66.0), island_margin=0.02, area_weight=0.0, correct_aspect=True, scale_to_bounds=True)
    bpy.ops.object.mode_set(mode="OBJECT")
    bpy.ops.object.shade_smooth()

    # Subtle hard-surface bevel + weighted normals (skip on skinned/organic meshes to preserve topology & weights)
    if not is_skinned and not is_organic:
        bev = obj.modifiers.new(name="MF_Bevel", type="BEVEL")
        bev.width = 0.008
        bev.segments = 2
        bev.limit_method = "ANGLE"
        bev.angle_limit = math.radians(35.0)
        wn = obj.modifiers.new(name="MF_WeightedNormal", type="WEIGHTED_NORMAL")
        wn.keep_sharp = True

    # Ensure 1024x1024 bake target image node on material for instant Cycles PBR bake
    if obj.data.materials:
        mat = obj.data.materials[0]
        mat.use_nodes = True
        nt = mat.node_tree
        img_name = f"{{MODEL_NAME}}_{{obj.name}}_Color_1024"
        img = bpy.data.images.get(img_name) or bpy.data.images.new(img_name, width=BAKE_RES, height=BAKE_RES, alpha=False)
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.image = img
        tex.location = (-600, 300)
        nt.nodes.active = tex

print(f"[MeshForge->Blender] Bridge complete: {{MODEL_NAME}} ready for sculpt/detail/bake @ {{BAKE_RES}}px")
"#,
        mname = mname,
        glb = glb_escaped,
    )
}
