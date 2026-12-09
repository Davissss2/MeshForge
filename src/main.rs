mod export;
mod math;
mod mcp;
mod mesh;
mod pathtrace;
mod presets;
mod render;
mod scene;
mod sdf;
mod server;
mod textures;

use std::env;
use std::fs;
use std::process;

use export::{export_glb, export_obj, export_stl};
use pathtrace::pathtrace_png;
use presets::list_presets;
use render::{render_png, render_sheet_png};
use scene::{SceneEngine, AI_COMPACT_SPEC};
use textures::{encode_png, generate_texture_maps, TextureRecipe};

fn print_help() {
    println!(
        r#"MeshForge 0.2 - Ultra-lightweight Headless 3D Studio & PBR Engine for AI Agents
Single binary: CSG Booleans + AI Layout + Headless CLI + MCP + Software PBR Renderer + Embedded WebGL2 UI

USAGE:
  meshforge                                 Launch Desktop Studio window (default port 3131)
  meshforge ui [--port 3131] [--no-open]    Start Studio HTTP/SSE server (+ optional app window)
  meshforge exec "<dsl>" [-i in.mforge] [-o out.glb|obj|stl|png|mforge] [--res 512] [--sheet] [--pathtrace] [--samples 32]
                                            Headless one-shot 3D model build & export
  meshforge tex "<recipe>" -o prefix        Headless procedural PBR texture set (_albedo/_normal/_roughness.png)
  meshforge render [-i in.mforge] -o out.png [--res 512] [--sheet] [--pathtrace] [--samples 32]
                                            Headless multithreaded GGX rasterizer or BVH Monte Carlo Path Tracer (--pathtrace)
  meshforge mcp [--live 127.0.0.1:3131]     Run MCP JSON-RPC 2.0 stdio server (bidirectional --live sync)
  meshforge presets                         List built-in parametric 3D presets
  meshforge spec                            Print compact ~290-token Micro-DSL spec for LLMs"#
    );
}

fn export_by_ext(engine: &SceneEngine, out_path: &str, res: u32, sheet: bool, pathtrace: bool, samples: u32) -> Result<usize, String> {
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
                pathtrace_png(engine, res, (res * 3 / 4).max(64), samples)
            } else {
                render_png(engine, res, (res * 3 / 4).max(64))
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
            let mut res = 512u32;
            let mut sheet = false;
            let mut pt = false;
            let mut samples = 32u32;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_file = args.get(i).cloned(); }
                    "-o" => { i += 1; if let Some(o) = args.get(i) { out_files.push(o.clone()); } }
                    "--res" => { i += 1; if let Some(r) = args.get(i) { res = r.parse().unwrap_or(512); } }
                    "--sheet" => sheet = true,
                    "--pathtrace" | "--pt" | "--cycles" => pt = true,
                    "--samples" | "--spp" => { i += 1; if let Some(s) = args.get(i) { samples = s.parse().unwrap_or(32); } }
                    other => dsl_parts.push(other.to_string()),
                }
                i += 1;
            }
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
            println!("{}", engine.summarize());
            for out in out_files {
                match export_by_ext(&engine, &out, res, sheet, pt, samples) {
                    Ok(n) => println!("EXPORTED {} ({} bytes)", out, n),
                    Err(e) => { eprintln!("Export {} failed: {}", out, e); process::exit(1); }
                }
            }
        }
        "tex" => {
            let recipe_str = args.get(2).map(|s| s.as_str()).unwrap_or("brick:#a64432,#d6cfc2,s=4,b=0.7");
            let mut prefix = "texture".to_string();
            let mut i = 3;
            while i < args.len() {
                if args[i] == "-o" { i += 1; if let Some(p) = args.get(i) { prefix = p.clone(); } }
                i += 1;
            }
            let rec = TextureRecipe::parse(recipe_str);
            let maps = generate_texture_maps(&rec);
            let p_a = format!("{}_albedo.png", prefix);
            let p_n = format!("{}_normal.png", prefix);
            let p_r = format!("{}_roughness.png", prefix);
            fs::write(&p_a, encode_png(maps.width, maps.height, &maps.albedo)).unwrap();
            fs::write(&p_n, encode_png(maps.width, maps.height, &maps.normal)).unwrap();
            fs::write(&p_r, encode_png(maps.width, maps.height, &maps.roughness)).unwrap();
            println!("GENERATED {}x{} -> {}, {}, {}", maps.width, maps.height, p_a, p_n, p_r);
        }
        "render" => {
            let mut in_file: Option<String> = None;
            let mut out_file = "render.png".to_string();
            let mut res = 512u32;
            let mut sheet = false;
            let mut pt = false;
            let mut samples = 32u32;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-i" => { i += 1; in_file = args.get(i).cloned(); }
                    "-o" => { i += 1; if let Some(o) = args.get(i) { out_file = o.clone(); } }
                    "--res" => { i += 1; if let Some(r) = args.get(i) { res = r.parse().unwrap_or(512); } }
                    "--sheet" => sheet = true,
                    "--pathtrace" | "--pt" | "--cycles" => pt = true,
                    "--samples" | "--spp" => { i += 1; if let Some(s) = args.get(i) { samples = s.parse().unwrap_or(32); } }
                    _ => {}
                }
                i += 1;
            }
            let mut engine = SceneEngine::default();
            if let Some(path) = in_file {
                engine = SceneEngine::empty();
                let content = fs::read_to_string(&path).expect("failed reading input file");
                engine.exec(&content);
            }
            let png = if sheet {
                render_sheet_png(&engine, res)
            } else if pt {
                pathtrace_png(&engine, res, (res * 3 / 4).max(64), samples)
            } else {
                render_png(&engine, res, (res * 3 / 4).max(64))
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
