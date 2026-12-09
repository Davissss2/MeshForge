// Standard Model Context Protocol (MCP) stdio JSON-RPC 2.0 server
// Bidirectional --live proxy to running AIBlend Studio HTTP server OR 100% standalone headless!

use serde_json::{json, Value};
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::net::TcpStream;

use crate::export::{export_glb, export_obj, export_stl};
use crate::game_export::{export_game_dir, export_game_zip};
use crate::pathtrace::pathtrace_png_ex;
use crate::presets::list_presets;
use crate::render::{render_png_ex, render_sheet_png};
use crate::scene::{SceneEngine, AI_COMPACT_SPEC};
use crate::textures::{encode_png, generate_texture_maps, TextureRecipe};
use crate::vfx::{render_vfx_flipbook_png, vfx_template_stack};

// Minimal HTTP client for bidirectional --live sync (zero crate deps)
fn http_call(live_addr: &str, method: &str, path: &str, body: Option<&[u8]>) -> Option<Vec<u8>> {
    let addr = live_addr.trim_start_matches("http://").trim_end_matches('/');
    let mut stream = TcpStream::connect(addr).ok()?;
    let body_bytes = body.unwrap_or(&[]);
    let req = format!(
        "{} {} HTTP/1.1\r\nHost: {}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        method, path, addr, body_bytes.len()
    );
    stream.write_all(req.as_bytes()).ok()?;
    if !body_bytes.is_empty() {
        stream.write_all(body_bytes).ok()?;
    }
    stream.flush().ok()?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).ok()?;
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    Some(raw[split + 4..].to_vec())
}

fn tools_list() -> Value {
    json!({
        "tools": [
            {
                "name": "scene_exec",
                "description": "Batch-execute compact MeshForge Micro-DSL commands (primitives, CSG booleans, ground/stack/align/scatter, modifiers, PBR textures, lights, camera, animations) in 1 call.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "dsl": { "type": "string", "description": "Micro-DSL commands separated by ';' or newline. Call scene_spec once if unsure." }
                    },
                    "required": ["dsl"]
                }
            },
            {
                "name": "scene_state",
                "description": "Return ultra-compact ~80-token scene summary (bounds, verts, objects, materials) and optional full .mforge DSL.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "include_dsl": { "type": "boolean", "description": "Include full reversible Micro-DSL script" }
                    }
                }
            },
            {
                "name": "scene_texture",
                "description": "Generate procedural PBR texture (albedo + normal + roughness) and assign to material or save PNGs.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "material": { "type": "string", "description": "Material id to assign texture to" },
                        "recipe": { "type": "string", "description": "Compact recipe e.g. brick:#a64432,#d6cfc2,s=4,b=0.7" },
                        "save_prefix": { "type": "string", "description": "Optional file path prefix for _albedo.png, _normal.png, _roughness.png" }
                    },
                    "required": ["recipe"]
                }
            },
            {
                "name": "scene_preset",
                "description": "Load a built-in parametric 3D preset or 'list' to list all presets.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "Preset name or 'list'" }
                    },
                    "required": ["name"]
                }
            },
            {
                "name": "scene_export",
                "description": "Export current 3D scene to .glb (instanced glTF 2.0 + embedded PBR textures), .obj, .stl, or .mforge.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Output file path (.glb, .obj, .stl, or .mforge)" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "scene_render",
                "description": "Render headless multithreaded shadow-mapped PBR PNG (0 GPU). Set sheet=true for a 4-view (Persp/Front/Side/Top) 2x2 contact sheet in 1 image!",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Output PNG path" },
                        "width": { "type": "integer", "description": "Width in px (default 512)" },
                        "height": { "type": "integer", "description": "Height in px (default 384)" },
                        "sheet": { "type": "boolean", "description": "Render 2x2 4-view contact sheet in 1 PNG" },
                        "pathtrace": { "type": "boolean", "description": "Use BVH Monte Carlo Path Tracer (Cycles-style GI + reflections)" },
                        "samples": { "type": "integer", "description": "Path tracer samples per pixel (default 32 draft / 56 high / 96 ultra)" },
                        "quality": { "type": "string", "description": "draft (fast AI preview) | high (1280px + 1K PBR textures) | ultra (1920px + 2K textures + 96spp path trace)" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "scene_vfx_flipbook",
                "description": "Export a layered AAA VFX stack (from scene or template: fireball|slash|portal|shockwave|lightning|aura) as a game-ready spritesheet/flipbook PNG atlas.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "VFX stack id in scene or template name" },
                        "path": { "type": "string", "description": "Output PNG file path" },
                        "cols": { "type": "integer", "description": "Atlas columns (default 4)" },
                        "rows": { "type": "integer", "description": "Atlas rows (default 4)" },
                        "cell": { "type": "integer", "description": "Cell pixel size (default 128)" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "scene_export_game",
                "description": "Export a complete multi-engine game asset pack (.zip or folder) for Godot 4 (.glb + -col + .gdshader + .tscn + .gd + ORM + flipbooks), Unreal Engine 5 (.glb + UBX/UCX + LODs + HLSL + import_ue5.py + ORM), or Roblox Studio (20k-tri-safe .glb + .rbxmx + Luau + SurfaceAppearance maps + Grid4x4 flipbook).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "engine": { "type": "string", "description": "Target engine: godot | unreal | roblox" },
                        "path": { "type": "string", "description": "Output .zip path or directory path" },
                        "name": { "type": "string", "description": "Asset base name (default: meshforge_asset)" }
                    },
                    "required": ["engine", "path"]
                }
            },
            {
                "name": "scene_spec",
                "description": "Return ultra-compact ~290-token MeshForge Micro-DSL syntax reference.",
                "inputSchema": { "type": "object", "properties": {} }
            }
        ]
    })
}

fn call_tool(engine: &mut SceneEngine, live_addr: Option<&str>, name: &str, args: &Value) -> Value {
    let text = match name {
        "scene_spec" => AI_COMPACT_SPEC.to_string(),
        "scene_exec" => {
            let dsl = args.get("dsl").and_then(|v| v.as_str()).unwrap_or("");
            if let Some(addr) = live_addr {
                if let Some(body) = http_call(addr, "POST", "/api/exec", Some(dsl.as_bytes())) {
                    if let Ok(v) = serde_json::from_slice::<Value>(&body) {
                        let ok = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false);
                        let exec_n = v.get("executed").and_then(|x| x.as_u64()).unwrap_or(0);
                        let sum = v.get("summary").and_then(|x| x.as_str()).unwrap_or("");
                        let errs = v.get("errors").and_then(|x| x.as_array()).map(|a| {
                            a.iter().filter_map(|e| e.as_str()).collect::<Vec<_>>().join(" | ")
                        }).unwrap_or_default();
                        return json!({ "content": [{ "type": "text", "text": if ok { format!("OK [LIVE] ({} ops)\n{}", exec_n, sum) } else { format!("PARTIAL [LIVE] ({} ops, errors: {})\n{}", exec_n, errs, sum) } }] });
                    }
                }
            }
            let rep = engine.exec(dsl);
            if rep.errors.is_empty() {
                format!("OK ({} ops)\n{}", rep.executed, rep.summary)
            } else {
                format!("PARTIAL ({} ops, errors: {})\n{}", rep.executed, rep.errors.join(" | "), rep.summary)
            }
        }
        "scene_state" => {
            let inc = args.get("include_dsl").and_then(|v| v.as_bool()).unwrap_or(false);
            if let Some(addr) = live_addr {
                if let Some(body) = http_call(addr, "GET", "/api/state", None) {
                    if let Ok(v) = serde_json::from_slice::<Value>(&body) {
                        let sum = v.get("summary").and_then(|x| x.as_str()).unwrap_or("");
                        let dsl = v.get("dsl").and_then(|x| x.as_str()).unwrap_or("");
                        return json!({ "content": [{ "type": "text", "text": if inc { format!("{}\n---DSL---\n{}", sum, dsl) } else { sum.to_string() } }] });
                    }
                }
            }
            if inc { format!("{}\n---DSL---\n{}", engine.summarize(), engine.to_dsl()) } else { engine.summarize() }
        }
        "scene_preset" => {
            let pname = args.get("name").and_then(|v| v.as_str()).unwrap_or("list");
            if pname == "list" {
                list_presets().into_iter().map(|(n, d)| format!("- {}: {}", n, d)).collect::<Vec<_>>().join("\n")
            } else {
                let cmd = format!("preset {}", pname);
                return call_tool(engine, live_addr, "scene_exec", &json!({ "dsl": cmd }));
            }
        }
        "scene_texture" => {
            let recipe_str = args.get("recipe").and_then(|v| v.as_str()).unwrap_or("noise");
            let mat = args.get("material").and_then(|v| v.as_str());
            let save_prefix = args.get("save_prefix").and_then(|v| v.as_str());
            let mut msgs = Vec::new();
            if let Some(m) = mat {
                let cmd = format!("tex {} {}", m, recipe_str);
                if let Some(addr) = live_addr {
                    let _ = http_call(addr, "POST", "/api/exec", Some(cmd.as_bytes()));
                } else {
                    let _ = engine.exec(&cmd);
                }
                msgs.push(format!("Assigned {} to mat '{}'", recipe_str, m));
            }
            if let Some(prefix) = save_prefix {
                let rec = TextureRecipe::parse(recipe_str);
                let maps = generate_texture_maps(&rec);
                let p_a = format!("{}_albedo.png", prefix);
                let p_n = format!("{}_normal.png", prefix);
                let p_r = format!("{}_roughness.png", prefix);
                let _ = fs::write(&p_a, encode_png(maps.width, maps.height, &maps.albedo));
                let _ = fs::write(&p_n, encode_png(maps.width, maps.height, &maps.normal));
                let _ = fs::write(&p_r, encode_png(maps.width, maps.height, &maps.roughness));
                msgs.push(format!("Saved {}, {}, {} ({}x{})", p_a, p_n, p_r, maps.width, maps.height));
            }
            if msgs.is_empty() { format!("Parsed recipe: {}", TextureRecipe::parse(recipe_str).format_compact()) }
            else { msgs.join("\n") }
        }
        "scene_export" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("scene.glb");
            let ext = path.rsplit('.').next().unwrap_or("glb").to_lowercase();
            let bytes = if let Some(addr) = live_addr {
                let ep = match ext.as_str() {
                    "obj" => "/api/export/obj",
                    "stl" => "/api/export/stl",
                    "mforge" | "aiblend" | "dsl" => "/api/export/mforge",
                    _ => "/api/export/glb",
                };
                http_call(addr, "GET", ep, None)
            } else {
                None
            };
            let data = bytes.unwrap_or_else(|| match ext.as_str() {
                "obj" => export_obj(engine).into_bytes(),
                "stl" => export_stl(engine),
                "mforge" | "aiblend" | "dsl" => engine.to_dsl().into_bytes(),
                _ => export_glb(engine),
            });
            match fs::write(path, &data) {
                Ok(_) => format!("Exported {} ({} bytes)", path, data.len()),
                Err(e) => format!("Export error: {}", e),
            }
        }
        "scene_render" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("render.png");
            let quality = args.get("quality").and_then(|v| v.as_str()).unwrap_or("draft");
            let def_w = match quality { "ultra" => 1920, "high" => 1280, _ => 512 };
            let def_spp = match quality { "ultra" => 96, "high" => 56, _ => 32 };
            let min_tex = match quality { "ultra" => 2048, "high" => 1024, _ => 256 };
            let sh_res = match quality { "ultra" => 2048, "high" => 1536, _ => 768 };
            let w = args.get("width").and_then(|v| v.as_u64()).unwrap_or(def_w) as u32;
            let h = args.get("height").and_then(|v| v.as_u64()).unwrap_or((w as u64 * 3 / 4).max(64)) as u32;
            let sheet = args.get("sheet").and_then(|v| v.as_bool()).unwrap_or(false);
            let pt = args.get("pathtrace").and_then(|v| v.as_bool()).unwrap_or(quality == "ultra");
            let spp = args.get("samples").and_then(|v| v.as_u64()).unwrap_or(def_spp) as u32;
            let live_png = live_addr.and_then(|addr| {
                let ep = if sheet { format!("/api/render-sheet.png?res={}", w) }
                    else if pt { format!("/api/pathtrace.png?res={}&samples={}&quality={}", w, spp, quality) }
                    else { format!("/api/render.png?res={}&quality={}", w, quality) };
                http_call(addr, "GET", &ep, None)
            });
            let png = live_png.unwrap_or_else(|| {
                if sheet { render_sheet_png(engine, w) }
                else if pt { pathtrace_png_ex(engine, w, h, spp, min_tex) }
                else { render_png_ex(engine, w, h, min_tex, sh_res) }
            });
            match fs::write(path, &png) {
                Ok(_) => format!("Rendered {} ({} bytes{})", path, png.len(), if sheet { ", 4-view sheet" } else { "" }),
                Err(e) => format!("Render error: {}", e),
            }
        }
        "scene_vfx_flipbook" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("fireball");
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("vfx_flipbook.png");
            let cols = args.get("cols").and_then(|v| v.as_u64()).unwrap_or(4) as u32;
            let rows = args.get("rows").and_then(|v| v.as_u64()).unwrap_or(4) as u32;
            let cell = args.get("cell").and_then(|v| v.as_u64()).unwrap_or(128) as u32;
            let live_png = live_addr.and_then(|addr| {
                http_call(addr, "GET", &format!("/api/vfx/flipbook.png?name={}&cols={}&rows={}&cell={}", name, cols, rows, cell), None)
            });
            let png = live_png.unwrap_or_else(|| {
                let stack = engine.state.vfx_stacks.get(name).cloned().unwrap_or_else(|| vfx_template_stack(name, name));
                render_vfx_flipbook_png(&stack, cols, rows, cell, stack.duration)
            });
            match fs::write(path, &png) {
                Ok(_) => format!("Exported VFX flipbook {} ({}x{} @ {}px, {} bytes)", path, cols, rows, cell, png.len()),
                Err(e) => format!("Flipbook error: {}", e),
            }
        }
        "scene_export_game" => {
            let target = args.get("engine").and_then(|v| v.as_str()).unwrap_or("godot");
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("asset_pack.zip");
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("meshforge_asset");
            if path.to_lowercase().ends_with(".zip") {
                let bytes = live_addr
                    .and_then(|addr| http_call(addr, "GET", &format!("/api/export/{}?name={}", target, name), None))
                    .unwrap_or_else(|| export_game_zip(engine, target, name));
                match fs::write(path, &bytes) {
                    Ok(_) => format!("Exported {} game pack {} ({} bytes)", target, path, bytes.len()),
                    Err(e) => format!("Export error: {}", e),
                }
            } else {
                match export_game_dir(engine, target, name, path) {
                    Ok(n) => format!("Exported {} game folder {} ({} bytes)", target, path, n),
                    Err(e) => format!("Export error: {}", e),
                }
            }
        }
        _ => format!("Unknown tool '{}'", name),
    };

    json!({ "content": [{ "type": "text", "text": text }] })
}

pub fn run_mcp_stdio(live_addr: Option<String>) {
    let mut engine = SceneEngine::empty();
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let Ok(raw) = line else { break };
        let trimmed = raw.trim();
        if trimmed.is_empty() { continue; }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else { continue };
        let id = req.get("id").cloned();
        let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or(json!({}));

        let result = match method {
            "initialize" => Some(json!({
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "meshforge", "version": "0.2.0" }
            })),
            "notifications/initialized" => None,
            "ping" => Some(json!({})),
            "tools/list" => Some(tools_list()),
            "tools/call" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                Some(call_tool(&mut engine, live_addr.as_deref(), name, &args))
            }
            _ => Some(json!({})),
        };

        if let (Some(req_id), Some(res)) = (id, result) {
            let resp = json!({ "jsonrpc": "2.0", "id": req_id, "result": res });
            let _ = writeln!(stdout, "{}", resp);
            let _ = stdout.flush();
        }
    }
}
