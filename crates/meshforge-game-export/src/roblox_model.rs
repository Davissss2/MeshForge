// 1-Command Self-Contained Roblox Studio 3D Model Importer (.luau)
// Compiles any MeshForge 3D scene/preset into a genuine Roblox Model using:
// - Native exact Parts (Block/Ball/Cylinder/Wedge) for clean primitives
// - AssetService:CreateEditableMesh() + CreateMeshPartAsync() for sculpted/loft/lathe/CSG/cone/torus meshes
// - Automatic PBR -> Roblox Material mapping, PointLights for emissive cores, WeldConstraints & optional NPC Hand Attachment.

use meshforge_engine::lod::decimate_mesh;
use meshforge_engine::math::{Mat4, Vec3};
use meshforge_engine::scene::{MaterialDef, SceneEngine, SceneObject};
use meshforge_engine::textures::hex_to_rgb_f32;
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

fn mat_to_roblox(mat: &MaterialDef) -> (&'static str, (u8, u8, u8), f32, f32, bool) {
    let is_neon = mat.emissive_intensity >= 0.45 && mat.emissive != "#000000";
    let hex = if is_neon { &mat.emissive } else { &mat.color };
    let rgb = hex_to_rgb_f32(hex);
    let col = (
        (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
    );
    let transp = if mat.transmission >= 0.2 {
        (1.0 - mat.opacity).max(mat.transmission * 0.62).clamp(0.15, 0.85)
    } else {
        (1.0 - mat.opacity).clamp(0.0, 0.95)
    };
    let refl = if mat.metallic >= 0.5 && !is_neon {
        ((1.0 - mat.roughness) * 0.45).clamp(0.05, 0.45)
    } else {
        0.0
    };
    let rmat = if is_neon {
        "Neon"
    } else if mat.transmission >= 0.25 || transp >= 0.25 {
        "Glass"
    } else if let Some(ref tex) = mat.texture {
        let p = tex.kind.to_lowercase();
        if p.contains("wood") || p.contains("plank") || p.contains("bark") {
            "Wood"
        } else if p.contains("stone") || p.contains("rock") || p.contains("cobble") || p.contains("brick") {
            "Slate"
        } else if p.contains("marble") {
            "Marble"
        } else if p.contains("fabric") || p.contains("cloth") || p.contains("leather") {
            "Fabric"
        } else if p.contains("grass") || p.contains("moss") {
            "Grass"
        } else if p.contains("ice") {
            "Ice"
        } else if mat.metallic >= 0.55 {
            "Metal"
        } else {
            "SmoothPlastic"
        }
    } else if mat.metallic >= 0.55 {
        "Metal"
    } else if mat.roughness >= 0.82 {
        "Concrete"
    } else {
        "SmoothPlastic"
    };
    (rmat, col, transp, refl, is_neon && mat.emissive_intensity >= 0.9)
}

fn decompose_world_to_roblox(wm: &Mat4, u_scale: f32) -> ([f32; 3], [f32; 4], [f32; 3]) {
    let sx = Vec3::new(wm.m[0], wm.m[1], wm.m[2]).len().max(1e-4);
    let sy = Vec3::new(wm.m[4], wm.m[5], wm.m[6]).len().max(1e-4);
    let sz = Vec3::new(wm.m[8], wm.m[9], wm.m[10]).len().max(1e-4);
    // MeshForge (+Z forward, +X left) -> Roblox (-Z forward, +X right) via rotY(180deg)
    let pos = [
        -wm.m[12] * u_scale,
         wm.m[13] * u_scale,
        -wm.m[14] * u_scale,
    ];
    let r = [
         wm.m[0] / sx, -wm.m[4] / sy,  wm.m[8] / sz,
        -wm.m[1] / sx,  wm.m[5] / sy, -wm.m[9] / sz,
         wm.m[2] / sx, -wm.m[6] / sy,  wm.m[10] / sz,
    ];
    let q = mat3_to_quat(&r);
    (pos, q, [sx, sy, sz])
}

fn primitive_shape_and_dims(obj: &SceneObject) -> Option<(&'static str, [f32; 3])> {
    if !obj.mods.is_empty() {
        return None;
    }
    let p = |idx: usize, def: f32| -> f32 {
        obj.params.get(idx).and_then(|s| s.parse::<f32>().ok()).unwrap_or(def)
    };
    match obj.kind.as_str() {
        "box" | "rbox" | "cube" => {
            if let Some(s0) = obj.params.first() {
                let nums: Vec<f32> = s0.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect();
                if nums.len() >= 3 {
                    return Some(("Block", [nums[0], nums[1], nums[2]]));
                }
            }
            Some(("Block", [p(0, 1.0), p(1, 1.0), p(2, 1.0)]))
        }
        "sphere" | "ico" | "icosphere" => {
            let r = p(0, 0.5) * 2.0;
            Some(("Ball", [r, r, r]))
        }
        "cyl" | "cylinder" => {
            let r_top = p(0, 0.5);
            let r_bot = obj.params.get(1).and_then(|s| s.parse::<f32>().ok());
            // Only pure cylinder (equal top/bot radius); tapered cylinders/cones use EditableMesh!
            if obj.params.len() == 2 {
                // cyl r h
                let h = r_bot.unwrap_or(1.0);
                Some(("Cylinder", [h, r_top * 2.0, r_top * 2.0]))
            } else if obj.params.len() >= 3 {
                let rb = r_bot.unwrap_or(r_top);
                let h = p(2, 1.0);
                if (r_top - rb).abs() < 0.02 {
                    Some(("Cylinder", [h, r_top * 2.0, r_top * 2.0]))
                } else {
                    None
                }
            } else {
                Some(("Cylinder", [1.0, r_top * 2.0, r_top * 2.0]))
            }
        }
        "wedge" => {
            if let Some(s0) = obj.params.first() {
                let nums: Vec<f32> = s0.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect();
                if nums.len() >= 3 {
                    return Some(("Wedge", [nums[0], nums[1], nums[2]]));
                }
            }
            Some(("Wedge", [p(0, 1.0), p(1, 1.0), p(2, 1.0)]))
        }
        _ => None,
    }
}

/// Compile a MeshForge 3D scene into a self-contained Roblox Studio Luau 3D Model Importer.
pub fn export_scene_roblox_model_luau(
    engine: &SceneEngine,
    model_name: &str,
    target_npc: &str,
    attach_part: &str,
    spawn_pos: [f32; 3],
    scale: f32,
) -> (String, String) {
    let mname = safe_name(if model_name.is_empty() { "MeshForgeModel" } else { model_name });
    let sc = scale.clamp(0.1, 10.0);
    let u_scale = engine.studs_scale();

    // Collect visible 3D solid objects (skip VFX planes & floor planes if other solids exist)
    let mut objs: Vec<&SceneObject> = engine
        .state
        .objects
        .iter()
        .filter(|o| o.visible && !o.is_ref && !o.kind.starts_with("vfx_") && o.kind != "plane" && o.kind != "floor")
        .collect();
    if objs.is_empty() {
        objs = engine.state.objects.iter().filter(|o| o.visible && !o.is_ref).collect();
    }

    // Compute scene bounding box in studs so model's bottom-center sits cleanly at origin (0, 0, 0)
    let mut min_p = [f32::MAX; 3];
    let mut max_p = [f32::MIN; 3];
    for o in &objs {
        let mesh = engine.get_object_mesh(o);
        let wm = engine.rest_world_matrix(&o.id);
        for &vp in &mesh.positions {
            let wp = wm.transform_point(Vec3::from_arr(vp));
            let rx = -wp.x * u_scale * sc;
            let ry = wp.y * u_scale * sc;
            let rz = -wp.z * u_scale * sc;
            min_p[0] = min_p[0].min(rx); min_p[1] = min_p[1].min(ry); min_p[2] = min_p[2].min(rz);
            max_p[0] = max_p[0].max(rx); max_p[1] = max_p[1].max(ry); max_p[2] = max_p[2].max(rz);
        }
    }
    if !min_p[0].is_finite() {
        min_p = [0.0; 3];
        max_p = [2.0; 3];
    }
    let pivot = [
        (min_p[0] + max_p[0]) * 0.5,
        min_p[1],
        (min_p[2] + max_p[2]) * 0.5,
    ];

    let mut out = String::with_capacity(12288);
    out.push_str(&format!(
        "-- MeshForge Roblox 3D Model Importer (Hybrid Native Parts + EditableMesh + Auto-Weld + NPC Attach)\n\
         -- Model: {} | Parts: {} | Target: {} | Attach: {}\n\
         local MODEL_NAME = {}\n\
         local TARGET_NAME = {}\n\
         local ATTACH_PART = {}\n\
         local SPAWN_POS = Vector3.new({:.2}, {:.2}, {:.2})\n\n\
         local PARTS = {{\n",
        mname, objs.len(),
        if target_npc.is_empty() { "<auto>" } else { target_npc },
        if attach_part.is_empty() { "<ground>" } else { attach_part },
        luau_str(&mname),
        luau_str(target_npc),
        luau_str(attach_part),
        spawn_pos[0], spawn_pos[1], spawn_pos[2],
    ));

    let def_mat = MaterialDef::default_mat("default");
    for o in &objs {
        let mat = engine.state.materials.get(&o.material).unwrap_or(&def_mat);
        let (rmat, col, transp, refl, glow_light) = mat_to_roblox(mat);
        let wm = engine.rest_world_matrix(&o.id);

        if let Some((shape, dims)) = primitive_shape_and_dims(o) {
            let (mut pos, q, wsc) = decompose_world_to_roblox(&wm, u_scale);
            pos[0] = pos[0] * sc - pivot[0];
            pos[1] = pos[1] * sc - pivot[1];
            pos[2] = pos[2] * sc - pivot[2];
            let sz = if shape == "Cylinder" {
                [
                    (dims[0] * wsc[1] * u_scale * sc).max(0.05),
                    (dims[1] * wsc[0] * u_scale * sc).max(0.05),
                    (dims[2] * wsc[2] * u_scale * sc).max(0.05),
                ]
            } else {
                [
                    (dims[0] * wsc[0] * u_scale * sc).max(0.05),
                    (dims[1] * wsc[1] * u_scale * sc).max(0.05),
                    (dims[2] * wsc[2] * u_scale * sc).max(0.05),
                ]
            };
            let spt = super::compute_studs_per_tile(mat, u_scale, 8.0);
            let org = super::is_organic_material_pattern(mat);
            out.push_str(&format!(
                "  {{k=\"P\", n={}, sh={}, p={{{:.3},{:.3},{:.3}}}, q={{{:.5},{:.5},{:.5},{:.5}}}, s={{{:.3},{:.3},{:.3}}}, c={{{},{},{}}}, m={}, mk={}, spt={:.2}, org={}, tr={:.2}, rf={:.2}, gl={}}},\n",
                luau_str(&o.id), luau_str(shape),
                pos[0], pos[1], pos[2],
                q[0], q[1], q[2], q[3],
                sz[0], sz[1], sz[2],
                col.0, col.1, col.2, luau_str(rmat), luau_str(&o.material), spt,
                if org { "true" } else { "false" },
                transp, refl,
                if glow_light { "true" } else { "false" }
            ));
        } else {
            // Complex sculpted/beveled/lathe/loft/cone/torus/CSG mesh -> compact EditableMesh data
            let raw_mesh = engine.get_object_mesh(o);
            let tri_count = raw_mesh.indices.len() / 3;
            let mesh = if tri_count > 260 {
                let ratio = (240.0 / tri_count as f32).clamp(0.08, 0.9);
                decimate_mesh(&raw_mesh, ratio)
            } else {
                (*raw_mesh).clone()
            };
            if mesh.positions.is_empty() || mesh.indices.len() < 3 {
                continue;
            }
            // Transform to model-root-relative Roblox studs
            let mut verts: Vec<[f32; 3]> = Vec::with_capacity(mesh.positions.len());
            let mut bmin = [f32::MAX; 3];
            let mut bmax = [f32::MIN; 3];
            for &vp in &mesh.positions {
                let wp = wm.transform_point(Vec3::from_arr(vp));
                let p = [
                    -wp.x * u_scale * sc - pivot[0],
                     wp.y * u_scale * sc - pivot[1],
                    -wp.z * u_scale * sc - pivot[2],
                ];
                for k in 0..3 { bmin[k] = bmin[k].min(p[k]); bmax[k] = bmax[k].max(p[k]); }
                verts.push(p);
            }
            let center = [
                (bmin[0] + bmax[0]) * 0.5,
                (bmin[1] + bmax[1]) * 0.5,
                (bmin[2] + bmax[2]) * 0.5,
            ];
            let bsz = [
                (bmax[0] - bmin[0]).max(0.08),
                (bmax[1] - bmin[1]).max(0.08),
                (bmax[2] - bmin[2]).max(0.08),
            ];
            let spt = super::compute_studs_per_tile(mat, u_scale, 8.0);
            let org = super::is_organic_material_pattern(mat);
            out.push_str(&format!(
                "  {{k=\"M\", n={}, p={{{:.3},{:.3},{:.3}}}, s={{{:.3},{:.3},{:.3}}}, c={{{},{},{}}}, m={}, mk={}, spt={:.2}, org={}, tr={:.2}, rf={:.2}, gl={}, v={{",
                luau_str(&o.id),
                center[0], center[1], center[2],
                bsz[0], bsz[1], bsz[2],
                col.0, col.1, col.2, luau_str(rmat), luau_str(&o.material), spt,
                if org { "true" } else { "false" },
                transp, refl,
                if glow_light { "true" } else { "false" }
            ));
            for (vi, vp) in verts.iter().enumerate() {
                if vi > 0 { out.push(','); }
                out.push_str(&format!("{:.3},{:.3},{:.3}", vp[0] - center[0], vp[1] - center[1], vp[2] - center[2]));
            }
            out.push_str("}, u={");
            let has_uvs = mesh.uvs.len() == mesh.positions.len();
            for vi in 0..mesh.positions.len() {
                if vi > 0 { out.push(','); }
                let uv = if has_uvs { mesh.uvs[vi] } else { [0.0, 0.0] };
                out.push_str(&format!("{:.4},{:.4}", uv[0] * mat.uv_scale[0], uv[1] * mat.uv_scale[1]));
            }
            out.push_str("}, t={");
            for (ii, &idx) in mesh.indices.iter().enumerate() {
                if ii > 0 { out.push(','); }
                // Winding order stays right-handed under rotY(180deg) proper rotation
                out.push_str(&(idx + 1).to_string());
            }
            out.push_str("}},\n");
        }
    }
    out.push_str("}\n\n");
    out.push_str(ROBLOX_MODEL_RUNTIME);
    (mname, out)
}

const ROBLOX_MODEL_RUNTIME: &str = r#"local AssetService = game:GetService("AssetService")
local MaterialService = game:GetService("MaterialService")
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local Selection = game:GetService("Selection")
_G._MF_EDITABLE_MESHES = _G._MF_EDITABLE_MESHES or {}

-- Optional Shared.AssetIds lookup so native Parts & EditableMeshes auto-bind 1024px MaterialVariants!
local assetIds = {}
do
    local shared = ReplicatedStorage:FindFirstChild("Shared")
    local aid = shared and shared:FindFirstChild("AssetIds")
    if aid and aid:IsA("ModuleScript") then
        local ok, tbl = pcall(require, aid)
        if ok and type(tbl) == "table" then assetIds = tbl end
    end
end

local function resolvePbrVariant(d)
    local mk = d.mk or ""
    if mk == "" then return nil, nil end
    local vname = MODEL_NAME .. "_" .. mk
    local existing = MaterialService:FindFirstChild(vname) or MaterialService:FindFirstChild(mk)
    if existing and existing:IsA("MaterialVariant") then
        return existing.Name, existing.BaseMaterial
    end
    local col = assetIds[vname .. "_Color"] or assetIds[mk .. "_Color"] or ""
    local nrm = assetIds[vname .. "_Normal"] or assetIds[mk .. "_Normal"] or ""
    local rgh = assetIds[vname .. "_Roughness"] or assetIds[mk .. "_Roughness"] or ""
    local met = assetIds[vname .. "_Metalness"] or assetIds[mk .. "_Metalness"] or ""
    if col == "" and nrm == "" and rgh == "" and met == "" then return nil, nil end
    local mv = Instance.new("MaterialVariant")
    mv.Name = vname
    mv.BaseMaterial = Enum.Material[d.m] or Enum.Material.SmoothPlastic
    mv.StudsPerTile = math.max(1, d.spt or 8)
    pcall(function()
        mv.MaterialPattern = if d.org then Enum.MaterialPattern.Organic else Enum.MaterialPattern.Regular
    end)
    if col ~= "" then mv.ColorMap = col end
    if nrm ~= "" then mv.NormalMap = nrm end
    if rgh ~= "" then mv.RoughnessMap = rgh end
    if met ~= "" then mv.MetalnessMap = met end
    mv.Parent = MaterialService
    return mv.Name, mv.BaseMaterial
end

local function findTarget()
    if TARGET_NAME ~= "" then
        local t = workspace:FindFirstChild(TARGET_NAME, true)
        if t then return t end
    end
    for _, sel in ipairs(Selection:Get()) do
        if sel:IsA("Model") or sel:IsA("BasePart") then return sel end
    end
    return nil
end

local target = findTarget()
local attachHost = nil
if target and ATTACH_PART ~= "" then
    if target:IsA("Model") then
        attachHost = target:FindFirstChild(ATTACH_PART, true) or target.PrimaryPart
    elseif target:IsA("BasePart") then
        attachHost = target
    end
end

local container = (attachHost and target and target:IsA("Model")) and target or workspace
local old = container:FindFirstChild(MODEL_NAME)
if old then old:Destroy() end

local mdl = Instance.new("Model")
mdl.Name = MODEL_NAME
mdl.Parent = container

local root = Instance.new("Part")
root.Name = "ModelRoot"
root.Size = Vector3.new(0.4, 0.4, 0.4)
root.Transparency = 1
root.CanCollide = false
root.CanQuery = false
root.CastShadow = false
root.Massless = true
root.Anchored = (attachHost == nil)
root.Parent = mdl
mdl.PrimaryPart = root

local baseCF = CFrame.new(SPAWN_POS)
if attachHost then
    -- Equip cleanly in character hand / limb (bottom grip slightly below hand tip, angled forward)
    baseCF = attachHost.CFrame * CFrame.new(0, -1.0, -0.35) * CFrame.Angles(math.rad(-85), 0, 0)
elseif target then
    local cf = target:IsA("Model") and target:GetPivot() or target.CFrame
    local pos = cf.Position
    if target:IsA("Model") and target:FindFirstChildOfClass("Humanoid") then
        baseCF = CFrame.new(pos.X + 4.5, math.max(0.5, pos.Y - 2.8), pos.Z)
    elseif target:IsA("BasePart") then
        baseCF = CFrame.new(pos.X, pos.Y + target.Size.Y * 0.5, pos.Z)
    else
        baseCF = CFrame.new(pos.X + 4.5, math.max(0.5, pos.Y), pos.Z)
    end
end
root.CFrame = baseCF

local meshPartCount, primCount = 0, 0
local keptMeshes = {}
local runtimeSpecs = {}
local function buildEditableMesh(v, t, u)
    local em = AssetService:CreateEditableMesh()
    local vids, uvids = {}, {}
    for i = 1, #v, 3 do
        vids[#vids + 1] = em:AddVertex(Vector3.new(v[i], v[i + 1], v[i + 2]))
    end
    if u and #u >= 2 then
        for i = 1, #u, 2 do
            local okU, uid = pcall(function() return em:AddUV(Vector2.new(u[i], u[i + 1])) end)
            if okU and uid then uvids[#uvids + 1] = uid end
        end
    end
    for i = 1, #t, 3 do
        local ia, ib, ic = t[i], t[i + 1], t[i + 2]
        local a, b, c = vids[ia], vids[ib], vids[ic]
        if a and b and c and a ~= b and b ~= c and a ~= c then
            local okF, fid = pcall(function() return em:AddTriangle(a, b, c) end)
            if okF and fid and uvids[ia] and uvids[ib] and uvids[ic] then
                pcall(function() em:SetFaceUVs(fid, { uvids[ia], uvids[ib], uvids[ic] }) end)
            end
        end
    end
    return em
end

local function applyStyle(part, d)
    part.Name = d.n
    local mvName, mvBase = resolvePbrVariant(d)
    if mvName then
        part.Material = mvBase or Enum.Material[d.m] or Enum.Material.SmoothPlastic
        part.MaterialVariant = mvName
        part.Color = Color3.fromRGB(255, 255, 255)
    else
        part.Color = Color3.fromRGB(d.c[1], d.c[2], d.c[3])
        part.Material = Enum.Material[d.m] or Enum.Material.SmoothPlastic
    end
    part.Transparency = d.tr
    part.Reflectance = d.rf
    part.CanCollide = (attachHost == nil)
    part.Massless = (attachHost ~= nil)
    part.Anchored = (attachHost == nil)
    part.TopSurface = Enum.SurfaceType.Smooth
    part.BottomSurface = Enum.SurfaceType.Smooth
    if d.gl then
        local pl = Instance.new("PointLight")
        pl.Color = Color3.fromRGB(d.c[1], d.c[2], d.c[3])
        pl.Brightness = 1.6
        pl.Range = 9
        pl.Parent = part
    end
end

for _, d in ipairs(PARTS) do
    local part = nil
    if d.k == "P" then
        primCount += 1
        if d.sh == "Wedge" then
            part = Instance.new("WedgePart")
        else
            part = Instance.new("Part")
            if d.sh == "Ball" then part.Shape = Enum.PartType.Ball
            elseif d.sh == "Cylinder" then part.Shape = Enum.PartType.Cylinder
            else part.Shape = Enum.PartType.Block end
        end
        part.Size = Vector3.new(d.s[1], d.s[2], d.s[3])
        local loc = CFrame.new(d.p[1], d.p[2], d.p[3], d.q[1], d.q[2], d.q[3], d.q[4])
        if d.sh == "Cylinder" then
            loc = loc * CFrame.Angles(0, 0, math.rad(90))
        end
        part.CFrame = baseCF * loc
    elseif d.k == "M" then
        local okMesh, mp, emKeep = pcall(function()
            local em = buildEditableMesh(d.v, d.t, d.u)
            local res = AssetService:CreateMeshPartAsync(Content.fromObject(em))
            return res, em
        end)
        if okMesh and mp then
            meshPartCount += 1
            table.insert(keptMeshes, emKeep)
            part = mp
            part.DoubleSided = true
            part.Size = Vector3.new(d.s[1], d.s[2], d.s[3])
            part.CFrame = baseCF * CFrame.new(d.p[1], d.p[2], d.p[3])
            table.insert(runtimeSpecs, { n = d.n, p = d.p, s = d.s, c = d.c, m = d.m, tr = d.tr, rf = d.rf, gl = d.gl, v = d.v, t = d.t, u = d.u })
        else
            -- Clean fallback if EditableMesh API is restricted in place
            primCount += 1
            part = Instance.new("Part")
            part.Size = Vector3.new(d.s[1], d.s[2], d.s[3])
            part.CFrame = baseCF * CFrame.new(d.p[1], d.p[2], d.p[3])
        end
    end
    if part then
        applyStyle(part, d)
        part.Parent = mdl
        local w = Instance.new("WeldConstraint")
        w.Part0 = root
        w.Part1 = part
        w.Parent = part
    end
end

_G._MF_EDITABLE_MESHES[mdl] = keptMeshes

-- Ensure EditableMesh-backed MeshParts also hydrate cleanly in Play mode (chunked <=150KB to avoid Roblox 200KB StringValue limit)
if #runtimeSpecs > 0 then
    local HttpService = game:GetService("HttpService")
    local rawJson = HttpService:JSONEncode(runtimeSpecs)
    local CHUNK_LEN = 150000
    if #rawJson <= CHUNK_LEN then
        local geoVal = Instance.new("StringValue")
        geoVal.Name = "MeshForgeGeoData"
        geoVal.Value = rawJson
        geoVal.Parent = mdl
    else
        local chunks = Instance.new("Folder")
        chunks.Name = "MeshForgeGeoChunks"
        chunks.Parent = mdl
        local idx = 1
        for pos = 1, #rawJson, CHUNK_LEN do
            local sv = Instance.new("StringValue")
            sv.Name = "Chunk_" .. tostring(idx)
            sv.Value = string.sub(rawJson, pos, math.min(pos + CHUNK_LEN - 1, #rawJson))
            sv.Parent = chunks
            idx += 1
        end
    end
    local hyd = Instance.new("Script")
    hyd.Name = "MeshForgeMeshHydrator"
    hyd.RunContext = Enum.RunContext.Client
    hyd.Source = [=[local AS = game:GetService("AssetService")
local HS = game:GetService("HttpService")
local mdl = script.Parent
local root = mdl:WaitForChild("ModelRoot", 5)
if not root then return end
local rawJson = nil
local chunks = mdl:FindFirstChild("MeshForgeGeoChunks")
if chunks then
    local parts = {}
    local idx = 1
    while true do
        local ch = chunks:FindFirstChild("Chunk_" .. tostring(idx))
        if not ch or not ch:IsA("StringValue") then break end
        parts[idx] = ch.Value
        idx += 1
    end
    rawJson = table.concat(parts)
else
    local gv = mdl:WaitForChild("MeshForgeGeoData", 5)
    if gv and gv:IsA("StringValue") then rawJson = gv.Value end
end
if not rawJson or #rawJson == 0 then return end
local kept = {}
local specs = HS:JSONDecode(rawJson)
for _, d in ipairs(specs) do
    local old = mdl:FindFirstChild(d.n)
    local needsBuild = true
    if old and old:IsA("MeshPart") then
        local ok, cnt = pcall(function()
            local o = old.MeshContent and old.MeshContent.Object
            return o and #o:GetVertices() or 0
        end)
        if ok and cnt > 0 then needsBuild = false end
    end
    if needsBuild then
        local ok, mp, em = pcall(function()
            local m = AS:CreateEditableMesh()
            local vids, uvids = {}, {}
            for i = 1, #d.v, 3 do vids[#vids + 1] = m:AddVertex(Vector3.new(d.v[i], d.v[i + 1], d.v[i + 2])) end
            if d.u and #d.u >= 2 then
                for i = 1, #d.u, 2 do
                    local okU, uid = pcall(function() return m:AddUV(Vector2.new(d.u[i], d.u[i + 1])) end)
                    if okU and uid then uvids[#uvids + 1] = uid end
                end
            end
            for i = 1, #d.t, 3 do
                local ia, ib, ic = d.t[i], d.t[i + 1], d.t[i + 2]
                local a, b, c = vids[ia], vids[ib], vids[ic]
                if a and b and c and a ~= b and b ~= c and a ~= c then
                    local okF, fid = pcall(function() return m:AddTriangle(a, b, c) end)
                    if okF and fid and uvids[ia] and uvids[ib] and uvids[ic] then
                        pcall(function() m:SetFaceUVs(fid, { uvids[ia], uvids[ib], uvids[ic] }) end)
                    end
                end
            end
            return AS:CreateMeshPartAsync(Content.fromObject(m)), m
        end)
        if ok and mp then
            table.insert(kept, em)
            mp.Name = d.n
            mp.DoubleSided = true
            mp.Size = Vector3.new(d.s[1], d.s[2], d.s[3])
            mp.CFrame = old and old.CFrame or (root.CFrame * CFrame.new(d.p[1], d.p[2], d.p[3]))
            mp.Color = old and old.Color or Color3.fromRGB(d.c[1], d.c[2], d.c[3])
            mp.Material = old and old.Material or (Enum.Material[d.m] or Enum.Material.SmoothPlastic)
            if old and old.MaterialVariant ~= "" then mp.MaterialVariant = old.MaterialVariant end
            mp.Transparency = d.tr
            mp.Reflectance = d.rf
            mp.Anchored = old and old.Anchored or root.Anchored
            mp.CanCollide = old and old.CanCollide or false
            mp.Massless = old and old.Massless or true
            if old then old:Destroy() end
            mp.Parent = mdl
            local w = Instance.new("WeldConstraint")
            w.Part0 = root; w.Part1 = mp; w.Parent = mp
        end
    end
end
_G._MF_CLIENT_MESHES = _G._MF_CLIENT_MESHES or {}
_G._MF_CLIENT_MESHES[mdl] = kept
]=]
    hyd.Parent = mdl
end

if attachHost then
    local hw = Instance.new("WeldConstraint")
    hw.Part0 = attachHost
    hw.Part1 = root
    hw.Parent = root
end

print(string.format(
    "MESHFORGE MODEL IMPORT OK -> %s (MeshParts=%d, Parts=%d, host=%s)",
    mdl:GetFullName(), meshPartCount, primCount, attachHost and attachHost:GetFullName() or "Workspace"
))
"#;
