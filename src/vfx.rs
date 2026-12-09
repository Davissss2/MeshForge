// MeshForge AAA VFX Layered Texture Compositor & Flipbook Generator (0 external deps)
// Stacks procedural animated textures layer-by-layer with UV panning, polar mapping,
// flowmap distortion, interval/lifetime triggers, alpha erosion/dissolve, edge glow, and HDR bloom.

use serde::{Deserialize, Serialize};
use std::thread;

use crate::math::{clamp01, lerp_f32};
use crate::textures::{encode_png, hex_to_rgb_f32};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VfxLayer {
    pub id: String,
    pub pattern: String, // fbm|voronoi|ridged|ring|radial|slash|swirl|flames|sparks|hex|gradient|scanline
    pub blend: String,   // add|alpha|mul|screen|erode|distort
    pub c1: String,
    pub c2: String,
    pub scale: [f32; 2],
    pub pan: [f32; 2],
    pub rot: f32, // degrees/sec
    pub polar: bool,
    pub warp: f32,
    pub start: f32,     // start delay in seconds
    pub dur: f32,       // active duration in seconds (0 = always on)
    pub interval: f32,  // repeat interval in seconds (0 = continuous / stack loop)
    pub fade_in: f32,   // 0..0.5 fraction of dur
    pub fade_out: f32,  // 0..0.5 fraction of dur
    pub erode: f32,     // 0..1 animated dissolve over lifetime
    pub edge_glow: f32, // 0..2 bright HDR rim along dissolve cutoff
    pub intensity: f32, // HDR emission multiplier
    pub opacity: f32,   // 0..1 layer weight
    pub seed: i32,
    pub enabled: bool,
}

impl VfxLayer {
    pub fn default_for(id: &str, pattern: &str) -> Self {
        let p = pattern.to_lowercase();
        let (c1, c2, blend, pan, scale, polar, erode, edge_glow, intensity) = match p.as_str() {
            "flames" | "fire" => ("#ff3300", "#ffee77", "add", [0.0, -0.85], [3.0, 2.0], false, 0.35, 0.9, 2.4),
            "voronoi" | "cells" => ("#0055ff", "#66ffff", "add", [0.2, -0.35], [4.0, 4.0], false, 0.2, 0.6, 2.2),
            "ridged" | "lightning" => ("#3388ff", "#ffffff", "add", [0.4, -0.6], [4.0, 3.0], false, 0.25, 1.0, 3.0),
            "ring" | "shockwave" => ("#ff6600", "#fff4bb", "add", [0.0, 0.0], [1.0, 1.0], false, 0.0, 0.5, 2.8),
            "radial" | "glow" => ("#ff5500", "#ffffff", "mul", [0.0, 0.0], [1.0, 1.0], false, 0.0, 0.0, 1.4),
            "slash" | "arc" => ("#00aaff", "#e0ffff", "add", [0.85, 0.0], [2.0, 1.0], false, 0.55, 1.2, 2.8),
            "swirl" | "vortex" => ("#7722ff", "#00f0ff", "add", [0.0, -0.5], [3.0, 2.0], true, 0.15, 0.4, 2.4),
            "sparks" | "stars" => ("#ff8800", "#ffffdd", "add", [0.15, -0.9], [6.0, 6.0], false, 0.25, 0.5, 3.2),
            "bolt" | "arc_bolt" => ("#2266ff", "#ffffff", "add", [0.2, -1.8], [3.0, 2.0], false, 0.15, 1.4, 3.8),
            "rune" | "magic_circle" => ("#6622ff", "#66ffff", "add", [0.0, 0.0], [1.0, 1.0], false, 0.0, 0.8, 2.8),
            "trail" => ("#0088ff", "#ffffff", "add", [1.4, 0.0], [3.0, 1.5], false, 0.65, 1.6, 3.4),
            "smoke" | "cloud" => ("#181822", "#686278", "alpha", [0.15, -0.55], [3.2, 3.2], false, 0.45, 0.0, 1.1),
            "caustic" => ("#0066cc", "#88ffff", "add", [0.3, -0.5], [5.0, 5.0], false, 0.2, 0.7, 2.5),
            "hex" => ("#00aaff", "#88ffff", "add", [0.0, 0.0], [6.0, 6.0], false, 0.0, 0.4, 2.2),
            "scanline" => ("#00ffaa", "#ffffff", "mul", [0.0, -0.4], [1.0, 16.0], false, 0.0, 0.0, 1.2),
            "gradient" => ("#000000", "#ffffff", "mul", [0.0, 0.0], [1.0, 1.0], false, 0.0, 0.0, 1.0),
            _ => ("#ff4400", "#ffdd66", "add", [0.25, -0.45], [3.0, 3.0], false, 0.2, 0.5, 2.0),
        };
        Self {
            id: id.to_string(),
            pattern: p,
            blend: blend.to_string(),
            c1: c1.to_string(),
            c2: c2.to_string(),
            scale: scale,
            pan,
            rot: 0.0,
            polar,
            warp: 0.15,
            start: 0.0,
            dur: 0.0,
            interval: 0.0,
            fade_in: 0.12,
            fade_out: 0.25,
            erode,
            edge_glow,
            intensity,
            opacity: 1.0,
            seed: 1,
            enabled: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VfxStack {
    pub id: String,
    pub blend: String, // "add" | "alpha"
    pub duration: f32,
    pub layers: Vec<VfxLayer>,
}

impl VfxStack {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            blend: "add".to_string(),
            duration: 2.4,
            layers: Vec::new(),
        }
    }
}

pub struct VfxFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub hdr_emissive: Vec<[f32; 3]>,
}

fn hash2(x: i32, y: i32, seed: i32) -> f32 {
    let mut n = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(1442695041));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) as u32) as f32 / u32::MAX as f32
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp01((x - e0) / (e1 - e0).max(1e-6));
    t * t * (3.0 - 2.0 * t)
}

fn vnoise(x: f32, y: f32, seed: i32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let xf = x - x.floor();
    let yf = y - y.floor();
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let a = hash2(xi, yi, seed);
    let b = hash2(xi + 1, yi, seed);
    let c = hash2(xi, yi + 1, seed);
    let d = hash2(xi + 1, yi + 1, seed);
    lerp_f32(lerp_f32(a, b, u), lerp_f32(c, d, u), v)
}

fn fbm(mut x: f32, mut y: f32, octaves: u32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    for o in 0..octaves {
        sum += vnoise(x, y, seed + o as i32 * 31) * amp;
        norm += amp;
        x = x * 2.03 + 11.7;
        y = y * 2.03 - 7.3;
        amp *= 0.5;
    }
    sum / norm.max(1e-5)
}

fn ridged(mut x: f32, mut y: f32, octaves: u32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.55;
    let mut norm = 0.0;
    for o in 0..octaves {
        let n = 1.0 - (vnoise(x, y, seed + o as i32 * 43) * 2.0 - 1.0).abs();
        sum += n * n * amp;
        norm += amp;
        x = x * 2.1 + 5.3;
        y = y * 2.1 + 9.1;
        amp *= 0.5;
    }
    sum / norm.max(1e-5)
}

fn voronoi(x: f32, y: f32, seed: i32) -> (f32, f32) {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let mut d1 = 9.0f32;
    let mut d2 = 9.0f32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let cx = xi + dx;
            let cy = yi + dy;
            let px = cx as f32 + hash2(cx, cy, seed);
            let py = cy as f32 + hash2(cx, cy, seed + 17);
            let d = (px - x).hypot(py - y);
            if d < d1 {
                d2 = d1;
                d1 = d;
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    (d1, d2 - d1)
}

// Compute active state, normalized lifetime [0..1], and fade envelope for a layer at time `t`
pub fn eval_layer_envelope(layer: &VfxLayer, t: f32, stack_dur: f32) -> (bool, f32, f32) {
    if !layer.enabled || layer.opacity <= 1e-4 {
        return (false, 0.0, 0.0);
    }
    if t < layer.start {
        return (false, 0.0, 0.0);
    }
    let elapsed = t - layer.start;
    if layer.interval > 0.001 {
        let local_t = elapsed % layer.interval;
        let active_dur = if layer.dur > 0.001 { layer.dur } else { layer.interval };
        if local_t > active_dur {
            return (false, 1.0, 0.0);
        }
        let u = (local_t / active_dur).clamp(0.0, 1.0);
        let fin = if layer.fade_in > 1e-4 { smoothstep(0.0, layer.fade_in, u) } else { 1.0 };
        let fout = if layer.fade_out > 1e-4 { 1.0 - smoothstep(1.0 - layer.fade_out, 1.0, u) } else { 1.0 };
        (true, u, fin * fout)
    } else if layer.dur > 0.001 {
        let cycle = stack_dur.max(layer.dur);
        let local_t = elapsed % cycle;
        if local_t > layer.dur {
            return (false, 1.0, 0.0);
        }
        let u = (local_t / layer.dur).clamp(0.0, 1.0);
        let fin = if layer.fade_in > 1e-4 { smoothstep(0.0, layer.fade_in, u) } else { 1.0 };
        let fout = if layer.fade_out > 1e-4 { 1.0 - smoothstep(1.0 - layer.fade_out, 1.0, u) } else { 1.0 };
        (true, u, fin * fout)
    } else {
        let cycle = stack_dur.max(1.0);
        let u = (elapsed % cycle) / cycle;
        (true, u, 1.0)
    }
}

fn eval_pattern_value(layer: &VfxLayer, raw_u: f32, raw_v: f32, t: f32, local_u: f32, ext_warp: [f32; 2]) -> f32 {
    let mut u = raw_u + ext_warp[0];
    let mut v = raw_v + ext_warp[1];

    // Rotate around UV center (0.5, 0.5)
    if layer.rot.abs() > 1e-4 {
        let ang = (layer.rot * t).to_radians();
        let (sa, ca) = ang.sin_cos();
        let dx = u - 0.5;
        let dy = v - 0.5;
        u = 0.5 + dx * ca - dy * sa;
        v = 0.5 + dx * sa + dy * ca;
    }

    // Polar UV transform (Cartesian -> Angle, Radius) for portals/shockwaves/auras
    let (pu, pv) = if layer.polar {
        let dx = u - 0.5;
        let dy = v - 0.5;
        let ang = (dy.atan2(dx) / std::f32::consts::TAU).rem_euclid(1.0);
        let rad = dx.hypot(dy) * 2.0;
        (ang, rad)
    } else {
        (u, v)
    };

    let mut su = pu * layer.scale[0] + layer.pan[0] * t;
    let mut sv = pv * layer.scale[1] + layer.pan[1] * t;

    if layer.warp.abs() > 1e-4 {
        let wx = fbm(su + 2.3, sv - 1.7, 3, layer.seed + 101) - 0.5;
        let wy = fbm(su - 4.1, sv + 3.1, 3, layer.seed + 211) - 0.5;
        su += wx * layer.warp * 2.2;
        sv += wy * layer.warp * 2.2;
    }

    match layer.pattern.as_str() {
        "voronoi" | "cells" => {
            let (d1, edge) = voronoi(su, sv, layer.seed);
            let ridge = 1.0 - smoothstep(0.02, 0.24, edge);
            let core = (1.0 - d1).clamp(0.0, 1.0).powf(2.0) * 0.45;
            clamp01(ridge * 0.85 + core)
        }
        "ridged" | "lightning" => {
            let r = ridged(su, sv, 4, layer.seed);
            smoothstep(0.42, 0.92, r).powf(1.5)
        }
        "ring" | "shockwave" => {
            let dx = u - 0.5;
            let dy = v - 0.5;
            let r = dx.hypot(dy) * 2.0;
            let radius = if layer.dur > 0.001 || layer.interval > 0.001 {
                0.14 + local_u * 0.78
            } else {
                0.14 + ((t * 0.65).fract()) * 0.78
            };
            let w_noise = (fbm(su * 2.5, sv * 2.5, 3, layer.seed) - 0.5) * 0.08 * (0.2 + layer.warp);
            let dist = (r + w_noise - radius).abs();
            let ring_val = 1.0 - smoothstep(0.015, 0.14, dist);
            let outer_cut = 1.0 - smoothstep(0.85, 1.0, r);
            clamp01(ring_val * outer_cut)
        }
        "radial" | "glow" => {
            let dx = u - 0.5;
            let dy = v - 0.5;
            let r = dx.hypot(dy) * 2.0;
            let falloff = (1.0 - smoothstep(0.08, 0.92, r)).max(0.0).powf(1.65);
            clamp01(falloff)
        }
        "slash" | "arc" => {
            // Sweeping crescent energy blade trail along U with soft V core
            let edge_v = 1.0 - (v - 0.52).abs() * 2.15;
            let v_mask = smoothstep(0.0, 0.75, edge_v);
            let head_pos = if layer.dur > 0.001 || layer.interval > 0.001 {
                local_u * 1.15
            } else {
                (t * 0.9).fract() * 1.15
            };
            let tail = smoothstep(head_pos - 0.72, head_pos - 0.06, raw_u) * (1.0 - smoothstep(head_pos - 0.04, head_pos + 0.08, raw_u));
            let streak = ridged(su * 2.2, sv * 1.4, 3, layer.seed);
            let core_line = (1.0 - (v - 0.62).abs() * 6.0).clamp(0.0, 1.0).powf(2.0);
            clamp01((v_mask * (0.35 + 0.85 * streak) + core_line * 0.6) * (0.25 + 0.95 * tail))
        }
        "swirl" | "vortex" => {
            let dx = u - 0.5;
            let dy = v - 0.5;
            let r = dx.hypot(dy) * 2.0;
            let ang = dy.atan2(dx) + r * 4.2 - t * 2.6;
            let arms = (ang * layer.scale[0].max(2.0)).sin() * 0.5 + 0.5;
            let n = fbm(ang * 0.8, r * 3.0 - t * 1.4, 3, layer.seed);
            let mask = smoothstep(0.06, 0.28, r) * (1.0 - smoothstep(0.68, 0.98, r));
            clamp01((arms * 0.65 + n * 0.55) * mask)
        }
        "flames" | "fire" => {
            let n = fbm(su, sv, 4, layer.seed);
            let n2 = ridged(su * 1.7 + 3.1, sv * 1.5 - t * 1.2, 3, layer.seed + 7);
            let vertical = (1.0 - smoothstep(0.12, 0.92, raw_v)).max(0.0).powf(0.95) * smoothstep(0.02, 0.16, raw_v);
            let side = 1.0 - smoothstep(0.22, 0.48, (raw_u - 0.5).abs());
            clamp01((n * 0.72 + n2 * 0.45) * vertical * (0.2 + 0.8 * side) * 1.25)
        }
        "sparks" | "stars" => {
            // Anisotropic razor-sharp velocity streak glints (ZERO circular bokeh dots!)
            let streak = ridged(su * 2.2, sv * 0.45 - t * 1.4, 3, layer.seed);
            let fine = ridged(su * 5.2 + 1.7, sv * 0.8 - t * 2.2, 2, layer.seed + 31);
            let mask = smoothstep(0.66, 0.96, streak) * smoothstep(0.45, 0.9, fine);
            let flicker = 0.65 + 0.35 * vnoise(su * 0.9, sv * 0.9 + t * 4.5, layer.seed + 53);
            clamp01(mask * flicker * 1.55)
        }
        "bolt" | "arc_bolt" => {
            // Jagged branching electric lightning bolt with hot plasma core + secondary fork!
            let jitter = (fbm(raw_v * 5.0 - t * 6.0, layer.seed as f32 * 0.7, 4, layer.seed) - 0.5) * 0.42;
            let jitter2 = (ridged(raw_v * 11.0 - t * 9.0, 2.3, 3, layer.seed + 19) - 0.5) * 0.14;
            let d_main = (raw_u - 0.5 + jitter + jitter2).abs();
            let fork_x = 0.5 + jitter * 0.7 + (raw_v - 0.35).max(0.0) * 0.45 * if layer.seed % 2 == 0 { 1.0 } else { -1.0 };
            let d_fork = (raw_u - fork_x + jitter2 * 1.4).abs();
            let main_core = (1.0 - smoothstep(0.004, 0.042, d_main)).powf(1.8);
            let main_halo = (1.0 - smoothstep(0.015, 0.17, d_main)).powf(2.2) * 0.55;
            let fork_val = (1.0 - smoothstep(0.003, 0.024, d_fork)) * smoothstep(0.32, 0.48, raw_v) * (1.0 - smoothstep(0.75, 0.96, raw_v)) * 0.75;
            let end_fade = smoothstep(0.02, 0.12, raw_v) * (1.0 - smoothstep(0.88, 0.98, raw_v));
            clamp01((main_core + main_halo + fork_val) * end_fade)
        }
        "rune" | "magic_circle" => {
            // Multi-ring rotating arcane magic circle with radial star geometry & ticks!
            let dx = u - 0.5;
            let dy = v - 0.5;
            let r = dx.hypot(dy) * 2.0;
            let ang = dy.atan2(dx) + t * 0.85;
            let ring_outer = 1.0 - smoothstep(0.008, 0.036, (r - 0.84).abs());
            let ring_mid = 1.0 - smoothstep(0.006, 0.028, (r - 0.62).abs());
            let ring_in = 1.0 - smoothstep(0.006, 0.026, (r - 0.34).abs());
            let ticks = smoothstep(0.68, 0.94, (ang * 12.0).cos().abs()) * smoothstep(0.62, 0.68, r) * (1.0 - smoothstep(0.79, 0.84, r));
            let star6 = 1.0 - smoothstep(0.02, 0.09, (r - 0.48 - 0.14 * (ang * 6.0).cos()).abs());
            let core_pulse = (1.0 - smoothstep(0.0, 0.28, r)).powf(2.0) * (0.65 + 0.35 * (t * 4.5).sin());
            clamp01((ring_outer + ring_mid * 0.85 + ring_in * 0.9 + ticks * 0.75 + star6 * 0.85 + core_pulse * 0.8) * (1.0 - smoothstep(0.92, 1.0, r)))
        }
        "trail" => {
            // Stylized AAA tapered weapon slash ribbon with sharp leading edge & high-speed streaks!
            let head = if layer.dur > 0.001 || layer.interval > 0.001 { local_u * 1.18 } else { (t * 1.05).fract() * 1.18 };
            let tail_mask = smoothstep(head - 0.78, head - 0.05, raw_u) * (1.0 - smoothstep(head - 0.03, head + 0.06, raw_u));
            let taper_w = 0.08 + 0.36 * smoothstep(head - 0.78, head - 0.08, raw_u);
            let dist_v = (raw_v - 0.56).abs();
            let blade = 1.0 - smoothstep(taper_w * 0.25, taper_w, dist_v);
            let sharp_lead = (1.0 - smoothstep(0.005, 0.055, (raw_v - (0.56 + taper_w * 0.55)).abs())).powf(1.4);
            let streaks = smoothstep(0.32, 0.82, ridged(su * 3.0, sv * 1.8, 3, layer.seed));
            clamp01((blade * (0.45 + 0.75 * streaks) + sharp_lead * 0.9) * tail_mask)
        }
        "smoke" | "cloud" => {
            // Billowing curl-warped volumetric smoke puffs
            let n1 = fbm(su, sv, 4, layer.seed);
            let n2 = fbm(su * 2.1 + n1 * 1.4, sv * 2.1 - t * 0.7, 3, layer.seed + 37);
            let dx = raw_u - 0.5;
            let dy = raw_v - 0.5;
            let rad = 1.0 - smoothstep(0.28, 0.92, dx.hypot(dy) * 2.0);
            clamp01(smoothstep(0.26, 0.76, n1 * 0.55 + n2 * 0.55) * rad)
        }
        "caustic" => {
            let (_, e1) = voronoi(su, sv, layer.seed);
            let (_, e2) = voronoi(su * 1.35 + 1.7, sv * 1.35 - t * 0.6, layer.seed + 29);
            let web = (1.0 - smoothstep(0.01, 0.14, e1)) * 0.7 + (1.0 - smoothstep(0.01, 0.14, e2)) * 0.7;
            clamp01(web.powf(1.25))
        }
        "hex" => {
            let hx = su;
            let hy = sv * 1.1547;
            let gx = hx - (hx + 0.5).floor();
            let gy = hy - (hy + 0.5).floor();
            let d = gx.abs().max(gx.abs() * 0.5 + gy.abs() * 0.866);
            let border = smoothstep(0.41, 0.49, d);
            let pulse = 0.65 + 0.35 * ((raw_v * 6.28 - t * 4.0).sin());
            clamp01(border * pulse)
        }
        "scanline" => {
            let band = ((sv * std::f32::consts::TAU).sin() * 0.5 + 0.5).powf(2.0);
            clamp01(0.25 + 0.75 * band)
        }
        "gradient" => clamp01(1.0 - raw_v),
        _ => {
            // fbm / noise
            let n = fbm(su, sv, 4, layer.seed);
            smoothstep(0.22, 0.82, n)
        }
    }
}

#[inline]
fn srgb_to_lin_c(c: [f32; 3]) -> [f32; 3] {
    let f = |x: f32| x * (x * (x * 0.305306011 + 0.682171111) + 0.012522878);
    [f(c[0]), f(c[1]), f(c[2])]
}

// Evaluate stacked AAA VFX layers at (u, v, t) -> (linear HDR RGB, alpha 0..1)
pub fn eval_vfx_pixel(stack: &VfxStack, u: f32, v: f32, t: f32) -> ([f32; 3], f32) {
    let mut acc_rgb = [0.0f32; 3];
    let mut acc_a = 0.0f32;
    let mut ext_warp = [0.0f32; 2];

    for layer in &stack.layers {
        let (active, local_u, env_a) = eval_layer_envelope(layer, t, stack.duration);
        if !active || env_a <= 1e-4 {
            continue;
        }
        let val = eval_pattern_value(layer, u, v, t, local_u, ext_warp);

        // Flowmap distortion layer: injects UV offset into all subsequent layers above it!
        if layer.blend == "distort" {
            let v2 = eval_pattern_value(layer, u + 0.17, v + 0.29, t, local_u, [0.0, 0.0]);
            let strength = layer.opacity * env_a * 0.22;
            ext_warp[0] += (val - 0.5) * strength;
            ext_warp[1] += (v2 - 0.5) * strength;
            continue;
        }

        // Crisp Stylized AAA Alpha Erosion / Dissolve + Molten Incandescent Edge Glow
        let (mut la, edge_boost) = if layer.erode > 0.001 {
            let thresh = local_u * layer.erode * 0.90;
            let cut = smoothstep(thresh, thresh + 0.075, val);
            let edge = smoothstep(thresh - 0.025, thresh + 0.035, val) * (1.0 - smoothstep(thresh + 0.035, thresh + 0.12, val));
            (cut, edge * layer.edge_glow)
        } else {
            (val, 0.0)
        };

        la = clamp01(la * layer.opacity * env_a);

        // 4-Stop AAA Incandescent Color Ramp (deep outer -> c1 -> c2 -> blazing white-hot core!)
        let c1 = srgb_to_lin_c(hex_to_rgb_f32(&layer.c1));
        let c2 = srgb_to_lin_c(hex_to_rgb_f32(&layer.c2));
        let heat = clamp01(val * 1.18 + edge_boost * 0.45);
        let core_hot = smoothstep(0.76, 1.0, heat);
        let mid_t = smoothstep(0.18, 0.78, heat);
        let mult = layer.intensity * (1.0 + edge_boost * 2.4);
        let lrgb = [
            lerp_f32(lerp_f32(c1[0] * 0.55, c2[0], mid_t), 1.45, core_hot * 0.65) * mult,
            lerp_f32(lerp_f32(c1[1] * 0.55, c2[1], mid_t), 1.40, core_hot * 0.65) * mult,
            lerp_f32(lerp_f32(c1[2] * 0.55, c2[2], mid_t), 1.35, core_hot * 0.65) * mult,
        ];

        match layer.blend.as_str() {
            "mul" | "mask" => {
                let m = lerp_f32(1.0, val * env_a, layer.opacity);
                acc_rgb[0] *= m;
                acc_rgb[1] *= m;
                acc_rgb[2] *= m;
                acc_a *= m;
            }
            "erode" | "sub" => {
                let sub_k = clamp01(val * layer.opacity * env_a);
                acc_a = (acc_a - sub_k).max(0.0);
                let keep = 1.0 - sub_k * 0.85;
                acc_rgb[0] *= keep;
                acc_rgb[1] *= keep;
                acc_rgb[2] *= keep;
            }
            "alpha" | "over" => {
                acc_rgb[0] = lerp_f32(acc_rgb[0], lrgb[0], la);
                acc_rgb[1] = lerp_f32(acc_rgb[1], lrgb[1], la);
                acc_rgb[2] = lerp_f32(acc_rgb[2], lrgb[2], la);
                acc_a = clamp01(acc_a + la * (1.0 - acc_a));
            }
            "screen" => {
                let s0 = clamp01(lrgb[0] * la);
                let s1 = clamp01(lrgb[1] * la);
                let s2 = clamp01(lrgb[2] * la);
                acc_rgb[0] = acc_rgb[0] + s0 * (1.0 - clamp01(acc_rgb[0]));
                acc_rgb[1] = acc_rgb[1] + s1 * (1.0 - clamp01(acc_rgb[1]));
                acc_rgb[2] = acc_rgb[2] + s2 * (1.0 - clamp01(acc_rgb[2]));
                acc_a = clamp01(acc_a + la * (1.0 - acc_a));
            }
            _ => {
                // "add" (Additive HDR glow — default for fire/magic/energy)
                acc_rgb[0] += lrgb[0] * la;
                acc_rgb[1] += lrgb[1] * la;
                acc_rgb[2] += lrgb[2] * la;
                acc_a = clamp01(acc_a + la * 0.85);
            }
        }
    }

    (acc_rgb, clamp01(acc_a))
}

#[inline]
fn tonemap_u8(v: f32) -> u8 {
    let x = v.max(0.0);
    let mapped = ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0);
    (mapped.powf(1.0 / 2.2) * 255.0).round() as u8
}

pub fn evaluate_vfx_frame(stack: &VfxStack, t: f32, res: u32) -> VfxFrame {
    let size = res.clamp(32, 1024) as usize;
    let mut rgba = vec![0u8; size * size * 4];
    let mut hdr = vec![[0.0f32; 3]; size * size];
    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 24);
    let rows_per = (size + threads - 1) / threads;

    thread::scope(|scope| {
        let mut y0 = 0usize;
        for (rgba_band, hdr_band) in rgba.chunks_mut(rows_per * size * 4).zip(hdr.chunks_mut(rows_per * size)) {
            let start_y = y0;
            let band_h = hdr_band.len() / size;
            y0 += band_h;
            scope.spawn(move || {
                for ly in 0..band_h {
                    let y = start_y + ly;
                    let v = (y as f32 + 0.5) / size as f32;
                    for x in 0..size {
                        let u = (x as f32 + 0.5) / size as f32;
                        let (rgb, a) = eval_vfx_pixel(stack, u, v, t);
                        let p = ly * size + x;
                        hdr_band[p] = rgb;
                        let o = p * 4;
                        rgba_band[o] = tonemap_u8(rgb[0]);
                        rgba_band[o + 1] = tonemap_u8(rgb[1]);
                        rgba_band[o + 2] = tonemap_u8(rgb[2]);
                        rgba_band[o + 3] = (a * 255.0).round() as u8;
                    }
                }
            });
        }
    });

    VfxFrame {
        width: size as u32,
        height: size as u32,
        rgba,
        hdr_emissive: hdr,
    }
}

pub fn render_vfx_preview_png(stack: &VfxStack, t: f32, res: u32) -> Vec<u8> {
    let frame = evaluate_vfx_frame(stack, t, res);
    encode_png(frame.width, frame.height, &frame.rgba)
}

pub fn render_vfx_layer_png(layer: &VfxLayer, t: f32, res: u32) -> Vec<u8> {
    let mut tmp = VfxStack::new("preview");
    let mut l = layer.clone();
    l.enabled = true;
    if l.blend == "mul" || l.blend == "mask" || l.blend == "erode" || l.blend == "distort" {
        l.blend = "alpha".into();
    }
    tmp.layers.push(l);
    render_vfx_preview_png(&tmp, t, res)
}

// Game-engine-ready Flipbook / Spritesheet PNG atlas (e.g. 4x4 = 16 frames across duration)
pub fn render_vfx_flipbook_png(stack: &VfxStack, cols: u32, rows: u32, cell_res: u32, duration: f32) -> Vec<u8> {
    let cols = cols.clamp(1, 8) as usize;
    let rows = rows.clamp(1, 8) as usize;
    let cell = cell_res.clamp(32, 256) as usize;
    let total_w = cols * cell;
    let total_h = rows * cell;
    let total_frames = (cols * rows).max(1);
    let dur = duration.max(0.2);

    let is_add = stack.blend != "alpha";
    let mut atlas = vec![0u8; total_w * total_h * 4];
    for f in 0..total_frames {
        let t = (f as f32 / total_frames as f32) * dur;
        let frame = evaluate_vfx_frame(stack, t, cell as u32);
        let cx = (f % cols) * cell;
        let cy = (f / cols) * cell;
        for y in 0..cell {
            for x in 0..cell {
                let p = y * cell + x;
                let dst = ((cy + y) * total_w + cx + x) * 4;
                if is_add {
                    let a = frame.rgba[p * 4 + 3] as f32 / 255.0;
                    let rgb = frame.hdr_emissive[p];
                    atlas[dst] = tonemap_u8(rgb[0] * a);
                    atlas[dst + 1] = tonemap_u8(rgb[1] * a);
                    atlas[dst + 2] = tonemap_u8(rgb[2] * a);
                    atlas[dst + 3] = 255;
                } else {
                    let src = p * 4;
                    atlas[dst..dst + 4].copy_from_slice(&frame.rgba[src..src + 4]);
                }
            }
        }
    }
    encode_png(total_w as u32, total_h as u32, &atlas)
}

// Built-in AAA VFX Layered Templates (textura sobre textura + intervalos + distortion + dissolve)
pub fn vfx_template_stack(template: &str, id: &str) -> VfxStack {
    let mut s = VfxStack::new(id);
    match template.to_lowercase().as_str() {
        "slash" | "sword" => {
            s.duration = 1.6;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("warp_flow", "fbm");
            l0.blend = "distort".into();
            l0.scale = [3.0, 2.0];
            l0.pan = [1.6, 0.2];
            l0.opacity = 0.75;
            let mut l1 = VfxLayer::default_for("blade_arc", "trail");
            l1.c1 = "#0055ff".into();
            l1.c2 = "#aaf8ff".into();
            l1.pan = [1.4, 0.0];
            l1.dur = 1.1;
            l1.interval = 1.6;
            l1.erode = 0.72;
            l1.edge_glow = 1.8;
            l1.intensity = 3.2;
            let mut l2 = VfxLayer::default_for("energy_veins", "ridged");
            l2.c1 = "#4400ff".into();
            l2.c2 = "#ffffff".into();
            l2.scale = [5.0, 2.5];
            l2.pan = [2.2, 0.0];
            l2.dur = 0.95;
            l2.interval = 1.6;
            l2.erode = 0.65;
            l2.edge_glow = 1.1;
            l2.intensity = 2.6;
            l2.opacity = 0.85;
            let mut l3 = VfxLayer::default_for("ember_sparks", "sparks");
            l3.c1 = "#00e0ff".into();
            l3.c2 = "#ffffff".into();
            l3.pan = [1.9, -0.5];
            l3.start = 0.1;
            l3.dur = 1.2;
            l3.interval = 1.6;
            l3.intensity = 3.5;
            s.layers = vec![l0, l1, l2, l3];
        }
        "portal" | "arcane" => {
            s.duration = 3.0;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("warp_vortex", "fbm");
            l0.blend = "distort".into();
            l0.scale = [3.5, 3.5];
            l0.rot = 40.0;
            l0.opacity = 0.8;
            let mut l1 = VfxLayer::default_for("spiral_core", "swirl");
            l1.c1 = "#5500ee".into();
            l1.c2 = "#00f0ff".into();
            l1.scale = [4.0, 2.0];
            l1.rot = 55.0;
            l1.intensity = 2.6;
            let mut l2 = VfxLayer::default_for("caustic_cells", "voronoi");
            l2.c1 = "#220099".into();
            l2.c2 = "#88ffff".into();
            l2.polar = true;
            l2.scale = [6.0, 3.0];
            l2.pan = [0.25, -0.6];
            l2.intensity = 2.1;
            l2.opacity = 0.75;
            let mut l3 = VfxLayer::default_for("pulse_ring", "ring");
            l3.c1 = "#aa44ff".into();
            l3.c2 = "#ffffff".into();
            l3.dur = 1.3;
            l3.interval = 1.5;
            l3.intensity = 3.2;
            let mut l4 = VfxLayer::default_for("radial_mask", "radial");
            l4.blend = "mul".into();
            l4.opacity = 0.95;
            s.layers = vec![l0, l1, l2, l3, l4];
        }
        "shockwave" | "impact" => {
            s.duration = 1.8;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("heat_warp", "fbm");
            l0.blend = "distort".into();
            l0.scale = [4.0, 4.0];
            l0.pan = [0.4, -0.4];
            l0.opacity = 0.7;
            let mut l1 = VfxLayer::default_for("ring_primary", "ring");
            l1.c1 = "#ff4400".into();
            l1.c2 = "#fff2aa".into();
            l1.dur = 1.2;
            l1.interval = 1.8;
            l1.intensity = 3.4;
            let mut l2 = VfxLayer::default_for("ring_echo", "ring");
            l2.c1 = "#ff0055".into();
            l2.c2 = "#ffaa33".into();
            l2.start = 0.28;
            l2.dur = 1.1;
            l2.interval = 1.8;
            l2.intensity = 2.5;
            let mut l3 = VfxLayer::default_for("cracks", "voronoi");
            l3.c1 = "#ff3300".into();
            l3.c2 = "#ffffcc".into();
            l3.polar = true;
            l3.scale = [8.0, 2.5];
            l3.pan = [0.0, -0.9];
            l3.dur = 1.0;
            l3.interval = 1.8;
            l3.erode = 0.7;
            l3.edge_glow = 1.2;
            l3.opacity = 0.8;
            s.layers = vec![l0, l1, l2, l3];
        }
        "lightning" | "plasma" => {
            s.duration = 1.5;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("arc_warp", "fbm");
            l0.blend = "distort".into();
            l0.scale = [5.0, 3.0];
            l0.pan = [1.8, -1.2];
            l0.opacity = 0.9;
            let mut l1 = VfxLayer::default_for("bolt_main", "bolt");
            l1.c1 = "#1155ff".into();
            l1.c2 = "#aaffff".into();
            l1.scale = [3.5, 2.5];
            l1.pan = [0.8, -2.0];
            l1.dur = 0.55;
            l1.interval = 0.75;
            l1.fade_in = 0.04;
            l1.fade_out = 0.35;
            l1.intensity = 3.6;
            let mut l2 = VfxLayer::default_for("bolt_secondary", "bolt");
            l2.c1 = "#7722ff".into();
            l2.c2 = "#88ffff".into();
            l2.scale = [5.0, 3.5];
            l2.pan = [-1.1, -1.6];
            l2.seed = 9;
            l2.start = 0.14;
            l2.dur = 0.45;
            l2.interval = 0.75;
            l2.intensity = 2.8;
            let mut l3 = VfxLayer::default_for("sparks", "sparks");
            l3.c1 = "#44ccff".into();
            l3.c2 = "#ffffff".into();
            l3.pan = [0.3, -1.5];
            l3.intensity = 3.2;
            s.layers = vec![l0, l1, l2, l3];
        }
        "poison" | "toxic" => {
            s.duration = 2.4;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("acid_warp", "fbm");
            l0.blend = "distort".into();
            l0.scale = [3.5, 3.5]; l0.pan = [0.18, -0.65]; l0.opacity = 0.8;
            let mut l1 = VfxLayer::default_for("toxic_cells", "voronoi");
            l1.c1 = "#1a5500".into(); l1.c2 = "#77ff22".into();
            l1.scale = [4.0, 4.0]; l1.pan = [0.1, -0.8]; l1.erode = 0.4; l1.edge_glow = 0.8; l1.intensity = 1.9;
            let mut l2 = VfxLayer::default_for("venom_mist", "fbm");
            l2.c1 = "#330066".into(); l2.c2 = "#44ee66".into();
            l2.scale = [2.8, 2.5]; l2.pan = [-0.2, -0.6]; l2.intensity = 1.5; l2.opacity = 0.7;
            let mut l3 = VfxLayer::default_for("acid_ring", "ring");
            l3.c1 = "#22aa00".into(); l3.c2 = "#ccff55".into();
            l3.dur = 1.1; l3.interval = 1.2; l3.intensity = 1.8;
            let mut l4 = VfxLayer::default_for("radial_cut", "radial");
            l4.blend = "mul".into(); l4.opacity = 1.0;
            s.layers = vec![l0, l1, l2, l3, l4];
        }
        "blackhole" | "void" => {
            s.duration = 3.0;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("grav_warp", "fbm");
            l0.blend = "distort".into();
            l0.scale = [4.0, 4.0]; l0.rot = -60.0; l0.opacity = 0.9;
            let mut l1 = VfxLayer::default_for("accretion", "swirl");
            l1.c1 = "#3b0099".into(); l1.c2 = "#ff66ff".into();
            l1.scale = [5.0, 2.5]; l1.rot = 85.0; l1.intensity = 2.2;
            let mut l2 = VfxLayer::default_for("void_ring", "ring");
            l2.c1 = "#8800ff".into(); l2.c2 = "#ffffff".into();
            l2.dur = 1.4; l2.interval = 1.5; l2.intensity = 2.6;
            let mut l3 = VfxLayer::default_for("void_mask", "radial");
            l3.blend = "mul".into(); l3.opacity = 1.0;
            s.layers = vec![l0, l1, l2, l3];
        }
        "aura" | "shield" => {
            s.duration = 3.0;
            s.blend = "add".into();
            let mut l1 = VfxLayer::default_for("hex_grid", "rune");
            l1.c1 = "#0088ff".into();
            l1.c2 = "#88ffff".into();
            l1.scale = [1.0, 1.0];
            l1.rot = 28.0;
            l1.intensity = 2.4;
            let mut l2 = VfxLayer::default_for("energy_flow", "caustic");
            l2.c1 = "#0033cc".into();
            l2.c2 = "#00ffdd".into();
            l2.scale = [4.0, 4.0];
            l2.pan = [0.25, -0.75];
            l2.intensity = 1.9;
            l2.opacity = 0.65;
            let mut l3 = VfxLayer::default_for("pulse", "ring");
            l3.c1 = "#00ccff".into();
            l3.c2 = "#ffffff".into();
            l3.dur = 1.4;
            l3.interval = 1.5;
            l3.intensity = 2.8;
            s.layers = vec![l1, l2, l3];
        }
        _ => {
            // "fireball" | "fire" (default AAA stacked inferno with crisp radial mask & rich contrast)
            s.duration = 2.2;
            s.blend = "add".into();
            let mut l0 = VfxLayer::default_for("heat_distort", "fbm");
            l0.blend = "distort".into();
            l0.scale = [3.0, 3.0];
            l0.pan = [0.25, -0.85];
            l0.opacity = 0.75;
            let mut l1 = VfxLayer::default_for("base_fire", "flames");
            l1.c1 = "#880800".into();
            l1.c2 = "#ff6a00".into();
            l1.scale = [3.2, 2.4];
            l1.pan = [0.15, -1.1];
            l1.erode = 0.35;
            l1.edge_glow = 0.7;
            l1.intensity = 1.55;
            let mut l2 = VfxLayer::default_for("plasma_veins", "voronoi");
            l2.c1 = "#cc2200".into();
            l2.c2 = "#ffcc33".into();
            l2.scale = [4.5, 4.5];
            l2.pan = [-0.3, -1.3];
            l2.intensity = 1.45;
            l2.opacity = 0.62;
            let mut l3 = VfxLayer::default_for("shock_pulse", "ring");
            l3.c1 = "#ff4400".into();
            l3.c2 = "#ffdd66".into();
            l3.dur = 1.0;
            l3.interval = 1.1;
            l3.intensity = 1.65;
            let mut l4 = VfxLayer::default_for("embers", "sparks");
            l4.c1 = "#ff6600".into();
            l4.c2 = "#ffee99".into();
            l4.scale = [7.0, 7.0];
            l4.pan = [0.2, -1.6];
            l4.intensity = 2.1;
            let mut l5 = VfxLayer::default_for("soft_mask", "radial");
            l5.blend = "mul".into();
            l5.opacity = 1.0;
            s.layers = vec![l0, l1, l2, l3, l4, l5];
        }
    }
    s
}
