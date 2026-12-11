// Standard Model Context Protocol (MCP) stdio JSON-RPC 2.0 server
// Bidirectional --live proxy to running AIBlend Studio HTTP server OR 100% standalone headless!

use serde_json::{json, Value};
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::OnceLock;
use std::time::Duration;

use crate::export::{export_fbx, export_fbx_binary, export_glb, export_obj, export_stl, FbxExportOptions};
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
    render_anim_gif_opts, render_anim_spritesheet_png, render_filmstrip_png_ex, render_png_ex,
    render_png_motion_blur, render_sheet_png, render_vfx_time_sheet_png, FilmstripOptions,
    GifOptions,
};
use crate::roblox_cloud::upload_file_to_roblox;
use crate::scene::{SceneEngine, AI_COMPACT_SPEC};
use crate::textures::{encode_png, generate_pbr_from_albedo_png, generate_texture_maps, TextureRecipe};
use crate::ui_maker::{
    analyze_roblox_transform, build_roblox_studio_plugin_luau,
    decode_png_rgba, encode_base64, export_roblox_luau_with_cloud_upload_ex,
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
                "description": "Generate procedural PBR texture (albedo + normal + roughness, default 1024x1024) and assign to material or save PNGs.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "material": { "type": "string", "description": "Material id to assign texture to" },
                        "recipe": { "type": "string", "description": "Compact recipe e.g. brick:#a64432,#d6cfc2,s=4,b=0.7" },
                        "res": { "type": "integer", "description": "Output resolution in px (default 1024, range 16..2048)" },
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
                        "mode": { "type": "string", "description": "Flipbook color/alpha mode: neutral_rgba (default, #FFFFFF on transparent RGBA for Roblox ParticleEmitter) | neutral_black (#FFFFFF on #000000) | color_rgba" },
                        "style": { "type": "string", "description": "Flipbook style: default | anime_sakuga (razor-clean calligraphic strokes, hollow shockwave rings, crisp branched bolts, guaranteed 16/16 active frames)" },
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
                "description": "Export a complete multi-engine game asset pack (.zip or folder) for Godot 4, Unreal Engine 5, or Roblox Studio (20k-tri-safe Smart-UV .glb + signed_volume check + 1024x1024 SurfaceAppearance Color/Normal/Roughness/Metalness + optional --bake-ao + Grid4x4 neutral flipbook).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "engine": { "type": "string", "description": "Target engine: godot | unreal | roblox" },
                        "path": { "type": "string", "description": "Output .zip path or directory path" },
                        "name": { "type": "string", "description": "Asset base name (default: meshforge_asset)" },
                        "pbr_res": { "type": "integer", "description": "SurfaceAppearance PBR map resolution (default 1024)" },
                        "bake_ao": { "type": "boolean", "description": "Bake Ambient Occlusion into ColorMap & export Textures/*_AO.png (default false)" }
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
                "description": "100% Scale-only Roblox UI exporter (Offset=0, StrokeSizingMode.ScaledSize, UICorner Scale, Frame root, native img+9-slice, patch mode): exports the active ui_exec canvas by default (or given template/dsl/spec_json), uploads PNG/3D icons via Open Cloud when upload_assets=true, and pushes live to Studio Plugin Auto-Sync when --live is active.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "template": { "type": "string", "description": "Optional UI template (omit to export active ui_exec canvas!)" },
                        "dsl": { "type": "string", "description": "Optional UI Micro-DSL to compile directly" },
                        "spec_json": { "type": "string", "description": "Optional custom UiGridSpec JSON" },
                        "layout_mode": { "type": "string", "description": "Optional layout mode: hud | modal | prompt | surface_gui (default auto)" },
                        "mode": { "type": "string", "description": "Alias for layout_mode: hud | modal | prompt | surface_gui" },
                        "face": { "type": "string", "description": "Optional SurfaceGui face (Front | Back | Left | Right | Top | Bottom) when mode=surface_gui" },
                        "compact": { "type": "boolean", "description": "Compact single-row layout when mode=prompt (default false, auto when ObjectText empty)" },
                        "theme": { "type": "string", "description": "Optional theme override: cozy_choco | cartoon_sim | anime_jjs | horror_diegetic | ..." },
                        "patch_mode": { "type": "boolean", "description": "Non-destructive patch mode: restyle existing StarterGui ScreenGui in-place preserving existing hierarchy & controller scripts (default false)" },
                        "patch_target": { "type": "string", "description": "Optional existing ScreenGui name in StarterGui when patch_mode=true" },
                        "polaris_module": { "type": "boolean", "description": "Emit --!strict Luau ModuleScript + Component Factory ready for `polaris push` (default false)" },
                        "polaris_root": { "type": "string", "description": "Optional Polaris game root (e.g. 'games/CafeRush') to write cleanly into src/Client/UI/<Title>.luau + src/Shared/AssetIds.luau" },
                        "out_luau": { "type": "string", "description": "Output transformed .luau path (default roblox_import.luau)" },
                        "out_assets": { "type": "string", "description": "Optional path to write clean --!strict AssetIds.luau module" },
                        "out_rbxmx": { "type": "string", "description": "Optional drag-and-drop .rbxmx ScreenGui output path (100% Scale-only)" },
                        "out_plugin": { "type": "string", "description": "Optional path to also write MeshForgeUIImporter.luau Roblox Studio Live-Sync Plugin" },
                        "upload_assets": { "type": "boolean", "description": "Upload img PNGs and 3D icons to Roblox Open Cloud API and embed live rbxassetid:// URLs (default false)" },
                        "api_key": { "type": "string", "description": "Optional Roblox Open Cloud API key (auto-loads from env / .env ROBLOX_API_KEY)" },
                        "env_path": { "type": "string", "description": "Optional explicit .env file path containing ROBLOX_API_KEY & ROBLOX_USER_ID/ROBLOX_CREATOR_ID" },
                        "creator_id": { "type": "string", "description": "Optional Roblox userId/groupId (defaults to ROBLOX_CREATOR_ID / ROBLOX_USER_ID in env or .env)" },
                        "is_group": { "type": "boolean", "description": "Use groupId instead of userId (default false)" }
                    }
                }
            },
            {
                "name": "roblox_upload_asset",
                "description": "Upload a local .png/.jpg/.webp (UI icon/decal/spritesheet) or .glb/.fbx (3D model/rig) directly to Roblox Open Cloud Assets API v1, return its live rbxassetid://<ID> (content-hash cached), and optionally safely merge into src/Shared/AssetIds.luau.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Local file path (.png, .jpg, .webp, .glb, .fbx)" },
                        "display_name": { "type": "string", "description": "Optional Roblox asset display name" },
                        "asset_key": { "type": "string", "description": "Optional key name to upsert into AssetIds.luau (defaults to display_name or file stem)" },
                        "out_assets": { "type": "string", "description": "Optional AssetIds.luau path to safely merge this uploaded asset into" },
                        "polaris_root": { "type": "string", "description": "Optional Polaris project root (safely merges into src/Shared/AssetIds.luau without clobbering existing keys)" },
                        "api_key": { "type": "string", "description": "Optional Roblox Open Cloud API key (auto-loads from env / .env ROBLOX_API_KEY)" },
                        "env_path": { "type": "string", "description": "Optional explicit .env file path containing ROBLOX_API_KEY & ROBLOX_USER_ID/ROBLOX_CREATOR_ID" },
                        "creator_id": { "type": "string", "description": "Optional Roblox userId/groupId (defaults to ROBLOX_CREATOR_ID / ROBLOX_USER_ID in env or .env)" },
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
                "description": "Export pure-Rust animated GIF89a (24-30fps) synced with VFX, cam_shake, cam_fov, real impact_frame B&W/invert flash, bloom, auto-framing camera, and dark VFX backdrop.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Output .gif path" },
                        "width": { "type": "integer", "description": "Width in px (default 360, max 960)" },
                        "height": { "type": "integer", "description": "Height in px (default 270, max 960)" },
                        "frames": { "type": "integer", "description": "Frame count (default 24, max 128)" },
                        "fps": { "type": "integer", "description": "Frames per second (default 24, max 30)" },
                        "turntable": { "type": "boolean", "description": "360-degree turntable orbit (default false)" },
                        "motion_blur": { "type": "boolean", "description": "Enable sub-frame temporal motion blur (default false)" },
                        "camera": { "type": "string", "description": "Auto-framing camera mode: current | hero_3q | side | front | auto_bounds" },
                        "bg": { "type": "string", "description": "Optional backdrop hex (e.g. '#0a0b10') or env preset ('vfx', 'studio', 'cyber'); defaults to dark VFX backdrop when VFX present" },
                        "grid": { "type": "boolean", "description": "Overlay 2-stud reference grid at y=0 (default false)" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "roblox_anim_export",
                "description": "Compile active/named rig animation (or imported reference/video poses_json) into Roblox Luau Importer or Polaris --!strict module supporting R6/R15 Motor6D + Skinned Mesh Bone.Transform, real CubicInOut/Elastic/Constant easing, and direct ReplicatedStorage.Animations export.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "clip": { "type": "string", "description": "Clip name (defaults to active timeline clip)" },
                        "target": { "type": "string", "description": "Target NPC/Skinned Model name in Workspace (empty = auto-detect)" },
                        "dest": { "type": "string", "description": "Destination: 'npc' (default, AnimSaves) | 'replicated' (direct ReplicatedStorage.<dest_folder> without manual selection)" },
                        "dest_folder": { "type": "string", "description": "Custom ReplicatedStorage folder/path when dest='replicated' (default 'Animations', e.g. 'AnimationSources' or 'Shared.AnimationSources')" },
                        "rig_type": { "type": "string", "description": "Optional rig type override: auto | r6 | r15 (embeds static R6_C0_ROT / R15_C0_ROT fallback when dest='replicated')" },
                        "ease": { "type": "string", "description": "Default easing curve: cubic_in_out | elastic | constant | linear" },
                        "poses_json": { "type": "string", "description": "Optional keyframe pose JSON array/object to import & activate in scene before exporting. Exact schema: [{\"t\":0.0,\"ease\":\"cubic_in_out\",\"bones\":{\"Torso\":[0,15,0],\"Right Arm\":[-90,0,0]},\"pos\":{\"Torso\":[0,0.1,0]},\"events\":[{\"name\":\"Hit\",\"value\":\"1\"}]}] (accepts 'time'|'t', 'bones'|'poses', 'marker'|'markers'|'events'; returns error if 0 animated bones)" },
                        "clips_batch": { "type": "array", "description": "Batch export N clips in 1 unified installer Luau script (ReplicatedStorage.<dest_folder> + optional ServerStorage.Animations): [{\"name\":\"Slash1\",\"looping\":false,\"fps\":30,\"rig_type\":\"r6\",\"poses_json\":[...]}]" },
                        "out_bundle_luau": { "type": "string", "description": "Output path for unified batch animation bundle .luau installer (used with clips_batch, defaults to out_luau)" },
                        "mirror_server_storage": { "type": "boolean", "description": "When using clips_batch, also clone every KeyframeSequence into ServerStorage.<mirror_folder> (default true)" },
                        "mirror_folder": { "type": "string", "description": "ServerStorage subfolder for batch clones (default 'Animations')" },
                        "polaris_module": { "type": "boolean", "description": "Emit --!strict Luau ModuleScript ready for `polaris push` (default false)" },
                        "polaris_root": { "type": "string", "description": "Optional Polaris project root (writes src/Shared/Animations/<Clip>.luau)" },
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
                "description": "Compile active VFX stack or VFX template into Roblox Studio Multi-Layer VFX (.luau) OR Hybrid Polaris VfxPack.Play(name, cframe, scale) module (75% native Particle/Beam/Trail/Sparks/Shake + 25% light accent meshes with SurfaceAppearance Transparency, zero stock .dds).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "template": { "type": "string", "description": "Optional VFX template: aura|fireball|slash|portal|lightning|heal|ice|ground_slam|blackhole|shockwave|anime_tendrils|spatial_tear|black_flash" },
                        "templates": { "type": "array", "items": { "type": "string" }, "description": "1-click batch list of VFX templates (e.g. [\"blackhole\",\"shockwave\",\"lightning\",\"portal\",\"black_flash\"]) -> generates all 4x4 PNG flipbooks + optional Open Cloud upload + VfxPack.luau + AssetIds.luau merge in 1 call" },
                        "out_dir": { "type": "string", "description": "Output directory for batch 4x4 flipbook PNGs (used with templates)" },
                        "out_assets": { "type": "string", "description": "Optional AssetIds.luau path to safely merge uploaded VFX texture IDs into (defaults to <polaris_root>/src/Shared/AssetIds.luau)" },
                        "target": { "type": "string", "description": "Target NPC/Part name in Workspace (e.g. 'Noob')" },
                        "texture": { "type": "string", "description": "Optional Grid4x4 Flipbook asset id (bare ID, rbxassetid://, or decal:<id>)" },
                        "textures": { "type": "object", "description": "Optional per-effect external flipbook asset map for VfxPack.Play (e.g. {\"fireball\": \"rbxassetid://...\"})" },
                        "accent_meshes": { "type": "object", "description": "Optional light accent mesh map for VfxPack.Play (vfx_arc, vfx_ring, vfx_dome -> rbxassetid://...)" },
                        "polaris_module": { "type": "boolean", "description": "Emit --!strict Polaris VfxPack.Play(name, cframe, scale) module (default false)" },
                        "polaris_root": { "type": "string", "description": "Optional Polaris project root (writes src/Shared/VfxPack.luau)" },
                        "upload_assets": { "type": "boolean", "description": "Auto-generate & upload neutral 4x4 flipbook via Roblox Open Cloud API when texture is omitted (default false)" },
                        "from_timeline": { "type": "boolean", "description": "Compile the REAL active scene timeline (R6/R15 clip + events + animated vfx_beam/vfx_trail/vfx_lightning/vfx_orb/emitters) 1:1 into a Polaris --!strict Skill.Play module (default false)" },
                        "name": { "type": "string", "description": "Skill name when from_timeline=true (defaults to active clip name)" },
                        "style": { "type": "string", "description": "Flipbook style: default | anime_sakuga (16/16 active frames, clean anime linework)" },
                        "flipbook_mode": { "type": "string", "description": "Flipbook output format: neutral_rgba (default) | neutral_black | color_rgba" },
                        "out_flipbook": { "type": "string", "description": "Optional path to save generated neutral 4x4 flipbook PNG" },
                        "scale": { "type": "number", "description": "VFX scale multiplier (default 1.0)" },
                        "out_luau": { "type": "string", "description": "Output .luau path (default 'roblox_vfx_import.luau')" },
                        "api_key": { "type": "string", "description": "Optional Roblox Open Cloud API key (auto-loads from env / .env ROBLOX_API_KEY)" },
                        "env_path": { "type": "string", "description": "Optional explicit .env file path" },
                        "creator_id": { "type": "string", "description": "Optional Roblox userId/groupId (defaults to ROBLOX_CREATOR_ID / ROBLOX_USER_ID in env or .env)" },
                        "is_group": { "type": "boolean", "description": "Use groupId instead of userId" }
                    }
                }
            },
            {
                "name": "roblox_skill_export",
                "description": "1:1 Timeline -> Roblox Polaris --!strict Skill Compiler (`Skill.Play(character, originCF, targetPos, opts)`): compressed R6/R15 keyframes (<250 lines, optional split_data), auto HRP->feet ground parity (origin_mode), direct live bone Attachments, full easings (quad_in/expo_out/back_out/step), cam_fov Tween, sfx markers, impact_frame, and vfx_beam/vfx_ribbon/vfx_trail/vfx_lightning/vfx_orb/vfx_ring/vfx_burst.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "Skill module name (defaults to active clip name or 'Skill')" },
                        "polaris_module": { "type": "boolean", "description": "Emit --!strict Luau ModuleScript returning Skill (default true)" },
                        "polaris_root": { "type": "string", "description": "Optional Polaris project root (writes src/Shared/Skills/<Name>.luau)" },
                        "out_luau": { "type": "string", "description": "Output .luau path (default 'roblox_skill.luau')" },
                        "fps": { "type": "number", "description": "Animation sample FPS with <0.5deg deduplication (default 20)" },
                        "split_data": { "type": "boolean", "description": "Split static timeline/keyframe tables into sibling <Name>Data.luau required by runtime (default false)" },
                        "origin_mode": { "type": "string", "description": "Default origin mode in Skill.Play: 'hrp' (default, auto-subtracts HRP/2 + HipHeight so y=0 lands at feet) | 'feet'" },
                        "textures": { "type": "object", "description": "Optional map of object/emitter id or img:path -> rbxassetid://..." },
                        "meshes": { "type": "object", "description": "Optional map of vfx_mesh_* id -> rbxassetid://..." },
                        "export_vfx_meshes": { "type": "boolean", "description": "Export lightweight (<400 tris) Binary FBX 7.4 files alongside skill for vfx_mesh_slash/vfx_vortex_cone/vfx_dome/vfx_mesh (default false)" },
                        "upload_meshes": { "type": "boolean", "description": "Auto-upload exported VFX FBX meshes via Open Cloud and embed rbxassetid:// (default false)" },
                        "api_key": { "type": "string", "description": "Optional Roblox Open Cloud API key" },
                        "env_path": { "type": "string", "description": "Optional .env path" },
                        "creator_id": { "type": "string", "description": "Optional Roblox userId/groupId" },
                        "is_group": { "type": "boolean", "description": "Use groupId instead of userId" }
                    }
                }
            },
            {
                "name": "roblox_model_export",
                "description": "Export AAA Roblox 3D model: writes Roblox-validated .fbx + .glb (outward normals + Smart UV pack), connects pbr_from_albedo / procedural 1024px SurfaceAppearance PBR maps, optional Open Cloud upload + safe AssetIds.luau merge, persistent MeshPart + SurfaceAppearance Luau/Polaris assembler, and optional Blender 5.2 bridge .py.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "Model name in Roblox Workspace" },
                        "target": { "type": "string", "description": "Optional target NPC/Part in Workspace" },
                        "attach": { "type": "string", "description": "Optional NPC limb to weld/equip onto (e.g. 'Right Arm')" },
                        "scale": { "type": "number", "description": "Scale multiplier (default 1.0)" },
                        "mesh_id": { "type": "string", "description": "Optional pre-uploaded Mesh/Model rbxassetid://..." },
                        "color_map": { "type": "string", "description": "Optional SurfaceAppearance ColorMap rbxassetid://..." },
                        "normal_map": { "type": "string", "description": "Optional SurfaceAppearance NormalMap rbxassetid://..." },
                        "roughness_map": { "type": "string", "description": "Optional SurfaceAppearance RoughnessMap rbxassetid://..." },
                        "metalness_map": { "type": "string", "description": "Optional SurfaceAppearance MetalnessMap rbxassetid://..." },
                        "alpha_mode": { "type": "string", "description": "SurfaceAppearance AlphaMode: Overlay (default) | Transparency" },
                        "pbr_prefix": { "type": "string", "description": "Optional prefix from pbr_from_albedo (<prefix>_Color/_Normal/_Roughness/_Metalness.png) to auto-upload and wire into SurfaceAppearance" },
                        "upload_mesh": { "type": "boolean", "description": "Upload exported Binary FBX 7.4 via Roblox Open Cloud Assets API v1 (SHA-256 cached) and embed live rbxassetid://" },
                        "merge_meshes": { "type": "boolean", "description": "Merge all non-reference scene meshes into 1 unified MeshPart in Binary FBX 7.4 with Transform Apply + axis_forward=-Z / axis_up=Y (default true)" },
                        "roblox_axes": { "type": "boolean", "description": "Bake MeshForge (+Z front) -> Roblox (-Z front, +Y up) orientation into Binary FBX 7.4 (default true)" },
                        "models_batch": { "type": "array", "description": "Batch export N models in 1 call: [{\"name\":\"Helm\",\"dsl\":\"...\",\"merge_meshes\":true,\"out_fbx\":\"...\"}]" },
                        "out_dir": { "type": "string", "description": "Output directory when using models_batch" },
                        "upload_textures": { "type": "boolean", "description": "Upload pbr_prefix maps (if provided) or generate & upload 1024x1024 Color/Normal/Roughness/Metalness PBR maps for SurfaceAppearance" },
                        "polaris_module": { "type": "boolean", "description": "Emit --!strict Luau ModuleScript (AssetBuilder.Spawn + ApplyPBR) ready for `polaris push` (default false)" },
                        "polaris_root": { "type": "string", "description": "Optional Polaris project root (writes src/Shared/Models/<Name>.luau + safely merges src/Shared/AssetIds.luau)" },
                        "out_assets": { "type": "string", "description": "Optional AssetIds.luau path to safely merge model/PBR asset IDs into" },
                        "legacy_editable_mesh": { "type": "boolean", "description": "Force legacy EditableMesh script instead of persistent MeshPart+SurfaceAppearance (default false)" },
                        "out_luau": { "type": "string", "description": "Output .luau path (default 'roblox_model_import.luau')" },
                        "out_glb": { "type": "string", "description": "Output Roblox-validated .glb path (defaults to <out_luau_stem>.glb)" },
                        "out_fbx": { "type": "string", "description": "Output Binary FBX 7.4 path for Roblox Open Cloud v1 / Studio Import-3D (defaults to <out_luau_stem>.fbx)" },
                        "out_blender_py": { "type": "string", "description": "Optional MeshForge -> Blender 5.2 refinement/bake bridge script path (.py)" },
                        "api_key": { "type": "string", "description": "Optional Roblox Open Cloud API key (auto-loads from env / .env ROBLOX_API_KEY)" },
                        "env_path": { "type": "string", "description": "Optional explicit .env file path" },
                        "creator_id": { "type": "string", "description": "Optional Roblox userId/groupId (defaults to ROBLOX_CREATOR_ID / ROBLOX_USER_ID in env or .env)" },
                        "is_group": { "type": "boolean", "description": "Use groupId instead of userId" }
                    }
                }
            },
            {
                "name": "pbr_from_albedo",
                "description": "Auto-PBR from 1 seamless Nano Banana PNG: generates Color (with optional baked 3D mesh UV AO), NormalMap (Sobel), RoughnessMap, and AO PNGs in <0.2s.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "albedo_path": { "type": "string", "description": "Input seamless 1024px PNG path (e.g. from Nano Banana)" },
                        "out_prefix": { "type": "string", "description": "Output path prefix (writes <prefix>_Color/_Normal/_Roughness/_AO.png)" },
                        "bump": { "type": "number", "description": "Sobel normal strength (default 0.75)" },
                        "rough_min": { "type": "number", "description": "Minimum roughness (default 0.25)" },
                        "rough_max": { "type": "number", "description": "Maximum roughness (default 0.88)" },
                        "bake_mesh_ao": { "type": "boolean", "description": "Bake UV-space Ambient Occlusion from the primary 3D scene mesh into AO/Color (default false)" }
                    },
                    "required": ["albedo_path", "out_prefix"]
                }
            },
            {
                "name": "scene_filmstrip",
                "description": "Render timestamped multi-frame animation/VFX filmstrip PNG (default 4x2 = 8 tiles) forcing marker & impact_frame timestamps into grid, with burn-in badges (t=0.42s [FIRE]), emissive bloom, dark VFX backdrop, auto-framing camera, dual_view (top 3/4 hero, bottom side/wide), and 2-stud y=0 grid.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Output PNG path" },
                        "cols": { "type": "integer", "description": "Columns (default 4)" },
                        "rows": { "type": "integer", "description": "Rows (default 2)" },
                        "cell": { "type": "integer", "description": "Tile size in px (default 256)" },
                        "motion_blur": { "type": "boolean", "description": "Enable sub-frame motion blur per tile (default false)" },
                        "include_markers": { "type": "boolean", "description": "Force impact_frame & marker timestamps into filmstrip cells with burn-in labels (default true)" },
                        "camera": { "type": "string", "description": "Auto-framing camera mode: current | hero_3q | side | front | auto_bounds (default 'current')" },
                        "dual_view": { "type": "boolean", "description": "Top row 3/4 hero camera + bottom row wide/side view at matching timestamps (default false)" },
                        "bg": { "type": "string", "description": "Optional backdrop hex (e.g. '#0a0b10') or env preset ('vfx', 'studio'); defaults to dark '#0a0b10' when VFX present" },
                        "grid": { "type": "boolean", "description": "Overlay 2-stud reference grid at y=0 (default false)" },
                        "ref_image": { "type": "string", "description": "Optional anime reference PNG/JPG/WebP path placed in cell 0 labeled [REF] for 1-shot visual comparison" },
                        "inline_image": { "type": "boolean", "description": "Also return the filmstrip PNG inline as a base64 MCP image block (default false)" },
                        "poses_json": { "type": "string", "description": "Optional keyframe pose JSON to import and activate in scene before rendering filmstrip" },
                        "clip": { "type": "string", "description": "Optional clip name when importing poses_json or switching active clip" },
                        "rig_type": { "type": "string", "description": "Optional rig type override for poses_json: auto | r6 | r15" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "scene_vfx_audit",
                "description": "Audit active VFX timeline & flipbooks before Roblox export: detects additive overdraw / whiteout soup, pose-vs-VFX timing desync, leaked_at_t0 (discharge VFX visible at t=0), dangling_key_target (non-existent IDs), impact_frame_sync (>0.12s or desynced), empty/dirty flipbook frames (1x1 sprites vs 4x4 flipbooks), and silhouette occlusion.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "samples": { "type": "integer", "description": "Number of timeline frames to audit (default 12)" },
                        "flipbook_paths": { "type": "array", "items": { "type": "string" }, "description": "Optional external PNG flipbook paths to inspect as NxN grids" },
                        "workspace_root": { "type": "string", "description": "Optional project root to resolve relative texture_file / img: paths" }
                    }
                }
            },
            {
                "name": "scene_save",
                "description": "Save full active MeshForge scene/skill/rig/timeline state to a persistent .mf project file so future edits take 2 lines without re-sending DSL.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Output .mf file path (e.g. 'assets/skills/GojoRed.mf')" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "scene_load",
                "description": "Load a saved .mf project file back into the active MeshForge scene (restores objects, rigs, sockets, clips, events, materials, units).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Path to saved .mf project file" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "prep_vfx",
                "description": "1-Click VFX sprite & flipbook cleaner: strips black/chroma background to clean alpha (luma_alpha|chroma), feathers cell borders to alpha=0, validates 1x1|2x2|4x4|8x8 cells, optionally uploads to Roblox Open Cloud (auto .env + Decal->ImageId), and merges into Polaris AssetIds.luau.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Input raw PNG/JPEG/WebP VFX sprite or flipbook" },
                        "out_path": { "type": "string", "description": "Optional cleaned PNG output path (defaults to <stem>_clean.png)" },
                        "grid": { "type": "string", "description": "Sprite grid: 1x1 (default) | 2x2 | 4x4 | 8x8" },
                        "mode": { "type": "string", "description": "Background removal mode: luma_alpha (default, best for neon on black) | chroma (corner flood-fill for dark-ink VFX)" },
                        "feather": { "type": "integer", "description": "Edge feather width in px per cell to guarantee 0 dirty alpha borders (default 2)" },
                        "upload": { "type": "boolean", "description": "Upload cleaned PNG via Roblox Open Cloud and resolve ImageId (default false)" },
                        "name": { "type": "string", "description": "Asset key name for Open Cloud & AssetIds.luau (defaults to file stem)" },
                        "polaris_root": { "type": "string", "description": "Optional Polaris project root (merges into src/Shared/AssetIds.luau)" },
                        "out_assets": { "type": "string", "description": "Optional explicit AssetIds.luau path" },
                        "api_key": { "type": "string", "description": "Optional Open Cloud API key (auto-loads from .env)" },
                        "env_path": { "type": "string", "description": "Optional explicit .env path" },
                        "creator_id": { "type": "string", "description": "Optional Roblox userId/groupId" },
                        "is_group": { "type": "boolean", "description": "Use groupId instead of userId" }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "scene_anim_audit",
                "description": "Temporal animation quality audit across the active clip (or provided poses_json): detects foot-sliding, ground penetration, velocity spikes, dead tracks, and returns exact Micro-DSL fixes.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "samples": { "type": "integer", "description": "Number of timeline frames to audit (default 16)" },
                        "poses_json": { "type": "string", "description": "Optional keyframe pose JSON to import & activate before auditing" },
                        "clip": { "type": "string", "description": "Optional clip name when importing poses_json or switching active clip" },
                        "rig_type": { "type": "string", "description": "Optional rig type override for poses_json: auto | r6 | r15" }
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
                "description": "Spatial audit of the current 3D scene (compact summary by default: totals, bounds_global, bad_uvs, floating, inverted_winding, ref_fit offsets; pass verbose=true for per-object anchors).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "autofix": { "type": "boolean", "description": "Automatically run fix_winding / uv:smart / ground all / cam auto hero (default false)" },
                        "summary": { "type": "boolean", "description": "Compact summary mode omitting per-object anchor list (default true)" },
                        "verbose": { "type": "boolean", "description": "Include full per-object bounds & anchors array (default false)" }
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
                for (p, buf) in [(&p_a, &maps.albedo), (&p_n, &maps.normal), (&p_r, &maps.roughness)] {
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
            match write_file_auto(path, &png) {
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
            match write_file_auto(out_luau, &luau) {
                Ok(_) => tool_ok(format!(
                    "Exported 1:1 Roblox Skill '{}' -> {}{} ({} lines, {} bytes, dur={:.2}s, fps={:.0}, origin={}, polaris={}, objects={}, emitters={})",
                    sname, out_luau, extra, luau.lines().count(), luau.len(), engine.state.timeline.duration,
                    fps, origin_mode, polaris, engine.state.objects.len(), engine.state.emitters.len()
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
            let use_custom = used_local_poses || camera != "current" || dual_view || bg.is_some() || grid || !include_markers || ref_image.is_some();
            let bytes = if let Some(addr) = live_addr.filter(|_| !use_custom) {
                let q = format!("/api/anim/filmstrip.png?cols={}&rows={}&cell={}&motion_blur={}", cols, rows, cell, if mblur { 1 } else { 0 });
                match http_call(addr, "GET", &q, "application/octet-stream", None) {
                    Ok(b) => b,
                    Err(e) => return tool_err(format!("LIVE filmstrip error: {}", e)),
                }
            } else {
                render_filmstrip_png_ex(engine, &FilmstripOptions {
                    cols, rows, cell, motion_blur: mblur, include_markers,
                    camera: camera.clone(), dual_view, bg, grid, ref_image,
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
            let fb_paths: Vec<String> = args.get("flipbook_paths")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            let ws_root = args.get("workspace_root").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());
            if let Some(addr) = live_addr.filter(|_| fb_paths.is_empty() && ws_root.is_none()) {
                let ep = format!("/api/vfx/audit?samples={}", samples);
                match http_call(addr, "GET", &ep, "application/json", None) {
                    Ok(body) => tool_ok(String::from_utf8_lossy(&body).into_owned()),
                    Err(e) => tool_err(format!("LIVE vfx_audit error: {}", e)),
                }
            } else {
                tool_ok(serde_json::to_string_pretty(&engine.audit_vfx_ex(samples, &fb_paths, ws_root)).unwrap_or_default())
            }
        }
        "scene_save" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("scene.mf");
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
            match engine.load_project_file(path) {
                Ok(()) => tool_ok(format!(
                    "Loaded MeshForge project <- {} (objects={}, clips={}, rigs={}, active_clip='{}', units={})",
                    path, engine.state.objects.len(), engine.state.clips.len(), engine.state.rigs.len(),
                    engine.state.timeline.active_clip, engine.state.units
                )),
                Err(e) => tool_err(e),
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
            let verbose = args.get("verbose").and_then(|v| v.as_bool())
                .unwrap_or_else(|| !args.get("summary").and_then(|v| v.as_bool()).unwrap_or(true));
            if let Some(addr) = live_addr {
                let ep = format!("/api/audit?autofix={}&verbose={}", if autofix { 1 } else { 0 }, if verbose { 1 } else { 0 });
                let method = if autofix { "POST" } else { "GET" };
                match http_call(addr, method, &ep, "application/json", None) {
                    Ok(body) => tool_ok(String::from_utf8_lossy(&body).into_owned()),
                    Err(e) => tool_err(format!("LIVE audit error: {}", e)),
                }
            } else {
                let rep = if autofix { engine.audit_scene_autofix_ex(verbose) } else { engine.audit_scene_ex(verbose) };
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
