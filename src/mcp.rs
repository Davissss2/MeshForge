// Standard Model Context Protocol (MCP) stdio JSON-RPC 2.0 server
// Bidirectional --live proxy to running AIBlend Studio HTTP server OR 100% standalone headless!

use serde_json::{json, Value};
use std::fs;
use std::io::{self, BufRead, Write};
#[cfg(feature = "web-ui")]
use std::io::Read;
#[cfg(feature = "web-ui")]
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::OnceLock;
#[cfg(feature = "web-ui")]
use std::time::Duration;

use crate::export::{export_fbx, export_fbx_binary, export_glb, export_obj, export_stl, export_vox, FbxExportOptions};
use crate::game_export::{
    build_roblox_skill_luau_split, build_roblox_vfx_pack_luau, export_game_dir_ex, export_game_zip_ex,
    GameExportOptions, RobloxSkillExportOptions, RobloxVfxPackOptions,
};
use crate::mcp_roblox::{
    handle_roblox_anim_batch, handle_roblox_model_batch, handle_roblox_vfx_batch,
    import_poses_into_scene, load_cloud_cfg, write_file_auto,
};
use crate::pathtrace::pathtrace_png_full;
use crate::presets::list_presets;
use crate::render::{
    compute_render_qa_json, render_anim_gif_opts, render_anim_spritesheet_png, render_aov_png,
    render_filmstrip_png_ex, render_png_ex, render_png_motion_blur, render_qa_sheet_png,
    render_rgba_with_cam_ex, render_sheet_png, render_vfx_time_sheet_png, AovMode,
    FilmstripOptions, GifOptions,
};
use crate::roblox_cloud::upload_file_to_roblox;
use crate::scene::SceneEngine;
use crate::textures::{encode_png, generate_pbr_from_albedo_png, generate_texture_maps, TextureRecipe};
use crate::ui_maker::{
    analyze_roblox_transform, build_roblox_studio_plugin_luau,
    encode_base64, export_roblox_luau_with_cloud_upload_ex,
    export_roblox_luau_with_options, export_roblox_rbxmx_with_options,
    merge_and_write_asset_ids_luau, RobloxUiExportOptions,
};
use crate::vfx::{
    render_vfx_flipbook_maps_styled, render_vfx_flipbook_png_styled, vfx_template_stack,
    FlipbookMode, FlipbookStyle,
};

fn url_encode(s: &str) -> String {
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
fn http_call(live_addr: &str, method: &str, path: &str, content_type: &str, body: Option<&[u8]>) -> Result<Vec<u8>, String> {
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
fn http_call(live_addr: &str, _method: &str, _path: &str, _content_type: &str, _body: Option<&[u8]>) -> Result<Vec<u8>, String> {
    Err(format!("Live Studio HTTP ({}) unavailable in headless build (rebuild with --features web-ui)", live_addr))
}

fn tool_in_profile(name: &str, profile: &str) -> bool {
    match profile.to_ascii_lowercase().as_str() {
        "core" => !name.starts_with("roblox_") && !name.starts_with("ui_") && name != "scene_ui_grid" && name != "prep_icons",
        "roblox" => name.starts_with("roblox_")
            || matches!(
                name,
                "scene_spec" | "scene_exec" | "scene_lint" | "scene_state" | "scene_render" | "scene_filmstrip"
                    | "scene_audit" | "scene_vfx_audit" | "scene_anim_audit" | "spatial_query" | "scene_save"
                    | "scene_load" | "scene_export" | "scene_export_game" | "prep_vfx"
                    | "prep_icons" | "pbr_from_albedo"
            ),
        "ui" => name.starts_with("ui_")
            || matches!(name, "scene_ui_grid" | "prep_icons" | "roblox_ui_export" | "roblox_upload_asset"),
        "sfx" => name.starts_with("sfx_"),
        _ => true,
    }
}

fn tools_list_for_profile(profile: &str) -> Value {
    if profile.is_empty() || profile.eq_ignore_ascii_case("all") {
        return tools_list().clone();
    }
    let all = tools_list();
    let filtered: Vec<Value> = all["tools"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter(|t| t.get("name").and_then(|v| v.as_str()).map(|n| tool_in_profile(n, profile)).unwrap_or(false))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    json!({ "tools": filtered })
}

fn tools_list() -> &'static Value {
    static TOOLS: OnceLock<Value> = OnceLock::new();
    TOOLS.get_or_init(|| {
        let mut tools = vec![
            json!({
                "name": "scene_exec",
                "description": "Run Micro-DSL (3D, CSG, SDF, rigs, anims, VFX). Call scene_spec if unsure.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "dsl": { "type": "string" },
                        "vars": { "type": "object", "description": "Optional param/let overrides (same as CLI --var k=v)" },
                        "atomic": { "type": "boolean" },
                        "dry_run": { "type": "boolean" },
                        "summary": { "type": "string", "description": "compact|delta|full|none" },
                        "critique": { "type": "boolean" },
                        "out": { "type": "array", "items": { "type": "string" }, "description": "Fused 1-turn export/render paths (.png/.glb/.obj/.stl)" }
                    },
                    "required": ["dsl"]
                }
            }),
            json!({
                "name": "scene_lint",
                "description": "Isolated dry-run Micro-DSL validator returning JSON errors, warnings & tri counts without mutating state.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "dsl": { "type": "string" },
                        "vars": { "type": "object", "description": "Optional param/let overrides" }
                    },
                    "required": ["dsl"]
                }
            }),
            json!({
                "name": "scene_state",
                "description": "Scene summary + opt full DSL.",
                "inputSchema": { "type": "object", "properties": { "include_dsl": { "type": "boolean" } } }
            }),
            json!({
                "name": "scene_texture",
                "description": "Procedural PBR maps -> assign mat or save PNGs.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "material": { "type": "string" },
                        "recipe": { "type": "string" },
                        "res": { "type": "integer" },
                        "save_prefix": { "type": "string" }
                    },
                    "required": ["recipe"]
                }
            }),
            json!({
                "name": "scene_preset",
                "description": "Load 3D preset or 'list'.",
                "inputSchema": { "type": "object", "properties": { "name": { "type": "string" } }, "required": ["name"] }
            }),
            json!({
                "name": "scene_export",
                "description": "Export .glb/.fbx/.obj/.stl/.vox/.mforge + opt Blender bridge.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "out_blender_py": { "type": "string" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "spatial_query",
                "description": "Programmatic JSON query: ray|clearance|contacts|bones|stats|invariants|section|craft|lint (numeric truth without rendering).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "kind": { "type": "string", "description": "ray | clearance | contacts | bones | stats | invariants | section | craft | lint" },
                        "args": { "type": "array", "items": { "type": "string" } }
                    },
                    "required": ["kind"]
                }
            }),
            json!({
                "name": "scene_render",
                "description": "Headless PBR PNG (opt sheet/qa_sheet/aov/qa_json/pathtrace/alpha/motion_blur).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "width": { "type": "integer" },
                        "height": { "type": "integer" },
                        "sheet": { "type": "boolean" },
                        "qa_sheet": { "type": "boolean" },
                        "aov": { "type": "string" },
                        "qa_json": { "type": "boolean" },
                        "pathtrace": { "type": "boolean" },
                        "samples": { "type": "integer" },
                        "alpha": { "type": "boolean" },
                        "inline_image": { "type": "boolean" },
                        "motion_blur": { "type": "boolean" },
                        "quality": { "type": "string" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_vfx_flipbook",
                "description": "Export VFX stack/template or 2D fluid (fire|smoke|explosion|plasma) NxN flipbook PNG (+ opt maps).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string" },
                        "path": { "type": "string" },
                        "cols": { "type": "integer" },
                        "rows": { "type": "integer" },
                        "cell": { "type": "integer" },
                        "mode": { "type": "string" },
                        "style": { "type": "string" },
                        "maps": { "type": "boolean" },
                        "fluid": { "type": "boolean", "description": "2D Stable Fluids sim (name=fire|smoke|explosion|plasma)" },
                        "grid_res": { "type": "integer", "description": "Fluid grid 32..96 (default 64)" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_vfx_sheet",
                "description": "Render cols x rows VFX timeline sheet.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "cols": { "type": "integer" },
                        "rows": { "type": "integer" },
                        "cell": { "type": "integer" },
                        "inline_image": { "type": "boolean" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_export_game",
                "description": "Export game pack (.zip/dir) for godot|unreal|unity|roblox.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "engine": { "type": "string", "description": "godot|unreal|unity|roblox" },
                        "path": { "type": "string" },
                        "name": { "type": "string" },
                        "pbr_res": { "type": "integer" },
                        "bake_ao": { "type": "boolean" }
                    },
                    "required": ["engine", "path"]
                }
            }),
            json!({
                "name": "scene_ui_grid",
                "description": "Render Game UI (.png/.svg/.html/.gif/.zip).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "template": { "type": "string" },
                        "dsl": { "type": "string" },
                        "theme": { "type": "string" },
                        "format": { "type": "string" },
                        "spec_json": { "type": "string" },
                        "path": { "type": "string" },
                        "cols": { "type": "integer" },
                        "cell": { "type": "integer" },
                        "inline_image": { "type": "boolean" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "roblox_ui_export",
                "description": "Export Roblox ScreenGui (.luau/.rbxmx/Polaris) + opt upload.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "template": { "type": "string" },
                        "dsl": { "type": "string" },
                        "spec_json": { "type": "string" },
                        "layout_mode": { "type": "string" },
                        "mode": { "type": "string" },
                        "face": { "type": "string" },
                        "compact": { "type": "boolean" },
                        "theme": { "type": "string" },
                        "patch_mode": { "type": "boolean" },
                        "patch_target": { "type": "string" },
                        "polaris_module": { "type": "boolean" },
                        "polaris_root": { "type": "string" },
                        "out_luau": { "type": "string" },
                        "out_assets": { "type": "string" },
                        "out_rbxmx": { "type": "string" },
                        "out_plugin": { "type": "string" },
                        "upload_assets": { "type": "boolean" },
                        "api_key": { "type": "string" },
                        "env_path": { "type": "string" },
                        "creator_id": { "type": "string" },
                        "is_group": { "type": "boolean" }
                    }
                }
            }),
            json!({
                "name": "roblox_upload_asset",
                "description": "Upload .png/.jpg/.glb/.fbx to Roblox Open Cloud + opt AssetIds.luau.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "display_name": { "type": "string" },
                        "asset_key": { "type": "string" },
                        "out_assets": { "type": "string" },
                        "polaris_root": { "type": "string" },
                        "api_key": { "type": "string" },
                        "env_path": { "type": "string" },
                        "creator_id": { "type": "string" },
                        "is_group": { "type": "boolean" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_spritesheet",
                "description": "Animated spritesheet or 360 turntable PNG.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "cols": { "type": "integer" },
                        "rows": { "type": "integer" },
                        "cell": { "type": "integer" },
                        "alpha": { "type": "boolean" },
                        "turntable": { "type": "boolean" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_gif",
                "description": "Export animated GIF89a loop or turntable.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "width": { "type": "integer" },
                        "height": { "type": "integer" },
                        "frames": { "type": "integer" },
                        "fps": { "type": "integer" },
                        "turntable": { "type": "boolean" },
                        "motion_blur": { "type": "boolean" },
                        "camera": { "type": "string" },
                        "bg": { "type": "string" },
                        "grid": { "type": "boolean" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "roblox_anim_export",
                "description": "Export R6/R15/Skinned anim(s) or poses_json -> .luau/.rbxmx/Polaris.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "clip": { "type": "string" },
                        "target": { "type": "string" },
                        "dest": { "type": "string" },
                        "dest_folder": { "type": "string" },
                        "rig_type": { "type": "string" },
                        "ease": { "type": "string" },
                        "poses_json": { "type": "string" },
                        "clips_batch": { "type": "array" },
                        "out_bundle_luau": { "type": "string" },
                        "mirror_server_storage": { "type": "boolean" },
                        "mirror_folder": { "type": "string" },
                        "polaris_module": { "type": "boolean" },
                        "polaris_root": { "type": "string" },
                        "fps": { "type": "number" },
                        "looping": { "type": "boolean" },
                        "auto_play": { "type": "boolean" },
                        "out_luau": { "type": "string" },
                        "out_rbxmx": { "type": "string" }
                    }
                }
            }),
            json!({
                "name": "roblox_vfx_export",
                "description": "Export Roblox VFX (.luau/VfxPack/flipbooks). from_timeline=true -> Skill.Play.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "template": { "type": "string" },
                        "templates": { "type": "array", "items": { "type": "string" } },
                        "out_dir": { "type": "string" },
                        "out_assets": { "type": "string" },
                        "target": { "type": "string" },
                        "texture": { "type": "string" },
                        "textures": { "type": "object" },
                        "accent_meshes": { "type": "object" },
                        "polaris_module": { "type": "boolean" },
                        "polaris_root": { "type": "string" },
                        "upload_assets": { "type": "boolean" },
                        "from_timeline": { "type": "boolean" },
                        "name": { "type": "string" },
                        "style": { "type": "string" },
                        "flipbook_mode": { "type": "string" },
                        "out_flipbook": { "type": "string" },
                        "scale": { "type": "number" },
                        "out_luau": { "type": "string" },
                        "api_key": { "type": "string" },
                        "env_path": { "type": "string" },
                        "creator_id": { "type": "string" },
                        "is_group": { "type": "boolean" }
                    }
                }
            }),
            json!({
                "name": "roblox_skill_export",
                "description": "1:1 Timeline -> Polaris --!strict Skill.Play (anim+VFX+events).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string" },
                        "polaris_module": { "type": "boolean" },
                        "polaris_root": { "type": "string" },
                        "out_luau": { "type": "string" },
                        "fps": { "type": "number" },
                        "split_data": { "type": "boolean" },
                        "origin_mode": { "type": "string" },
                        "textures": { "type": "object" },
                        "meshes": { "type": "object" },
                        "export_vfx_meshes": { "type": "boolean" },
                        "upload_meshes": { "type": "boolean" },
                        "api_key": { "type": "string" },
                        "env_path": { "type": "string" },
                        "creator_id": { "type": "string" },
                        "is_group": { "type": "boolean" }
                    }
                }
            }),
            json!({
                "name": "roblox_model_export",
                "description": "Export Roblox 3D model (FBX/GLB + SurfaceAppearance PBR + Luau/Polaris).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string" },
                        "target": { "type": "string" },
                        "attach": { "type": "string" },
                        "scale": { "type": "number" },
                        "mesh_id": { "type": "string" },
                        "color_map": { "type": "string" },
                        "normal_map": { "type": "string" },
                        "roughness_map": { "type": "string" },
                        "metalness_map": { "type": "string" },
                        "alpha_mode": { "type": "string" },
                        "pbr_prefix": { "type": "string" },
                        "upload_mesh": { "type": "boolean" },
                        "merge_meshes": { "type": "boolean" },
                        "roblox_axes": { "type": "boolean" },
                        "models_batch": { "type": "array" },
                        "out_dir": { "type": "string" },
                        "upload_textures": { "type": "boolean" },
                        "polaris_module": { "type": "boolean" },
                        "polaris_root": { "type": "string" },
                        "out_assets": { "type": "string" },
                        "legacy_editable_mesh": { "type": "boolean" },
                        "out_luau": { "type": "string" },
                        "out_glb": { "type": "string" },
                        "out_fbx": { "type": "string" },
                        "out_blender_py": { "type": "string" },
                        "api_key": { "type": "string" },
                        "env_path": { "type": "string" },
                        "creator_id": { "type": "string" },
                        "is_group": { "type": "boolean" }
                    }
                }
            }),
            json!({
                "name": "pbr_from_albedo",
                "description": "Derive Normal/Roughness/AO PNGs from albedo PNG.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "albedo_path": { "type": "string" },
                        "out_prefix": { "type": "string" },
                        "bump": { "type": "number" },
                        "rough_min": { "type": "number" },
                        "rough_max": { "type": "number" },
                        "bake_mesh_ao": { "type": "boolean" }
                    },
                    "required": ["albedo_path", "out_prefix"]
                }
            }),
            json!({
                "name": "scene_filmstrip",
                "description": "Timestamped anim/VFX filmstrip PNG (opt dual_view/ref_image).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "cols": { "type": "integer" },
                        "rows": { "type": "integer" },
                        "cell": { "type": "integer" },
                        "motion_blur": { "type": "boolean" },
                        "include_markers": { "type": "boolean" },
                        "camera": { "type": "string" },
                        "dual_view": { "type": "boolean" },
                        "bg": { "type": "string" },
                        "grid": { "type": "boolean" },
                        "ref_image": { "type": "string" },
                        "inline_image": { "type": "boolean" },
                        "poses_json": { "type": "string" },
                        "clip": { "type": "string" },
                        "rig_type": { "type": "string" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_vfx_audit",
                "description": "Audit VFX timeline/flipbooks (opt auto_fix).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "samples": { "type": "integer" },
                        "auto_fix": { "type": "boolean" },
                        "flipbook_paths": { "type": "array", "items": { "type": "string" } },
                        "workspace_root": { "type": "string" }
                    }
                }
            }),
            json!({
                "name": "scene_save",
                "description": "Save scene to .mf JSON project.",
                "inputSchema": {
                    "type": "object",
                    "properties": { "path": { "type": "string" }, "project": { "type": "string" } },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_load",
                "description": "Load .mf project file.",
                "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] }
            }),
            json!({
                "name": "prep_vfx",
                "description": "Clean VFX sprite alpha + opt Roblox upload.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "out_path": { "type": "string" },
                        "grid": { "type": "string" },
                        "mode": { "type": "string" },
                        "feather": { "type": "integer" },
                        "upload": { "type": "boolean" },
                        "name": { "type": "string" },
                        "polaris_root": { "type": "string" },
                        "out_assets": { "type": "string" },
                        "api_key": { "type": "string" },
                        "env_path": { "type": "string" },
                        "creator_id": { "type": "string" },
                        "is_group": { "type": "boolean" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "scene_anim_audit",
                "description": "Audit clip/poses_json (foot-slide/ground/spikes/loops, opt fix).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "samples": { "type": "integer" },
                        "fix": { "type": "boolean" },
                        "poses_json": { "type": "string" },
                        "clip": { "type": "string" },
                        "rig_type": { "type": "string" }
                    }
                }
            }),
            json!({
                "name": "scene_rig_info",
                "description": "Rig bones, world pos, IK, springs & bindings.",
                "inputSchema": { "type": "object", "properties": { "rig": { "type": "string" } } }
            }),
            json!({
                "name": "scene_bake_maps",
                "description": "Bake BVH AO, Curvature, Thickness & High->Low Normal PNGs.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "object": { "type": "string" },
                        "high_object": { "type": "string" },
                        "out_prefix": { "type": "string" },
                        "maps": { "type": "string" },
                        "thickness": { "type": "boolean" },
                        "samples": { "type": "integer" },
                        "res": { "type": "integer" },
                        "cage": { "type": "number" }
                    },
                    "required": ["object", "out_prefix"]
                }
            }),
            json!({
                "name": "scene_audit",
                "description": "Spatial 3D audit + opt engine budget check (roblox|mobile|unity|ue5).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "autofix": { "type": "boolean" },
                        "summary": { "type": "boolean" },
                        "verbose": { "type": "boolean" },
                        "budget": { "type": "string" }
                    }
                }
            }),
            json!({
                "name": "scene_anchors",
                "description": "World AABB anchors for objects.",
                "inputSchema": { "type": "object", "properties": { "object": { "type": "string" } } }
            }),
            json!({
                "name": "scene_diff",
                "description": "Perceptual QA diff vs ref PNG (SSIM, Delta-E, IoU, hints).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "ref_path": { "type": "string" },
                        "render_path": { "type": "string" },
                        "heatmap_path": { "type": "string" }
                    },
                    "required": ["ref_path"]
                }
            }),
            json!({
                "name": "scene_spec",
                "description": "Tiered Micro-DSL spec (core|geo|vfx|anim|ui|export|all).",
                "inputSchema": { "type": "object", "properties": { "topic": { "type": "string" } } }
            }),
        ];
        #[cfg(feature = "web-ui")]
        {
            tools.push(json!({
                "name": "studio_share",
                "description": "Push PNG/GIF or live capture to Studio AI panel.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "capture": { "type": "string" },
                        "title": { "type": "string" },
                        "message": { "type": "string" }
                    }
                }
            }));
            tools.push(json!({
                "name": "studio_feedback",
                "description": "Read/resolve Studio notes or switch/create project.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "action": { "type": "string" },
                        "note_id": { "type": "integer" },
                        "project": { "type": "string" },
                        "description": { "type": "string" }
                    }
                }
            }));
        }
        tools.extend(crate::mcp_ui::ui_tool_schemas());
        tools.extend(crate::mcp_sfx::sfx_tool_schemas());
        json!({ "tools": tools })
    })
}

fn tool_ok(text: String) -> Value {
    json!({ "content": [{ "type": "text", "text": text }] })
}

fn tool_err(text: String) -> Value {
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

pub(crate) fn http_post_helper(addr: &str, endpoint: &str, content_type: &str, body: Option<&[u8]>) -> Result<Vec<u8>, String> {
    http_call(addr, "POST", endpoint, content_type, body)
}

fn call_tool(engine: &mut SceneEngine, live_addr: Option<&str>, name: &str, args: &Value) -> Value {
    if let Some(ui_res) = crate::mcp_ui::try_call_ui_tool(name, args, live_addr, http_post_helper) {
        return ui_res;
    }
    if let Some(sfx_res) = crate::mcp_sfx::try_call_sfx_tool(engine, name, args) {
        return sfx_res;
    }
    match name {
        "scene_spec" => {
            let topic = args.get("topic").and_then(|v| v.as_str()).unwrap_or("core");
            tool_ok(crate::scene::compact_spec_topic(topic).to_string())
        }
        "scene_lint" => {
            let raw_dsl = args.get("dsl").and_then(|v| v.as_str()).unwrap_or("");
            let full_dsl = prepend_mforge_vars(raw_dsl, args.get("vars"));
            let rep = engine.lint_dsl_json(&full_dsl);
            tool_ok(serde_json::to_string_pretty(&rep).unwrap_or_default())
        }
        "scene_exec" => {
            let raw_dsl = args.get("dsl").and_then(|v| v.as_str()).unwrap_or("");
            let full_dsl = prepend_mforge_vars(raw_dsl, args.get("vars"));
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
                    if rep.summary.is_empty() {
                        tool_ok(format!("OK {}({} ops, v={}){}", tag, rep.executed, rep.version, extra))
                    } else {
                        tool_ok(format!("OK {}({} ops)\n{}{}", tag, rep.executed, rep.summary, extra))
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
                Ok(v) => tool_ok(serde_json::to_string_pretty(&v).unwrap_or_default()),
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
            } else if inc {
                let dsl = engine.to_dsl();
                tool_ok(format!("{}\n---DSL---\n{}", engine.summarize_with_dsl_len(Some(dsl.len())), dsl))
            } else {
                tool_ok(engine.summarize())
            }
        }
        "scene_preset" => {
            let pname = args.get("name").and_then(|v| v.as_str()).unwrap_or("list");
            if pname == "list" {
                tool_ok(list_presets().into_iter().map(|(n, d)| format!("- {}: {}", n, d)).collect::<Vec<_>>().join("\n"))
            } else {
                let cmd = format!("preset {}", pname);
                call_tool(engine, live_addr, "scene_exec", &json!({ "dsl": cmd }))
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
        "scene_export" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("scene.glb");
            let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("glb").to_lowercase();
            let data = if let Some(addr) = live_addr {
                let ep = match ext.as_str() {
                    "obj" => "/api/export/obj",
                    "stl" => "/api/export/stl",
                    "vox" => "/api/export/vox",
                    "mforge" | "aiblend" | "dsl" => "/api/export/mforge",
                    _ => "/api/export/glb",
                };
                match http_call(addr, "GET", ep, "text/plain", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE export error: {}", e)),
                }
            } else {
                match ext.as_str() {
                    "obj" => export_obj(engine).into_bytes(),
                    "fbx" => export_fbx(engine),
                    "stl" => export_stl(engine),
                    "vox" => export_vox(engine, 0.05),
                    "mforge" | "aiblend" | "dsl" => engine.to_dsl().into_bytes(),
                    _ => export_glb(engine),
                }
            };
            match write_file_auto(path, &data) {
                Ok(_) => {
                    let mut extra = String::new();
                    if let Some(bpy) = args.get("out_blender_py").and_then(|v| v.as_str()) {
                        let stem = std::path::Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("MeshForgeModel");
                        let _ = write_file_auto(bpy, crate::game_export::build_blender_bridge_py(path, stem));
                        extra = format!(" + Blender bridge {}", bpy);
                    }
                    tool_ok(format!("Exported {} ({} bytes){}", path, data.len(), extra))
                }
                Err(e) => tool_err(format!("Export error: {}", e)),
            }
        }
        "scene_render" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("render.png");
            let quality = args.get("quality").and_then(|v| v.as_str()).unwrap_or("draft");
            let def_w = match quality { "ultra" => 1920, "high" => 1280, _ => 512 };
            let def_spp = match quality { "ultra" => 96, "high" => 56, _ => 32 };
            let min_tex = match quality { "ultra" => 2048, "high" => 1024, _ => 256 };
            let sh_res = match quality { "ultra" => 2048, "high" => 1536, _ => 768 };
            let w = (args.get("width").and_then(|v| v.as_u64()).unwrap_or(def_w) as u32).clamp(64, 3840);
            let h = (args.get("height").and_then(|v| v.as_u64()).unwrap_or((w as u64 * 3 / 4).max(64)) as u32).clamp(64, 2160);
            let sheet = args.get("sheet").and_then(|v| v.as_bool()).unwrap_or(false);
            let qa_sheet = args.get("qa_sheet").and_then(|v| v.as_bool()).unwrap_or(false);
            let qa_json = args.get("qa_json").and_then(|v| v.as_bool()).unwrap_or(false);
            let aov_mode = match args.get("aov").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                Some(s) => match AovMode::parse(s) {
                    Some(m) => Some(m),
                    None => return tool_err(format!("Unknown aov mode '{}' (use wire|normal|depth|uv|albedo|rough|clay|winding|overdraw)", s)),
                },
                None => None,
            };
            let alpha = args.get("alpha").and_then(|v| v.as_bool()).unwrap_or(false);
            let inline_img = args.get("inline_image").and_then(|v| v.as_bool()).unwrap_or(false);
            let mblur = args.get("motion_blur").and_then(|v| v.as_bool()).unwrap_or(false);
            let pt = args.get("pathtrace").and_then(|v| v.as_bool()).unwrap_or(quality == "ultra" || alpha);
            let spp = (args.get("samples").and_then(|v| v.as_u64()).unwrap_or(def_spp) as u32).clamp(8, 512);
            let png = if let Some(addr) = live_addr {
                let q_enc = url_encode(quality);
                let ep = if sheet {
                    format!("/api/render-sheet.png?res={}", w)
                } else if pt {
                    format!("/api/pathtrace.png?res={}&h={}&samples={}&quality={}&alpha={}", w, h, spp, q_enc, if alpha { 1 } else { 0 })
                } else {
                    format!("/api/render.png?res={}&h={}&quality={}", w, h, q_enc)
                };
                match http_call(addr, "GET", &ep, "text/plain", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE render error: {}", e)),
                }
            } else if qa_sheet {
                render_qa_sheet_png(engine, w, h)
            } else if let Some(mode) = aov_mode {
                render_aov_png(engine, w, h, mode)
            } else if sheet {
                render_sheet_png(engine, w)
            } else if pt {
                pathtrace_png_full(engine, w, h, spp, min_tex, alpha)
            } else if mblur {
                render_png_motion_blur(engine, w, h, min_tex, sh_res)
            } else {
                render_png_ex(engine, w, h, min_tex, sh_res)
            };
            match write_file_auto(path, &png) {
                Ok(_) => {
                    let mut msg = format!(
                        "Rendered {} ({} bytes{}{})",
                        path,
                        png.len(),
                        if qa_sheet { ", 6-panel QA sheet" } else if sheet { ", 4-view sheet" } else { "" },
                        if alpha { ", alpha" } else { "" }
                    );
                    if qa_json && live_addr.is_none() {
                        let mut snap = engine.snapshot_for_read();
                        let (eye, tgt, fov, roll) = snap.resolved_camera_full_at(snap.state.timeline.time);
                        snap.state.camera.roll = roll;
                        let rgba = render_rgba_with_cam_ex(&snap, w, h, eye, tgt, fov, true, min_tex, sh_res);
                        msg.push_str(&format!("\nQA: {}", compute_render_qa_json(&rgba, w, h)));
                    }
                    if inline_img {
                        json!({
                            "content": [
                                { "type": "text", "text": msg },
                                { "type": "image", "data": encode_base64(&png), "mimeType": "image/png" }
                            ]
                        })
                    } else {
                        tool_ok(msg)
                    }
                }
                Err(e) => tool_err(format!("Render error: {}", e)),
            }
        }
        "scene_vfx_flipbook" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("fireball");
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("vfx_flipbook.png");
            let cols = (args.get("cols").and_then(|v| v.as_u64()).unwrap_or(4) as u32).clamp(1, 16);
            let rows = (args.get("rows").and_then(|v| v.as_u64()).unwrap_or(4) as u32).clamp(1, 16);
            let cell = (args.get("cell").and_then(|v| v.as_u64()).unwrap_or(128) as u32).clamp(16, 512);
            let use_fluid = args.get("fluid").and_then(|v| v.as_bool()).unwrap_or(false);
            if use_fluid {
                let preset = args.get("name").and_then(|v| v.as_str()).unwrap_or("fire");
                let grid_res = (args.get("grid_res").or_else(|| args.get("res")).and_then(|v| v.as_u64()).unwrap_or(64) as usize).clamp(32, 96);
                let (alb, nrm, mot) = crate::vfx::fluid::render_fluid_flipbook_maps(preset, grid_res, cols, rows, cell);
                let stem = path.strip_suffix(".png").unwrap_or(path);
                let p_alb = format!("{}_albedo.png", stem);
                let p_nrm = format!("{}_normal.png", stem);
                let p_mot = format!("{}_motion.png", stem);
                if let Err(e) = write_file_auto(&p_alb, &alb).and_then(|_| write_file_auto(&p_nrm, &nrm)).and_then(|_| write_file_auto(&p_mot, &mot)) {
                    return tool_err(format!("Fluid flipbook write error: {}", e));
                }
                return tool_ok(format!(
                    "Exported 2D Stable Fluids '{}' ({}x{} @ {}px, grid={}): {}, {}, {}",
                    preset, cols, rows, cell, grid_res, p_alb, p_nrm, p_mot
                ));
            }
            let mode = FlipbookMode::parse(args.get("mode").and_then(|v| v.as_str()).unwrap_or("neutral_rgba"));
            let style = FlipbookStyle::parse(args.get("style").and_then(|v| v.as_str()).unwrap_or("default"));
            let maps = args.get("maps").and_then(|v| v.as_bool()).unwrap_or(false);
            if maps && live_addr.is_none() {
                let stack = engine.state.vfx_stacks.get(name).cloned().unwrap_or_else(|| vfx_template_stack(name, name));
                let (alb, nrm, mot) = render_vfx_flipbook_maps_styled(&stack, cols, rows, cell, stack.duration, mode, style);
                let stem = path.strip_suffix(".png").unwrap_or(path);
                let p_nrm = format!("{}_normal.png", stem);
                let p_mot = format!("{}_motion.png", stem);
                if let Err(e) = write_file_auto(path, &alb).and_then(|_| write_file_auto(&p_nrm, &nrm)).and_then(|_| write_file_auto(&p_mot, &mot)) {
                    return tool_err(format!("Flipbook maps write error: {}", e));
                }
                return tool_ok(format!(
                    "Exported seamless VFX flipbook suite ({}x{} @ {}px, {:?}, {:?}): {}, {}, {}",
                    cols, rows, cell, mode, style, path, p_nrm, p_mot
                ));
            }
            let png = if let Some(addr) = live_addr {
                let ep = format!("/api/vfx/flipbook.png?name={}&cols={}&rows={}&cell={}", url_encode(name), cols, rows, cell);
                match http_call(addr, "GET", &ep, "text/plain", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE flipbook error: {}", e)),
                }
            } else {
                let stack = engine.state.vfx_stacks.get(name).cloned().unwrap_or_else(|| vfx_template_stack(name, name));
                render_vfx_flipbook_png_styled(&stack, cols, rows, cell, stack.duration, mode, style)
            };
            match write_file_auto(path, &png) {
                Ok(_) => tool_ok(format!("Exported seamless VFX flipbook {} ({}x{} @ {}px, {:?}, {:?}, {} bytes)", path, cols, rows, cell, mode, style, png.len())),
                Err(e) => tool_err(format!("Flipbook error: {}", e)),
            }
        }
        "vfx_fluid" => {
            let preset = args.get("preset").or_else(|| args.get("name")).and_then(|v| v.as_str()).unwrap_or("fire");
            let prefix = args.get("out_prefix").or_else(|| args.get("path")).and_then(|v| v.as_str()).unwrap_or("fluid");
            let grid_res = (args.get("res").or_else(|| args.get("grid_res")).and_then(|v| v.as_u64()).unwrap_or(64) as usize).clamp(32, 96);
            let cols = (args.get("cols").and_then(|v| v.as_u64()).unwrap_or(4) as u32).clamp(1, 16);
            let rows = (args.get("rows").and_then(|v| v.as_u64()).unwrap_or(4) as u32).clamp(1, 16);
            let cell = (args.get("cell").and_then(|v| v.as_u64()).unwrap_or(128) as u32).clamp(16, 512);
            let (alb, nrm, mot) = crate::vfx::fluid::render_fluid_flipbook_maps(preset, grid_res, cols, rows, cell);
            let stem = prefix.strip_suffix(".png").unwrap_or(prefix);
            let p_alb = format!("{}_albedo.png", stem);
            let p_nrm = format!("{}_normal.png", stem);
            let p_mot = format!("{}_motion.png", stem);
            if let Err(e) = write_file_auto(&p_alb, &alb).and_then(|_| write_file_auto(&p_nrm, &nrm)).and_then(|_| write_file_auto(&p_mot, &mot)) {
                return tool_err(format!("Fluid flipbook write error: {}", e));
            }
            tool_ok(format!(
                "Exported 2D Stable Fluids '{}' ({}x{} @ {}px, grid={}): {}, {}, {}",
                preset, cols, rows, cell, grid_res, p_alb, p_nrm, p_mot
            ))
        }
        "scene_vfx_sheet" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("vfx_sheet.png");
            let cols = args.get("cols").and_then(|v| v.as_u64()).unwrap_or(2) as u32;
            let rows = args.get("rows").and_then(|v| v.as_u64()).unwrap_or(2) as u32;
            let cell = args.get("cell").and_then(|v| v.as_u64()).unwrap_or(320) as u32;
            let inline = args.get("inline_image").and_then(|v| v.as_bool()).unwrap_or(false);
            let png = if let Some(addr) = live_addr {
                let ep = format!("/api/vfx/sheet.png?cols={}&rows={}&cell={}", cols, rows, cell);
                match http_call(addr, "GET", &ep, "application/octet-stream", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE vfx sheet error: {}", e)),
                }
            } else {
                render_vfx_time_sheet_png(engine, cols, rows, cell)
            };
            match write_file_auto(path, &png) {
                Ok(_) => {
                    let msg = format!("Rendered VFX time sheet {}x{} @ {}px -> {} ({} bytes)", cols, rows, cell, path, png.len());
                    if inline {
                        json!({
                            "content": [
                                { "type": "text", "text": msg },
                                { "type": "image", "data": encode_base64(&png), "mimeType": "image/png" }
                            ]
                        })
                    } else {
                        tool_ok(msg)
                    }
                }
                Err(e) => tool_err(format!("VFX sheet error: {}", e)),
            }
        }
        "scene_export_game" => {
            let target = args.get("engine").and_then(|v| v.as_str()).unwrap_or("godot");
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("asset_pack.zip");
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("meshforge_asset");
            let gopts = GameExportOptions {
                pbr_res: args.get("pbr_res").and_then(|v| v.as_u64()).unwrap_or(1024).clamp(256, 2048) as u32,
                bake_ao: args.get("bake_ao").and_then(|v| v.as_bool()).unwrap_or(false),
            };
            if path.to_lowercase().ends_with(".zip") {
                let bytes = if let Some(addr) = live_addr {
                    let ep = format!("/api/export/{}?name={}", url_encode(target), url_encode(name));
                    match http_call(addr, "GET", &ep, "text/plain", None) {
                        Ok(b) => b,
                        Err(e) => return tool_err(format!("LIVE game export error: {}", e)),
                    }
                } else {
                    export_game_zip_ex(engine, target, name, &gopts)
                };
                match write_file_auto(path, &bytes) {
                    Ok(_) => tool_ok(format!("Exported {} game pack {} ({} bytes, pbr={}px, bake_ao={})", target, path, bytes.len(), gopts.pbr_res, gopts.bake_ao)),
                    Err(e) => tool_err(format!("Export error: {}", e)),
                }
            } else if let Some(addr) = live_addr {
                let payload = json!({ "engine": target, "dir": path, "name": name }).to_string();
                match http_call(addr, "POST", "/api/export/sync", "application/json", Some(payload.as_bytes())) {
                    Ok(body) => match serde_json::from_slice::<Value>(&body) {
                        Ok(v) if v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false) => {
                            let n = v.get("bytes").and_then(|x| x.as_u64()).unwrap_or(0);
                            tool_ok(format!("Exported {} game folder {} [LIVE] ({} bytes)", target, path, n))
                        }
                        Ok(v) => tool_err(format!("LIVE export error: {}", v.get("error").and_then(|x| x.as_str()).unwrap_or("unknown"))),
                        Err(e) => tool_err(format!("LIVE invalid JSON: {}", e)),
                    },
                    Err(e) => tool_err(format!("LIVE export sync error: {}", e)),
                }
            } else {
                match export_game_dir_ex(engine, target, name, path, &gopts) {
                    Ok(n) => tool_ok(format!("Exported {} game folder {} ({} bytes, pbr={}px, bake_ao={})", target, path, n, gopts.pbr_res, gopts.bake_ao)),
                    Err(e) => tool_err(format!("Export error: {}", e)),
                }
            }
        }
        "roblox_ui_export" => {
            let polaris_root = args.get("polaris_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let spec = match crate::mcp_ui::resolve_ui_spec(args, "roblox_store") {
                Ok(s) => s,
                Err(e) => return tool_err(e),
            };
            let clean_title: String = spec.title.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
            let default_ui_path = if let Some(pr) = polaris_root {
                std::path::Path::new(pr)
                    .join("src/Client/UI")
                    .join(format!("{}.luau", if clean_title.is_empty() { "MainUI" } else { &clean_title }))
                    .to_string_lossy().to_string()
            } else {
                "roblox_import.luau".to_string()
            };
            let out_luau = args.get("out_luau").and_then(|v| v.as_str()).unwrap_or(&default_ui_path);
            let upload = args.get("upload_assets").and_then(|v| v.as_bool()).unwrap_or(false);
            let export_opts = RobloxUiExportOptions {
                layout_mode: args.get("mode").or_else(|| args.get("layout_mode")).and_then(|v| v.as_str()).map(|s| s.to_string()),
                patch_mode: args.get("patch_mode").and_then(|v| v.as_bool()).unwrap_or(false),
                patch_target: args.get("target_gui").or_else(|| args.get("patch_target")).and_then(|v| v.as_str()).map(|s| s.to_string()),
                polaris_module: args.get("polaris_module").and_then(|v| v.as_bool()).unwrap_or(polaris_root.is_some()),
                surface_face: args.get("face").and_then(|v| v.as_str()).map(|s| s.to_string()),
                compact: args.get("compact").and_then(|v| v.as_bool()).unwrap_or(false),
            };
            let mut manual_assets: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            if let Some(obj) = args.get("assets").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if let Some(s) = v.as_str() {
                        let norm = if s.chars().all(|c| c.is_ascii_digit()) && !s.is_empty() { format!("rbxassetid://{}", s) } else { s.to_string() };
                        manual_assets.insert(k.clone(), norm);
                    }
                }
            }
            let (luau, uploaded_map) = if upload {
                let cfg = match load_cloud_cfg(args) {
                    Ok(c) => c,
                    Err(e) => return tool_err(e),
                };
                match export_roblox_luau_with_cloud_upload_ex(&spec, &cfg, &export_opts) {
                    Ok((code, mut map)) => {
                        for (k, v) in manual_assets { map.entry(k).or_insert(v); }
                        (code, map)
                    }
                    Err(e) => return tool_err(format!("Roblox cloud upload failed: {}", e)),
                }
            } else {
                let code = export_roblox_luau_with_options(&spec, &manual_assets, &export_opts);
                (code, manual_assets)
            };
            let merged_assets = crate::ui_maker::collect_spec_asset_map(&spec, &uploaded_map);
            let uploaded_count = merged_assets.len();
            if let Some(addr) = live_addr {
                if !merged_assets.is_empty() {
                    if let Ok(abody) = serde_json::to_vec(&merged_assets) {
                        let _ = http_call(addr, "POST", "/api/ui/assets", "application/json", Some(&abody));
                    }
                }
                if let Ok(body) = serde_json::to_vec(&spec) {
                    let _ = http_call(addr, "POST", "/api/ui/roblox.luau", "application/json", Some(&body));
                }
            }
            if let Err(e) = write_file_auto(out_luau, &luau) {
                return tool_err(format!("Failed writing {}: {}", out_luau, e));
            }
            let default_assets = polaris_root.map(|pr| {
                std::path::Path::new(pr).join("src/Shared/AssetIds.luau").to_string_lossy().to_string()
            });
            let assets_out = args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()).or(default_assets);
            if let Some(apath) = assets_out {
                let _ = merge_and_write_asset_ids_luau(std::path::Path::new(&apath), &merged_assets);
            }
            if let Some(rpath) = args.get("out_rbxmx").and_then(|v| v.as_str()) {
                let _ = write_file_auto(rpath, export_roblox_rbxmx_with_options(&spec, &merged_assets, &export_opts));
            }
            if let Some(ppath) = args.get("out_plugin").and_then(|v| v.as_str()) {
                let _ = write_file_auto(ppath, build_roblox_studio_plugin_luau());
            }
            let st = analyze_roblox_transform(&spec);
            let lines = luau.lines().count();
            tool_ok(format!(
                "Transformed to Scale-only Roblox UI -> {} ({} bytes, {} lines, nodes={}, nested={}, depth={}, scrolls={}, anims={}, assets={}, patch={}, polaris={})",
                out_luau, luau.len(), lines, st.total_nodes, st.nested_nodes, st.max_depth, st.scroll_frames, st.animated_nodes, uploaded_count, export_opts.patch_mode, export_opts.polaris_module
            ))
        }
        "roblox_upload_asset" => {
            let path = match args.get("path").and_then(|v| v.as_str()) {
                Some(p) => p,
                None => return tool_err("Missing required 'path'".into()),
            };
            let display_name = args.get("display_name").and_then(|v| v.as_str());
            let asset_key = args.get("asset_key").and_then(|v| v.as_str());
            let polaris_root = args.get("polaris_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let out_assets = args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()).or_else(|| {
                polaris_root.map(|pr| std::path::Path::new(pr).join("src/Shared/AssetIds.luau").to_string_lossy().to_string())
            });
            let cfg = match load_cloud_cfg(args) {
                Ok(c) => c,
                Err(e) => return tool_err(e),
            };
            match upload_file_to_roblox(&cfg, std::path::Path::new(path), display_name) {
                Ok(res) => {
                    let mut merged_note = String::new();
                    if let Some(apath) = out_assets {
                        let key = asset_key
                            .or(display_name)
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| {
                                std::path::Path::new(path)
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("Asset")
                                    .to_string()
                            });
                        let mut up = std::collections::HashMap::new();
                        up.insert(key.clone(), res.rbx_url.clone());
                        if let Ok(total_keys) = merge_and_write_asset_ids_luau(std::path::Path::new(&apath), &up) {
                            merged_note = format!(", merged '{}' into {} ({} total keys)", key, apath, total_keys);
                        }
                    }
                    let mut id_extra = String::new();
                    if let Some(ref did) = res.decal_id { id_extra.push_str(&format!(", decalId={}", did)); }
                    if let Some(ref iid) = res.image_id { id_extra.push_str(&format!(", imageId={}", iid)); }
                    tool_ok(format!(
                        "Uploaded {} -> {} (assetId={}{}, sha256={}, cached={}){}",
                        path, res.rbx_url, res.asset_id, id_extra, &res.sha256[..12], res.cached, merged_note
                    ))
                }
                Err(e) => tool_err(e),
            }
        }
        "scene_spritesheet" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("spritesheet.png");
            let cols = args.get("cols").and_then(|v| v.as_u64()).unwrap_or(4) as u32;
            let rows = args.get("rows").and_then(|v| v.as_u64()).unwrap_or(2) as u32;
            let cell = args.get("cell").and_then(|v| v.as_u64()).unwrap_or(192) as u32;
            let alpha = args.get("alpha").and_then(|v| v.as_bool()).unwrap_or(true);
            let turntable = args.get("turntable").and_then(|v| v.as_bool()).unwrap_or(false);
            let bytes = if let Some(addr) = live_addr {
                let q = format!(
                    "/api/anim/spritesheet.png?cols={}&rows={}&cell={}&alpha={}&turntable={}",
                    cols, rows, cell, if alpha { 1 } else { 0 }, if turntable { 1 } else { 0 }
                );
                match http_call(addr, "GET", &q, "application/octet-stream", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE spritesheet error: {}", e)),
                }
            } else {
                render_anim_spritesheet_png(engine, cols, rows, cell, alpha, turntable)
            };
            match write_file_auto(path, &bytes) {
                Ok(_) => tool_ok(format!("Rendered spritesheet {}x{} -> {} ({} bytes)", cols, rows, path, bytes.len())),
                Err(e) => tool_err(format!("Write error: {}", e)),
            }
        }
        "scene_gif" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("animation.gif");
            let w = args.get("width").and_then(|v| v.as_u64()).unwrap_or(360) as u32;
            let h = args.get("height").and_then(|v| v.as_u64()).unwrap_or((w as u64 * 3 / 4).max(96)) as u32;
            let frames = args.get("frames").and_then(|v| v.as_u64()).unwrap_or(24) as u32;
            let fps = args.get("fps").and_then(|v| v.as_u64()).unwrap_or(24) as u32;
            let turntable = args.get("turntable").and_then(|v| v.as_bool()).unwrap_or(false);
            let mblur = args.get("motion_blur").and_then(|v| v.as_bool()).unwrap_or(false);
            let camera = args.get("camera").and_then(|v| v.as_str()).unwrap_or("current").to_string();
            let bg = args.get("bg").and_then(|v| v.as_str()).map(|s| s.to_string());
            let grid = args.get("grid").and_then(|v| v.as_bool()).unwrap_or(false);
            let use_custom = camera != "current" || bg.is_some() || grid;
            let bytes = if let Some(addr) = live_addr.filter(|_| !use_custom) {
                let q = format!(
                    "/api/anim/loop.gif?res={}&h={}&frames={}&fps={}&turntable={}&motion_blur={}",
                    w, h, frames, fps, if turntable { 1 } else { 0 }, if mblur { 1 } else { 0 }
                );
                match http_call(addr, "GET", &q, "application/octet-stream", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE gif error: {}", e)),
                }
            } else {
                render_anim_gif_opts(engine, &GifOptions {
                    width: w, height: h, frames, fps, turntable, motion_blur: mblur,
                    camera: camera.clone(), bg, grid,
                })
            };
            match write_file_auto(path, &bytes) {
                Ok(_) => tool_ok(format!("Rendered GIF {}x{} ({}f@{}fps, cam={}{}) -> {} ({} bytes)", w, h, frames, fps, camera, if mblur { ", motion_blur" } else { "" }, path, bytes.len())),
                Err(e) => tool_err(format!("Write error: {}", e)),
            }
        }
        "roblox_anim_export" => {
            let clip = args.get("clip").and_then(|v| v.as_str());
            let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("");
            let fps = args.get("fps").and_then(|v| v.as_f64()).unwrap_or(30.0) as f32;
            let looping = args.get("looping").and_then(|v| v.as_bool()).unwrap_or(true);
            let auto_play = args.get("auto_play").and_then(|v| v.as_bool()).unwrap_or(true);
            let polaris_root = args.get("polaris_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let dest_folder = args.get("dest_folder")
                .or_else(|| args.get("folder"))
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_string());
            let dest_rep = args.get("dest").and_then(|v| v.as_str()).map(|s| s.eq_ignore_ascii_case("replicated"))
                .unwrap_or(polaris_root.is_some() || dest_folder.is_some());
            let polaris = args.get("polaris_module").and_then(|v| v.as_bool()).unwrap_or(polaris_root.is_some());
            let default_ease = args.get("ease").and_then(|v| v.as_str()).map(|s| s.to_string());
            let rig_type_hint = args.get("rig_type").and_then(|v| v.as_str()).unwrap_or("auto").to_lowercase();
            let default_anim_path = if let Some(pr) = polaris_root {
                let cn = clip.filter(|s| !s.is_empty()).unwrap_or("ActiveClip");
                std::path::Path::new(pr).join("src/Shared/Animations").join(format!("{}.luau", cn)).to_string_lossy().to_string()
            } else {
                "roblox_anim_import.luau".to_string()
            };
            let out_luau = args.get("out_luau").and_then(|v| v.as_str()).unwrap_or(&default_anim_path);
            let out_rbxmx = args.get("out_rbxmx").and_then(|v| v.as_str());

            // Batch animation bundle export (1 call -> N clips in 1 unified installer Luau script)
            if let Some(batch_val) = args.get("clips_batch") {
                let bundle_path = args.get("out_bundle_luau").and_then(|v| v.as_str()).unwrap_or(out_luau);
                let df = dest_folder.as_deref().unwrap_or("AnimationSources");
                return match handle_roblox_anim_batch(
                    engine, args, batch_val, fps, looping, df, default_ease.as_deref(), bundle_path,
                ) {
                    Ok(msg) => tool_ok(msg),
                    Err(e) => tool_err(e),
                };
            }

            let anim_opts = crate::game_export::RobloxAnimExportOptions {
                dest_replicated: dest_rep,
                dest_folder: dest_folder.clone(),
                polaris_module: polaris,
                default_ease,
                rig_type: if rig_type_hint == "auto" { None } else { Some(rig_type_hint.clone()) },
                studs_scale: None,
            };

            let mut imported_clip_name: Option<String> = None;
            if let Some(pv) = args.get("poses_json") {
                let pjson = if let Some(s) = pv.as_str() { s.to_string() } else { pv.to_string() };
                let cname = clip.unwrap_or("ref_imported");
                match import_poses_into_scene(engine, cname, &pjson, &rig_type_hint) {
                    Ok((_, imported)) => imported_clip_name = Some(imported),
                    Err(e) => return tool_err(e),
                }
            }
            let eff_clip = imported_clip_name.as_deref().or(clip);
            let luau_res = match live_addr {
                Some(addr) if !dest_rep && !polaris && imported_clip_name.is_none() => {
                    let q = format!(
                        "/api/anim/roblox.luau?target={}&fps={}&loop={}&play={}{}",
                        target, fps, if looping { 1 } else { 0 }, if auto_play { 1 } else { 0 },
                        eff_clip.map(|c| format!("&clip={}", c)).unwrap_or_default()
                    );
                    http_call(addr, "GET", &q, "text/plain", None)
                        .map(|b| (eff_clip.unwrap_or("active").to_string(), String::from_utf8_lossy(&b).to_string()))
                }
                _ => crate::game_export::export_scene_roblox_anim_luau_ex(engine, eff_clip, fps, looping, target, auto_play, &anim_opts),
            };
            match luau_res {
                Ok((cname, luau)) => {
                    if let Err(e) = write_file_auto(out_luau, &luau) {
                        return tool_err(format!("Write error {}: {}", out_luau, e));
                    }
                    let mut extra = String::new();
                    if let Some(rxp) = out_rbxmx {
                        if let Ok((_, xml)) = crate::game_export::export_scene_roblox_anim_rbxmx(engine, eff_clip, fps) {
                            let _ = write_file_auto(rxp, &xml);
                            extra = format!(" + {}", rxp);
                        }
                    }
                    let dest_lbl = if dest_rep {
                        format!("ReplicatedStorage.{}", dest_folder.as_deref().unwrap_or("Animations"))
                    } else {
                        "AnimSaves".to_string()
                    };
                    tool_ok(format!(
                        "Exported Roblox anim '{}' -> {}{} ({} bytes, dest={}, polaris={})",
                        cname, out_luau, extra, luau.len(), dest_lbl, polaris
                    ))
                }
                Err(e) => tool_err(e),
            }
        }
        "roblox_skill_export" => {
            let polaris_root = args.get("polaris_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let polaris = args.get("polaris_module").and_then(|v| v.as_bool()).unwrap_or(true);
            let sname = args.get("name").and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    let ac = engine.state.timeline.active_clip.as_str();
                    if ac.is_empty() || ac == "main" { "Skill" } else { ac }
                });
            let default_path = if let Some(pr) = polaris_root {
                std::path::Path::new(pr).join("src/Shared/Skills").join(format!("{}.luau", sname)).to_string_lossy().to_string()
            } else {
                "roblox_skill.luau".to_string()
            };
            let out_luau = args.get("out_luau").and_then(|v| v.as_str()).unwrap_or(&default_path);
            let fps = args.get("fps").and_then(|v| v.as_f64()).unwrap_or(20.0) as f32;
            let split_data = args.get("split_data").and_then(|v| v.as_bool()).unwrap_or(false);
            let origin_mode = args.get("origin_mode").and_then(|v| v.as_str()).unwrap_or("hrp").to_string();
            let data_mod_name = if split_data {
                let stem = std::path::Path::new(out_luau).file_stem().and_then(|s| s.to_str()).unwrap_or(sname);
                let clean: String = stem.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                Some(format!("{}Data", if clean.is_empty() { "Skill" } else { &clean }))
            } else {
                None
            };
            let mut textures = std::collections::HashMap::new();
            if let Some(obj) = args.get("textures").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if let Some(s) = v.as_str() { textures.insert(k.clone(), s.to_string()); }
                }
            }
            let mut meshes = std::collections::HashMap::new();
            if let Some(obj) = args.get("meshes").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if let Some(s) = v.as_str() { meshes.insert(k.clone(), s.to_string()); }
                }
            }
            let export_vfx_meshes = args.get("export_vfx_meshes").and_then(|v| v.as_bool()).unwrap_or(false);
            let upload_meshes = args.get("upload_meshes").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut exported_fbx_cnt = 0usize;
            if export_vfx_meshes || upload_meshes {
                let out_dir = std::path::Path::new(out_luau).parent().filter(|p| !p.as_os_str().is_empty())
                    .map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
                let cfg = if upload_meshes { load_cloud_cfg(args).ok() } else { None };
                for o in &engine.state.objects {
                    if !o.visible || !matches!(o.kind.as_str(), "vfx_mesh" | "vfx_mesh_slash" | "vfx_vortex_cone" | "vfx_dome") { continue; }
                    let mut single = SceneEngine::empty();
                    single.state.units = engine.state.units.clone();
                    single.state.objects.push(o.clone());
                    if let Some(m) = engine.state.materials.get(&o.material) {
                        single.state.materials.insert(m.id.clone(), m.clone());
                    }
                    let fbx_bytes = export_fbx_binary(&single, &FbxExportOptions {
                        merge_meshes: true, roblox_axes: true, model_name: o.id.clone(), include_rigs: false,
                    });
                    let fbx_path = out_dir.join(format!("{}_{}.fbx", sname, o.id));
                    let fbx_str = fbx_path.to_string_lossy().to_string();
                    if write_file_auto(&fbx_str, &fbx_bytes).is_ok() {
                        exported_fbx_cnt += 1;
                        if let Some(ref c) = cfg {
                            let dname = format!("{}_{}", sname, o.id);
                            if let Ok(up) = upload_file_to_roblox(c, std::path::Path::new(&fbx_str), Some(&dname)) {
                                meshes.insert(o.id.clone(), up.rbx_url);
                            }
                        }
                    }
                }
            }
            let (luau, data_opt) = build_roblox_skill_luau_split(engine, &RobloxSkillExportOptions {
                skill_name: sname.to_string(),
                polaris_module: polaris,
                fps,
                split_data,
                data_module_name: data_mod_name.clone(),
                origin_mode: origin_mode.clone(),
                textures,
                meshes,
            });
            let mut extra = String::new();
            if let (Some(data_src), Some(mod_name)) = (data_opt, data_mod_name) {
                let data_path = std::path::Path::new(out_luau)
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(|p| p.join(format!("{}.luau", mod_name)))
                    .unwrap_or_else(|| std::path::PathBuf::from(format!("{}.luau", mod_name)));
                let data_str = data_path.to_string_lossy().to_string();
                if let Err(e) = write_file_auto(&data_str, &data_src) {
                    return tool_err(format!("Write skill data error {}: {}", data_str, e));
                }
                extra = format!(" + {} ({} lines)", data_str, data_src.lines().count());
            }
            if exported_fbx_cnt > 0 {
                extra.push_str(&format!(" + {} VFX FBX", exported_fbx_cnt));
            }
            let vfx_cnt = engine.state.objects.iter().filter(|o| o.visible && !o.is_ref && (o.kind.starts_with("vfx_") || matches!(o.kind.as_str(), "slash" | "dome" | "beam" | "disc" | "orb" | "ribbon" | "ribbon_curve"))).count();
            match write_file_auto(out_luau, &luau) {
                Ok(_) => tool_ok(format!(
                    "Exported 1:1 Roblox Skill '{}' -> {}{} ({} lines, {} bytes, dur={:.2}s, fps={:.0}, origin={}, polaris={}, vfx_objects={}, emitters={})",
                    sname, out_luau, extra, luau.lines().count(), luau.len(), engine.state.timeline.duration,
                    fps, origin_mode, polaris, vfx_cnt, engine.state.emitters.len()
                )),
                Err(e) => tool_err(format!("Write skill error {}: {}", out_luau, e)),
            }
        }
        "roblox_vfx_export" => {
            if args.get("from_timeline").and_then(|v| v.as_bool()).unwrap_or(false) {
                return call_tool(engine, live_addr, "roblox_skill_export", args);
            }
            let tpl = args.get("template").and_then(|v| v.as_str());
            let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("");
            let mut tex = args.get("texture").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let scale = args.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
            let polaris_root = args.get("polaris_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            let polaris = args.get("polaris_module").and_then(|v| v.as_bool()).unwrap_or(polaris_root.is_some());
            let default_luau = if let Some(pr) = polaris_root {
                std::path::Path::new(pr).join("src/Shared/VfxPack.luau").to_string_lossy().to_string()
            } else {
                "roblox_vfx_import.luau".to_string()
            };
            let out_luau = args.get("out_luau").and_then(|v| v.as_str()).unwrap_or(&default_luau);
            let upload = args.get("upload_assets").and_then(|v| v.as_bool()).unwrap_or(false);
            let fb_mode = crate::vfx::FlipbookMode::parse(args.get("flipbook_mode").and_then(|v| v.as_str()).unwrap_or("neutral_rgba"));
            let fb_style = crate::vfx::FlipbookStyle::parse(args.get("style").and_then(|v| v.as_str()).unwrap_or("default"));

            // 1-click batch VFX templates -> N 4x4 PNG flipbooks + Open Cloud upload + VfxPack.luau + AssetIds.luau!
            if let Some(tpls_arr) = args.get("templates").and_then(|v| v.as_array()) {
                let tpls: Vec<String> = tpls_arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).filter(|s| !s.trim().is_empty()).collect();
                if !tpls.is_empty() {
                    return match handle_roblox_vfx_batch(engine, args, &tpls, out_luau, polaris_root, upload, fb_mode, fb_style) {
                        Ok(msg) => tool_ok(msg),
                        Err(e) => tool_err(e),
                    };
                }
            }

            let default_fb = format!("{}_flipbook_4x4.png", std::path::Path::new(out_luau).with_extension("").to_string_lossy());
            let out_fb = args.get("out_flipbook").and_then(|v| v.as_str()).unwrap_or(&default_fb);

            let mut fb_note = String::new();
            if tex.is_empty() {
                let stack = if let Some(t) = tpl.filter(|s| !s.is_empty()) {
                    vfx_template_stack(t, t)
                } else if let Some(st) = engine.state.vfx_stacks.values().next() {
                    st.clone()
                } else {
                    vfx_template_stack("aura", "aura")
                };
                let fb_png = render_vfx_flipbook_png_styled(&stack, 4, 4, 128, stack.duration, fb_mode, fb_style);
                let _ = write_file_auto(out_fb, &fb_png);
                fb_note = format!(" + flipbook {}", out_fb);
                if upload {
                    let cfg = match load_cloud_cfg(args) {
                        Ok(c) => c,
                        Err(e) => return tool_err(e),
                    };
                    match crate::roblox_cloud::upload_asset_bytes(
                        &cfg, &format!("MeshForgeVFX_{}", stack.id), "Image", &format!("{}_4x4.png", stack.id), "image/png", &fb_png,
                    ) {
                        Ok(res) => {
                            tex = res.rbx_url;
                            fb_note.push_str(&format!(" (uploaded {})", tex));
                        }
                        Err(e) => return tool_err(format!("VFX flipbook upload failed: {}", e)),
                    }
                }
            }

            let (vname, luau) = if polaris {
                let mut pack_opts = RobloxVfxPackOptions::default();
                if let Some(obj) = args.get("textures").and_then(|v| v.as_object()) {
                    for (k, v) in obj {
                        if let Some(s) = v.as_str() { pack_opts.textures.insert(k.clone(), s.to_string()); }
                    }
                }
                if let Some(obj) = args.get("accent_meshes").and_then(|v| v.as_object()) {
                    for (k, v) in obj {
                        if let Some(s) = v.as_str() { pack_opts.accent_meshes.insert(k.clone(), s.to_string()); }
                    }
                }
                (tpl.unwrap_or("VfxPack").to_string(), build_roblox_vfx_pack_luau(engine, tpl, &tex, &pack_opts))
            } else if let Some(addr) = live_addr {
                let q = format!(
                    "/api/vfx/roblox.luau?target={}&texture={}&scale={}{}",
                    target, url_encode(&tex), scale, tpl.map(|t| format!("&template={}", t)).unwrap_or_default()
                );
                match http_call(addr, "GET", &q, "text/plain", None) {
                    Ok(b) => (tpl.unwrap_or("vfx").to_string(), String::from_utf8_lossy(&b).to_string()),
                    Err(e) => return tool_err(format!("LIVE VFX error: {}", e)),
                }
            } else {
                crate::game_export::export_scene_roblox_vfx_luau(engine, tpl, target, &tex, [0.0, 4.0, 0.0], scale)
            };
            let assets_out = args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()).or_else(|| {
                polaris_root.map(|pr| std::path::Path::new(pr).join("src/Shared/AssetIds.luau").to_string_lossy().to_string())
            });
            if let Some(apath) = assets_out {
                if !tex.is_empty() {
                    let mut vfx_assets = std::collections::HashMap::new();
                    vfx_assets.insert(format!("Vfx_{}", vname), tex.clone());
                    let _ = merge_and_write_asset_ids_luau(std::path::Path::new(&apath), &vfx_assets);
                }
            }
            match write_file_auto(out_luau, &luau) {
                Ok(_) => tool_ok(format!("Exported Roblox VFX '{}' -> {}{} ({} bytes, polaris={}, zero stock .dds)", vname, out_luau, fb_note, luau.len(), polaris)),
                Err(e) => tool_err(format!("Write error {}: {}", out_luau, e)),
            }
        }
        "roblox_model_export" => {
            let polaris_root = args.get("polaris_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            if let Some(mbatch) = args.get("models_batch") {
                return match handle_roblox_model_batch(engine, args, mbatch, polaris_root) {
                    Ok(msg) => tool_ok(msg),
                    Err(e) => tool_err(e),
                };
            }
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("MeshForgeModel");
            let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("");
            let attach = args.get("attach").and_then(|v| v.as_str()).unwrap_or("");
            let scale = args.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
            let polaris = args.get("polaris_module").and_then(|v| v.as_bool()).unwrap_or(polaris_root.is_some());
            let default_luau = if let Some(pr) = polaris_root {
                std::path::Path::new(pr).join("src/Shared/Models").join(format!("{}.luau", name)).to_string_lossy().to_string()
            } else {
                "roblox_model_import.luau".to_string()
            };
            let out_luau = args.get("out_luau").and_then(|v| v.as_str()).unwrap_or(&default_luau);
            let legacy = args.get("legacy_editable_mesh").and_then(|v| v.as_bool()).unwrap_or(false);
            let upload_mesh = args.get("upload_mesh").and_then(|v| v.as_bool()).unwrap_or(false);
            let upload_tex = args.get("upload_textures").and_then(|v| v.as_bool()).unwrap_or(false);
            let merge_meshes = args.get("merge_meshes").and_then(|v| v.as_bool()).unwrap_or(true);
            let roblox_axes = args.get("roblox_axes").and_then(|v| v.as_bool()).unwrap_or(true);
            let default_glb = std::path::Path::new(out_luau).with_extension("glb").to_string_lossy().to_string();
            let out_glb = args.get("out_glb").and_then(|v| v.as_str()).unwrap_or(&default_glb);
            let default_fbx = std::path::Path::new(out_luau).with_extension("fbx").to_string_lossy().to_string();
            let out_fbx = args.get("out_fbx").and_then(|v| v.as_str()).unwrap_or(&default_fbx);

            if legacy {
                let (mname, luau) = if let Some(addr) = live_addr {
                    let q = format!("/api/model/roblox.luau?name={}&target={}&attach={}&scale={}", name, target, attach, scale);
                    match http_call(addr, "GET", &q, "text/plain", None) {
                        Ok(b) => (name.to_string(), String::from_utf8_lossy(&b).to_string()),
                        Err(e) => return tool_err(format!("LIVE model error: {}", e)),
                    }
                } else {
                    crate::game_export::export_scene_roblox_model_luau(engine, name, target, attach, [0.0, 0.5, 0.0], scale)
                };
                return match write_file_auto(out_luau, &luau) {
                    Ok(_) => tool_ok(format!("Exported legacy Roblox 3D model '{}' -> {} ({} bytes)", mname, out_luau, luau.len())),
                    Err(e) => tool_err(format!("Write error {}: {}", out_luau, e)),
                };
            }

            // Always export clean Roblox-validated GLB + Binary FBX 7.4 (Transform Apply + -Z forward + optional 1-MeshPart merge)
            let glb_bytes = crate::export::export_glb_ex(
                engine,
                &crate::export::GlbExportOptions {
                    target_engine: "roblox".into(),
                    lod_ratio: 1.0,
                    max_tris: 18000,
                    embed_textures: true,
                },
            );
            if let Err(e) = write_file_auto(out_glb, &glb_bytes) {
                return tool_err(format!("Write GLB error {}: {}", out_glb, e));
            }
            let fbx_bytes = export_fbx_binary(engine, &FbxExportOptions {
                merge_meshes,
                roblox_axes,
                model_name: name.to_string(),
                include_rigs: !merge_meshes && !engine.state.rigs.is_empty(),
            });
            if let Err(e) = write_file_auto(out_fbx, &fbx_bytes) {
                return tool_err(format!("Write FBX error {}: {}", out_fbx, e));
            }
            let mut extra = format!(" + Binary FBX 7.4 {} ({} B, merge_meshes={})", out_fbx, fbx_bytes.len(), merge_meshes);
            let mut pbr = crate::game_export::PbrAssetIds {
                mesh_id: args.get("mesh_id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                color_map: args.get("color_map").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                normal_map: args.get("normal_map").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                roughness_map: args.get("roughness_map").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                metalness_map: args.get("metalness_map").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                fbx_path: out_fbx.to_string(),
                alpha_mode: args.get("alpha_mode").and_then(|v| v.as_str()).unwrap_or("Overlay").to_string(),
            };
            let pbr_prefix = args.get("pbr_prefix").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            if upload_mesh || upload_tex {
                let cfg = match load_cloud_cfg(args) {
                    Ok(c) => c,
                    Err(e) => return tool_err(e),
                };
                if upload_mesh && pbr.mesh_id.is_empty() {
                    // Roblox Open Cloud Assets API v1 requires Binary FBX 7.4 for Model/Mesh ingestion!
                    match crate::roblox_cloud::upload_asset_bytes(&cfg, name, "Model", &format!("{}.fbx", name), "model/fbx", &fbx_bytes) {
                        Ok(res) => pbr.mesh_id = res.rbx_url,
                        Err(e) => return tool_err(format!("Binary FBX Open Cloud upload failed: {}", e)),
                    }
                }
                if upload_tex {
                    if let Some(pref) = pbr_prefix {
                        let up_map = |suffix: &str, label: &str| -> Option<String> {
                            let p = format!("{}_{}.png", pref, suffix);
                            if std::path::Path::new(&p).exists() {
                                upload_file_to_roblox(&cfg, std::path::Path::new(&p), Some(&format!("{}_{}", name, label)))
                                    .ok()
                                    .map(|r| r.rbx_url)
                            } else {
                                None
                            }
                        };
                        if pbr.color_map.is_empty() { if let Some(u) = up_map("Color", "Color") { pbr.color_map = u; } }
                        if pbr.normal_map.is_empty() { if let Some(u) = up_map("Normal", "Normal") { pbr.normal_map = u; } }
                        if pbr.roughness_map.is_empty() { if let Some(u) = up_map("Roughness", "Roughness") { pbr.roughness_map = u; } }
                        if pbr.metalness_map.is_empty() { if let Some(u) = up_map("Metalness", "Metalness") { pbr.metalness_map = u; } }
                    } else if let Some((mid, mat)) = engine.state.materials.iter().find(|(k, _)| k.as_str() != "default").or_else(|| engine.state.materials.iter().next()) {
                        let (c_png, n_png, r_png, m_png) = crate::mesh::generate_pbr_1024_maps(mat, 1024, None);
                        if pbr.color_map.is_empty() { if let Ok(r) = crate::roblox_cloud::upload_asset_bytes(&cfg, &format!("{}_{}_Color", name, mid), "Image", "color.png", "image/png", &c_png) { pbr.color_map = r.rbx_url; } }
                        if pbr.normal_map.is_empty() { if let Ok(r) = crate::roblox_cloud::upload_asset_bytes(&cfg, &format!("{}_{}_Normal", name, mid), "Image", "normal.png", "image/png", &n_png) { pbr.normal_map = r.rbx_url; } }
                        if pbr.roughness_map.is_empty() { if let Ok(r) = crate::roblox_cloud::upload_asset_bytes(&cfg, &format!("{}_{}_Rough", name, mid), "Image", "rough.png", "image/png", &r_png) { pbr.roughness_map = r.rbx_url; } }
                        if pbr.metalness_map.is_empty() { if let Ok(r) = crate::roblox_cloud::upload_asset_bytes(&cfg, &format!("{}_{}_Metal", name, mid), "Image", "metal.png", "image/png", &m_png) { pbr.metalness_map = r.rbx_url; } }
                    }
                }
            }
            let assets_out = args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()).or_else(|| {
                polaris_root.map(|pr| std::path::Path::new(pr).join("src/Shared/AssetIds.luau").to_string_lossy().to_string())
            });
            if let Some(apath) = assets_out {
                let mut m_assets = std::collections::HashMap::new();
                if !pbr.mesh_id.is_empty() { m_assets.insert(format!("{}_Mesh", name), pbr.mesh_id.clone()); }
                if !pbr.color_map.is_empty() { m_assets.insert(format!("{}_Color", name), pbr.color_map.clone()); }
                if !pbr.normal_map.is_empty() { m_assets.insert(format!("{}_Normal", name), pbr.normal_map.clone()); }
                if !pbr.roughness_map.is_empty() { m_assets.insert(format!("{}_Roughness", name), pbr.roughness_map.clone()); }
                if !pbr.metalness_map.is_empty() { m_assets.insert(format!("{}_Metalness", name), pbr.metalness_map.clone()); }
                if !m_assets.is_empty() {
                    let _ = merge_and_write_asset_ids_luau(std::path::Path::new(&apath), &m_assets);
                }
            }
            let luau = crate::game_export::build_roblox_meshpart_luau(
                engine, name, out_glb, &pbr, target, attach, [0.0, 0.5, 0.0], scale, polaris,
            );
            if let Err(e) = write_file_auto(out_luau, &luau) {
                return tool_err(format!("Write error {}: {}", out_luau, e));
            }
            if let Some(bpy) = args.get("out_blender_py").and_then(|v| v.as_str()) {
                let py_src = crate::game_export::build_blender_bridge_py(out_glb, name);
                let _ = write_file_auto(bpy, &py_src);
                extra.push_str(&format!(" + Blender bridge {}", bpy));
            }
            tool_ok(format!(
                "Exported AAA Roblox MeshPart+SurfaceAppearance '{}' -> {} + {} ({} bytes GLB, mesh_id='{}', polaris={}){}",
                name, out_luau, out_glb, glb_bytes.len(), pbr.mesh_id, polaris, extra
            ))
        }
        "pbr_from_albedo" => {
            let albedo_path = match args.get("albedo_path").and_then(|v| v.as_str()) {
                Some(p) => p,
                None => return tool_err("Missing required 'albedo_path'".into()),
            };
            let out_prefix = match args.get("out_prefix").and_then(|v| v.as_str()) {
                Some(p) => p,
                None => return tool_err("Missing required 'out_prefix'".into()),
            };
            let bump = args.get("bump").and_then(|v| v.as_f64()).unwrap_or(0.75) as f32;
            let rmin = args.get("rough_min").and_then(|v| v.as_f64()).unwrap_or(0.25) as f32;
            let rmax = args.get("rough_max").and_then(|v| v.as_f64()).unwrap_or(0.88) as f32;
            let bake_ao = args.get("bake_mesh_ao").and_then(|v| v.as_bool()).unwrap_or(false);
            let mesh_opt = if bake_ao {
                engine.state.objects.iter().find(|o| o.visible).map(|o| engine.get_object_mesh(o))
            } else { None };
            match generate_pbr_from_albedo_png(albedo_path, out_prefix, bump, rmin, rmax, mesh_opt.as_deref()) {
                Ok(v) => tool_ok(serde_json::to_string_pretty(&v).unwrap_or_default()),
                Err(e) => tool_err(e),
            }
        }
        "scene_filmstrip" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("filmstrip.png");
            let cols = args.get("cols").and_then(|v| v.as_u64()).unwrap_or(4) as u32;
            let rows = args.get("rows").and_then(|v| v.as_u64()).unwrap_or(2) as u32;
            let cell = args.get("cell").and_then(|v| v.as_u64()).unwrap_or(256) as u32;
            let mblur = args.get("motion_blur").and_then(|v| v.as_bool()).unwrap_or(false);
            let include_markers = args.get("include_markers").and_then(|v| v.as_bool()).unwrap_or(true);
            let camera = args.get("camera").and_then(|v| v.as_str()).unwrap_or("current").to_string();
            let dual_view = args.get("dual_view").and_then(|v| v.as_bool()).unwrap_or(false);
            let bg = args.get("bg").and_then(|v| v.as_str()).map(|s| s.to_string());
            let grid = args.get("grid").and_then(|v| v.as_bool()).unwrap_or(false);
            let ref_image = args.get("ref_image").and_then(|v| v.as_str()).map(|s| s.to_string());
            let inline_img = args.get("inline_image").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut used_local_poses = false;
            if let Some(pv) = args.get("poses_json") {
                let pjson = if let Some(s) = pv.as_str() { s.to_string() } else { pv.to_string() };
                let cname = args.get("clip").and_then(|v| v.as_str()).unwrap_or("ref_imported");
                let rhint = args.get("rig_type").and_then(|v| v.as_str()).unwrap_or("auto");
                if let Err(e) = import_poses_into_scene(engine, cname, &pjson, rhint) {
                    return tool_err(e);
                }
                used_local_poses = true;
            } else if let Some(cname) = args.get("clip").and_then(|v| v.as_str()) {
                if let Some(c) = engine.state.clips.get(cname) {
                    engine.state.timeline.active_clip = cname.to_string();
                    engine.state.timeline.duration = c.duration;
                }
            }
            let custom_times: Option<Vec<f32>> = args.get("times").and_then(|v| {
                if let Some(arr) = v.as_array() {
                    let ts: Vec<f32> = arr.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
                    if ts.is_empty() { None } else { Some(ts) }
                } else if let Some(s) = v.as_str() {
                    let ts: Vec<f32> = s.split(',').filter_map(|p| p.trim().parse::<f32>().ok()).collect();
                    if ts.is_empty() { None } else { Some(ts) }
                } else {
                    None
                }
            });
            let use_custom = used_local_poses || camera != "current" || dual_view || bg.is_some() || grid || !include_markers || ref_image.is_some() || custom_times.is_some();
            let bytes = if let Some(addr) = live_addr.filter(|_| !use_custom) {
                let q = format!("/api/anim/filmstrip.png?cols={}&rows={}&cell={}&motion_blur={}", cols, rows, cell, if mblur { 1 } else { 0 });
                match http_call(addr, "GET", &q, "application/octet-stream", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE filmstrip error: {}", e)),
                }
            } else {
                render_filmstrip_png_ex(engine, &FilmstripOptions {
                    cols, rows, cell, motion_blur: mblur, include_markers,
                    camera: camera.clone(), dual_view, bg, grid, ref_image, times: custom_times, show_labels: true,
                    ..Default::default()
                })
            };
            match write_file_auto(path, &bytes) {
                Ok(_) => {
                    let msg = format!(
                        "Rendered animation filmstrip {}x{} ({}px, clip='{}', cam={}, dual_view={}, markers={}) -> {} ({} bytes)",
                        cols, rows, cell, engine.state.timeline.active_clip, camera, dual_view, include_markers, path, bytes.len()
                    );
                    if inline_img {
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
        "scene_vfx_audit" => {
            let samples = args.get("samples").and_then(|v| v.as_u64()).unwrap_or(12) as usize;
            let auto_fix = args.get("auto_fix").and_then(|v| v.as_bool()).unwrap_or(false);
            let fb_paths: Vec<String> = args.get("flipbook_paths")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            let ws_root = args.get("workspace_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            if let Some(addr) = live_addr.filter(|_| fb_paths.is_empty() && ws_root.is_none()) {
                let res = if auto_fix {
                    http_call(addr, "POST", "/api/vfx/autofix", "application/json", Some(b"{}"))
                } else {
                    let ep = format!("/api/vfx/audit?samples={}", samples);
                    http_call(addr, "GET", &ep, "application/json", None)
                };
                match res {
                    Ok(body) => tool_ok(String::from_utf8_lossy(&body).into_owned()),
                    Err(e) => tool_err(format!("LIVE vfx_audit error: {}", e)),
                }
            } else {
                let fixed = if auto_fix { engine.auto_fix_vfx() } else { Vec::new() };
                let mut aud = engine.audit_vfx_ex(samples, &fb_paths, ws_root);
                if auto_fix {
                    if let Some(obj) = aud.as_object_mut() {
                        obj.insert("auto_fixed".into(), json!(fixed));
                    }
                }
                tool_ok(serde_json::to_string_pretty(&aud).unwrap_or_default())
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
        #[cfg(feature = "web-ui")]
        "studio_share" => {
            let Some(addr) = live_addr else {
                return tool_ok("Studio not running live (cannot push media to UI panel).".into());
            };
            let title = args.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let message = args.get("message").and_then(|v| v.as_str()).unwrap_or("Revisa esta vista previa");
            if let Some(p) = args.get("path").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                match fs::read(p) {
                    Ok(bytes) => {
                        let fname = std::path::Path::new(p).file_name().and_then(|x| x.to_str()).unwrap_or("preview.png");
                        let mime = if fname.to_ascii_lowercase().ends_with(".gif") { "image/gif" } else { "image/png" };
                        let ep = format!(
                            "/api/ai/media?title={}&message={}&filename={}&mime={}",
                            url_encode(if title.is_empty() { fname } else { title }),
                            url_encode(message),
                            url_encode(fname),
                            url_encode(mime)
                        );
                        match http_call(addr, "POST", &ep, mime, Some(&bytes)) {
                            Ok(b) => tool_ok(format!("Shared with human in Studio: {}", String::from_utf8_lossy(&b))),
                            Err(e) => tool_err(format!("studio_share failed: {}", e)),
                        }
                    }
                    Err(e) => tool_err(format!("Cannot read '{}': {}", p, e)),
                }
            } else {
                let capture = args.get("capture").and_then(|v| v.as_str()).unwrap_or("png");
                let body = json!({ "title": title, "message": message, "capture": capture }).to_string();
                match http_call(addr, "POST", "/api/ai/media", "application/json", Some(body.as_bytes())) {
                    Ok(b) => tool_ok(format!("Captured & shared in Studio: {}", String::from_utf8_lossy(&b))),
                    Err(e) => tool_err(format!("studio_share capture failed: {}", e)),
                }
            }
        }
        #[cfg(feature = "web-ui")]
        "studio_feedback" => {
            let Some(addr) = live_addr else {
                return tool_ok("Studio not running live (headless MCP mode).".into());
            };
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("read");
            match action {
                "resolve" => {
                    let nid = args.get("note_id").and_then(|v| v.as_u64()).unwrap_or(0);
                    let body = json!({ "id": nid, "action": "resolve" }).to_string();
                    match http_call(addr, "POST", "/api/workspace/note/update", "application/json", Some(body.as_bytes())) {
                        Ok(b) => tool_ok(String::from_utf8_lossy(&b).into_owned()),
                        Err(e) => tool_err(format!("resolve failed: {}", e)),
                    }
                }
                "create_project" => {
                    let proj = args.get("project").and_then(|v| v.as_str()).unwrap_or("proyecto");
                    let kind = args.get("kind").and_then(|v| v.as_str()).unwrap_or("all");
                    let desc = args.get("description").and_then(|v| v.as_str()).unwrap_or("");
                    let body = json!({ "name": proj, "kind": kind, "description": desc, "save_current": false }).to_string();
                    match http_call(addr, "POST", "/api/projects/create", "application/json", Some(body.as_bytes())) {
                        Ok(b) => tool_ok(String::from_utf8_lossy(&b).into_owned()),
                        Err(e) => tool_err(format!("create_project failed: {}", e)),
                    }
                }
                "select_project" => {
                    let proj = args.get("project").and_then(|v| v.as_str());
                    let body = json!({ "project": proj }).to_string();
                    match http_call(addr, "POST", "/api/workspace/select", "application/json", Some(body.as_bytes())) {
                        Ok(b) => tool_ok(String::from_utf8_lossy(&b).into_owned()),
                        Err(e) => tool_err(format!("select_project failed: {}", e)),
                    }
                }
                _ => match http_call(addr, "GET", "/api/ai/feedback", "text/plain", None) {
                    Ok(b) => tool_ok(String::from_utf8_lossy(&b).into_owned()),
                    Err(e) => tool_err(format!("feedback error: {}", e)),
                },
            }
        }
        "prep_vfx" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            if path.is_empty() { return tool_err("prep_vfx requires 'path'".into()); }
            let opts = crate::vfx::PrepVfxOptions {
                path: path.to_string(),
                out_path: args.get("out_path").and_then(|v| v.as_str()).map(|s| s.to_string()),
                grid: args.get("grid").and_then(|v| v.as_str()).unwrap_or("1x1").to_string(),
                mode: args.get("mode").and_then(|v| v.as_str()).unwrap_or("luma_alpha").to_string(),
                feather: args.get("feather").and_then(|v| v.as_u64()).unwrap_or(2) as u32,
                upload: args.get("upload").and_then(|v| v.as_bool()).unwrap_or(false),
                name: args.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()),
                polaris_root: args.get("polaris_root").and_then(|v| v.as_str()).map(|s| s.to_string()),
                out_assets: args.get("out_assets").and_then(|v| v.as_str()).map(|s| s.to_string()),
                api_key: args.get("api_key").and_then(|v| v.as_str()).map(|s| s.to_string()),
                env_path: args.get("env_path").and_then(|v| v.as_str()).map(|s| s.to_string()),
                creator_id: args.get("creator_id").and_then(|v| v.as_str()).map(|s| s.to_string()),
                is_group: args.get("is_group").and_then(|v| v.as_bool()).unwrap_or(false),
            };
            match crate::vfx::run_prep_vfx(&opts) {
                Ok(v) => tool_ok(serde_json::to_string_pretty(&v).unwrap_or_default()),
                Err(e) => tool_err(e),
            }
        }
        "scene_anim_audit" => {
            let samples = args.get("samples").and_then(|v| v.as_u64()).unwrap_or(16) as usize;
            let auto_fix = args.get("fix").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut used_local_poses = false;
            if let Some(pv) = args.get("poses_json") {
                let pjson = if let Some(s) = pv.as_str() { s.to_string() } else { pv.to_string() };
                let cname = args.get("clip").and_then(|v| v.as_str()).unwrap_or("ref_imported");
                let rhint = args.get("rig_type").and_then(|v| v.as_str()).unwrap_or("auto");
                if let Err(e) = import_poses_into_scene(engine, cname, &pjson, rhint) {
                    return tool_err(e);
                }
                used_local_poses = true;
            } else if let Some(cname) = args.get("clip").and_then(|v| v.as_str()) {
                if let Some(c) = engine.state.clips.get(cname) {
                    engine.state.timeline.active_clip = cname.to_string();
                    engine.state.timeline.duration = c.duration;
                }
            }
            if let Some(addr) = live_addr.filter(|_| !used_local_poses) {
                let ep = format!("/api/anim/audit?samples={}&fix={}", samples, if auto_fix { 1 } else { 0 });
                match http_call(addr, "GET", &ep, "application/json", None) {
                    Ok(body) => tool_ok(String::from_utf8_lossy(&body).into_owned()),
                    Err(e) => tool_err(format!("LIVE anim_audit error: {}", e)),
                }
            } else {
                let res = if auto_fix { engine.audit_animation_fix(samples) } else { engine.audit_animation(samples) };
                tool_ok(serde_json::to_string_pretty(&res).unwrap_or_default())
            }
        }
        "scene_rig_info" => {
            let rig_filter = args.get("rig").and_then(|v| v.as_str());
            if let Some(addr) = live_addr {
                let ep = match rig_filter {
                    Some(f) => format!("/api/rig/info?id={}", url_encode(f)),
                    None => "/api/rig/info".to_string(),
                };
                match http_call(addr, "GET", &ep, "application/json", None) {
                    Ok(body) => tool_ok(String::from_utf8_lossy(&body).into_owned()),
                    Err(e) => tool_err(format!("LIVE rig_info error: {}", e)),
                }
            } else {
                tool_ok(serde_json::to_string_pretty(&engine.rig_info_json(rig_filter)).unwrap_or_default())
            }
        }
        "scene_bake_maps" => {
            let obj_id = args.get("object").and_then(|v| v.as_str()).unwrap_or("");
            let high_id = args.get("high_object").and_then(|v| v.as_str());
            let prefix = args.get("out_prefix").and_then(|v| v.as_str()).unwrap_or("baked");
            let res = args.get("res").and_then(|v| v.as_u64()).unwrap_or(512).clamp(128, 2048) as u32;
            let cage = args.get("cage").and_then(|v| v.as_f64()).unwrap_or(0.06) as f32;
            let samples = args.get("samples").and_then(|v| v.as_u64()).unwrap_or(32).clamp(4, 256) as u32;
            let maps_str = args.get("maps").and_then(|v| v.as_str()).unwrap_or("ao,curv,normal").to_lowercase();
            let want_thick = args.get("thickness").and_then(|v| v.as_bool()).unwrap_or(false)
                || maps_str.contains("thickness") || maps_str.contains("thick");
            let Some(obj) = engine.state.objects.iter().find(|o| o.id == obj_id).cloned() else {
                return tool_err(format!("scene_bake_maps: object '{}' not found", obj_id));
            };
            let mut low = (*engine.get_object_mesh(&obj)).clone();
            if crate::mesh::has_degenerate_uvs(&low) {
                crate::mesh::smart_uv_unwrap(&mut low, 66.0, 0.01);
            }
            let mut low_w = low.clone();
            low_w.transform(engine.world_matrix(obj_id));
            let (high_m, high_wm) = if let Some(hid) = high_id {
                if let Some(hobj) = engine.state.objects.iter().find(|o| o.id == hid).cloned() {
                    ((*engine.get_object_mesh(&hobj)).clone(), engine.world_matrix(hid))
                } else {
                    (low.clone(), engine.world_matrix(obj_id))
                }
            } else {
                (low.clone(), engine.world_matrix(obj_id))
            };
            let mut baked = Vec::new();
            if maps_str.contains("ao") {
                let ao_rgba = crate::mesh::bake_high_to_low_ao_rgba(&low_w, &high_m, high_wm, res, samples);
                let ao_path = format!("{}_ao.png", prefix);
                let _ = write_file_auto(&ao_path, encode_png(res, res, &ao_rgba));
                baked.push(format!("BVH AO ({})", ao_path));
            }
            if maps_str.contains("curv") {
                let curv_rgba = crate::mesh::bake_curvature_rgba(&low, res);
                let curv_path = format!("{}_curvature.png", prefix);
                let _ = write_file_auto(&curv_path, encode_png(res, res, &curv_rgba));
                baked.push(format!("Curvature ({})", curv_path));
            }
            if want_thick {
                let th_rgba = crate::mesh::bake_high_to_low_thickness_rgba(&low_w, &high_m, high_wm, res, samples);
                let th_path = format!("{}_thickness.png", prefix);
                let _ = write_file_auto(&th_path, encode_png(res, res, &th_rgba));
                baked.push(format!("Thickness ({})", th_path));
            }
            if high_id.is_some() && maps_str.contains("normal") {
                let mut high_w = high_m;
                high_w.transform(high_wm);
                let nrm_rgba = crate::mesh::bake_high_to_low_normal_rgba(&low_w, &high_w, res, cage);
                let nrm_path = format!("{}_normal.png", prefix);
                let _ = write_file_auto(&nrm_path, encode_png(res, res, &nrm_rgba));
                baked.push(format!("High->Low Normal ({})", nrm_path));
            }
            tool_ok(format!("Baked {}x{} ({} spp): {}", res, res, samples, baked.join(" + ")))
        }
        "scene_audit" => {
            let autofix = args.get("autofix").and_then(|v| v.as_bool()).unwrap_or(false);
            let verbose = args.get("verbose").and_then(|v| v.as_bool())
                .unwrap_or_else(|| !args.get("summary").and_then(|v| v.as_bool()).unwrap_or(true));
            let budget_prof = args.get("budget").and_then(|v| v.as_str()).filter(|s| !s.is_empty());
            if let Some(addr) = live_addr {
                let ep = format!("/api/audit?autofix={}&verbose={}", if autofix { 1 } else { 0 }, if verbose { 1 } else { 0 });
                let method = if autofix { "POST" } else { "GET" };
                match http_call(addr, method, &ep, "application/json", None) {
                    Ok(body) => tool_ok(String::from_utf8_lossy(&body).into_owned()),
                    Err(e) => tool_err(format!("LIVE audit error: {}", e)),
                }
            } else {
                let mut rep = if autofix { engine.audit_scene_autofix_ex(verbose) } else { engine.audit_scene_ex(verbose) };
                if let Some(bp) = budget_prof {
                    rep["budget"] = engine.budget_check(bp);
                }
                tool_ok(serde_json::to_string_pretty(&rep).unwrap_or_default())
            }
        }
        "scene_anchors" => {
            let obj_filter = args.get("object").and_then(|v| v.as_str());
            if let Some(addr) = live_addr {
                let ep = match obj_filter {
                    Some(f) => format!("/api/anchors?id={}", url_encode(f)),
                    None => "/api/anchors".to_string(),
                };
                match http_call(addr, "GET", &ep, "application/json", None) {
                    Ok(body) => tool_ok(String::from_utf8_lossy(&body).into_owned()),
                    Err(e) => tool_err(format!("LIVE anchors error: {}", e)),
                }
            } else {
                tool_ok(serde_json::to_string_pretty(&engine.object_anchors_json(obj_filter)).unwrap_or_default())
            }
        }
        "scene_diff" => {
            let ref_path = args.get("ref_path").and_then(|v| v.as_str()).unwrap_or("");
            let heatmap_path = args.get("heatmap_path").and_then(|v| v.as_str());
            let Ok(ref_bytes) = fs::read(ref_path) else {
                return tool_err(format!("Cannot read ref_path '{}'", ref_path));
            };
            let Some((rw, rh, ref_rgba)) = crate::ui_maker::decode_image_rgba(&ref_bytes) else {
                return tool_err("ref_path must be a valid PNG/JPEG/WebP".into());
            };
            let cand_bytes = if let Some(rp) = args.get("render_path").and_then(|v| v.as_str()) {
                match fs::read(rp) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("Cannot read render_path '{}': {}", rp, e)),
                }
            } else if let Some(addr) = live_addr {
                let q = format!("/api/render.png?res={}&h={}", rw.clamp(64, 1024), rh.clamp(64, 1024));
                match http_call(addr, "GET", &q, "application/octet-stream", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE render error: {}", e)),
                }
            } else {
                render_png_ex(engine, rw.clamp(64, 1024), rh.clamp(64, 1024), 256, 512)
            };
            let Some((cw, ch, cand_rgba)) = crate::ui_maker::decode_image_rgba(&cand_bytes) else {
                return tool_err("Candidate image is not a valid PNG/JPEG/WebP".into());
            };
            let (rep, hmap) = crate::render::qa_diff::compare_rgba_vs_ref(
                &cand_rgba, cw, ch, &ref_rgba, rw, rh, heatmap_path.is_some(),
            );
            if let (Some(hp), Some(png)) = (heatmap_path, hmap) {
                crate::mcp_roblox::ensure_parent_dir(hp);
                let _ = fs::write(hp, png);
            }
            tool_ok(serde_json::to_string_pretty(&rep).unwrap_or_default())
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

#[allow(dead_code)]
pub(crate) fn handle_rpc_line(engine: &mut SceneEngine, live_addr: Option<&str>, trimmed: &str) -> Option<Value> {
    handle_rpc_line_with_profile(engine, live_addr, "all", trimmed)
}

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
                "2025-03-26" | "2024-11-05" | "2024-10-07" => client_ver,
                _ => "2024-11-05",
            };
            Ok(Some(json!({
                "protocolVersion": ver,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "meshforge", "version": env!("CARGO_PKG_VERSION") }
            })))
        }
        "notifications/initialized" => Ok(None),
        "ping" => Ok(Some(json!({}))),
        "tools/list" => Ok(Some(tools_list_for_profile(profile))),
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").unwrap_or(&empty_obj);
            #[cfg(feature = "web-ui")]
            let (brief, t0) = (summarize_tool_args(name, args), std::time::Instant::now());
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

pub fn run_mcp_stdio(live_addr: Option<String>, profile: Option<String>) {
    let mut engine = SceneEngine::empty();
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let eff_profile = profile.unwrap_or_else(|| "all".into());

    for line in stdin.lock().lines() {
        let Ok(raw) = line else { break };
        let trimmed = raw.trim();
        if trimmed.is_empty() { continue; }
        // Auto-detect an open Desktop Studio instance on 127.0.0.1:3131 when --live wasn't explicitly passed
        let auto_live = if live_addr.is_none() { probe_live_studio_addr() } else { None };
        let eff_live = live_addr.as_deref().or(auto_live.as_deref());
        if let Some(resp) = handle_rpc_line_with_profile(&mut engine, eff_live, &eff_profile, trimmed) {
            let _ = writeln!(stdout, "{}", resp);
            let _ = stdout.flush();
        }
    }
}
