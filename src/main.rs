#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod anim;
mod export;
mod game_export;
mod lod;
mod math;
mod mcp;
mod mesh;
mod particles;
mod pathtrace;
mod presets;
mod render;
mod rig;
mod scene;
mod sdf;
mod server;
mod textures;
mod vfx;

use std::env;
use std::fs;
use std::process;

use export::{export_glb, export_obj, export_stl};
use game_export::{export_game_dir, export_game_zip};
use pathtrace::pathtrace_png_ex;
use presets::list_presets;
use render::{render_png_ex, render_sheet_png};
use scene::{SceneEngine, AI_COMPACT_SPEC};
use textures::{encode_png, generate_texture_maps, TextureRecipe};
use vfx::{render_vfx_flipbook_png, vfx_template_stack};

fn print_help() {
    println!(
        r#"MeshForge 0.2 - Ultra-lightweight Headless 3D Studio & PBR Engine for AI Agents
Single binary: CSG Booleans + AI Layout + Headless CLI + MCP + Software PBR Renderer + Embedded WebGL2 UI

USAGE:
  meshforge                                 Launch Desktop Studio window (default port 3131)
  meshforge ui [--port 3131] [--no-open]    Start Studio HTTP/SSE server (+ optional app window)
  meshforge exec "<dsl>" [-i in.mforge] [-o out.glb|obj|stl|png|mforge] [--res 512] [--quality draft|high|ultra] [--sheet] [--pathtrace] [--samples 32]
                                            Headless one-shot 3D model build & export (up to 4K + 2K textures)
  meshforge tex "<recipe>" [--res 1024] -o prefix
                                            Headless procedural PBR texture set up to 2048px (_albedo/_normal/_roughness.png)
  meshforge vfx <template|in.mforge> [-o flipbook.png] [--stack id] [--cols 4] [--rows 4] [--res 128] [--dur 2.0]
                                            Export AAA layered VFX spritesheet / flipbook atlas PNG
  meshforge export-game <godot|unreal|roblox> [-i in.mforge | --preset hero_rig] -o <pack.zip|out_dir> [--name asset]
                                            Export complete game-engine bundle (.glb + LODs + shaders/HLSL/Luau/rbxmx + ORM + flipbooks)
  meshforge render [-i in.mforge] -o out.png [--time 0.5] [--res 512] [--quality draft|high|ultra] [--sheet] [--pathtrace] [--samples 32]
                                            Headless GGX rasterizer or BVH Monte Carlo Path Tracer (--pathtrace)
  meshforge mcp [--live 127.0.0.1:3131]     Run MCP JSON-RPC 2.0 stdio server (bidirectional --live sync)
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

fn export_by_ext(
    engine: &SceneEngine,
    out_path: &str,
    res: u32,
    sheet: bool,
    pathtrace: bool,
    samples: u32,
    min_tex_res: u32,
    shadow_res: usize,
) -> Result<usize, String> {
    let ext = out_path.rsplit('.').next().unwrap_or("glb").to_lowercase();
    match ext.as_str() {
        "obj" => {
            let s = export_obj(engine);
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
            let b = if sheet {
                render_sheet_png(engine, res)
            } else if pathtrace {
                pathtrace_png_ex(engine, res, (res * 3 / 4).max(64), samples, min_tex_res)
            } else {
                render_png_ex(engine, res, (res * 3 / 4).max(64), min_tex_res, shadow_res)
            };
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
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("ui");

    // Windows: GUI subsystem prevents black CMD window on double-click;
    // attach parent console cleanly when invoked with CLI commands from a terminal.
    #[cfg(all(windows, not(test)))]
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
        "spec" => println!("{}", AI_COMPACT_SPEC),
        "presets" => {
            for (name, desc) in list_presets() {
                println!("{:<12} {}", name, desc);
            }
        }
        "ui" => {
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
                if let Ok(dsl) = fs::read_to_string(&path) {
                    engine = SceneEngine::empty();
                    engine.exec(&dsl);
                }
            }
            if let Err(e) = server::run_server(port, engine, open_app) {
                eprintln!("Server error: {}", e);
                process::exit(1);
            }
        }
        "exec" => {
            let mut dsl_parts: Vec<String> = Vec::new();
            let mut in_file: Option<String> = None;
            let mut out_files: Vec<String> = Vec::new();
            let mut res_opt: Option<u32> = None;
            let mut quality = "draft".to_string();
            let mut sheet = false;
            let mut pt = false;
            let mut spp_opt: Option<u32> = None;
            let mut time_opt: Option<f32> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_file = args.get(i).cloned(); }
                    "-o" => { i += 1; if let Some(o) = args.get(i) { out_files.push(o.clone()); } }
                    "--res" => { i += 1; if let Some(r) = args.get(i) { res_opt = r.parse().ok(); } }
                    "--quality" | "-q" => { i += 1; if let Some(q) = args.get(i) { quality = q.clone(); } }
                    "--sheet" => sheet = true,
                    "--pathtrace" | "--pt" | "--cycles" => pt = true,
                    "--samples" | "--spp" => { i += 1; if let Some(s) = args.get(i) { spp_opt = s.parse().ok(); } }
                    "--time" | "-t" => { i += 1; if let Some(tv) = args.get(i) { time_opt = tv.parse().ok(); } }
                    other => dsl_parts.push(other.to_string()),
                }
                i += 1;
            }
            let (res, use_pt, samples, min_tex, sh_res) = quality_settings(&quality, res_opt, pt, spp_opt);
            let mut engine = SceneEngine::empty();
            if let Some(path) = in_file {
                match fs::read_to_string(&path) {
                    Ok(content) => { engine.exec(&content); }
                    Err(e) => { eprintln!("Failed reading {}: {}", path, e); process::exit(1); }
                }
            }
            let script = dsl_parts.join(" ");
            if !script.is_empty() {
                let rep = engine.exec(&script);
                if !rep.errors.is_empty() { eprintln!("Errors: {}", rep.errors.join(" | ")); }
            }
            if let Some(t) = time_opt {
                engine.state.timeline.time = t.max(0.0);
            }
            println!("{}", engine.summarize());
            for out in out_files {
                match export_by_ext(&engine, &out, res, sheet, use_pt, samples, min_tex, sh_res) {
                    Ok(n) => println!("EXPORTED {} ({} bytes)", out, n),
                    Err(e) => { eprintln!("Export {} failed: {}", out, e); process::exit(1); }
                }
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
            fs::write(&p_a, encode_png(maps.width, maps.height, &maps.albedo)).unwrap();
            fs::write(&p_n, encode_png(maps.width, maps.height, &maps.normal)).unwrap();
            fs::write(&p_r, encode_png(maps.width, maps.height, &maps.roughness)).unwrap();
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
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "-o" => { i += 1; if let Some(o) = args.get(i) { out_file = o.clone(); } }
                    "--stack" => { i += 1; stack_name = args.get(i).cloned(); }
                    "--cols" => { i += 1; if let Some(v) = args.get(i) { cols = v.parse().unwrap_or(4); } }
                    "--rows" => { i += 1; if let Some(v) = args.get(i) { rows = v.parse().unwrap_or(4); } }
                    "--res" => { i += 1; if let Some(v) = args.get(i) { cell_res = v.parse().unwrap_or(128); } }
                    "--dur" => { i += 1; if let Some(v) = args.get(i) { dur_opt = v.parse().ok(); } }
                    _ => {}
                }
                i += 1;
            }
            let stack = if std::path::Path::new(src).exists() {
                let mut eng = SceneEngine::empty();
                let dsl = fs::read_to_string(src).expect("failed reading scene file");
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
            let png = render_vfx_flipbook_png(&stack, cols, rows, cell_res, dur);
            fs::write(&out_file, &png).expect("failed writing flipbook PNG");
            println!("EXPORTED VFX FLIPBOOK {} ({}x{} cells @ {}px, {} bytes)", out_file, cols, rows, cell_res, png.len());
        }
        "export-game" | "game" => {
            let target = args.get(2).map(|s| s.as_str()).unwrap_or("godot");
            let mut in_file: Option<String> = None;
            let mut preset_opt: Option<String> = None;
            let mut out_path = format!("meshforge_{}.zip", target);
            let mut asset_name = "meshforge_asset".to_string();
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_file = args.get(i).cloned(); }
                    "--preset" | "-p" => { i += 1; preset_opt = args.get(i).cloned(); }
                    "-o" => { i += 1; if let Some(o) = args.get(i) { out_path = o.clone(); } }
                    "--name" => { i += 1; if let Some(n) = args.get(i) { asset_name = n.clone(); } }
                    _ => {}
                }
                i += 1;
            }
            let mut engine = SceneEngine::default();
            if let Some(ref p) = preset_opt {
                engine = SceneEngine::empty();
                engine.exec(&format!("preset {}", p));
                if asset_name == "meshforge_asset" { asset_name = p.clone(); }
            } else if let Some(ref path) = in_file {
                engine = SceneEngine::empty();
                let content = fs::read_to_string(path).expect("failed reading input file");
                engine.exec(&content);
            }
            if out_path.to_lowercase().ends_with(".zip") {
                let bytes = export_game_zip(&engine, target, &asset_name);
                fs::write(&out_path, &bytes).expect("failed writing game pack zip");
                println!("EXPORTED {} GAME PACK {} ({} bytes)", target.to_uppercase(), out_path, bytes.len());
            } else {
                match export_game_dir(&engine, target, &asset_name, &out_path) {
                    Ok(n) => println!("EXPORTED {} GAME FOLDER {} ({} bytes)", target.to_uppercase(), out_path, n),
                    Err(e) => { eprintln!("Export failed: {}", e); process::exit(1); }
                }
            }
        }
        "render" => {
            let mut in_file: Option<String> = None;
            let mut out_file = "render.png".to_string();
            let mut res_opt: Option<u32> = None;
            let mut quality = "draft".to_string();
            let mut sheet = false;
            let mut pt = false;
            let mut spp_opt: Option<u32> = None;
            let mut time_opt: Option<f32> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_file = args.get(i).cloned(); }
                    "-o" => { i += 1; if let Some(o) = args.get(i) { out_file = o.clone(); } }
                    "--res" => { i += 1; if let Some(r) = args.get(i) { res_opt = r.parse().ok(); } }
                    "--quality" | "-q" => { i += 1; if let Some(q) = args.get(i) { quality = q.clone(); } }
                    "--sheet" => sheet = true,
                    "--pathtrace" | "--pt" | "--cycles" => pt = true,
                    "--samples" | "--spp" => { i += 1; if let Some(s) = args.get(i) { spp_opt = s.parse().ok(); } }
                    "--time" | "-t" => { i += 1; if let Some(tv) = args.get(i) { time_opt = tv.parse().ok(); } }
                    _ => {}
                }
                i += 1;
            }
            let (res, use_pt, samples, min_tex, sh_res) = quality_settings(&quality, res_opt, pt, spp_opt);
            let mut engine = SceneEngine::default();
            if let Some(path) = in_file {
                engine = SceneEngine::empty();
                let content = fs::read_to_string(&path).expect("failed reading input file");
                engine.exec(&content);
            }
            if let Some(t) = time_opt {
                engine.state.timeline.time = t.max(0.0);
            }
            let png = if sheet {
                render_sheet_png(&engine, res)
            } else if use_pt {
                pathtrace_png_ex(&engine, res, (res * 3 / 4).max(64), samples, min_tex)
            } else {
                render_png_ex(&engine, res, (res * 3 / 4).max(64), min_tex, sh_res)
            };
            fs::write(&out_file, &png).expect("failed writing PNG");
            println!("RENDERED {} ({} bytes{})", out_file, png.len(), if sheet { ", 4-view sheet" } else { "" });
        }
        "mcp" => {
            let mut live_addr: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                if args[i] == "--live" { i += 1; live_addr = args.get(i).cloned(); }
                i += 1;
            }
            mcp::run_mcp_stdio(live_addr);
        }
        _ => { print_help(); process::exit(1); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lod::decimate_mesh;
    use crate::mesh::{create_primitive, Mesh};
    use crate::particles::{evaluate_emitter, EmitterDef};
    use crate::vfx::{evaluate_vfx_frame, render_vfx_flipbook_png, vfx_template_stack};

    #[test]
    fn test_glb_roundtrip_import_export() {
        let mut eng = SceneEngine::empty();
        eng.exec("rbox crate 1,1,1,0.1,3 @0,0.5,0; collider crate convex; morph crate puff inflate 0.1");
        let glb = export_glb(&eng);
        assert!(glb.len() > 100 && &glb[0..4] == b"glTF");
        let imported = Mesh::from_glb(&glb).expect("GLB import should succeed");
        assert!(imported.positions.len() >= 24);
        assert!(imported.indices.len() >= 36);
    }

    #[test]
    fn test_decimate_reduces_triangles() {
        let sph = create_primitive("sphere", &["1".into(), "32".into(), "20".into()]);
        let orig_tris = sph.indices.len() / 3;
        let lod = decimate_mesh(&sph, 0.35);
        let new_tris = lod.indices.len() / 3;
        assert!(new_tris > 12 && new_tris < orig_tris);
    }

    #[test]
    fn test_rig_ik_root_motion_and_skinning() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec("preset hero_rig; rig hero root_motion; ik hero hand_r @-0.3,1.5,0.5");
        assert!(rep.errors.is_empty(), "errors: {:?}", rep.errors);
        let rig = eng.state.rigs.get("hero").expect("hero rig exists");
        assert_eq!(rig.bones[0].name, "root");
        let built = eng.build_all_meshes();
        assert!(!built.is_empty());
    }

    #[test]
    fn test_vfx_compositor_flipbook_and_particles() {
        let stack = vfx_template_stack("fireball", "fb");
        let frame = evaluate_vfx_frame(&stack, 0.5, 64);
        assert_eq!(frame.rgba.len(), 64 * 64 * 4);
        let png = render_vfx_flipbook_png(&stack, 2, 2, 32, 2.0);
        assert_eq!(&png[0..4], b"\x89PNG");
        let em = EmitterDef::template("sp", "burst", [0.0, 1.0, 0.0]);
        let pts = evaluate_emitter(&em, 0.25);
        assert!(!pts.is_empty());
    }

    #[test]
    fn test_multi_engine_game_packs() {
        let mut eng = SceneEngine::empty();
        eng.exec("preset hero_rig; emitter sp sparks @0,1,0; terrain ground 8,8,1,0.5,16,1");
        for target in ["godot", "unreal", "roblox"] {
            let zip = export_game_zip(&eng, target, "hero_test");
            assert!(zip.len() > 2048, "{} zip too small", target);
            assert_eq!(&zip[0..4], b"PK\x03\x04", "{} invalid ZIP magic", target);
        }
    }

    #[test]
    fn test_r15_mixamo_and_all_new_presets() {
        for pname in ["roblox_r15", "boss_dragon", "sci_fi_rifle", "dungeon_kit", "vfx_lightning", "vfx_heal"] {
            let mut eng = SceneEngine::empty();
            let rep = eng.exec(&format!("preset {}", pname));
            assert!(rep.errors.is_empty(), "preset {} errors: {:?}", pname, rep.errors);
            assert!(!eng.build_all_meshes().is_empty(), "preset {} built 0 meshes", pname);
        }
        let mut eng = SceneEngine::empty();
        let rep = eng.exec("rig m mixamo h=1.8; anim_preset m slash");
        assert!(rep.errors.is_empty());
        assert!(eng.state.rigs["m"].bones.iter().any(|b| b.name == "mixamorig:Hips"));
    }

    #[test]
    fn test_glass_cloth_and_sculpt_brush() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec("preset crystal_potion");
        assert!(rep.errors.is_empty());
        let glb = export_glb(&eng);
        let jlen = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        let gstr = std::str::from_utf8(&glb[20..20 + jlen]).unwrap();
        assert!(gstr.contains("KHR_materials_transmission"));

        let mut eng2 = SceneEngine::empty();
        let rep2 = eng2.exec("preset knight_banner; brush banner_cloth inflate @0,1.8,0.2 r=0.4 s=0.1");
        assert!(rep2.errors.is_empty(), "errors: {:?}", rep2.errors);
    }

    #[test]
    fn test_pixel_art_outline_and_cannon_preset() {
        let mut eng = SceneEngine::empty();
        let rep = eng.exec("preset pixel_cannon");
        assert!(rep.errors.is_empty(), "pixel_cannon errors: {:?}", rep.errors);
        assert_eq!(eng.state.env, "icon");
        let glb = export_glb(&eng);
        let jlen = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        let gstr = std::str::from_utf8(&glb[20..20 + jlen]).unwrap();
        assert!(gstr.contains("\"magFilter\":9728"), "expected GL_NEAREST sampler in GLB");
        assert!(gstr.contains("emissiveTexture"), "expected per-pixel emissiveTexture in GLB");
        let png = crate::render::render_png(&eng, 256, 256);
        assert!(png.len() > 2000 && &png[0..4] == b"\x89PNG");
    }
}
