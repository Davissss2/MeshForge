#![cfg_attr(all(windows, not(test), feature = "web-ui"), windows_subsystem = "windows")]
#![recursion_limit = "256"]

pub use meshforge::{
    anim, curve, export, fs_util, game_export, lod, math, mesh, particles, pathtrace, pool,
    presets, render, rig, roblox_cloud, scene, sdf, sfx, textures, ui_maker, vfx, video,
};

mod cli_dx;
mod cli_qa;
mod cli_setup;
mod cli_sfx;
mod cli_update;
mod mcp;
mod mcp_roblox;
mod mcp_sfx;
mod mcp_ui;
#[cfg(feature = "web-ui")]
mod server;

use std::env;
use std::fs;
use std::process;

use export::{export_fbx, export_glb, export_obj, export_stl, export_vox};
use game_export::{export_game_dir_ex, export_game_zip_ex, GameExportOptions};
use pathtrace::pathtrace_png_full;
use presets::list_presets;
use render::{
    compute_render_qa_json, render_anim_gif_ex, render_anim_spritesheet_png, render_aov_png,
    render_aov_png_ex, render_png_ex, render_png_motion_blur, render_qa_sheet_png,
    render_rgba_with_cam_ex, render_named_shots_rgba, render_sheet_png, render_shots_contact_png,
    AovMode,
};
use scene::{compact_spec_topic, SceneEngine};
use textures::{encode_png, generate_texture_maps, TextureRecipe};
use vfx::{render_vfx_flipbook_png_masked, vfx_template_stack, FlipbookMask, FlipbookMode, FlipbookStyle};

fn print_help() {
    println!(
        r#"MeshForge {} — Open-Source Headless AI-Native 3D, VFX, Rigging & Game UI Engine
Single standalone Rust binary · Zero GPU · Zero Blender · Zero Figma · Zero external runtime deps

GETTING STARTED:
  meshforge setup [--auto] [--client antigravity,cursor,claude,vscode,windsurf] [--profile all|core|ui|sfx|roblox] [--dry-run|--uninstall]
                                            Install MeshForge to PATH & auto-configure MCP for detected AI editors
  meshforge init [dir] [--template scene|hud|vfx|game] [--force]
                                            Scaffold a modular, zero-hardcode starter project (include + --var + auto-layout UI)
  meshforge doctor [--json]                 Verify installation, features, CPU/pool threads, presets & MCP readiness
  meshforge update [--check|--auto on|notify|off|--version vX.Y.Z|--json]
                                            Self-update to latest SHA-256 verified GitHub Release (auto-updates silently in background)
  meshforge mcp-config [--client generic|claude|cursor|vscode|antigravity] [--profile core|roblox|ui|all]
                                            Print ready-to-paste MCP client JSON using this binary's resolved path
  meshforge --version | -V                  Print version, target architecture & enabled features
  Global flag: `--threads N` / `-j N`       Cap CPU threads (default leaves OS headroom; or set `MESHFORGE_THREADS=N`)

CORE 3D, RENDERING & QA WORKFLOW:
  meshforge exec "<dsl>" [-i in.mforge|-] [--var k=v] [-o out.glb|fbx|obj|stl|vox|png|mforge ...] [--res W|WxH] [--square] [--quality draft|high|ultra] [--sheet|--qa-sheet] [--aov wire|normal|depth|uv|albedo|rough|clay|winding|overdraw|id|skeleton] [--pathtrace --samples 32] [--strict] [--critique]
                                            Headless one-shot 3D build, craftsmanship check & multi-format export
  meshforge render [-i in.mforge|-|--dsl "<dsl>"] [--var k=v] -o out.png [--time 0.5] [--res W|WxH] [--square] [--quality draft|high|ultra] [--sheet|--qa-sheet] [--aov mode] [--qa-json] [--pathtrace --samples 32]
                                            Render scene via fast GGX PBR rasterizer or CPU BVH Path Tracer
  meshforge query <ray|clearance|contacts|bones|obj|stats|invariants|section|craft|lint> [args...] [-i in.mforge|- | --dsl "<dsl>"] [--var k=v]
                                            Programmatic <2ms JSON spatial, collision, bone & watertightness verification
  meshforge lint ["<dsl>"] [-i in.mforge|-] [--var k=v]
                                            Dry-run validate Micro-DSL syntax & stats as JSON without mutating state
  meshforge qa-pack [-i in.mforge|- | --dsl "..."] [--var k=v] [-o qa_dir] [--res 512] [--sheet] [--strict]
                                            Fused 1-turn numeric (craft/contacts/rig/anim/vfx) + render framing QA & diagnostic PNGs
  meshforge qa-diff <render.png> <ref.png> [--heatmap diff.png]
                                            Compare render vs reference image (SSIM, Delta-E, Silhouette IoU, palette & fix hints)
  meshforge batch <jobs.json>               Run headless JSON batch manifest (3D/render/AOV/QA/game-export/UI) in 1 process

ANIMATION, VFX & TEXTURES:
  meshforge filmstrip [-i in.mforge | --dsl "<dsl>" | --preset name] [-o strip.png] [--cols 4] [--rows 2] [--cell 320] [--aspect 16:9 | --cell-h 180] [--times t0,t1,...] [--ref ref.png] [--dual]
                                            Export timestamped multi-frame animation/VFX QA contact sheet PNG
  meshforge gif [-i in.mforge | --preset name] [-o loop.gif] [--res 480] [--aspect 16:9 | --h 270] [--frames 20] [--fps 15] [--turntable]
                                            Export pure-Rust animated GIF89a loop or 360 turntable (0 ffmpeg)
  meshforge video (-i in.mforge | --storyboard board.json) -o out.mp4|out.webm|out.avi|out.gif [--fps 24|30|60] [--res 1280x720] [--quality draft|high|ultra] [--pathtrace --samples 16] [--motion-blur 4] [--audio auto|track.wav|none] [--crf 18] [--keep-frames dir/]
                                            Export cinema video (0-dep MJPEG+PCM AVI / adaptive GIF, or H.264/VP9/ProRes via ffmpeg pipe)
  meshforge spritesheet [-i in.mforge | --preset name] [-o sheet.png] [--cols 4] [--rows 2] [--cell 192] [--opaque] [--turntable]
                                            Export transparent animated clip spritesheet or 360 turntable PNG
  meshforge tex "<recipe>" [--res 1024] -o prefix
                                            Generate tileable procedural PBR maps up to 2048px (_albedo/_normal/_roughness.png)
  meshforge vfx <template|in.mforge> [-o flipbook.png] [--stack id] [--cols 4] [--rows 4] [--res 128] [--dur 2.0]
                                            Export layered VFX spritesheet / flipbook atlas PNG
  meshforge vfx-fluid <fire|smoke|explosion|plasma> -o <prefix> [--res 64] [--cols 4] [--rows 4] [--cell 128]
                                            Export 2D Stable Fluids flipbook maps (_albedo/_normal/_motion.png)

GAME UI MAKER:
  meshforge ui-dsl <"dsl" | file.uidsl | -> [-i in.json|file.uidsl] [--var k=v] [-o out.png|svg|html|gif|zip|luau|rbxmx] [--format fmt] [--audit] [--strict]
                                            Compile modular auto-layout UI Micro-DSL -> PNG/SVG/HTML/GIF/Roblox/Godot/Unity
  meshforge ui-grid [template|spec.json] [-o out.png] [--svg out.svg] [--html out.html] [--gif anim.gif] [--roblox import.luau] [--theme name] [--format fmt] [--zip pack.zip] [--audit]
                                            Compose 3D-icon UI sheets & multi-engine UI packs
  meshforge ui-spec                         Print compact UI Micro-DSL syntax reference

PROCEDURAL SFX ENGINE (0-DEP PURE RUST DSP):
  meshforge sfx <"dsl" | file.sfx | preset | -> [--var k=v] [-o out.wav] [--variations N] [--bit 16|24] [--autofix] [--audit] [--strict] [--spectrogram spec.png] [--presets]
                                            Synthesize layered procedural SFX (.wav) + variations + waveform/spectrogram QA
  meshforge sfx-audit <file.wav | --dsl "..." | -i file.sfx> [--autofix -o fixed.wav] [--spectrogram spec.png] [--strict]
                                            Numeric Audio QA (<5ms: peak/RMS dBFS, clipping, DC, silence, centroid & bands)
  meshforge sfx-sync -i scene.mforge [-o out_dir] [--clip name] [--sr 48000] [--spectrogram mix.png]
                                            Render all clip play_sfx/sfx:* events -> individual .wavs + timeline_mix.wav
  meshforge sfx-spec                        Print compact Procedural SFX Micro-DSL syntax reference

MULTI-ENGINE EXPORT & AI MCP:
  meshforge export-game <godot|unreal|unity|roblox> [-i in.mforge|in.mf | --preset name] -o <pack.zip|out_dir> [--name asset]
                                            Export complete game-engine bundle (.glb + LODs + shaders/Luau/rbxmx + ORM + flipbooks)
  meshforge roblox-ui-import <file.uidsl|"dsl"> [--name Gui] [--mode hud|modal] [--var k=v] [--autofix] [--safe roblox] [--strict] [--upload] [--install-plugin] [--preview out.png]
                                            Direct zero-script 1:1 Roblox Studio UI importer (.rbxmx + hashed assets + manifest)
  meshforge roblox-anim|roblox-vfx|roblox-model|roblox-push|roblox-plugin [options...]
                                            Direct Roblox Studio Luau/RBXMX & Open Cloud exporters (`--help` per command)
  meshforge mcp [--profile core|sfx|roblox|ui|all] [--live 127.0.0.1:3131]
                                            Run standard MCP JSON-RPC 2.0 stdio server for AI agents
  meshforge spec [core|geo|vfx|anim|ui|sfx|export]
                                            Print compact LLM-ready Micro-DSL reference by topic
  meshforge presets                         List built-in parametric 3D presets
  meshforge ui [--port 3131] [--no-open]    Optional local WebGL2 Studio server (requires `--features web-ui`)"#,
        env!("CARGO_PKG_VERSION")
    );
}

fn parse_res_arg(s: &str, res_opt: &mut Option<u32>, h_opt: &mut Option<u32>) {
    let t = s.trim();
    if let Some((ws, hs)) = t.split_once('x').or_else(|| t.split_once('X')) {
        if let Ok(w) = ws.trim().parse::<u32>() { *res_opt = Some(w); }
        if let Ok(h) = hs.trim().parse::<u32>() { *h_opt = Some(h); }
    } else if let Ok(w) = t.parse::<u32>() {
        *res_opt = Some(w);
    }
}

fn quality_settings(quality: &str, res_opt: Option<u32>, pt_flag: bool, spp_opt: Option<u32>) -> (u32, bool, u32, u32, usize) {
    // returns (width, pathtrace, samples, min_tex_res, shadow_res)
    // Respect explicit `--pathtrace` so `--quality ultra` renders fast crisp 2x-SSAA GGX (~2s) unless pathtracing is requested!
    match quality.to_lowercase().as_str() {
        "ultra" | "4k" | "prod" => (
            res_opt.unwrap_or(1600),
            pt_flag,
            spp_opt.unwrap_or(64),
            1024,
            2048,
        ),
        "high" | "hd" => (
            res_opt.unwrap_or(1280),
            pt_flag,
            spp_opt.unwrap_or(48),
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
    let raw_args: Vec<String> = env::args().collect();
    let mut args: Vec<String> = Vec::with_capacity(raw_args.len());
    let mut ai = 0;
    while ai < raw_args.len() {
        if ai > 0 && (raw_args[ai] == "--threads" || raw_args[ai] == "-j") {
            if let Some(n) = raw_args.get(ai + 1).and_then(|s| s.parse::<usize>().ok()) {
                pool::set_thread_limit(n);
                ai += 2;
                continue;
            }
        } else if ai > 0 {
            if let Some(val) = raw_args[ai].strip_prefix("--threads=") {
                if let Ok(n) = val.parse::<usize>() {
                    pool::set_thread_limit(n);
                    ai += 1;
                    continue;
                }
            }
        }
        args.push(raw_args[ai].clone());
        ai += 1;
    }
    #[cfg(feature = "web-ui")]
    let default_cmd = "ui";
    #[cfg(not(feature = "web-ui"))]
    let default_cmd = if args.len() <= 1 && cli_setup::is_launched_from_explorer_double_click() {
        "__wizard"
    } else {
        "help"
    };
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

    cli_update::maybe_trigger_auto_update(cmd);
    let _cli_bus_guard = mcp::app_studio_bus::CliBusGuard::start(cmd, &args);

    match cmd {
        "__wizard" => cli_setup::run_interactive_wizard(true),
        "-h" | "--help" | "help" => print_help(),
        "-V" | "--version" | "version" => cli_dx::print_version(),
        "update" | "self-update" | "self_update" => {
            if let Err(e) = cli_update::run_update_cli(&args) {
                eprintln!("update error: {}", e);
                process::exit(1);
            }
        }
        "setup" | "install" => {
            if let Err(e) = cli_setup::run_setup_cli(&args) {
                eprintln!("setup error: {}", e);
                process::exit(1);
            }
        }
        "doctor" => cli_dx::run_doctor(&args),
        "mcp-config" | "mcp_config" => cli_dx::run_mcp_config(&args),
        "init" | "new" => {
            if let Err(e) = cli_dx::run_init(&args) {
                eprintln!("init error: {}", e);
                process::exit(1);
            }
        }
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
            let mut emit_outline_hull: Option<Option<f32>> = None;
            let mut cli_vars: Vec<(String, String)> = Vec::new();
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--help" | "-h" => {
                        println!("Usage: meshforge exec [\"<dsl>\"] [-f script.dsl | -i in.mforge|-] [--var k=v] [-o out.png|glb|fbx|obj|stl|mforge] [--emit-outline-hull <t|auto>] [--res W|WxH] [--w W] [--h H] [--square] [--quality draft|high|ultra] [--pathtrace --samples 32] [--aov mode] [--sheet|--qa-sheet] [--strict]");
                        return;
                    }
                    "-i" | "-f" | "--file" => { i += 1; in_file = args.get(i).cloned(); }
                    "--var" | "-D" => { i += 1; if let Some(v) = args.get(i).and_then(|s| scene::include::parse_var_arg(s)) { cli_vars.push(v); } }
                    "-o" => { i += 1; if let Some(o) = args.get(i) { out_files.push(o.clone()); } }
                    "--emit-outline-hull" => {
                        if let Some(next) = args.get(i + 1) {
                            if next.eq_ignore_ascii_case("auto") {
                                emit_outline_hull = Some(None);
                                i += 1;
                            } else if let Ok(t) = next.parse::<f32>() {
                                emit_outline_hull = Some(Some(t));
                                i += 1;
                            } else {
                                emit_outline_hull = Some(None);
                            }
                        } else {
                            emit_outline_hull = Some(None);
                        }
                    }
                    "--res" => { i += 1; if let Some(r) = args.get(i) { parse_res_arg(r, &mut res_opt, &mut h_opt); } }
                    "--width" | "--w" => { i += 1; if let Some(wv) = args.get(i) { res_opt = wv.parse().ok(); } }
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
            engine.set_cli_vars(&cli_vars);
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
            if let Some(hull_opt) = emit_outline_hull {
                engine.emit_outline_hulls_for_export(hull_opt);
            }
            let eff_h = if square { Some(res) } else { h_opt };
            for out in out_files {
                match export_by_ext(&engine, &out, res, eff_h, sheet, qa_sheet, aov_mode, use_pt, samples, min_tex, sh_res, alpha) {
                    Ok(n) => println!("EXPORTED {} ({} bytes)", out, n),
                    Err(e) => { eprintln!("Export {} failed: {}", out, e); process::exit(1); }
                }
            }
            if engine.state.objects.len() > 60 {
                println!("{}", engine.summarize_compact(None));
            } else {
                println!("{}", engine.summarize());
            }
            if critique {
                let craft = engine.craft_lint_json();
                if craft["issue_count"].as_u64().unwrap_or(0) > 0 {
                    println!("CRITIQUE {}", serde_json::to_string(&craft).unwrap_or_default());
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
            let manifest_dir = std::path::Path::new(manifest_path).parent().map(|p| p.to_path_buf());
            let resolve_rel = |raw_p: &str| -> String {
                let p = std::path::Path::new(raw_p);
                if p.is_absolute() || p.exists() {
                    raw_p.to_string()
                } else if let Some(ref d) = manifest_dir {
                    if !d.as_os_str().is_empty() {
                        return d.join(p).display().to_string();
                    }
                    raw_p.to_string()
                } else {
                    raw_p.to_string()
                }
            };
            let resolve_out = |raw_p: &str| -> String {
                let p = std::path::Path::new(raw_p);
                if p.is_absolute() {
                    raw_p.to_string()
                } else if let Some(ref d) = manifest_dir {
                    if !d.as_os_str().is_empty() {
                        return d.join(p).display().to_string();
                    }
                    raw_p.to_string()
                } else {
                    raw_p.to_string()
                }
            };
            let extract_vars = |job: &serde_json::Value| -> Vec<(String, String)> {
                let mut out = Vec::new();
                if let Some(obj) = job.get("vars").and_then(|v| v.as_object()) {
                    for (k, v) in obj {
                        let vs = match v {
                            serde_json::Value::String(s) => s.clone(),
                            other => other.to_string(),
                        };
                        out.push((k.clone(), vs));
                    }
                }
                out
            };
            let mut ok_count = 0usize;
            let mut fail_count = 0usize;
            for (ji, job) in jobs.iter().enumerate() {
                let label = job.get("name").and_then(|v| v.as_str()).map(|s| s.to_string())
                    .unwrap_or_else(|| format!("job_{}", ji));
                let job_vars = extract_vars(job);
                // Procedural SFX batch job
                if job.get("sfx").is_some() {
                    match cli_sfx::run_batch_sfx_job(&label, job, &job_vars, &resolve_rel, &resolve_out, manifest_dir.as_deref()) {
                        Ok(msg) => { println!("[{}] OK SFX {}", label, msg); ok_count += 1; }
                        Err(e) => { eprintln!("[{}] FAIL SFX: {}", label, e); fail_count += 1; }
                    }
                    continue;
                }
                // Video / Storyboard batch job
                if job.get("storyboard").is_some() || job.get("video").is_some() {
                    match video::run_batch_video_job(&label, job, &resolve_rel, &resolve_out, manifest_dir.as_deref()) {
                        Ok(msg) => { println!("[{}] OK VIDEO {}", label, msg); ok_count += 1; }
                        Err(e) => { eprintln!("[{}] FAIL VIDEO: {}", label, e); fail_count += 1; }
                    }
                    continue;
                }
                // UI batch job
                if job.get("ui_grid").is_some() || job.get("ui_dsl").is_some() {
                    let mut spec = if let Some(udsl_raw) = job.get("ui_dsl").and_then(|v| v.as_str()) {
                        let cand = resolve_rel(udsl_raw);
                        let (src, bdir) = if std::path::Path::new(&cand).exists() {
                            match fs::read_to_string(&cand) {
                                Ok(s) => (s, std::path::Path::new(&cand).parent().map(|p| p.to_path_buf())),
                                Err(e) => { eprintln!("[{}] FAIL reading {}: {}", label, cand, e); fail_count += 1; continue; }
                            }
                        } else {
                            (udsl_raw.to_string(), manifest_dir.clone())
                        };
                        let pref = scene::include::format_uidsl_vars(&job_vars);
                        let combined = if pref.is_empty() { src } else { format!("{}{}", pref, src) };
                        let mut sp = ui_maker::build_ui_from_dsl("").0;
                        let _ = ui_maker::exec_ui_dsl_with_base(&mut sp, &combined, bdir.as_deref());
                        sp
                    } else {
                        let tpl = job.get("ui_grid").and_then(|v| v.as_str()).unwrap_or("armory_18");
                        match ui_maker::get_ui_template(tpl) {
                            Some(s) => s,
                            None => { eprintln!("[{}] FAIL: unknown ui_grid '{}'", label, tpl); fail_count += 1; continue; }
                        }
                    };
                    if let Some(th) = job.get("theme").and_then(|v| v.as_str()).and_then(ui_maker::UiTheme::by_name) { spec.theme = th; }
                    if let Some(fmt) = job.get("format").and_then(|v| v.as_str()) { spec.apply_format(fmt); }
                    let out = resolve_out(job.get("out").and_then(|v| v.as_str()).unwrap_or(&format!("{}.png", label)));
                    mcp_roblox::ensure_parent_dir(&out);
                    let bytes = if out.to_lowercase().ends_with(".zip") { ui_maker::export_ui_pack_zip(&spec) }
                        else if out.to_lowercase().ends_with(".luau") || out.to_lowercase().ends_with(".lua") { ui_maker::export_roblox_luau_with_assets(&spec, &std::collections::HashMap::new()).into_bytes() }
                        else if out.to_lowercase().ends_with(".rbxmx") { ui_maker::export_roblox_rbxmx_with_assets(&spec, &std::collections::HashMap::new()).into_bytes() }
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
                eng.set_cli_vars(&job_vars);
                let mut job_err: Option<String> = None;
                if let Some(inp) = job.get("input").or_else(|| job.get("in")).and_then(|v| v.as_str()) {
                    let resolved_in = resolve_rel(inp);
                    match eng.load_input_file(&resolved_in) {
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
                let h_opt = job.get("height").and_then(|v| v.as_u64()).map(|v| v as u32)
                    .or_else(|| if job.get("square").and_then(|v| v.as_bool()).unwrap_or(false) { res_opt } else { None });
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
                    let out = resolve_out(job.get("out").and_then(|v| v.as_str()).unwrap_or(&format!("{}_{}.zip", label, gtarget)));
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
                let out_list: Vec<String> = match job.get("out") {
                    Some(serde_json::Value::String(s)) => vec![resolve_out(s)],
                    Some(serde_json::Value::Array(arr)) => arr
                        .iter()
                        .filter_map(|v| v.as_str())
                        .map(|s| resolve_out(s))
                        .collect(),
                    _ => Vec::new(),
                };
                if !out_list.is_empty() {
                    let mut all_ok = true;
                    for out in &out_list {
                        match export_by_ext(&eng, out, res, h_opt, sheet, qa_sheet, aov_mode, use_pt, samples, min_tex, sh_res, alpha) {
                            Ok(n) => println!("[{}] OK -> {} ({} bytes)", label, out, n),
                            Err(e) => {
                                eprintln!("[{}] FAIL export {}: {}", label, out, e);
                                all_ok = false;
                                break;
                            }
                        }
                    }
                    if all_ok { ok_count += 1; } else { fail_count += 1; continue; }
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
            if args.iter().skip(2).any(|a| a == "--help" || a == "-h") {
                println!("Usage: meshforge vfx <template|scene.mforge> [-o flipbook.png] [--stack name] [--cols 4] [--rows 4] [--res 128] [--mask radial|linear|none] [--mode neutral_rgba|neutral_black|color_rgba] [--style default|anime_sakuga]");
                return;
            }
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
            let mut dsl_inline: Option<String> = None;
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
            let mut shots_spec: Option<String> = None;
            let mut contact_out: Option<String> = None;
            let mut cli_vars: Vec<(String, String)> = Vec::new();
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--help" | "-h" => {
                        println!("Usage: meshforge render [-i in.mforge|-|--dsl \"...\"] [--var k=v] -o out.png [--shots all|a,b,c] [--contact qa.png] [--res W|WxH] [--w W] [--h H] [--square] [--quality draft|high|ultra] [--time 0.5] [--pathtrace --samples 32] [--aov mode] [--sheet|--qa-sheet] [--alpha]");
                        return;
                    }
                    "-i" | "-f" | "--file" => { i += 1; in_file = args.get(i).cloned(); }
                    "--var" | "-D" => { i += 1; if let Some(v) = args.get(i).and_then(|s| scene::include::parse_var_arg(s)) { cli_vars.push(v); } }
                    "--dsl" => { i += 1; dsl_inline = args.get(i).cloned(); }
                    "-o" => { i += 1; if let Some(o) = args.get(i) { out_file = o.clone(); } }
                    "--shots" => { i += 1; shots_spec = args.get(i).cloned(); }
                    "--contact" => { i += 1; contact_out = args.get(i).cloned(); }
                    "--res" => { i += 1; if let Some(r) = args.get(i) { parse_res_arg(r, &mut res_opt, &mut h_opt); } }
                    "--width" | "--w" => { i += 1; if let Some(wv) = args.get(i) { res_opt = wv.parse().ok(); } }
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
            if let Some(ref path) = in_file {
                engine = SceneEngine::empty();
                engine.set_cli_vars(&cli_vars);
                if let Err(e) = engine.load_input_file(path) {
                    eprintln!("{}", e);
                    process::exit(1);
                }
            }
            if let Some(dsl) = dsl_inline {
                if engine.state.objects.is_empty() && in_file.is_none() {
                    engine = SceneEngine::empty();
                }
                engine.set_cli_vars(&cli_vars);
                let rep = engine.exec(&dsl);
                if !rep.errors.is_empty() {
                    eprintln!("DSL errors: {}", rep.errors.join("; "));
                }
            }
            if let Some(t) = time_opt {
                engine.state.timeline.time = t.max(0.0);
            }
            if let Some(ref sspec) = shots_spec {
                if let Some(ref cpath) = contact_out {
                    let png = render_shots_contact_png(&engine, sspec, res.min(640), h.min(480), min_tex, sh_res);
                    mcp_roblox::ensure_parent_dir(cpath);
                    if let Err(e) = fs::write(cpath, &png) {
                        eprintln!("Failed writing {}: {}", cpath, e);
                        process::exit(1);
                    }
                    println!("Rendered multi-shot contact {} ({} bytes)", cpath, png.len());
                    return;
                }
                if out_file.to_ascii_lowercase().ends_with(".png") {
                    let png = render_shots_contact_png(&engine, sspec, res.min(640), h.min(480), min_tex, sh_res);
                    mcp_roblox::ensure_parent_dir(&out_file);
                    if let Err(e) = fs::write(&out_file, &png) {
                        eprintln!("Failed writing {}: {}", out_file, e);
                        process::exit(1);
                    }
                    println!("Rendered multi-shot contact {} ({} bytes)", out_file, png.len());
                    return;
                }
                let tiles = render_named_shots_rgba(&engine, sspec, res, h, min_tex, sh_res);
                let _ = fs::create_dir_all(&out_file);
                for (name, rgba) in tiles {
                    let safe_name: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
                    let path = std::path::Path::new(&out_file).join(format!("{}.png", safe_name));
                    let png = textures::encode_png(res, h, &rgba);
                    if let Err(e) = fs::write(&path, &png) {
                        eprintln!("Failed writing {}: {}", path.display(), e);
                        process::exit(1);
                    }
                    println!("Rendered shot {} -> {} ({} bytes)", name, path.display(), png.len());
                }
                return;
            }
            let png = if qa_sheet {
                render_qa_sheet_png(&engine, res, h)
            } else if let Some(mode) = aov_mode {
                let flt = aov_str.as_deref().and_then(AovMode::parse_filter);
                render_aov_png_ex(&engine, res, h, mode, flt)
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
        "sfx-spec" => {
            cli_sfx::run_sfx_spec();
        }
        "sfx" => {
            cli_sfx::run_sfx_cli(&args);
        }
        "sfx-audit" => {
            cli_sfx::run_sfx_audit_cli(&args);
        }
        "sfx-sync" => {
            cli_sfx::run_sfx_sync_cli(&args);
        }
        "ui-spec" => {
            println!("{}", ui_maker::UI_COMPACT_SPEC);
        }
        "ui-dsl" => {
            if args.len() < 3 || args.iter().any(|a| a == "-h" || a == "--help") {
                println!("Usage: meshforge ui-dsl <\"dsl\" | script.uidsl | -> [-i in.json|script.uidsl|-] [--var k=v] [-o out.png|svg|html|gif|zip|json|luau] [--roblox out.luau] [--assets k=id,...] [--format fmt] [--safe roblox|mobile|tv|all] [--autofix] [--audit] [--strict]");
                return;
            }
            let mut dsl_src_opt: Option<String> = None;
            let mut in_json: Option<String> = None;
            let mut outs: Vec<String> = Vec::new();
            let mut states_sheet_out: Option<String> = None;
            let mut fmt_opt: Option<String> = None;
            let mut assets_arg: Option<String> = None;
            let mut safe_platform = String::new();
            let mut do_autofix = false;
            let mut run_audit = false;
            let mut strict = false;
            let mut patch_mode_opt: Option<String> = None;
            let mut component_opt: Option<String> = None;
            let mut start_hidden = false;
            let mut fullscreen_modal = false;
            let mut canvas_scale_opt: Option<f32> = None;
            let mut preview_bg_opt: Option<String> = None;
            let mut preview_blur_opt: Option<u32> = None;
            let mut studio_import = false;
            let mut studio_content_opt: Option<String> = None;
            let mut rasterize_shapes = false;
            let mut cli_vars: Vec<(String, String)> = Vec::new();
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" | "-f" | "--file" => {
                        i += 1;
                        if let Some(p) = args.get(i) {
                            if p.to_lowercase().ends_with(".json") {
                                in_json = Some(p.clone());
                            } else {
                                dsl_src_opt = Some(p.clone());
                            }
                        }
                    }
                    "--var" | "-D" => { i += 1; if let Some(v) = args.get(i).and_then(|s| scene::include::parse_var_arg(s)) { cli_vars.push(v); } }
                    "-o" => { i += 1; if let Some(v) = args.get(i) { outs.push(v.clone()); } }
                    "--roblox" => { i += 1; if let Some(v) = args.get(i) { outs.push(v.clone()); } }
                    "--patch-mode" => { i += 1; patch_mode_opt = args.get(i).cloned(); }
                    "--component" => { i += 1; component_opt = args.get(i).cloned(); }
                    "--assets" | "--assets-json" => { i += 1; assets_arg = args.get(i).cloned(); }
                    "--format" => { i += 1; fmt_opt = args.get(i).cloned(); }
                    "--states-sheet" => { i += 1; states_sheet_out = args.get(i).cloned(); }
                    "--safe" | "--safe-area" => { i += 1; if let Some(v) = args.get(i) { safe_platform = v.clone(); } }
                    "--autofix" => { do_autofix = true; }
                    "--audit" => { run_audit = true; }
                    "--strict" => { strict = true; }
                    "--start-hidden" => { start_hidden = true; }
                    "--fullscreen-modal" => { fullscreen_modal = true; }
                    "--canvas-scale" => { i += 1; canvas_scale_opt = args.get(i).and_then(|s| s.parse().ok()); }
                    "--preview-bg" => { i += 1; preview_bg_opt = args.get(i).cloned(); }
                    "--preview-blur" => { i += 1; preview_blur_opt = args.get(i).and_then(|s| s.parse().ok()); }
                    "--studio-import" | "--stage-studio" => { studio_import = true; rasterize_shapes = true; }
                    "--studio-content" => { i += 1; studio_content_opt = args.get(i).cloned(); }
                    "--rasterize-shapes" => { rasterize_shapes = true; }
                    other => {
                        if dsl_src_opt.is_none() {
                            dsl_src_opt = Some(other.to_string());
                        }
                    }
                }
                i += 1;
            }
            let dsl_src = dsl_src_opt.unwrap_or_default();
            let asset_map = assets_arg.as_deref().map(ui_maker::parse_asset_map_arg).unwrap_or_default();
            let (dsl_text, ui_base_dir) = if dsl_src == "-" {
                use std::io::Read;
                let mut buf = String::new();
                if let Err(e) = std::io::stdin().read_to_string(&mut buf) {
                    eprintln!("Failed reading stdin: {}", e);
                    process::exit(1);
                }
                (buf, std::env::current_dir().ok())
            } else if !dsl_src.is_empty() && std::path::Path::new(&dsl_src).exists() {
                let bdir = std::path::Path::new(&dsl_src).parent().map(|p| p.to_path_buf());
                match fs::read_to_string(&dsl_src) {
                    Ok(s) => (s, bdir),
                    Err(e) => { eprintln!("Failed reading {}: {}", dsl_src, e); process::exit(1); }
                }
            } else {
                (dsl_src, std::env::current_dir().ok())
            };
            let mut spec = if let Some(ref ip) = in_json {
                let raw = fs::read_to_string(ip).unwrap_or_else(|e| { eprintln!("Read error {}: {}", ip, e); process::exit(1); });
                serde_json::from_str::<ui_maker::UiGridSpec>(&raw).unwrap_or_else(|e| { eprintln!("Invalid JSON: {}", e); process::exit(1); })
            } else {
                ui_maker::build_ui_from_dsl("").0
            };
            let vars_prefix = scene::include::format_uidsl_vars(&cli_vars);
            let combined_ui_dsl = if vars_prefix.is_empty() {
                dsl_text
            } else {
                format!("{}{}", vars_prefix, dsl_text)
            };
            let rep = ui_maker::exec_ui_dsl_with_base(&mut spec, &combined_ui_dsl, ui_base_dir.as_deref());
            if !rep.warnings.is_empty() {
                eprintln!("UI-DSL warnings: {}", rep.warnings.join(" | "));
                if strict {
                    process::exit(1);
                }
            }
            if let Some(ref fmt) = fmt_opt { spec.apply_format(fmt); }
            if let Some(ref pbg) = preview_bg_opt { spec.set_preview_bg(Some(pbg)); }
            if let Some(pblur) = preview_blur_opt { spec.set_preview_blur(pblur); }
            if do_autofix {
                let fixes = ui_maker::autofix_ui_spec(&mut spec, &safe_platform);
                if !fixes.is_empty() {
                    println!("UI-AUTOFIX ({}): {}", fixes.len(), fixes.join(" | "));
                }
            }
            if outs.is_empty() && states_sheet_out.is_none() && !studio_import { outs.push("ui_dsl.png".into()); }
            if let Some(ref spath) = states_sheet_out {
                let bytes = ui_maker::render_ui_states_sheet_png(&spec);
                mcp_roblox::ensure_parent_dir(spath);
                if let Err(e) = fs::write(spath, &bytes) { eprintln!("Failed writing {}: {}", spath, e); process::exit(1); }
                println!("UI-STATES-SHEET {} ({} bytes)", spath, bytes.len());
            }
            let ui_export_opts = ui_maker::RobloxUiExportOptions {
                patch_mode: patch_mode_opt.is_some() || component_opt.is_some(),
                patch_kind: patch_mode_opt.clone().or_else(|| component_opt.as_ref().map(|_| "component".into())),
                component: component_opt.clone(),
                initial_visible: if start_hidden { Some(false) } else { None },
                fullscreen_modal,
                canvas_scale: canvas_scale_opt,
                rasterize_shapes,
                ..Default::default()
            };
            if studio_import {
                match ui_maker::stage_single_ui_for_studio(&spec, &asset_map, &ui_export_opts, studio_content_opt.as_deref()) {
                    Ok(rep) => println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default()),
                    Err(e) => { eprintln!("Studio import stage failed: {}", e); process::exit(1); }
                }
            }
            for path in outs {
                if path == "-" {
                    print!("{}", ui_maker::export_roblox_luau_with_options(&spec, &asset_map, &ui_export_opts));
                    continue;
                }
                let low = path.to_lowercase();
                let bytes = if low.ends_with(".zip") { ui_maker::export_ui_pack_zip(&spec) }
                    else if low.ends_with(".luau") || low.ends_with(".lua") { ui_maker::export_roblox_luau_with_options(&spec, &asset_map, &ui_export_opts).into_bytes() }
                    else if low.ends_with(".rbxmx") { ui_maker::export_roblox_rbxmx_with_options(&spec, &asset_map, &ui_export_opts).into_bytes() }
                    else if low.ends_with(".gif") { ui_maker::render_ui_animated_gif(&spec, 16, 12) }
                    else if low.ends_with(".svg") { ui_maker::export_ui_svg(&spec).into_bytes() }
                    else if low.ends_with(".html") { ui_maker::export_ui_html(&spec).into_bytes() }
                    else if low.ends_with(".json") { serde_json::to_vec_pretty(&spec).unwrap_or_default() }
                    else { ui_maker::render_ui_grid_png(&spec) };
                mcp_roblox::ensure_parent_dir(&path);
                if let Err(e) = fs::write(&path, &bytes) { eprintln!("Failed writing {}: {}", path, e); process::exit(1); }
                println!("UI-DSL {} ({} bytes, {} cmds, {} layers)", path, bytes.len(), rep.commands, spec.layers.len());
            }
            if run_audit || !safe_platform.is_empty() {
                let mut audit_json = ui_maker::audit_ui_spec(&spec);
                let safe_issues = if !safe_platform.is_empty() {
                    ui_maker::audit_ui_safe_areas(&spec, &safe_platform)
                } else {
                    Vec::new()
                };
                if !safe_issues.is_empty() {
                    audit_json["safe_area_issues"] = serde_json::to_value(&safe_issues).unwrap_or_default();
                    audit_json["ok"] = serde_json::json!(false);
                }
                println!("{}", serde_json::to_string_pretty(&audit_json).unwrap_or_default());
                if strict && !audit_json["ok"].as_bool().unwrap_or(false) {
                    process::exit(2);
                }
            }
        }
        "ui-import" => {
            if args.len() < 3 {
                println!("Usage: meshforge ui-import <file.rbxmx|tree.json|ui.luau> [--target-gui Name] [--res 1920x1080] [-o out.uidsl|out.json|preview.png] [--audit]");
                return;
            }
            let in_path = &args[2];
            let raw = fs::read_to_string(in_path).unwrap_or_else(|e| { eprintln!("Failed reading {}: {}", in_path, e); process::exit(1); });
            let ext = std::path::Path::new(in_path).extension().and_then(|s| s.to_str());
            let mut target_gui: Option<String> = None;
            let mut outs: Vec<String> = Vec::new();
            let mut cw = 1920u32;
            let mut ch = 1080u32;
            let mut run_audit = false;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--target-gui" => { i += 1; target_gui = args.get(i).cloned(); }
                    "-o" => { i += 1; if let Some(v) = args.get(i) { outs.push(v.clone()); } }
                    "--res" => {
                        i += 1;
                        if let Some(v) = args.get(i) {
                            if let Some((a, b)) = v.split_once(['x', 'X']) {
                                if let (Ok(w), Ok(h)) = (a.parse(), b.parse()) { cw = w; ch = h; }
                            }
                        }
                    }
                    "--audit" => { run_audit = true; }
                    _ => {}
                }
                i += 1;
            }
            let imp = ui_maker::import_roblox_ui(&raw, ext, target_gui.as_deref(), cw, ch).unwrap_or_else(|e| {
                eprintln!("ui-import error: {}", e);
                process::exit(1);
            });
            if outs.is_empty() {
                println!("{}", imp.dsl);
            } else {
                for p in outs {
                    let low = p.to_lowercase();
                    mcp_roblox::ensure_parent_dir(&p);
                    if low.ends_with(".json") {
                        let _ = fs::write(&p, serde_json::to_vec_pretty(&imp.spec).unwrap_or_default());
                    } else if low.ends_with(".png") {
                        let _ = fs::write(&p, ui_maker::render_ui_grid_png(&imp.spec));
                    } else {
                        let _ = fs::write(&p, &imp.dsl);
                    }
                    println!("UI-IMPORT {} ({} nodes, gui='{}')", p, imp.node_count, imp.screen_gui_name);
                }
            }
            if run_audit {
                println!("{}", serde_json::to_string_pretty(&ui_maker::audit_ui_spec(&imp.spec)).unwrap_or_default());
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
                    "-h" | "--help" => {
                        println!("Usage: meshforge spritesheet [-i scene.mforge | -f script.dsl | --preset name] [-o sheet.png] [--cols 4] [--rows 2] [--cell 192] [--opaque] [--turntable]");
                        return;
                    }
                    "-i" | "-f" | "--file" => { i += 1; in_file = args.get(i).cloned(); }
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
            let mut cell_h: Option<u32> = None;
            let mut mblur = false;
            let mut dual_view = false;
            let mut views_opt: Option<Vec<String>> = None;
            let mut camera = "current".to_string();
            let mut times: Option<Vec<f32>> = None;
            let mut show_labels = true;
            let mut show_grid = false;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-h" | "--help" => {
                        println!("Usage: meshforge filmstrip [-i scene.mforge | -f script.dsl | --dsl \"...\"] [-o strip.png] [--cols 4] [--rows 2] [--cell 320] [--cell-h 180 | --aspect 16:9] [--times 0,0.33,0.66,1.0] [--no-labels] [--grid] [--dual] [--cam current|hero_3q|side|front] [--ref ref.png] [--blur]");
                        return;
                    }
                    "-i" | "-f" | "--file" => { i += 1; in_file = args.get(i).cloned(); }
                    "--preset" => { i += 1; preset_opt = args.get(i).cloned(); }
                    "--dsl" => { i += 1; dsl_opt = args.get(i).cloned(); }
                    "--ref" => { i += 1; ref_img = args.get(i).cloned(); }
                    "--cam" | "--camera" => { i += 1; if let Some(v) = args.get(i) { camera = v.clone(); } }
                    "--dual" => dual_view = true,
                    "--no-labels" | "--clean" => show_labels = false,
                    "--grid" => show_grid = true,
                    "-o" => { i += 1; if let Some(v) = args.get(i) { out_png = v.clone(); } }
                    "--cols" => { i += 1; if let Some(v) = args.get(i) { cols = v.parse().unwrap_or(4); } }
                    "--rows" => { i += 1; if let Some(v) = args.get(i) { rows = v.parse().unwrap_or(2); } }
                    "--cell" => {
                        i += 1;
                        if let Some(v) = args.get(i) {
                            if let Some((ws, hs)) = v.split_once('x').or_else(|| v.split_once('X')) {
                                cell = ws.parse().unwrap_or(256);
                                cell_h = hs.parse().ok();
                            } else {
                                cell = v.parse().unwrap_or(256);
                            }
                        }
                    }
                    "--cell-h" | "--h" | "--height" => { i += 1; if let Some(v) = args.get(i) { cell_h = v.parse().ok(); } }
                    "--aspect" => {
                        i += 1;
                        if let Some(v) = args.get(i) {
                            if let Some((aw, ah)) = v.split_once(':') {
                                if let (Ok(w_r), Ok(h_r)) = (aw.parse::<f32>(), ah.parse::<f32>()) {
                                    if w_r > 0.0 && h_r > 0.0 {
                                        cell_h = Some(((cell as f32 * h_r / w_r).round() as u32).clamp(96, 640));
                                    }
                                }
                            }
                        }
                    }
                    "--times" | "--t" => {
                        i += 1;
                        if let Some(v) = args.get(i) {
                            let parsed: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse::<f32>().ok()).collect();
                            if !parsed.is_empty() { times = Some(parsed); }
                        }
                    }
                    "--motion-blur" | "--blur" => mblur = true,
                    "--views" => {
                        i += 1;
                        if let Some(v) = args.get(i) {
                            let vs: Vec<String> = v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                            if vs.len() >= 2 { dual_view = true; }
                            if !vs.is_empty() { views_opt = Some(vs); }
                        }
                    }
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
                cols, rows, cell, cell_h, motion_blur: mblur, camera, dual_view, views: views_opt, ref_image: ref_img, include_markers: true, times, show_labels, grid: show_grid, ..Default::default()
            });
            if let Err(e) = fs::write(&out_png, &png) {
                eprintln!("Failed writing {}: {}", out_png, e);
                process::exit(1);
            }
            println!("FILMSTRIP {} ({}x{} @ {}x{}px, {} bytes)", out_png, cols, rows, cell, cell_h.unwrap_or(cell), png.len());
        }
        "video" | "movie" => video::run_video_cli(&args),
        "gif" => {
            let mut in_file: Option<String> = None;
            let mut preset_opt: Option<String> = None;
            let mut out_gif = "animation.gif".to_string();
            let mut res = 360u32;
            let mut h_opt: Option<u32> = None;
            let mut frames = 24u32;
            let mut fps = 18u32;
            let mut turntable = false;
            let mut mblur = false;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-h" | "--help" => {
                        println!("Usage: meshforge gif [-i in.mforge | -f script.dsl | --preset name] [-o animation.gif] [--res W|WxH] [--h H | --aspect 16:9] [--frames 24] [--fps 18] [--turntable] [--motion-blur]");
                        return;
                    }
                    "-i" | "-f" | "--file" => { i += 1; in_file = args.get(i).cloned(); }
                    "--preset" => { i += 1; preset_opt = args.get(i).cloned(); }
                    "-o" => { i += 1; if let Some(v) = args.get(i) { out_gif = v.clone(); } }
                    "--res" => {
                        i += 1;
                        if let Some(v) = args.get(i) {
                            let mut r_tmp = None;
                            parse_res_arg(v, &mut r_tmp, &mut h_opt);
                            if let Some(w) = r_tmp { res = w; }
                        }
                    }
                    "--h" | "--height" => { i += 1; if let Some(v) = args.get(i) { h_opt = v.parse().ok(); } }
                    "--aspect" => {
                        i += 1;
                        if let Some(v) = args.get(i) {
                            if let Some((aw, ah)) = v.split_once(':') {
                                if let (Ok(w_r), Ok(h_r)) = (aw.parse::<f32>(), ah.parse::<f32>()) {
                                    if w_r > 0.0 && h_r > 0.0 {
                                        h_opt = Some(((res as f32 * h_r / w_r).round() as u32).clamp(96, 1080));
                                    }
                                }
                            }
                        }
                    }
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
            let h = h_opt.unwrap_or_else(|| (res * 3 / 4).max(96));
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
            if args.iter().skip(2).any(|a| a == "--help" || a == "-h") {
                println!("Usage: meshforge roblox-vfx [aura|fireball|slash|portal|lightning|heal | -i scene.mforge] [--target NPC] [--texture rbxassetid://...|decal:123] [--scale 1.0] [--flipbook out.png] [-o out.luau|-]");
                return;
            }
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
        "roblox-ui-import" => {
            if args.len() < 3 || args.iter().any(|a| a == "-h" || a == "--help") {
                println!("Usage: meshforge roblox-ui-import <file.uidsl|\"dsl\"|-> [--var k=v] [--name GuiName] [--mode hud|modal] [--autofix] [--safe roblox|mobile|tv|all] [--strict] [--upload] [--install-plugin] [--preview out.png] [--out-rbxmx copy.rbxmx] [--studio-content <dir>]");
                if args.len() < 3 { process::exit(1); }
                return;
            }
            let mut input_src: Option<String> = None;
            let mut cli_vars: Vec<(String, String)> = Vec::new();
            let mut name_opt: Option<String> = None;
            let mut mode_opt: Option<String> = None;
            let mut safe_platform = String::new();
            let mut do_autofix = false;
            let mut strict = false;
            let mut upload_assets = false;
            let mut install_plugin = false;
            let mut preview_out: Option<String> = None;
            let mut out_rbxmx: Option<String> = None;
            let mut studio_content_opt: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" | "--input" => { i += 1; input_src = args.get(i).cloned(); }
                    "--var" | "-D" => {
                        i += 1;
                        if let Some(kv) = args.get(i) {
                            if let Some((k, v)) = kv.split_once('=') {
                                cli_vars.push((k.trim().to_string(), v.trim().to_string()));
                            }
                        }
                    }
                    "--name" | "--target-gui" => { i += 1; name_opt = args.get(i).cloned(); }
                    "--mode" => { i += 1; mode_opt = args.get(i).cloned(); }
                    "--safe" | "--safe-area" => { i += 1; safe_platform = args.get(i).cloned().unwrap_or_else(|| "roblox".into()); }
                    "--autofix" => { do_autofix = true; }
                    "--strict" => { strict = true; }
                    "--upload" => { upload_assets = true; }
                    "--install-plugin" => { install_plugin = true; }
                    "--preview" | "-o" => { i += 1; preview_out = args.get(i).cloned(); }
                    "--out-rbxmx" => { i += 1; out_rbxmx = args.get(i).cloned(); }
                    "--studio-content" => { i += 1; studio_content_opt = args.get(i).cloned(); }
                    s if !s.starts_with('-') && input_src.is_none() => { input_src = Some(s.to_string()); }
                    _ => {}
                }
                i += 1;
            }
            let raw_in = match input_src {
                Some(s) => s,
                None => { eprintln!("roblox-ui-import requires a .uidsl file or inline DSL string"); process::exit(1); }
            };
            let (raw_dsl, base_dir) = if raw_in == "-" {
                use std::io::Read;
                let mut buf = String::new();
                let _ = std::io::stdin().read_to_string(&mut buf);
                (buf, None)
            } else if std::path::Path::new(&raw_in).is_file() {
                let txt = fs::read_to_string(&raw_in).unwrap_or_else(|e| { eprintln!("Failed reading {}: {}", raw_in, e); process::exit(1); });
                let parent = std::path::Path::new(&raw_in).parent().map(|p| p.to_path_buf());
                (txt, parent)
            } else {
                (raw_in, None)
            };
            let dsl_code = if cli_vars.is_empty() {
                raw_dsl
            } else {
                let mut prefix = String::new();
                for (k, v) in &cli_vars {
                    let clean_k = k.trim_start_matches('$');
                    prefix.push_str(&format!("token ${} \"{}\"\n", clean_k, v.replace('"', "\\\"")));
                }
                format!("{}{}", prefix, raw_dsl)
            };
            let mut spec = ui_maker::build_ui_from_dsl("").0;
            let _rep = ui_maker::exec_ui_dsl_with_base(&mut spec, &dsl_code, base_dir.as_deref());
            if let Some(ref nm) = name_opt {
                if !nm.trim().is_empty() { spec.title = nm.trim().to_string(); }
            }
            if do_autofix {
                let _ = ui_maker::autofix_ui_spec(&mut spec, &safe_platform);
            }
            let mut audit_json = ui_maker::audit_ui_spec(&spec);
            if !safe_platform.is_empty() {
                let safe_issues = ui_maker::audit_ui_safe_areas(&spec, &safe_platform);
                if !safe_issues.is_empty() {
                    audit_json["safe_area_issues"] = serde_json::to_value(&safe_issues).unwrap_or_default();
                    audit_json["ok"] = serde_json::json!(false);
                }
            }
            if strict && !audit_json["ok"].as_bool().unwrap_or(false) {
                eprintln!("{}", serde_json::to_string_pretty(&audit_json).unwrap_or_default());
                process::exit(2);
            }
            if let Some(ref prev) = preview_out {
                let png = ui_maker::render_ui_grid_png(&spec);
                mcp_roblox::ensure_parent_dir(prev);
                if let Err(e) = fs::write(prev, &png) { eprintln!("Failed writing preview {}: {}", prev, e); process::exit(1); }
            }
            let export_opts = ui_maker::RobloxUiExportOptions {
                layout_mode: mode_opt,
                patch_target: name_opt,
                embed_animator: true,
                rasterize_shapes: true,
                ..Default::default()
            };
            let mut asset_map = std::collections::HashMap::new();
            if upload_assets {
                let cfg = match roblox_cloud::RobloxCloudConfig::from_env_or(None, None, false) {
                    Ok(c) => c,
                    Err(e) => { eprintln!("Open Cloud config error: {}", e); process::exit(1); }
                };
                if let Err(e) = ui_maker::upload_spec_assets_to_cloud(&spec, &cfg, &export_opts, &mut asset_map) {
                    eprintln!("Open Cloud upload failed: {}", e); process::exit(1);
                }
            }
            let plugin_path = if install_plugin {
                match ui_maker::install_roblox_studio_plugin() {
                    Ok(p) => Some(p.to_string_lossy().to_string()),
                    Err(e) => { eprintln!("Plugin install failed: {}", e); process::exit(1); }
                }
            } else {
                None
            };
            let rep = match ui_maker::stage_single_ui_for_studio(&spec, &asset_map, &export_opts, studio_content_opt.as_deref()) {
                Ok(r) => r,
                Err(e) => { eprintln!("Studio import failed: {}", e); process::exit(1); }
            };
            if let Some(ref cp) = out_rbxmx {
                mcp_roblox::ensure_parent_dir(cp);
                let _ = fs::copy(&rep.rbxmx_path, cp);
            }
            let out_json = serde_json::json!({
                "ok": true,
                "audit": audit_json,
                "preview_out": preview_out,
                "plugin_installed": plugin_path,
                "studio_stage": rep,
            });
            println!("{}", serde_json::to_string_pretty(&out_json).unwrap_or_default());
        }
        "roblox-plugin" => {
            let mut out_path = "MeshForgeStudioBridge.lua".to_string();
            let mut install_direct = false;
            let mut opts = game_export::RobloxPluginOptions::default();
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-h" | "--help" => {
                        println!("Usage: meshforge roblox-plugin [--install] [-o MeshForgeStudioBridge.lua|-] [--logo rbxassetid://...] [--url http://127.0.0.1:3131]");
                        return;
                    }
                    "--install" => { install_direct = true; }
                    "-o" | "--out" => { i += 1; if let Some(v) = args.get(i) { out_path = v.clone(); } }
                    "--logo" => { i += 1; if let Some(v) = args.get(i) { opts.logo_id = v.clone(); } }
                    "--url" => { i += 1; if let Some(v) = args.get(i) { opts.default_url = v.clone(); } }
                    _ => {}
                }
                i += 1;
            }
            if install_direct {
                match ui_maker::install_roblox_studio_plugin() {
                    Ok(p) => println!("INSTALLED ROBLOX STUDIO PLUGIN -> {}", p.display()),
                    Err(e) => { eprintln!("Plugin install error: {}", e); process::exit(1); }
                }
                return;
            }
            let src = game_export::build_unified_roblox_plugin_luau_ex(&opts);
            if out_path == "-" {
                print!("{}", src);
            } else {
                mcp_roblox::ensure_parent_dir(&out_path);
                if let Err(e) = fs::write(&out_path, &src) { eprintln!("Write error: {}", e); process::exit(1); }
                println!("EXPORTED UNIFIED ROBLOX STUDIO PLUGIN {} ({} bytes)", out_path, src.len());
            }
        }
        "qa-pack" => {
            cli_qa::run_qa_pack_cli(&args);
        }
        "query" => {
            let kind = args.get(2).map(|s| s.as_str()).unwrap_or("");
            if kind.is_empty() || kind == "--help" || kind == "-h" {
                println!("Usage: meshforge query <ray|clearance|contacts|bones|obj|stats|invariants|section|craft|lint> [args...] [-i scene.mforge|- | --dsl \"...\"] [--var k=v]");
                if kind.is_empty() { process::exit(1); }
                return;
            }
            let mut in_file: Option<String> = None;
            let mut dsl_opt: Option<String> = None;
            let mut q_args: Vec<String> = Vec::new();
            let mut cli_vars: Vec<(String, String)> = Vec::new();
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" | "-f" | "--file" => { i += 1; in_file = args.get(i).cloned(); }
                    "--var" | "-D" => { i += 1; if let Some(v) = args.get(i).and_then(|s| scene::include::parse_var_arg(s)) { cli_vars.push(v); } }
                    "--dsl" => { i += 1; dsl_opt = args.get(i).cloned(); }
                    _ => q_args.push(args[i].clone()),
                }
                i += 1;
            }
            let mut engine = SceneEngine::empty();
            engine.set_cli_vars(&cli_vars);
            let is_lint_query = matches!(kind.to_ascii_lowercase().as_str(), "lint" | "validate" | "dry_run");
            if is_lint_query {
                let mut combined = String::new();
                if let Some(ref p) = in_file {
                    if p.ends_with(".mf") || p.ends_with(".json") {
                        if let Err(e) = engine.load_input_file(p) { eprintln!("{}", e); process::exit(1); }
                    } else {
                        match fs::read_to_string(p) {
                            Ok(src) => combined.push_str(&src),
                            Err(e) => { eprintln!("Failed to read {}: {}", p, e); process::exit(1); }
                        }
                    }
                }
                if let Some(ref d) = dsl_opt {
                    if !combined.is_empty() { combined.push('\n'); }
                    combined.push_str(d);
                }
                if !q_args.is_empty() {
                    if !combined.is_empty() { combined.push('\n'); }
                    combined.push_str(&q_args.join(" "));
                }
                let v = engine.lint_dsl_json(&combined);
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
                if !v["ok"].as_bool().unwrap_or(false) { process::exit(1); }
                return;
            }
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
            let mut cli_vars: Vec<(String, String)> = Vec::new();
            let mut i = 2;
            while i < args.len() {
                if args[i] == "--help" || args[i] == "-h" {
                    println!("Usage: meshforge lint [\"<dsl>\"] [-f script.dsl | -i in.mforge|-] [--var k=v]");
                    return;
                } else if args[i] == "-i" || args[i] == "-f" || args[i] == "--file" {
                    i += 1;
                    in_file = args.get(i).cloned();
                } else if args[i] == "--var" || args[i] == "-D" {
                    i += 1;
                    if let Some(v) = args.get(i).and_then(|s| scene::include::parse_var_arg(s)) {
                        cli_vars.push(v);
                    }
                } else {
                    dsl_parts.push(args[i].clone());
                }
                i += 1;
            }
            let mut engine = SceneEngine::empty();
            engine.set_cli_vars(&cli_vars);
            let mut combined = String::new();
            if let Some(ref p) = in_file {
                if p == "-" {
                    use std::io::Read;
                    let mut buf = String::new();
                    if let Err(e) = std::io::stdin().read_to_string(&mut buf) {
                        eprintln!("Failed reading stdin: {}", e);
                        process::exit(1);
                    }
                    engine.base_dir = std::env::current_dir().ok();
                    combined.push_str(&buf);
                } else if p.ends_with(".mf") || p.ends_with(".json") {
                    if let Err(e) = engine.load_input_file(p) { eprintln!("{}", e); process::exit(1); }
                } else {
                    engine.base_dir = std::path::Path::new(p).parent().map(|pp| pp.to_path_buf());
                    match fs::read_to_string(p) {
                        Ok(src) => combined.push_str(&src),
                        Err(e) => { eprintln!("Failed to read {}: {}", p, e); process::exit(1); }
                    }
                }
            }
            let inline = dsl_parts.join(" ");
            if !inline.trim().is_empty() {
                if !combined.is_empty() { combined.push('\n'); }
                combined.push_str(&inline);
            }
            let v = engine.lint_dsl_json(&combined);
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            if !v["ok"].as_bool().unwrap_or(false) {
                process::exit(1);
            }
        }
        "check" | "preflight" => {
            let mut in_file: Option<String> = None;
            let mut dsl_parts: Vec<String> = Vec::new();
            let mut cli_vars: Vec<(String, String)> = Vec::new();
            let mut strict = false;
            let mut time_opt: Option<f32> = None;
            let mut aspect_opt: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--help" | "-h" => {
                        println!("Usage: meshforge check [-i in.mforge|- | --dsl \"...\"] [--var k=v] [--time 0.5] [--aspect 16:9] [--strict]");
                        return;
                    }
                    "-i" | "-f" | "--file" => { i += 1; in_file = args.get(i).cloned(); }
                    "--dsl" => { i += 1; if let Some(d) = args.get(i) { dsl_parts.push(d.clone()); } }
                    "--var" | "-D" => { i += 1; if let Some(v) = args.get(i).and_then(|s| scene::include::parse_var_arg(s)) { cli_vars.push(v); } }
                    "--time" | "-t" => { i += 1; time_opt = args.get(i).and_then(|s| s.parse::<f32>().ok()); }
                    "--aspect" => { i += 1; aspect_opt = args.get(i).cloned(); }
                    "--strict" => strict = true,
                    other => dsl_parts.push(other.to_string()),
                }
                i += 1;
            }
            let mut engine = SceneEngine::empty();
            engine.set_cli_vars(&cli_vars);
            let mut dsl_errors: Vec<String> = Vec::new();
            if let Some(ref p) = in_file {
                if let Err(e) = engine.load_input_file(p) {
                    dsl_errors.push(e);
                }
            }
            let inline = dsl_parts.join(" ");
            if !inline.trim().is_empty() {
                let rep = engine.exec(&inline);
                dsl_errors.extend(rep.errors);
            }
            let t = time_opt.unwrap_or(engine.state.timeline.time).max(0.0);
            engine.state.timeline.time = t;
            let mut q_args: Vec<String> = Vec::new();
            if let Some(ar) = aspect_opt {
                q_args.push(format!("aspect={}", ar));
            }
            let mut v = engine.query_audit_json(&q_args, t);
            v["dsl_errors"] = serde_json::json!(dsl_errors);
            if !dsl_errors.is_empty() {
                v["ok"] = serde_json::json!(false);
            }
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            if strict && !v["ok"].as_bool().unwrap_or(false) {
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
        other => {
            if let Some(sug) = cli_dx::suggest_command(other) {
                eprintln!("Unknown command '{}'. Did you mean '{}'?\nRun `meshforge --help` to see all commands.", other, sug);
            } else {
                eprintln!("Unknown command '{}'. Run `meshforge --help` to see all commands.", other);
            }
            process::exit(1);
        }
    }
}


#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_upgrades;
#[cfg(test)]
mod tests_sfx;
#[cfg(test)]
mod tests_video;
#[cfg(test)]
mod tests_pillars;
#[cfg(test)]
mod tests_ui_parity;
#[cfg(test)]
mod tests_stylized_roblox;
