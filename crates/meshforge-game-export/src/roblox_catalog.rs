// Unified Roblox Model Catalog ModuleScript generator (`out_catalog="Catalog.luau"`).
// Auto-merges sequential or batch `roblox_model_export` calls into a single `require()`-ready Luau table:
// `{ [ModelName] = { MeshId = "...", Height = N, SubMats = { [SubName] = { ... } } } }`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::MaterialPbrEntry;
use meshforge_engine::math::Vec3;
use meshforge_engine::scene::SceneEngine;

pub fn estimate_scene_height_studs(engine: &SceneEngine) -> f32 {
    let u_scale = engine.studs_scale();
    let (mut min_y, mut max_y) = (f32::MAX, f32::MIN);
    for o in &engine.state.objects {
        if !o.visible || o.is_ref || o.id.starts_with("UCX_") { continue; }
        let mesh = engine.get_object_mesh(o);
        let wm = engine.rest_world_matrix(&o.id);
        for &vp in &mesh.positions {
            let ry = wm.transform_point(Vec3::from_arr(vp)).y * u_scale;
            min_y = min_y.min(ry);
            max_y = max_y.max(ry);
        }
    }
    if min_y.is_finite() && max_y > min_y + 1e-4 { (max_y - min_y).max(0.05) } else { 0.0 }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CatalogSubMat {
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
    pub roblox_material: String,
    pub base_material: String,
    pub organic_pattern: bool,
    pub material_variant: bool,
    pub studs_per_tile: f32,
}

impl From<&MaterialPbrEntry> for CatalogSubMat {
    fn from(e: &MaterialPbrEntry) -> Self {
        Self {
            submesh_name: e.submesh_name.clone(),
            material: e.material.clone(),
            color_map: e.color_map.clone(),
            normal_map: e.normal_map.clone(),
            roughness_map: e.roughness_map.clone(),
            metalness_map: e.metalness_map.clone(),
            emissive_mask: e.emissive_mask.clone(),
            emissive_strength: e.emissive_strength,
            emissive_color: e.emissive_color,
            alpha_mode: e.alpha_mode.clone(),
            double_sided: e.double_sided,
            roblox_material: e.roblox_material.clone(),
            base_material: e.base_material.clone(),
            organic_pattern: e.organic_pattern,
            material_variant: e.material_variant,
            studs_per_tile: e.studs_per_tile,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelCatalogEntry {
    pub name: String,
    pub mesh_id: String,
    pub height: f32,
    pub sub_mats: Vec<CatalogSubMat>,
}

fn esc_luau(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ")
}

const META_PREFIX: &str = "-- MF_CATALOG_META:";

pub fn merge_and_write_model_catalog_luau(path: &Path, entry: &ModelCatalogEntry) -> Result<usize, String> {
    let mut map: BTreeMap<String, ModelCatalogEntry> = BTreeMap::new();
    if let Ok(existing) = fs::read_to_string(path) {
        for line in existing.lines() {
            if let Some(json_str) = line.strip_prefix(META_PREFIX) {
                if let Ok(prev) = serde_json::from_str::<BTreeMap<String, ModelCatalogEntry>>(json_str.trim()) {
                    map.extend(prev);
                }
            }
        }
    }
    map.insert(entry.name.clone(), entry.clone());

    let mut out = String::with_capacity(1024 + map.len() * 512);
    out.push_str("--!strict\n");
    out.push_str("-- MeshForge Unified Roblox Model Catalog (auto-merged; ready for require() in Studio/Polaris)\n");
    out.push_str("local Catalog = {\n");
    for (mname, m) in &map {
        out.push_str(&format!("\t[\"{}\"] = {{\n", esc_luau(mname)));
        out.push_str(&format!("\t\tMeshId = \"{}\",\n", esc_luau(&m.mesh_id)));
        out.push_str(&format!("\t\tHeight = {:.3},\n", m.height));
        out.push_str("\t\tSubMats = {\n");
        for sm in &m.sub_mats {
            let am = if sm.alpha_mode.eq_ignore_ascii_case("Transparency") {
                "Enum.AlphaMode.Transparency"
            } else {
                "Enum.AlphaMode.Overlay"
            };
            let bm = if sm.base_material.is_empty() { "SmoothPlastic" } else { sm.base_material.as_str() };
            out.push_str(&format!(
                "\t\t\t[\"{}\"] = {{ Material = \"{}\", ColorMap = \"{}\", NormalMap = \"{}\", RoughnessMap = \"{}\", MetalnessMap = \"{}\", EmissiveMask = \"{}\", EmissiveStrength = {:.3}, EmissiveColor = Color3.fromRGB({}, {}, {}), AlphaMode = {}, DoubleSided = {}, RobloxMaterial = \"{}\", BaseMaterial = \"{}\", OrganicPattern = {}, MaterialVariant = {}, StudsPerTile = {:.2} }},\n",
                esc_luau(&sm.submesh_name),
                esc_luau(&sm.material),
                esc_luau(&sm.color_map),
                esc_luau(&sm.normal_map),
                esc_luau(&sm.roughness_map),
                esc_luau(&sm.metalness_map),
                esc_luau(&sm.emissive_mask),
                sm.emissive_strength,
                sm.emissive_color[0], sm.emissive_color[1], sm.emissive_color[2],
                am,
                if sm.double_sided { "true" } else { "false" },
                esc_luau(&sm.roblox_material),
                esc_luau(bm),
                if sm.organic_pattern { "true" } else { "false" },
                if sm.material_variant { "true" } else { "false" },
                sm.studs_per_tile.max(1.0),
            ));
        }
        out.push_str("\t\t},\n");
        out.push_str("\t},\n");
    }
    out.push_str("}\n\nreturn Catalog\n");
    if let Ok(meta) = serde_json::to_string(&map) {
        out.push_str(META_PREFIX);
        out.push_str(&meta);
        out.push('\n');
    }

    if let Some(par) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        let _ = fs::create_dir_all(par);
    }
    fs::write(path, out).map_err(|e| format!("Failed writing catalog {}: {}", path.display(), e))?;
    Ok(map.len())
}
