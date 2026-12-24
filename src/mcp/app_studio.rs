// Native Antigravity 2.0 MCP App Server Support (SEP-1865: Zero-Port / Zero-Browser Studio Panel)
// Serves `ui://meshforge/studio.html` (`text/html;profile=mcp-app`), `meshforge_studio` entrypoint tool
// (`aux_pane` + `global`), and app-only `meshforge_studio_action` tool for live 3D/Rig/VFX WebGL2 streaming,
// CPU PBR/AOV/VFX-sheet previews, live 2D UI preview, live SFX audio/spectrogram, and real-time AI feed.

use serde_json::{json, Value};
use std::collections::HashMap;

use crate::export::{export_fbx, export_glb, export_obj, export_stl};
use crate::game_export::build_roblox_pack;
use crate::lod::decimate_to_budget;
use crate::math::Vec3;
use crate::mcp_roblox::write_file_auto;
use crate::mcp_ui::session_ui_pool;
use crate::particles::evaluate_emitter_at;
use crate::render::{render_aov_png_ex, render_png_ex, render_vfx_time_sheet_png, AovMode};
use crate::scene::SceneEngine;
use crate::sfx::{
    audit_sfx_buffer, autofix_sfx_buffer, encode_wav, parse_sfx_dsl_with_base, render_sfx_spec,
    render_spectrogram_png, WavBitDepth,
};
use crate::textures::hex_to_rgb_f32;
use crate::ui_maker::{
    audit_ui_spec, build_ui_from_dsl, compute_ui_dimensions, encode_base64, exec_ui_dsl,
    render_dual_roblox_preview_png, render_ui_grid_png,
};

use super::app_preview::{
    handle_meshforge_preview, preview_resource_entry, preview_tool_schema, read_preview_resource,
    PREVIEW_APP_URI,
};
use super::app_studio_bus::{
    load_3d_file_into_fresh_engine, poll_bus_light, poll_external_activity,
    render_project_preview_cached,
};
use super::app_studio_live::{
    get_live_sfx_snapshot, get_live_ui_snapshot, get_media_item_json, live_hub_state_fields,
    record_live_media, record_live_sfx, record_live_ui, resolve_workspace_path,
    scan_workspace_files_cached, update_live_3d_stats,
};
use super::app_studio_projects::is_mesh_file_ext;

pub(super) const STUDIO_APP_URI: &str = "ui://meshforge/studio.html";
pub(super) const STUDIO_APP_MIME: &str = "text/html;profile=mcp-app";
const EMBEDDED_STUDIO_HTML: &str = include_str!("../../plugins/meshforge/app/studio.html");
const EMBEDDED_LOGO_SVG: &[u8] = include_bytes!("../../plugins/meshforge/assets/logo.svg");

pub(super) fn studio_icons_json() -> Value {
    let data_uri = format!("data:image/svg+xml;base64,{}", encode_base64(EMBEDDED_LOGO_SVG));
    json!([{
        "src": data_uri,
        "mimeType": "image/svg+xml",
        "sizes": ["any"]
    }])
}

pub(super) fn studio_resources_list() -> Value {
    json!({
        "resources": [
            {
                "uri": STUDIO_APP_URI,
                "name": "MeshForge Studio",
                "description": "Live Multi-AI Monitor, interactive 3D/Rig/VFX WebGL2 viewport, CPU PBR/AOV, 2D UI canvas, SFX audio player & real-time activity.",
                "mimeType": STUDIO_APP_MIME,
                "icons": studio_icons_json(),
                "_meta": { "ui": { "prefersBorder": false } }
            },
            preview_resource_entry()
        ]
    })
}

pub(super) fn read_studio_resource(uri: &str) -> Result<Value, (i32, String)> {
    if uri == PREVIEW_APP_URI {
        return Ok(read_preview_resource());
    }
    if uri != STUDIO_APP_URI {
        return Err((-32602, format!("Unknown resource URI: {}", uri)));
    }
    let html = std::env::var("MESHFORGE_APP_HTML")
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_else(|| EMBEDDED_STUDIO_HTML.to_string());
    Ok(json!({
        "contents": [{
            "uri": STUDIO_APP_URI,
            "mimeType": STUDIO_APP_MIME,
            "text": html,
            "_meta": { "ui": { "prefersBorder": false } }
        }]
    }))
}

pub(super) fn studio_tool_schemas() -> Vec<Value> {
    vec![
        json!({
            "name": "meshforge_studio",
            "title": "MeshForge Studio",
            "description": "MeshForge Studio monitor.",
            "_meta": {
                "ui": { "resourceUri": STUDIO_APP_URI },
                "com.google.antigravity/ui": {
                    "entrypoints": [
                        { "type": "aux_pane", "title": "MeshForge Studio", "hideFloatingComposer": true },
                        { "type": "global", "title": "MeshForge Studio" }
                    ]
                }
            },
            "inputSchema": { "type": "object", "properties": { "file": { "type": "string" }, "dsl": { "type": "string" } } }
        }),
        preview_tool_schema(),
        json!({
            "name": "meshforge_studio_action",
            "description": "App RPC.",
            "_meta": { "ui": { "visibility": ["app"] } },
            "inputSchema": { "type": "object" }
        }),
    ]
}

fn bone_rgb(name: &str) -> [f32; 3] {
    let low = name.to_ascii_lowercase();
    if low.ends_with("_l") || low.contains("left") {
        [0.24, 0.92, 1.0] // Cyan = Left
    } else if low.ends_with("_r") || low.contains("right") {
        [1.0, 0.63, 0.20] // Orange = Right
    } else {
        [1.0, 0.94, 0.30] // Yellow = Spine / Center
    }
}

pub(super) fn build_studio_state_json(engine: &SceneEngine, force_files: bool) -> Value {
    let mut total_tris = 0usize;
    let mut objs = Vec::with_capacity(engine.state.objects.len().min(200));
    for o in &engine.state.objects {
        if !o.visible || o.is_ref {
            continue;
        }
        let m = engine.get_object_mesh(o);
        let tris = m.indices.len() / 3;
        total_tris += tris;
        if objs.len() < 200 {
            objs.push(json!({
                "id": o.id,
                "kind": o.kind,
                "mat": o.material,
                "tris": tris
            }));
        }
    }
    let mats: Vec<Value> = engine
        .state
        .materials
        .values()
        .take(80)
        .map(|m| {
            json!({
                "id": m.id,
                "color": m.color,
                "rough": (m.roughness * 100.0).round() / 100.0,
                "metal": (m.metallic * 100.0).round() / 100.0,
                "emissive": m.emissive,
                "em_int": (m.emissive_intensity * 100.0).round() / 100.0,
                "blend": m.blend
            })
        })
        .collect();
    let total_bones: usize = engine.state.rigs.values().map(|r| r.bones.len()).sum();
    let rigs: Vec<Value> = engine
        .state
        .rigs
        .values()
        .map(|r| {
            json!({
                "id": r.id,
                "bones": r.bones.len(),
                "ik_chains": r.ik_chains.len(),
                "bindings": r.bindings.len()
            })
        })
        .collect();
    let clips: Vec<Value> = engine
        .state
        .clips
        .values()
        .map(|c| json!({ "id": c.name, "duration": (c.duration * 100.0).round() / 100.0 }))
        .collect();
    let emitters: Vec<Value> = engine
        .state
        .emitters
        .iter()
        .map(|e| {
            json!({
                "id": e.id,
                "shape": e.shape,
                "count": e.count,
                "blend": e.blend,
                "enabled": e.enabled
            })
        })
        .collect();
    let vfx_stacks: Vec<Value> = engine
        .state
        .vfx_stacks
        .values()
        .map(|s| {
            json!({
                "id": s.id,
                "layers": s.layers.len(),
                "duration": (s.duration * 100.0).round() / 100.0,
                "blend": s.blend
            })
        })
        .collect();
    let dur = engine
        .state
        .clips
        .get(&engine.state.timeline.active_clip)
        .map(|c| c.duration)
        .unwrap_or(engine.state.timeline.duration)
        .max(0.1);

    let mut out = json!({
        "version": engine.state.version,
        "env": engine.state.env,
        "stats": {
            "objects": engine.state.objects.iter().filter(|o| o.visible && !o.is_ref).count(),
            "tris": total_tris,
            "rigs": engine.state.rigs.len(),
            "bones": total_bones,
            "clips": engine.state.clips.len(),
            "emitters": engine.state.emitters.len(),
            "vfx_stacks": engine.state.vfx_stacks.len()
        },
        "timeline": {
            "time": engine.state.timeline.time,
            "duration": dur,
            "clip": engine.state.timeline.active_clip
        },
        "objects": objs,
        "materials": mats,
        "rigs": rigs,
        "clips": clips,
        "emitters": emitters,
        "vfx_stacks": vfx_stacks,
        "files": scan_workspace_files_cached(force_files)
    });

    update_live_3d_stats(
        engine.state.version,
        objs.len(),
        rigs.len(),
        emitters.len() + vfx_stacks.len(),
    );
    if let (Some(dst), Some(src)) = (out.as_object_mut(), live_hub_state_fields().as_object()) {
        for (k, v) in src {
            dst.insert(k.clone(), v.clone());
        }
    }
    out
}

/// Non-blocking snapshot used by MeshForge Studio UI while `SceneEngine` is busy running a long 3D render/export.
pub(super) fn build_busy_studio_state_json(force_files: bool) -> Value {
    poll_bus_light(force_files);
    let mut out = json!({
        "version": 0,
        "busy": true,
        "env": "studio",
        "stats": {
            "objects": 0,
            "tris": 0,
            "rigs": 0,
            "bones": 0,
            "clips": 0,
            "emitters": 0,
            "vfx_stacks": 0
        },
        "timeline": { "time": 0.0, "duration": 1.0, "clip": "" },
        "objects": [],
        "materials": [],
        "rigs": [],
        "clips": [],
        "emitters": [],
        "vfx_stacks": [],
        "files": scan_workspace_files_cached(force_files)
    });
    if let (Some(dst), Some(src)) = (out.as_object_mut(), live_hub_state_fields().as_object()) {
        for (k, v) in src {
            dst.insert(k.clone(), v.clone());
        }
    }
    out
}

pub(super) fn build_busy_studio_open_response() -> Value {
    let st = build_busy_studio_state_json(true);
    let compact = json!({
        "version": st["version"],
        "busy": true,
        "stats": st["stats"],
        "ui_version": st["ui_version"],
        "sfx_version": st["sfx_version"],
        "live_projects_count": st["live_projects"].as_array().map(|a| a.len()).unwrap_or(0),
        "library_total": st["library_total"]
    });
    json!({
        "content": [{ "type": "text", "text": "MeshForge Studio ready (busy; live monitor active)." }],
        "structuredContent": compact
    })
}

fn expand_bounds(bmin: &mut Vec3, bmax: &mut Vec3, p: Vec3) {
    if !p.x.is_finite() || !p.y.is_finite() || !p.z.is_finite() {
        return;
    }
    bmin.x = bmin.x.min(p.x);
    bmin.y = bmin.y.min(p.y);
    bmin.z = bmin.z.min(p.z);
    bmax.x = bmax.x.max(p.x);
    bmax.y = bmax.y.max(p.y);
    bmax.z = bmax.z.max(p.z);
}

fn build_viewport_mesh_payload(engine: &SceneEngine) -> Value {
    let cur_t = engine.state.timeline.time;
    let built = engine.build_all_meshes();
    let total_raw_tris: usize = built
        .iter()
        .filter(|(o, _, _)| !o.is_ref)
        .map(|(_, m, _)| m.indices.len() / 3)
        .sum();
    let max_preview_tris = 24000usize;
    let scale = if total_raw_tris > max_preview_tris && total_raw_tris > 0 {
        max_preview_tris as f32 / total_raw_tris as f32
    } else {
        1.0
    };

    let mut by_mat: std::collections::BTreeMap<String, crate::mesh::Mesh> = std::collections::BTreeMap::new();
    let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);

    for (o, m, wm) in built {
        if o.is_ref || m.positions.is_empty() || m.indices.is_empty() {
            continue;
        }
        let mut world_m = (*m).clone();
        world_m.transform(wm);
        let (mn, mx) = world_m.bounds();
        expand_bounds(&mut bmin, &mut bmax, mn);
        expand_bounds(&mut bmin, &mut bmax, mx);
        by_mat.entry(o.material.clone()).or_default().merge(&world_m);
    }

    let mut out_meshes = Vec::with_capacity(by_mat.len());
    for (mid, mut m) in by_mat {
        if m.positions.is_empty() || m.indices.is_empty() {
            continue;
        }
        let tris = m.indices.len() / 3;
        if scale < 0.999 && tris > 80 {
            let budget = ((tris as f32 * scale).round() as usize).max(48);
            m = decimate_to_budget(&m, budget);
        }
        if m.normals.len() != m.positions.len() {
            m.compute_autosmooth_normals(45.0);
        }
        let has_vcol = m.colors.len() == m.positions.len();
        let has_uv = m.uvs.len() == m.positions.len();
        let mut vbytes = Vec::with_capacity(m.positions.len() * 44);
        for vi in 0..m.positions.len() {
            let p = m.positions[vi];
            let n = m.normals[vi];
            let uv = if has_uv { m.uvs[vi] } else { [0.5, 0.5] };
            let vc = if has_vcol { m.colors[vi] } else { [1.0, 1.0, 1.0, 1.0] };
            for f in [p[0], p[1], p[2], n[0], n[1], n[2], uv[0], uv[1], vc[0], vc[1], vc[2]] {
                vbytes.extend_from_slice(&f.to_le_bytes());
            }
        }
        let mut ibytes = Vec::with_capacity(m.indices.len() * 4);
        for &ix in &m.indices {
            ibytes.extend_from_slice(&ix.to_le_bytes());
        }
        let (rgb, em_rgb, em_int, opacity, additive, unlit, fade_mode, ramp_edge) =
            if let Some(md) = engine.state.materials.get(&mid) {
                let (col_ov, anim_em, anim_op) = engine.resolved_material_at(md, cur_t);
                let base = col_ov.unwrap_or_else(|| hex_to_rgb_f32(&md.color));
                let em = hex_to_rgb_f32(&md.emissive);
                let is_add = md.blend.eq_ignore_ascii_case("add");
                let is_unlit = md.shade.eq_ignore_ascii_case("unlit") || is_add || anim_em > 0.65;
                let fmode: u8 = if md.ramp_mode.eq_ignore_ascii_case("radial") || md.fade_r[1] > 0.01 {
                    1
                } else if md.fade_v[0] > 0.01 || md.fade_v[1] > 0.01 || md.ramp_mode.eq_ignore_ascii_case("center_v") {
                    2
                } else {
                    0
                };
                let edge_col = md
                    .vfx_ramp
                    .get(1)
                    .or_else(|| md.vfx_ramp.first())
                    .map(|h| hex_to_rgb_f32(h))
                    .unwrap_or(base);
                (base, em, anim_em.clamp(0.0, 8.0), anim_op.clamp(0.02, 1.0), is_add, is_unlit, fmode, edge_col)
            } else {
                ([0.74, 0.78, 0.84], [0.0, 0.0, 0.0], 0.0, 1.0, false, false, 0, [0.74, 0.78, 0.84])
            };
        out_meshes.push(json!({
            "mat": mid,
            "color": [rgb[0], rgb[1], rgb[2]],
            "edge_color": [ramp_edge[0], ramp_edge[1], ramp_edge[2]],
            "emissive": [em_rgb[0], em_rgb[1], em_rgb[2]],
            "em_int": em_int,
            "opacity": opacity,
            "additive": additive,
            "unlit": unlit,
            "fade_mode": fade_mode,
            "v_b64": encode_base64(&vbytes),
            "i_b64": encode_base64(&ibytes)
        }));
    }

    // Live Rig / Skeleton X-Ray bone lines, joints & IK targets
    let mut bone_lines: Vec<Value> = Vec::new();
    let mut bone_joints: Vec<Value> = Vec::new();
    let mut ik_targets: Vec<Value> = Vec::new();
    if !engine.state.rigs.is_empty() {
        let has_springs = engine.state.rigs.values().any(|r| !r.springs.is_empty());
        let nla_clip = engine.synthesize_nla_clip_at(cur_t, has_springs);
        let clip = nla_clip.as_ref().or_else(|| engine.active_clip());
        let obj_map: HashMap<&str, &crate::scene::SceneObject> =
            engine.state.objects.iter().map(|o| (o.id.as_str(), o)).collect();
        let (rig_world_poses, _) = engine.solve_all_rigs_at(cur_t, clip, &obj_map);
        for (rid, rig) in &engine.state.rigs {
            let Some(world_pose) = rig_world_poses.get(rid.as_str()) else { continue };
            for (bi, b) in rig.bones.iter().enumerate() {
                let wm = world_pose[bi];
                let head = wm.transform_point(Vec3::ZERO);
                let local_tail = Vec3::from_arr(b.tail) - Vec3::from_arr(b.head);
                let tail = wm.transform_point(local_tail);
                expand_bounds(&mut bmin, &mut bmax, head);
                expand_bounds(&mut bmin, &mut bmax, tail);
                let c = bone_rgb(&b.name);
                bone_lines.push(json!([head.x, head.y, head.z, tail.x, tail.y, tail.z, c[0], c[1], c[2]]));
                bone_joints.push(json!([head.x, head.y, head.z, c[0], c[1], c[2]]));
            }
            for ik in &rig.ik_chains {
                let pos = if let Some(ref tref) = ik.target_ref {
                    engine
                        .resolve_anchor_world_pos_at(tref, cur_t)
                        .map(|p| (p + Vec3::from_arr(ik.target_offset)).to_arr())
                        .unwrap_or(ik.target)
                } else {
                    let ik_key = format!("{}:ik:{}", rig.id, ik.id);
                    clip.and_then(|c| c.sample_target(&ik_key, "pos", cur_t)).unwrap_or(ik.target)
                };
                expand_bounds(&mut bmin, &mut bmax, Vec3::from_arr(pos));
                ik_targets.push(json!([pos[0], pos[1], pos[2]]));
            }
        }
    }

    // Live 3D Particle Emitters evaluated at cur_t
    let mut particles_out: Vec<Value> = Vec::new();
    for em in &engine.state.emitters {
        if !em.enabled || particles_out.len() >= 1400 {
            continue;
        }
        let origin = em
            .parent
            .as_deref()
            .and_then(|p| engine.resolve_anchor_world_pos_at(p, cur_t))
            .map(|v| v.to_arr())
            .unwrap_or(em.pos);
        let is_add = em.blend.eq_ignore_ascii_case("add");
        for s in evaluate_emitter_at(em, cur_t, origin) {
            if particles_out.len() >= 1400 {
                break;
            }
            expand_bounds(&mut bmin, &mut bmax, Vec3::from_arr(s.pos));
            let r = s.rgb_lin[0].max(0.0).powf(1.0 / 2.2).clamp(0.0, 2.0);
            let g = s.rgb_lin[1].max(0.0).powf(1.0 / 2.2).clamp(0.0, 2.0);
            let b = s.rgb_lin[2].max(0.0).powf(1.0 / 2.2).clamp(0.0, 2.0);
            particles_out.push(json!([
                s.pos[0], s.pos[1], s.pos[2], r, g, b, s.size.max(0.03), s.alpha.clamp(0.05, 1.0), if is_add { 1 } else { 0 }
            ]));
        }
    }

    let bounds = if bmin.x <= bmax.x && bmin.x.is_finite() {
        json!({ "min": [bmin.x, bmin.y, bmin.z], "max": [bmax.x, bmax.y, bmax.z] })
    } else {
        json!({ "min": [-2.0, 0.0, -2.0], "max": [2.0, 2.0, 2.0] })
    };
    json!({
        "version": engine.state.version,
        "time": cur_t,
        "total_tris": total_raw_tris,
        "bounds": bounds,
        "meshes": out_meshes,
        "skeleton": {
            "lines": bone_lines,
            "joints": bone_joints,
            "ik": ik_targets
        },
        "particles": particles_out
    })
}

fn handle_ui_action(args: &Value, is_exec: bool) -> Result<Value, String> {
    let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("single");
    let uid = args.get("ui_id").and_then(|v| v.as_str()).unwrap_or("default").to_string();
    let mut spec = if is_exec {
        let reset = args.get("reset").and_then(|v| v.as_bool()).unwrap_or(false);
        let raw_dsl = if let Some(fpath) = args.get("file").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
            let p = resolve_workspace_path(fpath);
            std::fs::read_to_string(&p).map_err(|e| format!("Failed reading '{}': {}", fpath, e))?
        } else {
            args.get("dsl").and_then(|v| v.as_str()).unwrap_or("").to_string()
        };
        let mut s = if reset || args.get("file").is_some() {
            build_ui_from_dsl("").0
        } else {
            session_ui_pool()
                .lock()
                .ok()
                .and_then(|g| g.get(&uid).cloned())
                .unwrap_or_else(|| build_ui_from_dsl("").0)
        };
        if !raw_dsl.trim().is_empty() {
            let _ = exec_ui_dsl(&mut s, &raw_dsl);
        }
        if let Ok(mut g) = session_ui_pool().lock() {
            g.insert(uid.clone(), s.clone());
        }
        let audit = audit_ui_spec(&s);
        let issues = audit.get("issue_count").and_then(|v| v.as_u64()).unwrap_or(0);
        let (cw, ch) = compute_ui_dimensions(&s);
        let png = render_ui_grid_png(&s);
        record_live_ui(&uid, cw, ch, s.layers.len(), s.cards.len(), issues, Some(&raw_dsl), Some(&png), None);
        s
    } else {
        let snap = get_live_ui_snapshot();
        let active_id = if snap.ui_id.is_empty() { uid } else { snap.ui_id };
        session_ui_pool()
            .lock()
            .ok()
            .and_then(|g| g.get(&active_id).cloned())
            .unwrap_or_else(|| build_ui_from_dsl("").0)
    };
    let (cw, ch) = compute_ui_dimensions(&spec);
    let has_content = !spec.layers.is_empty() || !spec.cards.is_empty();
    let audit = audit_ui_spec(&spec);
    let issues = audit.get("issue_count").and_then(|v| v.as_u64()).unwrap_or(0);
    let data_url = if !has_content {
        String::new()
    } else if mode == "dual" {
        let (dpng, _) = render_dual_roblox_preview_png(&spec);
        format!("data:image/png;base64,{}", encode_base64(&dpng))
    } else {
        let png = render_ui_grid_png(&spec);
        format!("data:image/png;base64,{}", encode_base64(&png))
    };
    let snap = get_live_ui_snapshot();
    // Keep spec used cleanly
    spec.format = spec.format.clone();
    Ok(json!({
        "has_content": has_content,
        "mode": mode,
        "width": cw,
        "height": ch,
        "layers": spec.layers.len(),
        "cards": spec.cards.len(),
        "audit_issues": issues,
        "audit": audit,
        "last_dsl": snap.last_dsl,
        "data_url": data_url
    }))
}

fn handle_sfx_action(args: &Value, is_exec: bool) -> Result<Value, String> {
    if is_exec {
        let raw_dsl = if let Some(fpath) = args.get("file").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
            let p = resolve_workspace_path(fpath);
            std::fs::read_to_string(&p).map_err(|e| format!("Failed reading '{}': {}", fpath, e))?
        } else {
            args.get("dsl").and_then(|v| v.as_str()).unwrap_or("preset slash").to_string()
        };
        let parsed = parse_sfx_dsl_with_base(&raw_dsl, None, &[]).map_err(|e| format!("SFX parse error: {}", e))?;
        let mut buf = render_sfx_spec(&parsed.spec);
        let _ = autofix_sfx_buffer(&mut buf);
        let rep = audit_sfx_buffer(&buf);
        let wav = encode_wav(&buf, WavBitDepth::Pcm16);
        let spec_png = render_spectrogram_png(&buf, 760, 340);
        let label = args.get("file").and_then(|v| v.as_str()).unwrap_or(&parsed.spec.name);
        record_live_sfx(
            &parsed.spec.name,
            label,
            rep.duration_s,
            rep.peak_dbfs,
            rep.rms_dbfs,
            rep.ok,
            Some(&wav),
            Some(&spec_png),
            Some(&raw_dsl),
        );
    }
    let snap = get_live_sfx_snapshot();
    Ok(json!({
        "version": snap.version,
        "has_audio": snap.wav_data_url.is_some(),
        "name": snap.name,
        "file": snap.file,
        "duration_s": (snap.duration_s * 100.0).round() / 100.0,
        "peak_dbfs": (snap.peak_dbfs * 10.0).round() / 10.0,
        "rms_dbfs": (snap.rms_dbfs * 10.0).round() / 10.0,
        "ok": snap.ok,
        "last_dsl": snap.last_dsl,
        "wav_data_url": snap.wav_data_url.unwrap_or_default(),
        "spectrogram_data_url": snap.spectrogram_data_url.unwrap_or_default()
    }))
}

fn handle_studio_action(engine: &mut SceneEngine, args: &Value) -> Result<Value, String> {
    let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("state");
    match action {
        "state" => {
            let force = args.get("force_files").and_then(|v| v.as_bool()).unwrap_or(false);
            poll_external_activity(engine, force);
            Ok(build_studio_state_json(engine, force))
        }
        "viewport_mesh" => Ok(build_viewport_mesh_payload(engine)),
        "render_preview" => {
            let res = args.get("res").and_then(|v| v.as_u64()).unwrap_or(640).clamp(256, 1280) as u32;
            let h = ((res as f32 * 0.68).round() as u32).max(192);
            let aov_str = args.get("aov").and_then(|v| v.as_str()).unwrap_or("beauty").to_lowercase();
            let png = if aov_str == "beauty" || aov_str.is_empty() {
                render_png_ex(engine, res, h, 256, 768)
            } else {
                let mode = AovMode::parse(&aov_str).unwrap_or(AovMode::Normal);
                render_aov_png_ex(engine, res, h, mode, None)
            };
            Ok(json!({
                "version": engine.state.version,
                "aov": aov_str,
                "data_url": format!("data:image/png;base64,{}", encode_base64(&png))
            }))
        }
        "vfx_sheet" => {
            let cols = args.get("cols").and_then(|v| v.as_u64()).unwrap_or(4).clamp(2, 6) as u32;
            let rows = args.get("rows").and_then(|v| v.as_u64()).unwrap_or(2).clamp(1, 4) as u32;
            let cell = args.get("cell").and_then(|v| v.as_u64()).unwrap_or(240).clamp(128, 384) as u32;
            let png = render_vfx_time_sheet_png(engine, cols, rows, cell);
            Ok(json!({
                "version": engine.state.version,
                "aov": "vfx_sheet",
                "data_url": format!("data:image/png;base64,{}", encode_base64(&png))
            }))
        }
        "ui_preview" => handle_ui_action(args, false),
        "ui_exec" => handle_ui_action(args, true),
        "sfx_preview" => handle_sfx_action(args, false),
        "sfx_exec" => handle_sfx_action(args, true),
        "media_item" => {
            let id = args.get("id").and_then(|v| v.as_u64());
            get_media_item_json(id)
        }
        "project_preview" => {
            let src = args.get("source").and_then(|v| v.as_str()).unwrap_or("");
            let sig = args.get("sig").and_then(|v| v.as_str()).unwrap_or("");
            let thumb = args.get("thumb").and_then(|v| v.as_bool()).unwrap_or(false);
            if src.trim().is_empty() {
                return Err("project_preview requires 'source'".into());
            }
            if src == "live:3d" {
                let objs = engine.state.objects.iter().filter(|o| o.visible && !o.is_ref).count();
                let rigs = engine.state.rigs.len();
                let vfx = engine.state.emitters.len() + engine.state.vfx_stacks.len();
                let (rw, rh) = if thumb { (360, 240) } else { (480, 326) };
                let png = if objs == 0 && rigs > 0 {
                    render_aov_png_ex(engine, rw, rh, AovMode::Skeleton, None)
                } else {
                    render_png_ex(engine, rw, rh, 192, 512)
                };
                return Ok(json!({
                    "ok": true,
                    "kind": "3d",
                    "source": src,
                    "meta": format!("Live 3D · {} objs · {} rigs · {} vfx", objs, rigs, vfx),
                    "data_url": format!("data:image/png;base64,{}", encode_base64(&png))
                }));
            }
            render_project_preview_cached(src, sig, thumb)
        }
        "preview_mesh" => {
            let src = args.get("source").and_then(|v| v.as_str()).unwrap_or("");
            if src.trim().is_empty() || src == "live:3d" {
                return Ok(build_viewport_mesh_payload(engine));
            }
            let tmp = load_3d_file_into_fresh_engine(src)?;
            Ok(build_viewport_mesh_payload(&tmp))
        }
        "set_clip" => {
            if let Some(cid) = args.get("clip").and_then(|v| v.as_str()) {
                engine.state.timeline.active_clip = cid.to_string();
                engine.state.timeline.time = 0.0;
                engine.state.version += 1;
            }
            Ok(build_studio_state_json(engine, false))
        }
        "exec" => {
            if let Some(fpath) = args.get("file").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                let low = fpath.to_ascii_lowercase();
                if low.ends_with(".uidsl") {
                    let _ = handle_ui_action(&json!({ "file": fpath, "reset": true }), true)?;
                    return Ok(build_studio_state_json(engine, false));
                }
                if low.ends_with(".sfx") || low.ends_with(".wav") {
                    if low.ends_with(".wav") {
                        let p = resolve_workspace_path(fpath);
                        let bytes = std::fs::read(&p).map_err(|e| format!("Failed reading '{}': {}", fpath, e))?;
                        let buf = crate::sfx::decode_wav(&bytes).map_err(|e| format!("WAV decode error: {}", e))?;
                        let rep = audit_sfx_buffer(&buf);
                        let png = render_spectrogram_png(&buf, 760, 340);
                        let nm = p.file_stem().and_then(|s| s.to_str()).unwrap_or("audio");
                        record_live_sfx(nm, fpath, rep.duration_s, rep.peak_dbfs, rep.rms_dbfs, rep.ok, Some(&bytes), Some(&png), None);
                    } else {
                        let _ = handle_sfx_action(&json!({ "file": fpath }), true)?;
                    }
                    return Ok(build_studio_state_json(engine, false));
                }
                if low.ends_with(".png") || low.ends_with(".gif") {
                    let p = resolve_workspace_path(fpath);
                    let bytes = std::fs::read(&p).map_err(|e| format!("Failed reading '{}': {}", fpath, e))?;
                    let mime = if low.ends_with(".gif") { "image/gif" } else { "image/png" };
                    let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or(fpath);
                    record_live_media(fname, "media", mime, &bytes);
                    return Ok(build_studio_state_json(engine, false));
                }
                if is_mesh_file_ext(&low) {
                    let fresh = load_3d_file_into_fresh_engine(fpath)?;
                    let next_ver = engine.state.version + 1;
                    *engine = fresh;
                    engine.state.version = next_ver;
                    return Ok(build_studio_state_json(engine, false));
                }
                let p = resolve_workspace_path(fpath);
                let raw = std::fs::read_to_string(&p)
                    .map_err(|e| format!("Failed reading '{}': {}", fpath, e))?;
                let expanded = crate::scene::include::resolve_includes(raw.trim_start_matches('\u{feff}'), p.parent(), false)?;
                let rep = engine.exec(&expanded);
                if !rep.errors.is_empty() {
                    return Err(rep.errors.join(" | "));
                }
            } else if let Some(dsl) = args.get("dsl").and_then(|v| v.as_str()) {
                let rep = engine.exec(dsl);
                if !rep.errors.is_empty() {
                    return Err(rep.errors.join(" | "));
                }
            }
            Ok(build_studio_state_json(engine, false))
        }
        "check" => {
            let t = engine.state.timeline.time;
            Ok(engine.query_audit_json(&[], t))
        }
        "export" => {
            let fmt = args.get("format").and_then(|v| v.as_str()).unwrap_or("glb").to_lowercase();
            let base = args.get("path").and_then(|v| v.as_str()).unwrap_or("exports/meshforge_asset");
            let (out_path, bytes) = match fmt.as_str() {
                "fbx" => (format!("{}.fbx", base.trim_end_matches(".fbx")), export_fbx(engine)),
                "obj" => (format!("{}.obj", base.trim_end_matches(".obj")), export_obj(engine).into_bytes()),
                "stl" => (format!("{}.stl", base.trim_end_matches(".stl")), export_stl(engine)),
                "roblox" => {
                    let zip = build_roblox_pack(engine, "MeshForgeAsset");
                    (format!("{}_roblox.zip", base.trim_end_matches(".zip")), zip.finish())
                }
                _ => (format!("{}.glb", base.trim_end_matches(".glb")), export_glb(engine)),
            };
            write_file_auto(&out_path, &bytes).map_err(|e| format!("Export failed: {}", e))?;
            Ok(json!({ "ok": true, "path": out_path, "bytes": bytes.len(), "message": format!("Exported {} ({} bytes)", out_path, bytes.len()) }))
        }
        other => Err(format!("Unknown studio action '{}'", other)),
    }
}

pub(super) fn try_call_studio_tool(engine: &mut SceneEngine, name: &str, args: &Value) -> Option<Value> {
    match name {
        "meshforge_studio" => {
            if let Some(fpath) = args.get("file").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                let low = fpath.to_ascii_lowercase();
                if low.ends_with(".uidsl") {
                    let _ = handle_ui_action(&json!({ "file": fpath, "reset": true }), true);
                } else if low.ends_with(".sfx") {
                    let _ = handle_sfx_action(&json!({ "file": fpath }), true);
                } else if is_mesh_file_ext(&low) {
                    if let Ok(fresh) = load_3d_file_into_fresh_engine(fpath) {
                        let next_ver = engine.state.version + 1;
                        *engine = fresh;
                        engine.state.version = next_ver;
                    }
                } else {
                    let p = resolve_workspace_path(fpath);
                    if let Ok(raw) = std::fs::read_to_string(&p) {
                        let expanded = crate::scene::include::resolve_includes(raw.trim_start_matches('\u{feff}'), p.parent(), false)
                            .unwrap_or(raw);
                        let _ = engine.exec(&expanded);
                    }
                }
            }
            if let Some(dsl) = args.get("dsl").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                let _ = engine.exec(dsl);
            }
            poll_external_activity(engine, true);
            let st = build_studio_state_json(engine, true);
            let lp_cnt = st["live_projects"].as_array().map(|a| a.len()).unwrap_or(0);
            let lib_tot = st["library_total"].as_u64().unwrap_or(0);
            let txt = format!(
                "MeshForge Studio ready (v={}, objs={}, rigs={}, emitters={}, ui_v={}, sfx_v={}, projects={}, assets={}).",
                st["version"], st["stats"]["objects"], st["stats"]["rigs"], st["stats"]["emitters"], st["ui_version"], st["sfx_version"], lp_cnt, lib_tot
            );
            let compact = json!({
                "version": st["version"],
                "stats": st["stats"],
                "ui_version": st["ui_version"],
                "sfx_version": st["sfx_version"],
                "live_projects_count": lp_cnt,
                "library_total": lib_tot
            });
            Some(json!({
                "content": [{ "type": "text", "text": txt }],
                "structuredContent": compact
            }))
        }
        "meshforge_preview" => Some(handle_meshforge_preview(engine, args)),
        "meshforge_studio_action" => {
            let payload = handle_studio_action(engine, args);
            Some(match payload {
                Ok(v) => json!({
                    "content": [{ "type": "text", "text": "ok" }],
                    "structuredContent": v
                }),
                Err(e) => super::tool_err(e),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::handle_rpc_line;

    #[test]
    fn mcp_app_studio_resources_and_actions_work() {
        let mut eng = SceneEngine::empty();
        let init = handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2026-01-26"}}"#).unwrap();
        assert!(init["result"]["capabilities"]["resources"].is_object());

        let rlist = handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":2,"method":"resources/list"}"#).unwrap();
        assert_eq!(rlist["result"]["resources"][0]["uri"], STUDIO_APP_URI);
        assert_eq!(rlist["result"]["resources"][0]["mimeType"], STUDIO_APP_MIME);

        let rread = handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":3,"method":"resources/read","params":{"uri":"ui://meshforge/studio.html"}}"#).unwrap();
        let html = rread["result"]["contents"][0]["text"].as_str().unwrap();
        assert!(html.contains("ui/initialize") && html.contains("meshforge_studio_action"));

        let open = handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"meshforge_studio","arguments":{"dsl":"rig r1 humanoid; emitter e1 fire @0,1,0; box b1 1,1,1"}}}"#).unwrap();
        assert_eq!(open["result"]["structuredContent"]["stats"]["objects"], 1);
        assert_eq!(open["result"]["structuredContent"]["stats"]["rigs"], 1);
        assert_eq!(open["result"]["structuredContent"]["stats"]["emitters"], 1);

        let vp = handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"meshforge_studio_action","arguments":{"action":"viewport_mesh"}}}"#).unwrap();
        let sc = &vp["result"]["structuredContent"];
        assert_eq!(sc["meshes"].as_array().unwrap().len(), 1);
        assert!(!sc["skeleton"]["lines"].as_array().unwrap().is_empty());
        assert!(!sc["particles"].as_array().unwrap().is_empty());

        let ui_res = handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"meshforge_studio_action","arguments":{"action":"ui_exec","dsl":"canvas 640 360\npanel p1 rect=20,20,200,80 fill=#1e293b"}}}"#).unwrap();
        assert!(ui_res["result"]["structuredContent"]["data_url"].as_str().unwrap().starts_with("data:image/png;base64,"));

        let sfx_res = handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"meshforge_studio_action","arguments":{"action":"sfx_exec","dsl":"preset slash"}}}"#).unwrap();
        assert!(sfx_res["result"]["structuredContent"]["wav_data_url"].as_str().unwrap().starts_with("data:audio/wav;base64,"));
        assert!(sfx_res["result"]["structuredContent"]["spectrogram_data_url"].as_str().unwrap().starts_with("data:image/png;base64,"));

        // Verify Live Monitor exposes active live session + live:ui / live:3d previews even without disk files
        let st_res = handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"meshforge_studio_action","arguments":{"action":"state"}}}"#).unwrap();
        let projs = st_res["result"]["structuredContent"]["live_projects"].as_array().unwrap();
        assert!(!projs.is_empty(), "live_projects must never be empty when live UI/3D/SFX session is active");

        let p_ui = handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"meshforge_studio_action","arguments":{"action":"project_preview","source":"live:ui","sig":"live:ui:test"}}}"#).unwrap();
        assert!(p_ui["result"]["structuredContent"]["data_url"].as_str().unwrap().starts_with("data:image/png;base64,"));

        let p_3d = handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"meshforge_studio_action","arguments":{"action":"project_preview","source":"live:3d","sig":"live:3d:test"}}}"#).unwrap();
        assert!(p_3d["result"]["structuredContent"]["data_url"].as_str().unwrap().starts_with("data:image/png;base64,"));

        // Verify inline MeshForge Preview MCP App resource + OBJ preview + read-only preview_mesh
        assert_eq!(rlist["result"]["resources"][1]["uri"], PREVIEW_APP_URI);
        let pread = handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":11,"method":"resources/read","params":{"uri":"ui://meshforge/preview.html"}}"#).unwrap();
        let phtml = pread["result"]["contents"][0]["text"].as_str().unwrap();
        assert!(phtml.contains("ui/initialize") && phtml.contains("preview_mesh"));

        let tmp_obj = std::env::temp_dir().join("mf_test_inline_preview.obj");
        let _ = std::fs::write(&tmp_obj, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n");
        let tmp_str = tmp_obj.to_string_lossy().replace('\\', "/");
        let prev_req = json!({
            "jsonrpc": "2.0",
            "id": 12,
            "method": "tools/call",
            "params": {
                "name": "meshforge_preview",
                "arguments": {
                    "title": "OBJ Gallery",
                    "items": [{ "path": tmp_str, "name": "TestTri", "badge": "Mesh", "subtitle": "OBJ test" }]
                }
            }
        }).to_string();
        let prev_res = handle_rpc_line(&mut eng, None, &prev_req).unwrap();
        let prev_items = prev_res["result"]["structuredContent"]["items"].as_array().unwrap();
        assert_eq!(prev_items.len(), 1);
        assert_eq!(prev_items[0]["ext"], "OBJ");
        assert_eq!(prev_items[0]["can_3d"], true);
        assert_eq!(prev_items[0]["exists"], true);

        let obj_png_req = json!({
            "jsonrpc": "2.0",
            "id": 13,
            "method": "tools/call",
            "params": {
                "name": "meshforge_studio_action",
                "arguments": { "action": "project_preview", "source": tmp_str, "sig": "obj_test", "thumb": true }
            }
        }).to_string();
        let obj_png = handle_rpc_line(&mut eng, None, &obj_png_req).unwrap();
        assert!(obj_png["result"]["structuredContent"]["data_url"].as_str().unwrap().starts_with("data:image/png;base64,"));

        let ver_before = eng.state.version;
        let obj_mesh_req = json!({
            "jsonrpc": "2.0",
            "id": 14,
            "method": "tools/call",
            "params": {
                "name": "meshforge_studio_action",
                "arguments": { "action": "preview_mesh", "source": tmp_str }
            }
        }).to_string();
        let obj_mesh = handle_rpc_line(&mut eng, None, &obj_mesh_req).unwrap();
        assert_eq!(obj_mesh["result"]["structuredContent"]["meshes"].as_array().unwrap().len(), 1);
        assert_eq!(eng.state.version, ver_before, "preview_mesh must be read-only and never mutate active scene");
        let _ = std::fs::remove_file(&tmp_obj);
    }
}
