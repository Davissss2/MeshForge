mod project_store;
mod studio_routes;
mod ui_routes;

use serde_json::json;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::thread;
use std::time::Duration;

use crate::export::{export_glb, export_obj, export_stl, export_vox, pack_viewport_binary};
use crate::game_export::{export_game_dir, export_game_zip};
use crate::pathtrace::pathtrace_png_full;
use crate::presets::list_presets;
use crate::render::{render_png_ex, render_sheet_png, render_vfx_time_sheet_png};
use crate::scene::{SceneEngine, AI_COMPACT_SPEC};
use crate::textures::{get_cached_texture_png, TextureRecipe};
use crate::vfx::{render_vfx_flipbook_png, render_vfx_layer_png, render_vfx_preview_png, vfx_template_stack};

const INDEX_HTML: &str = include_str!("../ui/index.html");
const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;
const MAX_HEADERS: usize = 64;
const MAX_SSE_CLIENTS: usize = 32;
const MAX_CONCURRENT_CONNS: usize = 32;

type SseClients = Arc<Mutex<Vec<TcpStream>>>;

fn read_eng(lock: &RwLock<SceneEngine>) -> RwLockReadGuard<'_, SceneEngine> {
    lock.read().unwrap_or_else(|e| e.into_inner())
}

fn write_eng(lock: &RwLock<SceneEngine>) -> RwLockWriteGuard<'_, SceneEngine> {
    lock.write().unwrap_or_else(|e| e.into_inner())
}

fn sanitize_filename(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' })
        .collect();
    if clean.is_empty() { "download.bin".into() } else { clean }
}

pub(crate) fn is_loopback_origin(origin: &str) -> bool {
    let o = origin.trim().to_ascii_lowercase();
    for prefix in ["http://127.0.0.1", "http://localhost", "http://[::1]"] {
        if let Some(rest) = o.strip_prefix(prefix) {
            if rest.is_empty() || rest.starts_with(':') || rest.starts_with('/') {
                return true;
            }
        }
    }
    false
}

fn cors_header(origin: Option<&str>) -> String {
    match origin {
        Some(o) if is_loopback_origin(o) => format!("Access-Control-Allow-Origin: {}\r\nVary: Origin\r\n", o.trim()),
        _ => String::new(),
    }
}

fn send_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8], origin: Option<&str>) {
    let cors = cors_header(origin);
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n{}Cache-Control: no-cache\r\nConnection: close\r\n\r\n",
        status, content_type, body.len(), cors
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn send_download(stream: &mut TcpStream, filename: &str, content_type: &str, body: &[u8], origin: Option<&str>) {
    let safe = sanitize_filename(filename);
    let cors = cors_header(origin);
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Disposition: attachment; filename=\"{}\"\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n",
        content_type, safe, body.len(), cors
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

pub(crate) fn parse_query(path: &str) -> (&str, Vec<(String, String)>) {
    match path.split_once('?') {
        Some((p, q)) => {
            let pairs = q
                .split('&')
                .filter_map(|kv| {
                    let (k, v) = kv.split_once('=')?;
                    Some((k.to_string(), url_decode(v)))
                })
                .collect();
            (p, pairs)
        }
        None => (path, Vec::new()),
    }
}

pub(crate) fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn handle_client(
    mut stream: TcpStream,
    engine: Arc<RwLock<SceneEngine>>,
    clients: SseClients,
    sse_tx: mpsc::Sender<String>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));

    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut req_line = String::new();
    if reader.read_line(&mut req_line).unwrap_or(0) == 0 || req_line.len() > 16384 { return; }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 { return; }
    let method = parts[0];
    let full_path = parts[1];

    let mut content_len = 0usize;
    let mut origin_hdr: Option<String> = None;
    let mut saw_header_end = false;
    for _ in 0..MAX_HEADERS {
        let mut hline = String::new();
        if reader.read_line(&mut hline).unwrap_or(0) == 0 {
            saw_header_end = true;
            break;
        }
        if hline.len() > 16384 {
            send_response(&mut stream, "431 Request Header Fields Too Large", "text/plain", b"Header too large", None);
            return;
        }
        let tr = hline.trim();
        if tr.is_empty() {
            saw_header_end = true;
            break;
        }
        if let Some((k, v)) = tr.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            } else if k.eq_ignore_ascii_case("origin") {
                origin_hdr = Some(v.trim().to_string());
            }
        }
    }
    if !saw_header_end {
        send_response(&mut stream, "431 Request Header Fields Too Large", "text/plain", b"Too many headers", None);
        return;
    }

    let origin = origin_hdr.as_deref();
    if content_len > MAX_BODY_BYTES {
        send_response(&mut stream, "413 Payload Too Large", "text/plain", b"Body exceeds 8MB limit", origin);
        return;
    }

    let mut body = vec![0u8; content_len];
    if content_len > 0 && reader.read_exact(&mut body).is_err() {
        send_response(&mut stream, "400 Bad Request", "text/plain", b"Truncated request body", origin);
        return;
    }

    if method == "OPTIONS" {
        let cors = cors_header(origin);
        let hdr = format!(
            "HTTP/1.1 204 No Content\r\n{}Access-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nConnection: close\r\n\r\n",
            cors
        );
        let _ = stream.write_all(hdr.as_bytes());
        return;
    }

    // Block cross-origin browser mutations (prevents malicious websites hitting localhost POST endpoints)
    if method == "POST" {
        if let Some(o) = origin {
            if !is_loopback_origin(o) {
                send_response(&mut stream, "403 Forbidden", "text/plain", b"Cross-origin POST denied", None);
                return;
            }
        }
    }

    let (path, query) = parse_query(full_path);

    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => {
            send_response(&mut stream, "200 OK", "text/html; charset=utf-8", INDEX_HTML.as_bytes(), origin);
        }
        ("GET", "/api/events") => {
            let cors = cors_header(origin);
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n{}\r\nretry: 1500\n\n",
                cors
            );
            let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
            if stream.write_all(hdr.as_bytes()).is_ok() && stream.flush().is_ok() {
                if let Ok(mut g) = clients.lock() {
                    if g.len() >= MAX_SSE_CLIENTS {
                        g.remove(0);
                    }
                    g.push(stream);
                }
            }
        }
        ("GET", "/api/state") => {
            let snap = read_eng(&engine).snapshot_for_read();
            let dsl = snap.to_dsl();
            let summary = snap.summarize_with_dsl_len(Some(dsl.len()));
            let payload = json!({
                "state": snap.state,
                "dsl": dsl,
                "summary": summary,
                "spec": AI_COMPACT_SPEC
            });
            let bytes = serde_json::to_vec(&payload).unwrap_or_default();
            send_response(&mut stream, "200 OK", "application/json", &bytes, origin);
        }
        ("GET", "/api/summary") => {
            let snap = read_eng(&engine).snapshot_for_read();
            let s = snap.summarize();
            send_response(&mut stream, "200 OK", "text/plain; charset=utf-8", s.as_bytes(), origin);
        }
        ("GET", "/api/presets") => {
            let list: Vec<_> = list_presets().into_iter().map(|(n, d)| json!({"name": n, "desc": d})).collect();
            let bytes = serde_json::to_vec(&list).unwrap_or_default();
            send_response(&mut stream, "200 OK", "application/json", &bytes, origin);
        }
        ("GET", "/api/meshes.bin") => {
            let snap = read_eng(&engine).snapshot_for_read();
            let bin = pack_viewport_binary(&snap);
            send_response(&mut stream, "200 OK", "application/octet-stream", &bin, origin);
        }
        ("POST", "/api/import") => {
            let raw_name = query.iter().find(|(k, _)| k == "name").map(|(_, v)| v.as_str()).unwrap_or("imported.glb");
            let (stem, ext) = match raw_name.rsplit_once('.') {
                Some((s, e)) => (s, e),
                None => (raw_name, "glb"),
            };
            let res = {
                let mut eng = write_eng(&engine);
                eng.import_mesh_bytes(stem, ext, &body)
            };
            match res {
                Ok((id, verts, tris, ver)) => {
                    let _ = sse_tx.send(format!("{{\"version\":{}}}", ver));
                    let b = serde_json::to_vec(&json!({ "ok": true, "id": id, "verts": verts, "tris": tris, "version": ver })).unwrap_or_default();
                    send_response(&mut stream, "200 OK", "application/json", &b, origin);
                }
                Err(e) => {
                    let b = serde_json::to_vec(&json!({ "ok": false, "error": e })).unwrap_or_default();
                    send_response(&mut stream, "400 Bad Request", "application/json", &b, origin);
                }
            }
        }
        ("POST", "/api/exec") => {
            let is_ai = query.iter().any(|(k, v)| k == "source" && v == "ai");
            if is_ai && project_store::is_ai_paused() {
                let fb = project_store::pending_notes_json();
                let bytes = serde_json::to_vec(&json!({
                    "ok": false,
                    "paused": true,
                    "errors": ["AI paused by human in MeshForge Studio"],
                    "feedback": fb
                }))
                .unwrap_or_default();
                send_response(&mut stream, "423 Locked", "application/json", &bytes, origin);
                return;
            }
            let text = String::from_utf8_lossy(&body);
            let script = if text.trim_start().starts_with('{') {
                serde_json::from_str::<serde_json::Value>(&text)
                    .ok()
                    .and_then(|v| v.get("dsl").or_else(|| v.get("script")).and_then(|s| s.as_str()).map(|s| s.to_string()))
                    .unwrap_or_else(|| text.to_string())
            } else {
                text.to_string()
            };
            let report = {
                let mut eng = write_eng(&engine);
                eng.exec(&script)
            };
            let _ = sse_tx.send(format!("{{\"version\":{}}}", report.version));
            let bytes = serde_json::to_vec(&report).unwrap_or_default();
            send_response(&mut stream, "200 OK", "application/json", &bytes, origin);
        }
        ("GET", "/api/tex") => {
            let recipe_str = query.iter().find(|(k, _)| k == "r").map(|(_, v)| v.as_str()).unwrap_or("noise");
            if recipe_str.trim().to_ascii_lowercase().starts_with("img:") {
                send_response(&mut stream, "403 Forbidden", "text/plain", b"External img: texture reads disabled over HTTP", origin);
                return;
            }
            let map_kind = query.iter().find(|(k, _)| k == "map").map(|(_, v)| v.as_str()).unwrap_or("albedo");
            let recipe = TextureRecipe::parse(recipe_str);
            let png = get_cached_texture_png(&recipe, map_kind);
            send_response(&mut stream, "200 OK", "image/png", &png, origin);
        }
        ("GET", "/api/vfx/preview.png") => {
            let name = query.iter().find(|(k, _)| k == "name").map(|(_, v)| v.as_str()).unwrap_or("");
            let t = query.iter().find(|(k, _)| k == "t").and_then(|(_, v)| v.parse::<f32>().ok()).unwrap_or(0.45);
            let res = query.iter().find(|(k, _)| k == "res").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(192);
            let stack = {
                let eng = read_eng(&engine);
                eng.state.vfx_stacks.get(name).cloned().unwrap_or_else(|| vfx_template_stack("fireball", "preview"))
            };
            let png = render_vfx_preview_png(&stack, t, res);
            send_response(&mut stream, "200 OK", "image/png", &png, origin);
        }
        ("GET", "/api/vfx/layer.png") => {
            let name = query.iter().find(|(k, _)| k == "name").map(|(_, v)| v.as_str()).unwrap_or("");
            let lid = query.iter().find(|(k, _)| k == "layer").map(|(_, v)| v.as_str()).unwrap_or("");
            let t = query.iter().find(|(k, _)| k == "t").and_then(|(_, v)| v.parse::<f32>().ok()).unwrap_or(0.45);
            let layer_opt = {
                let eng = read_eng(&engine);
                eng.state.vfx_stacks.get(name).and_then(|s| s.layers.iter().find(|l| l.id == lid)).cloned()
            };
            let png = if let Some(l) = layer_opt {
                render_vfx_layer_png(&l, t, 96)
            } else {
                render_vfx_preview_png(&vfx_template_stack("fireball", "p"), t, 96)
            };
            send_response(&mut stream, "200 OK", "image/png", &png, origin);
        }
        ("GET", "/api/vfx/flipbook.png") => {
            let name = query.iter().find(|(k, _)| k == "name").map(|(_, v)| v.as_str()).unwrap_or("");
            let cols = query.iter().find(|(k, _)| k == "cols").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(4);
            let rows = query.iter().find(|(k, _)| k == "rows").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(4);
            let cell = query.iter().find(|(k, _)| k == "cell").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(128);
            let stack = {
                let eng = read_eng(&engine);
                eng.state.vfx_stacks.get(name).cloned()
                    .or_else(|| eng.state.vfx_stacks.values().next().cloned())
                    .unwrap_or_else(|| vfx_template_stack("fireball", "fx"))
            };
            let fname = format!("{}_flipbook_{}x{}.png", stack.id, cols, rows);
            let png = render_vfx_flipbook_png(&stack, cols, rows, cell, stack.duration);
            send_download(&mut stream, &fname, "image/png", &png, origin);
        }
        ("GET", "/api/vfx/sheet.png") => {
            let cols = query.iter().find(|(k, _)| k == "cols").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(2);
            let rows = query.iter().find(|(k, _)| k == "rows").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(2);
            let cell = query.iter().find(|(k, _)| k == "cell").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(320);
            let snap = read_eng(&engine).snapshot_for_read();
            let png = render_vfx_time_sheet_png(&snap, cols, rows, cell);
            send_response(&mut stream, "200 OK", "image/png", &png, origin);
        }
        ("GET", "/api/render.png") => {
            let q = query.iter().find(|(k, _)| k == "quality").map(|(_, v)| v.as_str()).unwrap_or("draft");
            let def_res = match q { "ultra" => 1920, "high" => 1280, _ => 768 };
            let min_tex = match q { "ultra" => 2048, "high" => 1024, _ => 512 };
            let sh_res = match q { "ultra" => 2048, "high" => 1536, _ => 768 };
            let res = query.iter().find(|(k, _)| k == "res").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(def_res).clamp(64, 3840);
            let h = query.iter().find(|(k, _)| k == "h").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or((res * 3 / 4).max(64)).clamp(64, 2160);
            let snap = read_eng(&engine).snapshot_for_read();
            let png = render_png_ex(&snap, res, h, min_tex, sh_res);
            send_response(&mut stream, "200 OK", "image/png", &png, origin);
        }
        ("GET", "/api/render-sheet.png") => {
            let res = query.iter().find(|(k, _)| k == "res").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(640).clamp(256, 2048);
            let snap = read_eng(&engine).snapshot_for_read();
            let png = render_sheet_png(&snap, res);
            send_response(&mut stream, "200 OK", "image/png", &png, origin);
        }
        ("GET", "/api/pathtrace.png") => {
            let q = query.iter().find(|(k, _)| k == "quality").map(|(_, v)| v.as_str()).unwrap_or("draft");
            let def_res = match q { "ultra" => 1920, "high" => 1280, _ => 640 };
            let def_spp = match q { "ultra" => 96, "high" => 56, _ => 32 };
            let min_tex = match q { "ultra" => 2048, "high" => 1024, _ => 512 };
            let res = query.iter().find(|(k, _)| k == "res").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(def_res).clamp(64, 3840);
            let h = query.iter().find(|(k, _)| k == "h").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or((res * 3 / 4).max(64)).clamp(64, 2160);
            let spp = query.iter().find(|(k, _)| k == "samples").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(def_spp).clamp(8, 512);
            let alpha = query.iter().find(|(k, _)| k == "alpha").map(|(_, v)| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false);
            let snap = read_eng(&engine).snapshot_for_read();
            let png = pathtrace_png_full(&snap, res, h, spp, min_tex, alpha);
            send_response(&mut stream, "200 OK", "image/png", &png, origin);
        }
        ("GET", "/api/export/glb") => {
            let snap = read_eng(&engine).snapshot_for_read();
            let glb = export_glb(&snap);
            send_download(&mut stream, "scene.glb", "model/gltf-binary", &glb, origin);
        }
        ("GET", "/api/export/obj") => {
            let snap = read_eng(&engine).snapshot_for_read();
            let obj = export_obj(&snap);
            send_download(&mut stream, "scene.obj", "text/plain; charset=utf-8", obj.as_bytes(), origin);
        }
        ("GET", "/api/export/stl") => {
            let snap = read_eng(&engine).snapshot_for_read();
            let stl = export_stl(&snap);
            send_download(&mut stream, "scene.stl", "application/sla", &stl, origin);
        }
        ("GET", "/api/export/vox") => {
            let snap = read_eng(&engine).snapshot_for_read();
            let cell = query.iter().find(|(k, _)| k == "cell").and_then(|(_, v)| v.parse::<f32>().ok()).unwrap_or(0.05);
            let vox = export_vox(&snap, cell);
            send_download(&mut stream, "scene.vox", "application/octet-stream", &vox, origin);
        }
        ("GET", "/api/export/mforge") | ("GET", "/api/export/aiblend") => {
            let dsl = read_eng(&engine).to_dsl();
            send_download(&mut stream, "scene.mforge", "text/plain; charset=utf-8", dsl.as_bytes(), origin);
        }
        ("GET", "/api/export/godot") | ("GET", "/api/export/unreal") | ("GET", "/api/export/roblox") => {
            let target = path.rsplit('/').next().unwrap_or("godot");
            let name = query.iter().find(|(k, _)| k == "name").map(|(_, v)| v.as_str()).unwrap_or("meshforge_asset");
            let snap = read_eng(&engine).snapshot_for_read();
            let zip = export_game_zip(&snap, target, name);
            let fname = format!("{}_{}.zip", name, target);
            send_download(&mut stream, &fname, "application/zip", &zip, origin);
        }
        ("POST", "/api/export/sync") => {
            let text = String::from_utf8_lossy(&body);
            let v = serde_json::from_str::<serde_json::Value>(&text).unwrap_or_else(|_| json!({}));
            let target = v.get("engine").and_then(|x| x.as_str()).unwrap_or("godot");
            let dir = v.get("dir").and_then(|x| x.as_str()).unwrap_or("").trim();
            let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("meshforge_asset");
            let invalid_dir = dir.is_empty()
                || dir.contains("..")
                || dir.starts_with('/')
                || dir.starts_with('\\')
                || dir.contains(':')
                || std::path::Path::new(dir).is_absolute();
            if invalid_dir {
                let b = serde_json::to_vec(&json!({"ok": false, "error": "invalid target directory (must be a safe relative path without '..')"})).unwrap_or_default();
                send_response(&mut stream, "400 Bad Request", "application/json", &b, origin);
            } else {
                let snap = read_eng(&engine).snapshot_for_read();
                let res = export_game_dir(&snap, target, name, dir);
                let resp = match res {
                    Ok(n) => json!({"ok": true, "engine": target, "dir": dir, "bytes": n}),
                    Err(e) => json!({"ok": false, "error": e}),
                };
                let b = serde_json::to_vec(&resp).unwrap_or_default();
                send_response(&mut stream, "200 OK", "application/json", &b, origin);
            }
        }
        _ => {
            if !studio_routes::try_handle_studio_route(&mut stream, method, path, &query, &body, origin, &engine, &sse_tx)
                && !ui_routes::try_handle_ui_route(&mut stream, method, path, &query, &body, origin, &engine, &sse_tx)
            {
                send_response(&mut stream, "404 Not Found", "text/plain", b"Not Found", origin);
            }
        }
    }
}

pub fn run_server(port: u16, mut engine: SceneEngine, open_app: bool) -> std::io::Result<()> {
    engine.restrict_fs_import = true;
    let addr = format!("127.0.0.1:{}", port);
    let listener = TcpListener::bind(&addr)?;
    let url = format!("http://{}", addr);
    eprintln!("MeshForge Studio running at {}", url);
    eprintln!("API: POST {}/api/exec | GET {}/api/summary | GET {}/api/render-sheet.png | GET {}/api/export/glb", url, url, url, url);

    if open_app {
        launch_desktop_window(&url);
    }

    let shared_eng = Arc::new(RwLock::new(engine));
    let clients: SseClients = Arc::new(Mutex::new(Vec::new()));
    let active_conns = Arc::new(AtomicUsize::new(0));

    // Dedicated async SSE broadcaster thread so stalled tabs never block POST /api/exec
    let (sse_tx, sse_rx) = mpsc::channel::<String>();
    let sse_clients_bg = Arc::clone(&clients);
    thread::spawn(move || {
        while let Ok(mut payload) = sse_rx.recv() {
            // Coalesce burst scene updates to latest payload (preserving UI & AI activity events)
            while let Ok(newer) = sse_rx.try_recv() {
                if (payload.contains("ui_version") && !newer.contains("ui_version"))
                    || payload.contains("ai_event")
                    || payload.contains("ai_media")
                    || payload.contains("workspace")
                {
                    let msg = format!("data: {}\n\n", payload);
                    if let Ok(mut guard) = sse_clients_bg.lock() {
                        guard.retain_mut(|stream| stream.write_all(msg.as_bytes()).is_ok() && stream.flush().is_ok());
                    }
                }
                payload = newer;
            }
            let msg = format!("data: {}\n\n", payload);
            if let Ok(mut guard) = sse_clients_bg.lock() {
                guard.retain_mut(|stream| stream.write_all(msg.as_bytes()).is_ok() && stream.flush().is_ok());
            }
        }
    });

    for conn in listener.incoming() {
        if let Ok(mut stream) = conn {
            if active_conns.load(Ordering::Relaxed) >= MAX_CONCURRENT_CONNS {
                send_response(&mut stream, "503 Service Unavailable", "text/plain", b"Server busy", None);
                continue;
            }
            active_conns.fetch_add(1, Ordering::Relaxed);
            let eng = Arc::clone(&shared_eng);
            let cl = Arc::clone(&clients);
            let tx = sse_tx.clone();
            let counter = Arc::clone(&active_conns);
            thread::spawn(move || {
                handle_client(stream, eng, cl, tx);
                counter.fetch_sub(1, Ordering::Relaxed);
            });
        }
    }
    Ok(())
}

fn launch_desktop_window(url: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        let app_arg = format!("--app={}", url);
        let candidates = [
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            "msedge",
        ];
        for exe in candidates {
            if Command::new(exe)
                .args([&app_arg, "--window-size=1440,900", "--disable-extensions"])
                .spawn()
                .is_ok()
            {
                return;
            }
        }
        let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}
