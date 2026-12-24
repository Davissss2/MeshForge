//! Multi-part `split_by_material` Roblox FBX + External Seamless PBR Folder Exporter.
//! Exports one centered Binary FBX 7.4 per material (`<Name>__<Material>.fbx`, e.g. `__Bark.fbx` + `__Leaves.fbx`,
//! `__Walls.fbx` + `__Roof.fbx`), computes exact `roblox_size` & `roblox_center` in studs for `manifest.json`,
//! resolves external seamless PBR texture folders per material, and parallelizes Open Cloud uploads (`concurrency=4`).

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::export::{export_fbx_binary, FbxExportOptions};
use crate::math::Vec3;
use crate::mcp_roblox::write_file_auto;
use crate::mesh::Mesh;
use crate::roblox_cloud::{upload_assets_parallel, BatchUploadItem, RobloxCloudConfig};
use crate::scene::{MaterialDef, SceneEngine, SceneObject};

#[derive(Clone, Debug, Default)]
pub(super) struct ExternalPbrPaths {
    pub color: Option<PathBuf>,
    pub normal: Option<PathBuf>,
    pub roughness: Option<PathBuf>,
    pub metalness: Option<PathBuf>,
}

impl ExternalPbrPaths {
    pub(super) fn is_any(&self) -> bool {
        self.color.is_some() || self.normal.is_some() || self.roughness.is_some() || self.metalness.is_some()
    }
}

fn is_image_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .map(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp"))
        .unwrap_or(false)
}

fn scan_pbr_dir(dir: &Path) -> ExternalPbrPaths {
    let mut out = ExternalPbrPaths::default();
    let Ok(entries) = fs::read_dir(dir) else { return out };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_image_ext(p))
        .collect();
    files.sort();
    for p in &files {
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        if out.normal.is_none() && (stem.contains("normal") || stem.ends_with("_nrm") || stem.ends_with("_n") || stem == "nrm") {
            out.normal = Some(p.clone());
        } else if out.roughness.is_none() && (stem.contains("rough") || stem.ends_with("_rgh") || stem.ends_with("_r") || stem == "rgh") {
            out.roughness = Some(p.clone());
        } else if out.metalness.is_none() && (stem.contains("metal") || stem.ends_with("_met") || stem.ends_with("_m") || stem == "met") {
            out.metalness = Some(p.clone());
        } else if out.color.is_none()
            && (stem.contains("color") || stem.contains("albedo") || stem.contains("diffuse") || stem.contains("basecolor")
                || stem.ends_with("_col") || stem.ends_with("_alb") || stem.ends_with("_c") || stem == "col" || stem == "albedo")
        {
            out.color = Some(p.clone());
        }
    }
    if out.color.is_none() && files.len() == 1 {
        out.color = Some(files[0].clone());
    }
    out
}

fn scan_pbr_prefix(prefix: &str) -> ExternalPbrPaths {
    let mut out = ExternalPbrPaths::default();
    let check = |suffixes: &[&str]| -> Option<PathBuf> {
        for s in suffixes {
            for ext in ["png", "jpg", "jpeg", "webp"] {
                let p = PathBuf::from(format!("{}_{}.{}", prefix, s, ext));
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        None
    };
    out.color = check(&["Color", "color", "Albedo", "albedo", "BaseColor", "Diffuse"]);
    out.normal = check(&["Normal", "normal", "NormalGL", "Nrm", "nrm"]);
    out.roughness = check(&["Roughness", "roughness", "Rough", "rough", "Rgh"]);
    out.metalness = check(&["Metalness", "metalness", "Metallic", "metallic", "Metal", "Met"]);
    if out.color.is_none() {
        let exact = PathBuf::from(prefix);
        if exact.is_file() && is_image_ext(&exact) {
            out.color = Some(exact);
        }
    }
    out
}

fn resolve_pbr_value(val: &Value) -> ExternalPbrPaths {
    if let Some(s) = val.as_str() {
        let p = Path::new(s.trim());
        if p.is_dir() {
            return scan_pbr_dir(p);
        }
        return scan_pbr_prefix(s.trim());
    }
    if let Some(obj) = val.as_object() {
        let pick = |keys: &[&str]| -> Option<PathBuf> {
            for k in keys {
                if let Some(s) = obj.get(*k).and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                    let p = PathBuf::from(s.trim());
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
            None
        };
        return ExternalPbrPaths {
            color: pick(&["color", "albedo", "color_map", "color_png"]),
            normal: pick(&["normal", "normal_map", "normal_png"]),
            roughness: pick(&["roughness", "rough", "roughness_map", "roughness_png"]),
            metalness: pick(&["metalness", "metallic", "metal", "metalness_map", "metalness_png"]),
        };
    }
    ExternalPbrPaths::default()
}

/// Resolve an external seamless PBR texture folder/prefix for `material_name` from either
/// `material_textures` (`{ mat: dir_or_prefix_or_obj }`) or `pbr_textures_dir` (`<dir>/<mat>/`).
pub(super) fn resolve_external_pbr_maps(
    mat_name: &str,
    material_textures: Option<&serde_json::Map<String, Value>>,
    pbr_textures_dir: Option<&str>,
) -> Option<ExternalPbrPaths> {
    if let Some(mt) = material_textures {
        if let Some(v) = mt.get(mat_name) {
            let p = resolve_pbr_value(v);
            if p.is_any() {
                return Some(p);
            }
        }
        let mlow = mat_name.to_ascii_lowercase();
        for (k, v) in mt {
            if k.to_ascii_lowercase() == mlow {
                let p = resolve_pbr_value(v);
                if p.is_any() {
                    return Some(p);
                }
            }
        }
    }
    if let Some(root_s) = pbr_textures_dir.filter(|s| !s.trim().is_empty()) {
        let root = Path::new(root_s);
        let direct = root.join(mat_name);
        if direct.is_dir() {
            let p = scan_pbr_dir(&direct);
            if p.is_any() {
                return Some(p);
            }
        }
        if let Ok(entries) = fs::read_dir(root) {
            let mlow = mat_name.to_ascii_lowercase();
            for ent in entries.flatten() {
                let ep = ent.path();
                if ep.is_dir() {
                    if let Some(dn) = ep.file_name().and_then(|s| s.to_str()) {
                        if dn.to_ascii_lowercase() == mlow {
                            let p = scan_pbr_dir(&ep);
                            if p.is_any() {
                                return Some(p);
                            }
                        }
                    }
                }
            }
        }
        let pref = root.join(mat_name).to_string_lossy().to_string();
        let p = scan_pbr_prefix(&pref);
        if p.is_any() {
            return Some(p);
        }
    }
    None
}

pub(super) fn compute_scene_surface_area_stud2(engine: &SceneEngine) -> f32 {
    let u_scale = engine.studs_scale();
    let mut area = 0.0f64;
    for (o, m, wm) in engine.build_all_meshes() {
        if !o.visible || o.is_ref || o.id.starts_with("UCX_") || m.indices.len() < 3 {
            continue;
        }
        for tri in m.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if i0 >= m.positions.len() || i1 >= m.positions.len() || i2 >= m.positions.len() {
                continue;
            }
            let p0 = wm.transform_point(Vec3::from_arr(m.positions[i0])) * u_scale;
            let p1 = wm.transform_point(Vec3::from_arr(m.positions[i1])) * u_scale;
            let p2 = wm.transform_point(Vec3::from_arr(m.positions[i2])) * u_scale;
            area += 0.5 * (p1 - p0).cross(p2 - p0).len() as f64;
        }
    }
    area as f32
}

#[inline]
fn r4(v: f32) -> f32 {
    (v * 10000.0).round() / 10000.0
}

pub(super) fn compute_mesh_roblox_bounds(mesh: &Mesh, u_scale: f32, roblox_axes: bool) -> ([f32; 3], [f32; 3], [f32; 3], [f32; 3]) {
    if mesh.positions.is_empty() {
        return ([0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3]);
    }
    let sign = if roblox_axes { -1.0f32 } else { 1.0f32 };
    let mut mn = [f32::MAX; 3];
    let mut mx = [f32::MIN; 3];
    for p in &mesh.positions {
        let rx = p[0] * u_scale * sign;
        let ry = p[1] * u_scale;
        let rz = p[2] * u_scale * sign;
        mn[0] = mn[0].min(rx); mn[1] = mn[1].min(ry); mn[2] = mn[2].min(rz);
        mx[0] = mx[0].max(rx); mx[1] = mx[1].max(ry); mx[2] = mx[2].max(rz);
    }
    let sz = [r4(mx[0] - mn[0]), r4(mx[1] - mn[1]), r4(mx[2] - mn[2])];
    let ctr = [r4((mn[0] + mx[0]) * 0.5), r4((mn[1] + mx[1]) * 0.5), r4((mn[2] + mx[2]) * 0.5)];
    ([r4(mn[0]), r4(mn[1]), r4(mn[2])], [r4(mx[0]), r4(mx[1]), r4(mx[2])], sz, ctr)
}

/// Verified FBX-to-Roblox axis vectors & grounded offset matching `export_fbx_binary` (`axis_sign = -1` when `roblox_axes = true`).
pub(super) fn compute_scene_roblox_axes_summary(
    engine: &SceneEngine,
    roblox_axes: bool,
) -> ([f32; 3], [f32; 3], [f32; 3], [f32; 3], [f32; 3], [f32; 3]) {
    let mut global = Mesh::new();
    for (o, m, wm) in engine.build_all_meshes() {
        if !o.visible || o.is_ref || o.id.starts_with("UCX_") || m.positions.is_empty() {
            continue;
        }
        let mut world_m = (*m).clone();
        world_m.transform(wm);
        global.merge(&world_m);
    }
    let (mn, mx, sz, ctr) = compute_mesh_roblox_bounds(&global, engine.studs_scale(), roblox_axes);
    let offset = [r4(ctr[0]), r4(ctr[1] - mn[1]), r4(ctr[2])];
    let look = if roblox_axes { [0.0, 0.0, -1.0] } else { [0.0, 0.0, 1.0] };
    (mn, mx, sz, ctr, offset, look)
}

/// Shift all non-ref root objects (and unparented sockets / explicit joint pivots) so global visible `minY = 0.0`
/// (and optionally horizontal center `(cx, cz) = (0, 0)` when `center_xz = true`).
/// Returns the applied shift `[dx, dy, dz]` in MeshForge scene units.
pub(super) fn bake_engine_pivot_bottom_center(engine: &mut SceneEngine, center_xz: bool) -> [f32; 3] {
    let mut mn = [f32::MAX; 3];
    let mut mx = [f32::MIN; 3];
    for (o, m, wm) in engine.build_all_meshes() {
        if !o.visible || o.is_ref || o.id.starts_with("UCX_") || m.positions.is_empty() {
            continue;
        }
        for &p in &m.positions {
            let wp = wm.transform_point(crate::math::Vec3::from_arr(p));
            mn[0] = mn[0].min(wp.x); mn[1] = mn[1].min(wp.y); mn[2] = mn[2].min(wp.z);
            mx[0] = mx[0].max(wp.x); mx[1] = mx[1].max(wp.y); mx[2] = mx[2].max(wp.z);
        }
    }
    if !mn[0].is_finite() {
        return [0.0; 3];
    }
    let dx = if center_xz { -(mn[0] + mx[0]) * 0.5 } else { 0.0 };
    let dy = -mn[1];
    let dz = if center_xz { -(mn[2] + mx[2]) * 0.5 } else { 0.0 };
    if dx.abs() < 1e-5 && dy.abs() < 1e-5 && dz.abs() < 1e-5 {
        return [0.0; 3];
    }
    for o in &mut engine.state.objects {
        if !o.is_ref && o.parent.is_none() {
            o.pos[0] += dx;
            o.pos[1] += dy;
            o.pos[2] += dz;
        }
    }
    for sk in &mut engine.state.sockets {
        if sk.parent.is_none() {
            sk.pos[0] += dx;
            sk.pos[1] += dy;
            sk.pos[2] += dz;
        }
    }
    for j in &mut engine.state.joints {
        if let Some(ref mut piv) = j.pivot {
            piv[0] += dx;
            piv[1] += dy;
            piv[2] += dz;
        }
    }
    [dx, dy, dz]
}

fn sanitize_part_token(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() { "Part".into() } else { trimmed.to_string() }
}

pub(super) fn split_part_suffix(model_name: &str, mat_name: &str, used: &mut HashSet<String>) -> String {
    let mlow = mat_name.to_ascii_lowercase();
    let base = if mlow == "bark" || mlow.ends_with("_bark") {
        "Bark".to_string()
    } else if mlow == "leaves" || mlow == "canopy" || mlow.ends_with("_canopy") || mlow.ends_with("_leaves") {
        "Leaves".to_string()
    } else {
        let pref = format!("{}_", model_name.to_ascii_lowercase());
        let stripped = if mlow.starts_with(&pref) && mat_name.len() > pref.len() {
            &mat_name[pref.len()..]
        } else {
            mat_name
        };
        sanitize_part_token(stripped)
    };
    let mut cand = base.clone();
    let mut n = 2usize;
    while !used.insert(cand.to_ascii_lowercase()) {
        cand = format!("{}_{}", base, n);
        n += 1;
    }
    cand
}

pub(super) fn mat_is_alpha_cutout(mat: &MaterialDef) -> bool {
    mat.opacity < 0.99
        || mat.blend == "alpha"
        || mat.alpha_cut[0] > 0.0
        || mat
            .texture
            .as_ref()
            .map(|t| t.kind.contains("leaf") || t.kind.contains("foliage_card") || t.kind.contains("blossom") || t.kind.contains("pine"))
            .unwrap_or(false)
}

fn read_bytes_for_upload(path: &Path) -> Option<(String, String, Vec<u8>)> {
    let bytes = fs::read(path).ok()?;
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("png").to_ascii_lowercase();
    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        _ => "image/png",
    };
    let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("tex.png").to_string();
    Some((fname, mime.to_string(), bytes))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn export_split_by_material(
    engine: &SceneEngine,
    name: &str,
    asset_dir: &Path,
    atlas_res: u32,
    bake_ao: bool,
    uv_world_scale: f32,
    roblox_axes: bool,
    material_variant: bool,
    studs_per_tile: f32,
    emissive_mode: &str,
    upload_mesh: bool,
    upload_tex: bool,
    concurrency: usize,
    cfg_opt: Option<&RobloxCloudConfig>,
    material_textures: Option<&serde_json::Map<String, Value>>,
    pbr_textures_dir: Option<&str>,
    pbr: &mut crate::game_export::PbrAssetIds,
    m_assets: &mut HashMap<String, String>,
    upload_warnings: &mut Vec<String>,
) -> Result<String, String> {
    let u_scale = engine.studs_scale();
    let mut seen_mats: Vec<String> = Vec::new();
    let mut by_mat_world: HashMap<String, Mesh> = HashMap::new();
    let mut by_mat_count: HashMap<String, usize> = HashMap::new();
    let mut global_world = Mesh::new();

    for (o, m, wm) in engine.build_all_meshes() {
        if !o.visible || o.is_ref || o.id.starts_with("UCX_") || m.positions.is_empty() {
            continue;
        }
        if !seen_mats.iter().any(|x| x == &o.material) {
            seen_mats.push(o.material.clone());
        }
        *by_mat_count.entry(o.material.clone()).or_insert(0) += 1;
        let mut world_m = (*m).clone();
        world_m.transform(wm);
        let mat_alpha = engine.state.materials.get(&o.material).map(mat_is_alpha_cutout).unwrap_or(false);
        if !mat_alpha {
            crate::mesh::ensure_outward_winding(&mut world_m);
        }
        global_world.merge(&world_m);
        by_mat_world.entry(o.material.clone()).or_default().merge(&world_m);
    }

    let (model_min, model_max, model_size, model_center) = compute_mesh_roblox_bounds(&global_world, u_scale, roblox_axes);
    let model_offset = [r4(model_center[0]), r4(model_center[1] - model_min[1]), r4(model_center[2])];
    let look_vec = if roblox_axes { [0.0f32, 0.0, -1.0] } else { [0.0f32, 0.0, 1.0] };
    let right_vec = if roblox_axes { [1.0f32, 0.0, 0.0] } else { [-1.0f32, 0.0, 0.0] };
    let surface_area_stud2 = r4(compute_scene_surface_area_stud2(engine));
    let mut used_suffixes: HashSet<String> = HashSet::new();
    let mut batch_jobs: Vec<BatchUploadItem> = Vec::new();
    struct PartRecord {
        part_name: String,
        suffix: String,
        material: String,
        fbx_path: String,
        tris: usize,
        alpha_mode: String,
        external_pbr: bool,
        c_path: String,
        n_path: String,
        r_path: String,
        m_path: String,
        e_path: String,
        has_emissive: bool,
    }
    let mut records: Vec<PartRecord> = Vec::new();

    for mid in &seen_mats {
        let Some(world_mesh) = by_mat_world.get(mid) else { continue };
        let suffix = split_part_suffix(name, mid, &mut used_suffixes);
        let part_name = format!("{}__{}", name, suffix);
        let default_mat = MaterialDef::default_mat(mid);
        let mat = engine.state.materials.get(mid).unwrap_or(&default_mat);
        let mat_is_alpha = mat_is_alpha_cutout(mat);

        let (_, _, rbx_size, rbx_center) = compute_mesh_roblox_bounds(world_mesh, u_scale, roblox_axes);

        // Compute MeshForge world center and center this subpart's mesh at (0,0,0) so CreateMeshPartAsync
        // preserves exact 1:1 stud size & zero pivot offset when placed at CFrame.new(roblox_center).
        let mut mf_min = [f32::MAX; 3];
        let mut mf_max = [f32::MIN; 3];
        for p in &world_mesh.positions {
            for k in 0..3 {
                mf_min[k] = mf_min[k].min(p[k]);
                mf_max[k] = mf_max[k].max(p[k]);
            }
        }
        let mf_ctr = [
            (mf_min[0] + mf_max[0]) * 0.5,
            (mf_min[1] + mf_max[1]) * 0.5,
            (mf_min[2] + mf_max[2]) * 0.5,
        ];
        let mut centered = world_mesh.clone();
        // If material/export requests world-space UV projection, project BEFORE centering to keep world-locked tile phase
        let needs_geo = mat.texture.as_ref().map(crate::textures::texture_needs_mesh_geo).unwrap_or(false);
        let eff_world_uv = if mat.uv_world_scale > 1e-4 {
            mat.uv_world_scale
        } else if !mat_is_alpha && !needs_geo && uv_world_scale > 1e-4 {
            uv_world_scale
        } else {
            0.0
        };
        if eff_world_uv > 1e-4 {
            centered.project_uv_world(1.0 / eff_world_uv, None, 1.0);
        }
        for p in &mut centered.positions {
            p[0] -= mf_ctr[0];
            p[1] -= mf_ctr[1];
            p[2] -= mf_ctr[2];
        }

        let mut tmp = SceneEngine::empty();
        tmp.state.units = engine.state.units.clone();
        let ckey = tmp.register_custom_mesh(centered);
        let mut mat_copy = mat.clone();
        mat_copy.uv_world_scale = 0.0;
        mat_copy.triplanar = false;
        tmp.state.materials.insert(mid.clone(), mat_copy);
        tmp.state.objects.push(SceneObject {
            id: part_name.clone(),
            kind: "custom".into(),
            params: vec![ckey],
            pos: [0.0; 3],
            rot: [0.0; 3],
            scale: [1.0; 3],
            material: mid.clone(),
            parent: None,
            mods: Vec::new(),
            visible: true,
            anim: None,
            rig_attach: None,
            collider: None,
            morphs: Vec::new(),
            is_ref: false,
            face_mats: Vec::new(),
            inverted_hull: false,
        });

        let part_fbx_bytes = export_fbx_binary(&tmp, &FbxExportOptions {
            merge_meshes: true,
            merge_by_material: false,
            roblox_axes,
            model_name: part_name.clone(),
            include_rigs: false,
            uv_world_scale: 0.0,
        });
        let fbx_path = asset_dir.join(format!("{}.fbx", part_name)).to_string_lossy().to_string();
        write_file_auto(&fbx_path, &part_fbx_bytes).map_err(|e| format!("Write split FBX {}: {}", fbx_path, e))?;

        let ext_pbr = resolve_external_pbr_maps(mid, material_textures, pbr_textures_dir)
            .or_else(|| resolve_external_pbr_maps(&suffix, material_textures, pbr_textures_dir));

        let idx_e = pbr.material_pbr.len();
        let (external_pbr, c_path, n_path, r_path, m_path) = if let Some(ext) = ext_pbr {
            let cp = ext.color.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let np = ext.normal.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let rp = ext.roughness.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let mp = ext.metalness.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            if upload_tex && cfg_opt.is_some() {
                for (code, label, opt_p) in [
                    ("C", "Color", ext.color.as_deref()),
                    ("N", "Normal", ext.normal.as_deref()),
                    ("R", "Roughness", ext.roughness.as_deref()),
                    ("M", "Metalness", ext.metalness.as_deref()),
                ] {
                    if let Some(pp) = opt_p {
                        if let Some((fname, mime, bytes)) = read_bytes_for_upload(pp) {
                            batch_jobs.push(BatchUploadItem {
                                key: format!("{}:{}:{}", idx_e, code, part_name),
                                display_name: format!("{}_{}", part_name, label),
                                asset_type: "Image".into(),
                                filename: fname,
                                mime,
                                bytes,
                            });
                        }
                    }
                }
            }
            (true, cp, np, rp, mp)
        } else {
            let tex_has_metal = mat.texture.as_ref().map(|t| {
                matches!(t.kind.as_str(), "rust" | "circuit" | "hex_armor" | "scifi_panel" | "forged_steel" | "damascus_steel" | "damascus" | "hamon")
                    || (t.kind == "graph" && (t.data.contains("metal") || t.data.contains("met=") || t.data.contains(",m=")))
                    || (t.kind == "img" && (t.data.contains("m=") || t.data.contains("metal=")))
            }).unwrap_or(false);
            let is_metallic = mat.metallic > 0.02 || tex_has_metal;
            let obj_cnt = by_mat_count.get(mid).copied().unwrap_or(1);
            let is_world_tiled = material_variant
                || mat.uv_world_scale > 1e-4
                || uv_world_scale > 1e-4
                || (mat.uv_scale[0] - 1.0).abs() > 0.02
                || (mat.uv_scale[1] - 1.0).abs() > 0.02
                || (obj_cnt > 1 && !needs_geo);
            let bake_mesh_opt = if is_world_tiled && !needs_geo { None } else { Some(world_mesh) };
            let (c_png, n_png, r_png, m_png) = crate::mesh::generate_pbr_1024_maps_for_mesh(
                mat, atlas_res, bake_mesh_opt, None, None, bake_ao && !is_world_tiled,
            );
            let cp = asset_dir.join(format!("{}_Color.png", part_name)).to_string_lossy().to_string();
            let np = asset_dir.join(format!("{}_Normal.png", part_name)).to_string_lossy().to_string();
            let rp = asset_dir.join(format!("{}_Roughness.png", part_name)).to_string_lossy().to_string();
            let mp = if is_metallic {
                let p = asset_dir.join(format!("{}_Metalness.png", part_name)).to_string_lossy().to_string();
                let _ = write_file_auto(&p, &m_png);
                p
            } else {
                String::new()
            };
            let _ = write_file_auto(&cp, &c_png);
            let _ = write_file_auto(&np, &n_png);
            let _ = write_file_auto(&rp, &r_png);
            if upload_tex && cfg_opt.is_some() {
                batch_jobs.push(BatchUploadItem {
                    key: format!("{}:C:{}", idx_e, part_name), display_name: format!("{}_Color", part_name),
                    asset_type: "Image".into(), filename: "color.png".into(), mime: "image/png".into(), bytes: c_png,
                });
                batch_jobs.push(BatchUploadItem {
                    key: format!("{}:N:{}", idx_e, part_name), display_name: format!("{}_Normal", part_name),
                    asset_type: "Image".into(), filename: "normal.png".into(), mime: "image/png".into(), bytes: n_png,
                });
                batch_jobs.push(BatchUploadItem {
                    key: format!("{}:R:{}", idx_e, part_name), display_name: format!("{}_Rough", part_name),
                    asset_type: "Image".into(), filename: "rough.png".into(), mime: "image/png".into(), bytes: r_png,
                });
                if is_metallic {
                    batch_jobs.push(BatchUploadItem {
                        key: format!("{}:M:{}", idx_e, part_name), display_name: format!("{}_Metal", part_name),
                        asset_type: "Image".into(), filename: "metal.png".into(), mime: "image/png".into(), bytes: m_png,
                    });
                }
            }
            (false, cp, np, rp, mp)
        };

        let has_emissive = mat.emissive_intensity > 0.01 && mat.emissive != "#000000";
        let e_rgb = crate::textures::hex_to_rgb_f32(if has_emissive { &mat.emissive } else { &mat.color });
        let em_col_u8 = [
            (e_rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (e_rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (e_rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        ];
        let mut e_path = String::new();
        if has_emissive {
            let e_png = crate::mesh::generate_pbr_emissive_mask_png(mat, atlas_res);
            e_path = asset_dir.join(format!("{}_Emissive.png", part_name)).to_string_lossy().to_string();
            let _ = write_file_auto(&e_path, &e_png);
            if upload_tex && cfg_opt.is_some() {
                batch_jobs.push(BatchUploadItem {
                    key: format!("{}:E:{}", idx_e, part_name), display_name: format!("{}_Emissive", part_name),
                    asset_type: "Image".into(), filename: "emissive.png".into(), mime: "image/png".into(), bytes: e_png,
                });
            }
        }
        if upload_mesh && cfg_opt.is_some() {
            batch_jobs.push(BatchUploadItem {
                key: format!("{}:FBX:{}", idx_e, part_name),
                display_name: part_name.clone(),
                asset_type: "Model".into(),
                filename: format!("{}.fbx", part_name),
                mime: "model/fbx".into(),
                bytes: part_fbx_bytes,
            });
        }

        let amode = if mat_is_alpha { "Transparency".to_string() } else { "Overlay".to_string() };
        let base_mat_name = crate::game_export::infer_roblox_base_material(mat).to_string();
        let rbx_mat = if has_emissive && emissive_mode == "neon" { "Neon".to_string() } else { String::new() };
        let organic_pat = crate::game_export::is_organic_material_pattern(mat);
        let eff_spt = crate::game_export::compute_studs_per_tile(mat, u_scale, studs_per_tile);
        pbr.material_pbr.push(crate::game_export::MaterialPbrEntry {
            submesh_name: part_name.clone(),
            material: mid.clone(),
            alpha_mode: amode.clone(),
            double_sided: mat_is_alpha,
            emissive_strength: if has_emissive { mat.emissive_intensity } else { 0.0 },
            emissive_color: em_col_u8,
            roblox_material: rbx_mat,
            base_material: base_mat_name,
            material_variant: material_variant && !mat_is_alpha && !has_emissive,
            organic_pattern: organic_pat,
            studs_per_tile: eff_spt,
            roblox_size: rbx_size,
            roblox_center: rbx_center,
            ..Default::default()
        });
        records.push(PartRecord {
            part_name,
            suffix,
            material: mid.clone(),
            fbx_path,
            tris: world_mesh.indices.len() / 3,
            alpha_mode: amode,
            external_pbr,
            c_path,
            n_path,
            r_path,
            m_path,
            e_path,
            has_emissive,
        });
    }

    if let Some(cfg) = cfg_opt {
        if !batch_jobs.is_empty() {
            for (k, res) in upload_assets_parallel(cfg, &batch_jobs, concurrency.clamp(1, 6)) {
                match res {
                    Ok(mut r) => {
                        if let Some(ref iid) = r.image_id {
                            if !iid.is_empty() && r.asset_id != *iid {
                                r.asset_id = iid.clone();
                                r.rbx_url = format!("rbxassetid://{}", iid);
                            }
                        }
                        if let Some(w) = r.warning.clone() {
                            upload_warnings.push(w);
                        }
                        let parts: Vec<&str> = k.splitn(3, ':').collect();
                        if parts.len() == 3 {
                            if let Ok(idx_e) = parts[0].parse::<usize>() {
                                if let Some(ent) = pbr.material_pbr.get_mut(idx_e) {
                                    match parts[1] {
                                        "FBX" => { ent.mesh_id = r.rbx_url.clone(); m_assets.insert(format!("{}_Mesh", parts[2]), r.rbx_url); }
                                        "C" => { ent.color_map = r.rbx_url.clone(); m_assets.insert(format!("{}_Color", parts[2]), r.rbx_url); }
                                        "N" => { ent.normal_map = r.rbx_url.clone(); m_assets.insert(format!("{}_Normal", parts[2]), r.rbx_url); }
                                        "R" => { ent.roughness_map = r.rbx_url.clone(); m_assets.insert(format!("{}_Roughness", parts[2]), r.rbx_url); }
                                        "M" => { ent.metalness_map = r.rbx_url.clone(); m_assets.insert(format!("{}_Metalness", parts[2]), r.rbx_url); }
                                        "E" => { ent.emissive_mask = r.rbx_url.clone(); m_assets.insert(format!("{}_Emissive", parts[2]), r.rbx_url); }
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => upload_warnings.push(format!("Split upload '{}' failed: {}", k, e)),
                }
            }
        }
    }

    let mut parts_json: Vec<Value> = Vec::with_capacity(records.len());
    for (idx_e, rec) in records.into_iter().enumerate() {
        let ent = &pbr.material_pbr[idx_e];
        let mat_em_hex = engine.state.materials.get(&rec.material).map(|m| m.emissive.clone()).unwrap_or_default();
        parts_json.push(json!({
            "name": rec.part_name,
            "suffix": rec.suffix,
            "material": rec.material,
            "fbx": rec.fbx_path,
            "mesh_id": ent.mesh_id,
            "roblox_size": ent.roblox_size,
            "roblox_center": ent.roblox_center,
            "roblox_offset": [
                r4(ent.roblox_center[0] - model_center[0]),
                r4(ent.roblox_center[1] - model_min[1]),
                r4(ent.roblox_center[2] - model_center[2])
            ],
            "roblox_look_vector": look_vec,
            "triangles": rec.tris,
            "alpha_mode": rec.alpha_mode,
            "double_sided": ent.double_sided,
            "external_pbr": rec.external_pbr,
            "roblox_material": if !ent.roblox_material.is_empty() { ent.roblox_material.clone() } else if rec.has_emissive { "Neon".to_string() } else { "SmoothPlastic".to_string() },
            "color_png": rec.c_path,
            "normal_png": rec.n_path,
            "roughness_png": rec.r_path,
            "metalness_png": rec.m_path,
            "emissive_png": rec.e_path,
            "color_map": ent.color_map,
            "normal_map": ent.normal_map,
            "roughness_map": ent.roughness_map,
            "metalness_map": ent.metalness_map,
            "emissive_mask": ent.emissive_mask,
            "emissive_strength": ent.emissive_strength,
            "emissive_color": if rec.has_emissive { mat_em_hex } else { String::new() }
        }));
    }

    let manifest = json!({
        "mode": "split_by_material",
        "model": name,
        "units": engine.state.units,
        "axes_verified": true,
        "roblox_axes": roblox_axes,
        "meshforge_front": [0.0, 0.0, 1.0],
        "fbx_rotation_y_deg": if roblox_axes { 180.0 } else { 0.0 },
        "studs_per_unit": u_scale,
        "roblox_look_vector": look_vec,
        "roblox_up_vector": [0.0, 1.0, 0.0],
        "roblox_right_vector": right_vec,
        "roblox_offset": model_offset,
        "roblox_pivot_bottom_center": [model_center[0], model_min[1], model_center[2]],
        "roblox_min": model_min,
        "roblox_max": model_max,
        "model_size": model_size,
        "model_center": model_center,
        "surface_area_stud2": surface_area_stud2,
        "parts": parts_json,
        "submeshes": parts_json
    });
    let manifest_str = serde_json::to_string_pretty(&manifest).unwrap_or_default();
    let manifest_path = asset_dir.join("manifest.json").to_string_lossy().to_string();
    let legacy_manifest_path = asset_dir.join(format!("{}_materials.json", name)).to_string_lossy().to_string();
    let _ = write_file_auto(&manifest_path, &manifest_str);
    let _ = write_file_auto(&legacy_manifest_path, &manifest_str);

    Ok(format!(" + split_by_material ({} FBX parts) + {}", parts_json.len(), manifest_path))
}
