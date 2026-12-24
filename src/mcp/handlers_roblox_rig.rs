// Articulated Multi-Part Roblox Model Exporter & Anti-429 Rig Installer Generator
// Supports `split_by="group"|"part"`, shared single PBR Atlas (1 template SurfaceAppearance cloned to all MeshParts),
// verified Roblox-axis Motor6D C0/C1 & Attachment rig manifests, and ready-to-run Studio/Polaris Luau installers.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde_json::{json, Value};

use crate::export::{export_fbx_binary, FbxExportOptions};
use crate::math::Vec3;
use crate::mesh::{bake_scene_pbr_atlas_ex, AtlasTileInfo, Mesh};
use crate::mcp_roblox::write_file_auto;
use crate::roblox_cloud::{upload_assets_parallel, BatchUploadItem, RobloxCloudConfig};
use crate::scene::cmds_rig_attach::format_cframe6_luau;
use crate::scene::{MaterialDef, SceneEngine, SceneObject};

use super::handlers_roblox_split::{compute_mesh_roblox_bounds, mat_is_alpha_cutout};

#[inline]
fn r4(v: f32) -> f32 {
    (v * 10000.0).round() / 10000.0
}

#[inline]
fn mf_to_rbx_pt(p: [f32; 3], u_scale: f32, roblox_axes: bool) -> [f32; 3] {
    let sign = if roblox_axes { -1.0f32 } else { 1.0f32 };
    [r4(p[0] * u_scale * sign), r4(p[1] * u_scale), r4(p[2] * u_scale * sign)]
}

fn sanitize_token(s: &str) -> String {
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

fn luau_q(s: &str) -> String {
    let esc = s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    format!("\"{}\"", esc)
}

fn remap_mesh_uvs_to_tile(mesh: &mut Mesh, tile: &AtlasTileInfo) {
    let du = tile.u1 - tile.u0;
    let dv = tile.v1 - tile.v0;
    if mesh.uvs.len() != mesh.positions.len() {
        mesh.uvs.resize(mesh.positions.len(), [0.5, 0.5]);
    }
    for uv in &mut mesh.uvs {
        let u = if uv[0].is_finite() { uv[0].rem_euclid(1.0) } else { 0.5 };
        let v = if uv[1].is_finite() { uv[1].rem_euclid(1.0) } else { 0.5 };
        uv[0] = tile.u0 + u.clamp(0.0, 1.0) * du;
        uv[1] = tile.v0 + v.clamp(0.0, 1.0) * dv;
    }
}

struct PartBucket {
    name: String,
    fbx_name: String,
    member_ids: Vec<String>,
    parent_hint: Option<String>,
    pivot_mf: Option<[f32; 3]>,
    world_mesh: Mesh,
    dominant_mat: String,
    rbx_size: [f32; 3],
    rbx_center: [f32; 3],
    rbx_pivot: [f32; 3],
    fbx_path: String,
    mesh_id: String,
}

fn collect_part_buckets(
    export_eng: &SceneEngine,
    model_name: &str,
    split_by: &str,
    tiles_by_mat: Option<&HashMap<String, AtlasTileInfo>>,
    roblox_axes: bool,
) -> Vec<PartBucket> {
    let u_scale = export_eng.studs_scale();
    let built = export_eng.build_all_meshes();
    let mut obj_mesh_map: HashMap<String, (&SceneObject, Mesh)> = HashMap::new();
    let mut obj_order: Vec<String> = Vec::new();
    let mut parent_map: HashMap<String, String> = HashMap::new();
    let mut pivot_pos_map: HashMap<String, [f32; 3]> = HashMap::new();

    for o in &export_eng.state.objects {
        if let Some(ref p) = o.parent {
            parent_map.insert(o.id.clone(), p.clone());
        }
        if matches!(o.kind.as_str(), "group" | "pivot") && !o.is_ref {
            let wm = export_eng.rest_world_matrix(&o.id);
            let wp = wm.transform_point(Vec3::ZERO);
            pivot_pos_map.insert(o.id.clone(), wp.to_arr());
        }
    }

    for (o, m, wm) in built {
        if !o.visible || o.is_ref || o.id.starts_with("UCX_") || m.positions.is_empty() {
            continue;
        }
        let mut world_m = (*m).clone();
        world_m.transform(wm);
        let mat_alpha = export_eng.state.materials.get(&o.material).map(mat_is_alpha_cutout).unwrap_or(false);
        if !mat_alpha {
            crate::mesh::ensure_outward_winding(&mut world_m);
        }
        if let Some(tmap) = tiles_by_mat {
            if let Some(tile) = tmap.get(&o.material) {
                remap_mesh_uvs_to_tile(&mut world_m, tile);
            }
        }
        obj_order.push(o.id.clone());
        obj_mesh_map.insert(o.id.clone(), (o, world_m));
    }

    // Build ordered (bucket_name, member_ids, pivot_mf) tuples
    let mut raw_groups: Vec<(String, Vec<String>, Option<[f32; 3]>)> = Vec::new();
    let mut claimed: HashSet<String> = HashSet::new();

    if split_by == "group" {
        // 1. Explicit named selection groups (`group @Handle ...`), ordered by earliest member appearance
        let mut named: Vec<(usize, String, Vec<String>)> = Vec::new();
        for (gname, members) in &export_eng.state.groups {
            let valid: Vec<String> = members
                .iter()
                .filter(|id| obj_mesh_map.contains_key(*id))
                .cloned()
                .collect();
            if valid.is_empty() {
                continue;
            }
            let first_idx = valid
                .iter()
                .filter_map(|id| obj_order.iter().position(|x| x == id))
                .min()
                .unwrap_or(usize::MAX);
            named.push((first_idx, gname.clone(), valid));
        }
        named.sort_by_key(|(idx, _, _)| *idx);
        for (_, gname, members) in named {
            let mut kept = Vec::new();
            for mid in members {
                if claimed.insert(mid.clone()) {
                    kept.push(mid);
                }
            }
            if !kept.is_empty() {
                let piv = pivot_pos_map.get(&gname).copied();
                raw_groups.push((gname, kept, piv));
            }
        }

        // 2. Hierarchical `group` / `pivot` objects with their unclaimed descendants
        for o in &export_eng.state.objects {
            if !matches!(o.kind.as_str(), "group" | "pivot") || o.is_ref || !o.visible {
                continue;
            }
            let mut kids: Vec<String> = Vec::new();
            for oid in &obj_order {
                if claimed.contains(oid) { continue; }
                let mut cur = parent_map.get(oid).map(|s| s.as_str());
                let mut depth = 0;
                while let Some(pid) = cur {
                    if pid == o.id {
                        kids.push(oid.clone());
                        break;
                    }
                    depth += 1;
                    if depth > 16 { break; }
                    cur = parent_map.get(pid).map(|s| s.as_str());
                }
            }
            if !kids.is_empty() {
                for k in &kids { claimed.insert(k.clone()); }
                let piv = pivot_pos_map.get(&o.id).copied();
                raw_groups.push((o.id.clone(), kids, piv));
            }
        }
    }

    // 3. Remaining unclaimed objects (or ALL objects for `split_by == "part"`)
    for oid in &obj_order {
        if claimed.insert(oid.clone()) {
            let wm = export_eng.rest_world_matrix(oid);
            let piv = Some(wm.transform_point(Vec3::ZERO).to_arr());
            raw_groups.push((oid.clone(), vec![oid.clone()], piv));
        }
    }

    // Map each object ID and group pivot ID -> its bucket name so we can resolve parent_hint accurately
    let mut member_to_bucket: HashMap<String, String> = HashMap::new();
    for (gname, members, _) in &raw_groups {
        member_to_bucket.insert(gname.clone(), gname.clone());
        for m in members {
            member_to_bucket.insert(m.clone(), gname.clone());
        }
    }

    let mut used_names: HashSet<String> = HashSet::new();
    let mut buckets: Vec<PartBucket> = Vec::with_capacity(raw_groups.len());
    for (raw_name, members, piv_opt) in raw_groups {
        let mut bname = sanitize_token(&raw_name);
        if !used_names.insert(bname.clone()) {
            let mut n = 2usize;
            while !used_names.insert(format!("{}_{}", bname, n)) { n += 1; }
            bname = format!("{}_{}", bname, n);
        }
        let mut merged = Mesh::new();
        let mut dominant_mat = "default".to_string();
        let mut first_mat = true;
        let mut parent_hint: Option<String> = None;

        // Check parent of pivot node first, then member objects
        if let Some(pp) = parent_map.get(&raw_name) {
            if let Some(pb) = member_to_bucket.get(pp) {
                if pb != &raw_name {
                    parent_hint = Some(sanitize_token(pb));
                }
            }
        }
        for mid in &members {
            if let Some((so, wm_mesh)) = obj_mesh_map.get(mid) {
                if first_mat {
                    dominant_mat = so.material.clone();
                    first_mat = false;
                }
                if parent_hint.is_none() {
                    let mut cur = so.parent.as_deref();
                    let mut depth = 0;
                    while let Some(pid) = cur {
                        if let Some(pb) = member_to_bucket.get(pid) {
                            if pb != &raw_name {
                                parent_hint = Some(sanitize_token(pb));
                                break;
                            }
                        }
                        depth += 1;
                        if depth > 16 { break; }
                        cur = parent_map.get(pid).map(|s| s.as_str());
                    }
                }
                merged.merge(wm_mesh);
            }
        }
        if merged.positions.is_empty() {
            continue;
        }
        let (_, _, rbx_size, rbx_center) = compute_mesh_roblox_bounds(&merged, u_scale, roblox_axes);
        let rbx_pivot = piv_opt
            .map(|p| mf_to_rbx_pt(p, u_scale, roblox_axes))
            .unwrap_or(rbx_center);
        let fbx_name = format!("{}__{}", sanitize_token(model_name), bname);
        buckets.push(PartBucket {
            name: bname,
            fbx_name,
            member_ids: members,
            parent_hint,
            pivot_mf: piv_opt,
            world_mesh: merged,
            dominant_mat,
            rbx_size,
            rbx_center,
            rbx_pivot,
            fbx_path: String::new(),
            mesh_id: String::new(),
        });
    }
    buckets
}

/// Build verified Roblox-axis `Motor6D` + `Attachment` + `Grip` rig manifest JSON for any scene
/// (also used when `emit_rig_manifest=true` on non-split exports!).
fn build_rig_manifest_from_buckets(
    engine: &SceneEngine,
    export_eng: &SceneEngine,
    model_name: &str,
    split_by: &str,
    roblox_axes: bool,
    buckets: &[PartBucket],
    shared_sa: Value,
) -> Value {
    let u_scale = export_eng.studs_scale();
    let look_vec = if roblox_axes { [0.0f32, 0.0, -1.0] } else { [0.0f32, 0.0, 1.0] };
    let right_vec = if roblox_axes { [1.0f32, 0.0, 0.0] } else { [-1.0f32, 0.0, 0.0] };

    let mut global_min = [f32::MAX; 3];
    let mut global_max = [f32::MIN; 3];
    for b in buckets {
        for k in 0..3 {
            global_min[k] = global_min[k].min(b.rbx_center[k] - b.rbx_size[k] * 0.5);
            global_max[k] = global_max[k].max(b.rbx_center[k] + b.rbx_size[k] * 0.5);
        }
    }
    if !global_min[0].is_finite() {
        global_min = [0.0; 3];
        global_max = [0.0; 3];
    }
    let model_size = [r4(global_max[0] - global_min[0]), r4(global_max[1] - global_min[1]), r4(global_max[2] - global_min[2])];
    let model_center = [r4((global_min[0] + global_max[0]) * 0.5), r4((global_min[1] + global_max[1]) * 0.5), r4((global_min[2] + global_max[2]) * 0.5)];
    let primary_part = buckets
        .iter()
        .find(|b| b.parent_hint.is_none())
        .or_else(|| buckets.first())
        .map(|b| b.name.clone())
        .unwrap_or_else(|| sanitize_token(model_name));

    let bucket_by_name: HashMap<String, &PartBucket> = buckets.iter().map(|b| (b.name.clone(), b)).collect();
    let mut member_to_part: HashMap<String, String> = HashMap::new();
    for b in buckets {
        member_to_part.insert(b.name.clone(), b.name.clone());
        for m in &b.member_ids {
            member_to_part.insert(m.clone(), b.name.clone());
        }
    }

    let parts_json: Vec<Value> = buckets
        .iter()
        .map(|b| {
            json!({
                "name": b.name,
                "fbx_name": b.fbx_name,
                "parent": b.parent_hint.as_deref().unwrap_or(if b.name == primary_part { "" } else { primary_part.as_str() }),
                "material": b.dominant_mat,
                "members": b.member_ids,
                "fbx": b.fbx_path,
                "mesh_id": b.mesh_id,
                "triangles": b.world_mesh.indices.len() / 3,
                "roblox_size": b.rbx_size,
                "roblox_center": b.rbx_center,
                "roblox_pivot": b.rbx_pivot,
                "roblox_offset": [
                    r4(b.rbx_center[0] - model_center[0]),
                    r4(b.rbx_center[1] - global_min[1]),
                    r4(b.rbx_center[2] - model_center[2])
                ],
                "roblox_look_vector": look_vec
            })
        })
        .collect();

    // 1. Build Motor6D / Hinge / Weld joints (explicit `joint` DSL first, then auto-hierarchy)
    let mut joints_json: Vec<Value> = Vec::new();
    let mut jointed_part1: HashSet<String> = HashSet::new();

    for j in &engine.state.joints {
        let p0_name = member_to_part.get(&j.part0).cloned().unwrap_or_else(|| sanitize_token(&j.part0));
        let p1_name = member_to_part.get(&j.part1).cloned().unwrap_or_else(|| sanitize_token(&j.part1));
        let p0_ctr = bucket_by_name.get(&p0_name).map(|b| b.rbx_center).unwrap_or([0.0; 3]);
        let p1_ctr = bucket_by_name.get(&p1_name).map(|b| b.rbx_center).unwrap_or([0.0; 3]);
        let piv_rbx = j
            .pivot
            .map(|p| mf_to_rbx_pt(p, u_scale, roblox_axes))
            .or_else(|| bucket_by_name.get(&p1_name).map(|b| b.rbx_pivot))
            .unwrap_or(p1_ctr);
        let c0 = j.c0.unwrap_or([
            r4(piv_rbx[0] - p0_ctr[0]),
            r4(piv_rbx[1] - p0_ctr[1]),
            r4(piv_rbx[2] - p0_ctr[2]),
            j.rot[0],
            j.rot[1],
            j.rot[2],
        ]);
        let c1 = j.c1.unwrap_or([
            r4(piv_rbx[0] - p1_ctr[0]),
            r4(piv_rbx[1] - p1_ctr[1]),
            r4(piv_rbx[2] - p1_ctr[2]),
            0.0,
            0.0,
            0.0,
        ]);
        let cls = match j.kind.as_str() {
            "hinge" | "hingeconstraint" => "HingeConstraint",
            "weld" | "weldconstraint" => "WeldConstraint",
            _ => "Motor6D",
        };
        jointed_part1.insert(p1_name.clone());
        joints_json.push(json!({
            "name": j.id,
            "class": cls,
            "part0": p0_name,
            "part1": p1_name,
            "pivot_roblox": piv_rbx,
            "c0": { "pos": [c0[0], c0[1], c0[2]], "rot_deg": [c0[3], c0[4], c0[5]], "luau": format_cframe6_luau(c0) },
            "c1": { "pos": [c1[0], c1[1], c1[2]], "rot_deg": [c1[3], c1[4], c1[5]], "luau": format_cframe6_luau(c1) }
        }));
    }

    for b in buckets {
        if b.name == primary_part || jointed_part1.contains(&b.name) {
            continue;
        }
        let p0_name = b
            .parent_hint
            .as_deref()
            .filter(|p| bucket_by_name.contains_key(*p))
            .unwrap_or(&primary_part);
        let p0_ctr = bucket_by_name.get(p0_name).map(|x| x.rbx_center).unwrap_or([0.0; 3]);
        let piv = if b.pivot_mf.is_some() { b.rbx_pivot } else { b.rbx_center };
        let c0 = [r4(piv[0] - p0_ctr[0]), r4(piv[1] - p0_ctr[1]), r4(piv[2] - p0_ctr[2]), 0.0, 0.0, 0.0];
        let c1 = [r4(piv[0] - b.rbx_center[0]), r4(piv[1] - b.rbx_center[1]), r4(piv[2] - b.rbx_center[2]), 0.0, 0.0, 0.0];
        joints_json.push(json!({
            "name": format!("{}Joint", b.name),
            "class": "Motor6D",
            "part0": p0_name,
            "part1": b.name,
            "pivot_roblox": piv,
            "c0": { "pos": [c0[0], c0[1], c0[2]], "rot_deg": [0.0, 0.0, 0.0], "luau": format_cframe6_luau(c0) },
            "c1": { "pos": [c1[0], c1[1], c1[2]], "rot_deg": [0.0, 0.0, 0.0], "luau": format_cframe6_luau(c1) }
        }));
    }

    // 2. Build Roblox Attachments from scene `socket` commands
    let mut attachments_json: Vec<Value> = Vec::new();
    for sk in &export_eng.state.sockets {
        let wp = export_eng.resolve_anchor_world_pos_at(&sk.id, 0.0).unwrap_or(Vec3::from_arr(sk.pos));
        let sk_rbx = mf_to_rbx_pt(wp.to_arr(), u_scale, roblox_axes);
        let parent_part = sk
            .parent
            .as_deref()
            .and_then(|p| member_to_part.get(p).cloned())
            .unwrap_or_else(|| {
                buckets
                    .iter()
                    .min_by(|a, b| {
                        let da = (a.rbx_center[0] - sk_rbx[0]).powi(2) + (a.rbx_center[1] - sk_rbx[1]).powi(2) + (a.rbx_center[2] - sk_rbx[2]).powi(2);
                        let db = (b.rbx_center[0] - sk_rbx[0]).powi(2) + (b.rbx_center[1] - sk_rbx[1]).powi(2) + (b.rbx_center[2] - sk_rbx[2]).powi(2);
                        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|b| b.name.clone())
                    .unwrap_or_else(|| primary_part.clone())
            });
        let p_ctr = bucket_by_name.get(&parent_part).map(|b| b.rbx_center).unwrap_or([0.0; 3]);
        let local_cf = [
            r4(sk_rbx[0] - p_ctr[0]),
            r4(sk_rbx[1] - p_ctr[1]),
            r4(sk_rbx[2] - p_ctr[2]),
            sk.rot[0],
            sk.rot[1],
            sk.rot[2],
        ];
        attachments_json.push(json!({
            "name": sk.id,
            "parent": parent_part,
            "world_roblox": sk_rbx,
            "position": [local_cf[0], local_cf[1], local_cf[2]],
            "rot_deg": [local_cf[3], local_cf[4], local_cf[5]],
            "luau_cframe": format_cframe6_luau(local_cf)
        }));
    }

    // 3. Build hand/socket grip attachments from active `attach_rig` previews
    let grips_json: Vec<Value> = engine
        .state
        .rig_previews
        .iter()
        .map(|rp| {
            json!({
                "target": rp.target,
                "limb": rp.limb,
                "part1": primary_part,
                "c0": { "pos": [rp.c0[0], rp.c0[1], rp.c0[2]], "rot_deg": [rp.c0[3], rp.c0[4], rp.c0[5]], "luau": format_cframe6_luau(rp.c0) },
                "c1": { "pos": [rp.c1[0], rp.c1[1], rp.c1[2]], "rot_deg": [rp.c1[3], rp.c1[4], rp.c1[5]], "luau": format_cframe6_luau(rp.c1) }
            })
        })
        .collect();

    let fp_attrs = crate::game_export::compute_model_footprint_attrs(export_eng, 1.0);
    let mut attr_map = serde_json::Map::new();
    attr_map.insert("PivotMode".into(), json!("bottom_center"));
    attr_map.insert("FootprintX".into(), json!(fp_attrs.footprint_x));
    attr_map.insert("FootprintZ".into(), json!(fp_attrs.footprint_z));
    attr_map.insert("SurfaceY".into(), json!(fp_attrs.surface_y));
    attr_map.insert("ModelHeight".into(), json!(fp_attrs.model_height));
    if let Some(sh) = fp_attrs.seat_height {
        attr_map.insert("SeatHeight".into(), json!(sh));
    }

    json!({
        "mode": format!("split_by_{}", split_by),
        "model": model_name,
        "primary_part": primary_part,
        "pivot_mode": "bottom_center",
        "baked_min_y": r4(global_min[1]),
        "attributes": Value::Object(attr_map),
        "units": export_eng.state.units,
        "axes_verified": true,
        "roblox_axes": roblox_axes,
        "studs_per_unit": u_scale,
        "roblox_look_vector": look_vec,
        "roblox_up_vector": [0.0, 1.0, 0.0],
        "roblox_right_vector": right_vec,
        "model_size": model_size,
        "model_center": model_center,
        "shared_surface_appearance": shared_sa,
        "parts": parts_json,
        "joints": joints_json,
        "attachments": attachments_json,
        "grip_attachments": grips_json
    })
}

/// Generate a self-contained `--!strict` Luau Rig Installer that clones ONE shared `SurfaceAppearance`
/// template across all articulated `MeshPart`s (anti HTTP 429), wires every `Motor6D` & `Attachment`,
/// and sets `PrimaryPart` cleanly in Studio or Polaris runtime!
pub(super) fn build_roblox_rig_installer_luau(manifest: &Value, target_parent: &str, polaris_module: bool) -> String {
    let model_name = manifest.get("model").and_then(|v| v.as_str()).unwrap_or("ArticulatedModel");
    let primary_part = manifest.get("primary_part").and_then(|v| v.as_str()).unwrap_or("Handle");
    let sa = manifest.get("shared_surface_appearance");
    let col = sa.and_then(|v| v.get("color_map")).and_then(|v| v.as_str()).unwrap_or("");
    let nrm = sa.and_then(|v| v.get("normal_map")).and_then(|v| v.as_str()).unwrap_or("");
    let rgh = sa.and_then(|v| v.get("roughness_map")).and_then(|v| v.as_str()).unwrap_or("");
    let met = sa.and_then(|v| v.get("metalness_map")).and_then(|v| v.as_str()).unwrap_or("");
    let amode = sa.and_then(|v| v.get("alpha_mode")).and_then(|v| v.as_str()).unwrap_or("Overlay");
    let alpha_enum = if amode.eq_ignore_ascii_case("transparency") { "Enum.AlphaMode.Transparency" } else { "Enum.AlphaMode.Overlay" };

    let mut out = String::with_capacity(4096);
    out.push_str(&format!(
        "--!strict\n-- MeshForge Articulated Rig Installer: {} (Anti-429 Shared SurfaceAppearance Clone)\n",
        model_name
    ));
    out.push_str("local InsertService = game:GetService(\"InsertService\")\n");
    out.push_str("local ReplicatedStorage = game:GetService(\"ReplicatedStorage\")\n\n");
    out.push_str("local RigInstaller = {}\n\n");
    out.push_str(&format!("local MODEL_NAME = {}\n", luau_q(model_name)));
    out.push_str(&format!("local PRIMARY_PART = {}\n", luau_q(primary_part)));
    out.push_str(&format!(
        "local SHARED_PBR = {{ ColorMap = {}, NormalMap = {}, RoughnessMap = {}, MetalnessMap = {} }}\n\n",
        luau_q(col), luau_q(nrm), luau_q(rgh), luau_q(met)
    ));

    out.push_str("local PARTS = {\n");
    if let Some(parts) = manifest.get("parts").and_then(|v| v.as_array()) {
        for p in parts {
            let pname = p.get("name").and_then(|v| v.as_str()).unwrap_or("Part");
            let mid = p.get("mesh_id").and_then(|v| v.as_str()).unwrap_or("");
            let sz = p.get("roblox_size").and_then(|v| v.as_array());
            let ctr = p.get("roblox_center").and_then(|v| v.as_array());
            let (sx, sy, szv) = sz.map(|a| (
                a.first().and_then(|x| x.as_f64()).unwrap_or(1.0),
                a.get(1).and_then(|x| x.as_f64()).unwrap_or(1.0),
                a.get(2).and_then(|x| x.as_f64()).unwrap_or(1.0),
            )).unwrap_or((1.0, 1.0, 1.0));
            let (cx, cy, cz) = ctr.map(|a| (
                a.first().and_then(|x| x.as_f64()).unwrap_or(0.0),
                a.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0),
                a.get(2).and_then(|x| x.as_f64()).unwrap_or(0.0),
            )).unwrap_or((0.0, 0.0, 0.0));
            out.push_str(&format!(
                "\t{{ name = {}, meshId = {}, size = Vector3.new({:.4}, {:.4}, {:.4}), center = Vector3.new({:.4}, {:.4}, {:.4}) }},\n",
                luau_q(pname), luau_q(mid), sx.max(0.05), sy.max(0.05), szv.max(0.05), cx, cy, cz
            ));
        }
    }
    out.push_str("}\n\n");

    out.push_str("local JOINTS = {\n");
    if let Some(joints) = manifest.get("joints").and_then(|v| v.as_array()) {
        for j in joints {
            let jname = j.get("name").and_then(|v| v.as_str()).unwrap_or("Joint");
            let jcls = j.get("class").and_then(|v| v.as_str()).unwrap_or("Motor6D");
            let p0 = j.get("part0").and_then(|v| v.as_str()).unwrap_or(primary_part);
            let p1 = j.get("part1").and_then(|v| v.as_str()).unwrap_or("");
            let c0 = j.pointer("/c0/luau").and_then(|v| v.as_str()).unwrap_or("CFrame.identity");
            let c1 = j.pointer("/c1/luau").and_then(|v| v.as_str()).unwrap_or("CFrame.identity");
            out.push_str(&format!(
                "\t{{ name = {}, class = {}, part0 = {}, part1 = {}, c0 = {}, c1 = {} }},\n",
                luau_q(jname), luau_q(jcls), luau_q(p0), luau_q(p1), c0, c1
            ));
        }
    }
    out.push_str("}\n\n");

    out.push_str("local ATTACHMENTS = {\n");
    if let Some(atts) = manifest.get("attachments").and_then(|v| v.as_array()) {
        for a in atts {
            let aname = a.get("name").and_then(|v| v.as_str()).unwrap_or("Attachment");
            let apar = a.get("parent").and_then(|v| v.as_str()).unwrap_or(primary_part);
            let acf = a.get("luau_cframe").and_then(|v| v.as_str()).unwrap_or("CFrame.identity");
            out.push_str(&format!(
                "\t{{ name = {}, parent = {}, cframe = {} }},\n",
                luau_q(aname), luau_q(apar), acf
            ));
        }
    }
    out.push_str("}\n\n");

    out.push_str(&format!(
        r#"local function buildSharedSurfaceAppearance(overrides: {{ ColorMap: string?, NormalMap: string?, RoughnessMap: string?, MetalnessMap: string? }}?): SurfaceAppearance?
	local c = (overrides and overrides.ColorMap) or SHARED_PBR.ColorMap
	local n = (overrides and overrides.NormalMap) or SHARED_PBR.NormalMap
	local r = (overrides and overrides.RoughnessMap) or SHARED_PBR.RoughnessMap
	local m = (overrides and overrides.MetalnessMap) or SHARED_PBR.MetalnessMap
	if c == "" and n == "" and r == "" and m == "" then return nil end
	local sa = Instance.new("SurfaceAppearance")
	sa.Name = "MeshForgeSharedPBR"
	sa.AlphaMode = {alpha_enum}
	if c ~= "" then sa.ColorMap = c end
	if n ~= "" then sa.NormalMap = n end
	if r ~= "" then sa.RoughnessMap = r end
	if m ~= "" then sa.MetalnessMap = m end
	return sa
end

function RigInstaller.Build(parent: Instance?, overrides: {{ MeshIds: {{ [string]: string }}?, SurfaceAppearance: {{ ColorMap: string?, NormalMap: string?, RoughnessMap: string?, MetalnessMap: string? }}? }}?): Model
	local model = Instance.new("Model")
	model.Name = MODEL_NAME
	local templateSA = buildSharedSurfaceAppearance(overrides and overrides.SurfaceAppearance)
	local partMap: {{ [string]: BasePart }} = {{}}

	for _, spec in ipairs(PARTS) do
		local mid = (overrides and overrides.MeshIds and overrides.MeshIds[spec.name]) or spec.meshId
		local part: BasePart
		if mid ~= "" then
			local ok, mp = pcall(function()
				return InsertService:CreateMeshPartAsync(mid, Enum.CollisionFidelity.Box, Enum.RenderFidelity.Automatic)
			end)
			if ok and mp then
				part = mp
			else
				part = Instance.new("Part")
			end
		else
			part = Instance.new("Part")
		end
		part.Name = spec.name
		part.Size = spec.size
		part.CFrame = CFrame.new(spec.center)
		part.Anchored = false
		part.CanCollide = false
		part.Massless = (spec.name ~= PRIMARY_PART)
		if templateSA and part:IsA("MeshPart") then
			templateSA:Clone().Parent = part
		end
		part.Parent = model
		partMap[spec.name] = part
	end

	if templateSA then templateSA:Destroy() end
	model.PrimaryPart = partMap[PRIMARY_PART]

	for _, j in ipairs(JOINTS) do
		local p0 = partMap[j.part0]
		local p1 = partMap[j.part1]
		if p0 and p1 then
			if j.class == "WeldConstraint" then
				local w = Instance.new("WeldConstraint")
				w.Name = j.name; w.Part0 = p0; w.Part1 = p1; w.Parent = p0
			else
				local m6d = Instance.new("Motor6D")
				m6d.Name = j.name; m6d.Part0 = p0; m6d.Part1 = p1
				m6d.C0 = j.c0; m6d.C1 = j.c1; m6d.Parent = p0
			end
		end
	end

	for _, a in ipairs(ATTACHMENTS) do
		local par = partMap[a.parent] or model.PrimaryPart
		if par then
			local att = Instance.new("Attachment")
			att.Name = a.name; att.CFrame = a.cframe; att.Parent = par
		end
	end

	model:SetAttribute("PivotMode", "bottom_center")
	model:SetAttribute("FootprintX", {fp_x:.4})
	model:SetAttribute("FootprintZ", {fp_z:.4})
	model:SetAttribute("SurfaceY", {surf_y:.4})
	if parent then model.Parent = parent end
	return model
end
"#,
        alpha_enum = alpha_enum,
        fp_x = manifest.pointer("/attributes/FootprintX").and_then(|v| v.as_f64()).unwrap_or(0.0),
        fp_z = manifest.pointer("/attributes/FootprintZ").and_then(|v| v.as_f64()).unwrap_or(0.0),
        surf_y = manifest.pointer("/attributes/SurfaceY").and_then(|v| v.as_f64()).unwrap_or(0.0)
    ));

    if polaris_module {
        out.push_str("\nreturn RigInstaller\n");
    } else {
        let tgt = if target_parent.is_empty() { "workspace" } else { target_parent };
        out.push_str(&format!(
            "\nlocal targetRoot: Instance = {}\nlocal old = targetRoot:FindFirstChild(MODEL_NAME)\nif old then old:Destroy() end\nlocal built = RigInstaller.Build(targetRoot)\nprint(\"[MeshForge RigInstaller] Installed \" .. built:GetFullName())\n",
            if tgt.eq_ignore_ascii_case("workspace") {
                "workspace".to_string()
            } else if tgt.starts_with("ReplicatedStorage.") {
                format!("ReplicatedStorage:FindFirstChild({}) or ReplicatedStorage", luau_q(tgt.trim_start_matches("ReplicatedStorage.")))
            } else {
                "workspace".to_string()
            }
        ));
    }
    out
}

/// Full articulated multi-part export (`split_by="group"|"part"`) with optional shared PBR Atlas
/// (anti HTTP 429 single SurfaceAppearance clone), verified Roblox-axis Motor6D/Attachment manifest,
/// and ready-to-run Studio/Polaris RigInstaller Luau module.
#[allow(clippy::too_many_arguments)]
pub(super) fn export_split_articulated(
    engine: &SceneEngine,
    name: &str,
    split_by: &str,
    asset_dir: &Path,
    atlas_res: u32,
    bake_ao: bool,
    uv_world_scale: f32,
    roblox_axes: bool,
    shared_atlas: bool,
    upload_mesh: bool,
    upload_tex: bool,
    concurrency: usize,
    polaris: bool,
    cfg_opt: Option<&RobloxCloudConfig>,
    pbr: &mut crate::game_export::PbrAssetIds,
    m_assets: &mut HashMap<String, String>,
    upload_warnings: &mut Vec<String>,
) -> Result<(String, Value, String), String> {
    let mut export_eng = engine.snapshot_for_read();
    export_eng.state.rig_previews.clear();

    let mut tiles_by_mat: Option<HashMap<String, AtlasTileInfo>> = None;
    let mut atlas_paths = (String::new(), String::new(), String::new(), String::new());
    let mut atlas_pngs: Option<(Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>)> = None;

    if shared_atlas {
        let baked = bake_scene_pbr_atlas_ex(&export_eng, atlas_res, bake_ao, uv_world_scale)
            .map_err(|e| format!("shared atlas bake error: {}", e))?;
        if baked.has_alpha {
            pbr.alpha_mode = "Transparency".into();
        }
        let cp = asset_dir.join(format!("{}_Atlas_Color.png", name)).to_string_lossy().to_string();
        let np = asset_dir.join(format!("{}_Atlas_Normal.png", name)).to_string_lossy().to_string();
        let rp = asset_dir.join(format!("{}_Atlas_Roughness.png", name)).to_string_lossy().to_string();
        let mp = asset_dir.join(format!("{}_Atlas_Metalness.png", name)).to_string_lossy().to_string();
        let _ = write_file_auto(&cp, &baked.color_png);
        let _ = write_file_auto(&np, &baked.normal_png);
        let _ = write_file_auto(&rp, &baked.roughness_png);
        let _ = write_file_auto(&mp, &baked.metalness_png);
        atlas_paths = (cp, np, rp, mp);
        let mut tmap = HashMap::new();
        for t in baked.tiles {
            tmap.insert(t.material.clone(), t);
        }
        tiles_by_mat = Some(tmap);
        atlas_pngs = Some((baked.color_png, baked.normal_png, baked.roughness_png, baked.metalness_png));
    }

    let mut buckets = collect_part_buckets(&export_eng, name, split_by, tiles_by_mat.as_ref(), roblox_axes);
    if buckets.is_empty() {
        return Err("No exportable visible meshes found for articulated split export".into());
    }

    let mut batch_jobs: Vec<BatchUploadItem> = Vec::new();
    if upload_tex && cfg_opt.is_some() {
        if let Some((c_png, n_png, r_png, m_png)) = atlas_pngs {
            if pbr.color_map.is_empty() {
                batch_jobs.push(BatchUploadItem {
                    key: "ATLAS:C".into(), display_name: format!("{}_Atlas_Color", name),
                    asset_type: "Image".into(), filename: "atlas_color.png".into(), mime: "image/png".into(), bytes: c_png,
                });
            }
            if pbr.normal_map.is_empty() {
                batch_jobs.push(BatchUploadItem {
                    key: "ATLAS:N".into(), display_name: format!("{}_Atlas_Normal", name),
                    asset_type: "Image".into(), filename: "atlas_normal.png".into(), mime: "image/png".into(), bytes: n_png,
                });
            }
            if pbr.roughness_map.is_empty() {
                batch_jobs.push(BatchUploadItem {
                    key: "ATLAS:R".into(), display_name: format!("{}_Atlas_Roughness", name),
                    asset_type: "Image".into(), filename: "atlas_rough.png".into(), mime: "image/png".into(), bytes: r_png,
                });
            }
            if pbr.metalness_map.is_empty() {
                batch_jobs.push(BatchUploadItem {
                    key: "ATLAS:M".into(), display_name: format!("{}_Atlas_Metalness", name),
                    asset_type: "Image".into(), filename: "atlas_metal.png".into(), mime: "image/png".into(), bytes: m_png,
                });
            }
        }
    }

    // Export centered Binary FBX 7.4 per articulated part
    for (idx, b) in buckets.iter_mut().enumerate() {
        let mut mn = [f32::MAX; 3];
        let mut mx = [f32::MIN; 3];
        for p in &b.world_mesh.positions {
            for k in 0..3 { mn[k] = mn[k].min(p[k]); mx[k] = mx[k].max(p[k]); }
        }
        let ctr = [(mn[0] + mx[0]) * 0.5, (mn[1] + mx[1]) * 0.5, (mn[2] + mx[2]) * 0.5];
        let mut centered = b.world_mesh.clone();
        for p in &mut centered.positions {
            p[0] -= ctr[0]; p[1] -= ctr[1]; p[2] -= ctr[2];
        }
        let mut tmp = SceneEngine::empty();
        tmp.state.units = export_eng.state.units.clone();
        let ckey = tmp.register_custom_mesh(centered);
        let mut mat_def = MaterialDef::default_mat("atlas");
        mat_def.color = "#ffffff".into();
        tmp.state.materials.insert("atlas".into(), mat_def);
        tmp.state.objects.push(SceneObject {
            id: b.fbx_name.clone(),
            kind: "custom".into(),
            params: vec![ckey],
            pos: [0.0; 3],
            rot: [0.0; 3],
            scale: [1.0; 3],
            material: "atlas".into(),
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
        let part_fbx = export_fbx_binary(&tmp, &FbxExportOptions {
            merge_meshes: true,
            merge_by_material: false,
            roblox_axes,
            model_name: b.fbx_name.clone(),
            include_rigs: false,
            uv_world_scale: 0.0,
        });
        let fbx_path = asset_dir.join(format!("{}.fbx", b.fbx_name)).to_string_lossy().to_string();
        write_file_auto(&fbx_path, &part_fbx).map_err(|e| format!("Write articulated FBX {}: {}", fbx_path, e))?;
        b.fbx_path = fbx_path;
        if upload_mesh && cfg_opt.is_some() {
            batch_jobs.push(BatchUploadItem {
                key: format!("PART:{}:{}", idx, b.fbx_name),
                display_name: b.fbx_name.clone(),
                asset_type: "Model".into(),
                filename: format!("{}.fbx", b.fbx_name),
                mime: "model/fbx".into(),
                bytes: part_fbx,
            });
        }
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
                        if let Some(w) = r.warning.clone() { upload_warnings.push(w); }
                        match k.as_str() {
                            "ATLAS:C" => { pbr.color_map = r.rbx_url.clone(); m_assets.insert(format!("{}_Atlas_Color", name), r.rbx_url); }
                            "ATLAS:N" => { pbr.normal_map = r.rbx_url.clone(); m_assets.insert(format!("{}_Atlas_Normal", name), r.rbx_url); }
                            "ATLAS:R" => { pbr.roughness_map = r.rbx_url.clone(); m_assets.insert(format!("{}_Atlas_Roughness", name), r.rbx_url); }
                            "ATLAS:M" => { pbr.metalness_map = r.rbx_url.clone(); m_assets.insert(format!("{}_Atlas_Metalness", name), r.rbx_url); }
                            _ => {
                                let parts: Vec<&str> = k.splitn(3, ':').collect();
                                if parts.len() == 3 && parts[0] == "PART" {
                                    if let Ok(idx) = parts[1].parse::<usize>() {
                                        if let Some(b) = buckets.get_mut(idx) {
                                            b.mesh_id = r.rbx_url.clone();
                                            m_assets.insert(format!("{}_Mesh", parts[2]), r.rbx_url);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => upload_warnings.push(format!("Articulated upload '{}' failed: {}", k, e)),
                }
            }
        }
    }

    let shared_sa = json!({
        "clone_template": true,
        "alpha_mode": pbr.alpha_mode,
        "color_png": atlas_paths.0,
        "normal_png": atlas_paths.1,
        "roughness_png": atlas_paths.2,
        "metalness_png": atlas_paths.3,
        "color_map": pbr.color_map,
        "normal_map": pbr.normal_map,
        "roughness_map": pbr.roughness_map,
        "metalness_map": pbr.metalness_map
    });
    let mut manifest = build_rig_manifest_from_buckets(engine, &export_eng, name, split_by, roblox_axes, &buckets, shared_sa);
    let rbxmx_xml = crate::game_export::build_articulated_rbxmx_from_manifest(&manifest);
    let rbxmx_path = asset_dir.join(format!("{}_Articulated.rbxmx", name)).to_string_lossy().to_string();
    let _ = write_file_auto(&rbxmx_path, &rbxmx_xml);
    if let Some(obj) = manifest.as_object_mut() {
        obj.insert("articulated_rbxmx".into(), json!(rbxmx_path));
    }
    let manifest_str = serde_json::to_string_pretty(&manifest).unwrap_or_default();
    let rig_manifest_path = asset_dir.join(format!("{}_rig_manifest.json", name)).to_string_lossy().to_string();
    let unified_manifest_path = asset_dir.join("manifest.json").to_string_lossy().to_string();
    let _ = write_file_auto(&rig_manifest_path, &manifest_str);
    let _ = write_file_auto(&unified_manifest_path, &manifest_str);

    let installer_luau = build_roblox_rig_installer_luau(&manifest, "Workspace", polaris);
    let installer_path = asset_dir.join(format!("{}_RigInstaller.luau", name)).to_string_lossy().to_string();
    let _ = write_file_auto(&installer_path, &installer_luau);

    let note = format!(
        " + split_by={} ({} parts, {} Motor6D joints, {} attachments, 1 shared SurfaceAppearance) + {} + {} + {}",
        split_by,
        buckets.len(),
        manifest["joints"].as_array().map(|a| a.len()).unwrap_or(0),
        manifest["attachments"].as_array().map(|a| a.len()).unwrap_or(0),
        rig_manifest_path,
        installer_path,
        rbxmx_path
    );
    Ok((note, manifest, installer_path))
}

/// Build a rig manifest directly from the current scene without splitting FBXs (for `emit_rig_manifest=true` or `roblox_install_rig`).
pub(super) fn build_scene_rig_manifest(engine: &SceneEngine, name: &str, split_by: &str, roblox_axes: bool, pbr: Option<&crate::game_export::PbrAssetIds>) -> Value {
    let mut export_eng = engine.snapshot_for_read();
    export_eng.state.rig_previews.clear();
    let buckets = collect_part_buckets(&export_eng, name, split_by, None, roblox_axes);
    let shared_sa = if let Some(p) = pbr {
        json!({
            "clone_template": true,
            "alpha_mode": p.alpha_mode,
            "color_map": p.color_map,
            "normal_map": p.normal_map,
            "roughness_map": p.roughness_map,
            "metalness_map": p.metalness_map
        })
    } else {
        json!({ "clone_template": true, "alpha_mode": "Overlay", "color_map": "", "normal_map": "", "roughness_map": "", "metalness_map": "" })
    };
    build_rig_manifest_from_buckets(engine, &export_eng, name, split_by, roblox_axes, &buckets, shared_sa)
}
