// MeshForge 3D Particle Emitter Engine 2.0 (0 external deps)
// Deterministic physics simulation at any time `t`: gravity, velocity cone/sphere/ring,
// exponential drag, point attractors (charge suction), multi-octave 3D curl turbulence,
// vortex spin, floor bounce, 3-stop color ramp, size curves, velocity stretch & per-particle flipbook age!

use serde::{Deserialize, Serialize};

use crate::math::lerp_f32;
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmitterDef {
    pub id: String,
    pub pos: [f32; 3],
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
}

impl EmitterDef {
    pub fn template(id: &str, tpl: &str, pos: [f32; 3]) -> Self {
        let mut base = match tpl.to_lowercase().as_str() {
            "fire" | "flames" => Self {
                id: id.into(), pos, shape: "cone".into(), radius: 0.35, count: 56,
                interval: 0.0, lifetime: 1.2, speed: 1.6, spread_deg: 24.0, gravity: 1.4,
                size_start: 0.28, size_end: 0.04, c1: "#ffffcc".into(), c2: "#ff7711".into(),
                c3: Some("#991100".into()),
                intensity: 2.6, blend: "add".into(), seed: 7, enabled: true,
                turbulence: 0.45, vortex: 0.5, bounce: 0.0, parent: None, vfx: None, mesh_kind: None, light_intensity: 1.4,
                attractor: None, attract_strength: 0.0, drag: 0.4, stretch: 0.0, orient: "auto".into(), size_curve: "pop".into(),
            },
            "smoke" => Self {
                id: id.into(), pos, shape: "sphere".into(), radius: 0.3, count: 40,
                interval: 0.0, lifetime: 2.2, speed: 0.9, spread_deg: 35.0, gravity: 0.55,
                size_start: 0.22, size_end: 0.72, c1: "#68707c".into(), c2: "#22262e".into(),
                c3: None,
                intensity: 0.85, blend: "alpha".into(), seed: 13, enabled: true,
                turbulence: 0.55, vortex: 0.25, bounce: 0.0, parent: None, vfx: None, mesh_kind: None, light_intensity: 0.0,
                attractor: None, attract_strength: 0.0, drag: 0.8, stretch: 0.0, orient: "smoke".into(), size_curve: "bell".into(),
            },
            "charge" | "suction" | "gather" => Self {
                id: id.into(), pos, shape: "sphere".into(), radius: 1.65, count: 72,
                interval: 0.0, lifetime: 0.95, speed: 0.35, spread_deg: 180.0, gravity: 0.0,
                size_start: 0.14, size_end: 0.02, c1: "#ffffff".into(), c2: "#ff2255".into(),
                c3: Some("#6600cc".into()),
                intensity: 3.4, blend: "add".into(), seed: 73, enabled: true,
                turbulence: 0.22, vortex: 3.6, bounce: 0.0, parent: None, vfx: None, mesh_kind: None, light_intensity: 2.0,
                attractor: None, attract_strength: 4.5, drag: 0.2, stretch: 2.6, orient: "vel".into(), size_curve: "pop".into(),
            },
            "magic" | "aura" | "vortex" => Self {
                id: id.into(), pos, shape: "ring".into(), radius: 1.15, count: 64,
                interval: 0.0, lifetime: 1.8, speed: 0.85, spread_deg: 18.0, gravity: 0.4,
                size_start: 0.14, size_end: 0.02, c1: "#ffffff".into(), c2: "#00f0ff".into(),
                c3: Some("#7722ff".into()),
                intensity: 3.0, blend: "add".into(), seed: 29, enabled: true,
                turbulence: 0.28, vortex: 2.4, bounce: 0.0, parent: None, vfx: None, mesh_kind: None, light_intensity: 1.2,
                attractor: None, attract_strength: 0.0, drag: 0.4, stretch: 0.0, orient: "star".into(), size_curve: "bell".into(),
            },
            "burst" | "explosion" => Self {
                id: id.into(), pos, shape: "sphere".into(), radius: 0.15, count: 72,
                interval: 1.4, lifetime: 1.1, speed: 3.8, spread_deg: 180.0, gravity: -4.2,
                size_start: 0.16, size_end: 0.02, c1: "#ffffff".into(), c2: "#ffbb33".into(),
                c3: Some("#ff2200".into()),
                intensity: 3.2, blend: "add".into(), seed: 41, enabled: true,
                turbulence: 0.32, vortex: 0.0, bounce: 0.45, parent: None, vfx: None, mesh_kind: None, light_intensity: 2.2,
                attractor: None, attract_strength: 0.0, drag: 2.2, stretch: 2.4, orient: "vel".into(), size_curve: "pop".into(),
            },
            "debris" | "shards" | "rocks" => Self {
                id: id.into(), pos, shape: "sphere".into(), radius: 0.22, count: 28,
                interval: 1.6, lifetime: 1.35, speed: 3.1, spread_deg: 120.0, gravity: -6.8,
                size_start: 0.13, size_end: 0.06, c1: "#9ea8b8".into(), c2: "#484e58".into(),
                c3: None,
                intensity: 1.0, blend: "alpha".into(), seed: 67, enabled: true,
                turbulence: 0.08, vortex: 0.35, bounce: 0.42, parent: None, vfx: None, mesh_kind: Some("shard".into()), light_intensity: 0.0,
                attractor: None, attract_strength: 0.0, drag: 0.3, stretch: 0.0, orient: "shard".into(), size_curve: "linear".into(),
            },
            "snow" | "dust" => Self {
                id: id.into(), pos, shape: "ring".into(), radius: 2.2, count: 64,
                interval: 0.0, lifetime: 3.0, speed: 0.4, spread_deg: 25.0, gravity: -0.45,
                size_start: 0.09, size_end: 0.07, c1: "#e8f4ff".into(), c2: "#99ccff".into(),
                c3: None,
                intensity: 1.2, blend: "alpha".into(), seed: 53, enabled: true,
                turbulence: 0.65, vortex: 0.3, bounce: 0.0, parent: None, vfx: None, mesh_kind: None, light_intensity: 0.0,
                attractor: None, attract_strength: 0.0, drag: 0.4, stretch: 0.0, orient: "auto".into(), size_curve: "bell".into(),
            },
            _ => Self {
                id: id.into(), pos, shape: "cone".into(), radius: 0.18, count: 56,
                interval: 1.2, lifetime: 1.0, speed: 2.6, spread_deg: 55.0, gravity: -4.8,
                size_start: 0.11, size_end: 0.015, c1: "#ffffff".into(), c2: "#ff6600".into(),
                c3: Some("#aa1100".into()),
                intensity: 3.4, blend: "add".into(), seed: 1, enabled: true,
                turbulence: 0.25, vortex: 0.0, bounce: 0.52, parent: None, vfx: None, mesh_kind: None, light_intensity: 0.8,
                attractor: None, attract_strength: 0.0, drag: 1.2, stretch: 2.2, orient: "vel".into(), size_curve: "pop".into(),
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

/// Multi-octave divergence-free 3D curl turbulence (organic swirling eddies for smoke/fire/magic)
fn curl_offset_3d(x: f32, y: f32, z: f32, t: f32, seed: u32) -> [f32; 3] {
    let s = (seed % 997) as f32 * 0.13;
    let px = x * 1.35 + s + t * 0.72;
    let py = y * 1.35 - s * 0.7 + t * 0.54;
    let pz = z * 1.35 + s * 1.1 - t * 0.62;
    let cx1 = (py * 1.3 + pz * 0.7).cos() - (pz * 1.5 - px * 0.6).sin();
    let cy1 = (pz * 1.3 + px * 0.7).cos() - (px * 1.5 - py * 0.6).sin();
    let cz1 = (px * 1.3 + py * 0.7).cos() - (py * 1.5 - pz * 0.6).sin();
    // Octave 2 (2.1x frequency, rotated phase) for fine turbulent wisps
    let qx = px * 2.1 + 3.7;
    let qy = py * 2.1 - 5.1;
    let qz = pz * 2.1 + 2.3;
    let cx2 = (qy * 1.4 - qz * 0.9).sin() + (qz * 1.2 + qx * 0.8).cos();
    let cy2 = (qz * 1.4 - qx * 0.9).sin() + (qx * 1.2 + qy * 0.8).cos();
    let cz2 = (qx * 1.4 - qy * 0.9).sin() + (qy * 1.2 + qz * 0.8).cos();
    [cx1 * 0.42 + cx2 * 0.18, cy1 * 0.42 + cy2 * 0.18, cz1 * 0.42 + cz2 * 0.18]
}

fn eval_size_curve(curve: &str, s0: f32, s1: f32, u: f32) -> f32 {
    // Support Niagara-style multi-keyframe curves: `0:0.1,0.2:1.2,0.8:0.7,1:0`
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
            let base = s0.max(s1).max(0.01);
            if u <= pts[0].0 { return (base * pts[0].1).max(0.004); }
            for w in pts.windows(2) {
                if u <= w[1].0 {
                    let frac = ((u - w[0].0) / (w[1].0 - w[0].0).max(1e-4)).clamp(0.0, 1.0);
                    return (base * lerp_f32(w[0].1, w[1].1, frac)).max(0.004);
                }
            }
            return (base * pts.last().unwrap().1).max(0.004);
        }
    }
    let base = lerp_f32(s0, s1, u);
    match curve {
        "pop" => {
            // Crisp anime pop-in (0->1.15 in first 12% of life) then taper
            let env = if u < 0.12 { (u / 0.12).sqrt() * 1.15 } else { 1.15 - (u - 0.12) * 0.17 };
            (base * env).max(0.005)
        }
        "bell" => {
            let env = (u * std::f32::consts::PI).sin().powf(0.55);
            (s0.max(s1) * env).max(0.005)
        }
        "pulse" => {
            let env = 0.78 + 0.28 * (u * std::f32::consts::TAU * 2.0).sin();
            (base * env).max(0.005)
        }
        _ => base.max(0.005),
    }
}

// Deterministic physics evaluation at time `t` (exact parity between CPU renderer and WebGL2!)
#[allow(dead_code)]
pub fn evaluate_emitter(em: &EmitterDef, t: f32) -> Vec<ParticleSample> {
    evaluate_emitter_at(em, t, em.pos)
}

pub fn evaluate_emitter_at(em: &EmitterDef, t: f32, origin: [f32; 3]) -> Vec<ParticleSample> {
    if !em.enabled || em.count == 0 || em.lifetime <= 0.01 {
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
    let curve_l = em.size_curve.to_lowercase();
    let orient_l = em.orient.to_lowercase();
    let mut out = Vec::with_capacity(n as usize);

    for i in 0..n {
        let base_seed = em.seed.wrapping_mul(977).wrapping_add(i.wrapping_mul(131));
        let r0 = hash_u32(base_seed + 1);
        let r1 = hash_u32(base_seed + 2);
        let r2 = hash_u32(base_seed + 3);
        let r3 = hash_u32(base_seed + 4);
        let r4 = hash_u32(base_seed + 5);

        let (age, cycle_idx) = if em.interval > 0.001 {
            let cyc = (t / em.interval).floor().max(0.0) as u32;
            let local_t = t - cyc as f32 * em.interval;
            let jitter = r0 * 0.08 * em.lifetime;
            let a = local_t - jitter;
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

        // Spawn offset by shape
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

        // Velocity direction by spread angle around +Y (or full sphere if spread >= 170)
        let spread = em.spread_deg.to_radians().clamp(0.0, std::f32::consts::PI);
        let cos_min = spread.cos();
        let cos_t = lerp_f32(1.0, cos_min, elev_rand);
        let sin_t = (1.0 - cos_t * cos_t).max(0.0).sqrt();
        let vx = sin_t * ang.cos() * spd;
        let vy = cos_t * spd;
        let vz = sin_t * ang.sin() * spd;

        // Exponential air drag integration: integral of e^(-k*t) = (1 - e^(-k*t)) / k
        let (drag_t, vel_decay) = if drag_k > 0.02 {
            let decay = (-drag_k * age).exp();
            ((1.0 - decay) / drag_k, decay)
        } else {
            (age, 1.0)
        };

        let mut rx = sx + vx * drag_t;
        let mut rz = sz + vz * drag_t;

        // Vortex orbital spin around emitter Y axis
        if em.vortex.abs() > 1e-4 {
            let theta = em.vortex * age;
            let (st, ct) = theta.sin_cos();
            let nx = rx * ct - rz * st;
            let nz = rx * st + rz * ct;
            rx = nx;
            rz = nz;
        }

        let mut px = origin[0] + rx;
        let mut py = origin[1] + sy + vy * drag_t + 0.5 * em.gravity * age * age;
        let mut pz = origin[2] + rz;
        let mut vx_cur = vx * vel_decay;
        let mut vy_cur = vy * vel_decay + em.gravity * age;
        let mut vz_cur = vz * vel_decay;

        // Point attractor / inward suction pull (Gojo charge orbs, blackholes, spirit gathers!)
        if attract_k > 0.01 {
            let pull_frac = 1.0 - (-attract_k * u * u * 1.4).exp();
            let dx = attract_target[0] - px;
            let dy = attract_target[1] - py;
            let dz = attract_target[2] - pz;
            px += dx * pull_frac;
            py += dy * pull_frac;
            pz += dz * pull_frac;
            // Align velocity streak toward attractor so suction lines shoot into the core!
            vx_cur += dx * attract_k * 0.85;
            vy_cur += dy * attract_k * 0.85;
            vz_cur += dz * attract_k * 0.85;
        }

        // Analytical floor bounce at y = 0.02
        if py < 0.02 {
            if em.bounce > 0.02 && em.gravity < -0.1 {
                let pen = 0.02 - py;
                let damp = em.bounce.clamp(0.0, 0.92);
                py = 0.02 + (pen * damp).min(1.8);
                vy_cur = vy_cur.abs() * damp;
            } else {
                py = 0.02;
                vy_cur = vy_cur.max(0.0);
            }
        }

        // Divergence-free 3D curl-noise turbulence
        if em.turbulence > 1e-4 {
            let c = curl_offset_3d(px, py, pz, t, s2);
            let k = em.turbulence * (0.25 + 0.75 * u);
            px += c[0] * k;
            py = (py + c[1] * k * 0.65).max(0.02);
            pz += c[2] * k;
        }

        let fin = (u / 0.10).clamp(0.0, 1.0);
        let fout = ((1.0 - u) / 0.30).clamp(0.0, 1.0);
        let alpha = (fin * fout * (0.75 + 0.25 * r4)).clamp(0.0, 1.0);
        let size = eval_size_curve(&curve_l, em.size_start, em.size_end, u);
        let rgb_lin = if let Some(c3v) = c3 {
            if u < 0.45 {
                let k = u / 0.45;
                [lerp_f32(c1[0], c2[0], k) * em.intensity, lerp_f32(c1[1], c2[1], k) * em.intensity, lerp_f32(c1[2], c2[2], k) * em.intensity]
            } else {
                let k = (u - 0.45) / 0.55;
                [lerp_f32(c2[0], c3v[0], k) * em.intensity, lerp_f32(c2[1], c3v[1], k) * em.intensity, lerp_f32(c2[2], c3v[2], k) * em.intensity]
            }
        } else {
            [
                lerp_f32(c1[0], c2[0], u) * em.intensity,
                lerp_f32(c1[1], c2[1], u) * em.intensity,
                lerp_f32(c1[2], c2[2], u) * em.intensity,
            ]
        };

        let style = match orient_l.as_str() {
            "vel" | "streak" | "spark" => 0,
            "star" | "glint" => 1,
            "smoke" | "cloud" => 2,
            "shard" | "diamond" => 3,
            "ground" | "ring" | "flat" => 4,
            "cube" | "vox" | "voxel" | "square" => 5,
            "frame" | "vox_frame" | "hollow" => 6,
            _ => {
                if !additive {
                    if em.gravity > 0.0 { 2 } else { 3 }
                } else if em.shape == "ring" {
                    1
                } else {
                    0
                }
            }
        };
        let stretch = if em.stretch > 0.05 { em.stretch.clamp(0.4, 6.0) } else { 2.4 };
        let rot = ang + age * (1.4 + r4 * 2.2);

        out.push(ParticleSample {
            pos: [px, py, pz],
            vel: [vx_cur, vy_cur, vz_cur],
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
    out
}
