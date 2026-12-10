// Standard Model Context Protocol (MCP) stdio JSON-RPC 2.0 server
// Bidirectional --live proxy to running AIBlend Studio HTTP server OR 100% standalone headless!

use serde_json::{json, Value};
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::OnceLock;
use std::time::Duration;

use crate::export::{export_glb, export_obj, export_stl};
use crate::game_export::{export_game_dir, export_game_zip};
use crate::pathtrace::pathtrace_png_full;
use crate::presets::list_presets;
use crate::render::{
    render_anim_gif_ex, render_anim_spritesheet_png, render_filmstrip_png, render_png_ex,
    render_png_motion_blur, render_sheet_png, render_vfx_time_sheet_png,
};
use crate::roblox_cloud::{upload_file_to_roblox, RobloxCloudConfig};
use crate::scene::{SceneEngine, AI_COMPACT_SPEC};
use crate::textures::{encode_png, generate_texture_maps, TextureRecipe};
use crate::ui_maker::{
    analyze_roblox_transform, build_roblox_studio_plugin_luau, decode_png_rgba, encode_base64,
    export_roblox_luau_with_assets, export_roblox_luau_with_cloud_upload,
    export_roblox_rbxmx_with_assets, get_ui_template, UiGridSpec,
};
use crate::vfx::{render_vfx_flipbook_maps, render_vfx_flipbook_png, vfx_template_stack};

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

fn tools_list() -> &'static Value {
    static TOOLS: OnceLock<Value> = OnceLock::new();
    TOOLS.get_or_init(|| {
        let base = json!({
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
                        "alpha": { "type": "boolean", "description": "Transparent RGBA background (supported with pathtrace=true)" },
                        "inline_image": { "type": "boolean", "description": "Also return the rendered PNG inline as a base64 MCP image block for immediate vision self-check (default false)" },
                        "motion_blur": { "type": "boolean", "description": "Enable sub-frame temporal motion blur on animated frames (default false)" },
                        "quality": { "type": "string", "description": "draft (fast AI preview) | high (1280px + 1K PBR textures) | ultra (1920px + 2K textures + 96spp path trace)" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "scene_vfx_flipbook",
                "description": "Export a layered AAA VFX stack (from scene or template: fireball|slash|portal|shockwave|lightning|aura|poison|blackhole|beam|holy_aura|ice_shatter|ground_slam) as a game-ready spritesheet/flipbook PNG atlas (with optional _normal.png and _motion.png maps).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "VFX stack id in scene or template name" },
                        "path": { "type": "string", "description": "Output PNG file path" },
                        "cols": { "type": "integer", "description": "Atlas columns (default 4)" },
                        "rows": { "type": "integer", "description": "Atlas rows (default 4)" },
                        "cell": { "type": "integer", "description": "Cell pixel size (default 128)" },
                        "maps": { "type": "boolean", "description": "Also write _normal.png and _motion.png flipbooks for lit smoke + optical-flow blending (default false)" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "scene_vfx_sheet",
                "description": "Render a 2x2 (or cols x rows) time-evolution contact sheet of the 3D scene across timeline moments in 1 PNG so AI can verify VFX timing, camera shake, particles, and lighting in one glance.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Output PNG file path" },
                        "cols": { "type": "integer", "description": "Grid columns (default 2)" },
                        "rows": { "type": "integer", "description": "Grid rows (default 2)" },
                        "cell": { "type": "integer", "description": "Per-frame cell size in px (default 320)" },
                        "inline_image": { "type": "boolean", "description": "Return inline base64 PNG image content directly (default false)" }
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
                "name": "scene_ui_grid",
                "description": "Render Figma-style Game UI PNG/GIF/SVG/HTML or complete multi-engine pack ZIP (supports template, compact UI Micro-DSL 'dsl', aspect 'format', or custom spec_json).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "template": { "type": "string", "description": "UI template: roblox_store | anime_inventory | armory_18 | armory_shop_hud | rpg_bag | sci_fi_armory | boss_hud | item_card_hero" },
                        "dsl": { "type": "string", "description": "Optional compact UI Micro-DSL string (auto-layout hstack/vstack/grid)" },
                        "theme": { "type": "string", "description": "Optional theme override: roblox_sim | anime_emerald | pixel_armory | rpg_bronze | cyber_hud | tactical_dark | pastel_arcade | clean_pro" },
                        "format": { "type": "string", "description": "Optional aspect format: desktop_16_9 | hd_720 | mobile_portrait | mobile_landscape | tablet_4_3 | square_card | steam_capsule | roblox_thumb" },
                        "spec_json": { "type": "string", "description": "Optional full UiGridSpec JSON string for custom Figma-style UIs" },
                        "path": { "type": "string", "description": "Output .png, .svg, .html, .gif, or .zip file path" },
                        "cols": { "type": "integer", "description": "Optional column count override" },
                        "cell": { "type": "integer", "description": "Optional card pixel size (default 224)" },
                        "inline_image": { "type": "boolean", "description": "Also return PNG inline for instant visual QA (default false)" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "roblox_ui_export",
                "description": "Zero-slop Roblox UI exporter: generates responsive animated ScreenGui (.luau + TweenService UIAnimator), optionally uploads all 3D icons via Roblox Open Cloud API (ROBLOX_API_KEY + ROBLOX_CREATOR_ID) to inject live rbxassetid:// URLs, and pushes live to Roblox Studio Plugin Auto-Sync when --live is active.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "template": { "type": "string", "description": "UI template: roblox_store | anime_inventory | armory_shop_hud | boss_hud | rpg_bag | item_card_hero" },
                        "spec_json": { "type": "string", "description": "Optional custom UiGridSpec JSON" },
                        "out_luau": { "type": "string", "description": "Output transformed .luau path (default roblox_import.luau)" },
                        "out_rbxmx": { "type": "string", "description": "Optional drag-and-drop .rbxmx ScreenGui output path (with nested hierarchy + UIAnimator)" },
                        "out_plugin": { "type": "string", "description": "Optional path to also write MeshForgeUIImporter.luau Roblox Studio Live-Sync Plugin" },
                        "upload_assets": { "type": "boolean", "description": "Upload 3D icons to Roblox Open Cloud API and embed live rbxassetid:// URLs (default false)" },
                        "creator_id": { "type": "string", "description": "Optional Roblox userId/groupId (defaults to ROBLOX_CREATOR_ID env)" },
                        "is_group": { "type": "boolean", "description": "Use groupId instead of userId (default false)" }
                    }
                }
            },
            {
                "name": "roblox_upload_asset",
                "description": "Upload a local .png/.jpg (UI icon/decal/spritesheet) or .glb/.fbx (3D model/rig) directly to Roblox Open Cloud Assets API v1 and return its live rbxassetid://<ID> (content-hash cached).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Local file path (.png, .jpg, .glb, .fbx)" },
                        "display_name": { "type": "string", "description": "Optional Roblox asset display name" },
                        "creator_id": { "type": "string", "description": "Optional Roblox userId/groupId (defaults to ROBLOX_CREATOR_ID env)" },
                        "is_group": { "type": "boolean", "description": "Use groupId instead of userId (default false)" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "scene_spritesheet",
                "description": "Export animated clip spritesheet or 360-degree turntable PNG (transparent alpha by default).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Output PNG path" },
                        "cols": { "type": "integer", "description": "Columns (default 4)" },
                        "rows": { "type": "integer", "description": "Rows (default 2)" },
                        "cell": { "type": "integer", "description": "Cell size in px (default 192)" },
                        "alpha": { "type": "boolean", "description": "Transparent background (default true)" },
                        "turntable": { "type": "boolean", "description": "360-degree camera turntable (default false)" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "scene_gif",
                "description": "Export pure-Rust animated GIF89a loop or 360-degree turntable (adaptive Median-Cut palette + optional motion blur).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Output .gif path" },
                        "width": { "type": "integer", "description": "Width in px (default 360, max 960)" },
                        "height": { "type": "integer", "description": "Height in px (default 270, max 960)" },
                        "frames": { "type": "integer", "description": "Frame count (default 24, max 128)" },
                        "fps": { "type": "integer", "description": "Frames per second (default 18)" },
                        "turntable": { "type": "boolean", "description": "360-degree turntable orbit (default false)" },
                        "motion_blur": { "type": "boolean", "description": "Enable sub-frame temporal motion blur (default false)" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "roblox_anim_export",
                "description": "Compile the active (or named) rig animation clip into a 1-command self-contained Roblox Studio Luau Importer (auto R6/R15 Motor6D C0 retargeting, genuine AnimSaves KeyframeSequence + MeshForgeAnimPlayer) and optional standalone .rbxmx.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "clip": { "type": "string", "description": "Clip name (defaults to active timeline clip)" },
                        "target": { "type": "string", "description": "Target NPC name in Workspace (e.g. 'Noob'; empty = auto-detect)" },
                        "fps": { "type": "number", "description": "Sample FPS (default 30)" },
                        "looping": { "type": "boolean", "description": "Loop animation (default true)" },
                        "auto_play": { "type": "boolean", "description": "Install runtime MeshForgeAnimPlayer Script (default true)" },
                        "out_luau": { "type": "string", "description": "Output .luau path (default 'roblox_anim_import.luau')" },
                        "out_rbxmx": { "type": "string", "description": "Optional standalone KeyframeSequence .rbxmx output path" }
                    }
                }
            },
            {
                "name": "roblox_vfx_export",
                "description": "Compile active VFX stack or VFX template (aura|fireball|slash|portal|lightning|heal) into a 1-command self-contained Roblox Studio Multi-Layer VFX Importer (.luau).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "template": { "type": "string", "description": "Optional VFX template: aura|fireball|slash|portal|lightning|heal" },
                        "target": { "type": "string", "description": "Target NPC/Part name in Workspace (e.g. 'Noob')" },
                        "texture": { "type": "string", "description": "Optional Grid4x4 Flipbook asset id (bare ID, rbxassetid://, or decal:<id>)" },
                        "scale": { "type": "number", "description": "VFX scale multiplier (default 1.0)" },
                        "out_luau": { "type": "string", "description": "Output .luau path (default 'roblox_vfx_import.luau')" }
                    }
                }
            },
            {
                "name": "roblox_model_export",
                "description": "Compile active 3D scene or preset into a 1-command self-contained Roblox Studio 3D Model Importer (.luau with native Parts + EditableMesh + Auto-Weld + optional NPC limb equip).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "Model name in Roblox Workspace" },
                        "target": { "type": "string", "description": "Optional target NPC/Part in Workspace (e.g. 'Noob')" },
                        "attach": { "type": "string", "description": "Optional NPC limb to weld/equip onto (e.g. 'Right Arm')" },
                        "scale": { "type": "number", "description": "Scale multiplier (default 1.0)" },
                        "out_luau": { "type": "string", "description": "Output .luau path (default 'roblox_model_import.luau')" }
                    }
                }
            },
            {
                "name": "scene_filmstrip",
                "description": "Render a timestamped multi-frame animation filmstrip PNG (default 4x2 = 8 key moments with [HIT]/[FX]/[SHK] tags) for 1-shot AI animation visual QA.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Output PNG path" },
                        "cols": { "type": "integer", "description": "Columns (default 4)" },
                        "rows": { "type": "integer", "description": "Rows (default 2)" },
                        "cell": { "type": "integer", "description": "Tile size in px (default 256)" },
                        "motion_blur": { "type": "boolean", "description": "Enable sub-frame motion blur per tile (default false)" },
                        "inline_image": { "type": "boolean", "description": "Also return the filmstrip PNG inline as a base64 MCP image block (default false)" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "scene_anim_audit",
                "description": "Temporal animation quality audit across the active clip: detects foot-sliding, ground penetration, velocity spikes, dead tracks, and returns exact Micro-DSL fixes.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "samples": { "type": "integer", "description": "Number of timeline frames to audit (default 16)" }
                    }
                }
            },
            {
                "name": "scene_rig_info",
                "description": "Return exact rig bone hierarchy, rest head/tail, live world-space bone positions at current time, IK chains, springs, and bindings so the AI never guesses bone coordinates.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "rig": { "type": "string", "description": "Optional rig id or wildcard filter (omit for all rigs)" }
                    }
                }
            },
            {
                "name": "scene_audit",
                "description": "Spatial audit of the current 3D scene: detects floating objects, disconnected parts, degenerate UVs, out-of-camera objects, unbound rig parts, Roblox 20k-tri budget violations, exact per-object anchors, and optional autofix=true.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "autofix": { "type": "boolean", "description": "Automatically run ground all / cam auto hero to fix floating or out-of-view objects (default false)" }
                    }
                }
            },
            {
                "name": "scene_anchors",
                "description": "Return exact world-space top/bottom/left/right/front/back/center/size coordinates for scene objects (supports wildcard filter like 'wing_*') for zero-math-error assembly.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "object": { "type": "string", "description": "Optional object id or wildcard pattern (omit for all objects)" }
                    }
                }
            },
            {
                "name": "scene_diff",
                "description": "Compare a reference PNG against a rendered PNG (or live current scene) and return overall similarity % + per-quadrant (TL/TR/BL/BR) mismatch for 1:1 iterative AI refinement.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "ref_path": { "type": "string", "description": "Path to reference PNG image" },
                        "render_path": { "type": "string", "description": "Optional path to rendered PNG (omit to render current scene at reference resolution)" }
                    },
                    "required": ["ref_path"]
                }
            },
            {
                "name": "scene_spec",
                "description": "Return ultra-compact ~290-token MeshForge Micro-DSL syntax reference.",
                "inputSchema": { "type": "object", "properties": {} }
            }
        ]
    });
        let mut val = base;
        if let Some(arr) = val.get_mut("tools").and_then(|v| v.as_array_mut()) {
            arr.extend(crate::mcp_ui::ui_tool_schemas());
        }
        val
    })
}

fn tool_ok(text: String) -> Value {
    json!({ "content": [{ "type": "text", "text": text }] })
}

fn tool_err(text: String) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": true })
}

pub(crate) fn http_post_helper(addr: &str, endpoint: &str, content_type: &str, body: Option<&[u8]>) -> Result<Vec<u8>, String> {
    http_call(addr, "POST", endpoint, content_type, body)
}

fn call_tool(engine: &mut SceneEngine, live_addr: Option<&str>, name: &str, args: &Value) -> Value {
    if let Some(ui_res) = crate::mcp_ui::try_call_ui_tool(name, args, live_addr, http_post_helper) {
        return ui_res;
    }
    match name {
        "scene_spec" => tool_ok(AI_COMPACT_SPEC.to_string()),
        "scene_exec" => {
            let dsl = args.get("dsl").and_then(|v| v.as_str()).unwrap_or("");
            if let Some(addr) = live_addr {
                match http_call(addr, "POST", "/api/exec", "text/plain", Some(dsl.as_bytes())) {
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
                let rep = engine.exec(dsl);
                if rep.errors.is_empty() {
                    tool_ok(format!("OK ({} ops)\n{}", rep.executed, rep.summary))
                } else {
                    tool_err(format!("PARTIAL ({} ops, errors: {})\n{}", rep.executed, rep.errors.join(" | "), rep.summary))
                }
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
            let mat = args.get("material").and_then(|v| v.as_str());
            let save_prefix = args.get("save_prefix").and_then(|v| v.as_str());
            let mut msgs = Vec::new();
            if let Some(m) = mat {
                let cmd = format!("tex {} {}", m, recipe_str);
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
                msgs.push(format!("Assigned {} to mat '{}'", recipe_str, m));
            }
            if let Some(prefix) = save_prefix {
                let rec = TextureRecipe::parse(recipe_str);
                let maps = generate_texture_maps(&rec);
                let p_a = format!("{}_albedo.png", prefix);
                let p_n = format!("{}_normal.png", prefix);
                let p_r = format!("{}_roughness.png", prefix);
                for (p, buf) in [(&p_a, &maps.albedo), (&p_n, &maps.normal), (&p_r, &maps.roughness)] {
                    if let Err(e) = fs::write(p, encode_png(maps.width, maps.height, buf)) {
                        return tool_err(format!("Failed writing {}: {}", p, e));
                    }
                }
                msgs.push(format!("Saved {}, {}, {} ({}x{})", p_a, p_n, p_r, maps.width, maps.height));
            }
            if msgs.is_empty() {
                tool_ok(format!("Parsed recipe: {}", TextureRecipe::parse(recipe_str).format_compact()))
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
                    "stl" => export_stl(engine),
                    "mforge" | "aiblend" | "dsl" => engine.to_dsl().into_bytes(),
                    _ => export_glb(engine),
                }
            };
            match fs::write(path, &data) {
                Ok(_) => tool_ok(format!("Exported {} ({} bytes)", path, data.len())),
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
            } else if sheet {
                render_sheet_png(engine, w)
            } else if pt {
                pathtrace_png_full(engine, w, h, spp, min_tex, alpha)
            } else if mblur {
                render_png_motion_blur(engine, w, h, min_tex, sh_res)
            } else {
                render_png_ex(engine, w, h, min_tex, sh_res)
            };
            match fs::write(path, &png) {
                Ok(_) => {
                    let msg = format!(
                        "Rendered {} ({} bytes{}{})",
                        path,
                        png.len(),
                        if sheet { ", 4-view sheet" } else { "" },
                        if alpha { ", alpha" } else { "" }
                    );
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
            let cols = args.get("cols").and_then(|v| v.as_u64()).unwrap_or(4) as u32;
            let rows = args.get("rows").and_then(|v| v.as_u64()).unwrap_or(4) as u32;
            let cell = args.get("cell").and_then(|v| v.as_u64()).unwrap_or(128) as u32;
            let maps = args.get("maps").and_then(|v| v.as_bool()).unwrap_or(false);
            if maps && live_addr.is_none() {
                let stack = engine.state.vfx_stacks.get(name).cloned().unwrap_or_else(|| vfx_template_stack(name, name));
                let (alb, nrm, mot) = render_vfx_flipbook_maps(&stack, cols, rows, cell, stack.duration);
                let stem = path.strip_suffix(".png").unwrap_or(path);
                let p_nrm = format!("{}_normal.png", stem);
                let p_mot = format!("{}_motion.png", stem);
                if let Err(e) = fs::write(path, &alb).and_then(|_| fs::write(&p_nrm, &nrm)).and_then(|_| fs::write(&p_mot, &mot)) {
                    return tool_err(format!("Flipbook maps write error: {}", e));
                }
                return tool_ok(format!(
                    "Exported VFX flipbook suite ({}x{} @ {}px): {}, {}, {}",
                    cols, rows, cell, path, p_nrm, p_mot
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
                render_vfx_flipbook_png(&stack, cols, rows, cell, stack.duration)
            };
            match fs::write(path, &png) {
                Ok(_) => tool_ok(format!("Exported VFX flipbook {} ({}x{} @ {}px, {} bytes)", path, cols, rows, cell, png.len())),
                Err(e) => tool_err(format!("Flipbook error: {}", e)),
            }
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
            match fs::write(path, &png) {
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
            if path.to_lowercase().ends_with(".zip") {
                let bytes = if let Some(addr) = live_addr {
                    let ep = format!("/api/export/{}?name={}", url_encode(target), url_encode(name));
                    match http_call(addr, "GET", &ep, "text/plain", None) {
                        Ok(b) => b,
                        Err(e) => return tool_err(format!("LIVE game export error: {}", e)),
                    }
                } else {
                    export_game_zip(engine, target, name)
                };
                match fs::write(path, &bytes) {
                    Ok(_) => tool_ok(format!("Exported {} game pack {} ({} bytes)", target, path, bytes.len())),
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
                match export_game_dir(engine, target, name, path) {
                    Ok(n) => tool_ok(format!("Exported {} game folder {} ({} bytes)", target, path, n)),
                    Err(e) => tool_err(format!("Export error: {}", e)),
                }
            }
        }
        "roblox_ui_export" => {
            let tpl = args.get("template").and_then(|v| v.as_str()).unwrap_or("roblox_store");
            let out_luau = args.get("out_luau").and_then(|v| v.as_str()).unwrap_or("roblox_import.luau");
            let upload = args.get("upload_assets").and_then(|v| v.as_bool()).unwrap_or(false);
            let spec = if let Some(raw) = args.get("spec_json").and_then(|v| v.as_str()) {
                match serde_json::from_str::<UiGridSpec>(raw) {
                    Ok(s) => s,
                    Err(e) => return tool_err(format!("Invalid spec_json: {}", e)),
                }
            } else {
                match get_ui_template(tpl) {
                    Some(s) => s,
                    None => return tool_err(format!("Unknown UI template '{}'", tpl)),
                }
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
                let cid = args.get("creator_id").and_then(|v| v.as_str());
                let is_grp = args.get("is_group").and_then(|v| v.as_bool()).unwrap_or(false);
                let cfg = match RobloxCloudConfig::from_env_or(None, cid, is_grp) {
                    Ok(c) => c,
                    Err(e) => return tool_err(e),
                };
                match export_roblox_luau_with_cloud_upload(&spec, &cfg) {
                    Ok((code, mut map)) => {
                        for (k, v) in manual_assets { map.entry(k).or_insert(v); }
                        (code, map)
                    }
                    Err(e) => return tool_err(format!("Roblox cloud upload failed: {}", e)),
                }
            } else {
                let code = export_roblox_luau_with_assets(&spec, &manual_assets);
                (code, manual_assets)
            };
            let uploaded_count = uploaded_map.len();
            // Push asset map + UI spec to running MeshForge Studio --live server so Plugin Auto-Sync receives live icons!
            if let Some(addr) = live_addr {
                if !uploaded_map.is_empty() {
                    if let Ok(abody) = serde_json::to_vec(&uploaded_map) {
                        let _ = http_call(addr, "POST", "/api/ui/assets", "application/json", Some(&abody));
                    }
                }
                if let Ok(body) = serde_json::to_vec(&spec) {
                    let _ = http_call(addr, "POST", "/api/ui/roblox.luau", "application/json", Some(&body));
                }
            }
            if let Err(e) = fs::write(out_luau, &luau) {
                return tool_err(format!("Failed writing {}: {}", out_luau, e));
            }
            if let Some(rpath) = args.get("out_rbxmx").and_then(|v| v.as_str()) {
                let _ = fs::write(rpath, export_roblox_rbxmx_with_assets(&spec, &uploaded_map));
            }
            if let Some(ppath) = args.get("out_plugin").and_then(|v| v.as_str()) {
                let _ = fs::write(ppath, build_roblox_studio_plugin_luau());
            }
            let st = analyze_roblox_transform(&spec);
            tool_ok(format!(
                "Transformed to responsive animated Roblox UI -> {} ({} bytes, nodes={}, nested={}, depth={}, scrolls={}, anims={}, uploaded_icons={})",
                out_luau, luau.len(), st.total_nodes, st.nested_nodes, st.max_depth, st.scroll_frames, st.animated_nodes, uploaded_count
            ))
        }
        "roblox_upload_asset" => {
            let path = match args.get("path").and_then(|v| v.as_str()) {
                Some(p) => p,
                None => return tool_err("Missing required 'path'".into()),
            };
            let display_name = args.get("display_name").and_then(|v| v.as_str());
            let cid = args.get("creator_id").and_then(|v| v.as_str());
            let is_grp = args.get("is_group").and_then(|v| v.as_bool()).unwrap_or(false);
            let cfg = match RobloxCloudConfig::from_env_or(None, cid, is_grp) {
                Ok(c) => c,
                Err(e) => return tool_err(e),
            };
            match upload_file_to_roblox(&cfg, std::path::Path::new(path), display_name) {
                Ok(res) => tool_ok(format!("Uploaded {} -> {} (assetId={}, cached={})", path, res.rbx_url, res.asset_id, res.cached)),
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
            match fs::write(path, &bytes) {
                Ok(_) => tool_ok(format!("Rendered spritesheet {}x{} -> {} ({} bytes)", cols, rows, path, bytes.len())),
                Err(e) => tool_err(format!("Write error: {}", e)),
            }
        }
        "scene_gif" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("animation.gif");
            let w = args.get("width").and_then(|v| v.as_u64()).unwrap_or(360) as u32;
            let h = args.get("height").and_then(|v| v.as_u64()).unwrap_or((w as u64 * 3 / 4).max(96)) as u32;
            let frames = args.get("frames").and_then(|v| v.as_u64()).unwrap_or(24) as u32;
            let fps = args.get("fps").and_then(|v| v.as_u64()).unwrap_or(18) as u32;
            let turntable = args.get("turntable").and_then(|v| v.as_bool()).unwrap_or(false);
            let mblur = args.get("motion_blur").and_then(|v| v.as_bool()).unwrap_or(false);
            let bytes = if let Some(addr) = live_addr {
                let q = format!(
                    "/api/anim/loop.gif?res={}&h={}&frames={}&fps={}&turntable={}&motion_blur={}",
                    w, h, frames, fps, if turntable { 1 } else { 0 }, if mblur { 1 } else { 0 }
                );
                match http_call(addr, "GET", &q, "application/octet-stream", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE gif error: {}", e)),
                }
            } else {
                render_anim_gif_ex(engine, w, h, frames, fps, turntable, mblur)
            };
            match fs::write(path, &bytes) {
                Ok(_) => tool_ok(format!("Rendered GIF {}x{} ({}f{}) -> {} ({} bytes)", w, h, frames, if mblur { ", motion_blur" } else { "" }, path, bytes.len())),
                Err(e) => tool_err(format!("Write error: {}", e)),
            }
        }
        "roblox_anim_export" => {
            let clip = args.get("clip").and_then(|v| v.as_str());
            let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("");
            let fps = args.get("fps").and_then(|v| v.as_f64()).unwrap_or(30.0) as f32;
            let looping = args.get("looping").and_then(|v| v.as_bool()).unwrap_or(true);
            let auto_play = args.get("auto_play").and_then(|v| v.as_bool()).unwrap_or(true);
            let out_luau = args.get("out_luau").and_then(|v| v.as_str()).unwrap_or("roblox_anim_import.luau");
            let out_rbxmx = args.get("out_rbxmx").and_then(|v| v.as_str());
            let luau_res = if let Some(addr) = live_addr {
                let q = format!(
                    "/api/anim/roblox.luau?target={}&fps={}&loop={}&play={}{}",
                    target, fps, if looping { 1 } else { 0 }, if auto_play { 1 } else { 0 },
                    clip.map(|c| format!("&clip={}", c)).unwrap_or_default()
                );
                http_call(addr, "GET", &q, "text/plain", None)
                    .map(|b| (clip.unwrap_or("active").to_string(), String::from_utf8_lossy(&b).to_string()))
            } else {
                crate::game_export::export_scene_roblox_anim_luau(engine, clip, fps, looping, target, auto_play)
            };
            match luau_res {
                Ok((cname, luau)) => {
                    if let Err(e) = fs::write(out_luau, &luau) {
                        return tool_err(format!("Write error {}: {}", out_luau, e));
                    }
                    let mut extra = String::new();
                    if let Some(rxp) = out_rbxmx {
                        if let Ok((_, xml)) = crate::game_export::export_scene_roblox_anim_rbxmx(engine, clip, fps) {
                            let _ = fs::write(rxp, &xml);
                            extra = format!(" + {}", rxp);
                        }
                    }
                    tool_ok(format!("Exported Roblox anim '{}' -> {}{} ({} bytes)", cname, out_luau, extra, luau.len()))
                }
                Err(e) => tool_err(e),
            }
        }
        "roblox_vfx_export" => {
            let tpl = args.get("template").and_then(|v| v.as_str());
            let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("");
            let tex = args.get("texture").and_then(|v| v.as_str()).unwrap_or("");
            let scale = args.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
            let out_luau = args.get("out_luau").and_then(|v| v.as_str()).unwrap_or("roblox_vfx_import.luau");
            let (vname, luau) = if let Some(addr) = live_addr {
                let q = format!(
                    "/api/vfx/roblox.luau?target={}&texture={}&scale={}{}",
                    target, tex, scale, tpl.map(|t| format!("&template={}", t)).unwrap_or_default()
                );
                match http_call(addr, "GET", &q, "text/plain", None) {
                    Ok(b) => (tpl.unwrap_or("vfx").to_string(), String::from_utf8_lossy(&b).to_string()),
                    Err(e) => return tool_err(format!("LIVE VFX error: {}", e)),
                }
            } else {
                crate::game_export::export_scene_roblox_vfx_luau(engine, tpl, target, tex, [0.0, 4.0, 0.0], scale)
            };
            match fs::write(out_luau, &luau) {
                Ok(_) => tool_ok(format!("Exported Roblox VFX '{}' -> {} ({} bytes)", vname, out_luau, luau.len())),
                Err(e) => tool_err(format!("Write error {}: {}", out_luau, e)),
            }
        }
        "roblox_model_export" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("MeshForgeModel");
            let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("");
            let attach = args.get("attach").and_then(|v| v.as_str()).unwrap_or("");
            let scale = args.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
            let out_luau = args.get("out_luau").and_then(|v| v.as_str()).unwrap_or("roblox_model_import.luau");
            let (mname, luau) = if let Some(addr) = live_addr {
                let q = format!("/api/model/roblox.luau?name={}&target={}&attach={}&scale={}", name, target, attach, scale);
                match http_call(addr, "GET", &q, "text/plain", None) {
                    Ok(b) => (name.to_string(), String::from_utf8_lossy(&b).to_string()),
                    Err(e) => return tool_err(format!("LIVE model error: {}", e)),
                }
            } else {
                crate::game_export::export_scene_roblox_model_luau(engine, name, target, attach, [0.0, 0.5, 0.0], scale)
            };
            match fs::write(out_luau, &luau) {
                Ok(_) => tool_ok(format!("Exported Roblox 3D model '{}' -> {} ({} bytes)", mname, out_luau, luau.len())),
                Err(e) => tool_err(format!("Write error {}: {}", out_luau, e)),
            }
        }
        "scene_filmstrip" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("filmstrip.png");
            let cols = args.get("cols").and_then(|v| v.as_u64()).unwrap_or(4) as u32;
            let rows = args.get("rows").and_then(|v| v.as_u64()).unwrap_or(2) as u32;
            let cell = args.get("cell").and_then(|v| v.as_u64()).unwrap_or(256) as u32;
            let mblur = args.get("motion_blur").and_then(|v| v.as_bool()).unwrap_or(false);
            let inline_img = args.get("inline_image").and_then(|v| v.as_bool()).unwrap_or(false);
            let bytes = if let Some(addr) = live_addr {
                let q = format!("/api/anim/filmstrip.png?cols={}&rows={}&cell={}&motion_blur={}", cols, rows, cell, if mblur { 1 } else { 0 });
                match http_call(addr, "GET", &q, "application/octet-stream", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE filmstrip error: {}", e)),
                }
            } else {
                render_filmstrip_png(engine, cols, rows, cell, mblur)
            };
            match fs::write(path, &bytes) {
                Ok(_) => {
                    let msg = format!("Rendered animation filmstrip {}x{} ({}px) -> {} ({} bytes)", cols, rows, cell, path, bytes.len());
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
        "scene_anim_audit" => {
            let samples = args.get("samples").and_then(|v| v.as_u64()).unwrap_or(16) as usize;
            if let Some(addr) = live_addr {
                let ep = format!("/api/anim/audit?samples={}", samples);
                match http_call(addr, "GET", &ep, "application/json", None) {
                    Ok(body) => tool_ok(String::from_utf8_lossy(&body).into_owned()),
                    Err(e) => tool_err(format!("LIVE anim_audit error: {}", e)),
                }
            } else {
                tool_ok(serde_json::to_string_pretty(&engine.audit_animation(samples)).unwrap_or_default())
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
        "scene_audit" => {
            let autofix = args.get("autofix").and_then(|v| v.as_bool()).unwrap_or(false);
            if let Some(addr) = live_addr {
                let ep = if autofix { "/api/audit?autofix=1" } else { "/api/audit" };
                match http_call(addr, "GET", ep, "application/json", None) {
                    Ok(body) => tool_ok(String::from_utf8_lossy(&body).into_owned()),
                    Err(e) => tool_err(format!("LIVE audit error: {}", e)),
                }
            } else {
                let rep = if autofix { engine.audit_scene_autofix() } else { engine.audit_scene() };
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
            let Ok(ref_bytes) = fs::read(ref_path) else {
                return tool_err(format!("Cannot read ref_path '{}'", ref_path));
            };
            let Some((rw, rh, ref_rgba)) = decode_png_rgba(&ref_bytes) else {
                return tool_err("ref_path must be a valid 8-bit PNG".into());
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
            let Some((cw, ch, cand_rgba)) = decode_png_rgba(&cand_bytes) else {
                return tool_err("Candidate image is not a valid 8-bit PNG".into());
            };
            if rw == 0 || rh == 0 || cw == 0 || ch == 0 {
                return tool_err("Image dimensions must be non-zero".into());
            }
            let (mut sum_sq, mut q_sq, mut q_cnt) = (0.0f64, [0.0f64; 4], [0u64; 4]);
            let (hw, hh) = (rw / 2, rh / 2);
            for y in 0..rh {
                let cy = ((y as u64 * ch as u64) / rh.max(1) as u64).min(ch as u64 - 1) as usize;
                for x in 0..rw {
                    let cx = ((x as u64 * cw as u64) / rw.max(1) as u64).min(cw as u64 - 1) as usize;
                    let ri = (y as usize * rw as usize + x as usize) * 4;
                    let ci = (cy * cw as usize + cx) * 4;
                    let dr = (ref_rgba[ri] as f64 - cand_rgba[ci] as f64) / 255.0;
                    let dg = (ref_rgba[ri + 1] as f64 - cand_rgba[ci + 1] as f64) / 255.0;
                    let db = (ref_rgba[ri + 2] as f64 - cand_rgba[ci + 2] as f64) / 255.0;
                    let e2 = (dr * dr + dg * dg + db * db) / 3.0;
                    let qi = (if y >= hh { 2 } else { 0 }) + (if x >= hw { 1 } else { 0 });
                    sum_sq += e2;
                    q_sq[qi] += e2;
                    q_cnt[qi] += 1;
                }
            }
            let total = (rw as u64 * rh as u64).max(1) as f64;
            let rmse = (sum_sq / total).sqrt();
            let sim = ((1.0 - rmse) * 100.0).clamp(0.0, 100.0);
            let qrmse = |i: usize| (q_sq[i] / q_cnt[i].max(1) as f64).sqrt() * 100.0;
            let out = json!({
                "similarity_pct": (sim * 10.0).round() / 10.0,
                "rmse_pct": (rmse * 1000.0).round() / 10.0,
                "quadrant_diff_pct": {
                    "TL": (qrmse(0) * 10.0).round() / 10.0,
                    "TR": (qrmse(1) * 10.0).round() / 10.0,
                    "BL": (qrmse(2) * 10.0).round() / 10.0,
                    "BR": (qrmse(3) * 10.0).round() / 10.0
                },
                "ref_size": [rw, rh],
                "candidate_size": [cw, ch]
            });
            tool_ok(serde_json::to_string_pretty(&out).unwrap_or_default())
        }
        _ => tool_err(format!("Unknown tool '{}'", name)),
    }
}

pub(crate) fn handle_rpc_line(engine: &mut SceneEngine, live_addr: Option<&str>, trimmed: &str) -> Option<Value> {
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
        "tools/list" => Ok(Some(tools_list().clone())),
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").unwrap_or(&empty_obj);
            Ok(Some(call_tool(engine, live_addr, name, args)))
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

pub fn run_mcp_stdio(live_addr: Option<String>) {
    let mut engine = SceneEngine::empty();
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let Ok(raw) = line else { break };
        let trimmed = raw.trim();
        if trimmed.is_empty() { continue; }
        if let Some(resp) = handle_rpc_line(&mut engine, live_addr.as_deref(), trimmed) {
            let _ = writeln!(stdout, "{}", resp);
            let _ = stdout.flush();
        }
    }
}
