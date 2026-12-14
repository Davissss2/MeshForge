//! Native Zero-Dep Video & Storyboard Engine (`meshforge video` + MCP `scene_video`).
//! - Zero-dep outputs (always available): MJPEG AVI with embedded PCM 16-bit WAV audio (`.avi`),
//!   scene-adaptive 256-color GIF89a (`.gif`).
//! - Cinema H.264 / VP9 / ProRes (`.mp4`, `.webm`, `.mov`) via auto-detected `ffmpeg` stdin pipe
//!   (zero temp PNGs on disk!) with automatic fallback to native `.avi` if `ffmpeg` is missing.

pub mod avi;
pub mod jpeg;
pub mod pipeline;
pub mod sequencer;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::mcp_roblox::ensure_parent_dir;
use crate::render::encode_animated_gif;
use crate::scene::{self, SceneEngine};
use crate::sfx::{encode_wav, AudioBuffer, WavBitDepth};
use crate::textures::encode_png;
use avi::mux_mjpeg_avi;
use jpeg::encode_jpeg_rgba;
pub use pipeline::{
    format_progress_line, render_video_frame_rgba, resolve_scene_audio, stream_scene_frames,
    AudioMode, VideoOptions,
};
pub use sequencer::{
    apply_transition_rgba, eval_cam_path, eval_camera_sequence, parse_cam_path_cmd,
    parse_timed_shot_cmd, StoryboardClip, StoryboardSpec,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VideoResult {
    pub out_path: String,
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub frames: usize,
    pub duration_s: f32,
    pub bytes: usize,
    pub has_audio: bool,
    pub used_ffmpeg: bool,
    pub fallback_notice: Option<String>,
}

/// Auto-detect whether `ffmpeg` is installed and callable in PATH.
pub fn detect_ffmpeg() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn encode_with_ffmpeg_stream(
    out_path: &str,
    ext: &str,
    w: u32,
    h: u32,
    fps: u32,
    crf: u32,
    audio: Option<&AudioBuffer>,
    mut write_frames: impl FnMut(&mut dyn Write) -> Result<usize, String>,
) -> Result<(usize, usize), String> {
    ensure_parent_dir(out_path);
    let mut temp_wav: Option<PathBuf> = None;
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-y",
        "-loglevel", "error",
        "-f", "rawvideo",
        "-pix_fmt", "rgba",
        "-s", &format!("{}x{}", w, h),
        "-r", &fps.to_string(),
        "-i", "pipe:0",
    ]);

    if let Some(ab) = audio {
        if !ab.samples.is_empty() {
            let wav_bytes = encode_wav(ab, WavBitDepth::Pcm16);
            let tmp_name = format!(
                "meshforge_vid_audio_{}_{}.wav",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            );
            let tmp_p = std::env::temp_dir().join(tmp_name);
            fs::write(&tmp_p, wav_bytes).map_err(|e| format!("temp wav write: {}", e))?;
            cmd.arg("-i").arg(&tmp_p);
            temp_wav = Some(tmp_p);
        }
    }

    let crf_s = crf.clamp(0, 51).to_string();
    match ext {
        "webm" => {
            cmd.args(["-c:v", "libvpx-vp9", "-crf", &crf_s, "-b:v", "0", "-pix_fmt", "yuv420p"]);
            if temp_wav.is_some() {
                cmd.args(["-c:a", "libopus", "-b:a", "128k", "-shortest"]);
            }
        }
        "mov" => {
            cmd.args(["-c:v", "prores_ks", "-profile:v", "3", "-pix_fmt", "yuv422p10le"]);
            if temp_wav.is_some() {
                cmd.args(["-c:a", "pcm_s16le", "-shortest"]);
            }
        }
        _ => {
            // Ensure even dimensions for H.264 yuv420p
            cmd.args([
                "-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2",
                "-c:v", "libx264",
                "-preset", "medium",
                "-crf", &crf_s,
                "-pix_fmt", "yuv420p",
                "-movflags", "+faststart",
            ]);
            if temp_wav.is_some() {
                cmd.args(["-c:a", "aac", "-b:a", "192k", "-shortest"]);
            }
        }
    }
    cmd.arg(out_path);
    cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| format!("Failed spawning ffmpeg: {}", e))?;
    let mut stdin = child.stdin.take().ok_or("Failed opening ffmpeg stdin")?;
    let frame_res = write_frames(&mut stdin);
    drop(stdin);

    let output = child.wait_with_output().map_err(|e| format!("ffmpeg wait failed: {}", e))?;
    if let Some(ref tp) = temp_wav {
        let _ = fs::remove_file(tp);
    }
    let frames = frame_res?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("ffmpeg exited with {}: {}", output.status, err.trim()));
    }
    let bytes = fs::metadata(out_path).map(|m| m.len() as usize).unwrap_or(0);
    Ok((frames, bytes))
}

/// Render a single scene to `.avi` / `.gif` (zero-dep) or `.mp4` / `.webm` / `.mov` (ffmpeg pipe, `.avi` fallback).
pub fn render_scene_video(engine: &SceneEngine, opts: &VideoOptions) -> Result<VideoResult, String> {
    let w = opts.width.clamp(64, 3840);
    let h = opts.height.clamp(64, 2160);
    let fps = opts.fps.clamp(1, 60);
    let (_, _, jpg_q, _) = opts.quality_params();
    let audio = resolve_scene_audio(engine, &opts.audio, opts.clip.as_deref())?;
    let has_audio = audio.is_some();

    let raw_ext = Path::new(&opts.out_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("avi")
        .to_ascii_lowercase();

    let wants_ffmpeg = matches!(raw_ext.as_str(), "mp4" | "webm" | "mov" | "mkv");
    if wants_ffmpeg && detect_ffmpeg() {
        let (frames, bytes) = encode_with_ffmpeg_stream(
            &opts.out_path, &raw_ext, w, h, fps, opts.crf, audio.as_ref(),
            |sink| {
                stream_scene_frames(engine, opts, |_, rgba| {
                    sink.write_all(&rgba).map_err(|e| format!("ffmpeg pipe write: {}", e))
                })
            },
        )?;
        return Ok(VideoResult {
            out_path: opts.out_path.clone(),
            format: raw_ext,
            width: w,
            height: h,
            fps,
            frames,
            duration_s: frames as f32 / fps as f32,
            bytes,
            has_audio,
            used_ffmpeg: true,
            fallback_notice: None,
        });
    }

    let (eff_out, eff_fmt, fallback_notice) = if wants_ffmpeg {
        let fallback_p = Path::new(&opts.out_path).with_extension("avi").display().to_string();
        let notice = format!(
            "ffmpeg not found in PATH for .{} output -> wrote native zero-dep MJPEG+PCM AVI '{}' (install ffmpeg via `winget install Gyan.FFmpeg` / `brew install ffmpeg` / `apt install ffmpeg` for H.264/VP9).",
            raw_ext, fallback_p
        );
        if !opts.quiet {
            eprintln!("WARN: {}", notice);
        }
        (fallback_p, "avi".to_string(), Some(notice))
    } else {
        (opts.out_path.clone(), raw_ext, None)
    };

    ensure_parent_dir(&eff_out);
    if eff_fmt == "gif" {
        let mut frames_rgba: Vec<Vec<u8>> = Vec::new();
        let frames = stream_scene_frames(engine, opts, |_, rgba| {
            frames_rgba.push(rgba);
            Ok(())
        })?;
        let delay_cs = (100 / fps.clamp(4, 50)).max(2) as u16;
        let gif = encode_animated_gif(w as u16, h as u16, &frames_rgba, delay_cs);
        fs::write(&eff_out, &gif).map_err(|e| format!("Failed writing {}: {}", eff_out, e))?;
        return Ok(VideoResult {
            out_path: eff_out,
            format: "gif".into(),
            width: w,
            height: h,
            fps,
            frames,
            duration_s: frames as f32 / fps as f32,
            bytes: gif.len(),
            has_audio: false,
            used_ffmpeg: false,
            fallback_notice,
        });
    }

    // Native zero-dep MJPEG + PCM WAV AVI container
    let mut jpegs: Vec<Vec<u8>> = Vec::new();
    let frames = stream_scene_frames(engine, opts, |_, rgba| {
        jpegs.push(encode_jpeg_rgba(&rgba, w, h, jpg_q));
        Ok(())
    })?;
    let avi_bytes = mux_mjpeg_avi(&jpegs, w, h, fps, audio.as_ref());
    fs::write(&eff_out, &avi_bytes).map_err(|e| format!("Failed writing {}: {}", eff_out, e))?;
    Ok(VideoResult {
        out_path: eff_out,
        format: "avi".into(),
        width: w,
        height: h,
        fps,
        frames,
        duration_s: frames as f32 / fps as f32,
        bytes: avi_bytes.len(),
        has_audio,
        used_ffmpeg: false,
        fallback_notice,
    })
}

/// Render a multi-scene `StoryboardSpec` (chaining multiple `.mforge` scenes with transitions & unified SFX).
pub fn render_storyboard_video(
    spec: &StoryboardSpec,
    base_dir: Option<&Path>,
    base_opts: &VideoOptions,
) -> Result<VideoResult, String> {
    if spec.clips.is_empty() {
        return Err("Storyboard has zero clips".into());
    }
    let mut opts = base_opts.clone();
    if let Some(w) = spec.width { opts.width = w; }
    if let Some(h) = spec.height { opts.height = h; }
    if let Some(f) = spec.fps { opts.fps = f; }
    if let Some(ref q) = spec.quality { opts.quality = q.clone(); }

    let w = opts.width.clamp(64, 3840);
    let h = opts.height.clamp(64, 2160);
    let fps = opts.fps.clamp(1, 60);
    let frame_dt = 1.0 / fps as f32;
    let (_, _, jpg_q, _) = opts.quality_params();

    // Preload all clip engines, durations & build unified SFX stereo track
    struct LoadedClip {
        engine: SceneEngine,
        t0: f32,
        frames: usize,
        trans: String,
        trans_frames: usize,
    }
    let mut loaded: Vec<LoadedClip> = Vec::with_capacity(spec.clips.len());
    let mut master_audio = AudioBuffer::new(48000, 2, 0);
    let mut has_any_audio = false;
    let mut timeline_cursor = 0.0f32;
    let mut total_frames = 0usize;

    for (ci, clip) in spec.clips.iter().enumerate() {
        let mut eng = SceneEngine::empty();
        let mut vars: Vec<(String, String)> = Vec::new();
        for (k, v) in &clip.vars {
            let vs = v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string());
            vars.push((k.clone(), vs));
        }
        eng.set_cli_vars(&vars);
        if let Some(ref f) = clip.file {
            let p = Path::new(f);
            let resolved = if p.is_absolute() || p.exists() {
                p.to_path_buf()
            } else if let Some(bd) = base_dir {
                bd.join(p)
            } else {
                p.to_path_buf()
            };
            eng.load_input_file(&resolved.display().to_string())?;
        }
        if let Some(ref dsl) = clip.dsl {
            let rep = eng.exec(dsl);
            if !rep.errors.is_empty() {
                return Err(format!("Storyboard clip {} DSL error: {}", ci, rep.errors.join(" | ")));
            }
        }
        if let Some(ref cname) = clip.clip {
            if let Some(c) = eng.state.clips.get(cname) {
                eng.state.timeline.active_clip = cname.clone();
                eng.state.timeline.duration = c.duration;
            }
        }
        let t0 = clip.t0.unwrap_or(0.0).max(0.0);
        let clip_dur = if let Some(t1) = clip.t1 {
            (t1 - t0).max(0.1)
        } else if let Some(d) = clip.duration {
            d.max(0.1)
        } else {
            let shot_end = eng.state.shots.iter().map(|s| s.t1).fold(0.0f32, f32::max);
            let path_end = eng.state.cam_paths.iter().map(|p| p.t1).fold(0.0f32, f32::max);
            eng.state.timeline.duration.max(shot_end).max(path_end).max(0.25)
        };
        let n_frames = ((clip_dur * fps as f32).round() as usize).max(1);
        let trans_frames = if ci == 0 || clip.transition == "cut" {
            0
        } else {
            ((clip.trans_dur.clamp(0.0, clip_dur * 0.5) * fps as f32).round() as usize).min(n_frames)
        };

        let clip_audio_mode = match clip.audio.as_deref().or(spec.audio.as_deref()) {
            Some("none") | Some("off") => AudioMode::None,
            Some("auto") | None => opts.audio.clone(),
            Some(other) => {
                let ap = Path::new(other);
                let resolved = if ap.is_absolute() || ap.exists() {
                    other.to_string()
                } else if let Some(bd) = base_dir {
                    bd.join(ap).display().to_string()
                } else {
                    other.to_string()
                };
                AudioMode::File(resolved)
            }
        };
        if let Ok(Some(ab)) = resolve_scene_audio(&eng, &clip_audio_mode, clip.clip.as_deref()) {
            master_audio.mix_in(&ab, timeline_cursor, 1.0, 0.0);
            has_any_audio = true;
        }
        timeline_cursor += n_frames as f32 * frame_dt;
        total_frames += n_frames;
        loaded.push(LoadedClip {
            engine: eng,
            t0,
            frames: n_frames,
            trans: clip.transition.clone(),
            trans_frames,
        });
    }

    if let Some(ref dir) = opts.keep_frames {
        fs::create_dir_all(dir).map_err(|e| format!("keep-frames dir: {}", e))?;
    }

    let audio_opt = if has_any_audio { Some(&master_audio) } else { None };
    let raw_ext = Path::new(&opts.out_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("avi")
        .to_ascii_lowercase();
    let wants_ffmpeg = matches!(raw_ext.as_str(), "mp4" | "webm" | "mov" | "mkv");
    let use_ffmpeg = wants_ffmpeg && detect_ffmpeg();

    let render_all_clips = |mut on_frame: Box<dyn FnMut(usize, Vec<u8>) -> Result<(), String>>| -> Result<usize, String> {
        let t_start = Instant::now();
        let mut global_fi = 0usize;
        let mut last_outgoing: Option<Vec<u8>> = None;
        for lc in &loaded {
            for li in 0..lc.frames {
                let t = lc.t0 + li as f32 * frame_dt;
                let mut rgba = render_video_frame_rgba(&lc.engine, &opts, t, frame_dt);
                if lc.trans_frames > 0 && li < lc.trans_frames {
                    let progress = (li as f32 + 0.5) / lc.trans_frames as f32;
                    apply_transition_rgba(&mut rgba, last_outgoing.as_deref(), &lc.trans, progress);
                }
                if let Some(ref dir) = opts.keep_frames {
                    let png = encode_png(w, h, &rgba);
                    let fp = Path::new(dir).join(format!("frame_{:04}.png", global_fi + 1));
                    fs::write(&fp, png).map_err(|e| format!("frame write: {}", e))?;
                }
                if li + 1 == lc.frames {
                    last_outgoing = Some(rgba.clone());
                }
                on_frame(global_fi, rgba)?;
                global_fi += 1;
                if !opts.quiet && (global_fi == total_frames || global_fi % 3 == 0 || total_frames <= 12) {
                    eprintln!("{}", format_progress_line(global_fi, total_frames, t_start.elapsed().as_secs_f64()));
                }
            }
        }
        Ok(global_fi)
    };

    if use_ffmpeg {
        let (frames, bytes) = encode_with_ffmpeg_stream(
            &opts.out_path, &raw_ext, w, h, fps, opts.crf, audio_opt,
            |sink| {
                render_all_clips(Box::new(|_, rgba| {
                    sink.write_all(&rgba).map_err(|e| format!("ffmpeg pipe: {}", e))
                }))
            },
        )?;
        return Ok(VideoResult {
            out_path: opts.out_path,
            format: raw_ext,
            width: w,
            height: h,
            fps,
            frames,
            duration_s: frames as f32 / fps as f32,
            bytes,
            has_audio: has_any_audio,
            used_ffmpeg: true,
            fallback_notice: None,
        });
    }

    let (eff_out, eff_fmt, fallback_notice) = if wants_ffmpeg {
        let fb = Path::new(&opts.out_path).with_extension("avi").display().to_string();
        let msg = format!("ffmpeg not found for .{} -> wrote zero-dep MJPEG+PCM AVI '{}'", raw_ext, fb);
        if !opts.quiet { eprintln!("WARN: {}", msg); }
        (fb, "avi".to_string(), Some(msg))
    } else {
        (opts.out_path.clone(), raw_ext, None)
    };
    ensure_parent_dir(&eff_out);

    if eff_fmt == "gif" {
        let mut frames_rgba = Vec::with_capacity(total_frames);
        let frames = render_all_clips(Box::new(|_, rgba| { frames_rgba.push(rgba); Ok(()) }))?;
        let delay_cs = (100 / fps.clamp(4, 50)).max(2) as u16;
        let gif = encode_animated_gif(w as u16, h as u16, &frames_rgba, delay_cs);
        fs::write(&eff_out, &gif).map_err(|e| format!("write {}: {}", eff_out, e))?;
        return Ok(VideoResult {
            out_path: eff_out, format: "gif".into(), width: w, height: h, fps, frames,
            duration_s: frames as f32 / fps as f32, bytes: gif.len(),
            has_audio: false, used_ffmpeg: false, fallback_notice,
        });
    }

    let mut jpegs = Vec::with_capacity(total_frames);
    let frames = render_all_clips(Box::new(|_, rgba| {
        jpegs.push(encode_jpeg_rgba(&rgba, w, h, jpg_q));
        Ok(())
    }))?;
    let avi_bytes = mux_mjpeg_avi(&jpegs, w, h, fps, audio_opt);
    fs::write(&eff_out, &avi_bytes).map_err(|e| format!("write {}: {}", eff_out, e))?;
    Ok(VideoResult {
        out_path: eff_out, format: "avi".into(), width: w, height: h, fps, frames,
        duration_s: frames as f32 / fps as f32, bytes: avi_bytes.len(),
        has_audio: has_any_audio, used_ffmpeg: false, fallback_notice,
    })
}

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
    if let Some(crf) = job.get("crf").and_then(|v| v.as_u64()) { opts.crf = crf as u32; }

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
        if let Some(inp) = job.get("video").or_else(|| job.get("input")).and_then(|v| v.as_str()) {
            let rp = resolve_rel(inp);
            eng.load_input_file(&rp)?;
        }
        render_scene_video(&eng, &opts)?
    };
    Ok(format!("{} -> {} ({}x{}, {}f@{}fps, {} bytes)", label, res.out_path, res.width, res.height, res.frames, res.fps, res.bytes))
}
