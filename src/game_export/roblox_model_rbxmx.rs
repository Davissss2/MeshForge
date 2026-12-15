// Native Assembled Roblox 3D Model (.rbxmx) Exporter
// Emits a ready-to-import Roblox XML Model containing:
// - Model (with PrimaryPart Ref)
// - MeshPart per part / material group (MeshId, Size, CFrame, Color3uint8, Material, CollisionFidelity)
// - Nested SurfaceAppearance (ColorMap, NormalMap, RoughnessMap, MetalnessMap, AlphaMode)
// - Nested Attachment nodes from scene sockets / rig attach points
// - Nested WeldConstraint nodes binding every child MeshPart to PrimaryPart (zero InsertService glue!)

use std::collections::HashMap;

use crate::math::{Mat4, Vec3};
use crate::scene::{MaterialDef, SceneEngine, SceneObject};
use crate::textures::hex_to_rgb_f32;

use super::blender_bridge::PbrAssetIds;
use super::safe_name;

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

fn roblox_material_token(mat: &MaterialDef) -> u32 {
    if mat.emissive_intensity >= 0.45 && mat.emissive != "#000000" {
        return 288; // Enum.Material.Neon
    }
    if mat.transmission >= 0.25 || (1.0 - mat.opacity) >= 0.25 {
        return 1568; // Enum.Material.Glass
    }
    if let Some(ref tex) = mat.texture {
        let p = tex.kind.to_ascii_lowercase();
        if p.contains("wood") || p.contains("plank") || p.contains("bark") { return 512; }
        if p.contains("stone") || p.contains("rock") || p.contains("brick") || p.contains("cobble") { return 800; }
        if p.contains("marble") { return 784; }
        if p.contains("fabric") || p.contains("cloth") || p.contains("leather") { return 1312; }
        if p.contains("grass") || p.contains("moss") { return 1280; }
        if p.contains("ice") { return 1536; }
    }
    if mat.metallic >= 0.55 {
        1088 // Enum.Material.Metal
    } else if mat.roughness >= 0.82 {
        816 // Enum.Material.Concrete
    } else {
        272 // Enum.Material.SmoothPlastic
    }
}

fn collision_fidelity_token(cf: Option<&str>) -> u32 {
    match cf.unwrap_or("Default").trim().to_ascii_lowercase().as_str() {
        "hull" => 1,
        "box" => 2,
        "precise" | "preciseconvexdecomposition" | "precise_convex" => 3,
        _ => 0,
    }
}

fn alpha_mode_token(mode: &str) -> u32 {
    if mode.eq_ignore_ascii_case("Transparency") { 1 } else { 0 }
}

fn mesh_world_aabb_roblox(mesh_pos: &[[f32; 3]], wm: &Mat4, u_scale: f32, sc: f32) -> ([f32; 3], [f32; 3]) {
    let mut mn = [f32::MAX; 3];
    let mut mx = [f32::MIN; 3];
    for &vp in mesh_pos {
        let wp = wm.transform_point(Vec3::from_arr(vp));
        let rx = -wp.x * u_scale * sc;
        let ry = wp.y * u_scale * sc;
        let rz = -wp.z * u_scale * sc;
        mn[0] = mn[0].min(rx); mn[1] = mn[1].min(ry); mn[2] = mn[2].min(rz);
        mx[0] = mx[0].max(rx); mx[1] = mx[1].max(ry); mx[2] = mx[2].max(rz);
    }
    if !mn[0].is_finite() {
        ([0.0; 3], [1.0; 3])
    } else {
        (mn, mx)
    }
}

/// Export an assembled Roblox `.rbxmx` Model with `MeshPart`, `SurfaceAppearance`,
/// `Attachment`, `WeldConstraint`, and `CollisionFidelity`.
pub fn export_scene_roblox_model_rbxmx(
    engine: &SceneEngine,
    model_name: &str,
    pbr: &PbrAssetIds,
    scale: f32,
    merge_by_material: bool,
) -> String {
    let mname = safe_name(if model_name.is_empty() { "MeshForgeModel" } else { model_name });
    let sc = scale.clamp(0.05, 50.0);
    let u_scale = engine.studs_scale();

    let mut objs: Vec<&SceneObject> = engine
        .state
        .objects
        .iter()
        .filter(|o| o.visible && !o.is_ref && !o.kind.starts_with("vfx_") && o.kind != "plane" && o.kind != "floor")
        .collect();
    if objs.is_empty() {
        objs = engine.state.objects.iter().filter(|o| o.visible && !o.is_ref).collect();
    }

    // Global bounding box so model bottom-center sits cleanly on ground (Y=0)
    let mut g_min = [f32::MAX; 3];
    let mut g_max = [f32::MIN; 3];
    for o in &objs {
        let mesh = engine.get_object_mesh(o);
        let wm = engine.rest_world_matrix(&o.id);
        let (mn, mx) = mesh_world_aabb_roblox(&mesh.positions, &wm, u_scale, sc);
        for k in 0..3 {
            g_min[k] = g_min[k].min(mn[k]);
            g_max[k] = g_max[k].max(mx[k]);
        }
    }
    if !g_min[0].is_finite() {
        g_min = [0.0; 3];
        g_max = [2.0; 3];
    }
    let pivot = [
        (g_min[0] + g_max[0]) * 0.5,
        if pbr.ground_seat { g_min[1] } else { (g_min[1] + g_max[1]) * 0.5 },
        (g_min[2] + g_max[2]) * 0.5,
    ];

    struct RbxPartSpec {
        name: String,
        mat_name: String,
        center: [f32; 3],
        size: [f32; 3],
        mesh_id: String,
        color_map: String,
        normal_map: String,
        roughness_map: String,
        metalness_map: String,
        alpha_mode: String,
        mat: MaterialDef,
    }

    let def_mat = MaterialDef::default_mat("default");
    let mat_pbr_map: HashMap<&str, &super::blender_bridge::MaterialPbrEntry> = pbr
        .material_pbr
        .iter()
        .map(|e| (e.material.as_str(), e))
        .collect();

    let mut parts: Vec<RbxPartSpec> = Vec::new();
    if merge_by_material && !objs.is_empty() {
        let mut order: Vec<String> = Vec::new();
        let mut bounds_by_mat: HashMap<String, ([f32; 3], [f32; 3])> = HashMap::new();
        for o in &objs {
            let mesh = engine.get_object_mesh(o);
            let wm = engine.rest_world_matrix(&o.id);
            let (mn, mx) = mesh_world_aabb_roblox(&mesh.positions, &wm, u_scale, sc);
            if let Some(entry) = bounds_by_mat.get_mut(&o.material) {
                for k in 0..3 {
                    entry.0[k] = entry.0[k].min(mn[k]);
                    entry.1[k] = entry.1[k].max(mx[k]);
                }
            } else {
                order.push(o.material.clone());
                bounds_by_mat.insert(o.material.clone(), (mn, mx));
            }
        }
        for mat_key in order {
            let (mn, mx) = bounds_by_mat[&mat_key];
            let mat = engine.state.materials.get(&mat_key).cloned().unwrap_or_else(|| def_mat.clone());
            let mp = mat_pbr_map.get(mat_key.as_str()).copied();
            let center = [
                (mn[0] + mx[0]) * 0.5 - pivot[0],
                (mn[1] + mx[1]) * 0.5 - pivot[1],
                (mn[2] + mx[2]) * 0.5 - pivot[2],
            ];
            let size = [
                (mx[0] - mn[0]).max(0.05),
                (mx[1] - mn[1]).max(0.05),
                (mx[2] - mn[2]).max(0.05),
            ];
            parts.push(RbxPartSpec {
                name: safe_name(&format!("{}_{}", mname, mat_key)),
                mat_name: mat_key.clone(),
                center,
                size,
                mesh_id: pbr.mesh_id.clone(),
                color_map: mp.map(|e| e.color_map.clone()).unwrap_or_else(|| pbr.color_map.clone()),
                normal_map: mp.map(|e| e.normal_map.clone()).unwrap_or_else(|| pbr.normal_map.clone()),
                roughness_map: mp.map(|e| e.roughness_map.clone()).unwrap_or_else(|| pbr.roughness_map.clone()),
                metalness_map: mp.map(|e| e.metalness_map.clone()).unwrap_or_else(|| pbr.metalness_map.clone()),
                alpha_mode: mp.map(|e| e.alpha_mode.clone()).unwrap_or_else(|| pbr.alpha_mode.clone()),
                mat,
            });
        }
    } else {
        for o in &objs {
            let mesh = engine.get_object_mesh(o);
            let wm = engine.rest_world_matrix(&o.id);
            let (mn, mx) = mesh_world_aabb_roblox(&mesh.positions, &wm, u_scale, sc);
            let mat = engine.state.materials.get(&o.material).cloned().unwrap_or_else(|| def_mat.clone());
            let mp = mat_pbr_map.get(o.material.as_str()).copied();
            let center = [
                (mn[0] + mx[0]) * 0.5 - pivot[0],
                (mn[1] + mx[1]) * 0.5 - pivot[1],
                (mn[2] + mx[2]) * 0.5 - pivot[2],
            ];
            let size = [
                (mx[0] - mn[0]).max(0.05),
                (mx[1] - mn[1]).max(0.05),
                (mx[2] - mn[2]).max(0.05),
            ];
            parts.push(RbxPartSpec {
                name: safe_name(&o.id),
                mat_name: o.material.clone(),
                center,
                size,
                mesh_id: pbr.mesh_id.clone(),
                color_map: mp.map(|e| e.color_map.clone()).unwrap_or_else(|| pbr.color_map.clone()),
                normal_map: mp.map(|e| e.normal_map.clone()).unwrap_or_else(|| pbr.normal_map.clone()),
                roughness_map: mp.map(|e| e.roughness_map.clone()).unwrap_or_else(|| pbr.roughness_map.clone()),
                metalness_map: mp.map(|e| e.metalness_map.clone()).unwrap_or_else(|| pbr.metalness_map.clone()),
                alpha_mode: mp.map(|e| e.alpha_mode.clone()).unwrap_or_else(|| pbr.alpha_mode.clone()),
                mat,
            });
        }
    }

    let cf_tok = collision_fidelity_token(pbr.collision_fidelity.as_deref());
    let primary_ref = if parts.is_empty() { "null" } else { "RBX_PART_0" };
    let primary_center = parts.first().map(|p| p.center).unwrap_or([0.0; 3]);

    let mut xml = String::with_capacity(4096 + parts.len() * 1400);
    xml.push_str("<roblox xmlns:xmime=\"http://www.w3.org/2005/05/xmlmime\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:noNamespaceSchemaLocation=\"http://www.roblox.com/roblox.xsd\" version=\"4\">\n");
    xml.push_str("  <External>null</External>\n  <External>nil</External>\n");
    xml.push_str("  <Item class=\"Model\" referent=\"RBX_MODEL_0\">\n");
    xml.push_str("    <Properties>\n");
    xml.push_str(&format!("      <string name=\"Name\">{}</string>\n", xml_esc(&mname)));
    xml.push_str(&format!("      <Ref name=\"PrimaryPart\">{}</Ref>\n", primary_ref));
    xml.push_str("    </Properties>\n");

    for (i, pt) in parts.iter().enumerate() {
        let pref = format!("RBX_PART_{}", i);
        let col_hex = if pt.mat.emissive_intensity >= 0.45 && pt.mat.emissive != "#000000" {
            &pt.mat.emissive
        } else {
            &pt.mat.color
        };
        let col_u32 = color3_uint8(col_hex);
        let mat_tok = roblox_material_token(&pt.mat);
        let transp = (1.0 - pt.mat.opacity).clamp(0.0, 0.95);
        xml.push_str(&format!("    <Item class=\"MeshPart\" referent=\"{}\">\n", pref));
        xml.push_str("      <Properties>\n");
        xml.push_str(&format!("        <string name=\"Name\">{}</string>\n", xml_esc(&pt.name)));
        xml.push_str(&format!("        <Content name=\"MeshId\"><url>{}</url></Content>\n", xml_esc(&pt.mesh_id)));
        xml.push_str("        <bool name=\"Anchored\">true</bool>\n");
        xml.push_str("        <bool name=\"CanCollide\">true</bool>\n");
        xml.push_str(&format!("        <token name=\"CollisionFidelity\">{}</token>\n", cf_tok));
        xml.push_str(&format!("        <Color3uint8 name=\"Color3uint8\">{}</Color3uint8>\n", col_u32));
        xml.push_str(&format!("        <token name=\"Material\">{}</token>\n", mat_tok));
        xml.push_str(&format!("        <float name=\"Transparency\">{:.4}</float>\n", transp));
        xml.push_str(&format!(
            "        <Vector3 name=\"size\"><X>{:.4}</X><Y>{:.4}</Y><Z>{:.4}</Z></Vector3>\n",
            pt.size[0], pt.size[1], pt.size[2]
        ));
        xml.push_str(&format!(
            "        <CoordinateFrame name=\"CFrame\"><X>{:.4}</X><Y>{:.4}</Y><Z>{:.4}</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>\n",
            pt.center[0], pt.center[1], pt.center[2]
        ));
        xml.push_str("      </Properties>\n");

        // Nested SurfaceAppearance whenever any PBR map is present
        let has_sa = !pt.color_map.is_empty()
            || !pt.normal_map.is_empty()
            || !pt.roughness_map.is_empty()
            || !pt.metalness_map.is_empty();
        if has_sa {
            xml.push_str(&format!("      <Item class=\"SurfaceAppearance\" referent=\"RBX_SA_{}\">\n", i));
            xml.push_str("        <Properties>\n");
            xml.push_str(&format!("          <string name=\"Name\">{}_SurfaceAppearance</string>\n", xml_esc(&pt.mat_name)));
            xml.push_str(&format!("          <token name=\"AlphaMode\">{}</token>\n", alpha_mode_token(&pt.alpha_mode)));
            xml.push_str(&format!("          <Content name=\"ColorMap\"><url>{}</url></Content>\n", xml_esc(&pt.color_map)));
            xml.push_str(&format!("          <Content name=\"NormalMap\"><url>{}</url></Content>\n", xml_esc(&pt.normal_map)));
            xml.push_str(&format!("          <Content name=\"RoughnessMap\"><url>{}</url></Content>\n", xml_esc(&pt.roughness_map)));
            xml.push_str(&format!("          <Content name=\"MetalnessMap\"><url>{}</url></Content>\n", xml_esc(&pt.metalness_map)));
            xml.push_str("        </Properties>\n");
            xml.push_str("      </Item>\n");
        }

        // Nested Attachment(s) on PrimaryPart from scene sockets (plus default RootAttachment)
        if i == 0 {
            xml.push_str("      <Item class=\"Attachment\" referent=\"RBX_ATT_ROOT\">\n");
            xml.push_str("        <Properties>\n");
            xml.push_str("          <string name=\"Name\">RootAttachment</string>\n");
            xml.push_str(&format!(
                "          <CoordinateFrame name=\"CFrame\"><X>{:.4}</X><Y>{:.4}</Y><Z>{:.4}</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>\n",
                -primary_center[0], -primary_center[1], -primary_center[2]
            ));
            xml.push_str("        </Properties>\n");
            xml.push_str("      </Item>\n");
            for (si, sk) in engine.state.sockets.iter().enumerate() {
                let lx = -sk.pos[0] * u_scale * sc - pivot[0] - primary_center[0];
                let ly =  sk.pos[1] * u_scale * sc - pivot[1] - primary_center[1];
                let lz = -sk.pos[2] * u_scale * sc - pivot[2] - primary_center[2];
                xml.push_str(&format!("      <Item class=\"Attachment\" referent=\"RBX_ATT_{}\">\n", si));
                xml.push_str("        <Properties>\n");
                xml.push_str(&format!("          <string name=\"Name\">{}</string>\n", xml_esc(&safe_name(&sk.id))));
                xml.push_str(&format!(
                    "          <CoordinateFrame name=\"CFrame\"><X>{:.4}</X><Y>{:.4}</Y><Z>{:.4}</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>\n",
                    lx, ly, lz
                ));
                xml.push_str("        </Properties>\n");
                xml.push_str("      </Item>\n");
            }
        } else {
            // Weld every child MeshPart cleanly to PrimaryPart (RBX_PART_0)
            xml.push_str(&format!("      <Item class=\"WeldConstraint\" referent=\"RBX_WELD_{}\">\n", i));
            xml.push_str("        <Properties>\n");
            xml.push_str(&format!("          <string name=\"Name\">Weld_{}</string>\n", xml_esc(&pt.name)));
            xml.push_str("          <bool name=\"Enabled\">true</bool>\n");
            xml.push_str("          <Ref name=\"Part0\">RBX_PART_0</Ref>\n");
            xml.push_str(&format!("          <Ref name=\"Part1\">{}</Ref>\n", pref));
            xml.push_str("        </Properties>\n");
            xml.push_str("      </Item>\n");
        }

        xml.push_str("    </Item>\n");
    }

    xml.push_str("  </Item>\n</roblox>\n");
    xml
}
