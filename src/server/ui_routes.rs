// HTTP API routes for Game UI Maker (templates, cached transparent 3D icons, sheet PNG & ZIP pack)

use serde_json::json;
use std::net::TcpStream;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, OnceLock, RwLock};

use crate::render::{
    render_anim_gif_ex, render_anim_spritesheet_png, render_filmstrip_png, render_icon_png_alpha,
};
use crate::scene::SceneEngine;
use crate::ui_maker::{
    analyze_roblox_transform, audit_ui_spec, build_roblox_studio_plugin_luau, build_ui_from_dsl,
    exec_ui_dsl, export_roblox_luau_with_assets, export_roblox_rbxmx_with_assets, export_ui_html,
    export_ui_pack_zip, export_ui_svg, get_ui_template, list_ui_formats, list_ui_templates,
    list_ui_themes, render_cached_dsl_icon_png_ex, render_cached_preset_icon_png_ex,
    render_ui_animated_gif, render_ui_grid_png, UiGridSpec, UiTheme, UI_COMPACT_SPEC,
};

fn active_ui_spec() -> &'static RwLock<Option<UiGridSpec>> {
    static ACTIVE: OnceLock<RwLock<Option<UiGridSpec>>> = OnceLock::new();
    ACTIVE.get_or_init(|| RwLock::new(None))
}

fn active_ui_assets() -> &'static RwLock<std::collections::HashMap<String, String>> {
    static ASSETS: OnceLock<RwLock<std::collections::HashMap<String, String>>> = OnceLock::new();
    ASSETS.get_or_init(|| RwLock::new(std::collections::HashMap::new()))
}

static UI_LIVE_VERSION: AtomicU64 = AtomicU64::new(1);

fn set_active_ui(spec: UiGridSpec, sse_tx: &mpsc::Sender<String>) {
    if let Ok(mut g) = active_ui_spec().write() {
        *g = Some(spec);
        let v = UI_LIVE_VERSION.fetch_add(1, Ordering::Relaxed) + 1;
        let _ = sse_tx.send(format!("{{\"ui_version\":{}}}", v));
    }
}

use super::{read_eng, send_download, send_response, write_eng};

const CSS_BASE: &str = include_str!("../../ui/css/base.css");
const CSS_PANELS: &str = include_str!("../../ui/css/panels.css");
const CSS_UIMAKER: &str = include_str!("../../ui/css/uimaker.css");
const CSS_STUDIO_HUB: &str = include_str!("../../ui/css/studio_hub.css");
const JS_MATH: &str = include_str!("../../ui/js/math.js");
const JS_SHADERS: &str = include_str!("../../ui/js/shaders.js");
const JS_VIEWPORT: &str = include_str!("../../ui/js/viewport.js");
const JS_RENDER: &str = include_str!("../../ui/js/render.js");
const JS_INTERACT: &str = include_str!("../../ui/js/interact.js");
const JS_PANELS: &str = include_str!("../../ui/js/panels.js");
const JS_EVENTS: &str = include_str!("../../ui/js/events.js");
const JS_DOPESHEET: &str = include_str!("../../ui/js/dopesheet.js");
const JS_UIMAKER_CANVAS: &str = include_str!("../../ui/js/uimaker_canvas.js");
const JS_UIMAKER_CHROME: &str = include_str!("../../ui/js/uimaker_chrome.js");
const JS_UIMAKER: &str = include_str!("../../ui/js/uimaker.js");
const JS_HUMAN_TOOLS: &str = include_str!("../../ui/js/human_tools.js");
const JS_AI_COLLAB: &str = include_str!("../../ui/js/ai_collab.js");
const JS_STUDIO_HUB: &str = include_str!("../../ui/js/studio_hub.js");

pub(super) fn try_handle_ui_route(
    stream: &mut TcpStream,
    method: &str,
    path: &str,
    query: &[(String, String)],
    body: &[u8],
    origin: Option<&str>,
    engine: &Arc<RwLock<SceneEngine>>,
    sse_tx: &mpsc::Sender<String>,
) -> bool {
    match (method, path) {
        ("GET", "/css/base.css") => { send_response(stream, "200 OK", "text/css; charset=utf-8", CSS_BASE.as_bytes(), origin); true }
        ("GET", "/css/panels.css") => { send_response(stream, "200 OK", "text/css; charset=utf-8", CSS_PANELS.as_bytes(), origin); true }
        ("GET", "/css/uimaker.css") => { send_response(stream, "200 OK", "text/css; charset=utf-8", CSS_UIMAKER.as_bytes(), origin); true }
        ("GET", "/css/studio_hub.css") => { send_response(stream, "200 OK", "text/css; charset=utf-8", CSS_STUDIO_HUB.as_bytes(), origin); true }
        ("GET", "/js/math.js") => { send_response(stream, "200 OK", "application/javascript; charset=utf-8", JS_MATH.as_bytes(), origin); true }
        ("GET", "/js/shaders.js") => { send_response(stream, "200 OK", "application/javascript; charset=utf-8", JS_SHADERS.as_bytes(), origin); true }
        ("GET", "/js/viewport.js") => { send_response(stream, "200 OK", "application/javascript; charset=utf-8", JS_VIEWPORT.as_bytes(), origin); true }
        ("GET", "/js/render.js") => { send_response(stream, "200 OK", "application/javascript; charset=utf-8", JS_RENDER.as_bytes(), origin); true }
        ("GET", "/js/interact.js") => { send_response(stream, "200 OK", "application/javascript; charset=utf-8", JS_INTERACT.as_bytes(), origin); true }
        ("GET", "/js/panels.js") => { send_response(stream, "200 OK", "application/javascript; charset=utf-8", JS_PANELS.as_bytes(), origin); true }
        ("GET", "/js/events.js") => { send_response(stream, "200 OK", "application/javascript; charset=utf-8", JS_EVENTS.as_bytes(), origin); true }
        ("GET", "/js/dopesheet.js") => { send_response(stream, "200 OK", "application/javascript; charset=utf-8", JS_DOPESHEET.as_bytes(), origin); true }
        ("GET", "/js/uimaker_canvas.js") => { send_response(stream, "200 OK", "application/javascript; charset=utf-8", JS_UIMAKER_CANVAS.as_bytes(), origin); true }
        ("GET", "/js/uimaker_chrome.js") => { send_response(stream, "200 OK", "application/javascript; charset=utf-8", JS_UIMAKER_CHROME.as_bytes(), origin); true }
        ("GET", "/js/uimaker.js") => { send_response(stream, "200 OK", "application/javascript; charset=utf-8", JS_UIMAKER.as_bytes(), origin); true }
        ("GET", "/js/human_tools.js") => { send_response(stream, "200 OK", "application/javascript; charset=utf-8", JS_HUMAN_TOOLS.as_bytes(), origin); true }
        ("GET", "/js/ai_collab.js") => { send_response(stream, "200 OK", "application/javascript; charset=utf-8", JS_AI_COLLAB.as_bytes(), origin); true }
        ("GET", "/js/studio_hub.js") => { send_response(stream, "200 OK", "application/javascript; charset=utf-8", JS_STUDIO_HUB.as_bytes(), origin); true }
        ("GET", "/api/ui/templates") => {
            if let Some(name) = query.iter().find(|(k, _)| k == "name").map(|(_, v)| v.as_str()) {
                if let Some(spec) = get_ui_template(name) {
                    let bytes = serde_json::to_vec(&spec).unwrap_or_default();
                    send_response(stream, "200 OK", "application/json", &bytes, origin);
                    return true;
                }
                send_response(stream, "404 Not Found", "application/json", b"{\"error\":\"unknown template\"}", origin);
                return true;
            }
            let list: Vec<_> = list_ui_templates()
                .into_iter()
                .map(|(id, desc)| json!({ "id": id, "description": desc }))
                .collect();
            let default_spec = get_ui_template("armory_18");
            let themes = list_ui_themes();
            let formats = list_ui_formats();
            let bytes = serde_json::to_vec(&json!({ "templates": list, "themes": themes, "formats": formats, "default": default_spec })).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("GET", "/api/icon.png") => {
            let res: u32 = query.iter().find(|(k, _)| k == "res").and_then(|(_, v)| v.parse().ok()).unwrap_or(224).clamp(64, 512);
            let yaw: f32 = query.iter().find(|(k, _)| k == "yaw").and_then(|(_, v)| v.parse().ok()).unwrap_or(0.0);
            let pitch: f32 = query.iter().find(|(k, _)| k == "pitch").and_then(|(_, v)| v.parse().ok()).unwrap_or(0.0);
            if let Some(dsl) = query.iter().find(|(k, _)| k == "dsl").map(|(_, v)| v.as_str()) {
                if !dsl.trim().is_empty() {
                    let png = render_cached_dsl_icon_png_ex(dsl, res, yaw, pitch);
                    send_response(stream, "200 OK", "image/png", &png, origin);
                    return true;
                }
            }
            if let Some(preset) = query.iter().find(|(k, _)| k == "preset").map(|(_, v)| v.as_str()) {
                if !preset.is_empty() {
                    let png = render_cached_preset_icon_png_ex(preset, res, yaw, pitch);
                    send_response(stream, "200 OK", "image/png", &png, origin);
                    return true;
                }
            }
            let snap = read_eng(engine).snapshot_for_read();
            let png = render_icon_png_alpha(&snap, res, res);
            send_response(stream, "200 OK", "image/png", &png, origin);
            true
        }
        ("POST", "/api/icon.png") => {
            let res: u32 = query.iter().find(|(k, _)| k == "res").and_then(|(_, v)| v.parse().ok()).unwrap_or(224).clamp(64, 512);
            let yaw: f32 = query.iter().find(|(k, _)| k == "yaw").and_then(|(_, v)| v.parse().ok()).unwrap_or(0.0);
            let pitch: f32 = query.iter().find(|(k, _)| k == "pitch").and_then(|(_, v)| v.parse().ok()).unwrap_or(0.0);
            let raw = String::from_utf8_lossy(body);
            let dsl = if raw.trim_start().starts_with('{') {
                serde_json::from_str::<serde_json::Value>(&raw)
                    .ok()
                    .and_then(|v| v.get("dsl").and_then(|s| s.as_str()).map(|s| s.to_string()))
                    .unwrap_or_else(|| raw.to_string())
            } else {
                raw.to_string()
            };
            let png = render_cached_dsl_icon_png_ex(&dsl, res, yaw, pitch);
            send_response(stream, "200 OK", "image/png", &png, origin);
            true
        }
        ("GET", "/api/ui/render.png") => {
            let tpl = query
                .iter()
                .find(|(k, _)| k == "template")
                .map(|(_, v)| v.as_str())
                .unwrap_or("armory_18");
            let mut spec = match get_ui_template(tpl) {
                Some(s) => s,
                None => {
                    send_response(stream, "404 Not Found", "text/plain", b"Unknown template", origin);
                    return true;
                }
            };
            if let Some(c) = query.iter().find(|(k, _)| k == "cols").and_then(|(_, v)| v.parse().ok()) {
                spec.cols = c;
            }
            if let Some(sz) = query.iter().find(|(k, _)| k == "cell").and_then(|(_, v)| v.parse().ok()) {
                spec.cell_w = sz;
                spec.cell_h = sz;
            }
            if let Some(th) = query.iter().find(|(k, _)| k == "theme").and_then(|(_, v)| UiTheme::by_name(v)) {
                spec.theme = th;
            }
            let png = render_ui_grid_png(&spec);
            send_response(stream, "200 OK", "image/png", &png, origin);
            true
        }
        ("POST", "/api/ui/render.png") => {
            let spec: UiGridSpec = match serde_json::from_slice(body) {
                Ok(s) => s,
                Err(e) => {
                    let msg = format!("Invalid UiGridSpec JSON: {}", e);
                    send_response(stream, "400 Bad Request", "text/plain", msg.as_bytes(), origin);
                    return true;
                }
            };
            set_active_ui(spec.clone(), sse_tx);
            let png = render_ui_grid_png(&spec);
            send_response(stream, "200 OK", "image/png", &png, origin);
            true
        }
        ("POST", "/api/ui/preview.gif") => {
            let spec: UiGridSpec = match serde_json::from_slice(body) {
                Ok(s) => s,
                Err(e) => {
                    let msg = format!("Invalid UiGridSpec JSON: {}", e);
                    send_response(stream, "400 Bad Request", "text/plain", msg.as_bytes(), origin);
                    return true;
                }
            };
            set_active_ui(spec.clone(), sse_tx);
            let frames = query.iter().find(|(k, _)| k == "frames").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(16);
            let fps = query.iter().find(|(k, _)| k == "fps").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(12);
            let gif = render_ui_animated_gif(&spec, frames, fps);
            send_download(stream, "meshforge_ui_anim.gif", "image/gif", &gif, origin);
            true
        }
        ("POST", "/api/ui/assets") => {
            let map: std::collections::HashMap<String, String> = match serde_json::from_slice(body) {
                Ok(m) => m,
                Err(e) => {
                    let msg = format!("Invalid assets JSON: {}", e);
                    send_response(stream, "400 Bad Request", "text/plain", msg.as_bytes(), origin);
                    return true;
                }
            };
            if let Ok(mut g) = active_ui_assets().write() {
                for (k, v) in map {
                    let norm = if v.chars().all(|c| c.is_ascii_digit()) && !v.is_empty() { format!("rbxassetid://{}", v) } else { v };
                    g.insert(k, norm);
                }
            }
            let v = UI_LIVE_VERSION.fetch_add(1, Ordering::Relaxed) + 1;
            let _ = sse_tx.send(format!("{{\"ui_version\":{}}}", v));
            let resp = serde_json::to_vec(&json!({ "ok": true, "ui_version": v })).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &resp, origin);
            true
        }
        ("GET", "/api/ui/roblox.luau") => {
            let spec = if let Some(tpl) = query.iter().find(|(k, _)| k == "template").map(|(_, v)| v.as_str()) {
                get_ui_template(tpl).unwrap_or_else(|| get_ui_template("roblox_store").unwrap())
            } else if let Ok(g) = active_ui_spec().read() {
                g.clone().unwrap_or_else(|| get_ui_template("roblox_store").unwrap())
            } else {
                get_ui_template("roblox_store").unwrap()
            };
            let assets = active_ui_assets().read().map(|g| g.clone()).unwrap_or_default();
            let luau = export_roblox_luau_with_assets(&spec, &assets);
            send_response(stream, "200 OK", "text/plain; charset=utf-8", luau.as_bytes(), origin);
            true
        }
        ("POST", "/api/ui/roblox.luau") => {
            let spec: UiGridSpec = match serde_json::from_slice(body) {
                Ok(s) => s,
                Err(e) => {
                    let msg = format!("Invalid UiGridSpec JSON: {}", e);
                    send_response(stream, "400 Bad Request", "text/plain", msg.as_bytes(), origin);
                    return true;
                }
            };
            set_active_ui(spec.clone(), sse_tx);
            let assets = active_ui_assets().read().map(|g| g.clone()).unwrap_or_default();
            let luau = export_roblox_luau_with_assets(&spec, &assets);
            send_response(stream, "200 OK", "text/plain; charset=utf-8", luau.as_bytes(), origin);
            true
        }
        ("POST", "/api/ui/roblox.rbxmx") => {
            let spec: UiGridSpec = match serde_json::from_slice(body) {
                Ok(s) => s,
                Err(e) => {
                    let msg = format!("Invalid UiGridSpec JSON: {}", e);
                    send_response(stream, "400 Bad Request", "text/plain", msg.as_bytes(), origin);
                    return true;
                }
            };
            set_active_ui(spec.clone(), sse_tx);
            let assets = active_ui_assets().read().map(|g| g.clone()).unwrap_or_default();
            let rbxmx = export_roblox_rbxmx_with_assets(&spec, &assets);
            send_download(stream, "meshforge_ui.rbxmx", "application/xml", rbxmx.as_bytes(), origin);
            true
        }
        ("POST", "/api/ui/roblox-analyze") => {
            let spec: UiGridSpec = match serde_json::from_slice(body) {
                Ok(s) => s,
                Err(e) => {
                    let msg = format!("Invalid UiGridSpec JSON: {}", e);
                    send_response(stream, "400 Bad Request", "text/plain", msg.as_bytes(), origin);
                    return true;
                }
            };
            let stats = analyze_roblox_transform(&spec);
            let bytes = serde_json::to_vec(&stats).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("GET", "/api/ui/version") => {
            let v = UI_LIVE_VERSION.load(Ordering::Relaxed).to_string();
            send_response(stream, "200 OK", "text/plain; charset=utf-8", v.as_bytes(), origin);
            true
        }
        ("GET", "/api/ui/roblox-plugin.luau") => {
            let luau = build_roblox_studio_plugin_luau();
            send_download(stream, "MeshForgeUIImporter.luau", "text/plain; charset=utf-8", luau.as_bytes(), origin);
            true
        }
        ("GET", "/api/anim/spritesheet.png") => {
            let cols = query.iter().find(|(k, _)| k == "cols").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(4);
            let rows = query.iter().find(|(k, _)| k == "rows").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(2);
            let cell = query.iter().find(|(k, _)| k == "cell").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(192);
            let alpha = query.iter().find(|(k, _)| k == "alpha").map(|(_, v)| v != "0" && v != "false").unwrap_or(true);
            let turntable = query.iter().find(|(k, _)| k == "turntable").map(|(_, v)| v == "1" || v == "true").unwrap_or(false);
            let snap = read_eng(engine).snapshot_for_read();
            let png = render_anim_spritesheet_png(&snap, cols, rows, cell, alpha, turntable);
            let fname = if turntable { format!("turntable_{}x{}.png", cols, rows) } else { format!("spritesheet_{}x{}.png", cols, rows) };
            send_download(stream, &fname, "image/png", &png, origin);
            true
        }
        ("GET", "/api/anim/loop.gif") => {
            let res = query.iter().find(|(k, _)| k == "res").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(360).clamp(96, 960);
            let h = query.iter().find(|(k, _)| k == "h").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or((res * 3 / 4).max(96)).clamp(96, 960);
            let frames = query.iter().find(|(k, _)| k == "frames").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(24);
            let fps = query.iter().find(|(k, _)| k == "fps").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(18);
            let turntable = query.iter().find(|(k, _)| k == "turntable").map(|(_, v)| v == "1" || v == "true").unwrap_or(false);
            let mblur = query.iter().find(|(k, _)| k == "motion_blur").map(|(_, v)| v == "1" || v == "true").unwrap_or(false);
            let snap = read_eng(engine).snapshot_for_read();
            let gif = render_anim_gif_ex(&snap, res, h, frames, fps, turntable, mblur);
            let fname = if turntable { "turntable.gif" } else { "animation.gif" };
            send_download(stream, fname, "image/gif", &gif, origin);
            true
        }
        ("GET", "/api/anim/filmstrip.png") => {
            let cols = query.iter().find(|(k, _)| k == "cols").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(4);
            let rows = query.iter().find(|(k, _)| k == "rows").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(2);
            let cell = query.iter().find(|(k, _)| k == "cell").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(256);
            let mblur = query.iter().find(|(k, _)| k == "motion_blur").map(|(_, v)| v == "1" || v == "true").unwrap_or(false);
            let snap = read_eng(engine).snapshot_for_read();
            let png = render_filmstrip_png(&snap, cols, rows, cell, mblur);
            send_download(stream, "filmstrip.png", "image/png", &png, origin);
            true
        }
        ("GET", "/api/anim/audit") => {
            let samples = query.iter().find(|(k, _)| k == "samples").and_then(|(_, v)| v.parse::<usize>().ok()).unwrap_or(16);
            let auto_fix = query.iter().find(|(k, _)| k == "fix").map(|(_, v)| v == "1" || v == "true").unwrap_or(false);
            let report = if auto_fix {
                let mut eng = engine.write().unwrap_or_else(|p| p.into_inner());
                let rep = eng.audit_animation_fix(samples);
                eng.state.version += 1;
                rep
            } else {
                read_eng(engine).snapshot_for_read().audit_animation(samples)
            };
            let bytes = serde_json::to_vec_pretty(&report).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("GET", "/api/anim/roblox.luau") => {
            let preset = query.iter().find(|(k, _)| k == "preset").map(|(_, v)| v.as_str());
            let anim_p = query.iter().find(|(k, _)| k == "anim").map(|(_, v)| v.as_str());
            let mut clip = query.iter().find(|(k, _)| k == "clip").map(|(_, v)| v.as_str());
            let target = query.iter().find(|(k, _)| k == "target").map(|(_, v)| v.as_str()).unwrap_or("");
            let fps = query.iter().find(|(k, _)| k == "fps").and_then(|(_, v)| v.parse::<f32>().ok()).unwrap_or(30.0);
            let looping = query.iter().find(|(k, _)| k == "loop").map(|(_, v)| v != "0" && v != "false").unwrap_or(true);
            let auto_play = query.iter().find(|(k, _)| k == "play").map(|(_, v)| v != "0" && v != "false").unwrap_or(true);
            let mut snap = if let Some(p) = preset {
                let mut e = SceneEngine::empty();
                e.exec(&format!("preset {}", p));
                e
            } else {
                read_eng(engine).snapshot_for_read()
            };
            if let Some(a) = anim_p {
                if let Some(rid) = snap.state.rigs.keys().next().cloned() {
                    snap.exec(&format!("anim_preset {} {}", rid, a));
                    if clip.is_none() { clip = Some(a); }
                }
            }
            match crate::game_export::export_scene_roblox_anim_luau(&snap, clip, fps, looping, target, auto_play) {
                Ok((cname, luau)) => {
                    let fname = format!("{}_anim_import.luau", cname);
                    send_download(stream, &fname, "text/plain; charset=utf-8", luau.as_bytes(), origin);
                }
                Err(e) => send_response(stream, "400 Bad Request", "text/plain; charset=utf-8", e.as_bytes(), origin),
            }
            true
        }
        ("GET", "/api/vfx/roblox.luau") => {
            let tpl = query.iter().find(|(k, _)| k == "template").map(|(_, v)| v.as_str());
            let target = query.iter().find(|(k, _)| k == "target").map(|(_, v)| v.as_str()).unwrap_or("");
            let tex = query.iter().find(|(k, _)| k == "texture").map(|(_, v)| v.as_str()).unwrap_or("");
            let scale = query.iter().find(|(k, _)| k == "scale").and_then(|(_, v)| v.parse::<f32>().ok()).unwrap_or(1.0);
            let snap = read_eng(engine).snapshot_for_read();
            let (vname, luau) = crate::game_export::export_scene_roblox_vfx_luau(&snap, tpl, target, tex, [0.0, 4.0, 0.0], scale);
            send_download(stream, &format!("{}_vfx_import.luau", vname), "text/plain; charset=utf-8", luau.as_bytes(), origin);
            true
        }
        ("GET", "/api/model/roblox.luau") => {
            let preset = query.iter().find(|(k, _)| k == "preset").map(|(_, v)| v.as_str());
            let name = query.iter().find(|(k, _)| k == "name").map(|(_, v)| v.as_str()).unwrap_or("");
            let target = query.iter().find(|(k, _)| k == "target").map(|(_, v)| v.as_str()).unwrap_or("");
            let attach = query.iter().find(|(k, _)| k == "attach").map(|(_, v)| v.as_str()).unwrap_or("");
            let scale = query.iter().find(|(k, _)| k == "scale").and_then(|(_, v)| v.parse::<f32>().ok()).unwrap_or(1.0);
            let snap = if let Some(p) = preset {
                let mut e = SceneEngine::empty();
                e.exec(&format!("preset {}", p));
                e
            } else {
                read_eng(engine).snapshot_for_read()
            };
            let mname = if !name.is_empty() { name } else { preset.unwrap_or("MeshForgeModel") };
            let (out_name, luau) = crate::game_export::export_scene_roblox_model_luau(&snap, mname, target, attach, [0.0, 0.5, 0.0], scale);
            send_download(stream, &format!("{}_model_import.luau", out_name), "text/plain; charset=utf-8", luau.as_bytes(), origin);
            true
        }
        ("GET", "/api/roblox/plugin.luau") => {
            let luau = crate::game_export::build_unified_roblox_plugin_luau();
            send_download(stream, "MeshForgeStudioBridge.lua", "text/plain; charset=utf-8", luau.as_bytes(), origin);
            true
        }
        ("GET", "/api/roblox/version") => {
            let ui_v = UI_LIVE_VERSION.load(Ordering::Relaxed);
            let sc_v = read_eng(engine).state.objects.len() + read_eng(engine).state.clips.len() * 17;
            let body = format!("{{\"ui\":{},\"scene\":{}}}", ui_v, sc_v);
            send_response(stream, "200 OK", "application/json", body.as_bytes(), origin);
            true
        }
        ("GET", "/api/rig/info") => {
            let filter = query.iter().find(|(k, _)| k == "id").map(|(_, v)| v.as_str());
            let snap = read_eng(engine).snapshot_for_read();
            let bytes = serde_json::to_vec_pretty(&snap.rig_info_json(filter)).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("GET", "/api/vfx/audit") => {
            let samples = query.iter().find(|(k, _)| k == "samples").and_then(|(_, v)| v.parse::<usize>().ok()).unwrap_or(12);
            let snap = read_eng(engine).snapshot_for_read();
            let bytes = serde_json::to_vec_pretty(&snap.audit_vfx(samples, &[])).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("GET", "/api/audit") => {
            let verbose = query.iter().find(|(k, _)| k == "verbose").map(|(_, v)| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false);
            let snap = read_eng(engine).snapshot_for_read();
            let val = snap.audit_scene_ex(verbose);
            let bytes = serde_json::to_vec_pretty(&val).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("POST", "/api/audit") => {
            let autofix = query.iter().find(|(k, _)| k == "autofix").map(|(_, v)| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(true);
            let verbose = query.iter().find(|(k, _)| k == "verbose").map(|(_, v)| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false);
            let (val, ver) = if autofix {
                let mut eng = write_eng(engine);
                let v = eng.audit_scene_autofix_ex(verbose);
                (v, Some(eng.state.version))
            } else {
                let snap = read_eng(engine).snapshot_for_read();
                (snap.audit_scene_ex(verbose), None)
            };
            if let Some(version) = ver {
                let _ = sse_tx.send(format!("{{\"version\":{}}}", version));
            }
            let bytes = serde_json::to_vec_pretty(&val).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("GET", "/api/anchors") => {
            let filter = query.iter().find(|(k, _)| k == "id").map(|(_, v)| v.as_str());
            let snap = read_eng(engine).snapshot_for_read();
            let bytes = serde_json::to_vec_pretty(&snap.object_anchors_json(filter)).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("GET", "/api/library") => {
            let dir = std::path::Path::new("library");
            if let Some(name) = query.iter().find(|(k, _)| k == "name").map(|(_, v)| v.as_str()) {
                let safe: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')).collect();
                if safe.is_empty() || safe.contains("..") {
                    send_response(stream, "400 Bad Request", "text/plain", b"Invalid library name", origin);
                    return true;
                }
                match std::fs::read(dir.join(&safe)) {
                    Ok(data) => {
                        let ct = if safe.ends_with(".json") { "application/json" } else { "text/plain; charset=utf-8" };
                        send_response(stream, "200 OK", ct, &data, origin);
                    }
                    Err(_) => send_response(stream, "404 Not Found", "text/plain", b"Not found", origin),
                }
                return true;
            }
            let mut items: Vec<String> = Vec::new();
            if let Ok(rd) = std::fs::read_dir(dir) {
                for ent in rd.flatten() {
                    if let Some(s) = ent.file_name().to_str() {
                        if s.ends_with(".mforge") || s.ends_with(".json") {
                            items.push(s.to_string());
                        }
                    }
                }
            }
            items.sort();
            let bytes = serde_json::to_vec(&items).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("POST", "/api/library") => {
            let raw_name = query.iter().find(|(k, _)| k == "name").map(|(_, v)| v.as_str()).unwrap_or("asset.mforge");
            let safe: String = raw_name.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')).collect();
            if safe.is_empty() || safe.contains("..") || (!safe.ends_with(".mforge") && !safe.ends_with(".json")) {
                send_response(stream, "400 Bad Request", "application/json", b"{\"ok\":false,\"error\":\"invalid name\"}", origin);
                return true;
            }
            let dir = std::path::Path::new("library");
            let _ = std::fs::create_dir_all(dir);
            match std::fs::write(dir.join(&safe), body) {
                Ok(_) => {
                    let b = serde_json::to_vec(&json!({ "ok": true, "name": safe, "bytes": body.len() })).unwrap_or_default();
                    send_response(stream, "200 OK", "application/json", &b, origin);
                }
                Err(e) => {
                    let b = serde_json::to_vec(&json!({ "ok": false, "error": e.to_string() })).unwrap_or_default();
                    send_response(stream, "500 Internal Server Error", "application/json", &b, origin);
                }
            }
            true
        }
        ("POST", "/api/ui/export.zip") => {
            let spec: UiGridSpec = match serde_json::from_slice(body) {
                Ok(s) => s,
                Err(e) => {
                    let msg = format!("Invalid UiGridSpec JSON: {}", e);
                    send_response(stream, "400 Bad Request", "text/plain", msg.as_bytes(), origin);
                    return true;
                }
            };
            set_active_ui(spec.clone(), sse_tx);
            let zip = export_ui_pack_zip(&spec);
            send_download(stream, "meshforge_ui_pack.zip", "application/zip", &zip, origin);
            true
        }
        ("GET", "/api/ui/spec") => {
            send_response(stream, "200 OK", "text/plain; charset=utf-8", UI_COMPACT_SPEC.as_bytes(), origin);
            true
        }
        ("GET", "/api/ui/active") => {
            let spec = active_ui_spec().read().ok().and_then(|g| g.clone())
                .unwrap_or_else(|| get_ui_template("armory_18").unwrap());
            let bytes = serde_json::to_vec(&spec).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("POST", "/api/ui/dsl") => {
            let raw = String::from_utf8_lossy(body);
            let dsl = if raw.trim_start().starts_with('{') {
                serde_json::from_str::<serde_json::Value>(&raw).ok()
                    .and_then(|v| v.get("dsl").and_then(|s| s.as_str()).map(|s| s.to_string()))
                    .unwrap_or_else(|| raw.to_string())
            } else {
                raw.to_string()
            };
            let reset = query.iter().find(|(k, _)| k == "reset").map(|(_, v)| v == "1" || v == "true").unwrap_or(false);
            let (spec, rep) = if reset {
                build_ui_from_dsl(&dsl)
            } else {
                let mut cur = active_ui_spec().read().ok().and_then(|g| g.clone())
                    .unwrap_or_else(|| build_ui_from_dsl("").0);
                let r = exec_ui_dsl(&mut cur, &dsl);
                (cur, r)
            };
            let audit = audit_ui_spec(&spec);
            set_active_ui(spec.clone(), sse_tx);
            let out = json!({
                "ok": true, "commands": rep.commands, "layers": rep.layers,
                "cards": rep.cards, "canvas": [rep.canvas.0, rep.canvas.1],
                "warnings": rep.warnings, "audit": audit, "spec": spec
            });
            let bytes = serde_json::to_vec(&out).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("POST", "/api/ui/audit") => {
            let spec = if body.is_empty() {
                active_ui_spec().read().ok().and_then(|g| g.clone())
                    .unwrap_or_else(|| get_ui_template("armory_18").unwrap())
            } else {
                match serde_json::from_slice::<UiGridSpec>(body) {
                    Ok(s) => s,
                    Err(e) => {
                        let msg = format!("Invalid UiGridSpec JSON: {}", e);
                        send_response(stream, "400 Bad Request", "text/plain", msg.as_bytes(), origin);
                        return true;
                    }
                }
            };
            let bytes = serde_json::to_vec_pretty(&audit_ui_spec(&spec)).unwrap_or_default();
            send_response(stream, "200 OK", "application/json", &bytes, origin);
            true
        }
        ("POST", "/api/ui/export.svg") => {
            let spec: UiGridSpec = match serde_json::from_slice(body) {
                Ok(s) => s,
                Err(e) => {
                    let msg = format!("Invalid UiGridSpec JSON: {}", e);
                    send_response(stream, "400 Bad Request", "text/plain", msg.as_bytes(), origin);
                    return true;
                }
            };
            set_active_ui(spec.clone(), sse_tx);
            let svg = export_ui_svg(&spec);
            send_download(stream, "meshforge_ui.svg", "image/svg+xml; charset=utf-8", svg.as_bytes(), origin);
            true
        }
        ("POST", "/api/ui/export.html") => {
            let spec: UiGridSpec = match serde_json::from_slice(body) {
                Ok(s) => s,
                Err(e) => {
                    let msg = format!("Invalid UiGridSpec JSON: {}", e);
                    send_response(stream, "400 Bad Request", "text/plain", msg.as_bytes(), origin);
                    return true;
                }
            };
            set_active_ui(spec.clone(), sse_tx);
            let html = export_ui_html(&spec);
            send_download(stream, "meshforge_ui.html", "text/html; charset=utf-8", html.as_bytes(), origin);
            true
        }
        _ => false,
    }
}
