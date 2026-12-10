// MeshForge 3D Particle Emitter Engine (0 external deps)
// Deterministic physics simulation at any time `t` (gravity, velocity cone/sphere/ring,
// drag, interval bursts, size/color over lifetime) for WebGL2, CPU Bloom Render, Godot/UE5/Roblox!

use serde::{Deserialize, Serialize};

use crate::math::lerp_f32;
use crate::textures::hex_to_rgb_f32;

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
}

impl EmitterDef {
    pub fn template(id: &str, tpl: &str, pos: [f32; 3]) -> Self {
        let mut base = match tpl.to_lowercase().as_str() {
            "fire" | "flames" => Self {
                id: id.into(), pos, shape: "cone".into(), radius: 0.35, count: 56,
                interval: 0.0, lifetime: 1.2, speed: 1.6, spread_deg: 24.0, gravity: 1.4,
                size_start: 0.28, size_end: 0.04, c1: "#ffdd44".into(), c2: "#cc1800".into(),
                intensity: 2.6, blend: "add".into(), seed: 7, enabled: true,
                turbulence: 0.42, vortex: 0.5, bounce: 0.0, parent: None, vfx: None, mesh_kind: None, light_intensity: 1.4,
            },
            "smoke" => Self {
                id: id.into(), pos, shape: "sphere".into(), radius: 0.3, count: 40,
                interval: 0.0, lifetime: 2.2, speed: 0.9, spread_deg: 35.0, gravity: 0.55,
                size_start: 0.22, size_end: 0.72, c1: "#68707c".into(), c2: "#22262e".into(),
                intensity: 0.85, blend: "alpha".into(), seed: 13, enabled: true,
                turbulence: 0.55, vortex: 0.25, bounce: 0.0, parent: None, vfx: None, mesh_kind: None, light_intensity: 0.0,
            },
            "magic" | "aura" | "vortex" => Self {
                id: id.into(), pos, shape: "ring".into(), radius: 1.15, count: 64,
                interval: 0.0, lifetime: 1.8, speed: 0.85, spread_deg: 18.0, gravity: 0.4,
                size_start: 0.14, size_end: 0.02, c1: "#00f0ff".into(), c2: "#7722ff".into(),
                intensity: 3.0, blend: "add".into(), seed: 29, enabled: true,
                turbulence: 0.28, vortex: 2.4, bounce: 0.0, parent: None, vfx: None, mesh_kind: None, light_intensity: 1.2,
            },
            "burst" | "explosion" => Self {
                id: id.into(), pos, shape: "sphere".into(), radius: 0.15, count: 72,
                interval: 1.4, lifetime: 1.1, speed: 3.2, spread_deg: 180.0, gravity: -4.2,
                size_start: 0.16, size_end: 0.02, c1: "#ffee88".into(), c2: "#ff3300".into(),
                intensity: 3.2, blend: "add".into(), seed: 41, enabled: true,
                turbulence: 0.32, vortex: 0.0, bounce: 0.45, parent: None, vfx: None, mesh_kind: None, light_intensity: 2.2,
            },
            "debris" | "shards" | "rocks" => Self {
                id: id.into(), pos, shape: "sphere".into(), radius: 0.22, count: 28,
                interval: 1.6, lifetime: 1.35, speed: 3.1, spread_deg: 120.0, gravity: -6.8,
                size_start: 0.13, size_end: 0.06, c1: "#9ea8b8".into(), c2: "#484e58".into(),
                intensity: 1.0, blend: "alpha".into(), seed: 67, enabled: true,
                turbulence: 0.08, vortex: 0.35, bounce: 0.42, parent: None, vfx: None, mesh_kind: Some("shard".into()), light_intensity: 0.0,
            },
            "snow" | "dust" => Self {
                id: id.into(), pos, shape: "ring".into(), radius: 2.2, count: 64,
                interval: 0.0, lifetime: 3.0, speed: 0.4, spread_deg: 25.0, gravity: -0.45,
                size_start: 0.09, size_end: 0.07, c1: "#e8f4ff".into(), c2: "#99ccff".into(),
                intensity: 1.2, blend: "alpha".into(), seed: 53, enabled: true,
                turbulence: 0.65, vortex: 0.3, bounce: 0.0, parent: None, vfx: None, mesh_kind: None, light_intensity: 0.0,
            },
            _ => Self {
                // "sparks" (default AAA metallic/magic sparks with floor bounce)
                id: id.into(), pos, shape: "cone".into(), radius: 0.18, count: 56,
                interval: 1.2, lifetime: 1.0, speed: 2.6, spread_deg: 55.0, gravity: -4.8,
                size_start: 0.11, size_end: 0.015, c1: "#ffffff".into(), c2: "#ff6600".into(),
                intensity: 3.4, blend: "add".into(), seed: 1, enabled: true,
                turbulence: 0.25, vortex: 0.0, bounce: 0.52, parent: None, vfx: None, mesh_kind: None, light_intensity: 0.8,
            },
        };
        if tpl.eq_ignore_ascii_case("vortex") {
            base.vortex = 4.2;
            base.turbulence = 0.45;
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
    pub style: u8, // 0=velocity spark streak, 1=4-point magic star glint, 2=wispy smoke cloud, 3=crystal shard
    pub rot: f32,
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

fn curl_offset_3d(x: f32, y: f32, z: f32, t: f32, seed: u32) -> [f32; 3] {
    let s = (seed % 997) as f32 * 0.13;
    let px = x * 1.4 + s + t * 0.7;
    let py = y * 1.4 - s * 0.7 + t * 0.5;
    let pz = z * 1.4 + s * 1.1 - t * 0.6;
    // Analytic divergence-free curl of 3D trigonometric potential field
    let cx = (py * 1.3 + pz * 0.7).cos() - (pz * 1.5 - px * 0.6).sin();
    let cy = (pz * 1.3 + px * 0.7).cos() - (px * 1.5 - py * 0.6).sin();
    let cz = (px * 1.3 + py * 0.7).cos() - (py * 1.5 - pz * 0.6).sin();
    [cx * 0.5, cy * 0.5, cz * 0.5]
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
    let n = em.count.min(512);
    let c1 = srgb_lin(hex_to_rgb_f32(&em.c1));
    let c2 = srgb_lin(hex_to_rgb_f32(&em.c2));
    let additive = em.blend != "alpha";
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

        // Kinematic integration with mild air drag
        let drag_t = age * (1.0 - 0.14 * u);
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
        let mut vy_cur = vy * (1.0 - 0.28 * u) + em.gravity * age;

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

        let fin = (u / 0.12).clamp(0.0, 1.0);
        let fout = ((1.0 - u) / 0.35).clamp(0.0, 1.0);
        let alpha = (fin * fout * (0.75 + 0.25 * r4)).clamp(0.0, 1.0);
        let size = lerp_f32(em.size_start, em.size_end, u).max(0.005);
        let rgb_lin = [
            lerp_f32(c1[0], c2[0], u) * em.intensity,
            lerp_f32(c1[1], c2[1], u) * em.intensity,
            lerp_f32(c1[2], c2[2], u) * em.intensity,
        ];

        let v_cur = [vx * (1.0 - 0.28 * u), vy_cur, vz * (1.0 - 0.28 * u)];
        let style = if !additive {
            if em.gravity > 0.0 { 2 } else { 3 }
        } else if em.shape == "ring" {
            1
        } else {
            0
        };
        let rot = ang + age * (1.4 + r4 * 2.2);

        out.push(ParticleSample {
            pos: [px, py, pz],
            vel: v_cur,
            size,
            rgb_lin,
            alpha,
            additive,
            style,
            rot,
        });
    }
    out
}
