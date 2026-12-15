// Native Antigravity 2.0 MCP App Server Support (SEP-1865: Zero-Port / Zero-Browser Studio Panel)
// Serves `ui://meshforge/studio.html` (`text/html;profile=mcp-app`), `meshforge_studio` entrypoint tool
// (`aux_pane` + `global`), and app-only `meshforge_studio_action` tool for live 3D WebGL2 streaming,
// CPU PBR/AOV previews, Shift+N normals, numeric QA, workspace .mforge loading, and real-time AI feed.

use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use crate::export::{export_fbx, export_glb, export_obj, export_stl};
use crate::game_export::build_roblox_pack;
use crate::lod::decimate_to_budget;
use crate::math::Vec3;
use crate::mcp_roblox::write_file_auto;
use crate::render::{render_aov_png_ex, render_png_ex, AovMode};
use crate::scene::SceneEngine;
use crate::textures::hex_to_rgb_f32;
use crate::ui_maker::encode_base64;

pub(super) const STUDIO_APP_URI: &str = "ui://meshforge/studio.html";
pub(super) const STUDIO_APP_MIME: &str = "text/html;profile=mcp-app";
const EMBEDDED_STUDIO_HTML: &str = include_str!("../../plugins/meshforge/app/studio.html");

#[derive(Clone)]
struct ActivityEntry {
    tool: String,
    summary: String,
    ok: bool,
    ms: u64,
    version: u64,
}

fn activity_log() -> &'static Mutex<VecDeque<ActivityEntry>> {
    static LOG: OnceLock<Mutex<VecDeque<ActivityEntry>>> = OnceLock::new();
    LOG.get_or_init(|| Mutex::new(VecDeque::with_capacity(64)))
}

pub(super) fn record_activity(tool: &str, summary: String, ok: bool, ms: u64, version: u64) {
    if tool == "meshforge_studio_action" {
        return;
    }
    if let Ok(mut log) = activity_log().lock() {
        if log.len() >= 64 {
            log.pop_front();
        }
        log.push_back(ActivityEntry {
            tool: tool.to_string(),
            summary,
            ok,
            ms,
            version,
        });
    }
}

pub(super) fn studio_resources_list() -> Value {
    json!({
        "resources": [{
            "uri": STUDIO_APP_URI,
            "name": "MeshForge Studio",
            "description": "Live interactive 3D WebGL2 viewport, CPU PBR/AOV preview, Shift+N normals, numeric QA & AI activity panel.",
            "mimeType": STUDIO_APP_MIME,
            "_meta": { "ui": { "prefersBorder": false } }
        }]
    })
}

pub(super) fn read_studio_resource(uri: &str) -> Result<Value, (i32, String)> {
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
            "description": "Live 3D Studio UI panel.",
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
        json!({
            "name": "meshforge_studio_action",
            "description": "App RPC.",
            "_meta": { "ui": { "visibility": ["app"] } },
            "inputSchema": { "type": "object" }
        }),
    ]
}

fn scan_workspace_mforge_files() -> Vec<String> {
    let mut found = Vec::new();
    for root in ["projects", "examples"] {
        collect_mforge_recursive(Path::new(root), 3, &mut found);
    }
    found.sort();
    found.truncate(48);
    found
}

fn collect_mforge_recursive(dir: &Path, depth: usize, out: &mut Vec<String>) {
    if depth == 0 || !dir.is_dir() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_mforge_recursive(&p, depth - 1, out);
        } else if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("mforge")).unwrap_or(false) {
            out.push(p.to_string_lossy().replace('\\', "/"));
        }
    }
}

pub(super) fn build_studio_state_json(engine: &SceneEngine) -> Value {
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
                "metal": (m.metallic * 100.0).round() / 100.0
            })
        })
        .collect();
    let activity: Vec<Value> = activity_log()
        .lock()
        .map(|log| {
            log.iter()
                .map(|a| {
                    json!({
                        "tool": a.tool,
                        "summary": a.summary,
                        "ok": a.ok,
                        "ms": a.ms,
                        "version": a.version
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let dur = engine
        .state
        .clips
        .get(&engine.state.timeline.active_clip)
        .map(|c| c.duration)
        .unwrap_or(engine.state.timeline.duration)
        .max(0.1);
    json!({
        "version": engine.state.version,
        "env": engine.state.env,
        "stats": {
            "objects": engine.state.objects.iter().filter(|o| o.visible && !o.is_ref).count(),
            "tris": total_tris,
            "rigs": engine.state.rigs.len(),
            "clips": engine.state.clips.len()
        },
        "timeline": {
            "time": engine.state.timeline.time,
            "duration": dur,
            "clip": engine.state.timeline.active_clip
        },
        "objects": objs,
        "materials": mats,
        "activity": activity,
        "files": scan_workspace_mforge_files()
    })
}

fn build_viewport_mesh_payload(engine: &SceneEngine) -> Value {
    let built = engine.build_all_meshes();
    let total_raw_tris: usize = built.iter().filter(|(o, _, _)| !o.is_ref).map(|(_, m, _)| m.indices.len() / 3).sum();
    // Keep interactive WebGL2 JSON-RPC payload fast & under 450KB by grouping by material + capping to 24k preview tris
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
        bmin = Vec3::new(bmin.x.min(mn.x), bmin.y.min(mn.y), bmin.z.min(mn.z));
        bmax = Vec3::new(bmax.x.max(mx.x), bmax.y.max(mx.y), bmax.z.max(mx.z));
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
        let mut vbytes = Vec::with_capacity(m.positions.len() * 24);
        for (p, n) in m.positions.iter().zip(m.normals.iter()) {
            for f in [p[0], p[1], p[2], n[0], n[1], n[2]] {
                vbytes.extend_from_slice(&f.to_le_bytes());
            }
        }
        let mut ibytes = Vec::with_capacity(m.indices.len() * 4);
        for &ix in &m.indices {
            ibytes.extend_from_slice(&ix.to_le_bytes());
        }
        let rgb = engine
            .state
            .materials
            .get(&mid)
            .map(|md| hex_to_rgb_f32(&md.color))
            .unwrap_or([0.74, 0.78, 0.84]);
        out_meshes.push(json!({
            "mat": mid,
            "color": [rgb[0], rgb[1], rgb[2]],
            "v_b64": encode_base64(&vbytes),
            "i_b64": encode_base64(&ibytes)
        }));
    }
    let bounds = if bmin.x < bmax.x {
        json!({ "min": [bmin.x, bmin.y, bmin.z], "max": [bmax.x, bmax.y, bmax.z] })
    } else {
        json!({ "min": [-2.0, 0.0, -2.0], "max": [2.0, 2.0, 2.0] })
    };
    json!({
        "version": engine.state.version,
        "bounds": bounds,
        "meshes": out_meshes
    })
}

fn handle_studio_action(engine: &mut SceneEngine, args: &Value) -> Result<Value, String> {
    let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("state");
    match action {
        "state" => Ok(build_studio_state_json(engine)),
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
        "exec" => {
            if let Some(fpath) = args.get("file").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                let p = Path::new(fpath);
                let raw = std::fs::read_to_string(p)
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
            Ok(build_studio_state_json(engine))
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
                let p = Path::new(fpath);
                if let Ok(raw) = std::fs::read_to_string(p) {
                    let expanded = crate::scene::include::resolve_includes(raw.trim_start_matches('\u{feff}'), p.parent(), false)
                        .unwrap_or(raw);
                    let _ = engine.exec(&expanded);
                }
            }
            if let Some(dsl) = args.get("dsl").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                let _ = engine.exec(dsl);
            }
            let st = build_studio_state_json(engine);
            let txt = format!(
                "MeshForge Studio ready (v={}, objects={}, tris={}).",
                st["version"], st["stats"]["objects"], st["stats"]["tris"]
            );
            Some(json!({
                "content": [{ "type": "text", "text": txt }],
                "structuredContent": st
            }))
        }
        "meshforge_studio_action" => {
            let payload = handle_studio_action(engine, args);
            Some(match payload {
                Ok(v) => json!({
                    "content": [{ "type": "text", "text": serde_json::to_string(&v).unwrap_or_default() }],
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

        let open = handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"meshforge_studio","arguments":{"dsl":"box b1 1,1,1"}}}"#).unwrap();
        assert_eq!(open["result"]["structuredContent"]["stats"]["objects"], 1);

        let vp = handle_rpc_line(&mut eng, None, r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"meshforge_studio_action","arguments":{"action":"viewport_mesh"}}}"#).unwrap();
        assert_eq!(vp["result"]["structuredContent"]["meshes"].as_array().unwrap().len(), 1);
    }
}
