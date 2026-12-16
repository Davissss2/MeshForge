use serde_json::{json, Value};
use std::fs;

use crate::export::{export_fbx, export_glb, export_obj, export_stl, export_vox};
use crate::game_export::{export_game_dir_ex, export_game_zip_ex, GameExportOptions};
use crate::mcp_roblox::{import_poses_into_scene, write_file_auto};
use crate::pathtrace::pathtrace_png_full;
use crate::render::{
    compute_render_qa_json, diag_overlay::draw_axis_gizmo_overlay_rgba, render_anim_gif_opts,
    render_anim_spritesheet_png, render_aov_png_ex, render_filmstrip_png_ex, render_png_ex,
    render_png_motion_blur, render_qa_sheet_png, render_rgba_with_cam_ex, render_sheet_png_ex,
    render_shots_contact_png, render_vfx_time_sheet_png, AovMode, FilmstripOptions, GifOptions,
};
use crate::scene::SceneEngine;
use crate::textures::encode_png;
use crate::ui_maker::encode_base64;
use crate::vfx::{
    render_vfx_flipbook_maps_styled, render_vfx_flipbook_png_styled, vfx_template_stack,
    FlipbookMode, FlipbookStyle,
};
use super::{http_call, tool_err, tool_ok, url_encode};

pub(super) fn try_call_render_export_tool(engine: &mut SceneEngine, live_addr: Option<&str>, name: &str, args: &Value) -> Option<Value> {
    if !matches!(
        name,
        "scene_export" | "scene_render" | "scene_vfx_flipbook" | "vfx_fluid" | "scene_vfx_sheet"
            | "scene_export_game" | "scene_spritesheet" | "scene_gif" | "scene_video" | "scene_filmstrip"
            | "scene_vfx_audit" | "scene_anim_audit" | "scene_rig_info" | "scene_bake_maps"
            | "scene_audit" | "scene_anchors" | "scene_diff"
    ) {
        return None;
    }
    Some(call_render_export_tool(engine, live_addr, name, args))
}

fn call_render_export_tool(engine: &mut SceneEngine, live_addr: Option<&str>, name: &str, args: &Value) -> Value {
    match name {
        "scene_export" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("scene.glb");
            let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("glb").to_lowercase();
            let data = if let Some(addr) = live_addr {
                let ep = match ext.as_str() {
                    "obj" => "/api/export/obj",
                    "stl" => "/api/export/stl",
                    "vox" => "/api/export/vox",
                    "mforge" | "aiblend" | "dsl" => "/api/export/mforge",
                    _ => "/api/export/glb",
                };
                match http_call(addr, "GET", ep, "text/plain", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE export error: {}", e)),
                }
            } else {
                match ext.as_str() {
                    "obj" => export_obj(engine).into_bytes(),
                    "fbx" => export_fbx(engine),
                    "stl" => export_stl(engine),
                    "vox" => export_vox(engine, 0.05),
                    "mforge" | "aiblend" | "dsl" => engine.to_dsl().into_bytes(),
                    _ => export_glb(engine),
                }
            };
            match write_file_auto(path, &data) {
                Ok(_) => {
                    let mut extra = String::new();
                    if let Some(bpy) = args.get("out_blender_py").and_then(|v| v.as_str()) {
                        let stem = std::path::Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("MeshForgeModel");
                        let _ = write_file_auto(bpy, crate::game_export::build_blender_bridge_py(path, stem));
                        extra = format!(" + Blender bridge {}", bpy);
                    }
                    tool_ok(format!("Exported {} ({} bytes){}", path, data.len(), extra))
                }
                Err(e) => tool_err(format!("Export error: {}", e)),
            }
        }
        "scene_render" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("render.png");
            let quality = args.get("quality").and_then(|v| v.as_str()).unwrap_or("draft");
            let def_w = match quality { "ultra" => 1920, "high" => 1280, _ => 512 };
            let def_spp = match quality { "ultra" => 96, "high" => 56, _ => 32 };
            let min_tex = match quality { "ultra" => 2048, "high" => 1024, _ => 256 };
            let sh_res = match quality { "ultra" => 2048, "high" => 1536, _ => 768 };
            let w = (args.get("width").and_then(|v| v.as_u64()).unwrap_or(def_w) as u32).clamp(64, 3840);
            let h = (args.get("height").and_then(|v| v.as_u64()).unwrap_or((w as u64 * 3 / 4).max(64)) as u32).clamp(64, 2160);
            let shots_spec = args.get("shots").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let sheet = args.get("sheet").and_then(|v| v.as_bool()).unwrap_or(false);
            let qa_sheet = args.get("qa_sheet").and_then(|v| v.as_bool()).unwrap_or(false);
            let qa_json = args.get("qa_json").and_then(|v| v.as_bool()).unwrap_or(false);
            let aov_str = args.get("aov").and_then(|v| v.as_str()).filter(|s| !s.is_empty());
            let aov_mode = match aov_str {
                Some(s) => match AovMode::parse(s) {
                    Some(m) => Some(m),
                    None => return tool_err(format!("Unknown aov mode '{}' (use wire|normal|depth|uv|albedo|rough|clay|winding|overdraw)", s)),
                },
                None => None,
            };
            let alpha = args.get("alpha").and_then(|v| v.as_bool()).unwrap_or(false);
            let inline_img = args.get("inline_image").and_then(|v| v.as_bool()).unwrap_or(false);
            let mblur = args.get("motion_blur").and_then(|v| v.as_bool()).unwrap_or(false);
            let axis_gizmo = args.get("axis_gizmo").and_then(|v| v.as_bool()).unwrap_or(sheet);
            let ref_rig_arg = args.get("ref_rig").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty());
            let grip_attach_val = args.get("grip_attach").or_else(|| args.get("attach_rig"));
            let show_r6_ref = args.get("show_r6_ref").and_then(|v| v.as_bool()).unwrap_or(false)
                || args.get("scale_ref").and_then(|v| v.as_str()).map(|s| s.eq_ignore_ascii_case("r6")).unwrap_or(false);
            let pt = args.get("pathtrace").and_then(|v| v.as_bool()).unwrap_or(quality == "ultra" || alpha);
            let spp = (args.get("samples").and_then(|v| v.as_u64()).unwrap_or(def_spp) as u32).clamp(8, 512);
            let r6_overlay_engine: Option<SceneEngine> = if show_r6_ref && live_addr.is_none() {
                let mut snap = engine.snapshot_for_read();
                let mut max_x = 0.0f32;
                let mut min_y = 0.0f32;
                let mut sum_z = 0.0f32;
                let mut cnt = 0usize;
                for o in &snap.state.objects {
                    if !o.visible || o.id.starts_with('_') { continue; }
                    let (bmn, bmx) = snap.world_bounds(o);
                    if cnt == 0 {
                        max_x = bmx.x;
                        min_y = bmn.y;
                    } else {
                        max_x = max_x.max(bmx.x);
                        min_y = min_y.min(bmn.y);
                    }
                    sum_z += (bmn.z + bmx.z) * 0.5;
                    cnt += 1;
                }
                let rx = if cnt > 0 { max_x + 0.65 } else { 0.85 };
                let ry = if cnt > 0 { min_y.min(0.0) } else { 0.0 };
                let rz = if cnt > 0 { sum_z / cnt as f32 } else { 0.0 };
                // Exact 5-stud (1.8m) Roblox R6 silhouette (1 stud = 0.36m): Legs 0.72m, Torso 0.72m, Head 0.36m
                let r6_dsl = format!(
                    "mat r6_scale_ghost #60a5fa r=0.5 o=0.38 blend=alpha e=#38bdf8 ei=0.45\n\
                     box r6_ref_lleg 0.35 0.72 0.35 @{:.3},{:.3},{:.3} m=r6_scale_ghost\n\
                     box r6_ref_rleg 0.35 0.72 0.35 @{:.3},{:.3},{:.3} m=r6_scale_ghost\n\
                     box r6_ref_torso 0.72 0.72 0.36 @{:.3},{:.3},{:.3} m=r6_scale_ghost\n\
                     box r6_ref_larm 0.34 0.72 0.34 @{:.3},{:.3},{:.3} m=r6_scale_ghost\n\
                     box r6_ref_rarm 0.34 0.72 0.34 @{:.3},{:.3},{:.3} m=r6_scale_ghost\n\
                     rbox r6_ref_head 0.36,0.36,0.36,0.06,2 @{:.3},{:.3},{:.3} m=r6_scale_ghost",
                    rx - 0.18, ry + 0.36, rz,
                    rx + 0.18, ry + 0.36, rz,
                    rx, ry + 1.08, rz,
                    rx - 0.54, ry + 1.08, rz,
                    rx + 0.54, ry + 1.08, rz,
                    rx, ry + 1.62, rz
                );
                let _ = snap.exec(&r6_dsl);
                Some(snap)
            } else {
                None
            };
            let profile_opt = args
                .get("profile")
                .or_else(|| args.get("lighting"))
                .or_else(|| args.get("env"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty());
            let is_realistic_profile = profile_opt
                .as_deref()
                .map(|p| p.starts_with("roblox_realistic") || p == "realistic")
                .unwrap_or(false);
            let profile_overlay_engine: Option<SceneEngine> = if let Some(ref prof) = profile_opt {
                if live_addr.is_none() {
                    let mut snap = r6_overlay_engine.as_ref().unwrap_or(engine).snapshot_for_read();
                    snap.state.env = prof.clone();
                    if is_realistic_profile {
                        snap.state.env_def.tonemap = "roblox_realistic".into();
                        // Calibrate default key light to Roblox Studio LightingStyle = Realistic (Brightness 3.0)
                        if let Some(first_dir) = snap.state.lights.iter_mut().find(|l| l.kind == "dir") {
                            first_dir.intensity = first_dir.intensity.max(1.85);
                        }
                    }
                    Some(snap)
                } else {
                    None
                }
            } else {
                None
            };
            let grip_overlay_engine: Option<SceneEngine> = if (ref_rig_arg.is_some() || grip_attach_val.is_some()) && live_addr.is_none() {
                let mut snap = profile_overlay_engine
                    .as_ref()
                    .or(r6_overlay_engine.as_ref())
                    .unwrap_or(engine)
                    .snapshot_for_read();
                let mut cmds: Vec<String> = Vec::new();
                if let Some(rr) = ref_rig_arg {
                    let rr_low = rr.to_ascii_lowercase();
                    let norm = match rr_low.as_str() {
                        "r15" | "roblox_r15" => "roblox_r15",
                        "r6" | "roblox_r6" => "roblox_r6",
                        "r15_seated" | "roblox_r15_seated" => "roblox_r15_seated",
                        "r6_seated" | "roblox_r6_seated" => "roblox_r6_seated",
                        other => other,
                    };
                    let pose = if grip_attach_val.is_some() { "hold" } else { "stand" };
                    cmds.push(format!("ref_rig {} pose={}", norm, pose));
                }
                if let Some(gv) = grip_attach_val {
                    let enabled = match gv {
                        Value::Bool(b) => *b,
                        Value::Null => false,
                        _ => true,
                    };
                    if enabled {
                        let (target, limb, rig_s, pose_s, c0_s, c1_s, grip_s) = match gv {
                            Value::String(s) => {
                                let t = s.trim();
                                let lmb = if t.is_empty() || t.eq_ignore_ascii_case("true") { "RightHand" } else { t };
                                ("all".to_string(), lmb.to_string(), ref_rig_arg.unwrap_or("roblox_r15").to_string(), "hold".to_string(), None, None, None)
                            }
                            Value::Object(map) => {
                                let fmt_cf = |k: &str| -> Option<String> {
                                    map.get(k).and_then(|v| {
                                        v.as_str().map(|s| s.to_string()).or_else(|| {
                                            v.as_array().map(|arr| {
                                                arr.iter().filter_map(|x| x.as_f64()).map(|n| format!("{}", n)).collect::<Vec<_>>().join(",")
                                            })
                                        })
                                    }).filter(|s| !s.is_empty())
                                };
                                (
                                    map.get("target").and_then(|v| v.as_str()).unwrap_or("all").to_string(),
                                    map.get("limb").or_else(|| map.get("socket")).and_then(|v| v.as_str()).unwrap_or("RightHand").to_string(),
                                    map.get("rig").and_then(|v| v.as_str()).or(ref_rig_arg).unwrap_or("roblox_r15").to_string(),
                                    map.get("pose").and_then(|v| v.as_str()).unwrap_or("hold").to_string(),
                                    fmt_cf("c0"),
                                    fmt_cf("c1"),
                                    map.get("grip").or_else(|| map.get("grip_anchor")).and_then(|v| v.as_str()).map(|s| s.to_string()),
                                )
                            }
                            _ => ("all".to_string(), "RightHand".to_string(), ref_rig_arg.unwrap_or("roblox_r15").to_string(), "hold".to_string(), None, None, None),
                        };
                        let mut line = format!("grip_attach {} {} rig={} pose={}", target, limb, rig_s, pose_s);
                        if let Some(c0) = c0_s { line.push_str(&format!(" c0={}", c0)); }
                        if let Some(c1) = c1_s { line.push_str(&format!(" c1={}", c1)); }
                        if let Some(ga) = grip_s { line.push_str(&format!(" grip={}", ga)); }
                        cmds.push(line);
                    }
                }
                if !cmds.is_empty() {
                    let rep = snap.exec(&cmds.join("\n"));
                    if !rep.errors.is_empty() {
                        return tool_err(format!("ref_rig/grip_attach error: {}", rep.errors.join("; ")));
                    }
                }
                Some(snap)
            } else {
                None
            };
            let render_engine: &SceneEngine = grip_overlay_engine
                .as_ref()
                .or(profile_overlay_engine.as_ref())
                .or(r6_overlay_engine.as_ref())
                .unwrap_or(engine);
            let png = if let Some(addr) = live_addr {
                let q_enc = url_encode(quality);
                let ep = if sheet {
                    format!("/api/render-sheet.png?res={}", w)
                } else if pt {
                    format!("/api/pathtrace.png?res={}&h={}&samples={}&quality={}&alpha={}", w, h, spp, q_enc, if alpha { 1 } else { 0 })
                } else {
                    format!("/api/render.png?res={}&h={}&quality={}", w, h, q_enc)
                };
                match http_call(addr, "GET", &ep, "text/plain", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE render error: {}", e)),
                }
            } else if let Some(sspec) = shots_spec {
                render_shots_contact_png(render_engine, sspec, w.min(640), h.min(480), min_tex, sh_res)
            } else if qa_sheet {
                render_qa_sheet_png(render_engine, w, h)
            } else if let Some(mode) = aov_mode {
                let flt = aov_str.and_then(AovMode::parse_filter);
                render_aov_png_ex(render_engine, w, h, mode, flt)
            } else if sheet {
                render_sheet_png_ex(render_engine, w, axis_gizmo)
            } else if pt {
                pathtrace_png_full(render_engine, w, h, spp, min_tex, alpha)
            } else if mblur {
                render_png_motion_blur(render_engine, w, h, min_tex, sh_res)
            } else if axis_gizmo {
                let mut snap = render_engine.snapshot_for_read();
                let (eye, tgt, fov, roll) = snap.resolved_camera_full_at(snap.state.timeline.time);
                snap.state.camera.roll = roll;
                let mut rgba = render_rgba_with_cam_ex(&snap, w, h, eye, tgt, fov, true, min_tex, sh_res);
                draw_axis_gizmo_overlay_rgba(&mut rgba, w as usize, h as usize, eye, tgt, None);
                encode_png(w, h, &rgba)
            } else {
                render_png_ex(render_engine, w, h, min_tex, sh_res)
            };
            match write_file_auto(path, &png) {
                Ok(_) => {
                    let mut msg = format!(
                        "Rendered {} ({} bytes{}{}{}{})",
                        path,
                        png.len(),
                        if qa_sheet { ", 6-panel QA sheet" } else if sheet { ", 4-view sheet" } else { "" },
                        if axis_gizmo { ", axis_gizmo(+X/+Y/+Z,F=-Z)" } else { "" },
                        if alpha { ", alpha" } else { "" },
                        profile_opt.as_deref().map(|p| format!(", profile={}", p)).unwrap_or_default()
                    );
                    if !render_engine.state.rig_previews.is_empty() && live_addr.is_none() {
                        msg.push_str(&format!("\nGripPreview: {}", render_engine.compute_grip_preview_report_json()));
                    }
                    if (qa_json || is_realistic_profile) && live_addr.is_none() {
                        let mut snap = render_engine.snapshot_for_read();
                        let (eye, tgt, fov, roll) = snap.resolved_camera_full_at(snap.state.timeline.time);
                        snap.state.camera.roll = roll;
                        let rgba = render_rgba_with_cam_ex(&snap, w, h, eye, tgt, fov, true, min_tex, sh_res);
                        if qa_json {
                            msg.push_str(&format!("\nQA: {}", compute_render_qa_json(&rgba, w, h)));
                        }
                        if is_realistic_profile {
                            // Exposure / burned-albedo / low-contrast diagnostic aligned with Studio LightingStyle = Realistic
                            let n_px = (w as usize * h as usize).max(1);
                            let mut clipped = 0usize;
                            let mut crushed = 0usize;
                            let mut sum_l = 0.0f64;
                            let mut sum_l2 = 0.0f64;
                            for px in rgba.chunks_exact(4) {
                                let mx = px[0].max(px[1]).max(px[2]);
                                let l = (0.2126 * px[0] as f64 + 0.7152 * px[1] as f64 + 0.0722 * px[2] as f64) / 255.0;
                                if mx >= 250 { clipped += 1; }
                                if l <= 0.032 { crushed += 1; }
                                sum_l += l;
                                sum_l2 += l * l;
                            }
                            let clip_pct = ((clipped as f64 / n_px as f64) * 10000.0).round() / 100.0;
                            let crush_pct = ((crushed as f64 / n_px as f64) * 10000.0).round() / 100.0;
                            let mean_l = ((sum_l / n_px as f64) * 1000.0).round() / 1000.0;
                            let rms_c = (((sum_l2 / n_px as f64) - (sum_l / n_px as f64).powi(2)).max(0.0).sqrt() * 1000.0).round() / 1000.0;
                            let mut warns: Vec<&str> = Vec::new();
                            if clip_pct > 6.0 {
                                warns.push("Burned/clipped highlights (>6%) under LightingStyle=Realistic -> darken albedo below #dcdcdc or increase roughness");
                            }
                            if rms_c < 0.12 {
                                warns.push("Low tonal contrast (RMS < 0.12) under LightingStyle=Realistic -> deepen cavity/roughness separation");
                            }
                            msg.push_str(&format!(
                                "\nEXPOSURE_QA: {}",
                                json!({
                                    "profile": profile_opt.as_deref().unwrap_or("roblox_realistic"),
                                    "lighting_style": "Realistic",
                                    "tonemap": "ACES_Realistic",
                                    "clipped_highlights_pct": clip_pct,
                                    "crushed_shadows_pct": crush_pct,
                                    "mean_luma": mean_l,
                                    "rms_contrast": rms_c,
                                    "albedo_burned": clip_pct > 6.0,
                                    "low_contrast": rms_c < 0.12,
                                    "warnings": warns
                                })
                            ));
                        }
                    }
                    if inline_img {
                        json!({
                            "content": [
                                { "type": "text", "text": msg },
                                { "type": "image", "data": encode_base64(&png), "mimeType": "image/png" }
                            ]
                        })
                    } else {
                        tool_ok(msg)
                    }
                }
                Err(e) => tool_err(format!("Render error: {}", e)),
            }
        }
        "scene_vfx_flipbook" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("fireball");
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("vfx_flipbook.png");
            let cols = (args.get("cols").and_then(|v| v.as_u64()).unwrap_or(4) as u32).clamp(1, 16);
            let rows = (args.get("rows").and_then(|v| v.as_u64()).unwrap_or(4) as u32).clamp(1, 16);
            let cell = (args.get("cell").and_then(|v| v.as_u64()).unwrap_or(128) as u32).clamp(16, 512);
            let use_fluid = args.get("fluid").and_then(|v| v.as_bool()).unwrap_or(false);
            if use_fluid {
                let preset = args.get("name").and_then(|v| v.as_str()).unwrap_or("fire");
                let grid_res = (args.get("grid_res").or_else(|| args.get("res")).and_then(|v| v.as_u64()).unwrap_or(64) as usize).clamp(32, 96);
                let (alb, nrm, mot) = crate::vfx::fluid::render_fluid_flipbook_maps(preset, grid_res, cols, rows, cell);
                let stem = path.strip_suffix(".png").unwrap_or(path);
                let p_alb = format!("{}_albedo.png", stem);
                let p_nrm = format!("{}_normal.png", stem);
                let p_mot = format!("{}_motion.png", stem);
                if let Err(e) = write_file_auto(&p_alb, &alb).and_then(|_| write_file_auto(&p_nrm, &nrm)).and_then(|_| write_file_auto(&p_mot, &mot)) {
                    return tool_err(format!("Fluid flipbook write error: {}", e));
                }
                return tool_ok(format!(
                    "Exported 2D Stable Fluids '{}' ({}x{} @ {}px, grid={}): {}, {}, {}",
                    preset, cols, rows, cell, grid_res, p_alb, p_nrm, p_mot
                ));
            }
            let mode = FlipbookMode::parse(args.get("mode").and_then(|v| v.as_str()).unwrap_or("neutral_rgba"));
            let style = FlipbookStyle::parse(args.get("style").and_then(|v| v.as_str()).unwrap_or("default"));
            let ink_outline = args.get("ink_outline").and_then(|v| v.as_bool()).unwrap_or(false);
            let maps = args.get("maps").and_then(|v| v.as_bool()).unwrap_or(false);
            if maps && live_addr.is_none() {
                let stack = engine.state.vfx_stacks.get(name).cloned().unwrap_or_else(|| vfx_template_stack(name, name));
                let (alb, nrm, mot) = render_vfx_flipbook_maps_styled(&stack, cols, rows, cell, stack.duration, mode, style);
                let stem = path.strip_suffix(".png").unwrap_or(path);
                let p_nrm = format!("{}_normal.png", stem);
                let p_mot = format!("{}_motion.png", stem);
                if let Err(e) = write_file_auto(path, &alb).and_then(|_| write_file_auto(&p_nrm, &nrm)).and_then(|_| write_file_auto(&p_mot, &mot)) {
                    return tool_err(format!("Flipbook maps write error: {}", e));
                }
                return tool_ok(format!(
                    "Exported seamless VFX flipbook suite ({}x{} @ {}px, {:?}, {:?}): {}, {}, {}",
                    cols, rows, cell, mode, style, path, p_nrm, p_mot
                ));
            }
            let png = if let Some(addr) = live_addr {
                let ep = format!("/api/vfx/flipbook.png?name={}&cols={}&rows={}&cell={}", url_encode(name), cols, rows, cell);
                match http_call(addr, "GET", &ep, "text/plain", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE flipbook error: {}", e)),
                }
            } else {
                let stack = engine.state.vfx_stacks.get(name).cloned().unwrap_or_else(|| vfx_template_stack(name, name));
                if ink_outline {
                    let (w, h, mut rgba) = crate::vfx::render_vfx_flipbook_rgba_masked(
                        &stack, cols, rows, cell, stack.duration, mode, style, crate::vfx::FlipbookMask::Radial,
                    );
                    let thick = (cell / 48).clamp(1, 3);
                    crate::vfx::apply_flipbook_ink_outline(&mut rgba, w, h, cols, rows, thick);
                    encode_png(w, h, &rgba)
                } else {
                    render_vfx_flipbook_png_styled(&stack, cols, rows, cell, stack.duration, mode, style)
                }
            };
            match write_file_auto(path, &png) {
                Ok(_) => tool_ok(format!("Exported seamless VFX flipbook {} ({}x{} @ {}px, {:?}, {:?}, {} bytes)", path, cols, rows, cell, mode, style, png.len())),
                Err(e) => tool_err(format!("Flipbook error: {}", e)),
            }
        }
        "vfx_fluid" => {
            let preset = args.get("preset").or_else(|| args.get("name")).and_then(|v| v.as_str()).unwrap_or("fire");
            let prefix = args.get("out_prefix").or_else(|| args.get("path")).and_then(|v| v.as_str()).unwrap_or("fluid");
            let grid_res = (args.get("res").or_else(|| args.get("grid_res")).and_then(|v| v.as_u64()).unwrap_or(64) as usize).clamp(32, 96);
            let cols = (args.get("cols").and_then(|v| v.as_u64()).unwrap_or(4) as u32).clamp(1, 16);
            let rows = (args.get("rows").and_then(|v| v.as_u64()).unwrap_or(4) as u32).clamp(1, 16);
            let cell = (args.get("cell").and_then(|v| v.as_u64()).unwrap_or(128) as u32).clamp(16, 512);
            let (alb, nrm, mot) = crate::vfx::fluid::render_fluid_flipbook_maps(preset, grid_res, cols, rows, cell);
            let stem = prefix.strip_suffix(".png").unwrap_or(prefix);
            let p_alb = format!("{}_albedo.png", stem);
            let p_nrm = format!("{}_normal.png", stem);
            let p_mot = format!("{}_motion.png", stem);
            if let Err(e) = write_file_auto(&p_alb, &alb).and_then(|_| write_file_auto(&p_nrm, &nrm)).and_then(|_| write_file_auto(&p_mot, &mot)) {
                return tool_err(format!("Fluid flipbook write error: {}", e));
            }
            tool_ok(format!(
                "Exported 2D Stable Fluids '{}' ({}x{} @ {}px, grid={}): {}, {}, {}",
                preset, cols, rows, cell, grid_res, p_alb, p_nrm, p_mot
            ))
        }
        "scene_vfx_sheet" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("vfx_sheet.png");
            let cols = args.get("cols").and_then(|v| v.as_u64()).unwrap_or(2) as u32;
            let rows = args.get("rows").and_then(|v| v.as_u64()).unwrap_or(2) as u32;
            let cell = args.get("cell").and_then(|v| v.as_u64()).unwrap_or(320) as u32;
            let inline = args.get("inline_image").and_then(|v| v.as_bool()).unwrap_or(false);
            let png = if let Some(addr) = live_addr {
                let ep = format!("/api/vfx/sheet.png?cols={}&rows={}&cell={}", cols, rows, cell);
                match http_call(addr, "GET", &ep, "application/octet-stream", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE vfx sheet error: {}", e)),
                }
            } else {
                render_vfx_time_sheet_png(engine, cols, rows, cell)
            };
            match write_file_auto(path, &png) {
                Ok(_) => {
                    let msg = format!("Rendered VFX time sheet {}x{} @ {}px -> {} ({} bytes)", cols, rows, cell, path, png.len());
                    if inline {
                        json!({
                            "content": [
                                { "type": "text", "text": msg },
                                { "type": "image", "data": encode_base64(&png), "mimeType": "image/png" }
                            ]
                        })
                    } else {
                        tool_ok(msg)
                    }
                }
                Err(e) => tool_err(format!("VFX sheet error: {}", e)),
            }
        }
        "scene_export_game" => {
            let target = args.get("engine").and_then(|v| v.as_str()).unwrap_or("godot");
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("asset_pack.zip");
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("meshforge_asset");
            let gopts = GameExportOptions {
                pbr_res: args.get("pbr_res").and_then(|v| v.as_u64()).unwrap_or(1024).clamp(256, 2048) as u32,
                bake_ao: args.get("bake_ao").and_then(|v| v.as_bool()).unwrap_or(false),
            };
            if path.to_lowercase().ends_with(".zip") {
                let bytes = if let Some(addr) = live_addr {
                    let ep = format!("/api/export/{}?name={}", url_encode(target), url_encode(name));
                    match http_call(addr, "GET", &ep, "text/plain", None) {
                        Ok(b) => b,
                        Err(e) => return tool_err(format!("LIVE game export error: {}", e)),
                    }
                } else {
                    export_game_zip_ex(engine, target, name, &gopts)
                };
                match write_file_auto(path, &bytes) {
                    Ok(_) => tool_ok(format!("Exported {} game pack {} ({} bytes, pbr={}px, bake_ao={})", target, path, bytes.len(), gopts.pbr_res, gopts.bake_ao)),
                    Err(e) => tool_err(format!("Export error: {}", e)),
                }
            } else if let Some(addr) = live_addr {
                let payload = json!({ "engine": target, "dir": path, "name": name }).to_string();
                match http_call(addr, "POST", "/api/export/sync", "application/json", Some(payload.as_bytes())) {
                    Ok(body) => match serde_json::from_slice::<Value>(&body) {
                        Ok(v) if v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false) => {
                            let n = v.get("bytes").and_then(|x| x.as_u64()).unwrap_or(0);
                            tool_ok(format!("Exported {} game folder {} [LIVE] ({} bytes)", target, path, n))
                        }
                        Ok(v) => tool_err(format!("LIVE export error: {}", v.get("error").and_then(|x| x.as_str()).unwrap_or("unknown"))),
                        Err(e) => tool_err(format!("LIVE invalid JSON: {}", e)),
                    },
                    Err(e) => tool_err(format!("LIVE export sync error: {}", e)),
                }
            } else {
                match export_game_dir_ex(engine, target, name, path, &gopts) {
                    Ok(n) => tool_ok(format!("Exported {} game folder {} ({} bytes, pbr={}px, bake_ao={})", target, path, n, gopts.pbr_res, gopts.bake_ao)),
                    Err(e) => tool_err(format!("Export error: {}", e)),
                }
            }
        }
        "scene_spritesheet" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("spritesheet.png");
            let cols = args.get("cols").and_then(|v| v.as_u64()).unwrap_or(4) as u32;
            let rows = args.get("rows").and_then(|v| v.as_u64()).unwrap_or(2) as u32;
            let cell = args.get("cell").and_then(|v| v.as_u64()).unwrap_or(192) as u32;
            let alpha = args.get("alpha").and_then(|v| v.as_bool()).unwrap_or(true);
            let turntable = args.get("turntable").and_then(|v| v.as_bool()).unwrap_or(false);
            let bytes = if let Some(addr) = live_addr {
                let q = format!(
                    "/api/anim/spritesheet.png?cols={}&rows={}&cell={}&alpha={}&turntable={}",
                    cols, rows, cell, if alpha { 1 } else { 0 }, if turntable { 1 } else { 0 }
                );
                match http_call(addr, "GET", &q, "application/octet-stream", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE spritesheet error: {}", e)),
                }
            } else {
                render_anim_spritesheet_png(engine, cols, rows, cell, alpha, turntable)
            };
            match write_file_auto(path, &bytes) {
                Ok(_) => tool_ok(format!("Rendered spritesheet {}x{} -> {} ({} bytes)", cols, rows, path, bytes.len())),
                Err(e) => tool_err(format!("Write error: {}", e)),
            }
        }
        "scene_video" => {
            let mut opts = crate::video::VideoOptions::default();
            opts.out_path = args.get("path").and_then(|v| v.as_str()).unwrap_or("out.avi").to_string();
            opts.width = args.get("width").and_then(|v| v.as_u64()).unwrap_or(1280) as u32;
            opts.height = args.get("height").and_then(|v| v.as_u64()).unwrap_or((opts.width as u64 * 9 / 16).max(64)) as u32;
            opts.fps = args.get("fps").and_then(|v| v.as_u64()).unwrap_or(30) as u32;
            opts.quality = args.get("quality").and_then(|v| v.as_str()).unwrap_or("high").to_string();
            opts.pathtrace = args.get("pathtrace").and_then(|v| v.as_bool()).unwrap_or(false);
            opts.samples = args.get("samples").and_then(|v| v.as_u64()).unwrap_or(16) as u32;
            opts.motion_blur = args.get("motion_blur").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            opts.shutter = args.get("shutter").and_then(|v| v.as_f64()).unwrap_or(0.5) as f32;
            opts.crf = args.get("crf").and_then(|v| v.as_u64()).unwrap_or(18) as u32;
            opts.keep_frames = args.get("keep_frames").and_then(|v| v.as_str()).map(|s| s.to_string());
            opts.clip = args.get("clip").and_then(|v| v.as_str()).map(|s| s.to_string());
            opts.duration_override = args.get("duration").and_then(|v| v.as_f64()).map(|d| d as f32);
            opts.quiet = true;
            if let Some(a) = args.get("audio").and_then(|v| v.as_str()) {
                opts.audio = match a.to_ascii_lowercase().as_str() {
                    "none" | "off" | "0" => crate::video::AudioMode::None,
                    "auto" => crate::video::AudioMode::Auto,
                    _ => crate::video::AudioMode::File(a.to_string()),
                };
            }
            let res = if let Some(sb_val) = args.get("storyboard") {
                let (spec, bdir) = if let Some(p) = sb_val.as_str() {
                    let raw = match fs::read_to_string(p) {
                        Ok(s) => s,
                        Err(e) => return tool_err(format!("Failed reading storyboard '{}': {}", p, e)),
                    };
                    let sp: crate::video::StoryboardSpec = match serde_json::from_str(&raw) {
                        Ok(s) => s,
                        Err(e) => return tool_err(format!("Invalid storyboard JSON: {}", e)),
                    };
                    (sp, std::path::Path::new(p).parent().map(|d| d.to_path_buf()))
                } else {
                    match serde_json::from_value::<crate::video::StoryboardSpec>(sb_val.clone()) {
                        Ok(sp) => (sp, None),
                        Err(e) => return tool_err(format!("Invalid storyboard object: {}", e)),
                    }
                };
                crate::video::render_storyboard_video(&spec, bdir.as_deref(), &opts)
            } else if let Some(fpath) = args.get("file").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                let mut tmp = SceneEngine::empty();
                if let Err(e) = tmp.load_input_file(fpath) {
                    return tool_err(e);
                }
                crate::video::render_scene_video(&tmp, &opts)
            } else {
                crate::video::render_scene_video(engine, &opts)
            };
            match res {
                Ok(r) => tool_ok(serde_json::to_string_pretty(&r).unwrap_or_default()),
                Err(e) => tool_err(format!("scene_video error: {}", e)),
            }
        }
        "scene_gif" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("animation.gif");
            let w = args.get("width").and_then(|v| v.as_u64()).unwrap_or(360) as u32;
            let h = args.get("height").and_then(|v| v.as_u64()).unwrap_or((w as u64 * 3 / 4).max(96)) as u32;
            let frames = args.get("frames").and_then(|v| v.as_u64()).unwrap_or(24) as u32;
            let fps = args.get("fps").and_then(|v| v.as_u64()).unwrap_or(24) as u32;
            let turntable = args.get("turntable").and_then(|v| v.as_bool()).unwrap_or(false);
            let mblur = args.get("motion_blur").and_then(|v| v.as_bool()).unwrap_or(false);
            let camera = args.get("camera").and_then(|v| v.as_str()).unwrap_or("current").to_string();
            let bg = args.get("bg").and_then(|v| v.as_str()).map(|s| s.to_string());
            let grid = args.get("grid").and_then(|v| v.as_bool()).unwrap_or(false);
            let use_custom = camera != "current" || bg.is_some() || grid;
            let bytes = if let Some(addr) = live_addr.filter(|_| !use_custom) {
                let q = format!(
                    "/api/anim/loop.gif?res={}&h={}&frames={}&fps={}&turntable={}&motion_blur={}",
                    w, h, frames, fps, if turntable { 1 } else { 0 }, if mblur { 1 } else { 0 }
                );
                match http_call(addr, "GET", &q, "application/octet-stream", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE gif error: {}", e)),
                }
            } else {
                render_anim_gif_opts(engine, &GifOptions {
                    width: w, height: h, frames, fps, turntable, motion_blur: mblur,
                    camera: camera.clone(), bg, grid,
                })
            };
            match write_file_auto(path, &bytes) {
                Ok(_) => tool_ok(format!("Rendered GIF {}x{} ({}f@{}fps, cam={}{}) -> {} ({} bytes)", w, h, frames, fps, camera, if mblur { ", motion_blur" } else { "" }, path, bytes.len())),
                Err(e) => tool_err(format!("Write error: {}", e)),
            }
        }
        "scene_filmstrip" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("filmstrip.png");
            let cols = args.get("cols").and_then(|v| v.as_u64()).unwrap_or(4) as u32;
            let rows = args.get("rows").and_then(|v| v.as_u64()).unwrap_or(2) as u32;
            let cell = args.get("cell").and_then(|v| v.as_u64()).unwrap_or(256) as u32;
            let mblur = args.get("motion_blur").and_then(|v| v.as_bool()).unwrap_or(false);
            let include_markers = args.get("include_markers").and_then(|v| v.as_bool()).unwrap_or(true);
            let include_phases = args.get("include_phases").and_then(|v| v.as_bool()).unwrap_or(false);
            let camera = args.get("camera").and_then(|v| v.as_str()).unwrap_or("current").to_string();
            let views: Option<Vec<String>> = args.get("views").and_then(|v| {
                if let Some(s) = v.as_str() {
                    let parts: Vec<String> = s.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
                    if parts.is_empty() { None } else { Some(parts) }
                } else if let Some(arr) = v.as_array() {
                    let parts: Vec<String> = arr.iter().filter_map(|x| x.as_str().map(|s| s.trim().to_string())).filter(|p| !p.is_empty()).collect();
                    if parts.is_empty() { None } else { Some(parts) }
                } else {
                    None
                }
            });
            let dual_view = args.get("dual_view").and_then(|v| v.as_bool()).unwrap_or(false)
                || views.as_ref().map(|v| v.len() >= 2).unwrap_or(false);
            let bg = args.get("bg").and_then(|v| v.as_str()).map(|s| s.to_string());
            let grid = args.get("grid").and_then(|v| v.as_bool()).unwrap_or(false);
            let ref_image = args.get("ref_image").and_then(|v| v.as_str()).map(|s| s.to_string());
            let inline_img = args.get("inline_image").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut used_local_poses = false;
            if let Some(pv) = args.get("poses_json").or_else(|| args.get("poses_path")).or_else(|| args.get("poses_file")) {
                let pjson = if let Some(s) = pv.as_str() { s.to_string() } else { pv.to_string() };
                let cname = args.get("clip").and_then(|v| v.as_str()).unwrap_or("ref_imported");
                let rhint = args.get("rig_type").and_then(|v| v.as_str()).unwrap_or("auto");
                if let Err(e) = import_poses_into_scene(engine, cname, &pjson, rhint) {
                    return tool_err(e);
                }
                used_local_poses = true;
            } else if let Some(cname) = args.get("clip").and_then(|v| v.as_str()) {
                if let Some(c) = engine.state.clips.get(cname) {
                    engine.state.timeline.active_clip = cname.to_string();
                    engine.state.timeline.duration = c.duration;
                }
            }
            let custom_times: Option<Vec<f32>> = args.get("times").and_then(|v| {
                if let Some(arr) = v.as_array() {
                    let ts: Vec<f32> = arr.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
                    if ts.is_empty() { None } else { Some(ts) }
                } else if let Some(s) = v.as_str() {
                    let ts: Vec<f32> = s.split(',').filter_map(|p| p.trim().parse::<f32>().ok()).collect();
                    if ts.is_empty() { None } else { Some(ts) }
                } else {
                    None
                }
            });
            if let Some(rt) = args.get("ref_tool") {
                let cmd_str = if let Some(s) = rt.as_str() {
                    if s.trim().starts_with("ref_tool") { s.to_string() } else { format!("ref_tool {}", s) }
                } else if let Some(obj) = rt.as_object() {
                    let st = obj.get("style").or_else(|| obj.get("kind")).and_then(|v| v.as_str()).unwrap_or("rod");
                    let mut parts = vec![format!("ref_tool {}", st)];
                    for (k, v) in obj {
                        if matches!(k.as_str(), "style" | "kind") { continue; }
                        if let Some(sv) = v.as_str() {
                            parts.push(format!("{}={}", k, sv));
                        } else if let Some(nv) = v.as_f64() {
                            parts.push(format!("{}={}", k, nv));
                        } else if let Some(arr) = v.as_array() {
                            let csv: Vec<String> = arr.iter().filter_map(|x| x.as_f64().map(|f| f.to_string())).collect();
                            if !csv.is_empty() { parts.push(format!("{}={}", k, csv.join(","))); }
                        }
                    }
                    parts.join(" ")
                } else {
                    String::new()
                };
                if !cmd_str.is_empty() {
                    let _ = engine.exec(&cmd_str);
                    used_local_poses = true;
                }
            }
            let use_custom = used_local_poses || camera != "current" || dual_view || views.is_some() || bg.is_some() || grid || !include_markers || include_phases || ref_image.is_some() || custom_times.is_some();
            let bytes = if let Some(addr) = live_addr.filter(|_| !use_custom) {
                let q = format!("/api/anim/filmstrip.png?cols={}&rows={}&cell={}&motion_blur={}", cols, rows, cell, if mblur { 1 } else { 0 });
                match http_call(addr, "GET", &q, "application/octet-stream", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE filmstrip error: {}", e)),
                }
            } else {
                render_filmstrip_png_ex(engine, &FilmstripOptions {
                    cols, rows, cell, motion_blur: mblur, include_markers, include_phases,
                    camera: camera.clone(), dual_view, views: views.clone(), bg, grid, ref_image, times: custom_times, show_labels: true,
                    ..Default::default()
                })
            };
            match write_file_auto(path, &bytes) {
                Ok(_) => {
                    let msg = format!(
                        "Rendered animation filmstrip {}x{} ({}px, clip='{}', cam={}, dual_view={}, markers={}) -> {} ({} bytes)",
                        cols, rows, cell, engine.state.timeline.active_clip, camera, dual_view, include_markers, path, bytes.len()
                    );
                    if inline_img {
                        json!({
                            "content": [
                                { "type": "text", "text": msg },
                                { "type": "image", "data": encode_base64(&bytes), "mimeType": "image/png" }
                            ]
                        })
                    } else {
                        tool_ok(msg)
                    }
                }
                Err(e) => tool_err(format!("Write error: {}", e)),
            }
        }
        "scene_vfx_audit" => {
            let samples = args.get("samples").and_then(|v| v.as_u64()).unwrap_or(12) as usize;
            let auto_fix = args.get("auto_fix").and_then(|v| v.as_bool()).unwrap_or(false);
            let fb_paths: Vec<String> = args.get("flipbook_paths")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            let ws_root = args.get("workspace_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            if let Some(addr) = live_addr.filter(|_| fb_paths.is_empty() && ws_root.is_none()) {
                let res = if auto_fix {
                    http_call(addr, "POST", "/api/vfx/autofix", "application/json", Some(b"{}"))
                } else {
                    let ep = format!("/api/vfx/audit?samples={}", samples);
                    http_call(addr, "GET", &ep, "application/json", None)
                };
                match res {
                    Ok(body) => tool_ok(String::from_utf8_lossy(&body).into_owned()),
                    Err(e) => tool_err(format!("LIVE vfx_audit error: {}", e)),
                }
            } else {
                let fixed = if auto_fix { engine.auto_fix_vfx() } else { Vec::new() };
                let mut aud = engine.audit_vfx_ex(samples, &fb_paths, ws_root);
                if auto_fix {
                    if let Some(obj) = aud.as_object_mut() {
                        obj.insert("auto_fixed".into(), json!(fixed));
                    }
                }
                tool_ok(serde_json::to_string_pretty(&aud).unwrap_or_default())
            }
        }
        "scene_anim_audit" => {
            let samples = args.get("samples").and_then(|v| v.as_u64()).unwrap_or(16) as usize;
            let auto_fix = args.get("fix").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut used_local_poses = false;
            if let Some(pv) = args.get("poses_json").or_else(|| args.get("poses_path")).or_else(|| args.get("poses_file")) {
                let pjson = if let Some(s) = pv.as_str() { s.to_string() } else { pv.to_string() };
                let cname = args.get("clip").and_then(|v| v.as_str()).unwrap_or("ref_imported");
                let rhint = args.get("rig_type").and_then(|v| v.as_str()).unwrap_or("auto");
                if let Err(e) = import_poses_into_scene(engine, cname, &pjson, rhint) {
                    return tool_err(e);
                }
                used_local_poses = true;
            } else if let Some(cname) = args.get("clip").and_then(|v| v.as_str()) {
                if let Some(c) = engine.state.clips.get(cname) {
                    engine.state.timeline.active_clip = cname.to_string();
                    engine.state.timeline.duration = c.duration;
                }
            }
            if let Some(rt) = args.get("ref_tool") {
                let cmd_str = if let Some(s) = rt.as_str() {
                    if s.trim().starts_with("ref_tool") { s.to_string() } else { format!("ref_tool {}", s) }
                } else if let Some(obj) = rt.as_object() {
                    let st = obj.get("style").or_else(|| obj.get("kind")).and_then(|v| v.as_str()).unwrap_or("rod");
                    let mut parts = vec![format!("ref_tool {}", st)];
                    for (k, v) in obj {
                        if matches!(k.as_str(), "style" | "kind") { continue; }
                        if let Some(sv) = v.as_str() {
                            parts.push(format!("{}={}", k, sv));
                        } else if let Some(nv) = v.as_f64() {
                            parts.push(format!("{}={}", k, nv));
                        } else if let Some(arr) = v.as_array() {
                            let csv: Vec<String> = arr.iter().filter_map(|x| x.as_f64().map(|f| f.to_string())).collect();
                            if !csv.is_empty() { parts.push(format!("{}={}", k, csv.join(","))); }
                        }
                    }
                    parts.join(" ")
                } else {
                    String::new()
                };
                if !cmd_str.is_empty() {
                    let _ = engine.exec(&cmd_str);
                    used_local_poses = true;
                }
            }
            if let Some(addr) = live_addr.filter(|_| !used_local_poses) {
                let ep = format!("/api/anim/audit?samples={}&fix={}", samples, if auto_fix { 1 } else { 0 });
                match http_call(addr, "GET", &ep, "application/json", None) {
                    Ok(body) => tool_ok(String::from_utf8_lossy(&body).into_owned()),
                    Err(e) => tool_err(format!("LIVE anim_audit error: {}", e)),
                }
            } else {
                let res = if auto_fix { engine.audit_animation_fix(samples) } else { engine.audit_animation(samples) };
                tool_ok(serde_json::to_string_pretty(&res).unwrap_or_default())
            }
        }
        "scene_rig_info" => {
            let rig_filter = args.get("rig").and_then(|v| v.as_str());
            if let Some(addr) = live_addr {
                let ep = match rig_filter {
                    Some(f) => format!("/api/rig/info?id={}", url_encode(f)),
                    None => "/api/rig/info".to_string(),
                };
                match http_call(addr, "GET", &ep, "application/json", None) {
                    Ok(body) => tool_ok(String::from_utf8_lossy(&body).into_owned()),
                    Err(e) => tool_err(format!("LIVE rig_info error: {}", e)),
                }
            } else {
                tool_ok(serde_json::to_string_pretty(&engine.rig_info_json(rig_filter)).unwrap_or_default())
            }
        }
        "scene_bake_maps" => {
            let obj_id = args.get("object").and_then(|v| v.as_str()).unwrap_or("");
            let high_id = args.get("high_object").and_then(|v| v.as_str());
            let prefix = args.get("out_prefix").and_then(|v| v.as_str()).unwrap_or("baked");
            let res = args.get("res").and_then(|v| v.as_u64()).unwrap_or(512).clamp(128, 2048) as u32;
            let cage = args.get("cage").and_then(|v| v.as_f64()).unwrap_or(0.06) as f32;
            let samples = args.get("samples").and_then(|v| v.as_u64()).unwrap_or(32).clamp(4, 256) as u32;
            let maps_str = args.get("maps").and_then(|v| v.as_str()).unwrap_or("ao,curv,normal").to_lowercase();
            let want_thick = args.get("thickness").and_then(|v| v.as_bool()).unwrap_or(false)
                || maps_str.contains("thickness") || maps_str.contains("thick");
            let Some(obj) = engine.state.objects.iter().find(|o| o.id == obj_id).cloned() else {
                return tool_err(format!("scene_bake_maps: object '{}' not found", obj_id));
            };
            let mut low = (*engine.get_object_mesh(&obj)).clone();
            if crate::mesh::has_degenerate_uvs(&low) {
                crate::mesh::smart_uv_unwrap(&mut low, 66.0, 0.01);
            }
            let mut low_w = low.clone();
            low_w.transform(engine.world_matrix(obj_id));
            let (high_m, high_wm) = if let Some(hid) = high_id {
                if let Some(hobj) = engine.state.objects.iter().find(|o| o.id == hid).cloned() {
                    ((*engine.get_object_mesh(&hobj)).clone(), engine.world_matrix(hid))
                } else {
                    (low.clone(), engine.world_matrix(obj_id))
                }
            } else {
                (low.clone(), engine.world_matrix(obj_id))
            };
            let mut baked = Vec::new();
            if maps_str.contains("ao") {
                let ao_rgba = crate::mesh::bake_high_to_low_ao_rgba(&low_w, &high_m, high_wm, res, samples);
                let ao_path = format!("{}_ao.png", prefix);
                let _ = write_file_auto(&ao_path, encode_png(res, res, &ao_rgba));
                baked.push(format!("BVH AO ({})", ao_path));
            }
            if maps_str.contains("curv") {
                let curv_rgba = crate::mesh::bake_curvature_rgba(&low, res);
                let curv_path = format!("{}_curvature.png", prefix);
                let _ = write_file_auto(&curv_path, encode_png(res, res, &curv_rgba));
                baked.push(format!("Curvature ({})", curv_path));
            }
            if want_thick {
                let th_rgba = crate::mesh::bake_high_to_low_thickness_rgba(&low_w, &high_m, high_wm, res, samples);
                let th_path = format!("{}_thickness.png", prefix);
                let _ = write_file_auto(&th_path, encode_png(res, res, &th_rgba));
                baked.push(format!("Thickness ({})", th_path));
            }
            if high_id.is_some() && maps_str.contains("normal") {
                let mut high_w = high_m;
                high_w.transform(high_wm);
                let nrm_rgba = crate::mesh::bake_high_to_low_normal_rgba(&low_w, &high_w, res, cage);
                let nrm_path = format!("{}_normal.png", prefix);
                let _ = write_file_auto(&nrm_path, encode_png(res, res, &nrm_rgba));
                baked.push(format!("High->Low Normal ({})", nrm_path));
            }
            tool_ok(format!("Baked {}x{} ({} spp): {}", res, res, samples, baked.join(" + ")))
        }
        "scene_audit" => {
            let autofix = args.get("autofix").and_then(|v| v.as_bool()).unwrap_or(false);
            let verbose = args.get("verbose").and_then(|v| v.as_bool())
                .unwrap_or_else(|| !args.get("summary").and_then(|v| v.as_bool()).unwrap_or(true));
            let budget_prof = args.get("budget").and_then(|v| v.as_str()).filter(|s| !s.is_empty());
            if let Some(addr) = live_addr {
                let ep = format!("/api/audit?autofix={}&verbose={}", if autofix { 1 } else { 0 }, if verbose { 1 } else { 0 });
                let method = if autofix { "POST" } else { "GET" };
                match http_call(addr, method, &ep, "application/json", None) {
                    Ok(body) => tool_ok(String::from_utf8_lossy(&body).into_owned()),
                    Err(e) => tool_err(format!("LIVE audit error: {}", e)),
                }
            } else {
                let mut rep = if autofix { engine.audit_scene_autofix_ex(verbose) } else { engine.audit_scene_ex(verbose) };
                if let Some(bp) = budget_prof {
                    rep["budget"] = engine.budget_check(bp);
                }
                tool_ok(serde_json::to_string_pretty(&rep).unwrap_or_default())
            }
        }
        "scene_anchors" => {
            let obj_filter = args.get("object").and_then(|v| v.as_str());
            if let Some(addr) = live_addr {
                let ep = match obj_filter {
                    Some(f) => format!("/api/anchors?id={}", url_encode(f)),
                    None => "/api/anchors".to_string(),
                };
                match http_call(addr, "GET", &ep, "application/json", None) {
                    Ok(body) => tool_ok(String::from_utf8_lossy(&body).into_owned()),
                    Err(e) => tool_err(format!("LIVE anchors error: {}", e)),
                }
            } else {
                tool_ok(serde_json::to_string_pretty(&engine.object_anchors_json(obj_filter)).unwrap_or_default())
            }
        }
        "scene_diff" => {
            let ref_path = args.get("ref_path").and_then(|v| v.as_str()).unwrap_or("");
            let heatmap_path = args.get("heatmap_path").and_then(|v| v.as_str());
            let Ok(ref_bytes) = fs::read(ref_path) else {
                return tool_err(format!("Cannot read ref_path '{}'", ref_path));
            };
            let Some((rw, rh, ref_rgba)) = crate::ui_maker::decode_image_rgba(&ref_bytes) else {
                return tool_err("ref_path must be a valid PNG/JPEG/WebP".into());
            };
            let cand_bytes = if let Some(rp) = args.get("render_path").and_then(|v| v.as_str()) {
                match fs::read(rp) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("Cannot read render_path '{}': {}", rp, e)),
                }
            } else if let Some(addr) = live_addr {
                let q = format!("/api/render.png?res={}&h={}", rw.clamp(64, 1024), rh.clamp(64, 1024));
                match http_call(addr, "GET", &q, "application/octet-stream", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE render error: {}", e)),
                }
            } else {
                render_png_ex(engine, rw.clamp(64, 1024), rh.clamp(64, 1024), 256, 512)
            };
            let Some((cw, ch, cand_rgba)) = crate::ui_maker::decode_image_rgba(&cand_bytes) else {
                return tool_err("Candidate image is not a valid PNG/JPEG/WebP".into());
            };
            let (rep, hmap) = crate::render::qa_diff::compare_rgba_vs_ref(
                &cand_rgba, cw, ch, &ref_rgba, rw, rh, heatmap_path.is_some(),
            );
            if let (Some(hp), Some(png)) = (heatmap_path, hmap) {
                crate::mcp_roblox::ensure_parent_dir(hp);
                let _ = fs::write(hp, png);
            }
            tool_ok(serde_json::to_string_pretty(&rep).unwrap_or_default())
        }
        _ => tool_err(format!("Unknown tool '{}'", name)),
    }
}
