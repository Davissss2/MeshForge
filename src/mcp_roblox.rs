// Modular MCP helpers for Roblox Open Cloud (.env auto-load), auto-mkdir writes,
// poses_json active-scene sync, and 1-call batch exporters (Anim Bundle, VFX Flipbook Pack, Model Pack).

use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::export::{export_fbx_binary, export_glb_ex, FbxExportOptions, GlbExportOptions};
use crate::game_export::{
    build_roblox_anim_bundle_luau, build_roblox_vfx_pack_luau, BatchAnimClip,
    RobloxVfxPackOptions,
};
use crate::roblox_cloud::{upload_asset_bytes, RobloxCloudConfig};
use crate::scene::SceneEngine;
use crate::ui_maker::merge_and_write_asset_ids_luau;
use crate::vfx::{render_vfx_flipbook_png_styled, vfx_template_stack, FlipbookMode, FlipbookStyle};

pub fn ensure_parent_dir(path: &str) {
    if let Some(par) = Path::new(path).parent().filter(|p| !p.as_os_str().is_empty()) {
        let _ = fs::create_dir_all(par);
    }
}

pub fn write_file_auto(path: &str, data: impl AsRef<[u8]>) -> std::io::Result<()> {
    ensure_parent_dir(path);
    fs::write(path, data)
}

fn arg_id_str(args: &Value, key: &str) -> Option<String> {
    args.get(key).and_then(|v| {
        v.as_str()
            .map(|s| s.trim().to_string())
            .or_else(|| v.as_u64().map(|n| n.to_string()))
            .or_else(|| v.as_i64().filter(|&n| n > 0).map(|n| n.to_string()))
    }).filter(|s| !s.is_empty())
}

pub fn load_cloud_cfg(args: &Value) -> Result<RobloxCloudConfig, String> {
    let api_key = args.get("api_key").and_then(|v| v.as_str());
    let cid = arg_id_str(args, "creator_id");
    let gid = arg_id_str(args, "group_id");
    let uid = arg_id_str(args, "universe_id").or_else(|| arg_id_str(args, "experience_id"));
    let is_grp = args.get("is_group").and_then(|v| v.as_bool()).unwrap_or(false) || gid.is_some();
    let env_path = args.get("env_path").and_then(|v| v.as_str());
    RobloxCloudConfig::from_env_with_options(
        api_key,
        cid.as_deref(),
        gid.as_deref(),
        is_grp,
        uid.as_deref(),
        env_path,
    )
}

fn scan_pose_bones(raw_json: &str) -> Vec<String> {
    let mut pose_bones = Vec::new();
    let push_bone = |bname: &str, out: &mut Vec<String>| {
        let norm_spacefree = crate::anim::normalize_pose_bone_alias(bname);
        if norm_spacefree == "ref_tool" {
            return;
        }
        let norm = crate::anim::normalize_r6_alias(norm_spacefree).to_string();
        if !out.contains(&norm) {
            out.push(norm);
        }
    };
    if let Ok(val) = serde_json::from_str::<Value>(raw_json) {
        let arr = val
            .as_array()
            .or_else(|| val.get("frames").and_then(|v| v.as_array()))
            .or_else(|| val.get("keyframes").and_then(|v| v.as_array()))
            .or_else(|| val.get("keys").and_then(|v| v.as_array()));
        if let Some(frames) = arr {
            for fr in frames {
                for key in ["bones", "poses", "joints", "pose", "pos"] {
                    if let Some(obj) = fr.get(key).and_then(|v| v.as_object()) {
                        for bname in obj.keys() {
                            push_bone(bname, &mut pose_bones);
                        }
                    }
                }
            }
        }
        if pose_bones.is_empty() {
            if let Some(jmap) = val
                .get("joints")
                .or_else(|| val.get("tracks"))
                .or_else(|| val.get("bones"))
                .and_then(|v| v.as_object())
            {
                for bname in jmap.keys() {
                    push_bone(bname, &mut pose_bones);
                }
            }
        }
    }
    pose_bones
}

fn build_rig_for_bones(rig_id: &str, pose_bones: &[String], rig_type_hint: &str) -> (crate::rig::RigDef, &'static str) {
    let is_skinned = matches!(rig_type_hint, "skinned" | "custom");
    let looks_r15 = !is_skinned && (rig_type_hint == "r15" || pose_bones.iter().any(|b| {
        matches!(
            b.as_str(),
            "UpperTorso" | "LowerTorso" | "RightUpperArm" | "LeftUpperArm" | "RightUpperLeg" | "LeftUpperLeg"
        )
    }));
    let looks_r6 = !is_skinned && (rig_type_hint == "r6" || pose_bones.iter().any(|b| {
        matches!(
            b.as_str(),
            "Torso" | "Right Arm" | "Left Arm" | "Right Leg" | "Left Leg" | "RightArm" | "LeftArm" | "RightLeg" | "LeftLeg" | "Head"
        )
    }));
    let (mut rig, kind) = if looks_r15 {
        (crate::rig::RigDef::r15(rig_id, 1.75, [0.0; 3]), "r15")
    } else if looks_r6 {
        (crate::rig::RigDef::r6(rig_id, 1.75, [0.0; 3]), "r6")
    } else {
        let mut custom = crate::rig::RigDef::empty(rig_id, [0.0; 3]);
        custom.bones.push(crate::rig::BoneDef {
            name: "HumanoidRootPart".into(),
            parent: None,
            head: [0.0, 0.9, 0.0],
            tail: [0.0, 1.1, 0.0],
            rot: [0.0; 3],
            pos_offset: [0.0; 3],
            scale: [1.0, 1.0, 1.0],
        });
        (custom, "custom")
    };
    for bn in pose_bones {
        if rig.bone_index(bn).is_none() {
            let par = rig.bones.first().map(|b| b.name.clone());
            rig.bones.push(crate::rig::BoneDef {
                name: bn.clone(),
                parent: par,
                head: [0.0, 1.0, 0.0],
                tail: [0.0, 1.2, 0.0],
                rot: [0.0; 3],
                pos_offset: [0.0; 3],
                scale: [1.0, 1.0, 1.0],
            });
        }
    }
    (rig, kind)
}

/// Import `poses_json` directly into `engine` as the active clip so both `roblox_anim_export`,
/// `scene_anim_audit`, and `scene_filmstrip` operate on the newly imported animation!
pub fn import_poses_into_scene(
    engine: &mut SceneEngine,
    clip_name: &str,
    raw_or_path: &str,
    rig_type_hint: &str,
) -> Result<(String, String), String> {
    let (raw_json, _) = crate::anim::resolve_poses_json_input(raw_or_path)?;
    let pose_bones = scan_pose_bones(&raw_json);
    let json_rig_hint = serde_json::from_str::<Value>(&raw_json)
        .ok()
        .and_then(|v| v.get("rig").or_else(|| v.get("rig_type")).and_then(|x| x.as_str()).map(|s| s.to_lowercase()));
    let hint = if rig_type_hint.is_empty() || rig_type_hint.eq_ignore_ascii_case("auto") {
        json_rig_hint.unwrap_or_else(|| "auto".to_string())
    } else {
        rig_type_hint.to_lowercase()
    };
    let scene_rig_matches = engine.state.rigs.values().next().map(|r| {
        let hint_ok = match hint.as_str() {
            "r6" => r.bone_index("Torso").is_some() && r.bone_index("Right Arm").is_some(),
            "r15" => r.bone_index("UpperTorso").is_some(),
            _ => true,
        };
        hint_ok && (pose_bones.is_empty() || pose_bones.iter().any(|bn| r.bone_index(bn).is_some()))
    }).unwrap_or(false);

    let rig_name = if scene_rig_matches {
        let rname = engine.state.rigs.keys().next().cloned().unwrap_or_else(|| "r6_noob".into());
        if let Some(rig) = engine.state.rigs.get_mut(&rname) {
            for bn in &pose_bones {
                if rig.bone_index(bn).is_none() {
                    let par = rig.bones.first().map(|b| b.name.clone());
                    rig.bones.push(crate::rig::BoneDef {
                        name: bn.clone(),
                        parent: par,
                        head: [0.0, 1.0, 0.0],
                        tail: [0.0, 1.2, 0.0],
                        rot: [0.0; 3],
                        pos_offset: [0.0; 3],
                        scale: [1.0, 1.0, 1.0],
                    });
                }
            }
        }
        rname
    } else {
        let (synth_rig, kind) = build_rig_for_bones("r6_noob", &pose_bones, &hint);
        if kind == "r6" {
            let _ = engine.exec("preset roblox_r6");
            let rname = engine.state.rigs.keys().next().cloned().unwrap_or_else(|| "r6_noob".into());
            if let Some(rig) = engine.state.rigs.get_mut(&rname) {
                for bn in &pose_bones {
                    if rig.bone_index(bn).is_none() {
                        let par = rig.bones.first().map(|b| b.name.clone());
                        rig.bones.push(crate::rig::BoneDef {
                            name: bn.clone(), parent: par,
                            head: [0.0, 1.0, 0.0], tail: [0.0, 1.2, 0.0],
                            rot: [0.0; 3], pos_offset: [0.0; 3], scale: [1.0, 1.0, 1.0],
                        });
                    }
                }
            }
            rname
        } else if kind == "r15" {
            let _ = engine.exec("preset roblox_r15");
            let rname = engine.state.rigs.keys().next().cloned().unwrap_or_else(|| "r15_hero".into());
            if let Some(rig) = engine.state.rigs.get_mut(&rname) {
                for bn in &pose_bones {
                    if rig.bone_index(bn).is_none() {
                        let par = rig.bones.first().map(|b| b.name.clone());
                        rig.bones.push(crate::rig::BoneDef {
                            name: bn.clone(), parent: par,
                            head: [0.0, 1.0, 0.0], tail: [0.0, 1.2, 0.0],
                            rot: [0.0; 3], pos_offset: [0.0; 3], scale: [1.0, 1.0, 1.0],
                        });
                    }
                }
            }
            rname
        } else {
            let rname = "__poses_rig".to_string();
            let mut r = synth_rig;
            r.id = rname.clone();
            engine.state.rigs.insert(rname.clone(), r);
            rname
        }
    };

    let (clip, meta) = crate::anim::import_poses_from_json_ex(clip_name, &rig_name, &raw_json)?;
    let final_clip_name = clip.name.clone();
    let dur = clip.duration;
    engine.state.clips.insert(final_clip_name.clone(), clip);
    engine.state.timeline.active_clip = final_clip_name.clone();
    engine.state.timeline.duration = dur;
    engine.state.timeline.time = 0.0;
    if let Some(lp) = meta.looping {
        engine.state.timeline.looping = lp;
    }
    if (meta.has_ref_tool_track || !meta.props.is_empty())
        && !engine.state.objects.iter().any(|o| o.id == "ref_tool" || o.id.starts_with("__ref_tool_"))
    {
        let prop_style = meta.props.first().map(|s| s.to_ascii_lowercase()).unwrap_or_else(|| "sword".into());
        let _ = engine.exec(&format!("ref_tool {}", prop_style));
    }
    Ok((rig_name, final_clip_name))
}

/// Export N clips in 1 call into a single Roblox bundle installer script (`ReplicatedStorage.<dest_folder>` + optional `ServerStorage.Animations`).
pub fn handle_roblox_anim_batch(
    engine: &mut SceneEngine,
    args: &Value,
    batch_val: &Value,
    default_fps: f32,
    default_loop: bool,
    dest_folder: &str,
    default_ease: Option<&str>,
    out_bundle_luau: &str,
) -> Result<String, String> {
    let items: Vec<Value> = if let Some(arr) = batch_val.as_array() {
        arr.clone()
    } else if let Some(s) = batch_val.as_str() {
        serde_json::from_str::<Vec<Value>>(s)
            .map_err(|e| format!("Invalid clips_batch JSON array: {}", e))?
    } else {
        return Err("clips_batch must be a JSON array of clip definitions".into());
    };
    if items.is_empty() {
        return Err("clips_batch is empty".into());
    }

    let mirror_server = args.get("mirror_server_storage").and_then(|v| v.as_bool()).unwrap_or(true);
    let mirror_folder = args.get("mirror_folder").and_then(|v| v.as_str()).unwrap_or("Animations");
    let global_rig_hint = args.get("rig_type").and_then(|v| v.as_str()).unwrap_or("auto");

    let mut owned: Vec<(crate::rig::RigDef, crate::anim::AnimClip, f32, bool, Option<String>)> = Vec::with_capacity(items.len());
    let mut names: Vec<String> = Vec::with_capacity(items.len());

    for (idx, item) in items.iter().enumerate() {
        let cname = item.get("name").or_else(|| item.get("clip"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("Clip_{}", idx + 1));
        let fps = item.get("fps").and_then(|v| v.as_f64()).unwrap_or(default_fps as f64) as f32;
        let looping = item.get("looping").or_else(|| item.get("loop"))
            .and_then(|v| v.as_bool())
            .unwrap_or(default_loop);
        let rhint = item.get("rig_type").and_then(|v| v.as_str()).unwrap_or(global_rig_hint).to_lowercase();

        if let Some(pv) = item.get("poses_json").or_else(|| item.get("poses")).or_else(|| item.get("frames")) {
            let pjson = if let Some(s) = pv.as_str() { s.to_string() } else { pv.to_string() };
            let pose_bones = scan_pose_bones(&pjson);
            let rig_id = format!("__batch_rig_{}", idx);
            let (rig, _) = build_rig_for_bones(&rig_id, &pose_bones, &rhint);
            let clip = crate::anim::import_poses_from_json(&cname, &rig_id, &pjson)
                .map_err(|e| format!("Clip '{}': {}", cname, e))?;
            names.push(cname);
            owned.push((rig, clip, fps, looping, if rhint == "auto" { None } else { Some(rhint) }));
        } else if let Some(clip) = engine.state.clips.get(&cname).cloned() {
            let rig = engine.state.rigs.values().next().cloned()
                .ok_or_else(|| format!("Clip '{}' requires an active rig in scene", cname))?;
            names.push(cname);
            owned.push((rig, clip, fps, looping, if rhint == "auto" { None } else { Some(rhint) }));
        } else {
            return Err(format!("Clip '{}' has no poses_json and was not found in scene clips", cname));
        }
    }

    // Load last batch clip into active scene so scene_anim_audit / scene_filmstrip work immediately
    if let Some((last_rig, last_clip, _, _, _)) = owned.last() {
        engine.state.clips.insert(last_clip.name.clone(), last_clip.clone());
        engine.state.timeline.active_clip = last_clip.name.clone();
        engine.state.timeline.duration = last_clip.duration;
        if engine.state.rigs.is_empty() {
            engine.state.rigs.insert(last_rig.id.clone(), last_rig.clone());
        }
    }

    let refs: Vec<BatchAnimClip<'_>> = owned.iter().map(|(r, c, fps, lp, rh)| BatchAnimClip {
        rig: r,
        clip: c,
        fps: *fps,
        looping: *lp,
        rig_type_hint: rh.as_deref(),
    }).collect();

    let luau = build_roblox_anim_bundle_luau(&refs, dest_folder, mirror_server, mirror_folder, default_ease);
    write_file_auto(out_bundle_luau, &luau).map_err(|e| format!("Write bundle error {}: {}", out_bundle_luau, e))?;

    Ok(format!(
        "Exported Roblox batch animation bundle ({} clips: [{}]) -> {} ({} bytes, dest=ReplicatedStorage.{}, mirror_server={})",
        names.len(), names.join(", "), out_bundle_luau, luau.len(), dest_folder, mirror_server
    ))
}

/// 1-click batch VFX flipbook + Open Cloud upload + VfxPack.luau + AssetIds.luau merger.
pub fn handle_roblox_vfx_batch(
    engine: &SceneEngine,
    args: &Value,
    templates: &[String],
    out_luau: &str,
    polaris_root: Option<&str>,
    upload: bool,
    fb_mode: FlipbookMode,
    fb_style: FlipbookStyle,
) -> Result<String, String> {
    let out_dir = args.get("out_dir")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            Path::new(out_luau)
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(|p| p.join("vfx_flipbooks").to_string_lossy().to_string())
                .unwrap_or_else(|| "vfx_flipbooks".into())
        });
    let _ = fs::create_dir_all(&out_dir);

    let mut pack_opts = RobloxVfxPackOptions::default();
    if let Some(obj) = args.get("textures").and_then(|v| v.as_object()) {
        for (k, v) in obj {
            if let Some(s) = v.as_str() { pack_opts.textures.insert(k.clone(), s.to_string()); }
        }
    }
    if let Some(obj) = args.get("accent_meshes").and_then(|v| v.as_object()) {
        for (k, v) in obj {
            if let Some(s) = v.as_str() { pack_opts.accent_meshes.insert(k.clone(), s.to_string()); }
        }
    }

    let cfg_opt = if upload { Some(load_cloud_cfg(args)?) } else { None };
    let mut asset_map: HashMap<String, String> = HashMap::new();
    let mut generated_files: Vec<String> = Vec::new();
    let mut first_tex = String::new();

    for tpl in templates {
        let stack = engine.state.vfx_stacks.get(tpl).cloned()
            .unwrap_or_else(|| vfx_template_stack(tpl, tpl));
        let fb_png = render_vfx_flipbook_png_styled(&stack, 4, 4, 128, stack.duration, fb_mode, fb_style);
        let fb_path = Path::new(&out_dir).join(format!("{}_flipbook_4x4.png", tpl));
        let fb_str = fb_path.to_string_lossy().to_string();
        write_file_auto(&fb_str, &fb_png).map_err(|e| format!("Write flipbook {}: {}", fb_str, e))?;
        generated_files.push(fb_str);

        if let Some(ref cfg) = cfg_opt {
            let res = upload_asset_bytes(
                cfg,
                &format!("MeshForgeVFX_{}", tpl),
                "Image",
                &format!("{}_4x4.png", tpl),
                "image/png",
                &fb_png,
            ).map_err(|e| format!("Upload flipbook '{}': {}", tpl, e))?;
            if first_tex.is_empty() { first_tex = res.rbx_url.clone(); }
            pack_opts.textures.insert(tpl.clone(), res.rbx_url.clone());
            asset_map.insert(format!("Vfx_{}", tpl), res.rbx_url);
        } else {
            pack_opts.textures.entry(tpl.clone()).or_default();
        }
    }

    let luau = build_roblox_vfx_pack_luau(engine, templates.first().map(|s| s.as_str()), &first_tex, &pack_opts);
    write_file_auto(out_luau, &luau).map_err(|e| format!("Write {}: {}", out_luau, e))?;

    let assets_out = args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()).or_else(|| {
        polaris_root.map(|pr| Path::new(pr).join("src/Shared/AssetIds.luau").to_string_lossy().to_string())
    });
    let mut merged_count = 0usize;
    if let Some(ref apath) = assets_out {
        if !asset_map.is_empty() {
            merged_count = merge_and_write_asset_ids_luau(Path::new(apath), &asset_map).unwrap_or(0);
        }
    }

    Ok(serde_json::to_string_pretty(&json!({
        "ok": true,
        "templates": templates,
        "flipbooks": generated_files,
        "out_luau": out_luau,
        "luau_bytes": luau.len(),
        "uploaded": asset_map,
        "asset_ids_file": assets_out,
        "asset_ids_total_keys": merged_count
    })).unwrap_or_default())
}

/// Export N models in 1 call (each with optional inline DSL -> Binary FBX 7.4 + GLB + optional Open Cloud upload + AssetIds.luau merge).
pub fn handle_roblox_model_batch(
    engine: &SceneEngine,
    args: &Value,
    batch_val: &Value,
    polaris_root: Option<&str>,
) -> Result<String, String> {
    let items: Vec<Value> = if let Some(arr) = batch_val.as_array() {
        arr.clone()
    } else if let Some(s) = batch_val.as_str() {
        serde_json::from_str::<Vec<Value>>(s).map_err(|e| format!("Invalid models_batch JSON: {}", e))?
    } else {
        return Err("models_batch must be a JSON array".into());
    };
    if items.is_empty() {
        return Err("models_batch is empty".into());
    }

    let upload_mesh = args.get("upload_mesh").and_then(|v| v.as_bool()).unwrap_or(false);
    let upload_tex = args.get("upload_textures").and_then(|v| v.as_bool()).unwrap_or(false);
    let emit_mat_lib = args.get("material_library").and_then(|v| v.as_bool()).unwrap_or(true);
    let use_variants = args.get("material_variant").and_then(|v| v.as_bool()).unwrap_or(false);
    let atlas_res = args.get("atlas_res").and_then(|v| v.as_u64()).unwrap_or(512).clamp(256, 1024) as u32;
    let out_dir = args.get("out_dir").and_then(|v| v.as_str()).unwrap_or("models_export");
    let cfg_opt = if upload_mesh || upload_tex { Some(load_cloud_cfg(args)?) } else { None };
    let mut asset_map: HashMap<String, String> = HashMap::new();
    let mut unique_mats: std::collections::BTreeMap<String, (crate::scene::MaterialDef, f32)> = std::collections::BTreeMap::new();
    let mut results: Vec<Value> = Vec::with_capacity(items.len());

    for (idx, item) in items.iter().enumerate() {
        let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("Model");
        let safe_name = if name.is_empty() { format!("Model_{}", idx + 1) } else { name.to_string() };
        let merge_by_material = item.get("merge_by_material").and_then(|v| v.as_bool())
            .or_else(|| args.get("merge_by_material").and_then(|v| v.as_bool())).unwrap_or(true);
        let merge_meshes = if merge_by_material {
            false
        } else {
            item.get("merge_meshes").and_then(|v| v.as_bool()).unwrap_or(true)
        };
        let roblox_axes = item.get("roblox_axes").and_then(|v| v.as_bool()).unwrap_or(true);
        let uv_world_scale = item.get("uv_world_scale").and_then(|v| v.as_f64())
            .or_else(|| args.get("uv_world_scale").and_then(|v| v.as_f64()))
            .unwrap_or(0.0).clamp(0.0, 32.0) as f32;
        let units_ov = item.get("units").and_then(|v| v.as_str())
            .or_else(|| args.get("units").and_then(|v| v.as_str()))
            .map(|s| s.trim().to_lowercase())
            .filter(|s| s == "studs" || s == "meters");
        let mut local_eng;
        let target_eng: &SceneEngine = if let Some(dsl) = item.get("dsl").and_then(|v| v.as_str()) {
            local_eng = SceneEngine::empty();
            if let Some(ref u) = units_ov {
                local_eng.state.units = u.clone();
            }
            let rep = local_eng.exec(dsl);
            if !rep.errors.is_empty() {
                return Err(format!("Model '{}' DSL errors: {}", safe_name, rep.errors.join(" | ")));
            }
            &local_eng
        } else if let Some(ref u) = units_ov {
            local_eng = engine.snapshot_for_read();
            local_eng.state.units = u.clone();
            &local_eng
        } else {
            engine
        };

        let fbx_path = item.get("out_fbx").and_then(|v| v.as_str()).map(|s| s.to_string())
            .unwrap_or_else(|| Path::new(out_dir).join(format!("{}.fbx", safe_name)).to_string_lossy().to_string());
        let glb_path = item.get("out_glb").and_then(|v| v.as_str()).map(|s| s.to_string())
            .unwrap_or_else(|| Path::new(out_dir).join(format!("{}.glb", safe_name)).to_string_lossy().to_string());

        let fbx_bytes = export_fbx_binary(target_eng, &FbxExportOptions {
            merge_meshes,
            merge_by_material,
            roblox_axes,
            model_name: safe_name.clone(),
            include_rigs: !merge_meshes && !merge_by_material && !target_eng.state.rigs.is_empty(),
            uv_world_scale,
        });
        write_file_auto(&fbx_path, &fbx_bytes).map_err(|e| format!("Write FBX {}: {}", fbx_path, e))?;

        let glb_bytes = export_glb_ex(target_eng, &GlbExportOptions {
            target_engine: "roblox".into(),
            lod_ratio: 1.0,
            max_tris: 18000,
            embed_textures: !merge_by_material,
        });
        write_file_auto(&glb_path, &glb_bytes).map_err(|e| format!("Write GLB {}: {}", glb_path, e))?;

        let mut mesh_id = String::new();
        if let Some(ref cfg) = cfg_opt {
            let res = upload_asset_bytes(cfg, &safe_name, "Model", &format!("{}.fbx", safe_name), "model/fbx", &fbx_bytes)
                .map_err(|e| format!("FBX upload '{}': {}", safe_name, e))?;
            mesh_id = res.rbx_url.clone();
            asset_map.insert(format!("{}_Mesh", safe_name), res.rbx_url);
        }
        if let Some(cat_path) = args.get("out_catalog").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
            let entry = crate::game_export::ModelCatalogEntry {
                name: safe_name.clone(),
                mesh_id: mesh_id.clone(),
                height: crate::game_export::estimate_scene_height_studs(target_eng),
                sub_mats: Vec::new(),
            };
            let _ = crate::game_export::merge_and_write_model_catalog_luau(Path::new(cat_path), &entry);
        }
        // Collect unique scene materials across the entire batch (anti-429 deduplication)
        if emit_mat_lib {
            let us = target_eng.studs_scale();
            for o in &target_eng.state.objects {
                if !o.visible || o.is_ref || o.id.starts_with("UCX_") { continue; }
                if let Some(mdef) = target_eng.state.materials.get(&o.material) {
                    unique_mats.entry(mdef.id.clone()).or_insert_with(|| (mdef.clone(), us));
                }
            }
        }
        results.push(json!({
            "name": safe_name,
            "fbx": fbx_path,
            "fbx_bytes": fbx_bytes.len(),
            "glb": glb_path,
            "glb_bytes": glb_bytes.len(),
            "merge_meshes": merge_meshes,
            "merge_by_material": merge_by_material,
            "mesh_id": mesh_id
        }));
    }

    // Anti-429 deduplicated PBR MaterialLibrary.luau: 1 template SurfaceAppearance/MaterialVariant per unique material
    let mut mat_lib_file: Option<String> = None;
    let unique_mat_count = unique_mats.len();
    if emit_mat_lib && !unique_mats.is_empty() {
        let mut lib_entries: Vec<crate::game_export::RobloxMaterialLibEntry> = Vec::with_capacity(unique_mats.len());
        let mut tex_jobs: Vec<crate::roblox_cloud::BatchUploadItem> = Vec::new();
        for (idx_m, (mk, (mdef, us))) in unique_mats.iter().enumerate() {
            let mut ent = crate::game_export::RobloxMaterialLibEntry::from_material_def(mdef, *us, 4.0);
            ent.use_material_variant = use_variants && ent.alpha_mode != "Transparency";
            if upload_tex && cfg_opt.is_some() {
                let (c_png, n_png, r_png, m_png) = crate::mesh::generate_pbr_1024_maps(mdef, atlas_res, None);
                tex_jobs.push(crate::roblox_cloud::BatchUploadItem { key: format!("{}:C:{}", idx_m, mk), display_name: format!("Mat_{}_Color", mk), asset_type: "Image".into(), filename: "color.png".into(), mime: "image/png".into(), bytes: c_png });
                tex_jobs.push(crate::roblox_cloud::BatchUploadItem { key: format!("{}:N:{}", idx_m, mk), display_name: format!("Mat_{}_Normal", mk), asset_type: "Image".into(), filename: "normal.png".into(), mime: "image/png".into(), bytes: n_png });
                tex_jobs.push(crate::roblox_cloud::BatchUploadItem { key: format!("{}:R:{}", idx_m, mk), display_name: format!("Mat_{}_Rough", mk), asset_type: "Image".into(), filename: "rough.png".into(), mime: "image/png".into(), bytes: r_png });
                tex_jobs.push(crate::roblox_cloud::BatchUploadItem { key: format!("{}:M:{}", idx_m, mk), display_name: format!("Mat_{}_Metal", mk), asset_type: "Image".into(), filename: "metal.png".into(), mime: "image/png".into(), bytes: m_png });
            }
            lib_entries.push(ent);
        }
        if let Some(ref cfg) = cfg_opt {
            if !tex_jobs.is_empty() {
                for (k, res) in crate::roblox_cloud::upload_assets_parallel(cfg, &tex_jobs, 4) {
                    if let Ok(r) = res {
                        let url = r.image_id.as_ref().map(|id| format!("rbxassetid://{}", id)).unwrap_or(r.rbx_url);
                        let parts: Vec<&str> = k.splitn(3, ':').collect();
                        if parts.len() == 3 {
                            if let Ok(idx_m) = parts[0].parse::<usize>() {
                                if let Some(ent) = lib_entries.get_mut(idx_m) {
                                    match parts[1] {
                                        "C" => { ent.color_map = url.clone(); asset_map.insert(format!("Mat_{}_Color", parts[2]), url); }
                                        "N" => { ent.normal_map = url.clone(); asset_map.insert(format!("Mat_{}_Normal", parts[2]), url); }
                                        "R" => { ent.roughness_map = url.clone(); asset_map.insert(format!("Mat_{}_Roughness", parts[2]), url); }
                                        "M" => { ent.metalness_map = url.clone(); asset_map.insert(format!("Mat_{}_Metalness", parts[2]), url); }
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        let lib_path = args.get("out_material_library").and_then(|v| v.as_str()).map(|s| s.to_string())
            .or_else(|| polaris_root.map(|pr| Path::new(pr).join("src/Shared/MaterialLibrary.luau").to_string_lossy().to_string()))
            .unwrap_or_else(|| Path::new(out_dir).join("MaterialLibrary.luau").to_string_lossy().to_string());
        let lib_luau = crate::game_export::build_roblox_material_library_luau(&lib_entries, polaris_root.is_some());
        write_file_auto(&lib_path, &lib_luau).map_err(|e| format!("Write MaterialLibrary {}: {}", lib_path, e))?;
        mat_lib_file = Some(lib_path);
    }

    let assets_out = args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()).or_else(|| {
        polaris_root.map(|pr| Path::new(pr).join("src/Shared/AssetIds.luau").to_string_lossy().to_string())
    });
    if let Some(ref apath) = assets_out {
        if !asset_map.is_empty() {
            let _ = merge_and_write_asset_ids_luau(Path::new(apath), &asset_map);
        }
    }

    Ok(serde_json::to_string_pretty(&json!({
        "ok": true,
        "count": results.len(),
        "models": results,
        "unique_materials": unique_mat_count,
        "material_library_file": mat_lib_file,
        "asset_ids_file": assets_out
    })).unwrap_or_default())
}
