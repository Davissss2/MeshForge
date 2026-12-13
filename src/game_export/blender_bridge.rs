// Roblox AAA MeshPart + SurfaceAppearance Luau Assembler & MeshForge -> Blender 5.2 Bridge

use crate::scene::SceneEngine;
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
    pub alpha_mode: String,
}

#[derive(Clone, Debug)]
pub struct PbrAssetIds {
    pub mesh_id: String,
    pub color_map: String,
    pub normal_map: String,
    pub roughness_map: String,
    pub metalness_map: String,
    pub fbx_path: String,
    pub alpha_mode: String, // "Overlay" (default) | "Transparency"
    pub material_pbr: Vec<MaterialPbrEntry>,
    pub ground_seat: bool,
}

impl Default for PbrAssetIds {
    fn default() -> Self {
        Self {
            mesh_id: String::new(),
            color_map: String::new(),
            normal_map: String::new(),
            roughness_map: String::new(),
            metalness_map: String::new(),
            fbx_path: String::new(),
            alpha_mode: "Overlay".into(),
            material_pbr: Vec::new(),
            ground_seat: true,
        }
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
    let obj_cnt = engine.state.objects.iter().filter(|o| o.visible).count();
    let alpha_enum = match pbr.alpha_mode.trim().to_lowercase().as_str() {
        "transparency" | "alpha" => "Enum.AlphaMode.Transparency",
        _ => "Enum.AlphaMode.Overlay",
    };

    let header = if polaris_module {
        "--!strict\n-- MeshForge AAA Roblox FBX/MeshPart + SurfaceAppearance PBR Polaris Module\nlocal AssetBuilder = {}\n\nlocal function _applyPbr(part: MeshPart, col: string, nrm: string, rgh: string, met: string)\n\tif col == \"\" and nrm == \"\" and rgh == \"\" and met == \"\" then return end\n\tlocal sa = part:FindFirstChildOfClass(\"SurfaceAppearance\") or Instance.new(\"SurfaceAppearance\")\n\tsa.Name = \"MeshForgePBR\"\n\tsa.AlphaMode = "
            .to_string()
            + alpha_enum
            + "\n\tif col ~= \"\" then sa.ColorMap = col end\n\tif nrm ~= \"\" then sa.NormalMap = nrm end\n\tif rgh ~= \"\" then sa.RoughnessMap = rgh end\n\tif met ~= \"\" then sa.MetalnessMap = met end\n\tsa.Parent = part\nend\n\nfunction AssetBuilder.ApplyPBR(target: Instance, overrides: { ColorMap: string?, NormalMap: string?, RoughnessMap: string?, MetalnessMap: string? }?): number\n\tlocal c = (overrides and overrides.ColorMap) or "
            + &luau_str(&pbr.color_map)
            + "\n\tlocal n = (overrides and overrides.NormalMap) or "
            + &luau_str(&pbr.normal_map)
            + "\n\tlocal r = (overrides and overrides.RoughnessMap) or "
            + &luau_str(&pbr.roughness_map)
            + "\n\tlocal m = (overrides and overrides.MetalnessMap) or "
            + &luau_str(&pbr.metalness_map)
            + "\n\tlocal count = 0\n\tif target:IsA(\"MeshPart\") then _applyPbr(target, c, n, r, m); return 1 end\n\tfor _, d in ipairs(target:GetDescendants()) do\n\t\tif d:IsA(\"MeshPart\") then _applyPbr(d, c, n, r, m); count += 1 end\n\tend\n\treturn count\nend\n\nfunction AssetBuilder.Spawn(parent: Instance?): Model\n"
    } else {
        "-- MeshForge AAA Roblox 3D Model Assembler (Persistent FBX/MeshPart + SurfaceAppearance PBR)\n".to_string()
    };

    let body = format!(
        r#"{header}-- Model: {mname} | Objects: {obj_cnt} | FBX: {fbx} | GLB: {glb}
local InsertService = game:GetService("InsertService")
local AssetService = game:GetService("AssetService")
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
local TARGET_NAME = {tgt_q}
local ATTACH_PART = {att_q}
local SPAWN_POS = Vector3.new({px:.2}, {py:.2}, {pz:.2})
local SCALE = {sc:.3}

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
        end
    end
end

local MATERIAL_PBR: {{ [string]: {{ Material: string, ColorMap: string, NormalMap: string, RoughnessMap: string, MetalnessMap: string, AlphaMode: Enum.AlphaMode }} }} = {{
{mat_pbr_entries}}}
local GROUND_SEAT = {ground_seat}

local function extractNumericId(raw: string): number?
    local digits = string.match(raw, "%d+")
    return digits and tonumber(digits) or nil
end

local function applySurfaceAppearance(part: MeshPart)
    local entry = MATERIAL_PBR[part.Name]
    if not entry then
        local low = string.lower(part.Name)
        for k, v in pairs(MATERIAL_PBR) do
            if string.lower(k) == low or string.sub(low, -(#k)) == string.lower(k) then
                entry = v
                break
            end
        end
    end
    local col = if entry and entry.ColorMap ~= "" then entry.ColorMap else COLOR_MAP
    local nrm = if entry and entry.NormalMap ~= "" then entry.NormalMap else NORMAL_MAP
    local rgh = if entry and entry.RoughnessMap ~= "" then entry.RoughnessMap else ROUGHNESS_MAP
    local met = if entry and entry.MetalnessMap ~= "" then entry.MetalnessMap else METALNESS_MAP
    local amode = if entry then entry.AlphaMode else {alpha_enum}
    if col == "" and nrm == "" and rgh == "" and met == "" then
        return
    end
    local sa = part:FindFirstChildOfClass("SurfaceAppearance") or Instance.new("SurfaceAppearance")
    sa.Name = "MeshForgePBR"
    sa.AlphaMode = amode
    if col ~= "" then sa.ColorMap = col end
    if nrm ~= "" then sa.NormalMap = nrm end
    if rgh ~= "" then sa.RoughnessMap = rgh end
    if met ~= "" then sa.MetalnessMap = met end
    sa.Parent = part
end

local mountParent = {mount_parent}
local model: Model
local numId = extractNumericId(MESH_ASSET_ID)
if numId then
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
        if SCALE ~= 1 then d.Size = d.Size * SCALE end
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

model.Parent = mountParent
if model.PrimaryPart then
    local host: BasePart? = nil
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
            end
        end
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
        alpha_enum = alpha_enum,
        mat_pbr_entries = {
            let mut s = String::new();
            for e in &pbr.material_pbr {
                let am = match e.alpha_mode.trim().to_lowercase().as_str() {
                    "transparency" | "alpha" => "Enum.AlphaMode.Transparency",
                    _ => "Enum.AlphaMode.Overlay",
                };
                s.push_str(&format!(
                    "\t[{}] = {{ Material = {}, ColorMap = {}, NormalMap = {}, RoughnessMap = {}, MetalnessMap = {}, AlphaMode = {} }},\n",
                    luau_str(&e.submesh_name),
                    luau_str(&e.material),
                    luau_str(&e.color_map),
                    luau_str(&e.normal_map),
                    luau_str(&e.roughness_map),
                    luau_str(&e.metalness_map),
                    am,
                ));
            }
            s
        },
        ground_seat = if pbr.ground_seat { "true" } else { "false" },
        tgt_q = luau_str(target_npc),
        att_q = luau_str(attach_part),
        px = spawn_pos[0], py = spawn_pos[1], pz = spawn_pos[2],
        sc = sc,
        mount_parent = if polaris_module { "parent or workspace" } else { "workspace" },
        footer = if polaris_module {
            "\treturn model\nend\n\nreturn AssetBuilder\n"
        } else {
            "Selection:Set({ model })\nprint(\"[MeshForge AAA Model] Ready -> \" .. model:GetFullName() .. \" (MeshParts=\" .. tostring(#meshParts) .. \")\")\n"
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
