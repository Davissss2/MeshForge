// MCP AI-First UI Tools: ui_spec, ui_exec, ui_audit, ui_diff & upgraded scene_ui_grid

use serde_json::{json, Value};
use std::fs;
use std::sync::{Mutex, OnceLock};

use crate::ui_maker::{
    audit_ui_spec, build_ui_from_dsl, diff_ui_vs_ref, encode_base64, exec_ui_dsl, export_ui_html,
    export_ui_pack_zip, export_ui_svg, get_ui_template, render_ui_animated_gif, render_ui_grid_png,
    UiGridSpec, UiTheme, UI_COMPACT_SPEC,
};

pub(crate) fn session_ui_spec() -> &'static Mutex<Option<UiGridSpec>> {
    static SPEC: OnceLock<Mutex<Option<UiGridSpec>>> = OnceLock::new();
    SPEC.get_or_init(|| Mutex::new(None))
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
    } else if let Some(tpl) = args.get("template").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
        get_ui_template(tpl).ok_or_else(|| format!("Unknown UI template '{}'", tpl))?
    } else if let Ok(g) = session_ui_spec().lock() {
        g.clone().unwrap_or_else(|| get_ui_template(default_tpl).unwrap())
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
            "description": "Return compact ~300-token MeshForge UI Micro-DSL reference (hstack/vstack/grid auto-layout, anchors, 18 widgets, glassmorphism, 2D icons, multi-format presets & incremental patch).",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "ui_exec",
            "description": "Execute compact UI Micro-DSL to create or incrementally patch a multi-format Game UI (with hstack/vstack/grid auto-layout, glassmorphism, smooth AA vector fonts, 2D/3D icons, live --live Studio SSE sync, optional export to .png/.svg/.html/.gif/.zip + automatic layout audit).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dsl": { "type": "string", "description": "UI Micro-DSL commands (call ui_spec once if unsure)" },
                    "reset": { "type": "boolean", "description": "Start from a blank canvas instead of patching the active UI (default false)" },
                    "format": { "type": "string", "description": "Optional target aspect preset: desktop_16_9 | hd_720 | mobile_portrait | mobile_landscape | tablet_4_3 | square_card | steam_capsule | roblox_thumb" },
                    "path": { "type": "string", "description": "Optional output file path (.png, .svg, .html, .gif, or .zip)" },
                    "inline_image": { "type": "boolean", "description": "Return rendered PNG inline for instant visual QA (default false)" }
                },
                "required": ["dsl"]
            }
        }),
        json!({
            "name": "ui_audit",
            "description": "Audit active/given Game UI for text overflow, off-canvas clipping, sibling overlap, low WCAG contrast, mobile touch targets & invalid 3D presets; returns exact ui_exec patch hints.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "template": { "type": "string", "description": "Optional UI template name" },
                    "dsl": { "type": "string", "description": "Optional UI Micro-DSL" },
                    "spec_json": { "type": "string", "description": "Optional UiGridSpec JSON" },
                    "format": { "type": "string", "description": "Optional format override before auditing" }
                }
            }
        }),
        json!({
            "name": "ui_diff",
            "description": "Render active/given UI and compare pixel similarity % + TL/TR/BL/BR quadrants against a reference PNG screenshot for 1:1 iterative UI refinement.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ref_path": { "type": "string", "description": "Path to reference UI PNG screenshot" },
                    "template": { "type": "string", "description": "Optional UI template name" },
                    "dsl": { "type": "string", "description": "Optional UI Micro-DSL" },
                    "spec_json": { "type": "string", "description": "Optional UiGridSpec JSON" }
                },
                "required": ["ref_path"]
            }
        }),
        json!({
            "name": "prep_icons",
            "description": "1-Click Nano Banana Icon Sheet Pipeline: slice 2x2/3x3 PNG/JPG/WebP sheet, clean exterior chroma + interior enclosed holes, 1-2px edge despill, normalize to 512x512 1:1 PNGs, optionally upload to Roblox Open Cloud (SHA-256 cached) & safely merge into --!strict AssetIds.luau.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "sheet_path": { "type": "string", "description": "Input PNG, JPG, or WebP icon sheet (2x2, 3x3, etc.)" },
                    "cols": { "type": "integer", "description": "Grid columns (default 2)" },
                    "rows": { "type": "integer", "description": "Grid rows (default 2)" },
                    "names": { "type": "array", "items": { "type": "string" }, "description": "Optional icon output names" },
                    "out_dir": { "type": "string", "description": "Output directory for 512x512 PNGs (default icons_512)" },
                    "target_size": { "type": "integer", "description": "Output square pixel size (default 512)" },
                    "chroma_tol": { "type": "number", "description": "Chroma color distance tolerance (default 46)" },
                    "upload": { "type": "boolean", "description": "Upload normalized icons to Roblox Open Cloud (default false)" },
                    "creator_id": { "type": "string", "description": "Optional Roblox Creator UserId or GroupId" },
                    "is_group": { "type": "boolean", "description": "True if creator_id is GroupId" },
                    "out_assets": { "type": "string", "description": "Optional path to write AssetIds.luau" },
                    "polaris_root": { "type": "string", "description": "Optional Polaris project root (writes src/Shared/AssetIds.luau)" }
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
            let dsl = match args.get("dsl").and_then(|v| v.as_str()) {
                Some(s) => s,
                None => return Some(tool_err("Missing required 'dsl'".into())),
            };
            let reset = args.get("reset").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut spec = if reset {
                build_ui_from_dsl("").0
            } else {
                session_ui_spec().lock().ok().and_then(|g| g.clone()).unwrap_or_else(|| build_ui_from_dsl("").0)
            };
            let rep = exec_ui_dsl(&mut spec, dsl);
            if let Some(fmt) = args.get("format").and_then(|v| v.as_str()) {
                spec.apply_format(fmt);
            }
            if let Ok(mut g) = session_ui_spec().lock() {
                *g = Some(spec.clone());
            }
            // Push to live Studio server for instant SSE canvas & Roblox auto-sync
            if let Some(addr) = live_addr {
                let ep = if reset { "/api/ui/dsl?reset=1" } else { "/api/ui/dsl" };
                let _ = http_post(addr, ep, "text/plain; charset=utf-8", Some(dsl.as_bytes()));
            }
            let audit = audit_ui_spec(&spec);
            let issues = audit.get("issue_count").and_then(|v| v.as_u64()).unwrap_or(0);
            let inline = args.get("inline_image").and_then(|v| v.as_bool()).unwrap_or(false);
            if let Some(path) = args.get("path").and_then(|v| v.as_str()) {
                let mut res = write_ui_output(&spec, path, inline);
                if let Some(arr) = res.get_mut("content").and_then(|v| v.as_array_mut()) {
                    arr.push(json!({ "type": "text", "text": format!("audit_issues={}, warnings={:?}", issues, rep.warnings) }));
                }
                return Some(res);
            }
            let summary = format!(
                "UI_EXEC ok ({} cmds -> {}x{}, {} layers, {} cards, audit_issues={}{})",
                rep.commands, rep.canvas.0, rep.canvas.1, rep.layers, rep.cards, issues,
                if rep.warnings.is_empty() { String::new() } else { format!(", warnings={:?}", rep.warnings) }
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
            Ok(spec) => Some(tool_ok(serde_json::to_string_pretty(&audit_ui_spec(&spec)).unwrap_or_default())),
            Err(e) => Some(tool_err(e)),
        },
        "ui_diff" => {
            let ref_path = match args.get("ref_path").and_then(|v| v.as_str()) {
                Some(p) => p,
                None => return Some(tool_err("Missing required 'ref_path'".into())),
            };
            match resolve_spec(args).and_then(|spec| diff_ui_vs_ref(&spec, ref_path)) {
                Ok(v) => Some(tool_ok(serde_json::to_string_pretty(&v).unwrap_or_default())),
                Err(e) => Some(tool_err(e)),
            }
        }
        "scene_ui_grid" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("ui_grid.png");
            let inline = args.get("inline_image").and_then(|v| v.as_bool()).unwrap_or(false);
            match resolve_spec(args) {
                Ok(spec) => {
                    if let Ok(mut g) = session_ui_spec().lock() { *g = Some(spec.clone()); }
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
                margin_ratio: 0.06,
                upload: args.get("upload").and_then(|v| v.as_bool()).unwrap_or(false),
                creator_id: args.get("creator_id").and_then(|v| v.as_str()).map(|s| s.to_string()),
                is_group: args.get("is_group").and_then(|v| v.as_bool()).unwrap_or(false),
                out_assets: args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()),
                polaris_root: args.get("polaris_root").and_then(|v| v.as_str()).map(|s| s.to_string()),
            };
            match crate::ui_maker::run_prep_icons(&opts) {
                Ok(v) => Some(tool_ok(serde_json::to_string_pretty(&v).unwrap_or_default())),
                Err(e) => Some(tool_err(e)),
            }
        }
        _ => None,
    }
}
