// MeshForge 3D Particle Emitter Engine 2.0 (0 external deps)
// Deterministic physics simulation at any time `t`: gravity, velocity cone/sphere/ring,
// exponential drag, point attractors (charge suction), multi-octave 3D curl turbulence,
// vortex spin, floor bounce, 3-stop color ramp, size curves, velocity stretch & per-particle flipbook age!

use serde::{Deserialize, Serialize};

use crate::math::{euler_deg_to_quat, lerp_f32, mat4_to_quat_trans, quat_mul, quat_rotate_vec3, Mat4, Vec3};
use crate::textures::hex_to_rgb_f32;

fn default_drag() -> f32 {
    0.4
}

fn default_orient() -> String {
    "auto".to_string()
}

fn default_size_curve() -> String {
    "linear".to_string()
}

fn default_true() -> bool {
    true
}

fn default_floor_y() -> f32 {
    0.02
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmitterDef {
    pub id: String,
    pub pos: [f32; 3],
    #[serde(default)]
    pub rot: [f32; 3],     // emitter Euler rotation in degrees (Rz * Ry * Rx)
    pub shape: String,     // point | sphere | cone | ring
    pub radius: f32,
    pub count: u32,        // max active particles
    pub interval: f32,     // 0 = continuous stream; >0 = periodic burst every `interval` sec
    pub lifetime: f32,     // particle life in seconds
    pub speed: f32,
    pub spread_deg: f32,   // cone spread angle
    pub gravity: f32,      // Y acceleration (negative = fall, positive = rise like fire/smoke)
    pub size_start: f32,
    pub size_end: f32,
    pub c1: String,
    pub c2: String,
    #[serde(default)]
    pub c3: Option<String>, // optional 3rd end color stop (e.g. white -> orange -> ember)
    pub intensity: f32,
    pub blend: String,     // add | alpha
    pub seed: u32,
    pub enabled: bool,
    #[serde(default)]
    pub turbulence: f32,   // 3D curl-noise displacement amplitude
    #[serde(default)]
    pub vortex: f32,       // angular orbit speed (rad/sec) around Y axis
    #[serde(default)]
    pub bounce: f32,       // 0..1 floor bounce restitution at y=0.02
    #[serde(default)]
    pub parent: Option<String>,    // attach origin to objId or "rigId:boneName"
    #[serde(default)]
    pub vfx: Option<String>,       // optional VfxStack id for textured animated sprite particles
    #[serde(default)]
    pub mesh_kind: Option<String>, // optional 3D debris mesh: rock|shard|cube|ember
    #[serde(default)]
    pub light_intensity: f32,      // >0 injects dynamic point light into scene
    #[serde(default)]
    pub attractor: Option<[f32; 3]>, // optional world/local pull point (None + attract_strength > 0 pulls to emitter origin!)
    #[serde(default)]
    pub attract_strength: f32,     // 0..10 inward suction pull force (charge orbs / blackhole!)
    #[serde(default = "default_drag")]
    pub drag: f32,                 // 0..8 exponential velocity brake (high = crisp anime pop-and-brake burst)
    #[serde(default)]
    pub stretch: f32,              // 0..6 velocity streak elongation multiplier (0 = auto)
    #[serde(default = "default_orient")]
    pub orient: String,            // auto | vel | star | smoke | shard | ground
    #[serde(default = "default_size_curve")]
    pub size_curve: String,        // linear | pop | bell | pulse
    #[serde(default)]
    pub sim: String,               // "" | "analytical" | "stepped" (fixed-dt 1/60s Velocity-Verlet)
    #[serde(default)]
    pub ribbon: bool,              // true = connect consecutive trail samples per particle into velocity-aligned quads
    #[serde(default)]
    pub start_time: f32,           // animation start time (seconds); emits nothing before `start_time`
    #[serde(default)]
    pub end_time: Option<f32>,     // optional stop-spawning time (seconds); existing particles finish lifetime naturally
    #[serde(default)]
    pub oneshot: bool,             // true = single burst starting at `start_time` (never loops!)
    #[serde(default = "default_true")]
    pub prewarm: bool,             // false = start stream cleanly from t=0 without pre-filled particles
    #[serde(default = "default_floor_y")]
    pub floor_y: f32,              // configurable collision/bounce floor height (default 0.02; supports elevated platforms!)
    #[serde(default)]
    pub radial_speed: f32,         // outward (>0) or inward (<0) radial velocity burst along XZ spawn vector
}

impl EmitterDef {
    pub fn template(id: &str, tpl: &str, pos: [f32; 3]) -> Self {
        let mut base = match tpl.to_lowercase().as_str() {
            "fire" | "flames" => Self {
                id: id.into(), pos, rot: [0.0; 3], shape: "cone".into(), radius: 0.35, count: 56,
                interval: 0.0, lifetime: 1.2, speed: 1.6, spread_deg: 24.0, gravity: 1.4,
                size_start: 0.28, size_end: 0.04, c1: "#ffffcc".into(), c2: "#ff7711".into(),
                c3: Some("#991100".into()),
                intensity: 2.6, blend: "add".into(), seed: 7, enabled: true,
                turbulence: 0.45, vortex: 0.5, bounce: 0.0, parent: None, vfx: None, mesh_kind: None, light_intensity: 1.4,
                attractor: None, attract_strength: 0.0, drag: 0.4, stretch: 0.0, orient: "auto".into(), size_curve: "pop".into(),
                sim: String::new(), ribbon: false, start_time: 0.0, end_time: None, oneshot: false, prewarm: true,
                floor_y: 0.02, radial_speed: 0.0,
            },
            "smoke" => Self {
                id: id.into(), pos, rot: [0.0; 3], shape: "sphere".into(), radius: 0.3, count: 40,
                interval: 0.0, lifetime: 2.2, speed: 0.9, spread_deg: 35.0, gravity: 0.55,
                size_start: 0.22, size_end: 0.72, c1: "#68707c".into(), c2: "#22262e".into(),
                c3: None,
                intensity: 0.85, blend: "alpha".into(), seed: 13, enabled: true,
                turbulence: 0.55, vortex: 0.25, bounce: 0.0, parent: None, vfx: None, mesh_kind: None, light_intensity: 0.0,
                attractor: None, attract_strength: 0.0, drag: 0.8, stretch: 0.0, orient: "smoke".into(), size_curve: "bell".into(),
                sim: String::new(), ribbon: false, start_time: 0.0, end_time: None, oneshot: false, prewarm: true,
                floor_y: 0.02, radial_speed: 0.0,
            },
            "charge" | "suction" | "gather" => Self {
                id: id.into(), pos, rot: [0.0; 3], shape: "sphere".into(), radius: 1.65, count: 72,
                interval: 0.0, lifetime: 0.95, speed: 0.35, spread_deg: 180.0, gravity: 0.0,
                size_start: 0.14, size_end: 0.02, c1: "#ffffff".into(), c2: "#ff2255".into(),
                c3: Some("#6600cc".into()),
                intensity: 3.4, blend: "add".into(), seed: 73, enabled: true,
                turbulence: 0.22, vortex: 3.6, bounce: 0.0, parent: None, vfx: None, mesh_kind: None, light_intensity: 2.0,
                attractor: None, attract_strength: 4.5, drag: 0.2, stretch: 2.6, orient: "vel".into(), size_curve: "pop".into(),
                sim: String::new(), ribbon: false, start_time: 0.0, end_time: None, oneshot: false, prewarm: true,
                floor_y: 0.02, radial_speed: 0.0,
            },
            "magic" | "aura" | "vortex" => Self {
                id: id.into(), pos, rot: [0.0; 3], shape: "ring".into(), radius: 1.15, count: 64,
                interval: 0.0, lifetime: 1.8, speed: 0.85, spread_deg: 18.0, gravity: 0.4,
                size_start: 0.14, size_end: 0.02, c1: "#ffffff".into(), c2: "#00f0ff".into(),
                c3: Some("#7722ff".into()),
                intensity: 3.0, blend: "add".into(), seed: 29, enabled: true,
                turbulence: 0.28, vortex: 2.4, bounce: 0.0, parent: None, vfx: None, mesh_kind: None, light_intensity: 1.2,
                attractor: None, attract_strength: 0.0, drag: 0.4, stretch: 0.0, orient: "star".into(), size_curve: "bell".into(),
                sim: String::new(), ribbon: false, start_time: 0.0, end_time: None, oneshot: false, prewarm: true,
                floor_y: 0.02, radial_speed: 0.0,
            },
            "burst" | "explosion" => Self {
                id: id.into(), pos, rot: [0.0; 3], shape: "sphere".into(), radius: 0.15, count: 72,
                interval: 1.4, lifetime: 1.1, speed: 3.8, spread_deg: 180.0, gravity: -4.2,
                size_start: 0.16, size_end: 0.02, c1: "#ffffff".into(), c2: "#ffbb33".into(),
                c3: Some("#ff2200".into()),
                intensity: 3.2, blend: "add".into(), seed: 41, enabled: true,
                turbulence: 0.32, vortex: 0.0, bounce: 0.45, parent: None, vfx: None, mesh_kind: None, light_intensity: 2.2,
                attractor: None, attract_strength: 0.0, drag: 2.2, stretch: 2.4, orient: "vel".into(), size_curve: "pop".into(),
                sim: String::new(), ribbon: false, start_time: 0.0, end_time: None, oneshot: false, prewarm: true,
                floor_y: 0.02, radial_speed: 0.0,
            },
            "debris" | "shards" | "rocks" => Self {
                id: id.into(), pos, rot: [0.0; 3], shape: "sphere".into(), radius: 0.22, count: 28,
                interval: 1.6, lifetime: 1.35, speed: 3.1, spread_deg: 120.0, gravity: -6.8,
                size_start: 0.13, size_end: 0.06, c1: "#9ea8b8".into(), c2: "#484e58".into(),
                c3: None,
                intensity: 1.0, blend: "alpha".into(), seed: 67, enabled: true,
                turbulence: 0.08, vortex: 0.35, bounce: 0.42, parent: None, vfx: None, mesh_kind: Some("shard".into()), light_intensity: 0.0,
                attractor: None, attract_strength: 0.0, drag: 0.3, stretch: 0.0, orient: "shard".into(), size_curve: "linear".into(),
                sim: String::new(), ribbon: false, start_time: 0.0, end_time: None, oneshot: false, prewarm: true,
                floor_y: 0.02, radial_speed: 0.0,
            },
            "snow" | "dust" => Self {
                id: id.into(), pos, rot: [0.0; 3], shape: "ring".into(), radius: 2.2, count: 64,
                interval: 0.0, lifetime: 3.0, speed: 0.4, spread_deg: 25.0, gravity: -0.45,
                size_start: 0.09, size_end: 0.07, c1: "#e8f4ff".into(), c2: "#99ccff".into(),
                c3: None,
                intensity: 1.2, blend: "alpha".into(), seed: 53, enabled: true,
                turbulence: 0.65, vortex: 0.3, bounce: 0.0, parent: None, vfx: None, mesh_kind: None, light_intensity: 0.0,
                attractor: None, attract_strength: 0.0, drag: 0.4, stretch: 0.0, orient: "auto".into(), size_curve: "bell".into(),
                sim: String::new(), ribbon: false, start_time: 0.0, end_time: None, oneshot: false, prewarm: true,
                floor_y: 0.02, radial_speed: 0.0,
            },
            _ => Self {
                id: id.into(), pos, rot: [0.0; 3], shape: "cone".into(), radius: 0.18, count: 56,
                interval: 0.0, lifetime: 1.0, speed: 2.6, spread_deg: 55.0, gravity: -4.8,
                size_start: 0.08, size_end: 0.012, c1: "#ffffff".into(), c2: "#ff6600".into(),
                c3: Some("#aa1100".into()),
                intensity: 3.0, blend: "add".into(), seed: 1, enabled: true,
                turbulence: 0.25, vortex: 0.0, bounce: 0.52, parent: None, vfx: None, mesh_kind: None, light_intensity: 0.8,
                attractor: None, attract_strength: 0.0, drag: 1.2, stretch: 2.2, orient: "vel".into(), size_curve: "pop".into(),
                sim: String::new(), ribbon: false, start_time: 0.0, end_time: None, oneshot: false, prewarm: true,
                floor_y: 0.02, radial_speed: 0.0,
            },
        };
        if tpl.eq_ignore_ascii_case("vortex") {
            base.vortex = 4.2;
            base.turbulence = 0.45;
            base.attract_strength = 1.6;
        }
        base
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ParticleSample {
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub size: f32,
    pub rgb_lin: [f32; 3],
    pub alpha: f32,
    pub additive: bool,
    pub style: u8, // 0=velocity spark streak, 1=4-point magic star glint, 2=wispy smoke cloud, 3=crystal shard, 4=ground shock disc
    pub rot: f32,
    pub age_u: f32,  // normalized 0..1 particle age for per-particle flipbook frame & animation
    pub stretch: f32, // velocity streak elongation factor
}

fn hash_u32(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^= x >> 16;
    (x as f32) / (u32::MAX as f32)
}

fn srgb_lin(c: [f32; 3]) -> [f32; 3] {
    [c[0].powf(2.2), c[1].powf(2.2), c[2].powf(2.2)]
}

/// Smooth 2-octave 3D vector potential Psi(x, y, z) for divergence-free curl turbulence.
#[inline]
fn curl_potential_3d(x: f32, y: f32, z: f32) -> [f32; 3] {
    let px1 = (y * 1.13 + z * 0.79).sin() + (z * 1.41 - x * 0.67).cos() * 0.7;
    let py1 = (z * 1.17 + x * 0.83).sin() + (x * 1.37 - y * 0.71).cos() * 0.7;
    let pz1 = (x * 1.21 + y * 0.73).sin() + (y * 1.43 - z * 0.61).cos() * 0.7;
    let qx = x * 2.05 + 3.7;
    let qy = y * 2.05 - 5.1;
    let qz = z * 2.05 + 2.3;
    let px2 = (qy * 1.27 - qz * 0.89).sin() * 0.45 + (qz * 1.11 + qx * 0.77).cos() * 0.35;
    let py2 = (qz * 1.31 - qx * 0.83).sin() * 0.45 + (qx * 1.19 + qy * 0.73).cos() * 0.35;
    let pz2 = (qx * 1.23 - qy * 0.91).sin() * 0.45 + (qy * 1.13 + qz * 0.79).cos() * 0.35;
    [px1 + px2, py1 + py2, pz1 + pz2]
}

/// True finite-difference divergence-free 3D curl velocity: curl(Psi) = (dPz/dy - dPy/dz, dPx/dz - dPz/dx, dPy/dx - dPx/dy).
fn curl_velocity_3d(x: f32, y: f32, z: f32, t: f32, seed: u32) -> [f32; 3] {
    const EPS: f32 = 0.04;
    const INV_2EPS: f32 = 0.5 / EPS;
    const SCALE: f32 = 0.22;
    let s = (seed % 997) as f32 * 0.13;
    let px = x * 1.15 + s + t * 0.65;
    let py = y * 1.15 - s * 0.7 + t * 0.50;
    let pz = z * 1.15 + s * 1.1 - t * 0.58;
    let p_xp = curl_potential_3d(px + EPS, py, pz);
    let p_xm = curl_potential_3d(px - EPS, py, pz);
    let p_yp = curl_potential_3d(px, py + EPS, pz);
    let p_ym = curl_potential_3d(px, py - EPS, pz);
    let p_zp = curl_potential_3d(px, py, pz + EPS);
    let p_zm = curl_potential_3d(px, py, pz - EPS);
    let dpz_dy = (p_yp[2] - p_ym[2]) * INV_2EPS;
    let dpy_dz = (p_zp[1] - p_zm[1]) * INV_2EPS;
    let dpx_dz = (p_zp[0] - p_zm[0]) * INV_2EPS;
    let dpz_dx = (p_xp[2] - p_xm[2]) * INV_2EPS;
    let dpy_dx = (p_xp[1] - p_xm[1]) * INV_2EPS;
    let dpx_dy = (p_yp[0] - p_ym[0]) * INV_2EPS;
    [
        (dpz_dy - dpy_dz) * SCALE,
        (dpx_dz - dpz_dx) * SCALE,
        (dpy_dx - dpx_dy) * SCALE,
    ]
}

enum ParsedSizeCurve {
    Keyframes(Vec<(f32, f32)>),
    Pop,
    Bell,
    Pulse,
    Linear,
}

fn parse_size_curve(curve: &str) -> ParsedSizeCurve {
    if curve.contains(':') {
        let mut pts: Vec<(f32, f32)> = curve
            .split(',')
            .filter_map(|p| {
                let (kt, kv) = p.split_once(':')?;
                Some((kt.trim().parse::<f32>().ok()?, kv.trim().parse::<f32>().ok()?))
            })
            .collect();
        if !pts.is_empty() {
            pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            return ParsedSizeCurve::Keyframes(pts);
        }
    }
    if curve.eq_ignore_ascii_case("pop") {
        ParsedSizeCurve::Pop
    } else if curve.eq_ignore_ascii_case("bell") {
        ParsedSizeCurve::Bell
    } else if curve.eq_ignore_ascii_case("pulse") {
        ParsedSizeCurve::Pulse
    } else {
        ParsedSizeCurve::Linear
    }
}

#[inline]
fn eval_parsed_size_curve(curve: &ParsedSizeCurve, s0: f32, s1: f32, u: f32) -> f32 {
    match curve {
        ParsedSizeCurve::Keyframes(pts) => {
            let base = s0.max(s1).max(0.01);
            if u <= pts[0].0 {
                return (base * pts[0].1).max(0.004);
            }
            for w in pts.windows(2) {
                if u <= w[1].0 {
                    let frac = ((u - w[0].0) / (w[1].0 - w[0].0).max(1e-4)).clamp(0.0, 1.0);
                    return (base * lerp_f32(w[0].1, w[1].1, frac)).max(0.004);
                }
            }
            (base * pts.last().unwrap().1).max(0.004)
        }
        ParsedSizeCurve::Pop => {
            let base = lerp_f32(s0, s1, u);
            let env = if u < 0.12 { (u / 0.12).sqrt() * 1.15 } else { 1.15 - (u - 0.12) * 0.17 };
            (base * env).max(0.005)
        }
        ParsedSizeCurve::Bell => {
            let env = (u * std::f32::consts::PI).sin().powf(0.55);
            (s0.max(s1) * env).max(0.005)
        }
        ParsedSizeCurve::Pulse => {
            let base = lerp_f32(s0, s1, u);
            let env = 0.78 + 0.28 * (u * std::f32::consts::TAU * 2.0).sin();
            (base * env).max(0.005)
        }
        ParsedSizeCurve::Linear => lerp_f32(s0, s1, u).max(0.005),
    }
}

#[inline]
fn resolve_particle_style(orient: &str, additive: bool, gravity: f32, shape: &str) -> u8 {
    if orient.eq_ignore_ascii_case("vel") || orient.eq_ignore_ascii_case("streak") || orient.eq_ignore_ascii_case("spark") {
        0
    } else if orient.eq_ignore_ascii_case("star") || orient.eq_ignore_ascii_case("glint") {
        1
    } else if orient.eq_ignore_ascii_case("smoke") || orient.eq_ignore_ascii_case("cloud") {
        2
    } else if orient.eq_ignore_ascii_case("shard") || orient.eq_ignore_ascii_case("diamond") {
        3
    } else if orient.eq_ignore_ascii_case("ground") || orient.eq_ignore_ascii_case("ring") || orient.eq_ignore_ascii_case("flat") {
        4
    } else if orient.eq_ignore_ascii_case("cube")
        || orient.eq_ignore_ascii_case("vox")
        || orient.eq_ignore_ascii_case("voxel")
        || orient.eq_ignore_ascii_case("square")
    {
        5
    } else if orient.eq_ignore_ascii_case("frame") || orient.eq_ignore_ascii_case("vox_frame") || orient.eq_ignore_ascii_case("hollow") {
        6
    } else if orient.eq_ignore_ascii_case("orb")
        || orient.eq_ignore_ascii_case("dot")
        || orient.eq_ignore_ascii_case("ember")
        || orient.eq_ignore_ascii_case("mote")
        || orient.eq_ignore_ascii_case("bokeh")
    {
        7
    } else if orient.eq_ignore_ascii_case("petal")
        || orient.eq_ignore_ascii_case("leaf")
        || orient.eq_ignore_ascii_case("feather")
    {
        8
    } else if orient.eq_ignore_ascii_case("blossom")
        || orient.eq_ignore_ascii_case("flower")
        || orient.eq_ignore_ascii_case("rosette")
    {
        9
    } else if !additive {
        if gravity > 0.0 { 2 } else { 3 }
    } else if shape == "ring" {
        1
    } else {
        0
    }
}

/// Solve analytical parabolic floor bounce at `floor_y` with restitution `damp` and downward `gravity < 0`.
#[inline]
fn solve_parabolic_floor_bounce(
    y0: f32,
    vy0: f32,
    drag_k: f32,
    gravity: f32,
    age: f32,
    floor_y: f32,
    damp: f32,
) -> (f32, f32) {
    let eval_y = |tau: f32| -> f32 {
        let dt_d = if drag_k > 0.02 { (1.0 - (-drag_k * tau).exp()) / drag_k } else { tau };
        y0 + vy0 * dt_d + 0.5 * gravity * tau * tau - floor_y
    };
    if y0 < floor_y {
        return (floor_y, 0.0);
    }
    // Find exact first floor impact time `t_hit` in [0, age]
    let t_hit = if drag_k <= 0.02 {
        let disc = (vy0 * vy0 - 2.0 * gravity * (y0 - floor_y)).max(0.0);
        ((-vy0 - disc.sqrt()) / gravity).clamp(0.0, age)
    } else {
        let mut lo = 0.0f32;
        let mut hi = age;
        for _ in 0..8 {
            let mid = 0.5 * (lo + hi);
            if eval_y(mid) > 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    };
    let vel_decay_hit = if drag_k > 0.02 { (-drag_k * t_hit).exp() } else { 1.0 };
    let v_hit = vy0 * vel_decay_hit + gravity * t_hit;
    let mut rem = (age - t_hit).max(0.0);
    let mut v_b = (-v_hit).max(0.0) * damp;
    let neg_g = -gravity;
    for _ in 0..8 {
        if v_b < 0.04 {
            return (floor_y, 0.0);
        }
        let t_air = 2.0 * v_b / neg_g;
        if rem <= t_air {
            let py = (floor_y + v_b * rem + 0.5 * gravity * rem * rem).max(floor_y);
            let vy = v_b + gravity * rem;
            return (py, vy);
        }
        rem -= t_air;
        v_b *= damp;
    }
    (floor_y, 0.0)
}

#[inline]
fn eval_color_ramp(c1: [f32; 3], c2: [f32; 3], c3: Option<[f32; 3]>, intensity: f32, u: f32) -> [f32; 3] {
    if let Some(c3v) = c3 {
        if u < 0.45 {
            let k = u / 0.45;
            [
                lerp_f32(c1[0], c2[0], k) * intensity,
                lerp_f32(c1[1], c2[1], k) * intensity,
                lerp_f32(c1[2], c2[2], k) * intensity,
            ]
        } else {
            let k = (u - 0.45) / 0.55;
            [
                lerp_f32(c2[0], c3v[0], k) * intensity,
                lerp_f32(c2[1], c3v[1], k) * intensity,
                lerp_f32(c2[2], c3v[2], k) * intensity,
            ]
        }
    } else {
        [
            lerp_f32(c1[0], c2[0], u) * intensity,
            lerp_f32(c1[1], c2[1], u) * intensity,
            lerp_f32(c1[2], c2[2], u) * intensity,
        ]
    }
}

/// Deterministic fixed-dt (1/60s) Velocity-Verlet particle simulation with gravity, drag,
/// divergence-free 3D curl, vortex swirl, attractor, floor bounce + friction damping,
/// optional secondary bounce sparks, and trail point capture for ribbon mode.
#[allow(clippy::too_many_arguments)]
fn simulate_particle_verlet(
    em: &EmitterDef,
    p0: Vec3,
    v0: Vec3,
    origin_v: Vec3,
    up_axis_w: Vec3,
    attract_target: Vec3,
    drag_k: f32,
    attract_k: f32,
    t_now: f32,
    age: f32,
    s2: u32,
    capture_trail: bool,
) -> (Vec3, Vec3, Vec<Vec3>, Option<(Vec3, f32, f32)>) {
    const DT: f32 = 1.0 / 60.0;
    let floor_y = em.floor_y;
    let total_steps = (age / DT).floor().min(240.0) as usize;
    let rem_dt = (age - total_steps as f32 * DT).clamp(0.0, DT);
    let damp = if em.bounce > 0.02 { em.bounce.clamp(0.0, 0.92) } else { 0.0 };
    let fric = 0.72 + 0.20 * damp;
    let t_birth = t_now - age;

    let mut pos = p0;
    let mut vel = v0;
    let mut bounce_hit: Option<(Vec3, f32, f32)> = None;
    let trail_keep = 6usize;
    let trail_start_step = total_steps.saturating_sub(trail_keep * 2);
    let mut trail: Vec<Vec3> = if capture_trail { Vec::with_capacity(trail_keep + 1) } else { Vec::new() };
    if capture_trail && total_steps == 0 {
        trail.push(pos);
    }

    let accel = |p: Vec3, v: Vec3, sim_t: f32| -> Vec3 {
        let mut a = Vec3::new(-v.x * drag_k, em.gravity - v.y * drag_k, -v.z * drag_k);
        if em.turbulence > 1e-4 {
            let c = curl_velocity_3d(p.x, p.y, p.z, sim_t, s2);
            let k = em.turbulence * 3.5;
            a.x += c[0] * k;
            a.y += c[1] * k * 0.65;
            a.z += c[2] * k;
        }
        if em.vortex.abs() > 1e-4 {
            let rel = p - origin_v;
            let tang = up_axis_w.cross(rel);
            let t_len = tang.len();
            if t_len > 1e-4 {
                let swirl = tang * (em.vortex / t_len.max(0.25));
                a = a + swirl;
            }
        }
        if attract_k > 0.01 {
            let to_att = attract_target - p;
            a = a + to_att * (attract_k * 2.5);
        }
        a
    };

    let mut elapsed = 0.0f32;
    let mut cur_a = accel(pos, vel, t_birth);
    for step in 0..=total_steps {
        let step_dt = if step < total_steps { DT } else { rem_dt };
        if step_dt <= 1e-6 {
            continue;
        }
        let v_half = vel + cur_a * (0.5 * step_dt);
        let mut p_next = pos + v_half * step_dt;
        elapsed += step_dt;
        let sim_t = t_birth + elapsed;
        let next_a = accel(p_next, v_half, sim_t);
        let mut v_next = v_half + next_a * (0.5 * step_dt);

        if p_next.y < floor_y {
            p_next.y = floor_y;
            if v_next.y < 0.0 {
                let impact_spd = -v_next.y;
                if bounce_hit.is_none() && damp > 0.05 && impact_spd > 0.8 {
                    bounce_hit = Some((p_next, impact_spd, elapsed));
                }
                v_next.y = impact_spd * damp;
                v_next.x *= fric;
                v_next.z *= fric;
            }
        }
        pos = p_next;
        vel = v_next;
        cur_a = next_a;
        if capture_trail && step >= trail_start_step && ((step - trail_start_step) % 2 == 0 || step == total_steps) {
            trail.push(pos);
        }
    }
    if capture_trail && trail.last().map(|&lp| (lp - pos).len_sq() > 1e-6).unwrap_or(true) {
        trail.push(pos);
    }
    (pos, vel, trail, bounce_hit)
}

#[inline]
fn push_ribbon_segments(
    out: &mut Vec<ParticleSample>,
    trail: &[Vec3],
    base_size: f32,
    base_alpha: f32,
    rgb_lin: [f32; 3],
    additive: bool,
    rot: f32,
    age_u: f32,
) {
    if trail.len() < 2 {
        return;
    }
    let segs = trail.len() - 1;
    for k in 0..segs {
        let p0 = trail[k];
        let p1 = trail[k + 1];
        let d = p1 - p0;
        let seg_len = d.len();
        if seg_len < 1e-4 {
            continue;
        }
        let frac = (k + 1) as f32 / segs as f32; // 0 = oldest tail, 1 = head
        let mid = (p0 + p1) * 0.5;
        let seg_sz = (base_size * (0.35 + 0.65 * frac)).max(0.004);
        let seg_a = (base_alpha * (0.20 + 0.80 * frac)).clamp(0.0, 1.0);
        let seg_stretch = (seg_len / seg_sz).clamp(1.0, 8.0);
        out.push(ParticleSample {
            pos: mid.to_arr(),
            vel: (d / seg_len * seg_len.max(0.5)).to_arr(),
            size: seg_sz,
            rgb_lin,
            alpha: seg_a,
            additive,
            style: 0, // velocity-aligned streak quad bridging p0 -> p1
            rot,
            age_u,
            stretch: seg_stretch,
        });
    }
}

/// Build a continuous triangle-strip `Mesh` connecting velocity-aligned ribbon trails for all particles.
#[allow(dead_code)]
pub fn build_particle_ribbon_mesh(
    em: &EmitterDef,
    t: f32,
    origin: [f32; 3],
    rot_quat: [f32; 4],
) -> crate::mesh::Mesh {
    let mut m = crate::mesh::Mesh::new();
    let samples = evaluate_emitter_with_basis(em, t, origin, rot_quat);
    for s in &samples {
        let p = Vec3::from_arr(s.pos);
        let v = Vec3::from_arr(s.vel);
        let dir = if v.len_sq() > 1e-8 { v.norm() } else { Vec3::new(0.0, 1.0, 0.0) };
        let up_ref = if dir.y.abs() < 0.92 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        let side = dir.cross(up_ref).norm();
        let nrm = side.cross(dir).norm();
        let hl = s.size * s.stretch * 0.5;
        let hw = s.size * 0.5;
        let p0 = p - dir * hl;
        let p1 = p + dir * hl;
        let b = m.positions.len() as u32;
        let vc = [s.rgb_lin[0], s.rgb_lin[1], s.rgb_lin[2], s.alpha];
        m.push_vert(p0 - side * hw, nrm, crate::math::Vec2::new(0.0, 0.0));
        m.colors.push(vc);
        m.push_vert(p0 + side * hw, nrm, crate::math::Vec2::new(0.0, 1.0));
        m.colors.push(vc);
        m.push_vert(p1 + side * hw, nrm, crate::math::Vec2::new(1.0, 1.0));
        m.colors.push(vc);
        m.push_vert(p1 - side * hw, nrm, crate::math::Vec2::new(1.0, 0.0));
        m.colors.push(vc);
        m.push_quad(b, b + 1, b + 2, b + 3);
    }
    m
}

// Deterministic physics evaluation at time `t` (exact parity between CPU renderer and WebGL2!)
#[allow(dead_code)]
pub fn evaluate_emitter(em: &EmitterDef, t: f32) -> Vec<ParticleSample> {
    evaluate_emitter_at(em, t, em.pos)
}

pub fn evaluate_emitter_at(em: &EmitterDef, t: f32, origin: [f32; 3]) -> Vec<ParticleSample> {
    let q = euler_deg_to_quat(em.rot);
    evaluate_emitter_with_basis(em, t, origin, q)
}

#[allow(dead_code)]
pub fn evaluate_emitter_xform(em: &EmitterDef, t: f32, world: Mat4) -> Vec<ParticleSample> {
    let (wq, wt) = mat4_to_quat_trans(world);
    let q = quat_mul(wq, euler_deg_to_quat(em.rot));
    evaluate_emitter_with_basis(em, t, wt, q)
}

pub fn evaluate_emitter_with_basis(
    em: &EmitterDef,
    t: f32,
    origin: [f32; 3],
    rot_quat: [f32; 4],
) -> Vec<ParticleSample> {
    if !em.enabled || em.count == 0 || em.lifetime <= 0.01 {
        return Vec::new();
    }
    if t < em.start_time - 1e-4 {
        return Vec::new();
    }
    let rel_t = (t - em.start_time).max(0.0);
    let end_rel = em.end_time.map(|et| (et - em.start_time).max(0.0));
    if let Some(er) = end_rel {
        if rel_t > er + em.lifetime + 0.05 {
            return Vec::new();
        }
    }
    if em.oneshot && rel_t > em.lifetime + 0.25 {
        return Vec::new();
    }
    let n = em.count.min(2048);
    let c1 = srgb_lin(hex_to_rgb_f32(&em.c1));
    let c2 = srgb_lin(hex_to_rgb_f32(&em.c2));
    let c3 = em.c3.as_deref().map(|h| srgb_lin(hex_to_rgb_f32(h)));
    let additive = em.blend != "alpha";
    let drag_k = em.drag.clamp(0.0, 8.0);
    let attract_k = em.attract_strength.clamp(0.0, 12.0);
    let attract_target = em.attractor.unwrap_or(origin);
    let parsed_curve = parse_size_curve(&em.size_curve);
    let style = resolve_particle_style(&em.orient, additive, em.gravity, &em.shape);
    let stretch = if em.stretch > 0.05 { em.stretch.clamp(0.4, 6.0) } else { 2.4 };
    let has_rot = rot_quat[0].abs() > 1e-5 || rot_quat[1].abs() > 1e-5 || rot_quat[2].abs() > 1e-5;
    let is_stepped = em.sim.eq_ignore_ascii_case("stepped");
    let origin_v = Vec3::from_arr(origin);
    let attract_v = Vec3::from_arr(attract_target);
    let up_axis_w = if has_rot {
        quat_rotate_vec3(rot_quat, Vec3::new(0.0, 1.0, 0.0)).norm()
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let spread = em.spread_deg.to_radians().clamp(0.0, std::f32::consts::PI);
    let cos_min = spread.cos();
    let cap = if em.ribbon { (n as usize) * 5 } else { n as usize };
    let mut out = Vec::with_capacity(cap);

    for i in 0..n {
        let base_seed = em.seed.wrapping_mul(977).wrapping_add(i.wrapping_mul(131));
        let r0 = hash_u32(base_seed + 1);
        let r1 = hash_u32(base_seed + 2);
        let r2 = hash_u32(base_seed + 3);
        let r3 = hash_u32(base_seed + 4);
        let r4 = hash_u32(base_seed + 5);

        let (age, cycle_idx) = if em.oneshot {
            // Single synchronized burst at `start_time` (spread slightly over burst window, zero looping!)
            let burst_win = if let Some(er) = end_rel {
                er.clamp(0.0, em.lifetime * 0.8)
            } else {
                0.08 * em.lifetime
            };
            let spawn_off = r0 * burst_win;
            let a = rel_t - spawn_off;
            if a < 0.0 || a > em.lifetime {
                continue;
            }
            (a, 0u32)
        } else if em.interval > 0.001 {
            let cyc = (rel_t / em.interval).floor().max(0.0) as u32;
            let spawn_rel = cyc as f32 * em.interval;
            if let Some(er) = end_rel {
                if spawn_rel > er {
                    continue;
                }
            }
            let local_t = rel_t - spawn_rel;
            let jitter = r0 * 0.08 * em.lifetime;
            let a = local_t - jitter;
            if a < 0.0 || a > em.lifetime {
                continue;
            }
            (a, cyc)
        } else if em.start_time > 1e-4 || end_rel.is_some() || !em.prewarm {
            // Timed / non-prewarmed continuous stream: spawns organically inside [start_time, end_time] and finishes cleanly
            let phase = rel_t - r0 * em.lifetime;
            if phase < 0.0 {
                continue;
            }
            let cyc = (phase / em.lifetime).floor().max(0.0) as u32;
            let spawn_rel = r0 * em.lifetime + cyc as f32 * em.lifetime;
            if let Some(er) = end_rel {
                if spawn_rel > er {
                    continue;
                }
            }
            let a = rel_t - spawn_rel;
            if a < 0.0 || a > em.lifetime {
                continue;
            }
            (a, cyc)
        } else {
            let phase = t + r0 * em.lifetime;
            let cyc = (phase / em.lifetime).floor().max(0.0) as u32;
            (phase - cyc as f32 * em.lifetime, cyc)
        };

        let u = (age / em.lifetime).clamp(0.0, 1.0);
        let s2 = base_seed.wrapping_add(cycle_idx.wrapping_mul(1931));
        let ang = hash_u32(s2 + 11) * std::f32::consts::TAU;
        let elev_rand = hash_u32(s2 + 17);
        let spd = em.speed * (0.65 + 0.7 * r3);

        // Local spawn offset by shape (in emitter basis)
        let (sx, sy, sz) = match em.shape.as_str() {
            "ring" => (ang.cos() * em.radius, 0.0, ang.sin() * em.radius),
            "sphere" => {
                let rad = em.radius * r1.cbrt();
                let phi = (2.0 * r2 - 1.0).acos();
                (rad * phi.sin() * ang.cos(), rad * phi.cos(), rad * phi.sin() * ang.sin())
            }
            "cone" => {
                let rad = em.radius * r1.sqrt();
                (ang.cos() * rad, 0.0, ang.sin() * rad)
            }
            _ => (0.0, 0.0, 0.0),
        };

        // Local velocity direction by spread angle around local +Y (or full sphere if spread >= 170) + radial burst
        let cos_t = lerp_f32(1.0, cos_min, elev_rand);
        let sin_t = (1.0 - cos_t * cos_t).max(0.0).sqrt();
        let rad_len = (sx * sx + sz * sz).sqrt();
        let (rx_dir, rz_dir) = if rad_len > 1e-4 { (sx / rad_len, sz / rad_len) } else { (ang.cos(), ang.sin()) };
        let vx_l = sin_t * ang.cos() * spd + rx_dir * em.radial_speed;
        let vy_l = cos_t * spd;
        let vz_l = sin_t * ang.sin() * spd + rz_dir * em.radial_speed;

        let fin = (u / 0.10).clamp(0.0, 1.0);
        let fout = ((1.0 - u) / 0.30).clamp(0.0, 1.0);
        let alpha = (fin * fout * (0.75 + 0.25 * r4)).clamp(0.0, 1.0);
        let size = eval_parsed_size_curve(&parsed_curve, em.size_start, em.size_end, u);
        let rgb_lin = eval_color_ramp(c1, c2, c3, em.intensity, u);
        let rot = ang + age * (1.4 + r4 * 2.2);

        if is_stepped {
            let s_local = Vec3::new(sx, sy, sz);
            let v_local = Vec3::new(vx_l, vy_l, vz_l);
            let p0 = origin_v + if has_rot { quat_rotate_vec3(rot_quat, s_local) } else { s_local };
            let v0 = if has_rot { quat_rotate_vec3(rot_quat, v_local) } else { v_local };
            let (p_end, v_end, trail, bounce_hit) = simulate_particle_verlet(
                em,
                p0,
                v0,
                origin_v,
                up_axis_w,
                attract_v,
                drag_k,
                attract_k,
                t,
                age,
                s2,
                em.ribbon,
            );
            if em.ribbon && trail.len() >= 2 {
                push_ribbon_segments(&mut out, &trail, size, alpha, rgb_lin, additive, rot, u);
            } else {
                out.push(ParticleSample {
                    pos: p_end.to_arr(),
                    vel: v_end.to_arr(),
                    size,
                    rgb_lin,
                    alpha,
                    additive,
                    style,
                    rot,
                    age_u: u,
                    stretch,
                });
            }
            // Optional secondary bounce sparks on hard floor impacts (every 2nd particle to stay lean)
            if let Some((b_pos, impact_spd, b_age)) = bounce_hit {
                if (i & 1) == 0 && em.bounce > 0.15 && em.mesh_kind.is_none() {
                    let spark_age = age - b_age;
                    let spark_life = 0.24f32;
                    if spark_age > 0.002 && spark_age < spark_life {
                        let su = spark_age / spark_life;
                        let sa = ((1.0 - su) * 0.85).clamp(0.0, 1.0);
                        let spark_rgb = [c1[0] * em.intensity * 1.15, c1[1] * em.intensity * 1.15, c1[2] * em.intensity * 1.15];
                        for spk in 0..2u32 {
                            let s_ang = hash_u32(s2.wrapping_add(503 + spk * 37)) * std::f32::consts::TAU;
                            let h_spd = impact_spd * (0.25 + 0.35 * hash_u32(s2.wrapping_add(521 + spk * 19)));
                            let v_up = impact_spd * (0.30 + 0.25 * hash_u32(s2.wrapping_add(541 + spk * 23)));
                            let sp_x = b_pos.x + s_ang.cos() * h_spd * spark_age;
                            let sp_z = b_pos.z + s_ang.sin() * h_spd * spark_age;
                            let sp_y = (em.floor_y + v_up * spark_age + 0.5 * em.gravity * spark_age * spark_age).max(em.floor_y);
                            out.push(ParticleSample {
                                pos: [sp_x, sp_y, sp_z],
                                vel: [s_ang.cos() * h_spd, v_up + em.gravity * spark_age, s_ang.sin() * h_spd],
                                size: (size * 0.42 * (1.0 - su * 0.65)).max(0.005),
                                rgb_lin: spark_rgb,
                                alpha: sa,
                                additive: true,
                                style: 0,
                                rot: s_ang,
                                age_u: su,
                                stretch: 3.2,
                            });
                        }
                    }
                }
            }
            continue;
        }

        // Closed-form analytical evaluation helper (reused for ribbon trail history when `ribbon == true`)
        let eval_analytical = |eval_age: f32, eval_t: f32| -> (Vec3, Vec3) {
            let eu = (eval_age / em.lifetime).clamp(0.0, 1.0);
            let (drag_t, vel_decay) = if drag_k > 0.02 {
                let decay = (-drag_k * eval_age).exp();
                ((1.0 - decay) / drag_k, decay)
            } else {
                (eval_age, 1.0)
            };

            let mut rx = sx + vx_l * drag_t;
            let ry = sy + vy_l * drag_t;
            let mut rz = sz + vz_l * drag_t;
            let mut v_cur_l = Vec3::new(vx_l * vel_decay, vy_l * vel_decay, vz_l * vel_decay);

            if em.vortex.abs() > 1e-4 {
                let theta = em.vortex * eval_age;
                let (st, ct) = theta.sin_cos();
                let nx = rx * ct - rz * st;
                let nz = rx * st + rz * ct;
                rx = nx;
                rz = nz;
                let nvx = v_cur_l.x * ct - v_cur_l.z * st - em.vortex * rz;
                let nvz = v_cur_l.x * st + v_cur_l.z * ct + em.vortex * rx;
                v_cur_l.x = nvx;
                v_cur_l.z = nvz;
            }

            let (disp_w, vel_w, y0_world, vy0_world) = if has_rot {
                let d = quat_rotate_vec3(rot_quat, Vec3::new(rx, ry, rz));
                let v = quat_rotate_vec3(rot_quat, v_cur_l);
                let s_w = quat_rotate_vec3(rot_quat, Vec3::new(sx, sy, sz));
                let v0_w = quat_rotate_vec3(rot_quat, Vec3::new(vx_l, vy_l, vz_l));
                (d, v, origin[1] + s_w.y, v0_w.y)
            } else {
                (Vec3::new(rx, ry, rz), v_cur_l, origin[1] + sy, vy_l)
            };

            let mut px = origin[0] + disp_w.x;
            let mut py = origin[1] + disp_w.y + 0.5 * em.gravity * eval_age * eval_age;
            let mut pz = origin[2] + disp_w.z;
            let mut vx_cur = vel_w.x;
            let mut vy_cur = vel_w.y + em.gravity * eval_age;
            let mut vz_cur = vel_w.z;

            if attract_k > 0.01 {
                let pull_frac = 1.0 - (-attract_k * eu * eu * 1.4).exp();
                let dx = attract_target[0] - px;
                let dy = attract_target[1] - py;
                let dz = attract_target[2] - pz;
                px += dx * pull_frac;
                py += dy * pull_frac;
                pz += dz * pull_frac;
                vx_cur += dx * attract_k * 0.85;
                vy_cur += dy * attract_k * 0.85;
                vz_cur += dz * attract_k * 0.85;
            }

            let floor_y = em.floor_y;
            if py < floor_y {
                if em.bounce > 0.02 && em.gravity < -0.1 && attract_k <= 0.01 {
                    let damp = em.bounce.clamp(0.0, 0.92);
                    let (by, bvy) = solve_parabolic_floor_bounce(y0_world, vy0_world, drag_k, em.gravity, eval_age, floor_y, damp);
                    py = by;
                    vy_cur = bvy;
                } else if em.bounce > 0.02 && vy_cur < 0.0 {
                    let damp = em.bounce.clamp(0.0, 0.92);
                    py = floor_y;
                    vy_cur = -vy_cur * damp;
                } else {
                    py = floor_y;
                    vy_cur = vy_cur.max(0.0);
                }
            }

            if em.turbulence > 1e-4 {
                let c = curl_velocity_3d(px, py, pz, eval_t, s2);
                let k = em.turbulence * (0.25 + 0.75 * eu);
                vx_cur += c[0] * em.turbulence;
                vy_cur += c[1] * em.turbulence * 0.65;
                vz_cur += c[2] * em.turbulence;
                px += c[0] * k;
                py = (py + c[1] * k * 0.65).max(floor_y);
                pz += c[2] * k;
            }
            (Vec3::new(px, py, pz), Vec3::new(vx_cur, vy_cur, vz_cur))
        };

        if em.ribbon {
            let trail_dt = (em.lifetime * 0.055).clamp(0.015, 0.06);
            let mut trail = Vec::with_capacity(6);
            for k in (0..=5usize).rev() {
                let back = k as f32 * trail_dt;
                let ta = (age - back).max(0.0);
                let (tp, _) = eval_analytical(ta, (t - (age - ta)).max(0.0));
                trail.push(tp);
            }
            push_ribbon_segments(&mut out, &trail, size, alpha, rgb_lin, additive, rot, u);
        } else {
            let (p_cur, v_cur) = eval_analytical(age, t);
            out.push(ParticleSample {
                pos: p_cur.to_arr(),
                vel: v_cur.to_arr(),
                size,
                rgb_lin,
                alpha,
                additive,
                style,
                rot,
                age_u: u,
                stretch,
            });
        }
    }
    out
}
