// MCP AI-First UI Tools: ui_spec, ui_exec, ui_audit, ui_diff & upgraded scene_ui_grid

use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::sync::{Mutex, OnceLock};

use crate::ui_maker::{
    audit_ui_safe_areas, audit_ui_spec, autofix_ui_spec, build_ui_from_dsl, diff_ui_vs_ref,
    encode_base64, exec_ui_dsl, export_ui_html, export_ui_pack_zip, export_ui_svg,
    get_ui_template, render_ui_animated_gif, render_ui_grid_png, UiGridSpec, UiTheme,
    UI_COMPACT_SPEC,
};

pub(crate) fn session_ui_pool() -> &'static Mutex<HashMap<String, UiGridSpec>> {
    static SPECS: OnceLock<Mutex<HashMap<String, UiGridSpec>>> = OnceLock::new();
    SPECS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn session_ui_dsl_pool() -> &'static Mutex<HashMap<String, String>> {
    static DSLS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    DSLS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn get_session_ui_dsl(args: &Value) -> Option<String> {
    if let Some(d) = args.get("dsl").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
        return Some(d.to_string());
    }
    let uid = ui_id_from_args(args);
    session_ui_dsl_pool()
        .lock()
        .ok()
        .and_then(|g| g.get(&uid).cloned())
        .filter(|s| !s.trim().is_empty())
}

fn record_session_ui_dsl(uid: &str, dsl: &str, reset: bool) {
    if let Ok(mut g) = session_ui_dsl_pool().lock() {
        if reset || !g.contains_key(uid) {
            g.insert(uid.to_string(), dsl.to_string());
        } else if let Some(prev) = g.get_mut(uid) {
            if !prev.ends_with('\n') {
                prev.push('\n');
            }
            prev.push_str(dsl);
        }
    }
}

fn insert_session_ui(uid: String, spec: UiGridSpec) {
    const MAX_UI_SESSIONS: usize = 24;
    if let Ok(mut g) = session_ui_pool().lock() {
        if !g.contains_key(&uid) && g.len() >= MAX_UI_SESSIONS {
            if let Some(evict_k) = g.keys().find(|k| k.as_str() != "default").cloned().or_else(|| g.keys().next().cloned()) {
                g.remove(&evict_k);
            }
        }
        g.insert(uid, spec);
    }
}

fn ui_id_from_args(args: &Value) -> String {
    args.get("ui_id")
        .or_else(|| args.get("session"))
        .or_else(|| args.get("scene_id"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("default")
        .to_string()
}

fn tool_ok(text: String) -> Value {
    json!({ "content": [{ "type": "text", "text": text }] })
}

fn tool_err(text: String) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": true })
}

pub(crate) fn resolve_ui_spec(args: &Value, default_tpl: &str) -> Result<UiGridSpec, String> {
    let mut spec = if let Some(raw) = args.get("spec_json").and_then(|v| v.as_str()) {
        serde_json::from_str::<UiGridSpec>(raw).map_err(|e| format!("Invalid spec_json: {}", e))?
    } else if let Some(dsl) = args.get("dsl").and_then(|v| v.as_str()) {
        build_ui_from_dsl(dsl).0
    } else if let Some(fpath) = args
        .get("dsl_path")
        .or_else(|| args.get("file"))
        .or_else(|| args.get("path"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        let p = std::path::Path::new(fpath);
        let src = fs::read_to_string(p).map_err(|e| format!("Failed reading '{}': {}", fpath, e))?;
        let mut s = build_ui_from_dsl("").0;
        crate::ui_maker::exec_ui_dsl_with_base(&mut s, &src, p.parent());
        s
    } else if let Some(tpl) = args.get("template").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
        get_ui_template(tpl).ok_or_else(|| format!("Unknown UI template '{}'", tpl))?
    } else if let Ok(g) = session_ui_pool().lock() {
        let uid = ui_id_from_args(args);
        g.get(&uid).cloned().unwrap_or_else(|| get_ui_template(default_tpl).unwrap())
    } else {
        get_ui_template(default_tpl).unwrap()
    };

    if let Some(tn) = args.get("theme").and_then(|v| v.as_str()) {
        if let Some(th) = UiTheme::by_name(tn) { spec.theme = th; }
    }
    if let Some(fmt) = args.get("format").and_then(|v| v.as_str()) {
        if !spec.apply_format(fmt) {
            return Err(format!("Unknown UI format '{}'", fmt));
        }
    }
    if let Some(c) = args.get("cols").and_then(|v| v.as_u64()) { spec.cols = (c as u32).clamp(1, 12); }
    if let Some(sz) = args.get("cell").and_then(|v| v.as_u64()) {
        let s = (sz as u32).clamp(96, 512);
        spec.cell_w = s;
        spec.cell_h = s;
    }
    Ok(spec)
}

fn resolve_spec(args: &Value) -> Result<UiGridSpec, String> {
    resolve_ui_spec(args, "armory_18")
}

fn write_ui_output(spec: &UiGridSpec, path: &str, inline_image: bool) -> Value {
    let low = path.to_lowercase();
    let (bytes, kind_lbl, is_png) = if low.ends_with(".zip") {
        (export_ui_pack_zip(spec), "ZIP pack", false)
    } else if low.ends_with(".gif") {
        (render_ui_animated_gif(spec, 16, 12), "GIF", false)
    } else if low.ends_with(".svg") {
        (export_ui_svg(spec).into_bytes(), "SVG", false)
    } else if low.ends_with(".html") || low.ends_with(".htm") {
        (export_ui_html(spec).into_bytes(), "HTML", false)
    } else {
        (render_ui_grid_png(spec), "PNG", true)
    };
    if let Some(par) = std::path::Path::new(path).parent().filter(|p| !p.as_os_str().is_empty()) {
        let _ = fs::create_dir_all(par);
    }
    match fs::write(path, &bytes) {
        Ok(_) => {
            let msg = format!(
                "Exported UI ({}) -> {} ({} bytes, {} cards, {} layers)",
                kind_lbl, path, bytes.len(), spec.cards.len(), spec.layers.len()
            );
            if inline_image && is_png {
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

pub fn ui_tool_schemas() -> Vec<Value> {
    vec![
        json!({
            "name": "ui_spec",
            "description": "UI DSL spec.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "ui_exec",
            "description": "Run UI DSL/preview.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dsl": { "type": "string" },
                    "vars": { "type": "object" },
                    "reset": { "type": "boolean" },
                    "format": { "type": "string" },
                    "patch_mode": {},
                    "component": { "type": "string" },
                    "path": { "type": "string" },
                    "preview_bg": { "type": "string" },
                    "preview_blur": { "type": "integer" },
                    "dual_preview": { "type": "boolean" },
                    "dual_path": { "type": "string" },
                    "safe_area": { "type": "string" },
                    "inline_image": { "type": "boolean" }
                },
                "required": ["dsl"]
            }
        }),
        json!({
            "name": "ui_audit",
            "description": "Audit UI.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "template": { "type": "string" },
                    "dsl": { "type": "string" },
                    "spec_json": { "type": "string" },
                    "format": { "type": "string" },
                    "component": { "type": "string" },
                    "safe_area": { "type": "string" },
                    "dual_viewport": { "type": "boolean" },
                    "autofix": { "type": "boolean" }
                }
            }
        }),
        json!({
            "name": "ui_state",
            "description": "UI layer rects.",
            "inputSchema": {
                "type": "object",
                "properties": { "id": { "type": "string" } }
            }
        }),
        json!({
            "name": "ui_import",
            "description": "Import UI.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "source": { "type": "string" },
                    "format": { "type": "string" },
                    "target_gui": { "type": "string" },
                    "include_dsl": { "type": "boolean" }
                }
            }
        }),
        json!({
            "name": "ui_import_tree",
            "description": "Tree -> .uidsl.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "source": { "type": "string" },
                    "tree": {},
                    "target_gui": { "type": "string" },
                    "out_dir": { "type": "string" },
                    "out_dsl": { "type": "string" },
                    "out_tokens": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "ui_diff",
            "description": "UI vs ref PNG.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ref_path": { "type": "string" },
                    "template": { "type": "string" },
                    "dsl": { "type": "string" },
                    "spec_json": { "type": "string" }
                },
                "required": ["ref_path"]
            }
        }),
        json!({
            "name": "prep_icons",
            "description": "Slice icons.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "sheet_path": { "type": "string" },
                    "cols": { "type": "integer" },
                    "rows": { "type": "integer" },
                    "names": { "type": "array" },
                    "out_dir": { "type": "string" },
                    "target_size": { "type": "integer" },
                    "chroma_tol": { "type": "number" },
                    "padding": { "type": "number" },
                    "upload": { "type": "boolean" },
                    "out_assets": { "type": "string" },
                    "polaris_root": { "type": "string" },
                    "concurrency": { "type": "integer" }
                },
                "required": ["sheet_path"]
            }
        }),
    ]
}

pub fn try_call_ui_tool(
    name: &str,
    args: &Value,
    live_addr: Option<&str>,
    http_post: fn(&str, &str, &str, Option<&[u8]>) -> Result<Vec<u8>, String>,
) -> Option<Value> {
    match name {
        "ui_spec" => Some(tool_ok(UI_COMPACT_SPEC.to_string())),
        "ui_exec" => {
            let raw_dsl = match args.get("dsl").and_then(|v| v.as_str()) {
                Some(s) => s,
                None => return Some(tool_err("Missing required 'dsl'".into())),
            };
            let var_pairs: Vec<(String, String)> = args
                .get("vars")
                .and_then(|v| v.as_object())
                .map(|m| {
                    m.iter()
                        .map(|(k, v)| (k.clone(), v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string())))
                        .collect()
                })
                .unwrap_or_default();
            let full_dsl = if var_pairs.is_empty() {
                raw_dsl.to_string()
            } else {
                format!("{}{}", crate::scene::include::format_uidsl_vars(&var_pairs), raw_dsl)
            };
            let dsl = full_dsl.as_str();
            let uid = ui_id_from_args(args);
            let patch_mode_str = args.get("patch_mode").and_then(|v| v.as_str()).unwrap_or("").trim().to_ascii_lowercase();
            let patch_active = args.get("patch_mode").and_then(|v| v.as_bool()).unwrap_or(false)
                || matches!(patch_mode_str.as_str(), "component" | "merge" | "restyle" | "panel");
            let comp_filter = args.get("component").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty());
            let reset = if patch_active { false } else { args.get("reset").and_then(|v| v.as_bool()).unwrap_or(false) };
            let mut spec = if reset {
                build_ui_from_dsl("").0
            } else {
                session_ui_pool().lock().ok().and_then(|g| g.get(&uid).cloned()).unwrap_or_else(|| build_ui_from_dsl("").0)
            };
            let rep = exec_ui_dsl(&mut spec, dsl);
            if let Some(fmt) = args.get("format").and_then(|v| v.as_str()) {
                spec.apply_format(fmt);
            }
            if let Some(pbg) = args.get("preview_bg").and_then(|v| v.as_str()) {
                spec.set_preview_bg(Some(pbg));
            }
            if let Some(pblur) = args.get("preview_blur").and_then(|v| v.as_u64()) {
                spec.set_preview_blur(pblur as u32);
            }
            let uid_for_live = uid.clone();
            record_session_ui_dsl(&uid, dsl, reset);
            insert_session_ui(uid, spec.clone());
            // Push to live Studio server for instant SSE canvas & Roblox auto-sync
            if let Some(addr) = live_addr {
                let ep = if reset { "/api/ui/dsl?reset=1" } else { "/api/ui/dsl" };
                let _ = http_post(addr, ep, "text/plain; charset=utf-8", Some(dsl.as_bytes()));
            }
            let eval_spec = if let Some(cname) = comp_filter {
                match crate::ui_maker::extract_component_spec(&spec, cname) {
                    Ok((sub, _)) => sub,
                    Err(e) => return Some(tool_err(e)),
                }
            } else {
                spec.clone()
            };
            let audit = audit_ui_spec(&eval_spec);
            let issues = audit.get("issue_count").and_then(|v| v.as_u64()).unwrap_or(0);
            crate::mcp::app_studio_live::record_live_ui(
                &uid_for_live,
                rep.canvas.0,
                rep.canvas.1,
                rep.layers,
                rep.cards,
                issues,
                Some(dsl),
                None,
                None,
            );
            let hints_str = audit
                .get("fix_hints")
                .and_then(|v| v.as_array())
                .filter(|a| !a.is_empty())
                .map(|a| {
                    let hs: Vec<&str> = a.iter().filter_map(|x| x.as_str()).take(5).collect();
                    format!(", fix_hints={:?}", hs)
                })
                .unwrap_or_default();
            let inline = args.get("inline_image").and_then(|v| v.as_bool()).unwrap_or(false);
            let dual_preview = args.get("dual_preview").and_then(|v| v.as_bool()).unwrap_or(false);
            let dual_path_arg = args.get("dual_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty());
            let exec_safe_area = args.get("safe_area").and_then(|v| v.as_str()).filter(|s| !s.is_empty());
            if dual_preview || dual_path_arg.is_some() {
                let (dpng, drep) = crate::ui_maker::render_dual_roblox_preview_png_with_safe_area(&spec, exec_safe_area);
                let d_out = dual_path_arg.map(|s| s.to_string()).or_else(|| {
                    args.get("path").and_then(|v| v.as_str()).map(|p| {
                        let pb = std::path::Path::new(p);
                        let stem = pb.file_stem().and_then(|s| s.to_str()).unwrap_or("ui");
                        pb.with_file_name(format!("{}_dual_preview.png", stem)).to_string_lossy().to_string()
                    })
                });
                if let Some(ref dp) = d_out {
                    if let Some(par) = std::path::Path::new(dp).parent() {
                        if !par.as_os_str().is_empty() { let _ = std::fs::create_dir_all(par); }
                    }
                    let _ = std::fs::write(dp, &dpng);
                }
                if let Some(path) = args.get("path").and_then(|v| v.as_str()) {
                    let _ = write_ui_output(&spec, path, false);
                }
                let pass = drep.get("pass").and_then(|v| v.as_bool()).unwrap_or(false);
                let d_cnt = drep.pointer("/desktop/issue_count").and_then(|v| v.as_u64()).unwrap_or(0);
                let m_cnt = drep.pointer("/mobile/issue_count").and_then(|v| v.as_u64()).unwrap_or(0);
                let summary = format!(
                    "UI_EXEC dual_preview (1920x1080 + 844x390 + Roblox TopBar) pass={} desktop_issues={} mobile_issues={}{}",
                    pass, d_cnt, m_cnt,
                    d_out.as_deref().map(|p| format!(" saved={}", p)).unwrap_or_default()
                );
                if inline {
                    return Some(json!({
                        "content": [
                            { "type": "text", "text": summary },
                            { "type": "image", "data": encode_base64(&dpng), "mimeType": "image/png" }
                        ]
                    }));
                }
                return Some(tool_ok(format!("{}\n{}", summary, serde_json::to_string(&drep).unwrap_or_default())));
            }
            if let Some(path) = args.get("path").and_then(|v| v.as_str()) {
                let mut res = write_ui_output(&spec, path, inline);
                if let Some(arr) = res.get_mut("content").and_then(|v| v.as_array_mut()) {
                    arr.push(json!({ "type": "text", "text": format!("audit_issues={}, warnings={:?}{}", issues, rep.warnings, hints_str) }));
                }
                return Some(res);
            }
            let summary = format!(
                "UI_EXEC ok ({} cmds -> {}x{}, {} layers, {} cards, audit_issues={}{}{})",
                rep.commands, rep.canvas.0, rep.canvas.1, rep.layers, rep.cards, issues,
                if rep.warnings.is_empty() { String::new() } else { format!(", warnings={:?}", rep.warnings) },
                hints_str
            );
            if inline {
                let png = render_ui_grid_png(&spec);
                Some(json!({
                    "content": [
                        { "type": "text", "text": summary },
                        { "type": "image", "data": encode_base64(&png), "mimeType": "image/png" }
                    ]
                }))
            } else {
                Some(tool_ok(summary))
            }
        }
        "ui_audit" => match resolve_spec(args) {
            Ok(mut spec) => {
                if let Some(cname) = args.get("component").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty()) {
                    match crate::ui_maker::extract_component_spec(&spec, cname) {
                        Ok((sub, _)) => spec = sub,
                        Err(e) => return Some(tool_err(e)),
                    }
                }
                if let Some(d_ord) = args.get("display_order").and_then(|v| v.as_i64()) {
                    spec.set_display_order(d_ord as i32);
                }
                if let Some(peers) = args.get("peer_guis").and_then(|v| v.as_array()) {
                    for p in peers {
                        if let Some(pn) = p.get("name").and_then(|v| v.as_str()) {
                            let po = p.get("display_order").or_else(|| p.get("order")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                            spec.add_peer_gui(pn, po);
                        }
                    }
                }
                let safe_area = args.get("safe_area").and_then(|v| v.as_str()).filter(|s| !s.is_empty());
                let do_fix = args.get("autofix").and_then(|v| v.as_bool()).unwrap_or(false);
                let platform = safe_area.unwrap_or("all");
                let applied = if do_fix {
                    let fixes = autofix_ui_spec(&mut spec, platform);
                    insert_session_ui(ui_id_from_args(args), spec.clone());
                    Some(fixes)
                } else {
                    None
                };
                let mut rep = audit_ui_spec(&spec);
                if safe_area.is_some() || do_fix {
                    let sa_issues = audit_ui_safe_areas(&spec, platform);
                    rep["safe_area_platform"] = json!(platform);
                    rep["safe_area_issues"] = serde_json::to_value(&sa_issues).unwrap_or_else(|_| json!([]));
                }
                if let Some(fixes) = applied {
                    rep["applied_fixes"] = json!(fixes);
                }
                let want_dual = args.get("dual_viewport").and_then(|v| v.as_bool()).unwrap_or_else(|| {
                    safe_area.map(|s| s.contains("19.5") || s.eq_ignore_ascii_case("all") || s.contains("mobile")).unwrap_or(false)
                });
                if want_dual {
                    let (_png, drep) = crate::ui_maker::render_dual_roblox_preview_png_with_safe_area(&spec, safe_area);
                    rep["dual_viewport"] = drep;
                }
                Some(tool_ok(serde_json::to_string(&rep).unwrap_or_default()))
            }
            Err(e) => Some(tool_err(e)),
        },
        "ui_state" => {
            let mut spec = match resolve_spec(args) {
                Ok(s) => s,
                Err(e) => return Some(tool_err(e)),
            };
            crate::ui_maker::layout::resolve_retained_layouts(&mut spec);
            let id_filter = args.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty());
            let layers: Vec<Value> = spec
                .layers
                .iter()
                .filter(|l| id_filter.map(|f| l.id == f).unwrap_or(true))
                .map(|l| json!({
                    "id": l.id, "kind": l.kind, "visible": l.visible,
                    "rect": [l.x, l.y, l.w, l.h], "parent_id": l.parent_id,
                    "layout": l.layout_kind, "text": l.text
                }))
                .collect();
            Some(tool_ok(serde_json::to_string(&json!({
                "ui_id": ui_id_from_args(args),
                "canvas": crate::ui_maker::compute_ui_dimensions(&spec),
                "format": spec.format,
                "layer_count": spec.layers.len(),
                "layers": layers
            })).unwrap_or_default()))
        }
        "ui_import" => {
            let src = if let Some(s) = args.get("source").or_else(|| args.get("json")).or_else(|| args.get("rbxmx")).or_else(|| args.get("luau")).and_then(|v| v.as_str()) {
                s.to_string()
            } else if let Some(p) = args.get("path").and_then(|v| v.as_str()) {
                match fs::read_to_string(p) {
                    Ok(s) => s,
                    Err(e) => return Some(tool_err(format!("Failed reading '{}': {}", p, e))),
                }
            } else if let Some(tree_obj) = args.get("tree").filter(|v| v.is_object() || v.is_array()) {
                serde_json::to_string(tree_obj).unwrap_or_default()
            } else {
                return Some(tool_err("ui_import requires 'path', 'source', or 'tree'".into()));
            };
            let fmt = args.get("format").and_then(|v| v.as_str()).or_else(|| {
                args.get("path").and_then(|v| v.as_str()).and_then(|p| std::path::Path::new(p).extension().and_then(|e| e.to_str()))
            });
            let target_gui = args.get("target_gui").and_then(|v| v.as_str());
            let cw = args.get("width").and_then(|v| v.as_u64()).unwrap_or(1920) as u32;
            let ch = args.get("height").and_then(|v| v.as_u64()).unwrap_or(1080) as u32;
            match crate::ui_maker::import_roblox_ui(&src, fmt, target_gui, cw, ch) {
                Ok(imp) => {
                    let uid = ui_id_from_args(args);
                    insert_session_ui(uid.clone(), imp.spec.clone());
                    let audit = audit_ui_spec(&imp.spec);
                    let inc_dsl = args.get("include_dsl").and_then(|v| v.as_bool()).unwrap_or(true);
                    let mut resp = json!({
                        "ui_id": uid,
                        "screen_gui": imp.screen_gui_name,
                        "display_order": imp.display_order,
                        "peer_guis": imp.peer_guis,
                        "node_count": imp.node_count,
                        "paths": imp.paths,
                        "audit_issue_count": audit["issue_count"]
                    });
                    if inc_dsl {
                        resp["dsl"] = json!(imp.dsl);
                    }
                    Some(tool_ok(serde_json::to_string(&resp).unwrap_or_default()))
                }
                Err(e) => Some(tool_err(e)),
            }
        }
        "ui_import_tree" => {
            let src = if let Some(s) = args.get("source").or_else(|| args.get("json")).and_then(|v| v.as_str()) {
                s.to_string()
            } else if let Some(p) = args.get("path").and_then(|v| v.as_str()) {
                match fs::read_to_string(p) {
                    Ok(s) => s,
                    Err(e) => return Some(tool_err(format!("Failed reading '{}': {}", p, e))),
                }
            } else if let Some(tree_obj) = args.get("tree").filter(|v| v.is_object() || v.is_array()) {
                serde_json::to_string(tree_obj).unwrap_or_default()
            } else {
                return Some(tool_err("ui_import_tree requires 'tree' (polaris_tree JSON), 'source', or 'path'".into()));
            };
            let target_gui = args.get("target_gui").and_then(|v| v.as_str());
            let cw = args.get("width").and_then(|v| v.as_u64()).unwrap_or(1920) as u32;
            let ch = args.get("height").and_then(|v| v.as_u64()).unwrap_or(1080) as u32;
            match crate::ui_maker::import_polaris_ui_tree(&src, target_gui, cw, ch) {
                Ok(res) => {
                    let uid = ui_id_from_args(args);
                    insert_session_ui(uid.clone(), res.import.spec.clone());
                    let audit = audit_ui_spec(&res.import.spec);
                    let mut written_files: Vec<String> = Vec::new();
                    let safe_gui: String = res.import.screen_gui_name.chars()
                        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
                        .collect();
                    let gui_stem = if safe_gui.is_empty() { "ImportedUI".to_string() } else { safe_gui };
                    let out_dir = args.get("out_dir").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
                    let out_dsl = args.get("out_dsl").and_then(|v| v.as_str()).map(|s| s.to_string())
                        .or_else(|| out_dir.map(|d| std::path::Path::new(d).join(format!("{}.uidsl", gui_stem)).to_string_lossy().to_string()));
                    let out_tokens = args.get("out_tokens").and_then(|v| v.as_str()).map(|s| s.to_string())
                        .or_else(|| out_dir.map(|d| std::path::Path::new(d).join("tokens.uidsl").to_string_lossy().to_string()));
                    if let Some(ref tp) = out_tokens {
                        if let Err(e) = crate::mcp_roblox::write_file_auto(tp, &res.tokens_dsl) {
                            return Some(tool_err(format!("Failed writing '{}': {}", tp, e)));
                        }
                        written_files.push(tp.clone());
                    }
                    if let Some(ref dp) = out_dsl {
                        if let Err(e) = crate::mcp_roblox::write_file_auto(dp, &res.dsl_with_tokens) {
                            return Some(tool_err(format!("Failed writing '{}': {}", dp, e)));
                        }
                        written_files.push(dp.clone());
                    }
                    let inc_dsl = args.get("include_dsl").and_then(|v| v.as_bool()).unwrap_or(true);
                    let tokens_map: serde_json::Map<String, Value> = res.tokens.iter()
                        .map(|(k, v)| (format!("${}", k), Value::String(v.clone())))
                        .collect();
                    let mut resp = json!({
                        "ui_id": uid,
                        "screen_gui": res.import.screen_gui_name,
                        "display_order": res.import.display_order,
                        "peer_guis": res.import.peer_guis,
                        "node_count": res.import.node_count,
                        "paths": res.import.paths,
                        "tokens": tokens_map,
                        "patch_examples": res.patch_examples,
                        "written_files": written_files,
                        "audit_issue_count": audit["issue_count"]
                    });
                    if inc_dsl {
                        resp["dsl"] = json!(res.dsl_with_tokens);
                        resp["tokens_dsl"] = json!(res.tokens_dsl);
                    }
                    Some(tool_ok(serde_json::to_string(&resp).unwrap_or_default()))
                }
                Err(e) => Some(tool_err(e)),
            }
        }
        "ui_diff" => {
            let ref_path = match args.get("ref_path").and_then(|v| v.as_str()) {
                Some(p) => p,
                None => return Some(tool_err("Missing required 'ref_path'".into())),
            };
            match resolve_spec(args).and_then(|spec| diff_ui_vs_ref(&spec, ref_path)) {
                Ok(v) => Some(tool_ok(serde_json::to_string(&v).unwrap_or_default())),
                Err(e) => Some(tool_err(e)),
            }
        }
        "scene_ui_grid" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("ui_grid.png");
            let inline = args.get("inline_image").and_then(|v| v.as_bool()).unwrap_or(false);
            match resolve_spec(args) {
                Ok(spec) => {
                    let uid_s = ui_id_from_args(args);
                    insert_session_ui(uid_s.clone(), spec.clone());
                    let (cw, ch) = crate::ui_maker::compute_ui_dimensions(&spec);
                    let aud_i = audit_ui_spec(&spec).get("issue_count").and_then(|v| v.as_u64()).unwrap_or(0);
                    crate::mcp::app_studio_live::record_live_ui(&uid_s, cw, ch, spec.layers.len(), spec.cards.len(), aud_i, None, None, None);
                    if let Some(addr) = live_addr {
                        if let Ok(b) = serde_json::to_vec(&spec) {
                            let _ = http_post(addr, "/api/ui/render.png", "application/json", Some(&b));
                        }
                    }
                    Some(write_ui_output(&spec, path, inline))
                }
                Err(e) => Some(tool_err(e)),
            }
        }
        "prep_icons" => {
            let sheet_path = match args.get("sheet_path").and_then(|v| v.as_str()) {
                Some(p) => p.to_string(),
                None => return Some(tool_err("Missing required 'sheet_path'".into())),
            };
            let names: Vec<String> = args.get("names").and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            let opts = crate::ui_maker::PrepIconsOptions {
                sheet_path,
                cols: args.get("cols").and_then(|v| v.as_u64()).unwrap_or(2) as u32,
                rows: args.get("rows").and_then(|v| v.as_u64()).unwrap_or(2) as u32,
                names,
                out_dir: args.get("out_dir").and_then(|v| v.as_str()).unwrap_or("icons_512").into(),
                target_size: args.get("target_size").and_then(|v| v.as_u64()).unwrap_or(512) as u32,
                chroma_tol: args.get("chroma_tol").and_then(|v| v.as_f64()).unwrap_or(46.0) as f32,
                margin_ratio: args.get("padding").or_else(|| args.get("margin_ratio")).and_then(|v| v.as_f64()).unwrap_or(0.08) as f32,
                upload: args.get("upload").and_then(|v| v.as_bool()).unwrap_or(false),
                creator_id: args.get("creator_id").and_then(|v| v.as_str()).map(|s| s.to_string()),
                is_group: args.get("is_group").and_then(|v| v.as_bool()).unwrap_or(false),
                out_assets: args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()),
                polaris_root: args.get("polaris_root").and_then(|v| v.as_str()).map(|s| s.to_string()),
                concurrency: args.get("concurrency").and_then(|v| v.as_u64()).unwrap_or(4).clamp(1, 6) as usize,
            };
            match crate::ui_maker::run_prep_icons(&opts) {
                Ok(v) => Some(tool_ok(serde_json::to_string(&v).unwrap_or_default())),
                Err(e) => Some(tool_err(e)),
            }
        }
        _ => None,
    }
}
