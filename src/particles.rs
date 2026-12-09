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
}

impl EmitterDef {
    pub fn template(id: &str, tpl: &str, pos: [f32; 3]) -> Self {
        match tpl.to_lowercase().as_str() {
            "fire" | "flames" => Self {
                id: id.into(), pos, shape: "cone".into(), radius: 0.35, count: 48,
                interval: 0.0, lifetime: 1.2, speed: 1.6, spread_deg: 24.0, gravity: 1.4,
                size_start: 0.28, size_end: 0.04, c1: "#ffdd44".into(), c2: "#cc1800".into(),
                intensity: 2.6, blend: "add".into(), seed: 7, enabled: true,
            },
            "smoke" => Self {
                id: id.into(), pos, shape: "sphere".into(), radius: 0.3, count: 36,
                interval: 0.0, lifetime: 2.2, speed: 0.9, spread_deg: 35.0, gravity: 0.55,
                size_start: 0.22, size_end: 0.65, c1: "#68707c".into(), c2: "#22262e".into(),
                intensity: 0.85, blend: "alpha".into(), seed: 13, enabled: true,
            },
            "magic" | "aura" => Self {
                id: id.into(), pos, shape: "ring".into(), radius: 1.15, count: 56,
                interval: 0.0, lifetime: 1.8, speed: 0.85, spread_deg: 18.0, gravity: 0.4,
                size_start: 0.14, size_end: 0.02, c1: "#00f0ff".into(), c2: "#7722ff".into(),
                intensity: 3.0, blend: "add".into(), seed: 29, enabled: true,
            },
            "burst" | "explosion" => Self {
                id: id.into(), pos, shape: "sphere".into(), radius: 0.15, count: 64,
                interval: 1.4, lifetime: 1.1, speed: 3.2, spread_deg: 180.0, gravity: -4.2,
                size_start: 0.16, size_end: 0.02, c1: "#ffee88".into(), c2: "#ff3300".into(),
                intensity: 3.2, blend: "add".into(), seed: 41, enabled: true,
            },
            "snow" | "dust" => Self {
                id: id.into(), pos, shape: "ring".into(), radius: 2.2, count: 60,
                interval: 0.0, lifetime: 3.0, speed: 0.4, spread_deg: 25.0, gravity: -0.45,
                size_start: 0.09, size_end: 0.07, c1: "#e8f4ff".into(), c2: "#99ccff".into(),
                intensity: 1.2, blend: "alpha".into(), seed: 53, enabled: true,
            },
            _ => Self {
                // "sparks" (default AAA metallic/magic sparks)
                id: id.into(), pos, shape: "cone".into(), radius: 0.18, count: 52,
                interval: 1.2, lifetime: 1.0, speed: 2.6, spread_deg: 55.0, gravity: -4.8,
                size_start: 0.11, size_end: 0.015, c1: "#ffffff".into(), c2: "#ff6600".into(),
                intensity: 3.4, blend: "add".into(), seed: 1, enabled: true,
            },
        }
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

// Deterministic physics evaluation at time `t` (exact parity between CPU renderer and WebGL2!)
pub fn evaluate_emitter(em: &EmitterDef, t: f32) -> Vec<ParticleSample> {
    if !em.enabled || em.count == 0 || em.lifetime <= 0.01 {
        return Vec::new();
    }
    let n = em.count.min(256);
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
        let px = em.pos[0] + sx + vx * drag_t;
        let py = (em.pos[1] + sy + vy * drag_t + 0.5 * em.gravity * age * age).max(0.02);
        let pz = em.pos[2] + sz + vz * drag_t;

        let fin = (u / 0.12).clamp(0.0, 1.0);
        let fout = ((1.0 - u) / 0.35).clamp(0.0, 1.0);
        let alpha = (fin * fout * (0.75 + 0.25 * r4)).clamp(0.0, 1.0);
        let size = lerp_f32(em.size_start, em.size_end, u).max(0.005);
        let rgb_lin = [
            lerp_f32(c1[0], c2[0], u) * em.intensity,
            lerp_f32(c1[1], c2[1], u) * em.intensity,
            lerp_f32(c1[2], c2[2], u) * em.intensity,
        ];

        let v_cur = [vx * (1.0 - 0.28 * u), vy * (1.0 - 0.28 * u) + em.gravity * age, vz * (1.0 - 0.28 * u)];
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
