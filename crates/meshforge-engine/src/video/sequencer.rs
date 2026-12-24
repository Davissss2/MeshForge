//! Blender VSE & Camera Rig Sequencer:
//! - `cam_path "x0,y0,z0|x1,y1,z1|..." target="tx0,ty0,tz0|..." t0=0 t1=3.0 ease=smooth`
//! - `shot <name> t=0.0..1.5 cam=@pos -> tgt [fov=44] [roll=0] [trans=cut|fade:0.25|flash:0.12]`
//! - `StoryboardSpec` JSON manifest chaining multiple `.mforge` scenes with transitions & unified SFX.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::math::{lerp_f32, Vec3};
use crate::scene::types::{CamPathDef, ShotDef};

#[derive(Clone, Debug)]
pub struct SeqCamSample {
    pub pos: Vec3,
    pub target: Vec3,
    pub fov: Option<f32>,
    pub roll: Option<f32>,
    pub active_trans: Option<ActiveTransition>,
}

#[derive(Clone, Debug)]
pub struct ActiveTransition {
    pub kind: String,     // "fade" | "flash" | "white_flash" | "crossfade"
    pub progress: f32,    // 0.0 (start of shot) -> 1.0 (end of transition)
    pub prev_cam: Option<(Vec3, Vec3, f32, f32)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoryboardClip {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, alias = "in", alias = "input")]
    pub file: Option<String>,
    #[serde(default)]
    pub dsl: Option<String>,
    #[serde(default)]
    pub vars: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub clip: Option<String>,
    #[serde(default)]
    pub duration: Option<f32>,
    #[serde(default)]
    pub t0: Option<f32>,
    #[serde(default)]
    pub t1: Option<f32>,
    #[serde(default = "default_trans_cut")]
    pub transition: String, // "cut" | "fade" | "white_flash" | "flash" | "crossfade"
    #[serde(default = "default_trans_dur")]
    pub trans_dur: f32,
    #[serde(default)]
    pub audio: Option<String>,
}

fn default_trans_cut() -> String {
    "cut".into()
}

fn default_trans_dur() -> f32 {
    0.25
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoryboardSpec {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub fps: Option<u32>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub quality: Option<String>,
    #[serde(default)]
    pub audio: Option<String>,
    #[serde(alias = "scenes")]
    pub clips: Vec<StoryboardClip>,
}

fn parse_vec3_tok(s: &str) -> Option<[f32; 3]> {
    let clean = s.trim().trim_matches('"').trim_matches('\'').trim_start_matches('@');
    let nums: Vec<f32> = clean.split(',').filter_map(|p| p.trim().parse::<f32>().ok()).collect();
    if nums.len() >= 3 {
        Some([nums[0], nums[1], nums[2]])
    } else {
        None
    }
}

fn parse_waypoint_list(raw: &str) -> Vec<[f32; 3]> {
    raw.trim()
        .trim_matches('"')
        .trim_matches('\'')
        .split('|')
        .filter_map(parse_vec3_tok)
        .collect()
}

#[inline]
pub fn apply_ease(u: f32, ease: &str) -> f32 {
    let x = u.clamp(0.0, 1.0);
    match ease.trim().to_ascii_lowercase().as_str() {
        "linear" | "lin" => x,
        "ease_in" | "in" | "quad_in" => x * x,
        "ease_out" | "out" | "quad_out" => 1.0 - (1.0 - x) * (1.0 - x),
        "smoother" | "quint" => x * x * x * (x * (x * 6.0 - 15.0) + 10.0),
        "quad" | "ease_in_out" => {
            if x < 0.5 { 2.0 * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(2) * 0.5 }
        }
        _ => x * x * (3.0 - 2.0 * x), // smoothstep default
    }
}

/// Evaluate uniform Catmull-Rom spline with phantom end-points (C1 smooth, zero start/end jumps).
pub fn eval_catmull_rom_chain(pts: &[[f32; 3]], u: f32) -> Vec3 {
    let n = pts.len();
    if n == 0 {
        return Vec3::ZERO;
    }
    if n == 1 {
        return Vec3::from_arr(pts[0]);
    }
    let u = u.clamp(0.0, 1.0);
    if n == 2 {
        let a = Vec3::from_arr(pts[0]);
        let b = Vec3::from_arr(pts[1]);
        return a * (1.0 - u) + b * u;
    }
    let segs = (n - 1) as f32;
    let scaled = u * segs;
    let idx = (scaled.floor() as usize).min(n - 2);
    let t = (scaled - idx as f32).clamp(0.0, 1.0);

    let p1 = Vec3::from_arr(pts[idx]);
    let p2 = Vec3::from_arr(pts[idx + 1]);
    let p0 = if idx > 0 {
        Vec3::from_arr(pts[idx - 1])
    } else {
        p1 * 2.0 - p2
    };
    let p3 = if idx + 2 < n {
        Vec3::from_arr(pts[idx + 2])
    } else {
        p2 * 2.0 - p1
    };

    let t2 = t * t;
    let t3 = t2 * t;
    let c0 = p1 * 2.0;
    let c1 = (p2 - p0) * t;
    let c2 = (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2;
    let c3 = (-p0 + p1 * 3.0 - p2 * 3.0 + p3) * t3;
    (c0 + c1 + c2 + c3) * 0.5
}

/// Parse `cam_path "x0,y0,z0|x1,y1,z1|..." [target="tx0,ty0,tz0|..."] [t0=0] [t1=3.0] [ease=smooth] [fov=44] [roll=0]`
pub fn parse_cam_path_cmd(args: &[String]) -> Result<Option<CamPathDef>, String> {
    if args.is_empty() {
        return Err("usage: cam_path \"x0,y0,z0|x1,y1,z1|...\" target=\"tx0,ty0,tz0|...\" t0=0 t1=3.0 ease=smooth".into());
    }
    if args[0].eq_ignore_ascii_case("clear") {
        return Ok(None);
    }
    let mut points: Vec<[f32; 3]> = Vec::new();
    let mut targets: Vec<[f32; 3]> = Vec::new();
    let mut t0 = 0.0f32;
    let mut t1 = 3.0f32;
    let mut ease = "smooth".to_string();
    let mut fov: Option<f32> = None;
    let mut roll: Option<f32> = None;

    for tok in args {
        if let Some((k, v)) = tok.split_once('=') {
            match k.to_ascii_lowercase().as_str() {
                "pos" | "pts" | "points" | "path" => points = parse_waypoint_list(v),
                "target" | "targets" | "tgt" | "look" => targets = parse_waypoint_list(v),
                "t0" | "start" => t0 = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                "t1" | "end" => t1 = v.parse::<f32>().unwrap_or(3.0).max(0.01),
                "t" | "time" => {
                    if let Some((a, b)) = v.split_once("..") {
                        if let Ok(x) = a.parse::<f32>() { t0 = x.max(0.0); }
                        if let Ok(y) = b.parse::<f32>() { t1 = y.max(t0 + 0.01); }
                    }
                }
                "ease" => ease = v.to_ascii_lowercase(),
                "fov" => fov = v.parse::<f32>().ok().map(|f| f.clamp(15.0, 110.0)),
                "roll" => roll = v.parse::<f32>().ok().map(|r| r.clamp(-180.0, 180.0)),
                _ => {}
            }
        } else if points.is_empty() && (tok.contains('|') || tok.contains(',')) {
            points = parse_waypoint_list(tok);
        }
    }
    if points.len() < 2 {
        return Err("cam_path requires at least 2 waypoints separated by '|'".into());
    }
    if t1 <= t0 {
        t1 = t0 + 1.0;
    }
    Ok(Some(CamPathDef { points, targets, t0, t1, ease, fov, roll }))
}

/// Parse timed `shot <name> t=0.0..1.5 cam=@pos -> tgt [fov=44] [roll=0] [trans=cut|fade:0.25|flash:0.12]`.
/// Returns `Ok(None)` if no `t=a..b` range is specified (falls back to static `cam_def`).
pub fn parse_timed_shot_cmd(args: &[String], fallback_pos: [f32; 3], fallback_tgt: [f32; 3], fallback_fov: f32) -> Result<Option<ShotDef>, String> {
    let has_t = args.iter().any(|t| {
        t.split_once('=')
            .map(|(k, v)| matches!(k.to_ascii_lowercase().as_str(), "t" | "time" | "span") && v.contains(".."))
            .unwrap_or(false)
    });
    if !has_t {
        return Ok(None);
    }
    let name = args.first().ok_or("usage: shot <name> t=0.0..1.5 cam=@pos -> tgt [fov=44] [roll=0] [trans=cut|fade:0.25|flash:0.12]")?.clone();
    let mut t0 = 0.0f32;
    let mut t1 = 1.5f32;
    let mut pos = fallback_pos;
    let mut target = fallback_tgt;
    let mut fov = fallback_fov;
    let mut roll = 0.0f32;
    let mut transition = "cut".to_string();
    let mut trans_dur = 0.0f32;
    let mut next_is_tgt = false;

    for tok in &args[1..] {
        if tok == "->" {
            next_is_tgt = true;
            continue;
        }
        if next_is_tgt {
            if let Some(v) = parse_vec3_tok(tok) {
                target = v;
            }
            next_is_tgt = false;
            continue;
        }
        if let Some(rest) = tok.strip_prefix('@') {
            if let Some(v) = parse_vec3_tok(rest) {
                pos = v;
            }
        } else if let Some((k, v)) = tok.split_once('=') {
            match k.to_ascii_lowercase().as_str() {
                "t" | "time" | "span" => {
                    if let Some((a, b)) = v.split_once("..") {
                        if let Ok(x) = a.parse::<f32>() { t0 = x.max(0.0); }
                        if let Ok(y) = b.parse::<f32>() { t1 = y.max(t0 + 0.01); }
                    }
                }
                "cam" | "pos" | "p" => {
                    if let Some(vp) = parse_vec3_tok(v) { pos = vp; }
                }
                "target" | "tgt" | "look" => {
                    if let Some(vt) = parse_vec3_tok(v) { target = vt; }
                }
                "fov" => fov = v.parse::<f32>().unwrap_or(fallback_fov).clamp(15.0, 110.0),
                "roll" => roll = v.parse::<f32>().unwrap_or(0.0).clamp(-180.0, 180.0),
                "trans" | "transition" => {
                    if let Some((kind, dur_s)) = v.split_once(':') {
                        transition = kind.to_ascii_lowercase();
                        trans_dur = dur_s.parse::<f32>().unwrap_or(0.25).clamp(0.0, 3.0);
                    } else {
                        transition = v.to_ascii_lowercase();
                        trans_dur = if transition == "cut" { 0.0 } else if transition.contains("flash") { 0.12 } else { 0.25 };
                    }
                }
                _ => {}
            }
        }
    }
    Ok(Some(ShotDef { name, t0, t1, pos, target, fov, roll, transition, trans_dur }))
}

/// Evaluate a single `CamPathDef` at time `t`.
pub fn eval_cam_path(path: &CamPathDef, t: f32) -> (Vec3, Option<Vec3>, Option<f32>, Option<f32>) {
    let span = (path.t1 - path.t0).max(1e-4);
    let raw_u = ((t - path.t0) / span).clamp(0.0, 1.0);
    let u = apply_ease(raw_u, &path.ease);
    let pos = eval_catmull_rom_chain(&path.points, u);
    let tgt = if path.targets.is_empty() {
        None
    } else {
        Some(eval_catmull_rom_chain(&path.targets, u))
    };
    (pos, tgt, path.fov, path.roll)
}

/// Resolve active timed `ShotDef` or `CamPathDef` at time `t`.
pub fn eval_camera_sequence(
    paths: &[CamPathDef],
    shots: &[ShotDef],
    t: f32,
    default_target: [f32; 3],
) -> Option<SeqCamSample> {
    // 1. Timed multi-camera cuts (`shot <name> t=t0..t1 ...`)
    if !shots.is_empty() {
        let mut active_idx: Option<usize> = None;
        for (i, s) in shots.iter().enumerate() {
            if t >= s.t0 - 1e-4 && t <= s.t1 + 1e-4 {
                active_idx = Some(i);
            }
        }
        if let Some(idx) = active_idx {
            let s = &shots[idx];
            let active_trans = if s.trans_dur > 0.005 && s.transition != "cut" && (t - s.t0) < s.trans_dur {
                let progress = ((t - s.t0) / s.trans_dur).clamp(0.0, 1.0);
                let prev_cam = if idx > 0 {
                    let prev = &shots[idx - 1];
                    Some((Vec3::from_arr(prev.pos), Vec3::from_arr(prev.target), prev.fov, prev.roll))
                } else {
                    None
                };
                Some(ActiveTransition {
                    kind: s.transition.clone(),
                    progress,
                    prev_cam,
                })
            } else {
                None
            };
            return Some(SeqCamSample {
                pos: Vec3::from_arr(s.pos),
                target: Vec3::from_arr(s.target),
                fov: Some(s.fov),
                roll: Some(s.roll),
                active_trans,
            });
        }
    }

    // 2. Smooth Catmull-Rom `cam_path` spline
    if !paths.is_empty() {
        let chosen = paths
            .iter()
            .rev()
            .find(|p| t >= p.t0 - 1e-4 && t <= p.t1 + 1e-4)
            .or_else(|| {
                if t < paths[0].t0 {
                    Some(&paths[0])
                } else {
                    paths.last()
                }
            });
        if let Some(p) = chosen {
            let (pos, tgt_opt, fov, roll) = eval_cam_path(p, t);
            return Some(SeqCamSample {
                pos,
                target: tgt_opt.unwrap_or_else(|| Vec3::from_arr(default_target)),
                fov,
                roll,
                active_trans: None,
            });
        }
    }
    None
}

/// Apply in-place cinematic transition (`fade`, `flash`/`white_flash`, `crossfade`) on an RGBA frame.
pub fn apply_transition_rgba(frame: &mut [u8], prev_frame: Option<&[u8]>, kind: &str, progress: f32) {
    let p = progress.clamp(0.0, 1.0);
    let smooth_p = p * p * (3.0 - 2.0 * p);
    match kind.trim().to_ascii_lowercase().as_str() {
        "fade" | "fade_in" | "black" => {
            for px in frame.chunks_exact_mut(4) {
                px[0] = ((px[0] as f32) * smooth_p).round().clamp(0.0, 255.0) as u8;
                px[1] = ((px[1] as f32) * smooth_p).round().clamp(0.0, 255.0) as u8;
                px[2] = ((px[2] as f32) * smooth_p).round().clamp(0.0, 255.0) as u8;
            }
        }
        "flash" | "white_flash" | "white" => {
            let flash = (1.0 - smooth_p).powf(1.6);
            for px in frame.chunks_exact_mut(4) {
                px[0] = lerp_f32(px[0] as f32, 255.0, flash).round().clamp(0.0, 255.0) as u8;
                px[1] = lerp_f32(px[1] as f32, 255.0, flash).round().clamp(0.0, 255.0) as u8;
                px[2] = lerp_f32(px[2] as f32, 255.0, flash).round().clamp(0.0, 255.0) as u8;
            }
        }
        "crossfade" | "dissolve" | "xfade" => {
            if let Some(prev) = prev_frame {
                if prev.len() == frame.len() {
                    for (dst, src) in frame.chunks_exact_mut(4).zip(prev.chunks_exact(4)) {
                        dst[0] = lerp_f32(src[0] as f32, dst[0] as f32, smooth_p).round().clamp(0.0, 255.0) as u8;
                        dst[1] = lerp_f32(src[1] as f32, dst[1] as f32, smooth_p).round().clamp(0.0, 255.0) as u8;
                        dst[2] = lerp_f32(src[2] as f32, dst[2] as f32, smooth_p).round().clamp(0.0, 255.0) as u8;
                    }
                    return;
                }
            }
            // Fallback fade if no outgoing frame available
            for px in frame.chunks_exact_mut(4) {
                px[0] = ((px[0] as f32) * smooth_p).round().clamp(0.0, 255.0) as u8;
                px[1] = ((px[1] as f32) * smooth_p).round().clamp(0.0, 255.0) as u8;
                px[2] = ((px[2] as f32) * smooth_p).round().clamp(0.0, 255.0) as u8;
            }
        }
        _ => {}
    }
}
