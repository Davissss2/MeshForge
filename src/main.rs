#![cfg_attr(all(windows, not(test), feature = "web-ui"), windows_subsystem = "windows")]
#![recursion_limit = "256"]

mod anim;
mod curve;
mod export;
mod game_export;
mod lod;
mod math;
mod mcp;
mod mcp_roblox;
mod mcp_ui;
mod mesh;
mod particles;
mod pathtrace;
mod pool;
mod presets;
mod render;
mod rig;
mod roblox_cloud;
mod scene;
mod sdf;
#[cfg(feature = "web-ui")]
mod server;
mod textures;
mod ui_maker;
mod vfx;

use std::env;
use std::fs;
use std::process;

use export::{export_fbx, export_glb, export_obj, export_stl, export_vox};
use game_export::{export_game_dir_ex, export_game_zip_ex, GameExportOptions};
use pathtrace::pathtrace_png_full;
use presets::list_presets;
use render::{
    compute_render_qa_json, render_anim_gif_ex, render_anim_spritesheet_png, render_aov_png,
    render_png_ex, render_png_motion_blur, render_qa_sheet_png, render_rgba_with_cam_ex,
    render_sheet_png, AovMode,
};
use scene::{compact_spec_topic, SceneEngine};
use textures::{encode_png, generate_texture_maps, TextureRecipe};
use vfx::{render_vfx_flipbook_png_masked, vfx_template_stack, FlipbookMask, FlipbookMode, FlipbookStyle};

fn print_help() {
    println!(
        r#"MeshForge 0.5 - Ultra-lightweight Headless 3D Studio & PBR Engine for AI Agents
Single binary: CSG Booleans + AI Layout + Headless CLI + MCP + Software PBR Renderer + Embedded WebGL2 UI

USAGE:
  meshforge                                 Launch Desktop Studio window (default port 3131)
  meshforge ui [--port 3131] [--no-open]    Start Studio HTTP/SSE server (+ optional app window)
  meshforge exec "<dsl>" [-i in.mforge|in.mf] [-o out.glb|obj|stl|png|mforge] [--res 512] [--quality draft|high|ultra] [--sheet] [--qa-sheet] [--aov wire|normal|depth|uv|albedo|rough|clay|winding|overdraw|id|skeleton] [--qa-json] [--pathtrace] [--samples 32]
                                            Headless one-shot 3D model build & export (up to 4K + 2K textures)
  meshforge query <ray|clearance|contacts|bones|stats|lint> [args...] [-i in.mforge | --dsl "<dsl>"]
                                            Programmatic JSON spatial/pose/collision introspection for AI (<2ms, 0 vision tokens)
  meshforge lint "<dsl>" [-i in.mforge]     Dry-run validate Micro-DSL syntax & stats as JSON without mutating state
  meshforge batch <jobs.json>               Run headless JSON batch manifest (3D/render/AOV/QA/game-export/UI) in 1 process
  meshforge tex "<recipe>" [--res 1024] -o prefix
                                            Headless procedural PBR texture set up to 2048px (_albedo/_normal/_roughness.png)
  meshforge vfx <template|in.mforge> [-o flipbook.png] [--stack id] [--cols 4] [--rows 4] [--res 128] [--dur 2.0]
                                            Export AAA layered VFX spritesheet / flipbook atlas PNG
  meshforge vfx-fluid <fire|smoke|explosion|plasma> -o <prefix> [--res 64] [--cols 4] [--rows 4] [--cell 128]
                                            Export 2D Stable Fluids flipbook maps (_albedo/_normal/_motion.png)
  meshforge ui-grid [template|spec.json] [-o out.png] [--svg out.svg] [--html out.html] [--gif anim.gif] [--roblox import.luau] [--roblox-plugin plugin.luau] [--theme roblox_sim|anime_emerald|...] [--format mobile_portrait|desktop_16_9|...] [--cols 6] [--cell 224] [--zip pack.zip] [--audit]
  meshforge ui-dsl "<dsl>" [-i in.json] [-o out.png|svg|html|gif|zip] [--format mobile_portrait|...] [--audit]
  meshforge ui-spec                         Print compact UI Micro-DSL syntax reference for LLMs
  meshforge roblox-push <template|spec.json|file.png|file.glb> [--out import.luau] [--api-key KEY] [--creator-id ID] [--group]
                                            Headless Figma-style Game UI composer & icon pack exporter (armory_18|armory_shop_hud|rpg_bag|sci_fi_armory|boss_hud|item_card_hero)
  meshforge roblox-anim [-i in.mforge | --preset roblox_r6 | --dsl "<dsl>"] [--anim dance|combo|slash|walk|run|jump|wave] [--clip name] [--target Noob] [--fps 30] [--loop 1] [-o anim_import.luau|-] [--rbxmx anim.rbxmx] [--filmstrip preview.png] [--gif preview.gif]
                                            1-command Roblox Studio R6/R15 Animation Importer (.luau KeyframeSequence + live Player + optional visual QA filmstrip/GIF)
  meshforge roblox-vfx [aura|fireball|slash|portal|lightning|heal | -i in.mforge] [--target Noob] [--texture rbxassetid://...|decal:123] [--scale 1.0] [--flipbook out.png] [-o vfx_import.luau|-]
                                            1-command Roblox Studio Multi-Layer VFX Importer (Grid4x4 Flipbook + VelocityParallel Sparks + Orbiting Beams + PointLight)
  meshforge roblox-model [--preset sword | -i in.mforge | --dsl "<dsl>"] [--name RunicSword] [--target Noob] [--attach "Right Arm"] [--scale 1.0] [--preview out.png] [-o model_import.luau|-]
                                            1-command Roblox Studio 3D Model Importer (Native Parts + EditableMesh + Auto-Weld + Optional NPC Equip)
  meshforge roblox-plugin [-o MeshForgeStudioBridge.luau]
                                            Export unified 4-in-1 Roblox Studio Bridge Plugin (UI + Anim + VFX + 3D Models + Live Auto-Sync)
  meshforge spritesheet [-i in.mforge | --preset hero_rig] [-o sheet.png] [--cols 4] [--rows 2] [--cell 192] [--opaque] [--turntable]
                                            Export animated clip spritesheet or 360-degree turntable PNG (alpha transparent by default)
  meshforge gif [-i in.mforge | --preset hero_rig] [-o loop.gif] [--res 360] [--frames 20] [--fps 15] [--turntable]
                                            Export pure-Rust animated GIF89a loop or 360 turntable (0 external deps)
  meshforge export-game <godot|unreal|unity|roblox> [-i in.mforge|in.mf | --preset hero_rig] -o <pack.zip|out_dir> [--name asset]
                                            Export complete game-engine bundle (.glb + LODs + shaders/HLSL/C#/Luau/rbxmx + ORM + flipbooks)
  meshforge render [-i in.mforge|in.mf] -o out.png [--time 0.5] [--res 512] [--quality draft|high|ultra] [--sheet] [--qa-sheet] [--aov mode] [--qa-json] [--pathtrace] [--samples 32]
                                            Headless GGX rasterizer or BVH Monte Carlo Path Tracer (--pathtrace)
  meshforge mcp [--profile core|roblox|ui|all] [--live 127.0.0.1:3131]
                                            Run MCP JSON-RPC 2.0 stdio server (profile-filtered tools + optional --live sync)
  meshforge presets                         List built-in parametric 3D presets
  meshforge spec                            Print compact ~290-token Micro-DSL spec for LLMs"#
    );
}

fn quality_settings(quality: &str, res_opt: Option<u32>, pt_flag: bool, spp_opt: Option<u32>) -> (u32, bool, u32, u32, usize) {
    // returns (width, pathtrace, samples, min_tex_res, shadow_res)
    match quality.to_lowercase().as_str() {
        "ultra" | "4k" | "prod" => (
            res_opt.unwrap_or(1920),
            true,
            spp_opt.unwrap_or(96),
            2048,
            2048,
        ),
        "high" | "hd" => (
            res_opt.unwrap_or(1280),
            pt_flag,
            spp_opt.unwrap_or(56),
            1024,
            1536,
        ),
        _ => (
            res_opt.unwrap_or(512),
            pt_flag,
            spp_opt.unwrap_or(32),
            256,
            768,
        ),
    }
}

fn compute_scene_qa_json(engine: &SceneEngine, w: u32, h: u32, min_tex: u32, sh_res: usize) -> String {
    let mut snap = engine.snapshot_for_read();
    let (eye, tgt, fov, roll) = snap.resolved_camera_full_at(snap.state.timeline.time);
    snap.state.camera.roll = roll;
    let rgba = render_rgba_with_cam_ex(&snap, w, h, eye, tgt, fov, true, min_tex, sh_res);
    compute_render_qa_json(&rgba, w, h)
}

fn export_by_ext(
    engine: &SceneEngine,
    out_path: &str,
    res: u32,
    h_opt: Option<u32>,
    sheet: bool,
    qa_sheet: bool,
    aov_mode: Option<AovMode>,
    pathtrace: bool,
    samples: u32,
    min_tex_res: u32,
    shadow_res: usize,
    alpha: bool,
) -> Result<usize, String> {
    let ext = std::path::Path::new(out_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("glb")
        .to_lowercase();
    let res = res.clamp(64, 3840);
    let h = h_opt.unwrap_or(res * 3 / 4).max(64).clamp(64, 2160);
    mcp_roblox::ensure_parent_dir(out_path);
    match ext.as_str() {
        "obj" => {
            let s = export_obj(engine);
            let n = s.len();
            fs::write(out_path, s).map_err(|e| e.to_string())?;
            Ok(n)
        }
        "fbx" => {
            let s = export_fbx(engine);
            let n = s.len();
            fs::write(out_path, s).map_err(|e| e.to_string())?;
            Ok(n)
        }
        "stl" => {
            let b = export_stl(engine);
            let n = b.len();
            fs::write(out_path, b).map_err(|e| e.to_string())?;
            Ok(n)
        }
        "png" => {
            let b = if qa_sheet {
                render_qa_sheet_png(engine, res, h)
            } else if let Some(mode) = aov_mode {
                render_aov_png(engine, res, h, mode)
            } else if sheet {
                render_sheet_png(engine, res)
            } else if pathtrace {
                pathtrace_png_full(engine, res, h, samples, min_tex_res, alpha)
            } else {
                render_png_ex(engine, res, h, min_tex_res, shadow_res)
            };
            let n = b.len();
            fs::write(out_path, b).map_err(|e| e.to_string())?;
            Ok(n)
        }
        "vox" => {
            let b = export_vox(engine, 0.05);
            let n = b.len();
            fs::write(out_path, b).map_err(|e| e.to_string())?;
            Ok(n)
        }
        "mforge" | "aiblend" | "dsl" => {
            let s = engine.to_dsl();
            let n = s.len();
            fs::write(out_path, s).map_err(|e| e.to_string())?;
            Ok(n)
        }
        _ => {
            let b = export_glb(engine);
            let n = b.len();
            fs::write(out_path, b).map_err(|e| e.to_string())?;
            Ok(n)
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    #[cfg(feature = "web-ui")]
    let default_cmd = "ui";
    #[cfg(not(feature = "web-ui"))]
    let default_cmd = "help";
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or(default_cmd);

    // Windows: GUI subsystem prevents black CMD window on double-click (web-ui builds only);
    // attach parent console cleanly when invoked with CLI commands from a terminal.
    #[cfg(all(windows, not(test), feature = "web-ui"))]
    if args.len() > 1 && cmd != "ui" {
        extern "system" {
            fn AttachConsole(dw_process_id: u32) -> i32;
        }
        unsafe {
            let _ = AttachConsole(0xFFFF_FFFF);
        }
    }

    match cmd {
        "-h" | "--help" | "help" => print_help(),
        "spec" => {
            use std::io::Write;
            let topic = args.get(2).map(|s| s.as_str()).unwrap_or("core");
            let _ = writeln!(std::io::stdout(), "{}", compact_spec_topic(topic));
        }
        "qa-diff" | "qa_diff" => {
            if args.len() < 4 {
                eprintln!("usage: meshforge qa-diff <render.png> <ref.png> [--heatmap diff.png]");
                process::exit(1);
            }
            let cur_p = &args[2];
            let ref_p = &args[3];
            let mut hmap: Option<String> = None;
            let mut i = 4;
            while i < args.len() {
                if matches!(args[i].as_str(), "--heatmap" | "-hmap" | "-o") {
                    i += 1;
                    hmap = args.get(i).cloned();
                }
                i += 1;
            }
            match render::qa_diff::compare_image_files(cur_p, ref_p, hmap.as_deref()) {
                Ok(rep) => println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default()),
                Err(e) => {
                    eprintln!("qa-diff error: {}", e);
                    process::exit(1);
                }
            }
        }
        "presets" => {
            use std::io::Write;
            let mut out = std::io::stdout().lock();
            for (name, desc) in list_presets() {
                if writeln!(out, "{:<12} {}", name, desc).is_err() { break; }
            }
        }
        "ui" => {
            #[cfg(not(feature = "web-ui"))]
            {
                eprintln!("MeshForge built in headless-only mode (rebuild with `--features web-ui` to enable HTTP Studio UI).");
                process::exit(1);
            }
            #[cfg(feature = "web-ui")]
            {
                let mut port = 3131u16;
                let mut open_app = true;
                let mut in_file: Option<String> = None;
                let mut i = 2;
                while i < args.len() {
                    match args[i].as_str() {
                        "--port" | "-p" => { i += 1; if let Some(p) = args.get(i) { port = p.parse().unwrap_or(3131); } }
                        "--no-open" => open_app = false,
                        "-i" => { i += 1; in_file = args.get(i).cloned(); }
                        _ => {}
                    }
                    i += 1;
                }
                let mut engine = SceneEngine::default();
                if let Some(path) = in_file {
                    engine = SceneEngine::empty();
                    if let Err(e) = engine.load_input_file(&path) {
                        eprintln!("{}", e);
                        process::exit(1);
                    }
                }
                if let Err(e) = server::run_server(port, engine, open_app) {
                    eprintln!("Server error: {}", e);
                    process::exit(1);
                }
            }
        }
        "exec" => {
            let mut dsl_parts: Vec<String> = Vec::new();
            let mut in_file: Option<String> = None;
            let mut out_files: Vec<String> = Vec::new();
            let mut res_opt: Option<u32> = None;
            let mut h_opt: Option<u32> = None;
            let mut square = false;
            let mut quality = "draft".to_string();
            let mut sheet = false;
            let mut qa_sheet = false;
            let mut qa_json = false;
            let mut aov_str: Option<String> = None;
            let mut pt = false;
            let mut spp_opt: Option<u32> = None;
            let mut time_opt: Option<f32> = None;
            let mut alpha = false;
            let mut strict = false;
            let mut critique = false;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_file = args.get(i).cloned(); }
                    "-o" => { i += 1; if let Some(o) = args.get(i) { out_files.push(o.clone()); } }
                    "--res" => { i += 1; if let Some(r) = args.get(i) { res_opt = r.parse().ok(); } }
                    "--height" | "--h" => { i += 1; if let Some(hv) = args.get(i) { h_opt = hv.parse().ok(); } }
                    "--square" | "--1x1" => square = true,
                    "--quality" | "-q" => { i += 1; if let Some(q) = args.get(i) { quality = q.clone(); } }
                    "--sheet" => sheet = true,
                    "--qa-sheet" | "--qasheet" => qa_sheet = true,
                    "--qa-json" | "--qajson" => qa_json = true,
                    "--strict" => strict = true,
                    "--critique" | "--craft" => critique = true,
                    "--aov" => { i += 1; aov_str = args.get(i).cloned(); }
                    "--pathtrace" | "--pt" | "--cycles" => pt = true,
                    "--alpha" | "--transparent" => alpha = true,
                    "--samples" | "--spp" => { i += 1; if let Some(s) = args.get(i) { spp_opt = s.parse().ok(); } }
                    "--time" | "-t" => { i += 1; if let Some(tv) = args.get(i) { time_opt = tv.parse().ok(); } }
                    other => dsl_parts.push(other.to_string()),
                }
                i += 1;
            }
            let aov_mode = match aov_str.as_deref() {
                Some(s) => match AovMode::parse(s) {
                    Some(m) => Some(m),
                    None => { eprintln!("Unknown --aov mode '{}' (use wire|normal|depth|uv|albedo|rough|clay|winding|overdraw)", s); process::exit(1); }
                },
                None => None,
            };
            let (res, use_pt, samples, min_tex, sh_res) = quality_settings(&quality, res_opt, pt || alpha, spp_opt);
            let mut engine = SceneEngine::empty();
            let mut had_dsl_errors = false;
            if let Some(path) = in_file {
                match engine.load_input_file(&path) {
                    Ok(rep) => {
                        if !rep.errors.is_empty() {
                            eprintln!("Errors: {}", rep.errors.join(" | "));
                            had_dsl_errors = true;
                        }
                    }
                    Err(e) => { eprintln!("{}", e); process::exit(1); }
                }
            }
            let script = dsl_parts.join(" ");
            if !script.is_empty() {
                let rep = if strict { engine.exec_atomic(&script) } else { engine.exec(&script) };
                if !rep.errors.is_empty() {
                    eprintln!("Errors: {}", rep.errors.join(" | "));
                    had_dsl_errors = true;
                }
            }
            if strict && !had_dsl_errors {
                let inv = engine.query_invariants_json("all");
                if !inv["ok"].as_bool().unwrap_or(true) {
                    eprintln!("Strict watertight check failed: {}", serde_json::to_string(&inv).unwrap_or_default());
                    process::exit(3);
                }
            }
            if had_dsl_errors {
                process::exit(1);
            }
            if let Some(t) = time_opt {
                engine.state.timeline.time = t.max(0.0);
            }
            println!("{}", engine.summarize());
            if critique {
                let craft = engine.craft_lint_json();
                if craft["issue_count"].as_u64().unwrap_or(0) > 0 {
                    println!("CRITIQUE {}", serde_json::to_string(&craft).unwrap_or_default());
                }
            }
            let eff_h = if square { Some(res) } else { h_opt };
            for out in out_files {
                match export_by_ext(&engine, &out, res, eff_h, sheet, qa_sheet, aov_mode, use_pt, samples, min_tex, sh_res, alpha) {
                    Ok(n) => println!("EXPORTED {} ({} bytes)", out, n),
                    Err(e) => { eprintln!("Export {} failed: {}", out, e); process::exit(1); }
                }
            }
            if qa_json {
                let qw = res.clamp(64, 3840);
                let qh = eff_h.unwrap_or(qw * 3 / 4).max(64).clamp(64, 2160);
                println!("{}", compute_scene_qa_json(&engine, qw, qh, min_tex, sh_res));
            }
        }
        "batch" => {
            let Some(manifest_path) = args.get(2) else {
                eprintln!("usage: meshforge batch <jobs.json>");
                process::exit(1);
            };
            let raw = fs::read_to_string(manifest_path).unwrap_or_else(|e| {
                eprintln!("Failed reading batch manifest {}: {}", manifest_path, e);
                process::exit(1);
            });
            let root: serde_json::Value = serde_json::from_str(&raw).unwrap_or_else(|e| {
                eprintln!("Invalid JSON in {}: {}", manifest_path, e);
                process::exit(1);
            });
            let jobs = root.as_array()
                .or_else(|| root.get("jobs").and_then(|v| v.as_array()))
                .unwrap_or_else(|| {
                    eprintln!("Batch manifest must be a JSON array or {{\"jobs\": [...]}}");
                    process::exit(1);
                });
            let mut ok_count = 0usize;
            let mut fail_count = 0usize;
            for (ji, job) in jobs.iter().enumerate() {
                let label = job.get("name").and_then(|v| v.as_str()).map(|s| s.to_string())
                    .unwrap_or_else(|| format!("job_{}", ji));
                // UI batch job
                if job.get("ui_grid").is_some() || job.get("ui_dsl").is_some() {
                    let mut spec = if let Some(udsl) = job.get("ui_dsl").and_then(|v| v.as_str()) {
                        ui_maker::build_ui_from_dsl(udsl).0
                    } else {
                        let tpl = job.get("ui_grid").and_then(|v| v.as_str()).unwrap_or("armory_18");
                        match ui_maker::get_ui_template(tpl) {
                            Some(s) => s,
                            None => { eprintln!("[{}] FAIL: unknown ui_grid '{}'", label, tpl); fail_count += 1; continue; }
                        }
                    };
                    if let Some(th) = job.get("theme").and_then(|v| v.as_str()).and_then(ui_maker::UiTheme::by_name) { spec.theme = th; }
                    if let Some(fmt) = job.get("format").and_then(|v| v.as_str()) { spec.apply_format(fmt); }
                    let out = job.get("out").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| format!("{}.png", label));
                    mcp_roblox::ensure_parent_dir(&out);
                    let bytes = if out.to_lowercase().ends_with(".zip") { ui_maker::export_ui_pack_zip(&spec) }
                        else if out.to_lowercase().ends_with(".svg") { ui_maker::export_ui_svg(&spec).into_bytes() }
                        else if out.to_lowercase().ends_with(".html") { ui_maker::export_ui_html(&spec).into_bytes() }
                        else { ui_maker::render_ui_grid_png(&spec) };
                    match fs::write(&out, &bytes) {
                        Ok(_) => { println!("[{}] OK UI -> {} ({} bytes)", label, out, bytes.len()); ok_count += 1; }
                        Err(e) => { eprintln!("[{}] FAIL writing {}: {}", label, out, e); fail_count += 1; }
                    }
                    continue;
                }
                // 3D scene job
                let mut eng = SceneEngine::empty();
                let mut job_err: Option<String> = None;
                if let Some(inp) = job.get("input").and_then(|v| v.as_str()) {
                    match eng.load_input_file(inp) {
                        Ok(rep) if !rep.errors.is_empty() => job_err = Some(rep.errors.join(" | ")),
                        Err(e) => job_err = Some(e),
                        _ => {}
                    }
                }
                if job_err.is_none() {
                    if let Some(dsl) = job.get("dsl").and_then(|v| v.as_str()) {
                        let rep = eng.exec(dsl);
                        if !rep.errors.is_empty() { job_err = Some(rep.errors.join(" | ")); }
                    }
                }
                if let Some(e) = job_err {
                    eprintln!("[{}] FAIL DSL: {}", label, e);
                    fail_count += 1;
                    continue;
                }
                if let Some(t) = job.get("time").and_then(|v| v.as_f64()) {
                    eng.state.timeline.time = (t as f32).max(0.0);
                }
                if let Some(bp) = job.get("budget").and_then(|v| v.as_str()) {
                    let brep = eng.budget_check(bp);
                    if !brep["ok"].as_bool().unwrap_or(false) {
                        eprintln!("[{}] FAIL budget({}): {}", label, bp, brep["violations"]);
                        fail_count += 1;
                        continue;
                    }
                }
                let quality = job.get("quality").and_then(|v| v.as_str()).unwrap_or("draft");
                let res_opt = job.get("res").and_then(|v| v.as_u64()).map(|v| v as u32);
                let h_opt = job.get("height").and_then(|v| v.as_u64()).map(|v| v as u32);
                let pt = job.get("pathtrace").and_then(|v| v.as_bool()).unwrap_or(false);
                let alpha = job.get("alpha").and_then(|v| v.as_bool()).unwrap_or(false);
                let sheet = job.get("sheet").and_then(|v| v.as_bool()).unwrap_or(false);
                let qa_sheet = job.get("qa_sheet").and_then(|v| v.as_bool()).unwrap_or(false);
                let qa_json = job.get("qa_json").and_then(|v| v.as_bool()).unwrap_or(false);
                let spp_opt = job.get("samples").and_then(|v| v.as_u64()).map(|v| v as u32);
                let aov_mode = match job.get("aov").and_then(|v| v.as_str()) {
                    Some(s) => match AovMode::parse(s) {
                        Some(m) => Some(m),
                        None => { eprintln!("[{}] FAIL unknown aov '{}'", label, s); fail_count += 1; continue; }
                    },
                    None => None,
                };
                let (res, use_pt, samples, min_tex, sh_res) = quality_settings(quality, res_opt, pt || alpha, spp_opt);
                if let Some(gtarget) = job.get("export_game").and_then(|v| v.as_str()) {
                    let out = job.get("out").and_then(|v| v.as_str()).map(|s| s.to_string())
                        .unwrap_or_else(|| format!("{}_{}.zip", label, gtarget));
                    let aname = job.get("game_name").and_then(|v| v.as_str()).unwrap_or(&label);
                    let gopts = GameExportOptions {
                        pbr_res: job.get("pbr_res").and_then(|v| v.as_u64()).unwrap_or(1024).clamp(256, 2048) as u32,
                        bake_ao: job.get("bake_ao").and_then(|v| v.as_bool()).unwrap_or(false),
                    };
                    mcp_roblox::ensure_parent_dir(&out);
                    let r = if out.to_lowercase().ends_with(".zip") {
                        let b = export_game_zip_ex(&eng, gtarget, aname, &gopts);
                        fs::write(&out, &b).map(|_| b.len()).map_err(|e| e.to_string())
                    } else {
                        export_game_dir_ex(&eng, gtarget, aname, &out, &gopts)
                    };
                    match r {
                        Ok(n) => { println!("[{}] OK GAME({}) -> {} ({} bytes)", label, gtarget, out, n); ok_count += 1; }
                        Err(e) => { eprintln!("[{}] FAIL GAME: {}", label, e); fail_count += 1; }
                    }
                    continue;
                }
                if let Some(out) = job.get("out").and_then(|v| v.as_str()) {
                    match export_by_ext(&eng, out, res, h_opt, sheet, qa_sheet, aov_mode, use_pt, samples, min_tex, sh_res, alpha) {
                        Ok(n) => {
                            println!("[{}] OK -> {} ({} bytes)", label, out, n);
                            ok_count += 1;
                        }
                        Err(e) => { eprintln!("[{}] FAIL export {}: {}", label, out, e); fail_count += 1; continue; }
                    }
                } else {
                    println!("[{}] OK (no output file)", label);
                    ok_count += 1;
                }
                if qa_json {
                    let qw = res.clamp(64, 3840);
                    let qh = h_opt.unwrap_or(qw * 3 / 4).max(64).clamp(64, 2160);
                    println!("[{}] QA {}", label, compute_scene_qa_json(&eng, qw, qh, min_tex, sh_res));
                }
            }
            println!("BATCH DONE: {}/{} succeeded", ok_count, jobs.len());
            if fail_count > 0 {
                process::exit(1);
            }
        }
        "tex" => {
            let recipe_str = args.get(2).map(|s| s.as_str()).unwrap_or("brick:#a64432,#d6cfc2,s=4,b=0.7");
            let mut prefix = "texture".to_string();
            let mut res_override: Option<u32> = None;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "-o" => { i += 1; if let Some(p) = args.get(i) { prefix = p.clone(); } }
                    "--res" => { i += 1; if let Some(r) = args.get(i) { res_override = r.parse().ok(); } }
                    _ => {}
                }
                i += 1;
            }
            let mut rec = TextureRecipe::parse(recipe_str);
            if let Some(r) = res_override { rec.res = r.clamp(32, 2048); }
            let maps = generate_texture_maps(&rec);
            let p_a = format!("{}_albedo.png", prefix);
            let p_n = format!("{}_normal.png", prefix);
            let p_r = format!("{}_roughness.png", prefix);
            if let Some(parent) = std::path::Path::new(&p_a).parent() {
                if !parent.as_os_str().is_empty() { let _ = fs::create_dir_all(parent); }
            }
            let rough_rgba = maps.roughness_rgba_bytes();
            for (p, buf) in [(&p_a, &maps.albedo), (&p_n, &maps.normal), (&p_r, &rough_rgba)] {
                if let Err(e) = fs::write(p, encode_png(maps.width, maps.height, buf)) {
                    eprintln!("Failed writing {}: {}", p, e);
                    process::exit(1);
                }
            }
            println!("GENERATED {}x{} -> {}, {}, {}", maps.width, maps.height, p_a, p_n, p_r);
        }
        "vfx" => {
            let src = args.get(2).map(|s| s.as_str()).unwrap_or("fireball");
            let mut out_file = "vfx_flipbook.png".to_string();
            let mut stack_name: Option<String> = None;
            let mut cols = 4u32;
            let mut rows = 4u32;
            let mut cell_res = 128u32;
            let mut dur_opt: Option<f32> = None;
            let mut mask_mode = FlipbookMask::Radial;
            let mut fb_mode = FlipbookMode::NeutralRgba;
            let mut fb_style = FlipbookStyle::Default;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "-o" => { i += 1; if let Some(o) = args.get(i) { out_file = o.clone(); } }
                    "--stack" => { i += 1; stack_name = args.get(i).cloned(); }
                    "--cols" => { i += 1; if let Some(v) = args.get(i) { cols = v.parse().unwrap_or(4); } }
                    "--rows" => { i += 1; if let Some(v) = args.get(i) { rows = v.parse().unwrap_or(4); } }
                    "--res" => { i += 1; if let Some(v) = args.get(i) { cell_res = v.parse().unwrap_or(128); } }
                    "--dur" => { i += 1; if let Some(v) = args.get(i) { dur_opt = v.parse().ok(); } }
                    "--mask" => { i += 1; if let Some(v) = args.get(i) { mask_mode = FlipbookMask::parse(v); } }
                    "--mode" => { i += 1; if let Some(v) = args.get(i) { fb_mode = FlipbookMode::parse(v); } }
                    "--style" => { i += 1; if let Some(v) = args.get(i) { fb_style = FlipbookStyle::parse(v); } }
                    _ => {}
                }
                i += 1;
            }
            let stack = if std::path::Path::new(src).exists() {
                let mut eng = SceneEngine::empty();
                let dsl = match fs::read_to_string(src) {
                    Ok(s) => s,
                    Err(e) => { eprintln!("Failed reading {}: {}", src, e); process::exit(1); }
                };
                eng.exec(&dsl);
                if let Some(ref sn) = stack_name {
                    eng.state.vfx_stacks.get(sn).cloned().unwrap_or_else(|| vfx_template_stack("fireball", sn))
                } else {
                    eng.state.vfx_stacks.values().next().cloned().unwrap_or_else(|| vfx_template_stack("fireball", "fx"))
                }
            } else {
                vfx_template_stack(src, src)
            };
            let dur = dur_opt.unwrap_or(stack.duration);
            let png = render_vfx_flipbook_png_masked(&stack, cols, rows, cell_res, dur, fb_mode, fb_style, mask_mode);
            if let Err(e) = fs::write(&out_file, &png) {
                eprintln!("Failed writing {}: {}", out_file, e);
                process::exit(1);
            }
            println!("EXPORTED VFX FLIPBOOK {} ({}x{} cells @ {}px, {} bytes)", out_file, cols, rows, cell_res, png.len());
        }
        "vfx-fluid" | "vfx_fluid" => {
            let mut preset = "fire".to_string();
            let mut prefix = "fluid".to_string();
            let mut grid_res = 64usize;
            let mut cols = 4u32;
            let mut rows = 4u32;
            let mut cell = 128u32;
            let mut i = 2;
            if let Some(arg2) = args.get(2) {
                if !arg2.starts_with('-') {
                    preset = arg2.clone();
                    i = 3;
                }
            }
            while i < args.len() {
                match args[i].as_str() {
                    "-o" | "--out" => { i += 1; if let Some(p) = args.get(i) { prefix = p.clone(); } }
                    "--res" | "--grid" => { i += 1; if let Some(v) = args.get(i) { grid_res = v.parse().unwrap_or(64); } }
                    "--cols" => { i += 1; if let Some(v) = args.get(i) { cols = v.parse().unwrap_or(4); } }
                    "--rows" => { i += 1; if let Some(v) = args.get(i) { rows = v.parse().unwrap_or(4); } }
                    "--cell" => { i += 1; if let Some(v) = args.get(i) { cell = v.parse().unwrap_or(128); } }
                    _ => {}
                }
                i += 1;
            }
            grid_res = grid_res.clamp(32, 96);
            cols = cols.clamp(1, 16);
            rows = rows.clamp(1, 16);
            cell = cell.clamp(16, 512);
            let (alb, nrm, mot) = vfx::fluid::render_fluid_flipbook_maps(&preset, grid_res, cols, rows, cell);
            let stem = prefix.strip_suffix(".png").unwrap_or(&prefix);
            let p_a = format!("{}_albedo.png", stem);
            let p_n = format!("{}_normal.png", stem);
            let p_m = format!("{}_motion.png", stem);
            mcp_roblox::ensure_parent_dir(&p_a);
            for (p, bytes) in [(&p_a, &alb), (&p_n, &nrm), (&p_m, &mot)] {
                if let Err(e) = fs::write(p, bytes) {
                    eprintln!("Failed writing {}: {}", p, e);
                    process::exit(1);
                }
            }
            println!(
                "EXPORTED VFX FLUID '{}' ({}x{} @ {}px, grid={}) -> {}, {}, {}",
                preset, cols, rows, cell, grid_res, p_a, p_n, p_m
            );
        }
        "export-game" | "game" => {
            let target = args.get(2).map(|s| s.as_str()).unwrap_or("godot");
            let mut in_file: Option<String> = None;
            let mut preset_opt: Option<String> = None;
            let mut out_path = format!("meshforge_{}.zip", target);
            let mut asset_name = "meshforge_asset".to_string();
            let mut bake_ao = false;
            let mut pbr_res = 1024u32;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_file = args.get(i).cloned(); }
                    "--preset" | "-p" => { i += 1; preset_opt = args.get(i).cloned(); }
                    "-o" => { i += 1; if let Some(o) = args.get(i) { out_path = o.clone(); } }
                    "--name" => { i += 1; if let Some(n) = args.get(i) { asset_name = n.clone(); } }
                    "--bake-ao" => { bake_ao = true; }
                    "--pbr-res" => { i += 1; if let Some(r) = args.get(i).and_then(|s| s.parse::<u32>().ok()) { pbr_res = r.clamp(256, 2048); } }
                    _ => {}
                }
                i += 1;
            }
            let gopts = GameExportOptions { pbr_res, bake_ao };
            let mut engine = SceneEngine::default();
            if let Some(ref p) = preset_opt {
                engine = SceneEngine::empty();
                engine.exec(&format!("preset {}", p));
                if asset_name == "meshforge_asset" { asset_name = p.clone(); }
            } else if let Some(ref path) = in_file {
                engine = SceneEngine::empty();
                if let Err(e) = engine.load_input_file(path) {
                    eprintln!("{}", e);
                    process::exit(1);
                }
            }
            if out_path.to_lowercase().ends_with(".zip") {
                let bytes = export_game_zip_ex(&engine, target, &asset_name, &gopts);
                if let Err(e) = fs::write(&out_path, &bytes) {
                    eprintln!("Failed writing {}: {}", out_path, e);
                    process::exit(1);
                }
                println!("EXPORTED {} GAME PACK {} ({} bytes, pbr={}px, bake_ao={})", target.to_uppercase(), out_path, bytes.len(), pbr_res, bake_ao);
            } else {
                match export_game_dir_ex(&engine, target, &asset_name, &out_path, &gopts) {
                    Ok(n) => println!("EXPORTED {} GAME FOLDER {} ({} bytes, pbr={}px, bake_ao={})", target.to_uppercase(), out_path, n, pbr_res, bake_ao),
                    Err(e) => { eprintln!("Export failed: {}", e); process::exit(1); }
                }
            }
        }
        "render" => {
            let mut in_file: Option<String> = None;
            let mut out_file = "render.png".to_string();
            let mut res_opt: Option<u32> = None;
            let mut h_opt: Option<u32> = None;
            let mut square = false;
            let mut quality = "draft".to_string();
            let mut sheet = false;
            let mut qa_sheet = false;
            let mut qa_json = false;
            let mut aov_str: Option<String> = None;
            let mut pt = false;
            let mut spp_opt: Option<u32> = None;
            let mut time_opt: Option<f32> = None;
            let mut alpha = false;
            let mut mblur = false;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_file = args.get(i).cloned(); }
                    "-o" => { i += 1; if let Some(o) = args.get(i) { out_file = o.clone(); } }
                    "--res" => { i += 1; if let Some(r) = args.get(i) { res_opt = r.parse().ok(); } }
                    "--height" | "--h" => { i += 1; if let Some(hv) = args.get(i) { h_opt = hv.parse().ok(); } }
                    "--square" | "--1x1" => square = true,
                    "--quality" | "-q" => { i += 1; if let Some(q) = args.get(i) { quality = q.clone(); } }
                    "--sheet" => sheet = true,
                    "--qa-sheet" | "--qasheet" => qa_sheet = true,
                    "--qa-json" | "--qajson" => qa_json = true,
                    "--aov" => { i += 1; aov_str = args.get(i).cloned(); }
                    "--pathtrace" | "--pt" | "--cycles" => pt = true,
                    "--alpha" | "--transparent" => alpha = true,
                    "--motion-blur" | "--blur" => mblur = true,
                    "--samples" | "--spp" => { i += 1; if let Some(s) = args.get(i) { spp_opt = s.parse().ok(); } }
                    "--time" | "-t" => { i += 1; if let Some(tv) = args.get(i) { time_opt = tv.parse().ok(); } }
                    _ => {}
                }
                i += 1;
            }
            let aov_mode = match aov_str.as_deref() {
                Some(s) => match AovMode::parse(s) {
                    Some(m) => Some(m),
                    None => { eprintln!("Unknown --aov mode '{}'", s); process::exit(1); }
                },
                None => None,
            };
            let (res, use_pt, samples, min_tex, sh_res) = quality_settings(&quality, res_opt, pt || alpha, spp_opt);
            let res = res.clamp(64, 3840);
            let h = if square { res } else { h_opt.unwrap_or(res * 3 / 4) }.max(64).clamp(64, 2160);
            let mut engine = SceneEngine::default();
            if let Some(path) = in_file {
                engine = SceneEngine::empty();
                if let Err(e) = engine.load_input_file(&path) {
                    eprintln!("{}", e);
                    process::exit(1);
                }
            }
            if let Some(t) = time_opt {
                engine.state.timeline.time = t.max(0.0);
            }
            let png = if qa_sheet {
                render_qa_sheet_png(&engine, res, h)
            } else if let Some(mode) = aov_mode {
                render_aov_png(&engine, res, h, mode)
            } else if sheet {
                render_sheet_png(&engine, res)
            } else if use_pt {
                pathtrace_png_full(&engine, res, h, samples, min_tex, alpha)
            } else if mblur {
                render_png_motion_blur(&engine, res, h, min_tex, sh_res)
            } else {
                render_png_ex(&engine, res, h, min_tex, sh_res)
            };
            mcp_roblox::ensure_parent_dir(&out_file);
            if let Err(e) = fs::write(&out_file, &png) {
                eprintln!("Failed writing {}: {}", out_file, e);
                process::exit(1);
            }
            println!("RENDERED {} ({} bytes{})", out_file, png.len(), if qa_sheet { ", 6-panel QA sheet" } else if sheet { ", 4-view sheet" } else { "" });
            if qa_json {
                println!("{}", compute_scene_qa_json(&engine, res, h, min_tex, sh_res));
            }
        }
        "ui-spec" => {
            println!("{}", ui_maker::UI_COMPACT_SPEC);
        }
        "ui-dsl" => {
            let dsl_src = args.get(2).map(|s| s.as_str()).unwrap_or("");
            let mut in_json: Option<String> = None;
            let mut outs: Vec<String> = Vec::new();
            let mut fmt_opt: Option<String> = None;
            let mut assets_arg: Option<String> = None;
            let mut run_audit = false;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_json = args.get(i).cloned(); }
                    "-o" => { i += 1; if let Some(v) = args.get(i) { outs.push(v.clone()); } }
                    "--roblox" => { i += 1; if let Some(v) = args.get(i) { outs.push(v.clone()); } }
                    "--assets" | "--assets-json" => { i += 1; assets_arg = args.get(i).cloned(); }
                    "--format" => { i += 1; fmt_opt = args.get(i).cloned(); }
                    "--audit" => { run_audit = true; }
                    _ => {}
                }
                i += 1;
            }
            let asset_map = assets_arg.as_deref().map(ui_maker::parse_asset_map_arg).unwrap_or_default();
            let dsl_text = if std::path::Path::new(dsl_src).exists() {
                fs::read_to_string(dsl_src).unwrap_or_default()
            } else {
                dsl_src.to_string()
            };
            let mut spec = if let Some(ref ip) = in_json {
                let raw = fs::read_to_string(ip).unwrap_or_else(|e| { eprintln!("Read error {}: {}", ip, e); process::exit(1); });
                serde_json::from_str::<ui_maker::UiGridSpec>(&raw).unwrap_or_else(|e| { eprintln!("Invalid JSON: {}", e); process::exit(1); })
            } else {
                ui_maker::build_ui_from_dsl("").0
            };
            let rep = ui_maker::exec_ui_dsl(&mut spec, &dsl_text);
            if !rep.warnings.is_empty() {
                eprintln!("UI-DSL warnings: {}", rep.warnings.join(" | "));
            }
            if let Some(ref fmt) = fmt_opt { spec.apply_format(fmt); }
            if outs.is_empty() { outs.push("ui_dsl.png".into()); }
            for path in outs {
                if path == "-" {
                    print!("{}", ui_maker::export_roblox_luau_with_assets(&spec, &asset_map));
                    continue;
                }
                let low = path.to_lowercase();
                let bytes = if low.ends_with(".zip") { ui_maker::export_ui_pack_zip(&spec) }
                    else if low.ends_with(".luau") || low.ends_with(".lua") { ui_maker::export_roblox_luau_with_assets(&spec, &asset_map).into_bytes() }
                    else if low.ends_with(".rbxmx") { ui_maker::export_roblox_rbxmx_with_assets(&spec, &asset_map).into_bytes() }
                    else if low.ends_with(".gif") { ui_maker::render_ui_animated_gif(&spec, 16, 12) }
                    else if low.ends_with(".svg") { ui_maker::export_ui_svg(&spec).into_bytes() }
                    else if low.ends_with(".html") { ui_maker::export_ui_html(&spec).into_bytes() }
                    else if low.ends_with(".json") { serde_json::to_vec_pretty(&spec).unwrap_or_default() }
                    else { ui_maker::render_ui_grid_png(&spec) };
                if let Err(e) = fs::write(&path, &bytes) { eprintln!("Failed writing {}: {}", path, e); process::exit(1); }
                println!("UI-DSL {} ({} bytes, {} cmds, {} layers)", path, bytes.len(), rep.commands, spec.layers.len());
            }
            if run_audit {
                println!("{}", serde_json::to_string_pretty(&ui_maker::audit_ui_spec(&spec)).unwrap_or_default());
            }
        }
        "ui-grid" | "uimaker" => {
            let src = args.get(2).map(|s| s.as_str()).unwrap_or("armory_18");
            let mut out_png: Option<String> = None;
            let mut out_svg: Option<String> = None;
            let mut out_html: Option<String> = None;
            let mut out_zip: Option<String> = None;
            let mut out_gif: Option<String> = None;
            let mut out_luau: Option<String> = None;
            let mut out_plugin: Option<String> = None;
            let mut cols_opt: Option<u32> = None;
            let mut cell_opt: Option<u32> = None;
            let mut theme_opt: Option<String> = None;
            let mut fmt_opt: Option<String> = None;
            let mut assets_arg: Option<String> = None;
            let mut run_audit = false;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "-o" => { i += 1; out_png = args.get(i).cloned(); }
                    "--svg" => { i += 1; out_svg = args.get(i).cloned(); }
                    "--html" => { i += 1; out_html = args.get(i).cloned(); }
                    "--zip" => { i += 1; out_zip = args.get(i).cloned(); }
                    "--gif" => { i += 1; out_gif = args.get(i).cloned(); }
                    "--roblox" => { i += 1; out_luau = args.get(i).cloned(); }
                    "--roblox-plugin" => { i += 1; out_plugin = args.get(i).cloned(); }
                    "--assets" | "--assets-json" => { i += 1; assets_arg = args.get(i).cloned(); }
                    "--cols" => { i += 1; if let Some(v) = args.get(i) { cols_opt = v.parse().ok(); } }
                    "--cell" => { i += 1; if let Some(v) = args.get(i) { cell_opt = v.parse().ok(); } }
                    "--theme" => { i += 1; theme_opt = args.get(i).cloned(); }
                    "--format" => { i += 1; fmt_opt = args.get(i).cloned(); }
                    "--audit" => { run_audit = true; }
                    _ => {}
                }
                i += 1;
            }
            let asset_map = assets_arg.as_deref().map(ui_maker::parse_asset_map_arg).unwrap_or_default();
            let mut spec = if std::path::Path::new(src).exists() {
                let raw = match fs::read_to_string(src) {
                    Ok(s) => s,
                    Err(e) => { eprintln!("Failed reading {}: {}", src, e); process::exit(1); }
                };
                match serde_json::from_str::<ui_maker::UiGridSpec>(&raw) {
                    Ok(s) => s,
                    Err(e) => { eprintln!("Invalid UI spec {}: {}", src, e); process::exit(1); }
                }
            } else {
                match ui_maker::get_ui_template(src) {
                    Some(s) => s,
                    None => { eprintln!("Unknown UI template '{}'. Try: food_store, roblox_store, anime_inventory, armory_18, armory_shop_hud, rpg_bag, sci_fi_armory, boss_hud, item_card_hero", src); process::exit(1); }
                }
            };
            if let Some(c) = cols_opt { spec.cols = c.clamp(1, 12); }
            if let Some(sz) = cell_opt { spec.cell_w = sz.clamp(96, 512); spec.cell_h = sz.clamp(96, 512); }
            if let Some(ref tn) = theme_opt {
                if let Some(th) = ui_maker::UiTheme::by_name(tn) { spec.theme = th; }
            }
            if let Some(ref fmt) = fmt_opt {
                if !spec.apply_format(fmt) { eprintln!("Warning: unknown UI format '{}'", fmt); }
            }
            if out_png.is_none() && out_svg.is_none() && out_html.is_none() && out_zip.is_none() && out_gif.is_none() && out_luau.is_none() && out_plugin.is_none() {
                out_png = Some("ui_grid.png".into());
            }
            if let Some(path) = out_png {
                let png = ui_maker::render_ui_grid_png(&spec);
                if let Err(e) = fs::write(&path, &png) {
                    eprintln!("Failed writing {}: {}", path, e);
                    process::exit(1);
                }
                println!("UI-GRID {} ({} bytes, {} cards, {} layers)", path, png.len(), spec.cards.len(), spec.layers.len());
            }
            if let Some(gpath) = out_gif {
                let gif = ui_maker::render_ui_animated_gif(&spec, 16, 12);
                if let Err(e) = fs::write(&gpath, &gif) {
                    eprintln!("Failed writing {}: {}", gpath, e);
                    process::exit(1);
                }
                println!("UI-GIF {} ({} bytes)", gpath, gif.len());
            }
            if let Some(lpath) = out_luau {
                let luau = ui_maker::export_roblox_luau_with_assets(&spec, &asset_map);
                if lpath == "-" {
                    print!("{}", luau);
                } else {
                    if let Err(e) = fs::write(&lpath, luau) {
                        eprintln!("Failed writing {}: {}", lpath, e);
                        process::exit(1);
                    }
                    println!("ROBLOX-LUAU {}", lpath);
                }
            }
            if let Some(ppath) = out_plugin {
                let plug = ui_maker::build_roblox_studio_plugin_luau();
                if let Err(e) = fs::write(&ppath, plug) {
                    eprintln!("Failed writing {}: {}", ppath, e);
                    process::exit(1);
                }
                println!("ROBLOX-PLUGIN {}", ppath);
            }
            if let Some(zpath) = out_zip {
                let zip = ui_maker::export_ui_pack_zip(&spec);
                if let Err(e) = fs::write(&zpath, &zip) {
                    eprintln!("Failed writing {}: {}", zpath, e);
                    process::exit(1);
                }
                println!("UI-PACK {} ({} bytes)", zpath, zip.len());
            }
            if let Some(spath) = out_svg {
                let svg = ui_maker::export_ui_svg(&spec);
                if let Err(e) = fs::write(&spath, &svg) { eprintln!("Failed writing {}: {}", spath, e); process::exit(1); }
                println!("UI-SVG {} ({} bytes)", spath, svg.len());
            }
            if let Some(hpath) = out_html {
                let html = ui_maker::export_ui_html(&spec);
                if let Err(e) = fs::write(&hpath, &html) { eprintln!("Failed writing {}: {}", hpath, e); process::exit(1); }
                println!("UI-HTML {} ({} bytes)", hpath, html.len());
            }
            if run_audit {
                println!("{}", serde_json::to_string_pretty(&ui_maker::audit_ui_spec(&spec)).unwrap_or_default());
            }
        }
        "spritesheet" | "turntable" => {
            let mut in_file: Option<String> = None;
            let mut preset_opt: Option<String> = None;
            let mut out_png = "spritesheet.png".to_string();
            let mut cols = 4u32;
            let mut rows = 2u32;
            let mut cell = 192u32;
            let mut alpha = true;
            let mut turntable = cmd == "turntable";
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_file = args.get(i).cloned(); }
                    "--preset" => { i += 1; preset_opt = args.get(i).cloned(); }
                    "-o" => { i += 1; if let Some(v) = args.get(i) { out_png = v.clone(); } }
                    "--cols" => { i += 1; if let Some(v) = args.get(i) { cols = v.parse().unwrap_or(4); } }
                    "--rows" => { i += 1; if let Some(v) = args.get(i) { rows = v.parse().unwrap_or(2); } }
                    "--cell" => { i += 1; if let Some(v) = args.get(i) { cell = v.parse().unwrap_or(192); } }
                    "--opaque" => alpha = false,
                    "--turntable" => turntable = true,
                    _ => {}
                }
                i += 1;
            }
            let mut engine = SceneEngine::empty();
            if let Some(ref p) = in_file {
                if let Err(e) = engine.load_input_file(p) { eprintln!("{}", e); process::exit(1); }
            } else if let Some(ref pr) = preset_opt {
                engine.exec(&format!("preset {}", pr));
            } else {
                engine = SceneEngine::default();
            }
            let png = render_anim_spritesheet_png(&engine, cols, rows, cell, alpha, turntable);
            if let Err(e) = fs::write(&out_png, &png) {
                eprintln!("Failed writing {}: {}", out_png, e);
                process::exit(1);
            }
            println!("SPRITESHEET {} ({}x{} @ {}px, {} bytes)", out_png, cols, rows, cell, png.len());
        }
        "filmstrip" => {
            let mut in_file: Option<String> = None;
            let mut preset_opt: Option<String> = None;
            let mut dsl_opt: Option<String> = None;
            let mut ref_img: Option<String> = None;
            let mut out_png = "filmstrip.png".to_string();
            let mut cols = 4u32;
            let mut rows = 2u32;
            let mut cell = 256u32;
            let mut mblur = false;
            let mut dual_view = false;
            let mut camera = "current".to_string();
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_file = args.get(i).cloned(); }
                    "--preset" => { i += 1; preset_opt = args.get(i).cloned(); }
                    "--dsl" => { i += 1; dsl_opt = args.get(i).cloned(); }
                    "--ref" => { i += 1; ref_img = args.get(i).cloned(); }
                    "--cam" | "--camera" => { i += 1; if let Some(v) = args.get(i) { camera = v.clone(); } }
                    "--dual" => dual_view = true,
                    "-o" => { i += 1; if let Some(v) = args.get(i) { out_png = v.clone(); } }
                    "--cols" => { i += 1; if let Some(v) = args.get(i) { cols = v.parse().unwrap_or(4); } }
                    "--rows" => { i += 1; if let Some(v) = args.get(i) { rows = v.parse().unwrap_or(2); } }
                    "--cell" => { i += 1; if let Some(v) = args.get(i) { cell = v.parse().unwrap_or(256); } }
                    "--motion-blur" | "--blur" => mblur = true,
                    _ => {}
                }
                i += 1;
            }
            let mut engine = SceneEngine::empty();
            if let Some(ref p) = in_file {
                if let Err(e) = engine.load_input_file(p) { eprintln!("{}", e); process::exit(1); }
            } else if let Some(ref pr) = preset_opt {
                engine.exec(&format!("preset {}", pr));
            } else if dsl_opt.is_none() {
                engine = SceneEngine::default();
            }
            if let Some(ref code) = dsl_opt {
                engine.exec(code);
            }
            let png = render::render_filmstrip_png_ex(&engine, &render::FilmstripOptions {
                cols, rows, cell, motion_blur: mblur, camera, dual_view, ref_image: ref_img, include_markers: true, ..Default::default()
            });
            if let Err(e) = fs::write(&out_png, &png) {
                eprintln!("Failed writing {}: {}", out_png, e);
                process::exit(1);
            }
            println!("FILMSTRIP {} ({}x{} @ {}px, {} bytes)", out_png, cols, rows, cell, png.len());
        }
        "gif" => {
            let mut in_file: Option<String> = None;
            let mut preset_opt: Option<String> = None;
            let mut out_gif = "animation.gif".to_string();
            let mut res = 360u32;
            let mut frames = 24u32;
            let mut fps = 18u32;
            let mut turntable = false;
            let mut mblur = false;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_file = args.get(i).cloned(); }
                    "--preset" => { i += 1; preset_opt = args.get(i).cloned(); }
                    "-o" => { i += 1; if let Some(v) = args.get(i) { out_gif = v.clone(); } }
                    "--res" => { i += 1; if let Some(v) = args.get(i) { res = v.parse().unwrap_or(360); } }
                    "--frames" => { i += 1; if let Some(v) = args.get(i) { frames = v.parse().unwrap_or(24); } }
                    "--fps" => { i += 1; if let Some(v) = args.get(i) { fps = v.parse().unwrap_or(18); } }
                    "--turntable" => turntable = true,
                    "--motion-blur" | "--blur" => mblur = true,
                    _ => {}
                }
                i += 1;
            }
            let mut engine = SceneEngine::empty();
            if let Some(ref p) = in_file {
                if let Err(e) = engine.load_input_file(p) { eprintln!("{}", e); process::exit(1); }
            } else if let Some(ref pr) = preset_opt {
                engine.exec(&format!("preset {}", pr));
            } else {
                engine = SceneEngine::default();
            }
            let h = (res * 3 / 4).max(96);
            let gif = render_anim_gif_ex(&engine, res, h, frames, fps, turntable, mblur);
            if let Err(e) = fs::write(&out_gif, &gif) {
                eprintln!("Failed writing {}: {}", out_gif, e);
                process::exit(1);
            }
            println!("GIF {} ({}x{}, {}f @ {}fps{}, {} bytes)", out_gif, res, h, frames, fps, if mblur { ", blur" } else { "" }, gif.len());
        }
        "roblox-push" => {
            let target = args.get(2).map(|s| s.as_str()).unwrap_or("roblox_store");
            let mut out_luau = "roblox_import.luau".to_string();
            let mut api_key: Option<String> = None;
            let mut creator_id: Option<String> = None;
            let mut is_group = false;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "-o" | "--out" => { i += 1; if let Some(v) = args.get(i) { out_luau = v.clone(); } }
                    "--api-key" => { i += 1; api_key = args.get(i).cloned(); }
                    "--creator-id" => { i += 1; creator_id = args.get(i).cloned(); }
                    "--group" => is_group = true,
                    _ => {}
                }
                i += 1;
            }
            let cfg = match roblox_cloud::RobloxCloudConfig::from_env_or(api_key.as_deref(), creator_id.as_deref(), is_group) {
                Ok(c) => c,
                Err(e) => { eprintln!("{}", e); process::exit(1); }
            };
            let p = std::path::Path::new(target);
            let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
            if p.exists() && matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "glb" | "fbx") {
                match roblox_cloud::upload_file_to_roblox(&cfg, p, None) {
                    Ok(res) => println!("ROBLOX-UPLOAD {} -> {} (cached={})", target, res.rbx_url, res.cached),
                    Err(e) => { eprintln!("Roblox upload error: {}", e); process::exit(1); }
                }
            } else {
                let spec = if p.exists() {
                    let raw = fs::read_to_string(p).unwrap_or_else(|e| { eprintln!("{}", e); process::exit(1); });
                    serde_json::from_str::<ui_maker::UiGridSpec>(&raw).unwrap_or_else(|e| { eprintln!("{}", e); process::exit(1); })
                } else {
                    ui_maker::get_ui_template(target).unwrap_or_else(|| { eprintln!("Unknown UI template '{}'", target); process::exit(1); })
                };
                match ui_maker::export_roblox_luau_with_cloud_upload(&spec, &cfg) {
                    Ok((luau, map)) => {
                        if let Err(e) = fs::write(&out_luau, &luau) { eprintln!("{}", e); process::exit(1); }
                        println!("ROBLOX-PUSH {} ({} uploaded icons -> {})", target, map.len(), out_luau);
                    }
                    Err(e) => { eprintln!("Roblox push error: {}", e); process::exit(1); }
                }
            }
        }
        "roblox-anim" | "anim-roblox" => {
            let mut in_file: Option<String> = None;
            let mut preset_opt: Option<String> = None;
            let mut dsl_opt: Option<String> = None;
            let mut anim_opt: Option<String> = None;
            let mut clip_opt: Option<String> = None;
            let mut target_npc = String::new();
            let mut fps = 30.0f32;
            let mut looping = true;
            let mut auto_play = true;
            let mut out_luau = "roblox_anim_import.luau".to_string();
            let mut out_rbxmx: Option<String> = None;
            let mut out_filmstrip: Option<String> = None;
            let mut out_gif: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_file = args.get(i).cloned(); }
                    "--preset" | "-p" => { i += 1; preset_opt = args.get(i).cloned(); }
                    "--dsl" => { i += 1; dsl_opt = args.get(i).cloned(); }
                    "--anim" | "-a" => { i += 1; anim_opt = args.get(i).cloned(); }
                    "--clip" => { i += 1; clip_opt = args.get(i).cloned(); }
                    "--target" => { i += 1; if let Some(v) = args.get(i) { target_npc = v.clone(); } }
                    "--fps" => { i += 1; if let Some(v) = args.get(i) { fps = v.parse().unwrap_or(30.0); } }
                    "--loop" => { i += 1; if let Some(v) = args.get(i) { looping = v != "0" && !v.eq_ignore_ascii_case("false"); } }
                    "--no-play" => auto_play = false,
                    "-o" | "--out" | "--luau" => { i += 1; if let Some(v) = args.get(i) { out_luau = v.clone(); } }
                    "--rbxmx" => { i += 1; out_rbxmx = args.get(i).cloned(); }
                    "--filmstrip" | "--sheet" => { i += 1; out_filmstrip = args.get(i).cloned(); }
                    "--gif" => { i += 1; out_gif = args.get(i).cloned(); }
                    _ => {}
                }
                i += 1;
            }
            let mut engine = SceneEngine::empty();
            if let Some(ref p) = preset_opt {
                engine.exec(&format!("preset {}", p));
            } else if let Some(ref path) = in_file {
                if let Err(e) = engine.load_input_file(path) { eprintln!("{}", e); process::exit(1); }
            } else if let Some(ref d) = dsl_opt {
                engine.exec(d);
            } else {
                engine.exec("preset roblox_r6");
            }
            if let Some(ref a) = anim_opt {
                if let Some(rig_id) = engine.state.rigs.keys().next().cloned() {
                    engine.exec(&format!("anim_preset {} {}", rig_id, a));
                    if clip_opt.is_none() { clip_opt = Some(a.clone()); }
                }
            }
            if let Some(ref d) = dsl_opt {
                if preset_opt.is_some() || in_file.is_some() {
                    engine.exec(d);
                }
            }
            if let Some(ref fs_path) = out_filmstrip {
                let png = render::render_filmstrip_png(&engine, 4, 2, 256, false);
                if let Err(e) = fs::write(fs_path, &png) { eprintln!("Filmstrip write error: {}", e); process::exit(1); }
                println!("EXPORTED ANIM FILMSTRIP {} ({} bytes)", fs_path, png.len());
            }
            if let Some(ref g_path) = out_gif {
                let gif = render::render_anim_gif_ex(&engine, 360, 270, 24, 18, false, false);
                if let Err(e) = fs::write(g_path, &gif) { eprintln!("GIF write error: {}", e); process::exit(1); }
                println!("EXPORTED ANIM GIF {} ({} bytes)", g_path, gif.len());
            }
            if let Some(ref rx_path) = out_rbxmx {
                match game_export::export_scene_roblox_anim_rbxmx(&engine, clip_opt.as_deref(), fps) {
                    Ok((cname, xml)) => {
                        if let Err(e) = fs::write(rx_path, &xml) { eprintln!("RBXMX write error: {}", e); process::exit(1); }
                        println!("EXPORTED ROBLOX ANIM RBXMX {} (clip={}, {} bytes)", rx_path, cname, xml.len());
                    }
                    Err(e) => { eprintln!("{}", e); process::exit(1); }
                }
            }
            match game_export::export_scene_roblox_anim_luau(&engine, clip_opt.as_deref(), fps, looping, &target_npc, auto_play) {
                Ok((cname, luau)) => {
                    if out_luau == "-" {
                        print!("{}", luau);
                    } else {
                        if let Err(e) = fs::write(&out_luau, &luau) { eprintln!("Luau write error: {}", e); process::exit(1); }
                        println!("EXPORTED ROBLOX ANIM LUAU {} (clip={}, target='{}', {} bytes)", out_luau, cname, target_npc, luau.len());
                    }
                }
                Err(e) => { eprintln!("Roblox anim export error: {}", e); process::exit(1); }
            }
        }
        "roblox-vfx" | "vfx-roblox" => {
            let mut template_opt: Option<String> = None;
            let mut in_file: Option<String> = None;
            let mut target_npc = String::new();
            let mut texture = String::new();
            let mut scale = 1.0f32;
            let mut spawn_pos = [-6.5f32, 3.2, 0.0];
            let mut out_luau = "roblox_vfx_import.luau".to_string();
            let mut out_fb: Option<String> = None;
            let mut i = 2;
            if let Some(arg2) = args.get(2) {
                if !arg2.starts_with('-') {
                    template_opt = Some(arg2.clone());
                    i = 3;
                }
            }
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_file = args.get(i).cloned(); }
                    "--template" | "-t" => { i += 1; template_opt = args.get(i).cloned(); }
                    "--target" => { i += 1; if let Some(v) = args.get(i) { target_npc = v.clone(); } }
                    "--texture" => { i += 1; if let Some(v) = args.get(i) { texture = v.clone(); } }
                    "--scale" => { i += 1; if let Some(v) = args.get(i) { scale = v.parse().unwrap_or(1.0); } }
                    "--pos" => {
                        i += 1;
                        if let Some(v) = args.get(i) {
                            let nums: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                            if nums.len() >= 3 { spawn_pos = [nums[0], nums[1], nums[2]]; }
                        }
                    }
                    "--flipbook" => { i += 1; out_fb = args.get(i).cloned(); }
                    "-o" | "--out" | "--luau" => { i += 1; if let Some(v) = args.get(i) { out_luau = v.clone(); } }
                    _ => {}
                }
                i += 1;
            }
            let mut engine = SceneEngine::empty();
            if let Some(ref path) = in_file {
                if let Err(e) = engine.load_input_file(path) { eprintln!("{}", e); process::exit(1); }
            }
            if let Some(ref fb_path) = out_fb {
                let stack = if let Some(ref t) = template_opt {
                    vfx::vfx_template_stack(t, t)
                } else if let Some(st) = engine.state.vfx_stacks.values().next() {
                    st.clone()
                } else {
                    vfx::vfx_template_stack("aura", "aura")
                };
                let png = vfx::render_vfx_flipbook_png_styled(
                    &stack, 4, 4, 128, stack.duration,
                    vfx::FlipbookMode::NeutralRgba, vfx::FlipbookStyle::AnimeSakuga,
                );
                if let Err(e) = fs::write(fb_path, &png) { eprintln!("Flipbook write error: {}", e); process::exit(1); }
                println!("EXPORTED ROBLOX VFX FLIPBOOK {} ({} bytes)", fb_path, png.len());
            }
            let (vname, luau) = game_export::export_scene_roblox_vfx_luau(
                &engine, template_opt.as_deref(), &target_npc, &texture, spawn_pos, scale
            );
            if out_luau == "-" {
                print!("{}", luau);
            } else {
                if let Err(e) = fs::write(&out_luau, &luau) { eprintln!("Luau write error: {}", e); process::exit(1); }
                println!("EXPORTED ROBLOX VFX LUAU {} (vfx={}, target='{}', {} bytes)", out_luau, vname, target_npc, luau.len());
            }
        }
        "roblox-model" | "model-roblox" => {
            let mut in_file: Option<String> = None;
            let mut preset_opt: Option<String> = None;
            let mut dsl_opt: Option<String> = None;
            let mut model_name = String::new();
            let mut target_npc = String::new();
            let mut attach_part = String::new();
            let mut scale = 1.0f32;
            let mut spawn_pos = [6.5f32, 0.0, 0.0];
            let mut out_luau = "roblox_model_import.luau".to_string();
            let mut out_preview: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_file = args.get(i).cloned(); }
                    "--preset" | "-p" => { i += 1; preset_opt = args.get(i).cloned(); }
                    "--dsl" => { i += 1; dsl_opt = args.get(i).cloned(); }
                    "--name" => { i += 1; if let Some(v) = args.get(i) { model_name = v.clone(); } }
                    "--target" => { i += 1; if let Some(v) = args.get(i) { target_npc = v.clone(); } }
                    "--attach" => { i += 1; if let Some(v) = args.get(i) { attach_part = v.clone(); } }
                    "--scale" => { i += 1; if let Some(v) = args.get(i) { scale = v.parse().unwrap_or(1.0); } }
                    "--pos" => {
                        i += 1;
                        if let Some(v) = args.get(i) {
                            let nums: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                            if nums.len() >= 3 { spawn_pos = [nums[0], nums[1], nums[2]]; }
                        }
                    }
                    "--preview" => { i += 1; out_preview = args.get(i).cloned(); }
                    "-o" | "--out" | "--luau" => { i += 1; if let Some(v) = args.get(i) { out_luau = v.clone(); } }
                    _ => {}
                }
                i += 1;
            }
            let mut engine = SceneEngine::empty();
            if let Some(ref p) = preset_opt {
                engine.exec(&format!("preset {}", p));
                if model_name.is_empty() { model_name = p.clone(); }
            } else if let Some(ref path) = in_file {
                if let Err(e) = engine.load_input_file(path) { eprintln!("{}", e); process::exit(1); }
            } else if let Some(ref d) = dsl_opt {
                engine.exec(d);
            } else {
                engine.exec("preset sword");
                if model_name.is_empty() { model_name = "RunicSword".into(); }
            }
            if let Some(ref d) = dsl_opt {
                if preset_opt.is_some() || in_file.is_some() { engine.exec(d); }
            }
            if let Some(ref pv) = out_preview {
                let png = render::render_png(&engine, 512, 512);
                if let Err(e) = fs::write(pv, &png) { eprintln!("Preview write error: {}", e); process::exit(1); }
                println!("EXPORTED MODEL PREVIEW {} ({} bytes)", pv, png.len());
            }
            let (mname, luau) = game_export::export_scene_roblox_model_luau(
                &engine, &model_name, &target_npc, &attach_part, spawn_pos, scale
            );
            if out_luau == "-" {
                print!("{}", luau);
            } else {
                if let Err(e) = fs::write(&out_luau, &luau) { eprintln!("Luau write error: {}", e); process::exit(1); }
                println!("EXPORTED ROBLOX MODEL LUAU {} (model={}, target='{}', attach='{}', {} bytes)", out_luau, mname, target_npc, attach_part, luau.len());
            }
        }
        "roblox-plugin" => {
            let mut out_path = "docs/MeshForgeStudioBridge.lua".to_string();
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-o" | "--out" => { i += 1; if let Some(v) = args.get(i) { out_path = v.clone(); } }
                    _ => {}
                }
                i += 1;
            }
            let src = game_export::build_unified_roblox_plugin_luau();
            if out_path == "-" {
                print!("{}", src);
            } else {
                if let Err(e) = fs::write(&out_path, &src) { eprintln!("Write error: {}", e); process::exit(1); }
                println!("EXPORTED UNIFIED ROBLOX STUDIO PLUGIN {} ({} bytes)", out_path, src.len());
            }
        }
        "query" => {
            let kind = args.get(2).map(|s| s.as_str()).unwrap_or("");
            if kind.is_empty() {
                eprintln!("Usage: meshforge query <ray|clearance|contacts|bones|stats|lint> [args...] [-i scene.mforge | --dsl \"...\"]");
                process::exit(1);
            }
            let mut in_file: Option<String> = None;
            let mut dsl_opt: Option<String> = None;
            let mut q_args: Vec<String> = Vec::new();
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_file = args.get(i).cloned(); }
                    "--dsl" => { i += 1; dsl_opt = args.get(i).cloned(); }
                    _ => q_args.push(args[i].clone()),
                }
                i += 1;
            }
            let mut engine = SceneEngine::empty();
            if let Some(ref p) = in_file {
                if let Err(e) = engine.load_input_file(p) { eprintln!("{}", e); process::exit(1); }
            }
            if let Some(ref d) = dsl_opt {
                let rep = engine.exec(d);
                if !rep.ok { eprintln!("DSL errors: {:?}", rep.errors); }
            }
            match engine.spatial_query_json(kind, &q_args) {
                Ok(v) => println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default()),
                Err(e) => { eprintln!("{}", e); process::exit(1); }
            }
        }
        "lint" => {
            let mut in_file: Option<String> = None;
            let mut dsl_parts: Vec<String> = Vec::new();
            let mut i = 2;
            while i < args.len() {
                if args[i] == "-i" {
                    i += 1;
                    in_file = args.get(i).cloned();
                } else {
                    dsl_parts.push(args[i].clone());
                }
                i += 1;
            }
            let mut engine = SceneEngine::empty();
            if let Some(ref p) = in_file {
                if let Err(e) = engine.load_input_file(p) { eprintln!("{}", e); process::exit(1); }
            }
            let dsl = dsl_parts.join(" ");
            let v = engine.lint_dsl_json(&dsl);
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            if !v["ok"].as_bool().unwrap_or(false) {
                process::exit(1);
            }
        }
        "mcp" => {
            let mut live_addr: Option<String> = None;
            let mut profile: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--live" => { i += 1; live_addr = args.get(i).cloned(); }
                    "--profile" | "-p" => { i += 1; profile = args.get(i).cloned(); }
                    _ => {}
                }
                i += 1;
            }
            mcp::run_mcp_stdio(live_addr, profile);
        }
        _ => { print_help(); process::exit(1); }
    }
}


#[cfg(test)]
mod tests;
