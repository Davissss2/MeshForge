// Standard Model Context Protocol (MCP) stdio JSON-RPC 2.0 server
// Bidirectional --live proxy to running AIBlend Studio HTTP server OR 100% standalone headless!

mod app_preview;
mod app_studio;
pub mod app_studio_bus;
pub(crate) mod app_studio_live;
mod app_studio_projects;
mod handlers_render;
mod handlers_roblox;
mod handlers_roblox_rig;
mod handlers_roblox_split;
mod schemas;

use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::sync::{mpsc, Arc, Condvar, Mutex, OnceLock};
use std::thread;
#[cfg(feature = "web-ui")]
use std::io::Read;
#[cfg(feature = "web-ui")]
use std::net::{TcpStream, ToSocketAddrs};
#[cfg(feature = "web-ui")]
use std::time::Duration;

use crate::export::{export_glb, export_obj, export_stl};
use crate::mcp_roblox::write_file_auto;
use crate::presets::list_presets;
use crate::render::render_png_ex;
use crate::scene::SceneEngine;
use crate::textures::{encode_png, generate_texture_maps, TextureRecipe};
use schemas::tools_list_for_profile;
pub(super) fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            use std::fmt::Write;
            let _ = write!(out, "%{:02X}", b);
        }
    }
    out
}

// Hardened HTTP client for bidirectional --live sync (timeouts + 2xx status check, zero crate deps)
#[cfg(feature = "web-ui")]
pub(super) fn http_call(live_addr: &str, method: &str, path: &str, content_type: &str, body: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let addr_str = live_addr.trim_start_matches("http://").trim_end_matches('/');
    let sock_addr = addr_str
        .to_socket_addrs()
        .map_err(|e| format!("resolve {}: {}", addr_str, e))?
        .next()
        .ok_or_else(|| format!("no address for {}", addr_str))?;
    let mut stream = TcpStream::connect_timeout(&sock_addr, Duration::from_secs(5))
        .map_err(|e| format!("connect {}: {}", addr_str, e))?;
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_read_timeout(Some(Duration::from_secs(120)));

    let body_bytes = body.unwrap_or(&[]);
    let req = format!(
        "{} {} HTTP/1.1\r\nHost: {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        method, path, addr_str, content_type, body_bytes.len()
    );
    stream.write_all(req.as_bytes()).map_err(|e| format!("write header: {}", e))?;
    if !body_bytes.is_empty() {
        stream.write_all(body_bytes).map_err(|e| format!("write body: {}", e))?;
    }
    stream.flush().map_err(|e| format!("flush: {}", e))?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).map_err(|e| format!("read response: {}", e))?;
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").ok_or("malformed HTTP response")?;
    let status_line = std::str::from_utf8(&raw[..split]).unwrap_or("").lines().next().unwrap_or("");
    let status_code: u16 = status_line.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    if !(200..300).contains(&status_code) {
        let msg = String::from_utf8_lossy(&raw[split + 4..]);
        return Err(format!("HTTP {} from {}: {}", status_code, path, msg.trim()));
    }
    Ok(raw[split + 4..].to_vec())
}

#[cfg(not(feature = "web-ui"))]
pub(super) fn http_call(live_addr: &str, _method: &str, _path: &str, _content_type: &str, _body: Option<&[u8]>) -> Result<Vec<u8>, String> {
    Err(format!("Live Studio HTTP ({}) unavailable in headless build (rebuild with --features web-ui)", live_addr))
}

pub(super) fn tool_ok(text: String) -> Value {
    json!({ "content": [{ "type": "text", "text": text }] })
}

pub(super) fn tool_err(text: String) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": true })
}

fn prepend_mforge_vars(dsl: &str, vars: Option<&Value>) -> String {
    let Some(map) = vars.and_then(|v| v.as_object()) else {
        return dsl.to_string();
    };
    let mut prefix = String::new();
    for (k, v) in map {
        let key = k.trim().trim_start_matches('$');
        if !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            let val_s = v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string());
            prefix.push_str(&format!("let {} = {}\n", key, val_s.trim()));
        }
    }
    if prefix.is_empty() {
        dsl.to_string()
    } else {
        format!("{}{}", prefix, dsl)
    }
}

struct ScenePoolLru {
    map: HashMap<String, (SceneEngine, u64)>,
    tick: u64,
}

impl ScenePoolLru {
    fn new() -> Self {
        Self { map: HashMap::with_capacity(24), tick: 0 }
    }

    fn get_or_insert_mut(&mut self, sid: &str) -> &mut SceneEngine {
        const MAX_SCENES: usize = 24;
        self.tick = self.tick.wrapping_add(1);
        let t = self.tick;
        if let Some((_, ts)) = self.map.get_mut(sid) {
            *ts = t;
            return &mut self.map.get_mut(sid).unwrap().0;
        }
        while self.map.len() >= MAX_SCENES {
            if let Some(oldest) = self.map.iter().min_by_key(|(_, (_, ts))| *ts).map(|(k, _)| k.clone()) {
                self.map.remove(&oldest);
            } else {
                break;
            }
        }
        self.map.insert(sid.to_string(), (SceneEngine::empty(), t));
        &mut self.map.get_mut(sid).unwrap().0
    }

    fn list_sessions(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.map.keys().cloned().collect();
        keys.sort();
        keys
    }

    fn remove(&mut self, sid: &str) -> bool {
        self.map.remove(sid).is_some()
    }
}

fn scene_pool() -> &'static Mutex<ScenePoolLru> {
    static POOL: OnceLock<Mutex<ScenePoolLru>> = OnceLock::new();
    POOL.get_or_init(|| Mutex::new(ScenePoolLru::new()))
}

pub(crate) fn scene_id_from_args(args: &Value) -> Option<String> {
    args.get("scene_id")
        .or_else(|| args.get("session"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && *s != "default")
        .map(|s| s.to_string())
}

fn load_dsl_from_args(args: &Value) -> Result<String, String> {
    let inline = args.get("dsl").and_then(|v| v.as_str()).unwrap_or("");
    let file_part = if let Some(fpath) = args.get("file").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
        let p = std::path::Path::new(fpath);
        let raw = std::fs::read_to_string(p)
            .map_err(|e| format!("Failed reading scene file '{}': {}", fpath, e))?;
        let expanded = crate::scene::include::resolve_includes(raw.trim_start_matches('\u{feff}'), p.parent(), false)?;
        Some(expanded)
    } else {
        None
    };
    let combined = match file_part {
        Some(f) if inline.trim().is_empty() => f,
        Some(f) => format!("{}\n{}", f, inline),
        None => {
            if inline.contains("include") {
                crate::scene::include::resolve_includes(inline, std::env::current_dir().ok().as_deref(), false)
                    .unwrap_or_else(|_| inline.to_string())
            } else {
                inline.to_string()
            }
        }
    };
    Ok(prepend_mforge_vars(&combined, args.get("vars")))
}

pub(crate) fn http_post_helper(addr: &str, endpoint: &str, content_type: &str, body: Option<&[u8]>) -> Result<Vec<u8>, String> {
    http_call(addr, "POST", endpoint, content_type, body)
}

pub(super) fn call_tool(engine: &mut SceneEngine, live_addr: Option<&str>, name: &str, args: &Value) -> Value {
    if name == "scene_state" {
        if args.get("drop_session").and_then(|v| v.as_bool()).unwrap_or(false)
            || args.get("action").and_then(|v| v.as_str()) == Some("drop_session")
        {
            if let Some(sid) = scene_id_from_args(args) {
                let removed = scene_pool().lock().map(|mut p| p.remove(&sid)).unwrap_or(false);
                return tool_ok(serde_json::to_string(&json!({
                    "dropped": removed,
                    "scene_id": sid
                })).unwrap_or_default());
            }
            return tool_err("drop_session requires non-default 'scene_id' or 'session'".into());
        }
        if args.get("list_sessions").and_then(|v| v.as_bool()).unwrap_or(false)
            || args.get("action").and_then(|v| v.as_str()) == Some("list_sessions")
        {
            let mut sessions = vec!["default".to_string()];
            if let Ok(p) = scene_pool().lock() {
                sessions.extend(p.list_sessions());
            }
            return tool_ok(serde_json::to_string(&json!({
                "sessions": sessions,
                "count": sessions.len(),
                "max_named_sessions": 24
            })).unwrap_or_default());
        }
    }
    if let Some(sid) = scene_id_from_args(args) {
        let Ok(mut pool) = scene_pool().lock() else {
            return tool_err("scene_pool lock poisoned".into());
        };
        let sub_eng = pool.get_or_insert_mut(&sid);
        return call_tool_inner(sub_eng, None, name, args);
    }
    call_tool_inner(engine, live_addr, name, args)
}

fn call_tool_inner(engine: &mut SceneEngine, live_addr: Option<&str>, name: &str, args: &Value) -> Value {
    if let Some(st_res) = app_studio::try_call_studio_tool(engine, name, args) {
        return st_res;
    }
    if let Some(ui_res) = crate::mcp_ui::try_call_ui_tool(name, args, live_addr, http_post_helper) {
        return ui_res;
    }
    if let Some(sfx_res) = crate::mcp_sfx::try_call_sfx_tool(engine, name, args) {
        return sfx_res;
    }
    if let Some(rnd_res) = handlers_render::try_call_render_export_tool(engine, live_addr, name, args) {
        return rnd_res;
    }
    if let Some(rbx_res) = handlers_roblox::try_call_roblox_tool(engine, live_addr, name, args) {
        return rbx_res;
    }
    match name {
        "scene_spec" => {
            let topic = args.get("topic").and_then(|v| v.as_str()).unwrap_or("core");
            tool_ok(crate::scene::compact_spec_topic(topic).to_string())
        }
        "scene_lint" => {
            let full_dsl = match load_dsl_from_args(args) {
                Ok(s) => s,
                Err(e) => return tool_err(e),
            };
            let rep = engine.lint_dsl_json(&full_dsl);
            tool_ok(serde_json::to_string(&rep).unwrap_or_default())
        }
        "scene_check" => {
            let has_input = args.get("dsl").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false)
                || args.get("file").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false);
            let mut target_engine = if has_input {
                let full_dsl = match load_dsl_from_args(args) {
                    Ok(s) => s,
                    Err(e) => return tool_err(e),
                };
                let mut dry = engine.snapshot_for_read();
                let rep = dry.exec(&full_dsl);
                (dry, rep.errors)
            } else {
                (engine.snapshot_for_read(), Vec::new())
            };
            let t = args.get("time").and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(target_engine.0.state.timeline.time).max(0.0);
            target_engine.0.state.timeline.time = t;
            let mut q_args = Vec::new();
            if let Some(ar) = args.get("aspect").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                q_args.push(format!("aspect={}", ar));
            }
            let mut out = target_engine.0.query_audit_json(&q_args, t);
            out["dsl_errors"] = json!(target_engine.1);
            if !target_engine.1.is_empty() {
                out["ok"] = json!(false);
            }
            tool_ok(serde_json::to_string(&out).unwrap_or_default())
        }
        "scene_exec" => {
            let full_dsl = match load_dsl_from_args(args) {
                Ok(s) => s,
                Err(e) => return tool_err(e),
            };
            let dsl = full_dsl.as_str();
            if let Some(addr) = live_addr {
                match http_call(addr, "POST", "/api/exec?source=ai", "text/plain", Some(dsl.as_bytes())) {
                    Ok(body) => match serde_json::from_slice::<Value>(&body) {
                        Ok(v) => {
                            let ok = v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false);
                            let exec_n = v.get("executed").and_then(|x| x.as_u64()).unwrap_or(0);
                            let sum = v.get("summary").and_then(|x| x.as_str()).unwrap_or("");
                            let errs = v.get("errors").and_then(|x| x.as_array()).map(|a| {
                                a.iter().filter_map(|e| e.as_str()).collect::<Vec<_>>().join(" | ")
                            }).unwrap_or_default();
                            if ok {
                                tool_ok(format!("OK [LIVE] ({} ops)\n{}", exec_n, sum))
                            } else {
                                tool_err(format!("PARTIAL [LIVE] ({} ops, errors: {})\n{}", exec_n, errs, sum))
                            }
                        }
                        Err(e) => tool_err(format!("LIVE invalid JSON: {}", e)),
                    },
                    Err(e) => tool_err(format!("LIVE server unreachable ({}): {}", addr, e)),
                }
            } else {
                let atomic = args.get("atomic").and_then(|v| v.as_bool()).unwrap_or(true);
                let dry_run = args.get("dry_run").and_then(|v| v.as_bool()).unwrap_or(false);
                let summary_mode = args.get("summary").and_then(|v| v.as_str()).unwrap_or("compact");
                let critique = args.get("critique").and_then(|v| v.as_bool()).unwrap_or(false);
                let out_paths: Vec<String> = args
                    .get("out")
                    .and_then(|v| v.as_array())
                    .map(|arr| arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                    .unwrap_or_default();
                let rep = engine.exec_with_opts(dsl, atomic, dry_run, summary_mode);
                let tag = if dry_run { "DRY_RUN " } else { "" };
                if rep.errors.is_empty() {
                    let mut extra = String::new();
                    if critique && !dry_run {
                        let cl = engine.craft_lint_json();
                        if cl["issue_count"].as_u64().unwrap_or(0) > 0 {
                            extra.push_str(&format!("\nCRITIQUE: {}", serde_json::to_string(&cl).unwrap_or_default()));
                        }
                    }
                    if !dry_run && !out_paths.is_empty() {
                        for p in &out_paths {
                            let ext = std::path::Path::new(p).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                            crate::mcp_roblox::ensure_parent_dir(p);
                            let res = match ext.as_str() {
                                "png" => std::fs::write(p, render_png_ex(engine, 512, 384, 256, 768)).map(|_| "png"),
                                "glb" => std::fs::write(p, export_glb(engine)).map(|_| "glb"),
                                "obj" => std::fs::write(p, export_obj(engine)).map(|_| "obj"),
                                "stl" => std::fs::write(p, export_stl(engine)).map(|_| "stl"),
                                _ => Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "unsupported fused out ext")),
                            };
                            match res {
                                Ok(k) => extra.push_str(&format!("\nOUT[{}]: {}", k, p)),
                                Err(e) => extra.push_str(&format!("\nOUT_ERR[{}]: {}", p, e)),
                            }
                        }
                    }
                    let sid_tag = scene_id_from_args(args)
                        .map(|s| format!("[scene_id={}] ", s))
                        .unwrap_or_default();
                    if rep.summary.is_empty() {
                        tool_ok(format!("OK {}{}({} ops, v={}){}", sid_tag, tag, rep.executed, rep.version, extra))
                    } else {
                        tool_ok(format!("OK {}{}({} ops)\n{}{}", sid_tag, tag, rep.executed, rep.summary, extra))
                    }
                } else {
                    let prefix = if atomic && !dry_run { "ROLLED_BACK" } else { "PARTIAL" };
                    if rep.summary.is_empty() {
                        tool_err(format!("{} {}({} ops, errors: {})", prefix, tag, rep.executed, rep.errors.join(" | ")))
                    } else {
                        tool_err(format!("{} {}({} ops, errors: {})\n{}", prefix, tag, rep.executed, rep.errors.join(" | "), rep.summary))
                    }
                }
            }
        }
        "scene_qa_pack" => {
            let opts = crate::cli_qa::QaPackOptions {
                out_dir: args.get("out_dir").and_then(|v| v.as_str()).map(|s| s.to_string()),
                res: args.get("res").and_then(|v| v.as_u64()).unwrap_or(512) as u32,
                include_sheet: args.get("sheet").and_then(|v| v.as_bool()).unwrap_or(false),
                include_skeleton: args.get("skeleton").and_then(|v| v.as_bool()).unwrap_or(true),
                time: args.get("time").and_then(|v| v.as_f64()).map(|t| t as f32),
                ..Default::default()
            };
            let pack = crate::cli_qa::build_scene_qa_pack(engine, &opts);
            tool_ok(serde_json::to_string(&pack).unwrap_or_default())
        }
        "spatial_query" => {
            let kind = args.get("kind").and_then(|v| v.as_str()).unwrap_or("stats");
            let q_args: Vec<String> = args
                .get("args")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()).or_else(|| Some(x.to_string())))
                        .collect()
                })
                .unwrap_or_default();
            match engine.spatial_query_json(kind, &q_args) {
                Ok(v) => tool_ok(serde_json::to_string(&v).unwrap_or_default()),
                Err(e) => tool_err(e),
            }
        }
        "scene_state" => {
            let inc = args.get("include_dsl").and_then(|v| v.as_bool()).unwrap_or(false);
            if let Some(addr) = live_addr {
                if !inc {
                    match http_call(addr, "GET", "/api/summary", "text/plain", None) {
                        Ok(body) => tool_ok(String::from_utf8_lossy(&body).into_owned()),
                        Err(e) => tool_err(format!("LIVE server error: {}", e)),
                    }
                } else {
                    match http_call(addr, "GET", "/api/state", "text/plain", None) {
                        Ok(body) => match serde_json::from_slice::<Value>(&body) {
                            Ok(v) => {
                                let sum = v.get("summary").and_then(|x| x.as_str()).unwrap_or("");
                                let dsl = v.get("dsl").and_then(|x| x.as_str()).unwrap_or("");
                                tool_ok(format!("{}\n---DSL---\n{}", sum, dsl))
                            }
                            Err(e) => tool_err(format!("LIVE invalid JSON: {}", e)),
                        },
                        Err(e) => tool_err(format!("LIVE server error: {}", e)),
                    }
                }
            } else {
                let sid_lbl = scene_id_from_args(args).unwrap_or_else(|| "default".into());
                let sid_hdr = if sid_lbl != "default" { format!("[scene_id={}]\n", sid_lbl) } else { String::new() };
                if inc {
                    let dsl = engine.to_dsl();
                    tool_ok(format!("{}{}\n---DSL---\n{}", sid_hdr, engine.summarize_with_dsl_len(Some(dsl.len())), dsl))
                } else {
                    tool_ok(format!("{}{}", sid_hdr, engine.summarize()))
                }
            }
        }
        "scene_preset" => {
            let pname = args.get("name").and_then(|v| v.as_str()).unwrap_or("list");
            if pname == "list" {
                tool_ok(list_presets().into_iter().map(|(n, d)| format!("- {}: {}", n, d)).collect::<Vec<_>>().join("\n"))
            } else {
                let weapon = args.get("weapon").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
                let cmd = match weapon {
                    Some(w) => format!("preset {} weapon={}", pname, w),
                    None => format!("preset {}", pname),
                };
                call_tool_inner(engine, live_addr, "scene_exec", &json!({ "dsl": cmd }))
            }
        }
        "scene_texture" => {
            let recipe_str = args.get("recipe").and_then(|v| v.as_str()).unwrap_or("noise");
            let res_opt = args.get("res").and_then(|v| v.as_u64()).map(|r| (r as u32).clamp(16, 2048));
            let mat = args.get("material").and_then(|v| v.as_str());
            let save_prefix = args.get("save_prefix").and_then(|v| v.as_str());
            let mut msgs = Vec::new();
            let eff_recipe_str = if let Some(r) = res_opt {
                if recipe_str.contains("res=") { recipe_str.to_string() } else { format!("{},res={}", recipe_str, r) }
            } else {
                recipe_str.to_string()
            };
            if let Some(m) = mat {
                let cmd = format!("tex {} {}", m, eff_recipe_str);
                if let Some(addr) = live_addr {
                    if let Err(e) = http_call(addr, "POST", "/api/exec", "text/plain", Some(cmd.as_bytes())) {
                        return tool_err(format!("LIVE texture assign failed: {}", e));
                    }
                } else {
                    let rep = engine.exec(&cmd);
                    if !rep.ok {
                        return tool_err(format!("Texture assign error: {}", rep.errors.join(" | ")));
                    }
                }
                msgs.push(format!("Assigned {} to mat '{}'", eff_recipe_str, m));
            }
            if let Some(prefix) = save_prefix {
                let mut rec = TextureRecipe::parse(&eff_recipe_str);
                if let Some(r) = res_opt { rec.res = r; }
                let maps = generate_texture_maps(&rec);
                let p_a = format!("{}_albedo.png", prefix);
                let p_n = format!("{}_normal.png", prefix);
                let p_r = format!("{}_roughness.png", prefix);
                let rough_rgba = maps.roughness_rgba_bytes();
                for (p, buf) in [(&p_a, &maps.albedo), (&p_n, &maps.normal), (&p_r, &rough_rgba)] {
                    if let Err(e) = write_file_auto(p, encode_png(maps.width, maps.height, buf)) {
                        return tool_err(format!("Failed writing {}: {}", p, e));
                    }
                }
                msgs.push(format!("Saved {}, {}, {} ({}x{})", p_a, p_n, p_r, maps.width, maps.height));
            }
            if msgs.is_empty() {
                tool_ok(format!("Parsed recipe: {}", TextureRecipe::parse(&eff_recipe_str).format_compact()))
            } else {
                tool_ok(msgs.join("\n"))
            }
        }
        "scene_save" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("scene.mf");
            let proj = args.get("project").and_then(|v| v.as_str());
            if let Some(addr) = live_addr {
                let p_norm = path.replace('\\', "/");
                let (proj_opt, stem) = if let Some(pr) = proj {
                    let s = std::path::Path::new(&p_norm).file_stem().and_then(|x| x.to_str()).unwrap_or("modelo");
                    (Some(pr.to_string()), s.to_string())
                } else if let Some(rest) = p_norm.strip_prefix("projects/") {
                    if let Some((dir_slug, fname)) = rest.split_once('/') {
                        let s = std::path::Path::new(fname).file_stem().and_then(|x| x.to_str()).unwrap_or("modelo");
                        (Some(dir_slug.to_string()), s.to_string())
                    } else {
                        let s = std::path::Path::new(rest).file_stem().and_then(|x| x.to_str()).unwrap_or("modelo");
                        (None, s.to_string())
                    }
                } else {
                    (None, String::new())
                };
                if !stem.is_empty() {
                    let body = json!({ "name": stem, "project": proj_opt }).to_string();
                    return match http_call(addr, "POST", "/api/projects/save", "application/json", Some(body.as_bytes())) {
                        Ok(b) => tool_ok(format!("Saved [LIVE] {}", String::from_utf8_lossy(&b))),
                        Err(e) => tool_err(format!("LIVE save error: {}", e)),
                    };
                }
                if let Ok(state_bytes) = http_call(addr, "GET", "/api/state", "text/plain", None) {
                    if let Ok(v) = serde_json::from_slice::<Value>(&state_bytes) {
                        if let Some(st) = v.get("state") {
                            let pretty = serde_json::to_string_pretty(st).unwrap_or_default();
                            return match write_file_auto(path, pretty.as_bytes()) {
                                Ok(_) => tool_ok(format!("Saved live scene -> {} ({} bytes)", path, pretty.len())),
                                Err(e) => tool_err(e.to_string()),
                            };
                        }
                    }
                }
            }
            match engine.save_project_file(path) {
                Ok(n) => tool_ok(format!(
                    "Saved MeshForge project -> {} ({} bytes, objects={}, clips={}, rigs={}, units={})",
                    path, n, engine.state.objects.len(), engine.state.clips.len(), engine.state.rigs.len(), engine.state.units
                )),
                Err(e) => tool_err(e),
            }
        }
        "scene_load" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("scene.mf");
            if let Some(addr) = live_addr {
                let p_norm = path.replace('\\', "/");
                if let Some(rest) = p_norm.strip_prefix("projects/") {
                    let (folder, file) = match rest.rsplit_once('/') {
                        Some((sub, f)) => (format!("projects/{}", sub), f.to_string()),
                        None => ("projects".to_string(), rest.to_string()),
                    };
                    let body = json!({ "folder": folder, "file": file }).to_string();
                    return match http_call(addr, "POST", "/api/projects/open", "application/json", Some(body.as_bytes())) {
                        Ok(b) => tool_ok(format!("Loaded [LIVE] {}", String::from_utf8_lossy(&b))),
                        Err(e) => tool_err(format!("LIVE load error: {}", e)),
                    };
                }
            }
            match engine.load_project_file(path) {
                Ok(()) => tool_ok(format!(
                    "Loaded MeshForge project <- {} (objects={}, clips={}, rigs={}, active_clip='{}', units={})",
                    path, engine.state.objects.len(), engine.state.clips.len(), engine.state.rigs.len(),
                    engine.state.timeline.active_clip, engine.state.units
                )),
                Err(e) => tool_err(e),
            }
        }
        _ => tool_err(format!("Unknown tool '{}'", name)),
    }
}

#[cfg(feature = "web-ui")]
fn fetch_studio_feedback_best_effort(addr: &str) -> Option<Value> {
    let bytes = http_call(addr, "GET", "/api/ai/feedback", "text/plain", None).ok()?;
    serde_json::from_slice::<Value>(&bytes).ok()
}

#[cfg(feature = "web-ui")]
fn format_pending_notes(fb: &Value) -> String {
    let Some(arr) = fb.get("pending_notes").and_then(|v| v.as_array()) else { return String::new() };
    if arr.is_empty() { return String::new(); }
    let mut lines = vec!["[HUMAN CORRECTION NOTES IN STUDIO - address & resolve via studio_feedback]".to_string()];
    for n in arr.iter().take(6) {
        let id = n.get("id").and_then(|x| x.as_u64()).unwrap_or(0);
        let obj = n.get("target_obj").and_then(|x| x.as_str()).unwrap_or("");
        let txt = n.get("text").and_then(|x| x.as_str()).unwrap_or("");
        if obj.is_empty() {
            lines.push(format!("- (#{}) {}", id, txt));
        } else {
            lines.push(format!("- (#{}) [obj: {}] {}", id, obj, txt));
        }
    }
    lines.join("\n")
}

#[cfg(feature = "web-ui")]
fn is_mutating_mcp_tool(name: &str) -> bool {
    matches!(
        name,
        "scene_exec" | "scene_preset" | "scene_texture" | "scene_load" | "ui_exec" | "scene_ui_grid"
    )
}

#[cfg(feature = "web-ui")]
fn post_ai_activity_best_effort(addr: &str, status: &str, tool: &str, summary: &str, detail: &str, duration_ms: u64, version: u64) {
    let addr_str = addr.trim_start_matches("http://").trim_end_matches('/');
    let Ok(mut addrs) = addr_str.to_socket_addrs() else { return };
    let Some(sock) = addrs.next() else { return };
    let Ok(mut stream) = TcpStream::connect_timeout(&sock, Duration::from_millis(60)) else { return };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(120)));
    let _ = stream.set_read_timeout(Some(Duration::from_millis(120)));
    let body = json!({
        "status": status, "tool": tool, "summary": summary,
        "detail": detail, "duration_ms": duration_ms, "version": version
    }).to_string();
    let req = format!(
        "POST /api/ai/activity HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        addr_str, body.len(), body
    );
    let _ = stream.write_all(req.as_bytes());
    let _ = stream.flush();
}

#[cfg(feature = "web-ui")]
fn probe_live_studio_addr() -> Option<String> {
    // Headless-first: never stall 35ms per RPC line probing 127.0.0.1:3131 unless explicitly opted in.
    if std::env::var("MESHFORGE_NO_AUTOLIVE").is_ok() {
        return None;
    }
    let candidate = match std::env::var("MESHFORGE_LIVE") {
        Ok(v) if !v.trim().is_empty() => v,
        _ => {
            if std::env::var("MESHFORGE_AUTOLIVE").ok().as_deref() == Some("1") {
                "127.0.0.1:3131".into()
            } else {
                return None;
            }
        }
    };
    let clean = candidate.trim_start_matches("http://").trim_end_matches('/').to_string();
    let sock = clean.to_socket_addrs().ok()?.next()?;
    if TcpStream::connect_timeout(&sock, Duration::from_millis(35)).is_ok() {
        Some(clean)
    } else {
        None
    }
}

#[cfg(not(feature = "web-ui"))]
fn probe_live_studio_addr() -> Option<String> {
    None
}

#[cfg(feature = "web-ui")]
fn summarize_tool_args(name: &str, args: &Value) -> String {
    if let Some(dsl) = args.get("dsl").and_then(|v| v.as_str()) {
        let first = dsl.lines().map(|l| l.trim()).find(|l| !l.is_empty() && !l.starts_with('#')).unwrap_or(dsl);
        let n_lines = dsl.lines().filter(|l| !l.trim().is_empty()).count();
        let snip: String = first.chars().take(68).collect();
        return if n_lines > 1 { format!("{} (+{} lines)", snip, n_lines - 1) } else { snip };
    }
    if let Some(n) = args.get("name").and_then(|v| v.as_str()) {
        return format!("{}: {}", name, n);
    }
    if let Some(p) = args.get("path").and_then(|v| v.as_str()) {
        return format!("{} -> {}", name, p);
    }
    name.to_string()
}

fn summarize_tool_brief(name: &str, args: &Value) -> String {
    if let Some(dsl) = args.get("dsl").and_then(|v| v.as_str()) {
        let first = dsl.lines().map(|l| l.trim()).find(|l| !l.is_empty() && !l.starts_with('#')).unwrap_or(dsl);
        let n_lines = dsl.lines().filter(|l| !l.trim().is_empty()).count();
        let snip: String = first.chars().take(52).collect();
        return if n_lines > 1 { format!("{} (+{}L)", snip, n_lines - 1) } else { snip };
    }
    if let Some(p) = args.get("file").or_else(|| args.get("path")).and_then(|v| v.as_str()) {
        return p.chars().take(52).collect();
    }
    if let Some(n) = args.get("name").or_else(|| args.get("kind")).and_then(|v| v.as_str()) {
        return n.to_string();
    }
    name.to_string()
}

#[allow(dead_code)]
pub(crate) fn handle_rpc_line(engine: &mut SceneEngine, live_addr: Option<&str>, trimmed: &str) -> Option<Value> {
    handle_rpc_line_with_profile(engine, live_addr, "all", trimmed)
}

const MCP_SERVER_INSTRUCTIONS: &str = "\
MeshForge MCP — Headless Rust 3D/Rig/Anim/VFX/UI/SFX engine (zero Blender/web ports).
- Specs on demand: call `scene_spec(topic=core|geo|vfx|anim|export)`, `ui_spec`, `sfx_spec` before guessing DSL.
- 3D/Rig/Anim/VFX: `scene_exec` (`import_mesh ... rig=1`, `import_poses`), numeric QA (`scene_check`, `scene_anim_audit`, `scene_vfx_audit`, `spatial_query`) before renders (`scene_render`, `scene_filmstrip`, `scene_qa_pack`).
- UI & SFX: `ui_exec(dual_preview=true)` + `ui_audit` + `ui_import_tree`; `sfx_exec` + `sfx_audit` + `sfx_sync`.
- Roblox raw export (never hand-patch): `roblox_model_export`, `roblox_anim_export`, `roblox_vfx_export`, `roblox_ui_import` (direct 1:1 Studio `.rbxmx` auto-sync), `roblox_ui_export` (`patch_mode`, `ui_bundle`, `shared_gui`), `roblox_skill_export`, `roblox_upload_asset`.";

pub(crate) fn handle_rpc_line_with_profile(
    engine: &mut SceneEngine,
    live_addr: Option<&str>,
    profile: &str,
    trimmed: &str,
) -> Option<Value> {
    let req: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(e) => {
            return Some(json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": format!("Parse error: {}", e) }
            }));
        }
    };
    let id = req.get("id");
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let empty_obj = json!({});
    let params = req.get("params").unwrap_or(&empty_obj);

    let outcome: Result<Option<Value>, (i32, String)> = match method {
        "initialize" => {
            let client_ver = params.get("protocolVersion").and_then(|v| v.as_str()).unwrap_or("2024-11-05");
            let ver = match client_ver {
                "2026-01-26" | "2025-06-18" | "2025-03-26" | "2024-11-05" | "2024-10-07" => client_ver,
                _ => "2024-11-05",
            };
            Ok(Some(json!({
                "protocolVersion": ver,
                "capabilities": { "tools": {}, "resources": {} },
                "serverInfo": {
                    "name": "meshforge",
                    "title": "MeshForge Studio",
                    "version": env!("CARGO_PKG_VERSION"),
                    "icons": app_studio::studio_icons_json()
                },
                "instructions": MCP_SERVER_INSTRUCTIONS
            })))
        }
        "notifications/initialized" => Ok(None),
        "ping" => Ok(Some(json!({}))),
        "resources/list" => Ok(Some(app_studio::studio_resources_list())),
        "resources/read" => {
            let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
            app_studio::read_studio_resource(uri).map(Some)
        }
        "tools/list" => Ok(Some(tools_list_for_profile(profile))),
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").unwrap_or(&empty_obj);
            let call_t0 = std::time::Instant::now();
            #[cfg(feature = "web-ui")]
            let (brief, t0) = (summarize_tool_args(name, args), call_t0);
            #[cfg(feature = "web-ui")]
            if let Some(addr) = live_addr {
                if is_mutating_mcp_tool(name) {
                    if let Some(fb) = fetch_studio_feedback_best_effort(addr) {
                        if fb.get("paused").and_then(|v| v.as_bool()).unwrap_or(false) {
                            let notes_txt = format_pending_notes(&fb);
                            let msg = if notes_txt.is_empty() {
                                "[PAUSED BY HUMAN IN STUDIO] The human paused AI edits to inspect/correct the scene. Wait or ask before editing.".into()
                            } else {
                                format!("[PAUSED BY HUMAN IN STUDIO] The human paused AI edits to correct the scene.\n{}", notes_txt)
                            };
                            post_ai_activity_best_effort(addr, "done", name, &format!("Pausado: {}", brief), &msg, 0, engine.state.version);
                            return Some(json!({ "jsonrpc": "2.0", "id": id?, "result": tool_err(msg) }));
                        }
                    }
                }
                post_ai_activity_best_effort(addr, "running", name, &brief, "", 0, engine.state.version);
            }
            #[cfg(feature = "web-ui")]
            let mut res = call_tool(engine, live_addr, name, args);
            #[cfg(not(feature = "web-ui"))]
            let res = call_tool(engine, live_addr, name, args);
            let call_ok = !res.get("isError").and_then(|v| v.as_bool()).unwrap_or(false);
            let brief_s = summarize_tool_brief(name, args);
            let elapsed_ms = call_t0.elapsed().as_millis() as u64;
            app_studio_live::record_activity(
                name,
                brief_s.clone(),
                call_ok,
                elapsed_ms,
                engine.state.version,
            );
            if call_ok {
                app_studio_live::capture_tool_media_output(name, args);
            }
            if name != "meshforge_studio_action" && name != "meshforge_studio" {
                let first_path = |keys: &[&str]| -> Option<&str> {
                    keys.iter().find_map(|k| {
                        args.get(*k)
                            .and_then(|v| v.as_str())
                            .map(|s| s.trim())
                            .filter(|s| !s.is_empty() && (s.contains('/') || s.contains('\\') || s.contains('.')))
                    })
                };
                let inp = first_path(&[
                    "file", "dsl_file", "in_path", "in_dir", "source", "src", "mesh", "model",
                    "ref_path", "input", "fbx_path", "glb_path",
                ]);
                let outp = first_path(&[
                    "path", "out_path", "dual_path", "out_dir", "out", "output", "output_path",
                    "dest", "sheet_path", "export_path",
                ]);
                let dom = app_studio_live::classify_tool_domain(name);
                app_studio_live::update_live_3d_stats(
                    engine.state.version,
                    engine.state.objects.iter().filter(|o| o.visible && !o.is_ref).count(),
                    engine.state.rigs.len(),
                    engine.state.emitters.len() + engine.state.vfx_stacks.len(),
                );
                app_studio_bus::observe_local_tool_event(name, dom, inp, outp, &brief_s, call_ok);
                app_studio_bus::emit_bus_event(
                    "mcp",
                    name,
                    dom,
                    inp,
                    outp,
                    &brief_s,
                    call_ok,
                    elapsed_ms,
                );
            }
            #[cfg(feature = "web-ui")]
            if let Some(addr) = live_addr {
                let is_err = res.get("isError").and_then(|v| v.as_bool()).unwrap_or(false);
                // Auto-post generated PNG/GIF files into the human's AI Live Panel for instant review!
                if !is_err && matches!(name, "scene_render" | "scene_gif" | "scene_spritesheet" | "scene_vfx_sheet" | "scene_vfx_flipbook" | "scene_ui_grid") {
                    if let Some(p) = args.get("path").and_then(|v| v.as_str()) {
                        let low = p.to_ascii_lowercase();
                        if low.ends_with(".png") || low.ends_with(".gif") {
                            if let Ok(bytes) = fs::read(p) {
                                let fname = std::path::Path::new(p).file_name().and_then(|x| x.to_str()).unwrap_or("preview.png");
                                let mime = if low.ends_with(".gif") { "image/gif" } else { "image/png" };
                                let msg = if low.ends_with(".gif") { "GIF generado por la IA" } else { "Imagen generada por la IA" };
                                let ep = format!(
                                    "/api/ai/media?title={}&message={}&filename={}&mime={}",
                                    url_encode(fname),
                                    url_encode(msg),
                                    url_encode(fname),
                                    url_encode(mime)
                                );
                                let _ = http_call(addr, "POST", &ep, mime, Some(&bytes));
                            }
                        }
                    }
                }
                let detail = res["content"][0]["text"].as_str().unwrap_or("").to_string();
                post_ai_activity_best_effort(
                    addr,
                    if is_err { "error" } else { "done" },
                    name,
                    &brief,
                    &detail,
                    t0.elapsed().as_millis() as u64,
                    engine.state.version,
                );
                if name != "studio_feedback" {
                    if let Some(fb) = fetch_studio_feedback_best_effort(addr) {
                        let notes_txt = format_pending_notes(&fb);
                        if !notes_txt.is_empty() {
                            if let Some(txt) = res["content"][0]["text"].as_str() {
                                res["content"][0]["text"] = Value::String(format!("{}\n\n{}", txt, notes_txt));
                            }
                        }
                    }
                }
            }
            Ok(Some(res))
        }
        _ => Err((-32601, format!("Method not found: {}", method))),
    };

    let req_id = id?;
    match outcome {
        Ok(Some(res)) => Some(json!({ "jsonrpc": "2.0", "id": req_id, "result": res })),
        Ok(None) => None,
        Err((code, msg)) => Some(json!({ "jsonrpc": "2.0", "id": req_id, "error": { "code": code, "message": msg } })),
    }
}

fn write_rpc_line(stdout: &Arc<Mutex<io::Stdout>>, resp: &Value) {
    if let Ok(mut out) = stdout.lock() {
        let _ = writeln!(out, "{}", resp);
        let _ = out.flush();
    }
}

enum RpcLane {
    /// Instant protocol / resource / schema calls that never touch `SceneEngine`.
    FastDirect,
    /// Network/UI/SFX calls that do not touch `SceneEngine` (e.g. `roblox_upload_asset`, `ui_exec`, `sfx_exec`).
    AsyncDetached,
    /// MeshForge Studio UI open / state / read-only polling — never stalls behind long 3D renders or uploads.
    StudioFast { is_open: bool, force_files: bool, read_only_action: bool },
    /// Stateful 3D/Rig/VFX calls serialized FIFO on the dedicated `SceneEngine` worker thread.
    EngineQueue,
}

fn classify_rpc_lane(trimmed: &str) -> RpcLane {
    let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
        return RpcLane::FastDirect;
    };
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    match method {
        "initialize" | "notifications/initialized" | "ping" | "resources/list" | "resources/read" | "tools/list" => {
            RpcLane::FastDirect
        }
        "tools/call" => {
            let params = req.get("params");
            let name = params.and_then(|p| p.get("name")).and_then(|v| v.as_str()).unwrap_or("");
            let args = params.and_then(|p| p.get("arguments"));
            match name {
                "scene_spec" | "ui_spec" | "sfx_spec" => RpcLane::FastDirect,
                // Independent slow network/disk tools that never read/mutate SceneEngine or UI session pools
                "roblox_upload_asset" | "pbr_from_albedo" | "prep_icons" => RpcLane::AsyncDetached,
                "meshforge_studio" => {
                    let has_input = args
                        .and_then(|a| a.get("file").or_else(|| a.get("dsl")))
                        .and_then(|v| v.as_str())
                        .map(|s| !s.trim().is_empty())
                        .unwrap_or(false);
                    if has_input {
                        RpcLane::EngineQueue
                    } else {
                        RpcLane::StudioFast { is_open: true, force_files: true, read_only_action: false }
                    }
                }
                "meshforge_studio_action" => {
                    let action = args.and_then(|a| a.get("action")).and_then(|v| v.as_str()).unwrap_or("state");
                    let force_files = args.and_then(|a| a.get("force_files")).and_then(|v| v.as_bool()).unwrap_or(false);
                    match action {
                        "state" => RpcLane::StudioFast { is_open: false, force_files, read_only_action: false },
                        "media_item" | "ui_preview" | "sfx_preview" | "ui_snapshot" | "sfx_snapshot" => {
                            RpcLane::StudioFast { is_open: false, force_files, read_only_action: true }
                        }
                        "project_preview" | "preview_mesh" => {
                            let src = args.and_then(|a| a.get("source")).and_then(|v| v.as_str()).unwrap_or("");
                            if src == "live:3d" {
                                RpcLane::EngineQueue
                            } else {
                                RpcLane::StudioFast { is_open: false, force_files, read_only_action: true }
                            }
                        }
                        _ => RpcLane::EngineQueue,
                    }
                }
                _ => RpcLane::EngineQueue,
            }
        }
        _ => RpcLane::FastDirect,
    }
}

pub fn run_mcp_stdio(live_addr: Option<String>, profile: Option<String>) {
    let engine = Arc::new(Mutex::new(SceneEngine::empty()));
    let stdout = Arc::new(Mutex::new(io::stdout()));
    let eff_profile = Arc::new(profile.unwrap_or_else(|| "all".into()));
    let live_addr = Arc::new(live_addr);
    let inflight = Arc::new((Mutex::new(0usize), Condvar::new()));

    let inc_inflight = |inf: &Arc<(Mutex<usize>, Condvar)>| {
        if let Ok(mut n) = inf.0.lock() {
            *n += 1;
        }
    };
    let dec_inflight = |inf: &Arc<(Mutex<usize>, Condvar)>| {
        if let Ok(mut n) = inf.0.lock() {
            *n = n.saturating_sub(1);
            if *n == 0 {
                inf.1.notify_all();
            }
        }
    };

    // Dedicated FIFO worker thread for stateful SceneEngine & UI/SFX calls so sequential tool chains
    // preserve strict ordering while NEVER blocking stdin, resources/read, meshforge_studio, or roblox_upload_asset.
    let (tx, rx) = mpsc::channel::<String>();
    let engine_worker = {
        let eng_w = Arc::clone(&engine);
        let out_w = Arc::clone(&stdout);
        let prof_w = Arc::clone(&eff_profile);
        let live_w = Arc::clone(&live_addr);
        thread::spawn(move || {
            while let Ok(line) = rx.recv() {
                let auto_live = if live_w.is_none() { probe_live_studio_addr() } else { None };
                let eff_live = live_w.as_deref().or(auto_live.as_deref());
                let resp = if let Ok(mut guard) = eng_w.lock() {
                    handle_rpc_line_with_profile(&mut guard, eff_live, &prof_w, &line)
                } else {
                    None
                };
                if let Some(r) = resp {
                    write_rpc_line(&out_w, &r);
                }
            }
        })
    };

    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let Ok(raw) = line else { break };
        let trimmed = raw.trim();
        if trimmed.is_empty() { continue; }
        let line_owned = trimmed.to_string();
        match classify_rpc_lane(trimmed) {
            RpcLane::FastDirect => {
                let mut dummy = SceneEngine::empty();
                if let Some(resp) = handle_rpc_line_with_profile(&mut dummy, None, &eff_profile, &line_owned) {
                    write_rpc_line(&stdout, &resp);
                }
            }
            RpcLane::AsyncDetached => {
                inc_inflight(&inflight);
                let out_c = Arc::clone(&stdout);
                let prof_c = Arc::clone(&eff_profile);
                let live_c = Arc::clone(&live_addr);
                let inf_c = Arc::clone(&inflight);
                thread::spawn(move || {
                    let auto_live = if live_c.is_none() { probe_live_studio_addr() } else { None };
                    let eff_live = live_c.as_deref().or(auto_live.as_deref());
                    let mut scratch = SceneEngine::empty();
                    if let Some(resp) = handle_rpc_line_with_profile(&mut scratch, eff_live, &prof_c, &line_owned) {
                        write_rpc_line(&out_c, &resp);
                    }
                    dec_inflight(&inf_c);
                });
            }
            RpcLane::StudioFast { is_open, force_files, read_only_action } => {
                inc_inflight(&inflight);
                let eng_c = Arc::clone(&engine);
                let out_c = Arc::clone(&stdout);
                let prof_c = Arc::clone(&eff_profile);
                let inf_c = Arc::clone(&inflight);
                thread::spawn(move || {
                    if read_only_action {
                        let mut scratch = SceneEngine::empty();
                        if let Some(resp) = handle_rpc_line_with_profile(&mut scratch, None, &prof_c, &line_owned) {
                            write_rpc_line(&out_c, &resp);
                        }
                        dec_inflight(&inf_c);
                        return;
                    }
                    let resp = match eng_c.try_lock() {
                        Ok(mut guard) => handle_rpc_line_with_profile(&mut guard, None, &prof_c, &line_owned),
                        Err(_) => {
                            let req_id = serde_json::from_str::<Value>(&line_owned)
                                .ok()
                                .and_then(|v| v.get("id").cloned());
                            req_id.map(|id| {
                                let res = if is_open {
                                    app_studio::build_busy_studio_open_response()
                                } else {
                                    let st = app_studio::build_busy_studio_state_json(force_files);
                                    json!({
                                        "content": [{ "type": "text", "text": "ok" }],
                                        "structuredContent": st
                                    })
                                };
                                json!({ "jsonrpc": "2.0", "id": id, "result": res })
                            })
                        }
                    };
                    if let Some(r) = resp {
                        write_rpc_line(&out_c, &r);
                    }
                    dec_inflight(&inf_c);
                });
            }
            RpcLane::EngineQueue => {
                let _ = tx.send(line_owned);
            }
        }
    }

    // Drain FIFO engine worker and any in-flight detached/studio RPCs cleanly before process exit on EOF
    drop(tx);
    let _ = engine_worker.join();
    if let Ok(mut n) = inflight.0.lock() {
        while *n > 0 {
            n = match inflight.1.wait(n) {
                Ok(g) => g,
                Err(_) => break,
            };
        }
    };
}
