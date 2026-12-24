use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};

use crate::lod::{decimate_mesh, decimate_to_budget};
use crate::math::euler_deg_to_quat;
use crate::mesh::compute_morph_deltas;
use crate::scene::SceneEngine;
use super::glb_aux::{build_glb_lights, build_glb_materials, build_glb_skeletons, build_glb_sockets_and_anims};
use super::{pad4, push_f32_accessor, GlbExportOptions};

fn push_index_accessor(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    indices: &[u32],
    vert_count: usize,
) -> usize {
    pad4(bin, 0);
    let idx_off = bin.len();
    let use_u16 = vert_count < 65535;
    if use_u16 {
        for &ix in indices {
            bin.extend_from_slice(&(ix as u16).to_le_bytes());
        }
    } else {
        for &ix in indices {
            bin.extend_from_slice(&ix.to_le_bytes());
        }
    }
    let idx_bv = buffer_views.len();
    buffer_views.push(json!({ "buffer": 0, "byteOffset": idx_off, "byteLength": bin.len() - idx_off, "target": 34963 }));
    let idx_acc = accessors.len();
    accessors.push(json!({
        "bufferView": idx_bv,
        "componentType": if use_u16 { 5123 } else { 5125 },
        "count": indices.len(),
        "type": "SCALAR"
    }));
    idx_acc
}

pub fn export_glb_ex(engine: &SceneEngine, opts: &GlbExportOptions) -> Vec<u8> {
    let mut bin: Vec<u8> = Vec::new();
    let mut buffer_views: Vec<Value> = Vec::new();
    let mut accessors: Vec<Value> = Vec::new();
    let mut meshes_json: Vec<Value> = Vec::new();
    let mut nodes_json: Vec<Value> = Vec::new();
    let mut materials_json: Vec<Value> = Vec::new();
    let mut textures_json: Vec<Value> = Vec::new();
    let mut images_json: Vec<Value> = Vec::new();
    let mut skins_json: Vec<Value> = Vec::new();
    let mut animations_json: Vec<Value> = Vec::new();

    let mut extensions_used: BTreeSet<&'static str> = BTreeSet::new();
    let mat_index_map = build_glb_materials(
        engine, opts, &mut bin, &mut buffer_views, &mut images_json,
        &mut textures_json, &mut materials_json, &mut extensions_used,
    );
    let mut scene_nodes: Vec<usize> = Vec::new();
    let (rig_skin_map, bone_node_map, bone_base_pos) = build_glb_skeletons(
        engine, &mut bin, &mut buffer_views, &mut accessors,
        &mut nodes_json, &mut skins_json, &mut scene_nodes,
    );
    // Compute scene-wide triangle total so `opts.max_tris` scales proportionally across all objects!
    let scene_total_tris: usize = if opts.max_tris > 0 {
        engine
            .state
            .objects
            .iter()
            .filter(|o| o.visible && !o.is_ref && !o.is_local_helper())
            .map(|o| {
                let raw_t = engine.get_object_mesh(o).indices.len() / 3;
                if opts.lod_ratio < 0.99 {
                    ((raw_t as f32 * opts.lod_ratio).round() as usize).max(if raw_t > 0 { 12 } else { 0 })
                } else {
                    raw_t
                }
            })
            .sum()
    } else {
        0
    };
    let tri_budget_scale: f32 = if opts.max_tris > 0 && scene_total_tris > opts.max_tris {
        opts.max_tris as f32 / scene_total_tris as f32
    } else {
        1.0
    };

    // Export Meshes & Object Nodes (skinned meshes include JOINTS_0 + WEIGHTS_0, morph targets, and engine colliders!)
    let mut mesh_instance_map: HashMap<(u64, usize), usize> = HashMap::new();
    let mut obj_node_map: HashMap<String, usize> = HashMap::new();
    let mut pending_obj_parents: Vec<(usize, Option<String>)> = Vec::new();

    for obj in &engine.state.objects {
        if !obj.visible || obj.is_ref || obj.is_local_helper() { continue; }
        let raw_mesh = engine.get_object_mesh(obj);
        if raw_mesh.positions.is_empty() || raw_mesh.indices.is_empty() {
            // Preserve empty `pivot` / `group` / `empty` hierarchy nodes so parent chains & animations survive!
            let node_idx = nodes_json.len();
            let node_val = json!({
                "name": obj.id,
                "translation": obj.pos,
                "rotation": euler_deg_to_quat(obj.rot),
                "scale": obj.scale
            });
            if let Some(ref attach) = obj.rig_attach {
                if let Some(&bone_node) = bone_node_map.get(attach) {
                    nodes_json.push(node_val);
                    if let Some(arr) = nodes_json[bone_node].get_mut("children").and_then(|v| v.as_array_mut()) {
                        arr.push(json!(node_idx));
                    } else {
                        nodes_json[bone_node]["children"] = json!([node_idx]);
                    }
                    obj_node_map.insert(obj.id.clone(), node_idx);
                    continue;
                }
            }
            nodes_json.push(node_val);
            obj_node_map.insert(obj.id.clone(), node_idx);
            pending_obj_parents.push((node_idx, obj.parent.clone()));
            continue;
        }
        let mat_idx = *mat_index_map.get(&obj.material).unwrap_or(&0);
        let bound_rig = engine.find_rig_for_obj(&obj.id);
        let is_roblox = opts.target_engine == "roblox";
        let has_neg_scale = is_roblox
            && bound_rig.is_none()
            && (obj.scale[0] * obj.scale[1] * obj.scale[2] < 0.0);
        let export_node_scale = if has_neg_scale {
            [obj.scale[0].abs(), obj.scale[1].abs(), obj.scale[2].abs()]
        } else {
            obj.scale
        };
        let can_inst = bound_rig.is_none() && !has_neg_scale && obj.morphs.is_empty() && obj.face_mats.is_empty();
        let inst_key = (obj.mesh_cache_key(), mat_idx);
        let cached_mesh_idx = if can_inst { mesh_instance_map.get(&inst_key).copied() } else { None };

        let needs_winding_fix = !obj.inverted_hull
            && (is_roblox
                || has_neg_scale
                || (crate::mesh::is_mostly_closed(&raw_mesh) && crate::mesh::signed_volume(&raw_mesh) < -1e-6));
        let needs_uv_fix = !obj.inverted_hull
            && matches!(opts.target_engine.as_str(), "roblox" | "blender")
            && crate::mesh::has_degenerate_uvs(&raw_mesh);
        let needs_budget = tri_budget_scale < 0.999;
        let proc_mesh: Cow<crate::mesh::Mesh> = if cached_mesh_idx.is_some() {
            Cow::Borrowed(&*raw_mesh)
        } else if opts.lod_ratio < 0.99 || needs_budget || needs_winding_fix || needs_uv_fix {
            let mut m = if opts.lod_ratio < 0.99 {
                decimate_mesh(&raw_mesh, opts.lod_ratio)
            } else {
                (*raw_mesh).clone()
            };
            if needs_budget {
                let obj_tris = m.indices.len() / 3;
                let obj_budget = ((obj_tris as f32 * tri_budget_scale).round() as usize).max(12);
                if obj_tris > obj_budget {
                    m = decimate_to_budget(&m, obj_budget);
                }
            }
            if has_neg_scale {
                // Bake negative mirror signs into vertices so Roblox 3D Importer never sees negative node scale (inside-out!)
                let sx = if obj.scale[0] < 0.0 { -1.0f32 } else { 1.0 };
                let sy = if obj.scale[1] < 0.0 { -1.0f32 } else { 1.0 };
                let sz = if obj.scale[2] < 0.0 { -1.0f32 } else { 1.0 };
                for p in &mut m.positions {
                    p[0] *= sx; p[1] *= sy; p[2] *= sz;
                }
                for n in &mut m.normals {
                    n[0] *= sx; n[1] *= sy; n[2] *= sz;
                }
                crate::mesh::flip_normals(&mut m);
            }
            if !obj.inverted_hull {
                crate::mesh::recalculate_normals_outside(&mut m);
            }
            if matches!(opts.target_engine.as_str(), "roblox" | "blender") && crate::mesh::has_degenerate_uvs(&m) {
                crate::mesh::smart_uv_unwrap(&mut m, 66.0, 0.008);
            }
            Cow::Owned(m)
        } else {
            Cow::Borrowed(&*raw_mesh)
        };
        let mesh_arc: &crate::mesh::Mesh = &proc_mesh;

        // Engine-specific node naming (Godot 4 auto-collision suffixes)
        let node_name = if opts.target_engine == "godot" {
            match obj.collider.as_deref() {
                Some("trimesh") => format!("{}-col", obj.id),
                Some("convex") | Some("box") | Some("capsule") => format!("{}-convcol", obj.id),
                Some("hitbox") | Some("hurtbox") => format!("{}-colonly", obj.id),
                Some("navmesh") => format!("{}-navmesh", obj.id),
                _ => obj.id.clone(),
            }
        } else {
            obj.id.clone()
        };

        // Helper closure to build glTF Morph Targets (`primitives[].targets`, supporting custom ARKit-15 `mp.deltas`!)
        let build_morphs = |m_ref: &crate::mesh::Mesh,
                            skinned_wm: Option<crate::math::Mat4>,
                            bin: &mut Vec<u8>,
                            bvs: &mut Vec<Value>,
                            accs: &mut Vec<Value>|
         -> (Vec<Value>, Vec<String>, Vec<f32>) {
            let mut targets = Vec::new();
            let mut names = Vec::new();
            let mut weights = Vec::new();
            for mp in &obj.morphs {
                let deltas: Vec<[f32; 3]> = if let Some(ref custom) = mp.deltas {
                    if custom.len() == m_ref.positions.len() {
                        if let Some(wm) = skinned_wm {
                            custom
                                .iter()
                                .map(|&d| {
                                    let v = wm.transform_vec4(d[0], d[1], d[2], 0.0);
                                    [v[0], v[1], v[2]]
                                })
                                .collect()
                        } else {
                            custom.clone()
                        }
                    } else {
                        compute_morph_deltas(m_ref, &mp.kind, mp.amount)
                    }
                } else {
                    compute_morph_deltas(m_ref, &mp.kind, mp.amount)
                };
                let mut dmn = [f32::MAX; 3];
                let mut dmx = [f32::MIN; 3];
                let mut flat = Vec::with_capacity(deltas.len() * 3);
                for d in &deltas {
                    for a in 0..3 {
                        dmn[a] = dmn[a].min(d[a]);
                        dmx[a] = dmx[a].max(d[a]);
                    }
                    flat.extend_from_slice(d);
                }
                let acc = push_f32_accessor(bin, bvs, accs, &flat, "VEC3", deltas.len(), Some((dmn.to_vec(), dmx.to_vec())));
                targets.push(json!({ "POSITION": acc }));
                names.push(mp.name.clone());
                weights.push(mp.weight);
            }
            (targets, names, weights)
        };

        if let Some(rig) = bound_rig {
            // Skinned mesh: bake rest_world_matrix into vertices so bind space == rig world space!
            let rest_wm = engine.rest_world_matrix(&obj.id);
            let sw = engine.get_skin_weights(obj, mesh_arc, rest_wm, rig);
            let mut m_world = mesh_arc.clone();
            m_world.transform(rest_wm);
            // Fix inverted winding caused by mirrored/negative-scale limb transforms (Shift+N) & verify UVs!
            let wm_det3 = rest_wm.m[0] * (rest_wm.m[5] * rest_wm.m[10] - rest_wm.m[6] * rest_wm.m[9])
                - rest_wm.m[4] * (rest_wm.m[1] * rest_wm.m[10] - rest_wm.m[2] * rest_wm.m[9])
                + rest_wm.m[8] * (rest_wm.m[1] * rest_wm.m[6] - rest_wm.m[2] * rest_wm.m[5]);
            if wm_det3 < 0.0 {
                crate::mesh::flip_normals(&mut m_world);
            }
            if !obj.inverted_hull {
                if is_roblox || wm_det3 < 0.0 {
                    crate::mesh::recalculate_normals_outside(&mut m_world);
                }
                if is_roblox && crate::mesh::has_degenerate_uvs(&m_world) {
                    crate::mesh::smart_uv_unwrap(&mut m_world, 66.0, 0.008);
                }
            }
            let (mn, mx) = m_world.bounds();

            let mut pos_f = Vec::with_capacity(m_world.positions.len() * 3);
            for p in &m_world.positions { pos_f.extend_from_slice(p); }
            let pos_acc = push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &pos_f, "VEC3", m_world.positions.len(), Some((vec![mn.x, mn.y, mn.z], vec![mx.x, mx.y, mx.z])));

            let mut norm_f = Vec::with_capacity(m_world.normals.len() * 3);
            for n in &m_world.normals { norm_f.extend_from_slice(n); }
            let norm_acc = push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &norm_f, "VEC3", m_world.normals.len(), None);

            let uv_sc = if opts.target_engine == "roblox" {
                engine.state.materials.get(&obj.material)
                    .filter(|md| !md.triplanar && !md.texture.as_ref().map(crate::textures::texture_needs_mesh_geo).unwrap_or(false))
                    .map(|md| md.uv_scale)
                    .unwrap_or([1.0, 1.0])
            } else {
                [1.0, 1.0]
            };
            let mut uv_f = Vec::with_capacity(m_world.uvs.len() * 2);
            for uv in &m_world.uvs {
                uv_f.push(uv[0] * uv_sc[0]);
                uv_f.push((1.0 - uv[1]) * uv_sc[1]);
            }
            let uv_acc = push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &uv_f, "VEC2", m_world.uvs.len(), None);

            let tan_acc = if m_world.uvs.len() == m_world.positions.len() && m_world.normals.len() == m_world.positions.len() {
                let tans = crate::mesh::compute_mesh_tangents(&m_world);
                let mut tan_f = Vec::with_capacity(tans.len() * 4);
                for t in &tans { tan_f.extend_from_slice(t); }
                Some(push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &tan_f, "VEC4", tans.len(), None))
            } else { None };

            pad4(&mut bin, 0);
            let j_off = bin.len();
            for js in &sw.joints {
                for &j in js { bin.extend_from_slice(&j.to_le_bytes()); }
            }
            let j_bv = buffer_views.len();
            buffer_views.push(json!({ "buffer": 0, "byteOffset": j_off, "byteLength": bin.len() - j_off, "target": 34962 }));
            let j_acc = accessors.len();
            accessors.push(json!({ "bufferView": j_bv, "componentType": 5123, "count": sw.joints.len(), "type": "VEC4" }));

            // Strictly normalize glTF WEIGHTS_0 (sum == 1.0, >= 0) so Roblox SkinnedMesh never collapses vertices!
            let mut w_f = Vec::with_capacity(sw.weights.len() * 4);
            for ws in &sw.weights {
                let mut nw = [ws[0].max(0.0), ws[1].max(0.0), ws[2].max(0.0), ws[3].max(0.0)];
                let sum = nw[0] + nw[1] + nw[2] + nw[3];
                if sum > 1e-6 {
                    let inv = 1.0 / sum;
                    nw = [nw[0] * inv, nw[1] * inv, nw[2] * inv, nw[3] * inv];
                } else {
                    nw = [1.0, 0.0, 0.0, 0.0];
                }
                w_f.extend_from_slice(&nw);
            }
            let w_acc = push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &w_f, "VEC4", sw.weights.len(), None);

            let idx_acc = push_index_accessor(&mut bin, &mut buffer_views, &mut accessors, &m_world.indices, m_world.positions.len());

            let col_acc = if m_world.colors.len() == m_world.positions.len() {
                let mut col_f = Vec::with_capacity(m_world.colors.len() * 4);
                for c in &m_world.colors { col_f.extend_from_slice(c); }
                Some(push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &col_f, "VEC4", m_world.colors.len(), None))
            } else { None };

            let (morph_targets, morph_names, morph_weights) = build_morphs(&m_world, Some(rest_wm), &mut bin, &mut buffer_views, &mut accessors);
            let mut attrs = json!({
                "POSITION": pos_acc, "NORMAL": norm_acc, "TEXCOORD_0": uv_acc,
                "JOINTS_0": j_acc, "WEIGHTS_0": w_acc
            });
            if let Some(ta) = tan_acc { attrs["TANGENT"] = json!(ta); }
            if let Some(ca) = col_acc { attrs["COLOR_0"] = json!(ca); }
            let mut prim = json!({
                "attributes": attrs,
                "indices": idx_acc,
                "material": mat_idx
            });
            if !morph_targets.is_empty() {
                prim["targets"] = json!(morph_targets);
            }
            let mesh_idx = meshes_json.len();
            let mut mobj = json!({
                "name": format!("{}_skinned", obj.id),
                "primitives": [prim]
            });
            if !morph_names.is_empty() {
                mobj["weights"] = json!(morph_weights);
                mobj["extras"] = json!({ "targetNames": morph_names });
            }
            meshes_json.push(mobj);

            let node_idx = nodes_json.len();
            let mut node_obj = json!({ "name": node_name, "mesh": mesh_idx });
            if let Some(&sk) = rig_skin_map.get(&rig.id) {
                node_obj["skin"] = json!(sk);
            }
            nodes_json.push(node_obj);
            obj_node_map.insert(obj.id.clone(), node_idx);
            scene_nodes.push(node_idx);

            if opts.target_engine == "unreal" {
                if let Some(ref col) = obj.collider {
                    let prefix = match col.as_str() {
                        "box" | "hitbox" | "hurtbox" => "UBX",
                        "capsule" => "USP",
                        _ => "UCX",
                    };
                    let col_node = nodes_json.len();
                    nodes_json.push(json!({ "name": format!("{}_{}", prefix, obj.id), "mesh": mesh_idx }));
                    scene_nodes.push(col_node);
                }
            }
        } else {
            let mesh_idx = if let Some(hit) = cached_mesh_idx {
                hit
            } else {
                let (mn, mx) = mesh_arc.bounds();
                bin.reserve(mesh_arc.positions.len() * 32 + mesh_arc.indices.len() * 4 + 32);

                pad4(&mut bin, 0);
                let pos_off = bin.len();
                for p in &mesh_arc.positions { for c in p { bin.extend_from_slice(&c.to_le_bytes()); } }
                let pos_bv = buffer_views.len();
                buffer_views.push(json!({ "buffer": 0, "byteOffset": pos_off, "byteLength": bin.len() - pos_off, "target": 34962 }));
                let pos_acc = accessors.len();
                accessors.push(json!({
                    "bufferView": pos_bv, "componentType": 5126, "count": mesh_arc.positions.len(),
                    "type": "VEC3", "min": [mn.x, mn.y, mn.z], "max": [mx.x, mx.y, mx.z]
                }));

                pad4(&mut bin, 0);
                let norm_off = bin.len();
                for n in &mesh_arc.normals { for c in n { bin.extend_from_slice(&c.to_le_bytes()); } }
                let norm_bv = buffer_views.len();
                buffer_views.push(json!({ "buffer": 0, "byteOffset": norm_off, "byteLength": bin.len() - norm_off, "target": 34962 }));
                let norm_acc = accessors.len();
                accessors.push(json!({ "bufferView": norm_bv, "componentType": 5126, "count": mesh_arc.normals.len(), "type": "VEC3" }));

                pad4(&mut bin, 0);
                let uv_off = bin.len();
                let uv_sc = if opts.target_engine == "roblox" {
                    engine.state.materials.get(&obj.material)
                        .filter(|md| !md.triplanar && !md.texture.as_ref().map(crate::textures::texture_needs_mesh_geo).unwrap_or(false))
                        .map(|md| md.uv_scale)
                        .unwrap_or([1.0, 1.0])
                } else {
                    [1.0, 1.0]
                };
                for uv in &mesh_arc.uvs {
                    bin.extend_from_slice(&(uv[0] * uv_sc[0]).to_le_bytes());
                    bin.extend_from_slice(&((1.0 - uv[1]) * uv_sc[1]).to_le_bytes());
                }
                let uv_bv = buffer_views.len();
                buffer_views.push(json!({ "buffer": 0, "byteOffset": uv_off, "byteLength": bin.len() - uv_off, "target": 34962 }));
                let uv_acc = accessors.len();
                accessors.push(json!({ "bufferView": uv_bv, "componentType": 5126, "count": mesh_arc.uvs.len(), "type": "VEC2" }));

                let tan_acc = if mesh_arc.uvs.len() == mesh_arc.positions.len() && mesh_arc.normals.len() == mesh_arc.positions.len() {
                    let tans = crate::mesh::compute_mesh_tangents(mesh_arc);
                    let mut tan_f = Vec::with_capacity(tans.len() * 4);
                    for t in &tans { tan_f.extend_from_slice(t); }
                    Some(push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &tan_f, "VEC4", tans.len(), None))
                } else { None };

                let col_acc = if mesh_arc.colors.len() == mesh_arc.positions.len() {
                    let mut col_f = Vec::with_capacity(mesh_arc.colors.len() * 4);
                    for c in &mesh_arc.colors { col_f.extend_from_slice(c); }
                    Some(push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &col_f, "VEC4", mesh_arc.colors.len(), None))
                } else { None };

                let (morph_targets, morph_names, morph_weights) = build_morphs(mesh_arc, None, &mut bin, &mut buffer_views, &mut accessors);
                let mut attrs = json!({ "POSITION": pos_acc, "NORMAL": norm_acc, "TEXCOORD_0": uv_acc });
                if let Some(ta) = tan_acc { attrs["TANGENT"] = json!(ta); }
                if let Some(ca) = col_acc { attrs["COLOR_0"] = json!(ca); }

                let mut prims: Vec<Value> = Vec::new();
                if !obj.face_mats.is_empty() {
                    let n_tri = mesh_arc.indices.len() / 3;
                    let mut tri_mats = vec![mat_idx; n_tri];
                    for (sel, mid) in &obj.face_mats {
                        if let Some(&fm_idx) = mat_index_map.get(mid) {
                            for ti in crate::mesh::select_triangles(mesh_arc, sel) {
                                if ti < n_tri { tri_mats[ti] = fm_idx; }
                            }
                        }
                    }
                    let mut by_mat: std::collections::BTreeMap<usize, Vec<u32>> = std::collections::BTreeMap::new();
                    for (ti, t) in mesh_arc.indices.chunks_exact(3).enumerate() {
                        by_mat.entry(tri_mats[ti]).or_default().extend_from_slice(t);
                    }
                    for (pm_idx, sub_indices) in by_mat {
                        if sub_indices.len() < 3 { continue; }
                        let sub_acc = push_index_accessor(&mut bin, &mut buffer_views, &mut accessors, &sub_indices, mesh_arc.positions.len());
                        let mut p = json!({ "attributes": attrs.clone(), "indices": sub_acc, "material": pm_idx });
                        if !morph_targets.is_empty() { p["targets"] = json!(morph_targets); }
                        prims.push(p);
                    }
                }
                if prims.is_empty() {
                    let idx_acc = push_index_accessor(&mut bin, &mut buffer_views, &mut accessors, &mesh_arc.indices, mesh_arc.positions.len());
                    let mut prim = json!({ "attributes": attrs, "indices": idx_acc, "material": mat_idx });
                    if !morph_targets.is_empty() { prim["targets"] = json!(morph_targets); }
                    prims.push(prim);
                }
                let new_idx = meshes_json.len();
                let mut mobj = json!({
                    "name": format!("{}_mesh", obj.id),
                    "primitives": prims
                });
                if !morph_names.is_empty() {
                    mobj["weights"] = json!(morph_weights);
                    mobj["extras"] = json!({ "targetNames": morph_names });
                }
                meshes_json.push(mobj);
                if can_inst {
                    mesh_instance_map.insert(inst_key, new_idx);
                }
                new_idx
            };

            let node_idx = nodes_json.len();
            // If rigidly attached to a bone, parent under that joint node with local TRS!
            if let Some(ref attach) = obj.rig_attach {
                if let Some(&bone_node) = bone_node_map.get(attach) {
                    nodes_json.push(json!({
                        "name": node_name,
                        "mesh": mesh_idx,
                        "translation": obj.pos,
                        "rotation": euler_deg_to_quat(obj.rot),
                        "scale": obj.scale
                    }));
                    let ch = nodes_json[bone_node].get_mut("children").and_then(|v| v.as_array_mut());
                    if let Some(arr) = ch {
                        arr.push(json!(node_idx));
                    } else {
                        nodes_json[bone_node]["children"] = json!([node_idx]);
                    }
                    obj_node_map.insert(obj.id.clone(), node_idx);
                    if opts.target_engine == "unreal" {
                        if let Some(ref col) = obj.collider {
                            let prefix = match col.as_str() {
                                "box" | "hitbox" | "hurtbox" => "UBX",
                                "capsule" => "USP",
                                _ => "UCX",
                            };
                            let col_node = nodes_json.len();
                            nodes_json.push(json!({
                                "name": format!("{}_{}", prefix, obj.id),
                                "mesh": mesh_idx,
                                "translation": obj.pos,
                                "rotation": euler_deg_to_quat(obj.rot),
                                "scale": obj.scale
                            }));
                            if let Some(arr) = nodes_json[bone_node].get_mut("children").and_then(|v| v.as_array_mut()) {
                                arr.push(json!(col_node));
                            }
                        }
                    }
                    continue;
                }
            }
            if let Some(insts) = engine.state.instance_arrays.get(&obj.id) {
                if !insts.is_empty() {
                    let mut child_indices = Vec::with_capacity(insts.len());
                    nodes_json.push(json!({
                        "name": node_name,
                        "translation": obj.pos,
                        "rotation": euler_deg_to_quat(obj.rot),
                        "scale": obj.scale
                    }));
                    for (ii, inst) in insts.iter().enumerate() {
                        let cidx = nodes_json.len();
                        nodes_json.push(json!({
                            "name": format!("{}_{}", node_name, ii),
                            "mesh": mesh_idx,
                            "translation": inst.pos,
                            "rotation": euler_deg_to_quat(inst.rot),
                            "scale": inst.scale
                        }));
                        child_indices.push(cidx);
                    }
                    nodes_json[node_idx]["children"] = json!(child_indices);
                    obj_node_map.insert(obj.id.clone(), node_idx);
                    pending_obj_parents.push((node_idx, obj.parent.clone()));
                    continue;
                }
            }
            nodes_json.push(json!({
                "name": node_name,
                "mesh": mesh_idx,
                "translation": obj.pos,
                "rotation": euler_deg_to_quat(obj.rot),
                "scale": export_node_scale
            }));
            obj_node_map.insert(obj.id.clone(), node_idx);
            pending_obj_parents.push((node_idx, obj.parent.clone()));

            // Unreal Engine 5 official collision naming proxy (UBX_/UCX_/USP_<id>) using lightweight Convex Hull (not high-poly duplicate!)
            if opts.target_engine == "unreal" {
                if let Some(ref col) = obj.collider {
                    let prefix = match col.as_str() {
                        "box" | "hitbox" | "hurtbox" => "UBX",
                        "capsule" => "USP",
                        _ => "UCX",
                    };
                    let hull_mesh = crate::mesh::create_convex_hull_collider(mesh_arc);
                    let col_mesh_idx = if !hull_mesh.positions.is_empty() && !hull_mesh.indices.is_empty() {
                        let (mut mn, mut mx) = ([f32::MAX; 3], [f32::MIN; 3]);
                        for p in &hull_mesh.positions {
                            for k in 0..3 { mn[k] = mn[k].min(p[k]); mx[k] = mx[k].max(p[k]); }
                        }
                        let mut pflat = Vec::with_capacity(hull_mesh.positions.len() * 3);
                        for p in &hull_mesh.positions { pflat.extend_from_slice(p); }
                        let mut nflat = Vec::with_capacity(hull_mesh.normals.len() * 3);
                        for n in &hull_mesh.normals { nflat.extend_from_slice(n); }
                        let p_acc = push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &pflat, "VEC3", hull_mesh.positions.len(), Some((mn.to_vec(), mx.to_vec())));
                        let n_acc = push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &nflat, "VEC3", hull_mesh.normals.len(), None);
                        let i_acc = push_index_accessor(&mut bin, &mut buffer_views, &mut accessors, &hull_mesh.indices, hull_mesh.positions.len());
                        let mi = meshes_json.len();
                        meshes_json.push(json!({
                            "name": format!("{}_{}_hull", prefix, obj.id),
                            "primitives": [{ "attributes": { "POSITION": p_acc, "NORMAL": n_acc }, "indices": i_acc }]
                        }));
                        mi
                    } else {
                        mesh_idx
                    };
                    let col_node = nodes_json.len();
                    nodes_json.push(json!({
                        "name": format!("{}_{}", prefix, obj.id),
                        "mesh": col_mesh_idx,
                        "translation": obj.pos,
                        "rotation": euler_deg_to_quat(obj.rot),
                        "scale": obj.scale
                    }));
                    pending_obj_parents.push((col_node, obj.parent.clone()));
                }
            }
        }
    }

    // Wire non-rig object parent-child hierarchy cleanly into glTF node children
    for (node_idx, parent_opt) in pending_obj_parents {
        let attached = parent_opt
            .as_deref()
            .and_then(|p| obj_node_map.get(p).copied())
            .filter(|&pn| pn != node_idx);
        if let Some(pn) = attached {
            let ch = nodes_json[pn].get_mut("children").and_then(|v| v.as_array_mut());
            if let Some(arr) = ch {
                arr.push(json!(node_idx));
            } else {
                nodes_json[pn]["children"] = json!([node_idx]);
            }
        } else {
            scene_nodes.push(node_idx);
        }
    }

    build_glb_sockets_and_anims(
        engine, &mut bin, &mut buffer_views, &mut accessors, &mut nodes_json,
        &mut animations_json, &mut scene_nodes, &bone_node_map, &bone_base_pos, &obj_node_map,
    );
    let lights_json = build_glb_lights(engine, &mut nodes_json, &mut scene_nodes, &mut extensions_used);
    let mut gltf = json!({
        "asset": { "version": "2.0", "generator": "MeshForge 0.6 (Rust)" },
        "scene": 0,
        "scenes": [{ "nodes": scene_nodes }],
        "nodes": nodes_json,
        "meshes": meshes_json,
        "materials": materials_json,
        "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": buffer_views,
        "accessors": accessors
    });
    if !lights_json.is_empty() {
        gltf["extensions"] = json!({
            "KHR_lights_punctual": { "lights": lights_json }
        });
    }
    if !textures_json.is_empty() {
        gltf["textures"] = json!(textures_json);
        gltf["images"] = json!(images_json);
        if engine.state.materials.values().any(|m| m.texture.as_ref().map(|t| t.nearest).unwrap_or(false)) {
            gltf["samplers"] = json!([{ "magFilter": 9728, "minFilter": 9728, "wrapS": 10497, "wrapT": 10497 }]);
        }
    }
    if !skins_json.is_empty() {
        gltf["skins"] = json!(skins_json);
    }
    if !animations_json.is_empty() {
        gltf["animations"] = json!(animations_json);
    }
    if !extensions_used.is_empty() {
        let exts: Vec<&str> = extensions_used.into_iter().collect();
        gltf["extensionsUsed"] = json!(exts);
    }

    let mut json_bytes = serde_json::to_vec(&gltf).unwrap_or_default();
    pad4(&mut json_bytes, 0x20);

    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut glb = Vec::with_capacity(total_len);
    glb.extend_from_slice(&0x46546C67u32.to_le_bytes());
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total_len as u32).to_le_bytes());
    glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
    glb.extend_from_slice(&json_bytes);
    glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x004E4942u32.to_le_bytes());
    glb.extend_from_slice(&bin);
    glb
}

