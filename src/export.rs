use serde_json::{json, Value};
use std::collections::HashMap;

use crate::lod::{decimate_mesh, decimate_to_budget};
use crate::math::{euler_deg_to_quat, Mat4, Vec3};
use crate::mesh::compute_morph_deltas;
use crate::rig::compute_auto_skin_weights;
use crate::scene::{MaterialDef, SceneEngine};
use crate::textures::{get_cached_texture_png, hex_to_rgb_f32};
use crate::vfx::render_vfx_preview_png;

#[derive(Clone, Debug)]
pub struct GlbExportOptions {
    pub target_engine: String, // "generic" | "godot" | "unreal" | "roblox"
    pub lod_ratio: f32,        // 1.0 = full LOD0, 0.5 = LOD1, 0.25 = LOD2
    pub max_tris: usize,       // 0 = unlimited; e.g. 18000 for Roblox Studio
}

impl Default for GlbExportOptions {
    fn default() -> Self {
        Self {
            target_engine: "generic".into(),
            lod_ratio: 1.0,
            max_tris: 0,
        }
    }
}

pub fn export_obj(engine: &SceneEngine) -> String {
    let mut out = String::from("# Exported by MeshForge (Rust)\n");
    let built = engine.build_all_meshes();
    let mut v_off = 1usize;

    for (obj, mesh_arc, wm) in built {
        let mut mesh = (*mesh_arc).clone();
        mesh.transform(wm);
        out.push_str(&format!("\no {}\nusemtl {}\n", obj.id, obj.material));
        for p in &mesh.positions {
            out.push_str(&format!("v {:.5} {:.5} {:.5}\n", p[0], p[1], p[2]));
        }
        for uv in &mesh.uvs {
            out.push_str(&format!("vt {:.5} {:.5}\n", uv[0], uv[1]));
        }
        for n in &mesh.normals {
            out.push_str(&format!("vn {:.5} {:.5} {:.5}\n", n[0], n[1], n[2]));
        }
        for tri in mesh.indices.chunks_exact(3) {
            let a = tri[0] as usize + v_off;
            let b = tri[1] as usize + v_off;
            let c = tri[2] as usize + v_off;
            out.push_str(&format!("f {}/{}/{} {}/{}/{} {}/{}/{}\n", a, a, a, b, b, b, c, c, c));
        }
        v_off += mesh.positions.len();
    }
    out
}

pub fn export_stl(engine: &SceneEngine) -> Vec<u8> {
    let built = engine.build_all_meshes();
    let mut tris = Vec::new();
    for (_, mesh_arc, wm) in built {
        let mut mesh = (*mesh_arc).clone();
        mesh.transform(wm);
        for t in mesh.indices.chunks_exact(3) {
            let p0 = Vec3::from_arr(mesh.positions[t[0] as usize]);
            let p1 = Vec3::from_arr(mesh.positions[t[1] as usize]);
            let p2 = Vec3::from_arr(mesh.positions[t[2] as usize]);
            let n = (p1 - p0).cross(p2 - p0).norm();
            tris.push((n, p0, p1, p2));
        }
    }

    let mut out = Vec::with_capacity(84 + tris.len() * 50);
    let mut header = [0u8; 80];
    let tag = b"MeshForge Binary STL";
    header[..tag.len()].copy_from_slice(tag);
    out.extend_from_slice(&header);
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());

    for (n, p0, p1, p2) in tris {
        for v in [n, p0, p1, p2] {
            out.extend_from_slice(&v.x.to_le_bytes());
            out.extend_from_slice(&v.y.to_le_bytes());
            out.extend_from_slice(&v.z.to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

fn pad4(buf: &mut Vec<u8>, byte: u8) {
    while buf.len() % 4 != 0 {
        buf.push(byte);
    }
}

fn push_f32_accessor(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    data: &[f32],
    acc_type: &str,
    count: usize,
    min_max: Option<(Vec<f32>, Vec<f32>)>,
) -> usize {
    pad4(bin, 0);
    let off = bin.len();
    for &f in data {
        bin.extend_from_slice(&f.to_le_bytes());
    }
    let bv = buffer_views.len();
    buffer_views.push(json!({ "buffer": 0, "byteOffset": off, "byteLength": bin.len() - off }));
    let acc = accessors.len();
    let mut obj = json!({ "bufferView": bv, "componentType": 5126, "count": count, "type": acc_type });
    if let Some((mn, mx)) = min_max {
        obj["min"] = json!(mn);
        obj["max"] = json!(mx);
    }
    accessors.push(obj);
    acc
}

// Genuine glTF 2.0 Binary (.glb) exporter with:
// - Mesh Instancing + PBR Textures + Embedded VFX Emissive/Alpha Textures
// - Full Skeleton Hierarchy (`skins`, `JOINTS_0`, `WEIGHTS_0`, `inverseBindMatrices`)
// - Keyframe `animations` (object TRS + bone quaternion rotations & translations)
pub fn export_glb(engine: &SceneEngine) -> Vec<u8> {
    export_glb_ex(engine, &GlbExportOptions::default())
}

// Genuine glTF 2.0 Binary (.glb) exporter with:
// - Mesh Instancing + PBR/VFX Textures + Auto-LOD / Roblox 20k-tri Budget Guard
// - Full Skeleton Hierarchy (`skins`, `JOINTS_0`, `WEIGHTS_0`, `inverseBindMatrices`)
// - Morph Targets / Blendshapes (`targets`, `weights`, `extras.targetNames`)
// - Engine-Specific Colliders (Godot `-col`/`-convcol`/`-colonly`/`-navmesh`, UE5 `UBX_`/`UCX_`/`USP_`)
// - Empty Socket Nodes + Keyframe `animations` (object TRS + bone quaternions)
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

    let mut mat_index_map: HashMap<String, usize> = HashMap::new();
    let cur_t = engine.state.timeline.time;

    for (mat_id, mat) in &engine.state.materials {
        let idx = materials_json.len();
        mat_index_map.insert(mat_id.clone(), idx);

        let col = hex_to_rgb_f32(&mat.color);
        let em = hex_to_rgb_f32(&mat.emissive);
        let mut pbr = json!({
            "baseColorFactor": [col[0], col[1], col[2], mat.opacity],
            "metallicFactor": mat.metallic,
            "roughnessFactor": mat.roughness
        });

        let mut mat_obj = json!({ "name": mat.id, "doubleSided": true });
        if mat.opacity < 0.99 || mat.blend != "opaque" || mat.vfx.is_some() || mat.transmission > 0.01 {
            mat_obj["alphaMode"] = json!("BLEND");
        }
        if mat.transmission > 0.01 {
            mat_obj["extensions"] = json!({
                "KHR_materials_transmission": { "transmissionFactor": mat.transmission },
                "KHR_materials_ior": { "ior": mat.ior }
            });
        }
        if mat.emissive_intensity > 0.01 {
            let s = mat.emissive_intensity.min(1.0);
            mat_obj["emissiveFactor"] = json!([em[0] * s, em[1] * s, em[2] * s]);
        }

        if let Some(ref vid) = mat.vfx {
            if let Some(stack) = engine.state.vfx_stacks.get(vid) {
                let png_vfx = render_vfx_preview_png(stack, cur_t, 256);
                pad4(&mut bin, 0);
                let bv_v = buffer_views.len();
                let off_v = bin.len();
                bin.extend_from_slice(&png_vfx);
                buffer_views.push(json!({ "buffer": 0, "byteOffset": off_v, "byteLength": png_vfx.len() }));
                let img_v = images_json.len();
                images_json.push(json!({ "bufferView": bv_v, "mimeType": "image/png" }));
                let tex_v = textures_json.len();
                textures_json.push(json!({ "source": img_v }));
                pbr["baseColorFactor"] = json!([1.0, 1.0, 1.0, 1.0]);
                pbr["baseColorTexture"] = json!({ "index": tex_v });
                mat_obj["emissiveFactor"] = json!([1.0, 1.0, 1.0]);
                mat_obj["emissiveTexture"] = json!({ "index": tex_v });
            }
        } else if let Some(ref recipe) = mat.texture {
            let png_albedo = get_cached_texture_png(recipe, "albedo");
            pad4(&mut bin, 0);
            let bv_a = buffer_views.len();
            let off_a = bin.len();
            bin.extend_from_slice(&png_albedo);
            buffer_views.push(json!({ "buffer": 0, "byteOffset": off_a, "byteLength": png_albedo.len() }));
            let img_a = images_json.len();
            images_json.push(json!({ "bufferView": bv_a, "mimeType": "image/png" }));
            let tex_a = textures_json.len();
            let mut tex_obj = json!({ "source": img_a });
            if recipe.nearest {
                tex_obj["sampler"] = json!(0);
            }
            textures_json.push(tex_obj);
            pbr["baseColorFactor"] = json!([1.0, 1.0, 1.0, mat.opacity]);
            pbr["baseColorTexture"] = json!({ "index": tex_a });

            let maps = crate::textures::get_cached_texture_maps(recipe);
            if maps.emissive.is_some() {
                let png_e = get_cached_texture_png(recipe, "emissive");
                pad4(&mut bin, 0);
                let bv_e = buffer_views.len();
                let off_e = bin.len();
                bin.extend_from_slice(&png_e);
                buffer_views.push(json!({ "buffer": 0, "byteOffset": off_e, "byteLength": png_e.len() }));
                let img_e = images_json.len();
                images_json.push(json!({ "bufferView": bv_e, "mimeType": "image/png" }));
                let tex_e = textures_json.len();
                let mut em_tex_obj = json!({ "source": img_e });
                if recipe.nearest { em_tex_obj["sampler"] = json!(0); }
                textures_json.push(em_tex_obj);
                mat_obj["emissiveFactor"] = json!([1.0, 1.0, 1.0]);
                mat_obj["emissiveTexture"] = json!({ "index": tex_e });
            }

            if recipe.bump > 0.01 {
                let png_n = get_cached_texture_png(recipe, "normal");
                pad4(&mut bin, 0);
                let bv_n = buffer_views.len();
                let off_n = bin.len();
                bin.extend_from_slice(&png_n);
                buffer_views.push(json!({ "buffer": 0, "byteOffset": off_n, "byteLength": png_n.len() }));
                let img_n = images_json.len();
                images_json.push(json!({ "bufferView": bv_n, "mimeType": "image/png" }));
                let tex_n = textures_json.len();
                textures_json.push(json!({ "source": img_n }));
                mat_obj["normalTexture"] = json!({ "index": tex_n, "scale": recipe.bump.min(2.0) });
            }
        }

        mat_obj["pbrMetallicRoughness"] = pbr;
        materials_json.push(mat_obj);
    }

    if materials_json.is_empty() {
        let def = MaterialDef::default_mat("default");
        mat_index_map.insert("default".into(), 0);
        materials_json.push(json!({
            "name": def.id,
            "pbrMetallicRoughness": { "baseColorFactor": [0.72, 0.75, 0.8, 1.0], "metallicFactor": 0.1, "roughnessFactor": 0.55 }
        }));
    }

    let mut scene_nodes: Vec<usize> = Vec::new();
    // Export skeletons first so joint nodes exist for skins, rigid attachments, and animations
    let mut rig_skin_map: HashMap<String, usize> = HashMap::new();
    let mut bone_node_map: HashMap<String, usize> = HashMap::new(); // "rigId:boneName" -> glTF node index
    let mut bone_base_pos: HashMap<String, [f32; 3]> = HashMap::new();

    for (rid, rig) in &engine.state.rigs {
        if rig.bones.is_empty() { continue; }
        let base_node = nodes_json.len();
        let mut joint_indices = Vec::new();
        let mut ibm_data: Vec<f32> = Vec::with_capacity(rig.bones.len() * 16);
        let bone_idx_by_name: HashMap<&str, usize> = rig.bones.iter().enumerate().map(|(i, b)| (b.name.as_str(), i)).collect();

        // Precompute child lists per bone
        let mut children_map: Vec<Vec<usize>> = vec![Vec::new(); rig.bones.len()];
        let mut root_bones: Vec<usize> = Vec::new();
        for (i, b) in rig.bones.iter().enumerate() {
            if let Some(pi) = b.parent.as_deref().and_then(|pn| bone_idx_by_name.get(pn).copied()) {
                children_map[pi].push(base_node + i);
            } else {
                root_bones.push(base_node + i);
            }
        }

        for (i, b) in rig.bones.iter().enumerate() {
            let nidx = base_node + i;
            joint_indices.push(nidx);
            let local_base = if let Some(pi) = b.parent.as_deref().and_then(|pn| bone_idx_by_name.get(pn).copied()) {
                let ph = rig.bones[pi].head;
                [b.head[0] - ph[0], b.head[1] - ph[1], b.head[2] - ph[2]]
            } else {
                b.head
            };
            let key = format!("{}:{}", rid, b.name);
            bone_node_map.insert(key.clone(), nidx);
            bone_base_pos.insert(key, local_base);

            let trans = [local_base[0] + b.pos_offset[0], local_base[1] + b.pos_offset[1], local_base[2] + b.pos_offset[2]];
            let rot_q = euler_deg_to_quat(b.rot);
            let mut jnode = json!({
                "name": format!("{}_{}", rid, b.name),
                "translation": trans,
                "rotation": rot_q
            });
            if !children_map[i].is_empty() {
                jnode["children"] = json!(children_map[i]);
            }
            nodes_json.push(jnode);

            let ibm = Mat4::from_translation([-b.head[0], -b.head[1], -b.head[2]]);
            ibm_data.extend_from_slice(&ibm.m);
        }

        let ibm_acc = push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &ibm_data, "MAT4", rig.bones.len(), None);
        let skin_idx = skins_json.len();
        let mut skin_obj = json!({
            "name": rid,
            "inverseBindMatrices": ibm_acc,
            "joints": joint_indices
        });
        if let Some(&root_n) = root_bones.first() {
            skin_obj["skeleton"] = json!(root_n);
        }
        skins_json.push(skin_obj);
        rig_skin_map.insert(rid.clone(), skin_idx);
        for rn in root_bones {
            scene_nodes.push(rn);
        }
    }

    // Export Meshes & Object Nodes (skinned meshes include JOINTS_0 + WEIGHTS_0, morph targets, and engine colliders!)
    let mut mesh_instance_map: HashMap<(u64, usize), usize> = HashMap::new();
    let mut obj_node_map: HashMap<String, usize> = HashMap::new();

    for obj in &engine.state.objects {
        if !obj.visible { continue; }
        let raw_mesh = engine.get_object_mesh(obj);
        if raw_mesh.positions.is_empty() || raw_mesh.indices.is_empty() { continue; }
        let mut proc_mesh = (*raw_mesh).clone();
        if opts.lod_ratio < 0.99 {
            proc_mesh = decimate_mesh(&proc_mesh, opts.lod_ratio);
        }
        if opts.max_tris > 0 {
            proc_mesh = decimate_to_budget(&proc_mesh, opts.max_tris);
        }
        let mesh_arc = &proc_mesh;
        let mat_idx = *mat_index_map.get(&obj.material).unwrap_or(&0);
        let bound_rig = engine.find_rig_for_obj(&obj.id);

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

        // Helper closure to build glTF Morph Targets (`primitives[].targets`)
        let build_morphs = |m_ref: &crate::mesh::Mesh,
                            bin: &mut Vec<u8>,
                            bvs: &mut Vec<Value>,
                            accs: &mut Vec<Value>|
         -> (Vec<Value>, Vec<String>) {
            let mut targets = Vec::new();
            let mut names = Vec::new();
            for mp in &obj.morphs {
                let deltas = compute_morph_deltas(m_ref, &mp.kind, mp.amount);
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
            }
            (targets, names)
        };

        if let Some(rig) = bound_rig {
            // Skinned mesh: bake rest_world_matrix into vertices so bind space == rig world space!
            let rest_wm = engine.rest_world_matrix(&obj.id);
            let sw = compute_auto_skin_weights(mesh_arc, rest_wm, rig);
            let mut m_world = mesh_arc.clone();
            m_world.transform(rest_wm);
            let (mn, mx) = m_world.bounds();

            let mut pos_f = Vec::with_capacity(m_world.positions.len() * 3);
            for p in &m_world.positions { pos_f.extend_from_slice(p); }
            let pos_acc = push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &pos_f, "VEC3", m_world.positions.len(), Some((vec![mn.x, mn.y, mn.z], vec![mx.x, mx.y, mx.z])));

            let mut norm_f = Vec::with_capacity(m_world.normals.len() * 3);
            for n in &m_world.normals { norm_f.extend_from_slice(n); }
            let norm_acc = push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &norm_f, "VEC3", m_world.normals.len(), None);

            let mut uv_f = Vec::with_capacity(m_world.uvs.len() * 2);
            for uv in &m_world.uvs { uv_f.extend_from_slice(uv); }
            let uv_acc = push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &uv_f, "VEC2", m_world.uvs.len(), None);

            pad4(&mut bin, 0);
            let j_off = bin.len();
            for js in &sw.joints {
                for &j in js { bin.extend_from_slice(&j.to_le_bytes()); }
            }
            let j_bv = buffer_views.len();
            buffer_views.push(json!({ "buffer": 0, "byteOffset": j_off, "byteLength": bin.len() - j_off, "target": 34962 }));
            let j_acc = accessors.len();
            accessors.push(json!({ "bufferView": j_bv, "componentType": 5123, "count": sw.joints.len(), "type": "VEC4" }));

            let mut w_f = Vec::with_capacity(sw.weights.len() * 4);
            for ws in &sw.weights { w_f.extend_from_slice(ws); }
            let w_acc = push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &w_f, "VEC4", sw.weights.len(), None);

            pad4(&mut bin, 0);
            let idx_off = bin.len();
            for &ix in &m_world.indices { bin.extend_from_slice(&ix.to_le_bytes()); }
            let idx_bv = buffer_views.len();
            buffer_views.push(json!({ "buffer": 0, "byteOffset": idx_off, "byteLength": bin.len() - idx_off, "target": 34963 }));
            let idx_acc = accessors.len();
            accessors.push(json!({ "bufferView": idx_bv, "componentType": 5125, "count": m_world.indices.len(), "type": "SCALAR" }));

            let (morph_targets, morph_names) = build_morphs(&m_world, &mut bin, &mut buffer_views, &mut accessors);
            let mut prim = json!({
                "attributes": {
                    "POSITION": pos_acc, "NORMAL": norm_acc, "TEXCOORD_0": uv_acc,
                    "JOINTS_0": j_acc, "WEIGHTS_0": w_acc
                },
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
                mobj["weights"] = json!(vec![0.0f32; morph_names.len()]);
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
            let can_inst = obj.morphs.is_empty() && opts.lod_ratio >= 0.99 && opts.max_tris == 0;
            let inst_key = (obj.mesh_cache_key(), mat_idx);
            let mesh_idx = if can_inst && mesh_instance_map.contains_key(&inst_key) {
                mesh_instance_map[&inst_key]
            } else {
                let (mn, mx) = mesh_arc.bounds();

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
                for uv in &mesh_arc.uvs {
                    bin.extend_from_slice(&uv[0].to_le_bytes());
                    bin.extend_from_slice(&uv[1].to_le_bytes());
                }
                let uv_bv = buffer_views.len();
                buffer_views.push(json!({ "buffer": 0, "byteOffset": uv_off, "byteLength": bin.len() - uv_off, "target": 34962 }));
                let uv_acc = accessors.len();
                accessors.push(json!({ "bufferView": uv_bv, "componentType": 5126, "count": mesh_arc.uvs.len(), "type": "VEC2" }));

                pad4(&mut bin, 0);
                let idx_off = bin.len();
                for &ix in &mesh_arc.indices { bin.extend_from_slice(&ix.to_le_bytes()); }
                let idx_bv = buffer_views.len();
                buffer_views.push(json!({ "buffer": 0, "byteOffset": idx_off, "byteLength": bin.len() - idx_off, "target": 34963 }));
                let idx_acc = accessors.len();
                accessors.push(json!({ "bufferView": idx_bv, "componentType": 5125, "count": mesh_arc.indices.len(), "type": "SCALAR" }));

                let (morph_targets, morph_names) = build_morphs(mesh_arc, &mut bin, &mut buffer_views, &mut accessors);
                let mut prim = json!({
                    "attributes": { "POSITION": pos_acc, "NORMAL": norm_acc, "TEXCOORD_0": uv_acc },
                    "indices": idx_acc,
                    "material": mat_idx
                });
                if !morph_targets.is_empty() {
                    prim["targets"] = json!(morph_targets);
                }
                let new_idx = meshes_json.len();
                let mut mobj = json!({
                    "name": format!("{}_mesh", obj.id),
                    "primitives": [prim]
                });
                if !morph_names.is_empty() {
                    mobj["weights"] = json!(vec![0.0f32; morph_names.len()]);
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
            nodes_json.push(json!({
                "name": node_name,
                "mesh": mesh_idx,
                "translation": obj.pos,
                "rotation": euler_deg_to_quat(obj.rot),
                "scale": obj.scale
            }));
            obj_node_map.insert(obj.id.clone(), node_idx);
            scene_nodes.push(node_idx);

            // Unreal Engine 5 official collision naming proxy (UBX_/UCX_/USP_<id>)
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
                    scene_nodes.push(col_node);
                }
            }
        }
    }

    // Export Socket / Attachment Empty Nodes (Godot Marker3D / UE5 Sockets / Roblox Attachments)
    for sk in &engine.state.sockets {
        let snode = nodes_json.len();
        nodes_json.push(json!({
            "name": sk.id,
            "translation": sk.pos,
            "rotation": euler_deg_to_quat(sk.rot)
        }));
        let parent_node = sk.parent.as_deref().and_then(|p| {
            bone_node_map.get(p).copied().or_else(|| obj_node_map.get(p).copied())
        });
        if let Some(pn) = parent_node {
            let ch = nodes_json[pn].get_mut("children").and_then(|v| v.as_array_mut());
            if let Some(arr) = ch { arr.push(json!(snode)); }
            else { nodes_json[pn]["children"] = json!([snode]); }
        } else {
            scene_nodes.push(snode);
        }
    }

    // Export glTF 2.0 Keyframe Animations (bone rotations/translations + object TRS!)
    for (cname, clip) in &engine.state.clips {
        let mut samplers: Vec<Value> = Vec::new();
        let mut channels: Vec<Value> = Vec::new();
        for tr in &clip.tracks {
            if tr.keys.is_empty() { continue; }
            let is_bone = tr.target.contains(':');
            let Some(&node_idx) = (if is_bone { bone_node_map.get(&tr.target) } else { obj_node_map.get(&tr.target) }) else {
                continue;
            };
            let times: Vec<f32> = tr.keys.iter().map(|k| k.time).collect();
            let t_min = times.first().copied().unwrap_or(0.0);
            let t_max = times.last().copied().unwrap_or(0.0);
            let in_acc = push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &times, "SCALAR", times.len(), Some((vec![t_min], vec![t_max])));

            let (path, out_acc) = match tr.prop.as_str() {
                "rot" => {
                    let mut qdata = Vec::with_capacity(tr.keys.len() * 4);
                    for k in &tr.keys {
                        let q = euler_deg_to_quat(k.value);
                        qdata.extend_from_slice(&q);
                    }
                    ("rotation", push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &qdata, "VEC4", tr.keys.len(), None))
                }
                "scale" => {
                    let mut vdata = Vec::with_capacity(tr.keys.len() * 3);
                    for k in &tr.keys { vdata.extend_from_slice(&k.value); }
                    ("scale", push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &vdata, "VEC3", tr.keys.len(), None))
                }
                _ => {
                    // "pos": for bones, add local rest offset so glTF translation is relative to parent joint!
                    let base = if is_bone { bone_base_pos.get(&tr.target).copied().unwrap_or([0.0; 3]) } else { [0.0; 3] };
                    let mut vdata = Vec::with_capacity(tr.keys.len() * 3);
                    for k in &tr.keys {
                        vdata.push(base[0] + k.value[0]);
                        vdata.push(base[1] + k.value[1]);
                        vdata.push(base[2] + k.value[2]);
                    }
                    ("translation", push_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &vdata, "VEC3", tr.keys.len(), None))
                }
            };
            let smp_idx = samplers.len();
            samplers.push(json!({ "input": in_acc, "interpolation": "LINEAR", "output": out_acc }));
            channels.push(json!({ "sampler": smp_idx, "target": { "node": node_idx, "path": path } }));
        }
        if !channels.is_empty() {
            animations_json.push(json!({ "name": cname, "samplers": samplers, "channels": channels }));
        }
    }

    pad4(&mut bin, 0);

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
    if engine.state.materials.values().any(|m| m.transmission > 0.01) {
        gltf["extensionsUsed"] = json!(["KHR_materials_transmission", "KHR_materials_ior"]);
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

// Binary mesh buffer for zero-overhead WebGL2 streaming (supports live 60 FPS GPU vertex skinning!)
pub fn pack_viewport_binary(engine: &SceneEngine) -> Vec<u8> {
    let visible: Vec<_> = engine.state.objects.iter().filter(|o| o.visible).collect();
    let mut out = Vec::with_capacity(64 * 1024);
    out.extend_from_slice(&(engine.state.version as u32).to_le_bytes());
    out.extend_from_slice(&(visible.len() as u32).to_le_bytes());

    for obj in visible {
        let mesh = engine.get_object_mesh(obj);
        let bound_rig = engine.find_rig_for_obj(&obj.id);
        let wm = if bound_rig.is_some() {
            engine.rest_world_matrix(&obj.id)
        } else {
            engine.rest_world_matrix(&obj.id)
        };
        let rig_name = bound_rig.map(|r| r.id.as_str()).unwrap_or("");

        let id_b = obj.id.as_bytes();
        let mat_b = obj.material.as_bytes();
        let rig_b = rig_name.as_bytes();
        out.extend_from_slice(&(id_b.len() as u32).to_le_bytes());
        out.extend_from_slice(id_b);
        out.extend_from_slice(&(mat_b.len() as u32).to_le_bytes());
        out.extend_from_slice(mat_b);
        out.extend_from_slice(&(rig_b.len() as u32).to_le_bytes());
        out.extend_from_slice(rig_b);
        pad4(&mut out, 0);

        for f in wm.m { out.extend_from_slice(&f.to_le_bytes()); }
        out.extend_from_slice(&(mesh.positions.len() as u32).to_le_bytes());
        out.extend_from_slice(&(mesh.indices.len() as u32).to_le_bytes());

        for p in &mesh.positions {
            out.extend_from_slice(&p[0].to_le_bytes());
            out.extend_from_slice(&p[1].to_le_bytes());
            out.extend_from_slice(&p[2].to_le_bytes());
        }
        for n in &mesh.normals {
            out.extend_from_slice(&n[0].to_le_bytes());
            out.extend_from_slice(&n[1].to_le_bytes());
            out.extend_from_slice(&n[2].to_le_bytes());
        }
        for uv in &mesh.uvs {
            out.extend_from_slice(&uv[0].to_le_bytes());
            out.extend_from_slice(&uv[1].to_le_bytes());
        }
        for &ix in &mesh.indices { out.extend_from_slice(&ix.to_le_bytes()); }

        if let Some(rig) = bound_rig {
            let sw = compute_auto_skin_weights(&mesh, wm, rig);
            for js in &sw.joints {
                for &j in js { out.push(j.min(31) as u8); }
            }
            for ws in &sw.weights {
                for &w in ws { out.extend_from_slice(&w.to_le_bytes()); }
            }
        }
    }
    out
}
