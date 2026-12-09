use serde_json::json;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;

use crate::export::{export_glb, export_obj, export_stl, pack_viewport_binary};
use crate::game_export::{export_game_dir, export_game_zip};
use crate::pathtrace::pathtrace_png_ex;
use crate::presets::list_presets;
use crate::render::{render_png_ex, render_sheet_png};
use crate::scene::{SceneEngine, AI_COMPACT_SPEC};
use crate::textures::{get_cached_texture_png, TextureRecipe};
use crate::vfx::{render_vfx_flipbook_png, render_vfx_layer_png, render_vfx_preview_png, vfx_template_stack};

const INDEX_HTML: &str = include_str!("../ui/index.html");
const STYLE_CSS: &str = include_str!("../ui/style.css");
const APP_JS: &str = include_str!("../ui/app.js");

type SseClients = Arc<Mutex<Vec<TcpStream>>>;

fn notify_sse(clients: &SseClients, version: u64) {
    let msg = format!("data: {{\"version\":{}}}\n\n", version);
    if let Ok(mut guard) = clients.lock() {
        guard.retain_mut(|stream| stream.write_all(msg.as_bytes()).is_ok() && stream.flush().is_ok());
    }
}

fn send_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
        status, content_type, body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn send_download(stream: &mut TcpStream, filename: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Disposition: attachment; filename=\"{}\"\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
        content_type, filename, body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn parse_query(path: &str) -> (&str, Vec<(String, String)>) {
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

fn url_decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val as char);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(' ');
            i += 1;
            continue;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

fn handle_client(mut stream: TcpStream, engine: Arc<RwLock<SceneEngine>>, clients: SseClients) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut req_line = String::new();
    if reader.read_line(&mut req_line).unwrap_or(0) == 0 { return; }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 { return; }
    let method = parts[0];
    let full_path = parts[1];

    let mut content_len = 0usize;
    loop {
        let mut hline = String::new();
        if reader.read_line(&mut hline).unwrap_or(0) == 0 { break; }
        let tr = hline.trim();
        if tr.is_empty() { break; }
        if let Some((k, v)) = tr.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            }
        }
    }

    let mut body = vec![0u8; content_len.min(8 * 1024 * 1024)];
    if content_len > 0 {
        let _ = reader.read_exact(&mut body);
    }

    if method == "OPTIONS" {
        let hdr = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nConnection: close\r\n\r\n";
        let _ = stream.write_all(hdr.as_bytes());
        return;
    }

    let (path, query) = parse_query(full_path);

    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => {
            send_response(&mut stream, "200 OK", "text/html; charset=utf-8", INDEX_HTML.as_bytes());
        }
        ("GET", "/style.css") => {
            send_response(&mut stream, "200 OK", "text/css; charset=utf-8", STYLE_CSS.as_bytes());
        }
        ("GET", "/app.js") => {
            send_response(&mut stream, "200 OK", "application/javascript; charset=utf-8", APP_JS.as_bytes());
        }
        ("GET", "/api/events") => {
            let hdr = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\nAccess-Control-Allow-Origin: *\r\n\r\nretry: 1500\n\n";
            if stream.write_all(hdr.as_bytes()).is_ok() && stream.flush().is_ok() {
                if let Ok(mut g) = clients.lock() { g.push(stream); }
            }
        }
        ("GET", "/api/state") => {
            let eng = engine.read().unwrap();
            let payload = json!({
                "state": eng.state,
                "dsl": eng.to_dsl(),
                "summary": eng.summarize(),
                "spec": AI_COMPACT_SPEC
            });
            drop(eng);
            let bytes = serde_json::to_vec(&payload).unwrap_or_default();
            send_response(&mut stream, "200 OK", "application/json", &bytes);
        }
        ("GET", "/api/summary") => {
            let eng = engine.read().unwrap();
            let s = eng.summarize();
            drop(eng);
            send_response(&mut stream, "200 OK", "text/plain; charset=utf-8", s.as_bytes());
        }
        ("GET", "/api/presets") => {
            let list: Vec<_> = list_presets().into_iter().map(|(n, d)| json!({"name": n, "desc": d})).collect();
            let bytes = serde_json::to_vec(&list).unwrap_or_default();
            send_response(&mut stream, "200 OK", "application/json", &bytes);
        }
        ("GET", "/api/meshes.bin") => {
            let eng = engine.read().unwrap();
            let bin = pack_viewport_binary(&eng);
            drop(eng);
            send_response(&mut stream, "200 OK", "application/octet-stream", &bin);
        }
        ("POST", "/api/exec") => {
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
                let mut eng = engine.write().unwrap();
                eng.exec(&script)
            };
            notify_sse(&clients, report.version);
            let bytes = serde_json::to_vec(&report).unwrap_or_default();
            send_response(&mut stream, "200 OK", "application/json", &bytes);
        }
        ("GET", "/api/tex") => {
            let recipe_str = query.iter().find(|(k, _)| k == "r").map(|(_, v)| v.as_str()).unwrap_or("noise");
            let map_kind = query.iter().find(|(k, _)| k == "map").map(|(_, v)| v.as_str()).unwrap_or("albedo");
            let recipe = TextureRecipe::parse(recipe_str);
            let png = get_cached_texture_png(&recipe, map_kind);
            send_response(&mut stream, "200 OK", "image/png", &png);
        }
        ("GET", "/api/vfx/preview.png") => {
            let name = query.iter().find(|(k, _)| k == "name").map(|(_, v)| v.as_str()).unwrap_or("");
            let t = query.iter().find(|(k, _)| k == "t").and_then(|(_, v)| v.parse::<f32>().ok()).unwrap_or(0.45);
            let res = query.iter().find(|(k, _)| k == "res").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(192);
            let eng = engine.read().unwrap();
            let stack = eng.state.vfx_stacks.get(name).cloned().unwrap_or_else(|| vfx_template_stack("fireball", "preview"));
            drop(eng);
            let png = render_vfx_preview_png(&stack, t, res);
            send_response(&mut stream, "200 OK", "image/png", &png);
        }
        ("GET", "/api/vfx/layer.png") => {
            let name = query.iter().find(|(k, _)| k == "name").map(|(_, v)| v.as_str()).unwrap_or("");
            let lid = query.iter().find(|(k, _)| k == "layer").map(|(_, v)| v.as_str()).unwrap_or("");
            let t = query.iter().find(|(k, _)| k == "t").and_then(|(_, v)| v.parse::<f32>().ok()).unwrap_or(0.45);
            let eng = engine.read().unwrap();
            let layer_opt = eng.state.vfx_stacks.get(name).and_then(|s| s.layers.iter().find(|l| l.id == lid)).cloned();
            drop(eng);
            let png = if let Some(l) = layer_opt {
                render_vfx_layer_png(&l, t, 96)
            } else {
                render_vfx_preview_png(&vfx_template_stack("fireball", "p"), t, 96)
            };
            send_response(&mut stream, "200 OK", "image/png", &png);
        }
        ("GET", "/api/vfx/flipbook.png") => {
            let name = query.iter().find(|(k, _)| k == "name").map(|(_, v)| v.as_str()).unwrap_or("");
            let cols = query.iter().find(|(k, _)| k == "cols").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(4);
            let rows = query.iter().find(|(k, _)| k == "rows").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(4);
            let cell = query.iter().find(|(k, _)| k == "cell").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(128);
            let eng = engine.read().unwrap();
            let stack = eng.state.vfx_stacks.get(name).cloned()
                .or_else(|| eng.state.vfx_stacks.values().next().cloned())
                .unwrap_or_else(|| vfx_template_stack("fireball", "fx"));
            drop(eng);
            let fname = format!("{}_flipbook_{}x{}.png", stack.id, cols, rows);
            let png = render_vfx_flipbook_png(&stack, cols, rows, cell, stack.duration);
            send_download(&mut stream, &fname, "image/png", &png);
        }
        ("GET", "/api/render.png") => {
            let q = query.iter().find(|(k, _)| k == "quality").map(|(_, v)| v.as_str()).unwrap_or("draft");
            let def_res = match q { "ultra" => 1920, "high" => 1280, _ => 768 };
            let min_tex = match q { "ultra" => 2048, "high" => 1024, _ => 512 };
            let sh_res = match q { "ultra" => 2048, "high" => 1536, _ => 768 };
            let res = query.iter().find(|(k, _)| k == "res").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(def_res);
            let eng = engine.read().unwrap();
            let png = render_png_ex(&eng, res, (res * 3 / 4).max(64), min_tex, sh_res);
            drop(eng);
            send_response(&mut stream, "200 OK", "image/png", &png);
        }
        ("GET", "/api/render-sheet.png") => {
            let res = query.iter().find(|(k, _)| k == "res").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(640);
            let eng = engine.read().unwrap();
            let png = render_sheet_png(&eng, res);
            drop(eng);
            send_response(&mut stream, "200 OK", "image/png", &png);
        }
        ("GET", "/api/pathtrace.png") => {
            let q = query.iter().find(|(k, _)| k == "quality").map(|(_, v)| v.as_str()).unwrap_or("draft");
            let def_res = match q { "ultra" => 1920, "high" => 1280, _ => 640 };
            let def_spp = match q { "ultra" => 96, "high" => 56, _ => 32 };
            let min_tex = match q { "ultra" => 2048, "high" => 1024, _ => 512 };
            let res = query.iter().find(|(k, _)| k == "res").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(def_res);
            let spp = query.iter().find(|(k, _)| k == "samples").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(def_spp);
            let eng = engine.read().unwrap();
            let png = pathtrace_png_ex(&eng, res, (res * 3 / 4).max(64), spp, min_tex);
            drop(eng);
            send_response(&mut stream, "200 OK", "image/png", &png);
        }
        ("GET", "/api/export/glb") => {
            let eng = engine.read().unwrap();
            let glb = export_glb(&eng);
            drop(eng);
            send_download(&mut stream, "scene.glb", "model/gltf-binary", &glb);
        }
        ("GET", "/api/export/obj") => {
            let eng = engine.read().unwrap();
            let obj = export_obj(&eng);
            drop(eng);
            send_download(&mut stream, "scene.obj", "text/plain; charset=utf-8", obj.as_bytes());
        }
        ("GET", "/api/export/stl") => {
            let eng = engine.read().unwrap();
            let stl = export_stl(&eng);
            drop(eng);
            send_download(&mut stream, "scene.stl", "application/sla", &stl);
        }
        ("GET", "/api/export/mforge") | ("GET", "/api/export/aiblend") => {
            let eng = engine.read().unwrap();
            let dsl = eng.to_dsl();
            drop(eng);
            send_download(&mut stream, "scene.mforge", "text/plain; charset=utf-8", dsl.as_bytes());
        }
        ("GET", "/api/export/godot") | ("GET", "/api/export/unreal") | ("GET", "/api/export/roblox") => {
            let target = path.rsplit('/').next().unwrap_or("godot");
            let name = query.iter().find(|(k, _)| k == "name").map(|(_, v)| v.as_str()).unwrap_or("meshforge_asset");
            let eng = engine.read().unwrap();
            let zip = export_game_zip(&eng, target, name);
            drop(eng);
            let fname = format!("{}_{}.zip", name, target);
            send_download(&mut stream, &fname, "application/zip", &zip);
        }
        ("POST", "/api/export/sync") => {
            let text = String::from_utf8_lossy(&body);
            let v = serde_json::from_str::<serde_json::Value>(&text).unwrap_or_else(|_| json!({}));
            let target = v.get("engine").and_then(|x| x.as_str()).unwrap_or("godot");
            let dir = v.get("dir").and_then(|x| x.as_str()).unwrap_or("").trim();
            let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("meshforge_asset");
            if dir.is_empty() {
                let b = serde_json::to_vec(&json!({"ok": false, "error": "missing target directory"})).unwrap_or_default();
                send_response(&mut stream, "400 Bad Request", "application/json", &b);
            } else {
                let eng = engine.read().unwrap();
                let res = export_game_dir(&eng, target, name, dir);
                drop(eng);
                let resp = match res {
                    Ok(n) => json!({"ok": true, "engine": target, "dir": dir, "bytes": n}),
                    Err(e) => json!({"ok": false, "error": e}),
                };
                let b = serde_json::to_vec(&resp).unwrap_or_default();
                send_response(&mut stream, "200 OK", "application/json", &b);
            }
        }
        _ => {
            send_response(&mut stream, "404 Not Found", "text/plain", b"Not Found");
        }
    }
}

pub fn run_server(port: u16, engine: SceneEngine, open_app: bool) -> std::io::Result<()> {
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

    for conn in listener.incoming() {
        if let Ok(stream) = conn {
            let eng = Arc::clone(&shared_eng);
            let cl = Arc::clone(&clients);
            thread::spawn(move || handle_client(stream, eng, cl));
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
