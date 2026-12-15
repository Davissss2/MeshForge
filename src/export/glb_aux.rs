use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::anim::AnimClip;
use crate::math::{euler_deg_to_quat, mat4_to_quat_trans, quat_from_two_vecs, quat_mul, Mat4, Vec3};
use crate::rig::{mat4_extract_scale, RigDef};
use crate::scene::{MaterialDef, SceneEngine};
use crate::textures::{get_cached_texture_png, hex_to_rgb_f32};
use crate::vfx::render_vfx_preview_png;
use super::{pad4, push_f32_accessor, GlbExportOptions};

fn parse_at_vec3(raw: &str) -> Option<Vec3> {
    let nums: Vec<f32> = raw.split(',').filter_map(|s| s.trim().parse::<f32>().ok()).collect();
    if nums.len() >= 3 { Some(Vec3::new(nums[0], nums[1], nums[2])) } else { None }
}

fn rig_uses_constraints(rig: &RigDef, clip: Option<&AnimClip>) -> bool {
    if !rig.ik_chains.is_empty() || !rig.springs.is_empty() || !rig.look_ats.is_empty() {
        return true;
    }
    if let Some(c) = clip {
        let ik_pref = format!("{}:ik:", rig.id);
        return c.tracks.iter().any(|tr| tr.target.starts_with(&ik_pref));
    }
    false
}

fn resolve_rig_look_targets(engine: &SceneEngine, rig: &RigDef, t: f32) -> HashMap<String, Vec3> {
    let mut look_targets = HashMap::new();
    for la in &rig.look_ats {
        if let Some(rest) = la.target.strip_prefix('@') {
            if let Some(v) = parse_at_vec3(rest) {
                look_targets.insert(la.target.clone(), v);
            }
        } else if let Some(wp) = engine.resolve_anchor_world_pos_at(&la.target, t) {
            look_targets.insert(la.target.clone(), wp);
        }
    }
    look_targets
}

pub(super) fn build_glb_lights(
    engine: &SceneEngine,
    nodes_json: &mut Vec<Value>,
    scene_nodes: &mut Vec<usize>,
    extensions_used: &mut BTreeSet<&'static str>,
) -> Vec<Value> {
    let mut lights_json: Vec<Value> = Vec::new();
    for l in &engine.state.lights {
        let ltype = match l.kind.to_lowercase().as_str() {
            "dir" | "directional" => "directional",
            "point" => "point",
            "spot" => "spot",
            _ => continue,
        };
        let rgb = hex_to_rgb_f32(&l.color);
        let light_idx = lights_json.len();
        let mut lobj = json!({
            "name": l.id,
            "type": ltype,
            "color": [rgb[0], rgb[1], rgb[2]],
            "intensity": l.intensity.max(0.0)
        });
        if ltype == "spot" {
            let outer = (l.angle * 0.5).clamp(1.0, 89.0).to_radians();
            let inner = (outer * 0.75).max(0.0);
            lobj["spot"] = json!({
                "innerConeAngle": inner,
                "outerConeAngle": outer
            });
        }
        lights_json.push(lobj);

        let mut lnode = json!({
            "name": format!("Light_{}", l.id),
            "translation": l.pos,
            "extensions": { "KHR_lights_punctual": { "light": light_idx } }
        });
        if ltype == "directional" || ltype == "spot" {
            let mut dir = Vec3::from_arr(l.target) - Vec3::from_arr(l.pos);
            if dir.len_sq() < 1e-6 {
                dir = Vec3::ZERO - Vec3::from_arr(l.pos);
            }
            if dir.len_sq() < 1e-6 {
                dir = Vec3::new(0.0, -1.0, 0.0);
            }
            let q = quat_from_two_vecs(Vec3::new(0.0, 0.0, -1.0), dir.norm());
            lnode["rotation"] = json!(q);
        }
        let nidx = nodes_json.len();
        nodes_json.push(lnode);
        scene_nodes.push(nidx);
    }
    if !lights_json.is_empty() {
        extensions_used.insert("KHR_lights_punctual");
    }
    lights_json
}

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
    let mut img_dedup: HashMap<(usize, u64), usize> = HashMap::new();
    let mut tex_dedup: HashMap<(usize, bool), usize> = HashMap::new();
    let cur_t = engine.state.timeline.time;

    let mut embed_tex_dedup = |png: &[u8],
                               nearest: bool,
                               bin: &mut Vec<u8>,
                               buffer_views: &mut Vec<Value>,
                               images_json: &mut Vec<Value>,
                               textures_json: &mut Vec<Value>|
     -> usize {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        png.hash(&mut h);
        let key = (png.len(), h.finish());
        let img_idx = if let Some(&existing) = img_dedup.get(&key) {
            existing
        } else {
            pad4(bin, 0);
            let bv = buffer_views.len();
            let off = bin.len();
            bin.extend_from_slice(png);
            buffer_views.push(json!({ "buffer": 0, "byteOffset": off, "byteLength": png.len() }));
            let id = images_json.len();
            images_json.push(json!({ "bufferView": bv, "mimeType": "image/png" }));
            img_dedup.insert(key, id);
            id
        };
        if let Some(&tidx) = tex_dedup.get(&(img_idx, nearest)) {
            return tidx;
        }
        let tidx = textures_json.len();
        let mut tex_obj = json!({ "source": img_idx });
        if nearest {
            tex_obj["sampler"] = json!(0);
        }
        textures_json.push(tex_obj);
        tex_dedup.insert((img_idx, nearest), tidx);
        tidx
    };

    let mut used_mats: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for o in engine.state.objects.iter().filter(|o| o.visible && !o.is_ref && !o.is_local_helper()) {
        used_mats.insert(o.material.as_str());
        for (_, fm) in &o.face_mats {
            used_mats.insert(fm.as_str());
        }
    }

    // Pre-collect per-material merged world meshes for accurate multi-part geo-mask & Roblox vertex-color baking
    let is_roblox = opts.target_engine == "roblox";
    let mut mat_merged_world: HashMap<String, crate::mesh::Mesh> = HashMap::new();
    let mut mat_has_vcolor: HashSet<String> = HashSet::new();
    if opts.embed_textures {
        for (o, m, wm) in engine.build_all_meshes() {
            if o.is_ref || m.positions.is_empty() { continue; }
            let needs_geo = engine.state.materials.get(&o.material)
                .and_then(|md| md.texture.as_ref())
                .map(crate::textures::texture_needs_mesh_geo)
                .unwrap_or(false);
            let has_vc = is_roblox && crate::mesh::has_nonwhite_vcolors(&m);
            if has_vc {
                mat_has_vcolor.insert(o.material.clone());
            }
            if needs_geo || has_vc {
                let mut wm_mesh = (*m).clone();
                wm_mesh.transform(wm);
                mat_merged_world.entry(o.material.clone()).or_default().merge(&wm_mesh);
            }
        }
    }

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

        let has_uv_xform = opts.target_engine != "roblox"
            && ((mat.uv_scale[0] - 1.0).abs() > 1e-4 || (mat.uv_scale[1] - 1.0).abs() > 1e-4);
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
                    let tex_v = embed_tex_dedup(&png_vfx, false, bin, buffer_views, images_json, textures_json);
                    pbr["baseColorFactor"] = json!([1.0, 1.0, 1.0, 1.0]);
                    pbr["baseColorTexture"] = make_tex_info(tex_v, None);
                    mat_obj["emissiveFactor"] = json!([1.0, 1.0, 1.0]);
                    mat_obj["emissiveTexture"] = make_tex_info(tex_v, None);
                }
            } else if let Some(ref recipe) = mat.texture {
                let geo_baked = if crate::textures::texture_needs_mesh_geo(recipe) {
                    mat_merged_world.get(mat_id).map(|merged| {
                        crate::textures::generate_texture_maps_for_mesh(recipe, merged, &Mat4::identity(), 512)
                    })
                } else {
                    None
                };
                let maps = geo_baked.unwrap_or_else(|| crate::textures::get_cached_texture_maps(recipe));
                let png_albedo = if crate::textures::texture_needs_mesh_geo(recipe) {
                    std::sync::Arc::new(crate::textures::encode_png(maps.width, maps.height, &maps.albedo))
                } else {
                    get_cached_texture_png(recipe, "albedo")
                };
                let tex_a = embed_tex_dedup(&png_albedo, recipe.nearest, bin, buffer_views, images_json, textures_json);
                pbr["baseColorFactor"] = json!([1.0, 1.0, 1.0, mat.opacity]);
                pbr["baseColorTexture"] = make_tex_info(tex_a, None);

                if let Some(ref em_buf) = maps.emissive {
                    let png_e = if crate::textures::texture_needs_mesh_geo(recipe) {
                        std::sync::Arc::new(crate::textures::encode_png(maps.width, maps.height, em_buf))
                    } else {
                        get_cached_texture_png(recipe, "emissive")
                    };
                    let tex_e = embed_tex_dedup(&png_e, recipe.nearest, bin, buffer_views, images_json, textures_json);
                    mat_obj["emissiveFactor"] = json!([1.0, 1.0, 1.0]);
                    mat_obj["emissiveTexture"] = make_tex_info(tex_e, None);
                }

                // Embed glTF metallicRoughnessTexture (G=Roughness, B=Per-Pixel Metallic) whenever roughness or metallic varies!
                {
                    let n_px = (maps.width * maps.height) as usize;
                    let m_u8 = (mat.metallic.clamp(0.0, 1.0) * 255.0).round() as u8;
                    let r0 = if n_px > 0 { maps.roughness_u8(0) } else { 180 };
                    let m0 = if n_px > 0 { maps.metallic_u8(0, m_u8) } else { m_u8 };
                    let mut varies = maps.metallic.is_some();
                    if !varies {
                        for pi in 1..n_px {
                            if (maps.roughness_u8(pi) as i32 - r0 as i32).abs() > 2
                                || (maps.metallic_u8(pi, m_u8) as i32 - m0 as i32).abs() > 2
                            {
                                varies = true;
                                break;
                            }
                        }
                    }
                    if varies {
                        let mut mr_rgba = vec![255u8; n_px * 4];
                        for pi in 0..n_px {
                            let rv = maps.roughness_u8(pi);
                            let mv = maps.metallic_u8(pi, m_u8);
                            mr_rgba[pi * 4] = 255;     // R = AO
                            mr_rgba[pi * 4 + 1] = rv;  // G = Roughness
                            mr_rgba[pi * 4 + 2] = mv;  // B = Per-Pixel Metallic
                            mr_rgba[pi * 4 + 3] = 255;
                        }
                        let png_mr = crate::textures::encode_png(maps.width, maps.height, &mr_rgba);
                        let tex_mr = embed_tex_dedup(&png_mr, false, bin, buffer_views, images_json, textures_json);
                        pbr["metallicFactor"] = json!(1.0);
                        pbr["roughnessFactor"] = json!(1.0);
                        pbr["metallicRoughnessTexture"] = make_tex_info(tex_mr, None);
                    }
                }

                if recipe.bump > 0.01 {
                    let png_n = if crate::textures::texture_needs_mesh_geo(recipe) {
                        std::sync::Arc::new(crate::textures::encode_png(maps.width, maps.height, &maps.normal))
                    } else {
                        get_cached_texture_png(recipe, "normal")
                    };
                    let tex_n = embed_tex_dedup(&png_n, false, bin, buffer_views, images_json, textures_json);
                    mat_obj["normalTexture"] = make_tex_info(tex_n, Some(recipe.bump.min(2.0)));
                }
            } else if is_roblox && mat_has_vcolor.contains(mat_id) {
                // Roblox 3D Importer drops glTF COLOR_0 vertex colors on skinned MeshParts -> bake into baseColorTexture PNG!
                if let Some(vc_mesh) = mat_merged_world.get(mat_id) {
                    let vc_rgba = crate::mesh::bake_mesh_vcolor_rgba(vc_mesh, col, 512);
                    let png_vc = crate::textures::encode_png(512, 512, &vc_rgba);
                    let tex_vc = embed_tex_dedup(&png_vc, false, bin, buffer_views, images_json, textures_json);
                    pbr["baseColorFactor"] = json!([1.0, 1.0, 1.0, mat.opacity]);
                    pbr["baseColorTexture"] = make_tex_info(tex_vc, None);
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

        // Precompute child lists per bone & optional static constrained pose when rig has IK/foot_lock/spring/look_at
        let mut children_map: Vec<Vec<usize>> = vec![Vec::new(); rig.bones.len()];
        let mut parent_idx: Vec<Option<usize>> = vec![None; rig.bones.len()];
        let mut root_bones: Vec<usize> = Vec::new();
        for (i, b) in rig.bones.iter().enumerate() {
            if let Some(pi) = b.parent.as_deref().and_then(|pn| bone_idx_by_name.get(pn).copied()) {
                children_map[pi].push(base_node + i);
                parent_idx[i] = Some(pi);
            } else {
                root_bones.push(base_node + i);
            }
        }

        let static_world_pose = if rig_uses_constraints(rig, None) {
            let look_targets = resolve_rig_look_targets(engine, rig, engine.state.timeline.time);
            Some(rig.compute_pose_matrices_with_targets(None, engine.state.timeline.time, &look_targets).0)
        } else {
            None
        };

        for (i, b) in rig.bones.iter().enumerate() {
            let nidx = base_node + i;
            joint_indices.push(nidx);
            let local_base = if let Some(pi) = parent_idx[i] {
                let ph = rig.bones[pi].head;
                [b.head[0] - ph[0], b.head[1] - ph[1], b.head[2] - ph[2]]
            } else {
                b.head
            };
            let key = format!("{}:{}", rid, b.name);
            bone_node_map.insert(key.clone(), nidx);
            bone_base_pos.insert(key, local_base);

            let (trans, rot_q, scl_opt) = if let Some(ref wp) = static_world_pose {
                let local_mat = if let Some(pi) = parent_idx[i] {
                    wp[pi].inverse().mul(wp[i])
                } else {
                    wp[i]
                };
                let (q, tr) = mat4_to_quat_trans(local_mat);
                let sc = mat4_extract_scale(local_mat);
                let has_sc = (sc[0] - 1.0).abs() > 1e-3 || (sc[1] - 1.0).abs() > 1e-3 || (sc[2] - 1.0).abs() > 1e-3;
                (tr, q, if has_sc { Some(sc) } else { None })
            } else {
                let tr = [local_base[0] + b.pos_offset[0], local_base[1] + b.pos_offset[1], local_base[2] + b.pos_offset[2]];
                let has_sc = (b.scale[0] - 1.0).abs() > 1e-3 || (b.scale[1] - 1.0).abs() > 1e-3 || (b.scale[2] - 1.0).abs() > 1e-3;
                (tr, euler_deg_to_quat(b.rot), if has_sc { Some(b.scale) } else { None })
            };
            let use_raw_name = engine.state.rigs.len() == 1
                || b.name.starts_with("mixamorig:")
                || matches!(b.name.as_str(), "HumanoidRootPart" | "LowerTorso" | "UpperTorso" | "Head");
            let jname = if use_raw_name { b.name.clone() } else { format!("{}_{}", rid, b.name) };
            let mut jnode = json!({
                "name": jname,
                "translation": trans,
                "rotation": rot_q
            });
            if let Some(sc) = scl_opt {
                jnode["scale"] = json!(sc);
            }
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

    // Export glTF 2.0 Keyframe Animations (baked splines/easings + auto-baked IK/foot_lock/spring_bone/look_at + AnimEvents!)
    let bake_fps = engine.state.timeline.fps.clamp(15.0, 60.0);
    for (cname, clip) in &engine.state.clips {
        let mut samplers: Vec<Value> = Vec::new();
        let mut channels: Vec<Value> = Vec::new();
        let mut baked_rigs: HashSet<String> = HashSet::new();

        // Auto-bake ALL animated or constrained rigs through the full pose evaluator (guarantees scalar channels
        // pos.x/y/z, rot.x/y/z, dpos/drot, easings, hitstops, IK, foot_lock & springs export 1:1 into Roblox/Blender/UE5!)
        let clip_dur = clip.duration.max(0.1);
        for (rid, rig) in &engine.state.rigs {
            let rig_pref = format!("{}:", rid);
            let rig_has_tracks = clip.tracks.iter().any(|tr| tr.target.starts_with(&rig_pref) && !tr.keys.is_empty());
            if rig.bones.is_empty() || (!rig_uses_constraints(rig, Some(clip)) && !rig_has_tracks) {
                continue;
            }
            baked_rigs.insert(rid.clone());
            let steps = ((clip_dur * bake_fps).ceil() as usize).clamp(2, 240);
            let nb = rig.bones.len();
            let bone_idx_by_name: HashMap<&str, usize> =
                rig.bones.iter().enumerate().map(|(i, b)| (b.name.as_str(), i)).collect();
            let parent_idx: Vec<Option<usize>> = rig
                .bones
                .iter()
                .map(|b| b.parent.as_deref().and_then(|pn| bone_idx_by_name.get(pn).copied()))
                .collect();

            let mut times = Vec::with_capacity(steps + 1);
            let mut pos_data: Vec<Vec<f32>> = vec![Vec::with_capacity((steps + 1) * 3); nb];
            let mut rot_data: Vec<Vec<f32>> = vec![Vec::with_capacity((steps + 1) * 4); nb];
            let mut scl_data: Vec<Vec<f32>> = vec![Vec::with_capacity((steps + 1) * 3); nb];
            let mut prev_qs: Vec<Option<[f32; 4]>> = vec![None; nb];
            let mut pos_moved = vec![false; nb];
            let mut rot_moved = vec![false; nb];
            let mut scl_moved = vec![false; nb];

            for s in 0..=steps {
                let t = clip_dur * (s as f32 / steps as f32);
                times.push(t);
                let look_targets = resolve_rig_look_targets(engine, rig, t);
                let (world_pose, _, _) = rig.compute_pose_matrices_with_targets(Some(clip), t, &look_targets);
                for bi in 0..nb {
                    let local_mat = if let Some(pi) = parent_idx[bi] {
                        world_pose[pi].inverse().mul(world_pose[bi])
                    } else {
                        world_pose[bi]
                    };
                    let (mut q, tr) = mat4_to_quat_trans(local_mat);
                    let sc = mat4_extract_scale(local_mat);
                    if let Some(pq) = prev_qs[bi] {
                        let dot = pq[0] * q[0] + pq[1] * q[1] + pq[2] * q[2] + pq[3] * q[3];
                        if dot < 0.0 {
                            q = [-q[0], -q[1], -q[2], -q[3]];
                        }
                    }
                    prev_qs[bi] = Some(q);
                    let key = format!("{}:{}", rid, rig.bones[bi].name);
                    let base = bone_base_pos.get(&key).copied().unwrap_or(rig.bones[bi].head);
                    if (tr[0] - base[0]).abs() > 1e-4 || (tr[1] - base[1]).abs() > 1e-4 || (tr[2] - base[2]).abs() > 1e-4 {
                        pos_moved[bi] = true;
                    }
                    if q[0].abs() > 1e-4 || q[1].abs() > 1e-4 || q[2].abs() > 1e-4 || (q[3].abs() - 1.0).abs() > 1e-4 {
                        rot_moved[bi] = true;
                    }
                    if (sc[0] - 1.0).abs() > 1e-3 || (sc[1] - 1.0).abs() > 1e-3 || (sc[2] - 1.0).abs() > 1e-3 {
                        scl_moved[bi] = true;
                    }
                    pos_data[bi].extend_from_slice(&tr);
                    rot_data[bi].extend_from_slice(&q);
                    scl_data[bi].extend_from_slice(&sc);
                }
            }

            let in_acc = push_f32_accessor(
                bin, buffer_views, accessors, &times, "SCALAR", times.len(),
                Some((vec![0.0], vec![clip_dur])),
            );
            for (bi, b) in rig.bones.iter().enumerate() {
                let key = format!("{}:{}", rid, b.name);
                let Some(&node_idx) = bone_node_map.get(&key) else { continue; };
                if rot_moved[bi] {
                    let out_acc = push_f32_accessor(bin, buffer_views, accessors, &rot_data[bi], "VEC4", times.len(), None);
                    let smp_idx = samplers.len();
                    samplers.push(json!({ "input": in_acc, "interpolation": "LINEAR", "output": out_acc }));
                    channels.push(json!({ "sampler": smp_idx, "target": { "node": node_idx, "path": "rotation" } }));
                }
                if pos_moved[bi] {
                    let out_acc = push_f32_accessor(bin, buffer_views, accessors, &pos_data[bi], "VEC3", times.len(), None);
                    let smp_idx = samplers.len();
                    samplers.push(json!({ "input": in_acc, "interpolation": "LINEAR", "output": out_acc }));
                    channels.push(json!({ "sampler": smp_idx, "target": { "node": node_idx, "path": "translation" } }));
                }
                if scl_moved[bi] {
                    let out_acc = push_f32_accessor(bin, buffer_views, accessors, &scl_data[bi], "VEC3", times.len(), None);
                    let smp_idx = samplers.len();
                    samplers.push(json!({ "input": in_acc, "interpolation": "LINEAR", "output": out_acc }));
                    channels.push(json!({ "sampler": smp_idx, "target": { "node": node_idx, "path": "scale" } }));
                }
            }
        }

        for tr in &clip.tracks {
            if tr.keys.is_empty() || !matches!(tr.prop.as_str(), "pos" | "rot" | "scale") { continue; }
            let is_bone = tr.target.contains(':');
            if is_bone {
                if let Some((rid, _)) = tr.target.split_once(':') {
                    if baked_rigs.contains(rid) {
                        continue;
                    }
                }
            }
            let (node_idx_opt, canon_key) = if is_bone {
                if let Some(&ni) = bone_node_map.get(&tr.target) {
                    (Some(ni), tr.target.clone())
                } else if let Some((rid, bname)) = tr.target.split_once(':') {
                    if let Some(canon) = engine.state.rigs.get(rid).and_then(|r| r.canonical_bone_name(bname)) {
                        let ck = format!("{}:{}", rid, canon);
                        (bone_node_map.get(&ck).copied(), ck)
                    } else {
                        (None, tr.target.clone())
                    }
                } else {
                    (None, tr.target.clone())
                }
            } else {
                (obj_node_map.get(&tr.target).copied(), tr.target.clone())
            };
            let Some(node_idx) = node_idx_opt else {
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
                    let base_q = if is_bone {
                        canon_key.split_once(':').and_then(|(rid, bn)| {
                            let rig = engine.state.rigs.get(rid)?;
                            let bi = rig.bone_index(bn)?;
                            Some(euler_deg_to_quat(rig.bones[bi].rot))
                        }).unwrap_or([0.0, 0.0, 0.0, 1.0])
                    } else {
                        [0.0, 0.0, 0.0, 1.0]
                    };
                    let mut qdata = Vec::with_capacity(times.len() * 4);
                    let mut prev_q: Option<[f32; 4]> = None;
                    for &tm in &times {
                        let raw_q = tr.sample_quat(clip.remap_time(tm));
                        let mut q = if is_bone { quat_mul(base_q, raw_q) } else { raw_q };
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
                    let base = if is_bone {
                        let b0 = bone_base_pos.get(&canon_key).copied().unwrap_or([0.0; 3]);
                        let bo = canon_key.split_once(':').and_then(|(rid, bn)| {
                            let rig = engine.state.rigs.get(rid)?;
                            let bi = rig.bone_index(bn)?;
                            Some(rig.bones[bi].pos_offset)
                        }).unwrap_or([0.0; 3]);
                        [b0[0] + bo[0], b0[1] + bo[1], b0[2] + bo[2]]
                    } else {
                        [0.0; 3]
                    };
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
