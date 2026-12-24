//! Direct Roblox Scene / Zone `.rbxmx` Exporter (`roblox_scene_export` -> `out_rbxmx`).
//! Emits a ready-to-import Roblox XML hierarchy (`Folder` -> grouped `Model`s -> `MeshPart`s)
//! with smart `ground_seat=true`, linked `SurfaceAppearance` / `MaterialVariant` PBR assets,
//! sane `CollisionFidelity` & `CanCollide` (`CanCollide=false` on foliage/flowers/decor, `Hull`/`Box`
//! on trunks/rocks/walls/fences), plus `PointLight`s & `ProximityPrompt`s for 1-call `polaris_import_rbxmx`.

use std::collections::HashMap;

use serde_json::Value;

use meshforge_engine::math::{Mat4, Vec3};
use meshforge_engine::scene::{MaterialDef, SceneEngine, SceneObject};
use meshforge_engine::textures::hex_to_rgb_f32;
use super::roblox_materials::{infer_roblox_base_material, RobloxMaterialLibEntry};
use super::safe_name;

#[derive(Clone, Debug)]
pub struct RobloxSceneRbxmxOptions {
    pub ground_seat: bool,
    pub use_material_variant: bool,
    pub include_scene_objects: bool,
    pub mesh_ids: HashMap<String, String>,
}

impl Default for RobloxSceneRbxmxOptions {
    fn default() -> Self {
        Self {
            ground_seat: true,
            use_material_variant: false,
            include_scene_objects: true,
            mesh_ids: HashMap::new(),
        }
    }
}

fn xml_esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            _ => o.push(c),
        }
    }
    o
}

fn color3_uint8(hex: &str) -> u32 {
    let rgb = hex_to_rgb_f32(hex);
    let r = (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u32;
    0xFF00_0000 | (r << 16) | (g << 8) | b
}

pub fn roblox_base_material_token(name: &str) -> u32 {
    match name.trim().to_ascii_lowercase().as_str() {
        "plastic" => 256,
        "smoothplastic" => 272,
        "neon" => 288,
        "wood" => 512,
        "woodplanks" => 528,
        "marble" => 784,
        "slate" => 800,
        "concrete" => 816,
        "granite" => 832,
        "brick" => 848,
        "pebble" => 864,
        "cobblestone" => 880,
        "rock" => 896,
        "sandstone" => 912,
        "basalt" => 788,
        "crackedlava" => 804,
        "limestone" => 820,
        "pavement" => 836,
        "corrodedmetal" => 1040,
        "diamondplate" => 1056,
        "foil" => 1072,
        "metal" => 1088,
        "grass" => 1280,
        "leafygrass" => 1284,
        "sand" => 1296,
        "fabric" => 1312,
        "snow" => 1328,
        "mud" => 1344,
        "ground" => 1360,
        "asphalt" => 1376,
        "salt" => 1392,
        "ice" => 1536,
        "glacier" => 1552,
        "glass" => 1568,
        "forcefield" => 1584,
        _ => 272,
    }
}

fn collision_fidelity_token(cf: &str) -> u32 {
    match cf.trim().to_ascii_lowercase().as_str() {
        "hull" => 1,
        "box" => 2,
        "precise" | "preciseconvexdecomposition" | "precise_convex" => 3,
        _ => 0,
    }
}

fn alpha_mode_token(mode: &str) -> u32 {
    if mode.eq_ignore_ascii_case("Transparency") { 1 } else { 0 }
}

/// Sane Roblox `CanCollide` + `CollisionFidelity` classification:
/// - Foliage, leaves, flowers, grass, bushes, canopies, awnings, shutters, glass & decor -> `CanCollide=false`, `Box (2)`
/// - Trunks, rocks, roofs, bridges, arches, cliffs, terrain -> `CanCollide=true`, `Hull (1)`
/// - Walls, curbs, fences, posts, frames, plinths, stairs, buildings -> `CanCollide=true`, `Box (2)`
pub fn classify_scene_collision(
    name: &str,
    kind: &str,
    mat_name: &str,
    mat_opt: Option<&MaterialDef>,
    explicit_collider: Option<&str>,
    explicit_can_collide: Option<bool>,
    explicit_cf: Option<&str>,
) -> (bool, u32) {
    if let Some(cc) = explicit_can_collide {
        let cf = explicit_cf.map(collision_fidelity_token).unwrap_or(if cc { 1 } else { 2 });
        return (cc, cf);
    }
    if let Some(col) = explicit_collider.map(|s| s.trim().to_ascii_lowercase()) {
        if matches!(col.as_str(), "none" | "false" | "off" | "decor") {
            return (false, 2);
        }
        if !col.is_empty() {
            return (true, collision_fidelity_token(&col));
        }
    }
    if let Some(mat) = mat_opt {
        if mat.blend.eq_ignore_ascii_case("alpha") || mat.alpha_cut[0] > 0.01 {
            return (false, 2);
        }
    }
    let hay = format!("{} {} {}", name.to_lowercase(), kind.to_lowercase(), mat_name.to_lowercase());
    let is_decor = [
        "leaf", "leaves", "canopy", "foliage", "card", "flower", "bloom", "petal", "blossom",
        "grass", "bush", "shrub", "vine", "lilypad", "decor", "awning", "stripe", "shutter",
        "accent", "beam", "glass", "banner", "flag", "lantern", "curtain", "stems",
    ]
    .iter()
    .any(|kw| hay.contains(kw));
    if is_decor {
        return (false, explicit_cf.map(collision_fidelity_token).unwrap_or(2));
    }

    if let Some(cf) = explicit_cf {
        return (true, collision_fidelity_token(cf));
    }

    let is_hull = [
        "trunk", "tree", "rock", "boulder", "cliff", "mound", "bridge", "deck", "arch", "roof",
        "dome", "terrain",
    ]
    .iter()
    .any(|kw| hay.contains(kw));
    if is_hull {
        return (true, 1);
    }

    let is_box = [
        "wall", "plinth", "floor", "curb", "walk", "sidewalk", "fence", "post", "rail", "pillar",
        "column", "stairs", "step", "building", "house", "frame", "sill", "gable", "door", "box",
        "crate", "pad", "cap",
    ]
    .iter()
    .any(|kw| hay.contains(kw));
    if is_box {
        return (true, 2);
    }

    (true, 1)
}

fn cframe_xml_euler(pos: [f32; 3], rot_deg: [f32; 3]) -> String {
    let (sx, cx) = rot_deg[0].to_radians().sin_cos();
    let (sy, cy) = rot_deg[1].to_radians().sin_cos();
    let (sz, cz) = rot_deg[2].to_radians().sin_cos();
    let r00 = cy * cz;
    let r01 = -cy * sz;
    let r02 = sy;
    let r10 = cx * sz + sx * sy * cz;
    let r11 = cx * cz - sx * sy * sz;
    let r12 = -sx * cy;
    let r20 = sx * sz - cx * sy * cz;
    let r21 = sx * cz + cx * sy * sz;
    let r22 = cx * cy;
    format!(
        "<CoordinateFrame name=\"CFrame\"><X>{:.4}</X><Y>{:.4}</Y><Z>{:.4}</Z><R00>{:.5}</R00><R01>{:.5}</R01><R02>{:.5}</R02><R10>{:.5}</R10><R11>{:.5}</R11><R12>{:.5}</R12><R20>{:.5}</R20><R21>{:.5}</R21><R22>{:.5}</R22></CoordinateFrame>",
        pos[0], pos[1], pos[2], r00, r01, r02, r10, r11, r12, r20, r21, r22
    )
}

fn mesh_world_aabb_roblox(mesh_pos: &[[f32; 3]], wm: &Mat4, u_scale: f32) -> ([f32; 3], [f32; 3]) {
    let mut mn = [f32::MAX; 3];
    let mut mx = [f32::MIN; 3];
    for &vp in mesh_pos {
        let wp = wm.transform_point(Vec3::from_arr(vp));
        let rx = -wp.x * u_scale;
        let ry = wp.y * u_scale;
        let rz = -wp.z * u_scale;
        mn[0] = mn[0].min(rx); mn[1] = mn[1].min(ry); mn[2] = mn[2].min(rz);
        mx[0] = mx[0].max(rx); mx[1] = mx[1].max(ry); mx[2] = mx[2].max(rz);
    }
    if !mn[0].is_finite() {
        ([0.0; 3], [1.0; 3])
    } else {
        (mn, mx)
    }
}

/// Build an optional coarse terrain height lookup grid in Roblox stud coordinates for smart ground seating.
fn build_terrain_height_grid(engine: &SceneEngine, u_scale: f32) -> Option<([f32; 4], usize, Vec<f32>)> {
    let terrains: Vec<&SceneObject> = engine
        .state
        .objects
        .iter()
        .filter(|o| o.visible && !o.is_ref && o.kind == "terrain")
        .collect();
    if terrains.is_empty() {
        return None;
    }
    let mut mn_x = f32::MAX;
    let mut mx_x = f32::MIN;
    let mut mn_z = f32::MAX;
    let mut mx_z = f32::MIN;
    let mut pts: Vec<[f32; 3]> = Vec::new();
    for t in terrains {
        let m = engine.get_object_mesh(t);
        let wm = engine.rest_world_matrix(&t.id);
        for &vp in &m.positions {
            let wp = wm.transform_point(Vec3::from_arr(vp));
            let r = [-wp.x * u_scale, wp.y * u_scale, -wp.z * u_scale];
            mn_x = mn_x.min(r[0]); mx_x = mx_x.max(r[0]);
            mn_z = mn_z.min(r[2]); mx_z = mx_z.max(r[2]);
            pts.push(r);
        }
    }
    if pts.is_empty() || !mn_x.is_finite() {
        return None;
    }
    let g = 32usize;
    let sx = (mx_x - mn_x).max(1.0);
    let sz = (mx_z - mn_z).max(1.0);
    let mut grid = vec![f32::MIN; g * g];
    for p in &pts {
        let ix = (((p[0] - mn_x) / sx) * (g - 1) as f32).round().clamp(0.0, (g - 1) as f32) as usize;
        let iz = (((p[2] - mn_z) / sz) * (g - 1) as f32).round().clamp(0.0, (g - 1) as f32) as usize;
        let idx = iz * g + ix;
        if p[1] > grid[idx] {
            grid[idx] = p[1];
        }
    }
    Some(([mn_x, mx_x, mn_z, mx_z], g, grid))
}

fn sample_terrain_y(grid_opt: Option<&([f32; 4], usize, Vec<f32>)>, x: f32, z: f32) -> f32 {
    let Some(([mn_x, mx_x, mn_z, mx_z], g, grid)) = grid_opt else {
        return 0.0;
    };
    let sx = (mx_x - mn_x).max(1.0);
    let sz = (mx_z - mn_z).max(1.0);
    let ix = (((x - mn_x) / sx) * (*g - 1) as f32).round().clamp(0.0, (*g - 1) as f32) as usize;
    let iz = (((z - mn_z) / sz) * (*g - 1) as f32).round().clamp(0.0, (*g - 1) as f32) as usize;
    let v = grid[iz * *g + ix];
    if v.is_finite() && v > f32::MIN * 0.5 { v } else { 0.0 }
}

fn root_ancestor_id<'a>(obj: &'a SceneObject, by_id: &HashMap<&str, &'a SceneObject>) -> String {
    let mut cur = obj;
    for _ in 0..16 {
        if let Some(ref pid) = cur.parent {
            if let Some(&par) = by_id.get(pid.as_str()) {
                cur = par;
                continue;
            }
        }
        break;
    }
    // Strip standard primary-part suffix so e.g. `oak1_trunk` groups cleanly as Model `oak1`
    for suf in ["_trunk", "_roof", "_frame", "_canopy", "_deck", "_curb", "_posts", "_foliage", "_wall"] {
        if let Some(stem) = cur.id.strip_suffix(suf) {
            if !stem.is_empty() {
                return stem.to_string();
            }
        }
    }
    cur.id.clone()
}

struct PartRecord {
    name: String,
    group: String,
    mesh_id: String,
    center: [f32; 3],
    rot_deg: [f32; 3],
    size: [f32; 3],
    aabb_min: [f32; 3],
    aabb_max: [f32; 3],
    can_collide: bool,
    cf_token: u32,
    mat_key: String,
    base_mat_token: u32,
    mat_variant: String,
    color_u32: u32,
    transparency: f32,
    color_map: String,
    normal_map: String,
    roughness_map: String,
    metalness_map: String,
    alpha_mode: String,
    prompt: String,
    is_terrain: bool,
}

fn emit_meshpart_xml(xml: &mut String, pt: &PartRecord, pref: &str, sa_idx: usize, indent: &str) {
    xml.push_str(&format!("{}<Item class=\"MeshPart\" referent=\"{}\">\n", indent, pref));
    xml.push_str(&format!("{}  <Properties>\n", indent));
    xml.push_str(&format!("{}    <string name=\"Name\">{}</string>\n", indent, xml_esc(&pt.name)));
    xml.push_str(&format!("{}    <Content name=\"MeshId\"><url>{}</url></Content>\n", indent, xml_esc(&pt.mesh_id)));
    xml.push_str(&format!("{}    <bool name=\"Anchored\">true</bool>\n", indent));
    xml.push_str(&format!("{}    <bool name=\"CanCollide\">{}</bool>\n", indent, if pt.can_collide { "true" } else { "false" }));
    xml.push_str(&format!("{}    <bool name=\"CanQuery\">{}</bool>\n", indent, if pt.can_collide { "true" } else { "false" }));
    xml.push_str(&format!("{}    <token name=\"CollisionFidelity\">{}</token>\n", indent, pt.cf_token));
    xml.push_str(&format!("{}    <Color3uint8 name=\"Color3uint8\">{}</Color3uint8>\n", indent, pt.color_u32));
    xml.push_str(&format!("{}    <token name=\"Material\">{}</token>\n", indent, pt.base_mat_token));
    if !pt.mat_variant.is_empty() {
        xml.push_str(&format!("{}    <string name=\"MaterialVariant\">{}</string>\n", indent, xml_esc(&pt.mat_variant)));
    }
    xml.push_str(&format!("{}    <float name=\"Transparency\">{:.4}</float>\n", indent, pt.transparency));
    xml.push_str(&format!(
        "{}    <Vector3 name=\"size\"><X>{:.4}</X><Y>{:.4}</Y><Z>{:.4}</Z></Vector3>\n",
        indent, pt.size[0].max(0.05), pt.size[1].max(0.05), pt.size[2].max(0.05)
    ));
    xml.push_str(&format!("{}    {}\n", indent, cframe_xml_euler(pt.center, pt.rot_deg)));
    xml.push_str(&format!("{}  </Properties>\n", indent));

    // Attach SurfaceAppearance whenever PBR maps are bound (and not delegated purely to MaterialVariant) OR AlphaMode=Transparency
    let has_maps = !pt.color_map.is_empty() || !pt.normal_map.is_empty() || !pt.roughness_map.is_empty() || !pt.metalness_map.is_empty();
    let need_sa = (has_maps && pt.mat_variant.is_empty()) || pt.alpha_mode.eq_ignore_ascii_case("Transparency");
    if need_sa {
        xml.push_str(&format!("{}  <Item class=\"SurfaceAppearance\" referent=\"RBX_SA_{}\">\n", indent, sa_idx));
        xml.push_str(&format!("{}    <Properties>\n", indent));
        xml.push_str(&format!("{}      <string name=\"Name\">{}_SurfaceAppearance</string>\n", indent, xml_esc(&safe_name(&pt.mat_key))));
        xml.push_str(&format!("{}      <token name=\"AlphaMode\">{}</token>\n", indent, alpha_mode_token(&pt.alpha_mode)));
        if !pt.color_map.is_empty() {
            xml.push_str(&format!("{}      <Content name=\"ColorMap\"><url>{}</url></Content>\n", indent, xml_esc(&pt.color_map)));
        }
        if !pt.normal_map.is_empty() {
            xml.push_str(&format!("{}      <Content name=\"NormalMap\"><url>{}</url></Content>\n", indent, xml_esc(&pt.normal_map)));
        }
        if !pt.roughness_map.is_empty() {
            xml.push_str(&format!("{}      <Content name=\"RoughnessMap\"><url>{}</url></Content>\n", indent, xml_esc(&pt.roughness_map)));
        }
        if !pt.metalness_map.is_empty() {
            xml.push_str(&format!("{}      <Content name=\"MetalnessMap\"><url>{}</url></Content>\n", indent, xml_esc(&pt.metalness_map)));
        }
        xml.push_str(&format!("{}    </Properties>\n", indent));
        xml.push_str(&format!("{}  </Item>\n", indent));
    }

    if !pt.prompt.is_empty() {
        xml.push_str(&format!("{}  <Item class=\"ProximityPrompt\" referent=\"RBX_PP_{}\">\n", indent, sa_idx));
        xml.push_str(&format!("{}    <Properties>\n", indent));
        xml.push_str(&format!("{}      <string name=\"ActionText\">{}</string>\n", indent, xml_esc(&pt.prompt)));
        xml.push_str(&format!("{}      <string name=\"ObjectText\">{}</string>\n", indent, xml_esc(&pt.name)));
        xml.push_str(&format!("{}    </Properties>\n", indent));
        xml.push_str(&format!("{}  </Item>\n", indent));
    }

    xml.push_str(&format!("{}</Item>\n", indent));
}

/// Compile a full Roblox Scene / Zone `.rbxmx` ready for 1-call `polaris_import_rbxmx`.
pub fn build_roblox_scene_rbxmx(
    engine: &SceneEngine,
    scene_name: &str,
    instances: &[Value],
    mat_entries: &[RobloxMaterialLibEntry],
    opts: &RobloxSceneRbxmxOptions,
) -> (String, usize, usize) {
    let sname = safe_name(if scene_name.is_empty() { "MeshForgeScene" } else { scene_name });
    let u_scale = engine.studs_scale();
    let terrain_grid = build_terrain_height_grid(engine, u_scale);

    let mat_lib_by_key: HashMap<&str, &RobloxMaterialLibEntry> = mat_entries
        .iter()
        .map(|e| (e.material_key.as_str(), e))
        .collect();
    let def_mat = MaterialDef::default_mat("default");

    let mut parts: Vec<PartRecord> = Vec::new();

    // 1. Scene objects from engine (when `instances` is empty or `include_scene_objects` is explicitly true)
    if opts.include_scene_objects {
        let vis_objs: Vec<&SceneObject> = engine
            .state
            .objects
            .iter()
            .filter(|o| o.visible && !o.is_ref && !o.kind.starts_with("vfx_"))
            .collect();
        let by_id: HashMap<&str, &SceneObject> = vis_objs.iter().map(|&o| (o.id.as_str(), o)).collect();

        for o in &vis_objs {
            let mesh = engine.get_object_mesh(o);
            if mesh.positions.is_empty() {
                continue;
            }
            let wm = engine.rest_world_matrix(&o.id);
            let (mn, mx) = mesh_world_aabb_roblox(&mesh.positions, &wm, u_scale);
            let center = [(mn[0] + mx[0]) * 0.5, (mn[1] + mx[1]) * 0.5, (mn[2] + mx[2]) * 0.5];
            let size = [(mx[0] - mn[0]).max(0.05), (mx[1] - mn[1]).max(0.05), (mx[2] - mn[2]).max(0.05)];
            let mat = engine.state.materials.get(&o.material).unwrap_or(&def_mat);
            let lib_e = mat_lib_by_key.get(o.material.as_str()).copied();

            let (can_collide, cf_token) = classify_scene_collision(
                &o.id,
                &o.kind,
                &o.material,
                Some(mat),
                o.collider.as_deref(),
                None,
                None,
            );
            let alpha_mode = lib_e
                .map(|e| e.alpha_mode.clone())
                .unwrap_or_else(|| if mat.blend.eq_ignore_ascii_case("alpha") || mat.alpha_cut[0] > 0.01 { "Transparency".into() } else { "Overlay".into() });
            let color_map = lib_e.map(|e| e.color_map.clone()).unwrap_or_default();
            let normal_map = lib_e.map(|e| e.normal_map.clone()).unwrap_or_default();
            let roughness_map = lib_e.map(|e| e.roughness_map.clone()).unwrap_or_default();
            let metalness_map = lib_e.map(|e| e.metalness_map.clone()).unwrap_or_default();

            let use_mv = lib_e
                .map(|e| e.use_material_variant && e.alpha_mode != "Transparency")
                .unwrap_or(opts.use_material_variant && alpha_mode != "Transparency");
            let mat_variant = if use_mv && !o.material.is_empty() {
                format!("MF_{}", safe_name(&o.material))
            } else {
                String::new()
            };
            let base_mat_name = lib_e.map(|e| e.base_material.as_str()).unwrap_or_else(|| infer_roblox_base_material(mat));
            let base_mat_token = roblox_base_material_token(base_mat_name);
            let col_hex = if !color_map.is_empty() {
                "#ffffff"
            } else if mat.emissive_intensity >= 0.45 && mat.emissive != "#000000" {
                &mat.emissive
            } else {
                &mat.color
            };
            let mesh_id = opts
                .mesh_ids
                .get(&o.id)
                .or_else(|| opts.mesh_ids.get(&safe_name(&o.id)))
                .cloned()
                .unwrap_or_default();

            parts.push(PartRecord {
                name: safe_name(&o.id),
                group: safe_name(&root_ancestor_id(o, &by_id)),
                mesh_id,
                center,
                rot_deg: [0.0; 3],
                size,
                aabb_min: mn,
                aabb_max: mx,
                can_collide,
                cf_token,
                mat_key: o.material.clone(),
                base_mat_token,
                mat_variant,
                color_u32: color3_uint8(col_hex),
                transparency: (1.0 - mat.opacity).clamp(0.0, 0.95),
                color_map,
                normal_map,
                roughness_map,
                metalness_map,
                alpha_mode,
                prompt: String::new(),
                is_terrain: o.kind == "terrain" || o.kind == "floor" || o.kind == "plane",
            });
        }
    }

    // 2. Smart ground_seat=true across grouped scene models (never drops roofs/windows resting on walls!)
    if opts.ground_seat && !parts.is_empty() {
        let mut grp_bounds: HashMap<String, ([f32; 3], [f32; 3], bool)> = HashMap::new();
        for pt in &parts {
            let e = grp_bounds.entry(pt.group.clone()).or_insert((pt.aabb_min, pt.aabb_max, pt.is_terrain));
            for k in 0..3 {
                e.0[k] = e.0[k].min(pt.aabb_min[k]);
                e.1[k] = e.1[k].max(pt.aabb_max[k]);
            }
            e.2 = e.2 || pt.is_terrain;
        }
        // Determine which groups are supported from below by another solid group (e.g., roof on walls)
        let mut grp_dy: HashMap<String, f32> = HashMap::new();
        let all_grps: Vec<(String, [f32; 3], [f32; 3], bool)> = grp_bounds
            .iter()
            .map(|(k, &(mn, mx, is_t))| (k.clone(), mn, mx, is_t))
            .collect();
        for (gname, mn, mx, is_t) in &all_grps {
            if *is_t {
                grp_dy.insert(gname.clone(), 0.0);
                continue;
            }
            let cx = (mn[0] + mx[0]) * 0.5;
            let cz = (mn[2] + mx[2]) * 0.5;
            let has_support_below = all_grps.iter().any(|(og, omn, omx, ot)| {
                if og == gname || *ot {
                    return false;
                }
                let x_ov = mn[0] < omx[0] - 0.05 && mx[0] > omn[0] + 0.05;
                let z_ov = mn[2] < omx[2] - 0.05 && mx[2] > omn[2] + 0.05;
                x_ov && z_ov && omn[1] < mn[1] - 0.10 && omx[1] <= mn[1] + 0.65
            });
            if !has_support_below {
                let target_y = sample_terrain_y(terrain_grid.as_ref(), cx, cz);
                grp_dy.insert(gname.clone(), target_y - mn[1]);
            } else {
                grp_dy.insert(gname.clone(), 0.0);
            }
        }
        for pt in &mut parts {
            if let Some(&dy) = grp_dy.get(&pt.group) {
                if dy.abs() > 1e-4 {
                    pt.center[1] += dy;
                    pt.aabb_min[1] += dy;
                    pt.aabb_max[1] += dy;
                }
            }
        }
    }

    // 3. Explicit `instances` array (each entry placed directly with ground_seat & sane collision)
    for (idx, it) in instances.iter().enumerate() {
        let model = it.get("model").or_else(|| it.get("name")).and_then(|v| v.as_str()).unwrap_or("Prop");
        let label = it.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| format!("{}_{}", model, idx + 1));
        let group = it.get("group").and_then(|v| v.as_str()).map(safe_name).unwrap_or_else(|| safe_name(&label));
        let mesh_id = it
            .get("mesh_id")
            .or_else(|| it.get("asset_id"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .or_else(|| opts.mesh_ids.get(model).cloned())
            .unwrap_or_default();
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
        let size = it.get("size").and_then(|v| v.as_array()).map(|a| {
            [
                (a.first().and_then(|x| x.as_f64()).unwrap_or(4.0) as f32 * sc).max(0.05),
                (a.get(1).and_then(|x| x.as_f64()).unwrap_or(4.0) as f32 * sc).max(0.05),
                (a.get(2).and_then(|x| x.as_f64()).unwrap_or(4.0) as f32 * sc).max(0.05),
            ]
        }).unwrap_or([4.0 * sc, 4.0 * sc, 4.0 * sc]);
        let seat_it = it.get("ground_seat").and_then(|v| v.as_bool()).unwrap_or(opts.ground_seat);
        let base_y = if seat_it && pos[1].abs() < 1e-3 && terrain_grid.is_some() {
            sample_terrain_y(terrain_grid.as_ref(), pos[0], pos[2])
        } else {
            pos[1]
        };
        let cy = if seat_it { base_y + size[1] * 0.5 } else { pos[1] };

        let mat_key = it.get("material").and_then(|v| v.as_str()).unwrap_or(model).to_string();
        let lib_e = mat_lib_by_key.get(mat_key.as_str()).copied();
        let color_map = it.get("color_map").and_then(|v| v.as_str()).map(|s| s.to_string()).or_else(|| lib_e.map(|e| e.color_map.clone())).unwrap_or_default();
        let normal_map = it.get("normal_map").and_then(|v| v.as_str()).map(|s| s.to_string()).or_else(|| lib_e.map(|e| e.normal_map.clone())).unwrap_or_default();
        let roughness_map = it.get("roughness_map").and_then(|v| v.as_str()).map(|s| s.to_string()).or_else(|| lib_e.map(|e| e.roughness_map.clone())).unwrap_or_default();
        let metalness_map = it.get("metalness_map").and_then(|v| v.as_str()).map(|s| s.to_string()).or_else(|| lib_e.map(|e| e.metalness_map.clone())).unwrap_or_default();
        let alpha_mode = it.get("alpha_mode").and_then(|v| v.as_str()).map(|s| s.to_string()).or_else(|| lib_e.map(|e| e.alpha_mode.clone())).unwrap_or_else(|| "Overlay".into());
        let mat_variant = it
            .get("material_variant")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .or_else(|| {
                let use_mv = lib_e.map(|e| e.use_material_variant && e.alpha_mode != "Transparency").unwrap_or(false);
                if use_mv { Some(format!("MF_{}", safe_name(&mat_key))) } else { None }
            })
            .unwrap_or_default();
        let base_mat_name = it.get("base_material").and_then(|v| v.as_str()).or_else(|| lib_e.map(|e| e.base_material.as_str())).unwrap_or("SmoothPlastic");
        let explicit_cc = it.get("can_collide").and_then(|v| v.as_bool());
        let explicit_cf = it.get("collision_fidelity").and_then(|v| v.as_str());
        let (can_collide, cf_token) = classify_scene_collision(&label, model, &mat_key, None, None, explicit_cc, explicit_cf);
        let col_hex = it.get("color").and_then(|v| v.as_str()).unwrap_or("#ffffff");
        let prompt = it.get("prompt").and_then(|v| v.as_str()).unwrap_or("").to_string();

        parts.push(PartRecord {
            name: safe_name(&label),
            group,
            mesh_id,
            center: [pos[0], cy, pos[2]],
            rot_deg: rot,
            size,
            aabb_min: [pos[0] - size[0] * 0.5, cy - size[1] * 0.5, pos[2] - size[2] * 0.5],
            aabb_max: [pos[0] + size[0] * 0.5, cy + size[1] * 0.5, pos[2] + size[2] * 0.5],
            can_collide,
            cf_token,
            mat_key,
            base_mat_token: roblox_base_material_token(base_mat_name),
            mat_variant,
            color_u32: color3_uint8(col_hex),
            transparency: 0.0,
            color_map,
            normal_map,
            roughness_map,
            metalness_map,
            alpha_mode,
            prompt,
            is_terrain: false,
        });
    }

    // Group parts preserving deterministic insertion order
    let mut group_order: Vec<String> = Vec::new();
    let mut by_group: HashMap<String, Vec<usize>> = HashMap::new();
    for (idx, pt) in parts.iter().enumerate() {
        if !by_group.contains_key(&pt.group) {
            group_order.push(pt.group.clone());
        }
        by_group.entry(pt.group.clone()).or_default().push(idx);
    }

    let mut xml = String::with_capacity(4096 + parts.len() * 1100);
    xml.push_str("<roblox xmlns:xmime=\"http://www.w3.org/2005/05/xmlmime\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:noNamespaceSchemaLocation=\"http://www.roblox.com/roblox.xsd\" version=\"4\">\n");
    xml.push_str("  <External>null</External>\n  <External>nil</External>\n");
    xml.push_str("  <Item class=\"Folder\" referent=\"RBX_SCENE_ROOT\">\n");
    xml.push_str("    <Properties>\n");
    xml.push_str(&format!("      <string name=\"Name\">{}</string>\n", xml_esc(&sname)));
    xml.push_str("    </Properties>\n");

    // Emit MaterialVariants folder whenever any MaterialVariant is linked
    let mv_entries: Vec<&RobloxMaterialLibEntry> = mat_entries
        .iter()
        .filter(|e| e.use_material_variant && e.alpha_mode != "Transparency")
        .collect();
    if !mv_entries.is_empty() {
        xml.push_str("    <Item class=\"Folder\" referent=\"RBX_MATVAR_DIR\">\n");
        xml.push_str("      <Properties><string name=\"Name\">MaterialVariants</string></Properties>\n");
        for (mi, e) in mv_entries.iter().enumerate() {
            let vname = format!("MF_{}", safe_name(&e.material_key));
            xml.push_str(&format!("      <Item class=\"MaterialVariant\" referent=\"RBX_MV_{}\">\n", mi));
            xml.push_str("        <Properties>\n");
            xml.push_str(&format!("          <string name=\"Name\">{}</string>\n", xml_esc(&vname)));
            xml.push_str(&format!("          <token name=\"BaseMaterial\">{}</token>\n", roblox_base_material_token(&e.base_material)));
            xml.push_str(&format!("          <token name=\"MaterialPattern\">{}</token>\n", if e.organic_pattern { 1 } else { 0 }));
            xml.push_str(&format!("          <float name=\"StudsPerTile\">{:.2}</float>\n", e.studs_per_tile.clamp(1.0, 64.0)));
            if !e.color_map.is_empty() {
                xml.push_str(&format!("          <Content name=\"ColorMap\"><url>{}</url></Content>\n", xml_esc(&e.color_map)));
            }
            if !e.normal_map.is_empty() {
                xml.push_str(&format!("          <Content name=\"NormalMap\"><url>{}</url></Content>\n", xml_esc(&e.normal_map)));
            }
            if !e.roughness_map.is_empty() {
                xml.push_str(&format!("          <Content name=\"RoughnessMap\"><url>{}</url></Content>\n", xml_esc(&e.roughness_map)));
            }
            if !e.metalness_map.is_empty() {
                xml.push_str(&format!("          <Content name=\"MetalnessMap\"><url>{}</url></Content>\n", xml_esc(&e.metalness_map)));
            }
            xml.push_str("        </Properties>\n");
            xml.push_str("      </Item>\n");
        }
        xml.push_str("    </Item>\n");
    }

    let mut part_counter = 0usize;
    for (gi, gname) in group_order.iter().enumerate() {
        let idxs = &by_group[gname];
        if idxs.len() == 1 {
            let pt = &parts[idxs[0]];
            let pref = format!("RBX_MP_{}", part_counter);
            emit_meshpart_xml(&mut xml, pt, &pref, part_counter, "    ");
            part_counter += 1;
        } else {
            let primary_ref = format!("RBX_MP_{}", part_counter);
            xml.push_str(&format!("    <Item class=\"Model\" referent=\"RBX_GRP_{}\">\n", gi));
            xml.push_str("      <Properties>\n");
            xml.push_str(&format!("        <string name=\"Name\">{}</string>\n", xml_esc(gname)));
            xml.push_str(&format!("        <Ref name=\"PrimaryPart\">{}</Ref>\n", primary_ref));
            xml.push_str("      </Properties>\n");
            for &pi in idxs {
                let pt = &parts[pi];
                let pref = format!("RBX_MP_{}", part_counter);
                emit_meshpart_xml(&mut xml, pt, &pref, part_counter, "      ");
                part_counter += 1;
            }
            xml.push_str("    </Item>\n");
        }
    }

    // Scene point/spot lights
    let scene_lights: Vec<_> = engine.state.lights.iter().filter(|l| l.intensity > 0.0 && l.kind != "dir").collect();
    if !scene_lights.is_empty() {
        xml.push_str("    <Item class=\"Folder\" referent=\"RBX_LIGHTS_DIR\">\n");
        xml.push_str("      <Properties><string name=\"Name\">SceneLights</string></Properties>\n");
        for (li, l) in scene_lights.iter().enumerate() {
            let [r, g, b] = hex_to_rgb_f32(&l.color);
            let p = [-l.pos[0] * u_scale, l.pos[1] * u_scale, -l.pos[2] * u_scale];
            xml.push_str(&format!("      <Item class=\"Part\" referent=\"RBX_LP_{}\">\n", li));
            xml.push_str("        <Properties>\n");
            xml.push_str(&format!("          <string name=\"Name\">{}</string>\n", xml_esc(&safe_name(&l.id))));
            xml.push_str("          <bool name=\"Anchored\">true</bool>\n");
            xml.push_str("          <bool name=\"CanCollide\">false</bool>\n");
            xml.push_str("          <float name=\"Transparency\">1</float>\n");
            xml.push_str("          <Vector3 name=\"size\"><X>0.5</X><Y>0.5</Y><Z>0.5</Z></Vector3>\n");
            xml.push_str(&format!("          {}\n", cframe_xml_euler(p, [0.0; 3])));
            xml.push_str("        </Properties>\n");
            xml.push_str(&format!("        <Item class=\"PointLight\" referent=\"RBX_PL_{}\">\n", li));
            xml.push_str("          <Properties>\n");
            xml.push_str(&format!("            <Color3 name=\"Color\"><R>{:.4}</R><G>{:.4}</G><B>{:.4}</B></Color3>\n", r, g, b));
            xml.push_str(&format!("            <float name=\"Brightness\">{:.2}</float>\n", l.intensity.clamp(0.1, 8.0)));
            xml.push_str(&format!("            <float name=\"Range\">{:.1}</float>\n", (l.intensity * 10.0).clamp(8.0, 48.0)));
            xml.push_str("          </Properties>\n");
            xml.push_str("        </Item>\n");
            xml.push_str("      </Item>\n");
        }
        xml.push_str("    </Item>\n");
    }

    // ProximityPrompt anchors from scene sockets containing "prompt"
    let prompt_sockets: Vec<_> = engine.state.sockets.iter().filter(|sk| sk.id.to_lowercase().contains("prompt")).collect();
    if !prompt_sockets.is_empty() {
        xml.push_str("    <Item class=\"Folder\" referent=\"RBX_PROMPTS_DIR\">\n");
        xml.push_str("      <Properties><string name=\"Name\">PromptAnchors</string></Properties>\n");
        for (si, sk) in prompt_sockets.iter().enumerate() {
            let wp = engine.resolve_anchor_world_pos_at(&sk.id, 0.0).unwrap_or(Vec3::from_arr(sk.pos));
            let p = [-wp.x * u_scale, wp.y * u_scale, -wp.z * u_scale];
            xml.push_str(&format!("      <Item class=\"Part\" referent=\"RBX_PA_{}\">\n", si));
            xml.push_str("        <Properties>\n");
            xml.push_str(&format!("          <string name=\"Name\">{}</string>\n", xml_esc(&safe_name(&sk.id))));
            xml.push_str("          <bool name=\"Anchored\">true</bool>\n");
            xml.push_str("          <bool name=\"CanCollide\">false</bool>\n");
            xml.push_str("          <float name=\"Transparency\">1</float>\n");
            xml.push_str("          <Vector3 name=\"size\"><X>1</X><Y>1</Y><Z>1</Z></Vector3>\n");
            xml.push_str(&format!("          {}\n", cframe_xml_euler(p, [0.0; 3])));
            xml.push_str("        </Properties>\n");
            xml.push_str(&format!("        <Item class=\"ProximityPrompt\" referent=\"RBX_PAP_{}\">\n", si));
            xml.push_str("          <Properties>\n");
            xml.push_str("            <string name=\"ActionText\">Interact</string>\n");
            xml.push_str(&format!("            <string name=\"ObjectText\">{}</string>\n", xml_esc(&safe_name(&sk.id))));
            xml.push_str("          </Properties>\n");
            xml.push_str("        </Item>\n");
            xml.push_str("      </Item>\n");
        }
        xml.push_str("    </Item>\n");
    }

    xml.push_str("  </Item>\n</roblox>\n");
    (xml, parts.len(), group_order.len())
}
