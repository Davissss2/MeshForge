//! CLI (`meshforge video`) and `meshforge batch` entrypoints for the native video engine.

use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use serde_json::Value;

use crate::scene::{self, SceneEngine};
use super::pipeline::{AudioMode, VideoOptions};
use super::sequencer::StoryboardSpec;
use super::{render_scene_video, render_storyboard_video};

/// CLI entrypoint for `meshforge video ...`.
pub fn run_video_cli(args: &[String]) {
    if args.len() < 3 || args.iter().any(|a| a == "-h" || a == "--help") {
        println!(
            "Usage: meshforge video (-i scene.mforge | --dsl \"...\" | --storyboard board.json) -o out.mp4|out.webm|out.avi|out.gif [--fps 24|30|60] [--res 1280x720] [--quality draft|high|ultra] [--pathtrace --samples 16] [--motion-blur 4] [--shutter 0.5] [--audio auto|track.wav|none] [--crf 18] [--keep-frames dir/] [--clip name] [--dur secs] [--var k=v]"
        );
        return;
    }
    let mut in_file: Option<String> = None;
    let mut dsl_inline: Option<String> = None;
    let mut storyboard_path: Option<String> = None;
    let mut cli_vars: Vec<(String, String)> = Vec::new();
    let mut opts = VideoOptions::default();

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "-i" | "-f" | "--file" => { i += 1; in_file = args.get(i).cloned(); }
            "--dsl" => { i += 1; dsl_inline = args.get(i).cloned(); }
            "--storyboard" | "--board" => { i += 1; storyboard_path = args.get(i).cloned(); }
            "-o" | "--out" => { i += 1; if let Some(v) = args.get(i) { opts.out_path = v.clone(); } }
            "--fps" => { i += 1; if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) { opts.fps = v; } }
            "--res" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    if let Some((ws, hs)) = v.split_once('x').or_else(|| v.split_once('X')) {
                        if let Ok(w) = ws.trim().parse::<u32>() { opts.width = w; }
                        if let Ok(h) = hs.trim().parse::<u32>() { opts.height = h; }
                    } else if let Ok(w) = v.trim().parse::<u32>() {
                        opts.width = w;
                        opts.height = (w * 9 / 16).max(64);
                    }
                }
            }
            "--w" | "--width" => { i += 1; if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) { opts.width = v; } }
            "--h" | "--height" => { i += 1; if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) { opts.height = v; } }
            "--quality" | "-q" => { i += 1; if let Some(v) = args.get(i) { opts.quality = v.clone(); } }
            "--pathtrace" | "--pt" => opts.pathtrace = true,
            "--samples" | "--spp" => { i += 1; if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) { opts.samples = v; } }
            "--motion-blur" | "--mblur" => {
                if let Some(next) = args.get(i + 1).and_then(|s| s.parse::<u32>().ok()) {
                    opts.motion_blur = next;
                    i += 1;
                } else {
                    opts.motion_blur = 4;
                }
            }
            "--shutter" => { i += 1; if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) { opts.shutter = v; } }
            "--audio" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    opts.audio = match v.to_ascii_lowercase().as_str() {
                        "none" | "off" | "0" => AudioMode::None,
                        "auto" => AudioMode::Auto,
                        _ => AudioMode::File(v.clone()),
                    };
                }
            }
            "--crf" => { i += 1; if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) { opts.crf = v; } }
            "--keep-frames" => { i += 1; opts.keep_frames = args.get(i).cloned(); }
            "--clip" => { i += 1; opts.clip = args.get(i).cloned(); }
            "--dur" | "--duration" => { i += 1; opts.duration_override = args.get(i).and_then(|s| s.parse().ok()); }
            "--var" | "-D" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| scene::include::parse_var_arg(s)) {
                    cli_vars.push(v);
                }
            }
            "--quiet" => opts.quiet = true,
            other => {
                if in_file.is_none() && storyboard_path.is_none() {
                    if other.to_ascii_lowercase().ends_with(".json") {
                        storyboard_path = Some(other.to_string());
                    } else {
                        in_file = Some(other.to_string());
                    }
                }
            }
        }
        i += 1;
    }

    let res = if let Some(ref sb_p) = storyboard_path {
        let raw = match fs::read_to_string(sb_p) {
            Ok(s) => s,
            Err(e) => { eprintln!("Failed reading storyboard {}: {}", sb_p, e); process::exit(1); }
        };
        let spec: StoryboardSpec = match serde_json::from_str(&raw) {
            Ok(s) => s,
            Err(e) => { eprintln!("Invalid storyboard JSON {}: {}", sb_p, e); process::exit(1); }
        };
        render_storyboard_video(&spec, Path::new(sb_p).parent(), &opts)
    } else {
        let mut engine = SceneEngine::empty();
        engine.set_cli_vars(&cli_vars);
        if let Some(ref f) = in_file {
            if let Err(e) = engine.load_input_file(f) {
                eprintln!("{}", e);
                process::exit(1);
            }
        }
        if let Some(ref d) = dsl_inline {
            let rep = engine.exec(d);
            if !rep.errors.is_empty() {
                eprintln!("DSL errors: {}", rep.errors.join(" | "));
                process::exit(1);
            }
        }
        render_scene_video(&engine, &opts)
    };

    match res {
        Ok(r) => println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default()),
        Err(e) => {
            eprintln!("video error: {}", e);
            process::exit(1);
        }
    }
}

/// Run a `"storyboard"` or `"video"` job inside `meshforge batch <jobs.json>`.
pub fn run_batch_video_job(
    label: &str,
    job: &Value,
    resolve_rel: &dyn Fn(&str) -> String,
    resolve_out: &dyn Fn(&str) -> String,
    manifest_dir: Option<&Path>,
) -> Result<String, String> {
    let mut opts = VideoOptions::default();
    opts.out_path = resolve_out(job.get("out").and_then(|v| v.as_str()).unwrap_or(&format!("{}.avi", label)));
    if let Some(w) = job.get("width").or_else(|| job.get("res")).and_then(|v| v.as_u64()) { opts.width = w as u32; }
    if let Some(h) = job.get("height").and_then(|v| v.as_u64()) { opts.height = h as u32; }
    if let Some(fps) = job.get("fps").and_then(|v| v.as_u64()) { opts.fps = fps as u32; }
    if let Some(q) = job.get("quality").and_then(|v| v.as_str()) { opts.quality = q.to_string(); }
    if let Some(pt) = job.get("pathtrace").and_then(|v| v.as_bool()) { opts.pathtrace = pt; }
    if let Some(spp) = job.get("samples").and_then(|v| v.as_u64()) { opts.samples = spp as u32; }
    if let Some(mb) = job.get("motion_blur").and_then(|v| v.as_u64()) { opts.motion_blur = mb as u32; }
    if let Some(sh) = job.get("shutter").and_then(|v| v.as_f64()) { opts.shutter = sh as f32; }
    if let Some(crf) = job.get("crf").and_then(|v| v.as_u64()) { opts.crf = crf as u32; }
    if let Some(kf) = job.get("keep_frames").and_then(|v| v.as_str()) { opts.keep_frames = Some(resolve_out(kf)); }
    if let Some(cl) = job.get("clip").and_then(|v| v.as_str()) { opts.clip = Some(cl.to_string()); }
    if let Some(dur) = job.get("duration").and_then(|v| v.as_f64()) { opts.duration_override = Some(dur as f32); }
    if let Some(q) = job.get("quiet").and_then(|v| v.as_bool()) { opts.quiet = q; }
    if let Some(aud) = job.get("audio").and_then(|v| v.as_str()) {
        opts.audio = match aud.to_ascii_lowercase().as_str() {
            "none" | "off" | "0" => AudioMode::None,
            "auto" => AudioMode::Auto,
            _ => AudioMode::File(resolve_rel(aud)),
        };
    }

    let res = if let Some(sb) = job.get("storyboard") {
        let (spec, bdir): (StoryboardSpec, Option<PathBuf>) = if let Some(p) = sb.as_str() {
            let rp = resolve_rel(p);
            let raw = fs::read_to_string(&rp).map_err(|e| format!("reading {}: {}", rp, e))?;
            let s = serde_json::from_str(&raw).map_err(|e| format!("storyboard json: {}", e))?;
            (s, Path::new(&rp).parent().map(|d| d.to_path_buf()))
        } else {
            let s = serde_json::from_value(sb.clone()).map_err(|e| format!("storyboard object: {}", e))?;
            (s, manifest_dir.map(|d| d.to_path_buf()))
        };
        render_storyboard_video(&spec, bdir.as_deref(), &opts)?
    } else {
        let mut eng = SceneEngine::empty();
        if let Some(vars_obj) = job.get("vars").and_then(|v| v.as_object()) {
            let vars: Vec<(String, String)> = vars_obj
                .iter()
                .map(|(k, v)| (k.clone(), v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string())))
                .collect();
            eng.set_cli_vars(&vars);
        }
        if let Some(inp) = job.get("video").or_else(|| job.get("input")).and_then(|v| v.as_str()) {
            let rp = resolve_rel(inp);
            eng.load_input_file(&rp)?;
        }
        if let Some(dsl) = job.get("dsl").and_then(|v| v.as_str()) {
            let rep = eng.exec(dsl);
            if !rep.errors.is_empty() {
                return Err(format!("DSL errors: {}", rep.errors.join(" | ")));
            }
        }
        render_scene_video(&eng, &opts)?
    };
    Ok(format!("{} -> {} ({}x{}, {}f@{}fps, {} bytes)", label, res.out_path, res.width, res.height, res.frames, res.fps, res.bytes))
}
