use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};

use crate::math::{euler_deg_to_quat, Mat4};
use crate::scene::{MaterialDef, SceneEngine};
use crate::textures::{get_cached_texture_png, hex_to_rgb_f32};
use crate::vfx::render_vfx_preview_png;
use super::{pad4, push_f32_accessor, GlbExportOptions};

pub(super) fn build_glb_materials(
    engine: &SceneEngine,
    opts: &GlbExportOptions,
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    images_json: &mut Vec<Value>,
    textures_json: &mut Vec<Value>,
    materials_json: &mut Vec<Value>,
    extensions_used: &mut BTreeSet<&'static str>,
) -> HashMap<String, usize> {
    let mut mat_index_map: HashMap<String, usize> = HashMap::new();
    let cur_t = engine.state.timeline.time;

    let used_mats: std::collections::HashSet<&str> = engine
        .state
        .objects
        .iter()
        .filter(|o| o.visible)
        .map(|o| o.material.as_str())
        .collect();

    for (mat_id, mat) in &engine.state.materials {
        if !used_mats.is_empty() && !used_mats.contains(mat_id.as_str()) {
            continue;
        }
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
        let mut mat_exts = serde_json::Map::new();
        if mat.opacity < 0.99 || mat.blend != "opaque" || mat.vfx.is_some() || mat.transmission > 0.01 {
            mat_obj["alphaMode"] = json!("BLEND");
        }
        if mat.transmission > 0.01 {
            mat_exts.insert("KHR_materials_transmission".into(), json!({ "transmissionFactor": mat.transmission }));
            mat_exts.insert("KHR_materials_ior".into(), json!({ "ior": mat.ior }));
            extensions_used.insert("KHR_materials_transmission");
            extensions_used.insert("KHR_materials_ior");
        }
        if mat.clearcoat > 0.01 {
            mat_exts.insert(
                "KHR_materials_clearcoat".into(),
                json!({
                    "clearcoatFactor": mat.clearcoat.clamp(0.0, 1.0),
                    "clearcoatRoughnessFactor": (mat.roughness * 0.25).clamp(0.03, 0.4)
                }),
            );
            extensions_used.insert("KHR_materials_clearcoat");
        }
        if mat.shade.eq_ignore_ascii_case("unlit") {
            mat_exts.insert("KHR_materials_unlit".into(), json!({}));
            extensions_used.insert("KHR_materials_unlit");
        }
        if mat.emissive_intensity > 1.01 {
            mat_obj["emissiveFactor"] = json!([em[0], em[1], em[2]]);
            mat_exts.insert(
                "KHR_materials_emissive_strength".into(),
                json!({ "emissiveStrength": mat.emissive_intensity }),
            );
            extensions_used.insert("KHR_materials_emissive_strength");
        } else if mat.emissive_intensity > 0.01 {
            let s = mat.emissive_intensity.min(1.0);
            mat_obj["emissiveFactor"] = json!([em[0] * s, em[1] * s, em[2] * s]);
        }

        let has_uv_xform = (mat.uv_scale[0] - 1.0).abs() > 1e-4 || (mat.uv_scale[1] - 1.0).abs() > 1e-4;
        let mut make_tex_info = |tex_idx: usize, extra_scale: Option<f32>| -> Value {
            let mut info = json!({ "index": tex_idx });
            if let Some(sc) = extra_scale {
                info["scale"] = json!(sc);
            }
            if has_uv_xform {
                info["extensions"] = json!({
                    "KHR_texture_transform": { "scale": [mat.uv_scale[0], mat.uv_scale[1]] }
                });
                extensions_used.insert("KHR_texture_transform");
            }
            info
        };

        if opts.embed_textures {
            if let Some(ref vid) = mat.vfx {
                if let Some(stack) = engine.state.vfx_stacks.get(vid) {
                    let png_vfx = render_vfx_preview_png(stack, cur_t, 256);
                    pad4(bin, 0);
                    let bv_v = buffer_views.len();
                    let off_v = bin.len();
                    bin.extend_from_slice(&png_vfx);
                    buffer_views.push(json!({ "buffer": 0, "byteOffset": off_v, "byteLength": png_vfx.len() }));
                    let img_v = images_json.len();
                    images_json.push(json!({ "bufferView": bv_v, "mimeType": "image/png" }));
                    let tex_v = textures_json.len();
                    textures_json.push(json!({ "source": img_v }));
                    pbr["baseColorFactor"] = json!([1.0, 1.0, 1.0, 1.0]);
                    pbr["baseColorTexture"] = make_tex_info(tex_v, None);
                    mat_obj["emissiveFactor"] = json!([1.0, 1.0, 1.0]);
                    mat_obj["emissiveTexture"] = make_tex_info(tex_v, None);
                }
            } else if let Some(ref recipe) = mat.texture {
                let png_albedo = get_cached_texture_png(recipe, "albedo");
                pad4(bin, 0);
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
                pbr["baseColorTexture"] = make_tex_info(tex_a, None);

                let maps = crate::textures::get_cached_texture_maps(recipe);
                if maps.emissive.is_some() {
                    let png_e = get_cached_texture_png(recipe, "emissive");
                    pad4(bin, 0);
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
                    mat_obj["emissiveTexture"] = make_tex_info(tex_e, None);
                }

                // Embed glTF metallicRoughnessTexture (G=Roughness, B=Metallic) so PBR roughness maps survive export!
                {
                    let n_px = (maps.width * maps.height) as usize;
                    let m_u8 = (mat.metallic.clamp(0.0, 1.0) * 255.0).round() as u8;
                    let mut mr_rgba = vec![255u8; n_px * 4];
                    for pi in 0..n_px {
                        let rv = maps.roughness_u8(pi);
                        mr_rgba[pi * 4] = 255;     // R = AO
                        mr_rgba[pi * 4 + 1] = rv;  // G = Roughness
                        mr_rgba[pi * 4 + 2] = m_u8;// B = Metallic
                        mr_rgba[pi * 4 + 3] = 255;
                    }
                    let png_mr = crate::textures::encode_png(maps.width, maps.height, &mr_rgba);
                    pad4(bin, 0);
                    let bv_mr = buffer_views.len();
                    let off_mr = bin.len();
                    bin.extend_from_slice(&png_mr);
                    buffer_views.push(json!({ "buffer": 0, "byteOffset": off_mr, "byteLength": png_mr.len() }));
                    let img_mr = images_json.len();
                    images_json.push(json!({ "bufferView": bv_mr, "mimeType": "image/png" }));
                    let tex_mr = textures_json.len();
                    textures_json.push(json!({ "source": img_mr }));
                    pbr["metallicFactor"] = json!(1.0);
                    pbr["roughnessFactor"] = json!(1.0);
                    pbr["metallicRoughnessTexture"] = make_tex_info(tex_mr, None);
                }

                if recipe.bump > 0.01 {
                    let png_n = get_cached_texture_png(recipe, "normal");
                    pad4(bin, 0);
                    let bv_n = buffer_views.len();
                    let off_n = bin.len();
                    bin.extend_from_slice(&png_n);
                    buffer_views.push(json!({ "buffer": 0, "byteOffset": off_n, "byteLength": png_n.len() }));
                    let img_n = images_json.len();
                    images_json.push(json!({ "bufferView": bv_n, "mimeType": "image/png" }));
                    let tex_n = textures_json.len();
                    textures_json.push(json!({ "source": img_n }));
                    mat_obj["normalTexture"] = make_tex_info(tex_n, Some(recipe.bump.min(2.0)));
                }
            }
        }

        if !mat_exts.is_empty() {
            mat_obj["extensions"] = Value::Object(mat_exts);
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

    mat_index_map
}

pub(super) fn build_glb_skeletons(
    engine: &SceneEngine,
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    nodes_json: &mut Vec<Value>,
    skins_json: &mut Vec<Value>,
    scene_nodes: &mut Vec<usize>,
) -> (HashMap<String, usize>, HashMap<String, usize>, HashMap<String, [f32; 3]>) {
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
            let use_raw_name = engine.state.rigs.len() == 1
                || b.name.starts_with("mixamorig:")
                || matches!(b.name.as_str(), "HumanoidRootPart" | "LowerTorso" | "UpperTorso" | "Head");
            let jname = if use_raw_name { b.name.clone() } else { format!("{}_{}", rid, b.name) };
            let mut jnode = json!({
                "name": jname,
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

        let ibm_acc = push_f32_accessor(bin, buffer_views, accessors, &ibm_data, "MAT4", rig.bones.len(), None);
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

    (rig_skin_map, bone_node_map, bone_base_pos)
}

pub(super) fn build_glb_sockets_and_anims(
    engine: &SceneEngine,
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    nodes_json: &mut Vec<Value>,
    animations_json: &mut Vec<Value>,
    scene_nodes: &mut Vec<usize>,
    bone_node_map: &HashMap<String, usize>,
    bone_base_pos: &HashMap<String, [f32; 3]>,
    obj_node_map: &HashMap<String, usize>,
) {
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

    // Export glTF 2.0 Keyframe Animations (baked splines/easings + hemisphere-aligned quats + AnimEvents!)
    let bake_fps = engine.state.timeline.fps.clamp(15.0, 60.0);
    for (cname, clip) in &engine.state.clips {
        let mut samplers: Vec<Value> = Vec::new();
        let mut channels: Vec<Value> = Vec::new();
        for tr in &clip.tracks {
            if tr.keys.is_empty() || !matches!(tr.prop.as_str(), "pos" | "rot" | "scale") { continue; }
            let is_bone = tr.target.contains(':');
            let Some(&node_idx) = (if is_bone { bone_node_map.get(&tr.target) } else { obj_node_map.get(&tr.target) }) else {
                continue;
            };
            let all_step = tr.keys.iter().all(|k| k.ease.eq_ignore_ascii_case("step"));
            let all_linear = tr.keys.iter().all(|k| k.ease.eq_ignore_ascii_case("linear"));
            let has_hitstops = !clip.hitstops.is_empty();
            let t_start = tr.keys.first().map(|k| k.time).unwrap_or(0.0);
            let t_end = tr.keys.last().map(|k| k.time).unwrap_or(0.0);

            let (times, vals): (Vec<f32>, Vec<[f32; 3]>) = if tr.keys.len() >= 2 && (has_hitstops || (!all_step && !all_linear)) && (t_end - t_start) > 1e-3 {
                let steps = (((t_end - t_start) * bake_fps).ceil() as usize).clamp(2, 240);
                let mut ts = Vec::with_capacity(steps + 1);
                let mut vs = Vec::with_capacity(steps + 1);
                for s in 0..=steps {
                    let t = t_start + (t_end - t_start) * (s as f32 / steps as f32);
                    let rt = clip.remap_time(t);
                    ts.push(t);
                    vs.push(tr.sample(rt));
                }
                (ts, vs)
            } else {
                (tr.keys.iter().map(|k| k.time).collect(), tr.keys.iter().map(|k| k.value).collect())
            };

            let t_min = times.first().copied().unwrap_or(0.0);
            let t_max = times.last().copied().unwrap_or(0.0);
            let in_acc = push_f32_accessor(bin, buffer_views, accessors, &times, "SCALAR", times.len(), Some((vec![t_min], vec![t_max])));

            let (path, out_acc) = match tr.prop.as_str() {
                "rot" => {
                    let mut qdata = Vec::with_capacity(times.len() * 4);
                    let mut prev_q: Option<[f32; 4]> = None;
                    for &tm in &times {
                        let mut q = tr.sample_quat(clip.remap_time(tm));
                        if let Some(pq) = prev_q {
                            let dot = pq[0]*q[0] + pq[1]*q[1] + pq[2]*q[2] + pq[3]*q[3];
                            if dot < 0.0 { q = [-q[0], -q[1], -q[2], -q[3]]; }
                        }
                        prev_q = Some(q);
                        qdata.extend_from_slice(&q);
                    }
                    ("rotation", push_f32_accessor(bin, buffer_views, accessors, &qdata, "VEC4", times.len(), None))
                }
                "scale" => {
                    let mut vdata = Vec::with_capacity(vals.len() * 3);
                    for v in &vals { vdata.extend_from_slice(v); }
                    ("scale", push_f32_accessor(bin, buffer_views, accessors, &vdata, "VEC3", vals.len(), None))
                }
                "pos" => {
                    let base = if is_bone { bone_base_pos.get(&tr.target).copied().unwrap_or([0.0; 3]) } else { [0.0; 3] };
                    let mut vdata = Vec::with_capacity(vals.len() * 3);
                    for v in &vals {
                        vdata.push(base[0] + v[0]);
                        vdata.push(base[1] + v[1]);
                        vdata.push(base[2] + v[2]);
                    }
                    ("translation", push_f32_accessor(bin, buffer_views, accessors, &vdata, "VEC3", vals.len(), None))
                }
                _ => continue,
            };
            let smp_idx = samplers.len();
            let interp = if all_step { "STEP" } else { "LINEAR" };
            samplers.push(json!({ "input": in_acc, "interpolation": interp, "output": out_acc }));
            channels.push(json!({ "sampler": smp_idx, "target": { "node": node_idx, "path": path } }));
        }
        // Export animated Morph Target weights channels (`key <obj> morph:<name> <t> <w>`)
        for obj in &engine.state.objects {
            if obj.morphs.is_empty() { continue; }
            let Some(&node_idx) = obj_node_map.get(&obj.id) else { continue; };
            let m_tracks: Vec<(usize, &crate::anim::AnimTrack)> = obj
                .morphs
                .iter()
                .enumerate()
                .filter_map(|(mi, mp)| {
                    let pname = format!("morph:{}", mp.name);
                    clip.tracks.iter().find(|tr| tr.target == obj.id && tr.prop == pname).map(|tr| (mi, tr))
                })
                .collect();
            if m_tracks.is_empty() { continue; }
            let t_start = m_tracks.iter().filter_map(|(_, tr)| tr.keys.first().map(|k| k.time)).fold(f32::MAX, f32::min);
            let t_end = m_tracks.iter().filter_map(|(_, tr)| tr.keys.last().map(|k| k.time)).fold(0.0f32, f32::max);
            let steps = (((t_end - t_start).max(0.05) * bake_fps).ceil() as usize).clamp(2, 180);
            let mut times = Vec::with_capacity(steps + 1);
            let mut weights_flat = Vec::with_capacity((steps + 1) * obj.morphs.len());
            for s in 0..=steps {
                let t = t_start + (t_end - t_start) * (s as f32 / steps as f32);
                let te = clip.remap_time(t);
                times.push(t);
                let mut row = vec![0.0f32; obj.morphs.len()];
                for &(mi, tr) in &m_tracks {
                    row[mi] = tr.sample(te)[0];
                }
                weights_flat.extend_from_slice(&row);
            }
            let in_acc = push_f32_accessor(bin, buffer_views, accessors, &times, "SCALAR", times.len(), Some((vec![t_start], vec![t_end])));
            let out_acc = push_f32_accessor(bin, buffer_views, accessors, &weights_flat, "SCALAR", weights_flat.len(), None);
            let smp_idx = samplers.len();
            samplers.push(json!({ "input": in_acc, "interpolation": "LINEAR", "output": out_acc }));
            channels.push(json!({ "sampler": smp_idx, "target": { "node": node_idx, "path": "weights" } }));
        }
        if !channels.is_empty() {
            let mut aobj = json!({ "name": cname, "samplers": samplers, "channels": channels });
            if !clip.events.is_empty() {
                aobj["extras"] = json!({ "events": clip.events });
            }
            animations_json.push(aobj);
        }
    }

    pad4(bin, 0);

}
