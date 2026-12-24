// Inline Antigravity MCP App Preview Gallery & Interactive 3D Orbit Card (`ui://meshforge/preview.html`)
// Lets any AI agent render a visual gallery of `.mforge`, `.obj`, `.glb`, `.fbx`, `.vox`, `.uidsl`,
// or `.png/.gif` assets directly inline inside the chat conversation — with Full PBR zoom & WebGL2 3D Orbit.

use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

use crate::scene::SceneEngine;

use super::app_studio::{studio_icons_json, STUDIO_APP_MIME};
use super::app_studio_live::{record_activity_ex, resolve_workspace_path};
use super::app_studio_projects::{classify_file_ext, is_mesh_file_ext, norm_slash};

pub(super) const PREVIEW_APP_URI: &str = "ui://meshforge/preview.html";
const EMBEDDED_PREVIEW_HTML: &str = include_str!("../../plugins/meshforge/app/preview.html");

pub(super) fn preview_resource_entry() -> Value {
    json!({
        "uri": PREVIEW_APP_URI,
        "name": "MeshForge Preview",
        "description": "Inline visual gallery & interactive 3D WebGL2 orbit preview for .mforge, .obj, .glb, .fbx, .vox, .uidsl, and .png assets.",
        "mimeType": STUDIO_APP_MIME,
        "icons": studio_icons_json(),
        "_meta": {
            "ui": { "prefersBorder": false },
            "com.google.antigravity/ui": { "scrollable": false }
        }
    })
}

pub(super) fn read_preview_resource() -> Value {
    let html = std::env::var("MESHFORGE_PREVIEW_HTML")
        .ok()
        .and_then(|p| fs::read_to_string(p).ok())
        .unwrap_or_else(|| EMBEDDED_PREVIEW_HTML.to_string());
    json!({
        "contents": [{
            "uri": PREVIEW_APP_URI,
            "mimeType": STUDIO_APP_MIME,
            "text": html,
            "_meta": {
                "ui": { "prefersBorder": false },
                "com.google.antigravity/ui": { "scrollable": false }
            }
        }]
    })
}

pub(super) fn preview_tool_schema() -> Value {
    json!({
        "name": "meshforge_preview",
        "title": "MeshForge Preview",
        "description": "Inline 3D/media gallery.",
        "_meta": {
            "ui": { "resourceUri": PREVIEW_APP_URI }
        },
        "inputSchema": {
            "type": "object",
            "properties": {
                "title": { "type": "string" },
                "files": { "type": "array" },
                "items": { "type": "array" }
            }
        }
    })
}

fn build_preview_item(path_raw: &str, name_ov: Option<&str>, badge_ov: Option<&str>, sub_ov: Option<&str>) -> Value {
    let clean_path = norm_slash(path_raw);
    let p = resolve_workspace_path(&clean_path);
    let meta = fs::metadata(&p).ok();
    let exists = meta.as_ref().map(|m| m.is_file()).unwrap_or(false);
    let mtime_ms = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let sig = format!("{}:{}:{}", clean_path, mtime_ms, size);
    let ext = Path::new(&clean_path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("3d")
        .to_ascii_uppercase();
    let default_name = Path::new(&clean_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&clean_path)
        .to_string();
    let kind = classify_file_ext(&clean_path).unwrap_or("3d");
    let low = clean_path.to_ascii_lowercase();
    let can_3d = low.ends_with(".mforge") || is_mesh_file_ext(&low);
    let abs_path = if exists {
        norm_slash(&p.to_string_lossy())
    } else {
        clean_path
    };
    json!({
        "name": name_ov.filter(|s| !s.trim().is_empty()).unwrap_or(&default_name),
        "path": abs_path,
        "kind": kind,
        "ext": ext,
        "badge": badge_ov.unwrap_or(""),
        "subtitle": sub_ov.unwrap_or(""),
        "sig": sig,
        "exists": exists,
        "can_3d": can_3d
    })
}

pub(super) fn handle_meshforge_preview(engine: &SceneEngine, args: &Value) -> Value {
    let mut items: Vec<Value> = Vec::new();
    if let Some(arr) = args.get("items").and_then(|v| v.as_array()) {
        for entry in arr.iter().take(48) {
            if let Some(path) = entry.get("path").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                items.push(build_preview_item(
                    path,
                    entry.get("name").and_then(|v| v.as_str()),
                    entry.get("badge").and_then(|v| v.as_str()),
                    entry.get("subtitle").and_then(|v| v.as_str()),
                ));
            }
        }
    }
    if let Some(arr) = args.get("files").and_then(|v| v.as_array()) {
        for entry in arr.iter().take(48) {
            if let Some(path) = entry.as_str().filter(|s| !s.trim().is_empty()) {
                items.push(build_preview_item(path, None, None, None));
            }
        }
    }

    if items.is_empty() {
        let objs = engine.state.objects.iter().filter(|o| o.visible && !o.is_ref).count();
        let rigs = engine.state.rigs.len();
        items.push(json!({
            "name": "Active 3D Scene",
            "path": "live:3d",
            "kind": "3d",
            "ext": "LIVE",
            "badge": "Scene",
            "subtitle": format!("v{} · {} objs · {} rigs", engine.state.version, objs, rigs),
            "sig": format!("live:3d:{}", engine.state.version),
            "exists": true,
            "can_3d": true
        }));
    }

    let title = args
        .get("title")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            if items.len() == 1 {
                items[0]["name"].as_str().unwrap_or("Model Preview").to_string()
            } else {
                format!("MeshForge Preview ({} models)", items.len())
            }
        });

    let missing = items.iter().filter(|i| i["exists"] == false).count();
    record_activity_ex(
        "meshforge_preview",
        "3d",
        format!("{} ({} items)", title, items.len()),
        missing == 0,
        0,
        engine.state.version,
    );

    let names: Vec<&str> = items
        .iter()
        .filter_map(|i| i["name"].as_str())
        .take(8)
        .collect();
    let suffix = if items.len() > 8 {
        format!(", +{} more", items.len() - 8)
    } else {
        String::new()
    };
    let text = if missing > 0 {
        format!(
            "Inline visual preview ready: {} ({} items, {} missing): {}{}.",
            title,
            items.len(),
            missing,
            names.join(", "),
            suffix
        )
    } else {
        format!(
            "Inline visual preview ready: {} ({} items): {}{}.",
            title,
            items.len(),
            names.join(", "),
            suffix
        )
    };

    json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": {
            "title": title,
            "items": items
        }
    })
}
