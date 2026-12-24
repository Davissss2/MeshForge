//! Parallel frame rendering pipeline with real temporal motion blur, impact frames,
//! shot transitions, audio synchronization, frame dump (`--keep-frames`), and deterministic ETA progress.

use std::fs;
use std::path::Path;
use std::time::Instant;

use crate::pathtrace::pathtrace_rgba_full;
use crate::render::{apply_impact_frame_rgba, render_rgba_with_cam_ex};
use crate::scene::SceneEngine;
use crate::sfx::{decode_wav, render_scene_sfx_timeline, AudioBuffer};
use crate::textures::encode_png;
use super::sequencer::{apply_transition_rgba, eval_camera_sequence};

#[derive(Clone, Debug)]
pub enum AudioMode {
    Auto,
    None,
    File(String),
}

#[derive(Clone, Debug)]
pub struct VideoOptions {
    pub out_path: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub quality: String,       // draft | high | ultra
    pub pathtrace: bool,
    pub samples: u32,
    pub motion_blur: u32,      // 0/1 = off, 2..8 = temporal shutter sub-samples
    pub shutter: f32,          // 0.1..1.0 shutter angle fraction (default 0.5 = 180 deg)
    pub audio: AudioMode,
    pub crf: u32,              // 0..51 ffmpeg CRF (default 18)
    pub keep_frames: Option<String>,
    pub clip: Option<String>,
    pub duration_override: Option<f32>,
    pub t_start: f32,
    pub quiet: bool,
}

impl Default for VideoOptions {
    fn default() -> Self {
        Self {
            out_path: "out.avi".into(),
            width: 1280,
            height: 720,
            fps: 30,
            quality: "high".into(),
            pathtrace: false,
            samples: 16,
            motion_blur: 0,
            shutter: 0.5,
            audio: AudioMode::Auto,
            crf: 18,
            keep_frames: None,
            clip: None,
            duration_override: None,
            t_start: 0.0,
            quiet: false,
        }
    }
}

impl VideoOptions {
    pub fn quality_params(&self) -> (u32, usize, u8, bool) {
        // returns (min_tex_res, shadow_res, jpeg_quality, ssaa)
        match self.quality.to_ascii_lowercase().as_str() {
            "ultra" | "prod" | "4k" => (1024, 1536, 95, true),
            "high" | "hd" => (512, 1024, 90, true),
            _ => (256, 512, 82, false),
        }
    }
}

/// Resolve audio track for a scene according to `--audio auto|track.wav|none`.
pub fn resolve_scene_audio(engine: &SceneEngine, mode: &AudioMode, clip: Option<&str>) -> Result<Option<AudioBuffer>, String> {
    match mode {
        AudioMode::None => Ok(None),
        AudioMode::File(path) => {
            let bytes = fs::read(path).map_err(|e| format!("Failed reading audio '{}': {}", path, e))?;
            let buf = decode_wav(&bytes)?;
            Ok(Some(buf))
        }
        AudioMode::Auto => {
            match render_scene_sfx_timeline(engine, clip, 48000) {
                Ok(res) if !res.manifest.cues.is_empty() => Ok(Some(res.mix)),
                _ => Ok(None),
            }
        }
    }
}

/// Render a single frame at time `t` (with optional temporal motion blur, shot transitions & impact_frame).
pub fn render_video_frame_rgba(
    engine: &SceneEngine,
    opts: &VideoOptions,
    t: f32,
    frame_dt: f32,
) -> Vec<u8> {
    let w = opts.width.clamp(64, 3840);
    let h = opts.height.clamp(64, 2160);
    let (min_tex, sh_res, _, ssaa) = opts.quality_params();
    let mb_samples = if opts.motion_blur >= 2 { opts.motion_blur.clamp(2, 8) } else { 1 };
    let shutter_dt = (opts.shutter.clamp(0.05, 1.0) * frame_dt).max(0.002);

    let mut snap = engine.snapshot_for_read();
    let render_at = |s_eng: &mut SceneEngine, st: f32| -> Vec<u8> {
        s_eng.state.timeline.time = st;
        let (eye, tgt, fov, roll) = s_eng.resolved_camera_full_at(st);
        s_eng.state.camera.roll = roll;
        if opts.pathtrace {
            pathtrace_rgba_full(s_eng, w, h, opts.samples.clamp(8, 256), min_tex, false)
        } else {
            render_rgba_with_cam_ex(s_eng, w, h, eye, tgt, fov, ssaa, min_tex, sh_res)
        }
    };

    let mut rgba = if mb_samples == 1 {
        render_at(&mut snap, t)
    } else {
        // Real linear-light temporal shutter accumulation over `[t - shutter_dt, t]`
        let n_px = (w * h) as usize;
        let mut acc = vec![[0.0f32; 3]; n_px];
        for s in 0..mb_samples {
            let frac = s as f32 / (mb_samples - 1) as f32;
            let st = (t - shutter_dt * (1.0 - frac)).max(0.0);
            let sub = render_at(&mut snap, st);
            for i in 0..n_px {
                let p = i * 4;
                let r = sub[p] as f32 / 255.0;
                let g = sub[p + 1] as f32 / 255.0;
                let b = sub[p + 2] as f32 / 255.0;
                acc[i][0] += r * r;
                acc[i][1] += g * g;
                acc[i][2] += b * b;
            }
        }
        let inv = 1.0 / mb_samples as f32;
        let mut out = vec![255u8; n_px * 4];
        for i in 0..n_px {
            let p = i * 4;
            out[p] = ((acc[i][0] * inv).sqrt().clamp(0.0, 1.0) * 255.0).round() as u8;
            out[p + 1] = ((acc[i][1] * inv).sqrt().clamp(0.0, 1.0) * 255.0).round() as u8;
            out[p + 2] = ((acc[i][2] * inv).sqrt().clamp(0.0, 1.0) * 255.0).round() as u8;
        }
        out
    };

    // Shot transitions (`fade`, `flash`, `white_flash`, `crossfade`)
    if let Some(seq) = eval_camera_sequence(&snap.state.cam_paths, &snap.state.shots, t, snap.state.camera.target) {
        if let Some(tr) = seq.active_trans {
            let prev_rgba = if tr.kind == "crossfade" || tr.kind == "dissolve" || tr.kind == "xfade" {
                tr.prev_cam.map(|(pe, pt, pfov, proll)| {
                    snap.state.timeline.time = t;
                    snap.state.camera.roll = proll;
                    if opts.pathtrace {
                        let old_c = snap.state.camera.clone();
                        let old_shots = std::mem::take(&mut snap.state.shots);
                        let old_paths = std::mem::take(&mut snap.state.cam_paths);
                        snap.state.camera.pos = pe.to_arr();
                        snap.state.camera.target = pt.to_arr();
                        snap.state.camera.fov = pfov;
                        snap.state.camera.roll = proll;
                        let px = pathtrace_rgba_full(&snap, w, h, opts.samples.clamp(8, 256), min_tex, false);
                        snap.state.camera = old_c;
                        snap.state.shots = old_shots;
                        snap.state.cam_paths = old_paths;
                        px
                    } else {
                        render_rgba_with_cam_ex(&snap, w, h, pe, pt, pfov, ssaa, min_tex, sh_res)
                    }
                })
            } else {
                None
            };
            apply_transition_rgba(&mut rgba, prev_rgba.as_deref(), &tr.kind, tr.progress);
        }
    }

    // Impact frame clip event overlay (`event <clip> <t> impact_frame #hex,dur`)
    if let Some(tint) = snap.active_impact_frame_at(t) {
        apply_impact_frame_rgba(&mut rgba, w as usize, h as usize, &tint);
    }

    rgba
}

/// Format clean stderr progress line: `[frame 18/72 | 25% | 0.4s/f | ETA 21s]`
pub fn format_progress_line(done: usize, total: usize, elapsed_s: f64) -> String {
    let pct = if total > 0 { (done * 100) / total } else { 100 };
    let spf = if done > 0 { elapsed_s / done as f64 } else { 0.0 };
    let rem = total.saturating_sub(done) as f64 * spf;
    format!(
        "[frame {}/{} | {}% | {:.2}s/f | ETA {:.0}s]",
        done, total, pct, spf, rem.max(0.0)
    )
}

/// Render all frames for a single scene, invoking `on_frame(frame_idx, rgba)` in deterministic order
/// with bounded RAM usage (each frame already exploits internal multi-threaded strip rasterization).
pub fn stream_scene_frames<F>(
    engine: &SceneEngine,
    opts: &VideoOptions,
    mut on_frame: F,
) -> Result<usize, String>
where
    F: FnMut(usize, Vec<u8>) -> Result<(), String>,
{
    let fps = opts.fps.clamp(1, 60);
    let mut base = engine.snapshot_for_read();
    if let Some(ref cname) = opts.clip {
        if let Some(c) = base.state.clips.get(cname) {
            base.state.timeline.active_clip = cname.clone();
            base.state.timeline.duration = c.duration;
        }
    }
    let shot_end = base.state.shots.iter().map(|s| s.t1).fold(0.0f32, f32::max);
    let path_end = base.state.cam_paths.iter().map(|p| p.t1).fold(0.0f32, f32::max);
    let dur = opts
        .duration_override
        .unwrap_or_else(|| base.state.timeline.duration.max(shot_end).max(path_end).max(0.25));
    let total_frames = ((dur * fps as f32).round() as usize).clamp(1, 7200);
    let frame_dt = 1.0 / fps as f32;

    if let Some(ref dir) = opts.keep_frames {
        fs::create_dir_all(dir).map_err(|e| format!("Failed creating keep-frames dir '{}': {}", dir, e))?;
    }

    let t0 = Instant::now();
    for fi in 0..total_frames {
        let t = opts.t_start + (fi as f32) * frame_dt;
        let rgba = render_video_frame_rgba(&base, opts, t, frame_dt);
        if let Some(ref dir) = opts.keep_frames {
            let png = encode_png(opts.width.clamp(64, 3840), opts.height.clamp(64, 2160), &rgba);
            let fp = Path::new(dir).join(format!("frame_{:04}.png", fi + 1));
            fs::write(&fp, png).map_err(|e| format!("Failed writing frame '{}': {}", fp.display(), e))?;
        }
        on_frame(fi, rgba)?;
        if !opts.quiet && (fi + 1 == total_frames || (fi + 1) % 3 == 0 || total_frames <= 12) {
            eprintln!("{}", format_progress_line(fi + 1, total_frames, t0.elapsed().as_secs_f64()));
        }
    }
    Ok(total_frames)
}
