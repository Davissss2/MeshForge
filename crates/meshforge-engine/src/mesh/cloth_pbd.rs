//! Position-Based Dynamics (PBD) Cloth & Hair Simulator (`sim_cloth`).
//! Clean-room MIT solver with structural stretch constraints, across-edge bending constraints,
//! animated wind turbulence, floor contact, and capsule collision against animated rig skeletons.

use std::collections::{HashMap, HashSet};

use crate::math::{Mat4, Vec3};
use super::Mesh;

#[derive(Clone, Copy, Debug)]
pub struct CapsuleCollider {
    pub a: Vec3,
    pub b: Vec3,
    pub radius: f32,
}

#[derive(Clone, Debug)]
pub struct ClothSimConfig {
    pub dur: f32,
    pub frames: usize,
    pub substeps: usize,
    pub iters: usize,
    pub gravity: f32,
    pub wind: Vec3,
    pub stiff: f32,
    pub bend: f32,
    pub drag: f32,
    pub floor_y: f32,
    pub pin_mode: String, // "top" | "bottom" | "left" | "right" | "border" | "y>0.85"
}

impl Default for ClothSimConfig {
    fn default() -> Self {
        Self {
            dur: 1.5,
            frames: 12,
            substeps: 4,
            iters: 4,
            gravity: -9.81,
            wind: Vec3::ZERO,
            stiff: 0.85,
            bend: 0.35,
            drag: 0.04,
            floor_y: 0.0,
            pin_mode: "top".to_string(),
        }
    }
}

fn closest_point_on_seg(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let ab = b - a;
    let l2 = ab.len_sq();
    if l2 < 1e-8 {
        return a;
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    a + ab * t
}

fn determine_pins(wpos: &[Vec3], mode: &str) -> Vec<bool> {
    let n = wpos.len();
    let mut pinned = vec![false; n];
    if n == 0 {
        return pinned;
    }
    let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    for &p in wpos {
        mn = mn.min(p);
        mx = mx.max(p);
    }
    let ext = (mx - mn).max(Vec3::new(1e-4, 1e-4, 1e-4));
    let low = mode.trim().to_ascii_lowercase();

    if let Some(rest) = low.strip_prefix("y>") {
        let frac = rest.parse::<f32>().unwrap_or(0.85).clamp(0.0, 1.0);
        let y_cut = mn.y + ext.y * frac;
        for (i, &p) in wpos.iter().enumerate() {
            if p.y >= y_cut {
                pinned[i] = true;
            }
        }
    } else if let Some(rest) = low.strip_prefix("y<") {
        let frac = rest.parse::<f32>().unwrap_or(0.15).clamp(0.0, 1.0);
        let y_cut = mn.y + ext.y * frac;
        for (i, &p) in wpos.iter().enumerate() {
            if p.y <= y_cut {
                pinned[i] = true;
            }
        }
    } else {
        match low.as_str() {
            "bottom" | "bot" => {
                let cut = mn.y + ext.y * 0.08;
                for (i, &p) in wpos.iter().enumerate() {
                    if p.y <= cut { pinned[i] = true; }
                }
            }
            "left" => {
                let cut = mn.x + ext.x * 0.08;
                for (i, &p) in wpos.iter().enumerate() {
                    if p.x <= cut { pinned[i] = true; }
                }
            }
            "right" => {
                let cut = mx.x - ext.x * 0.08;
                for (i, &p) in wpos.iter().enumerate() {
                    if p.x >= cut { pinned[i] = true; }
                }
            }
            "border" => {
                let tol_x = ext.x * 0.05;
                let tol_y = ext.y * 0.05;
                for (i, &p) in wpos.iter().enumerate() {
                    if p.x <= mn.x + tol_x || p.x >= mx.x - tol_x || p.y <= mn.y + tol_y || p.y >= mx.y - tol_y {
                        pinned[i] = true;
                    }
                }
            }
            "none" => {}
            _ => {
                // Default: pin top 8% of vertices (capes, flags, curtains, hair roots)
                let cut = mx.y - ext.y * 0.08;
                for (i, &p) in wpos.iter().enumerate() {
                    if p.y >= cut { pinned[i] = true; }
                }
            }
        }
    }
    pinned
}

fn build_constraints(mesh: &Mesh, wpos: &[Vec3]) -> (Vec<(usize, usize, f32)>, Vec<(usize, usize, f32)>) {
    let mut stretch_set: HashSet<(usize, usize)> = HashSet::new();
    let mut edge_opp: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    let v_len = wpos.len();

    for t in mesh.indices.chunks_exact(3) {
        let tri = [t[0] as usize, t[1] as usize, t[2] as usize];
        if tri[0] >= v_len || tri[1] >= v_len || tri[2] >= v_len {
            continue;
        }
        for k in 0..3 {
            let a = tri[k];
            let b = tri[(k + 1) % 3];
            let opp = tri[(k + 2) % 3];
            let key = if a < b { (a, b) } else { (b, a) };
            stretch_set.insert(key);
            edge_opp.entry(key).or_default().push(opp);
        }
    }

    let mut stretch = Vec::with_capacity(stretch_set.len());
    for (a, b) in stretch_set {
        let d = (wpos[b] - wpos[a]).len();
        if d > 1e-6 {
            stretch.push((a, b, d));
        }
    }

    let mut bend = Vec::new();
    let mut bend_seen: HashSet<(usize, usize)> = HashSet::new();
    for opps in edge_opp.values() {
        if opps.len() == 2 && opps[0] != opps[1] {
            let k = if opps[0] < opps[1] { (opps[0], opps[1]) } else { (opps[1], opps[0]) };
            if bend_seen.insert(k) {
                let d = (wpos[k.1] - wpos[k.0]).len();
                if d > 1e-6 {
                    bend.push((k.0, k.1, d));
                }
            }
        }
    }
    (stretch, bend)
}

/// Simulate PBD cloth and return sampled `(time, local_vertex_deltas)` pairs ready to bake as `MorphDef` targets.
pub fn simulate_cloth_pbd<F>(
    mesh: &Mesh,
    wm: &Mat4,
    cfg: &ClothSimConfig,
    mut capsules_at_t: F,
) -> Vec<(f32, Vec<[f32; 3]>)>
where
    F: FnMut(f32) -> Vec<CapsuleCollider>,
{
    let n = mesh.positions.len();
    if n < 3 || mesh.indices.len() < 3 {
        return Vec::new();
    }

    let inv_wm = wm.inverse();
    let rest_world: Vec<Vec3> = mesh
        .positions
        .iter()
        .map(|&p| wm.transform_point(Vec3::from_arr(p)))
        .collect();
    let pinned = determine_pins(&rest_world, &cfg.pin_mode);
    let (stretch, bend) = build_constraints(mesh, &rest_world);

    let frames = cfg.frames.clamp(4, 32);
    let substeps = cfg.substeps.clamp(1, 8);
    let iters = cfg.iters.clamp(1, 12);
    let total_steps = (frames - 1) * substeps;
    let dt = (cfg.dur.max(0.1) / total_steps.max(1) as f32).min(0.033);
    let damp = (1.0 - cfg.drag.clamp(0.0, 0.5)).clamp(0.5, 1.0);
    let stiff = cfg.stiff.clamp(0.05, 1.0);
    let bend_k = cfg.bend.clamp(0.0, 1.0);

    let mut pos = rest_world.clone();
    let mut prev = rest_world.clone();
    let mut out: Vec<(f32, Vec<[f32; 3]>)> = Vec::with_capacity(frames);

    // Frame 0 = rest pose (zero deltas)
    out.push((0.0, vec![[0.0; 3]; n]));

    let mut sim_t = 0.0f32;
    for f in 1..frames {
        let caps = capsules_at_t(f as f32 / (frames - 1) as f32 * cfg.dur);
        for _ in 0..substeps {
            sim_t += dt;
            // 1. Predict positions via Verlet + gravity + subtle wind gust turbulence
            for i in 0..n {
                if pinned[i] {
                    pos[i] = rest_world[i];
                    prev[i] = rest_world[i];
                    continue;
                }
                let p = pos[i];
                let vel = (p - prev[i]) * damp;
                let gust = 1.0 + 0.35 * (sim_t * 3.7 + p.x * 2.1 + p.y * 1.7).sin()
                    + 0.2 * (sim_t * 6.3 - p.z * 2.9).cos();
                let acc = Vec3::new(
                    cfg.wind.x * gust,
                    cfg.gravity + cfg.wind.y * gust,
                    cfg.wind.z * gust,
                );
                prev[i] = p;
                pos[i] = p + vel + acc * (dt * dt);
            }

            // 2. Project distance & bending constraints + collisions
            for _ in 0..iters {
                for &(a, b, rest_len) in &stretch {
                    let pa = pos[a];
                    let pb = pos[b];
                    let d = pb - pa;
                    let len = d.len();
                    if len < 1e-6 {
                        continue;
                    }
                    let corr = d * ((len - rest_len) / len * stiff);
                    match (pinned[a], pinned[b]) {
                        (true, true) => {}
                        (true, false) => pos[b] = pb - corr,
                        (false, true) => pos[a] = pa + corr,
                        (false, false) => {
                            pos[a] = pa + corr * 0.5;
                            pos[b] = pb - corr * 0.5;
                        }
                    }
                }
                if bend_k > 1e-3 {
                    for &(a, b, rest_len) in &bend {
                        let pa = pos[a];
                        let pb = pos[b];
                        let d = pb - pa;
                        let len = d.len();
                        if len < 1e-6 {
                            continue;
                        }
                        let corr = d * ((len - rest_len) / len * bend_k * 0.45);
                        match (pinned[a], pinned[b]) {
                            (true, true) => {}
                            (true, false) => pos[b] = pb - corr,
                            (false, true) => pos[a] = pa + corr,
                            (false, false) => {
                                pos[a] = pa + corr * 0.5;
                                pos[b] = pb - corr * 0.5;
                            }
                        }
                    }
                }
                // Floor & rig capsule collisions
                for i in 0..n {
                    if pinned[i] {
                        continue;
                    }
                    if pos[i].y < cfg.floor_y + 0.004 {
                        pos[i].y = cfg.floor_y + 0.004;
                    }
                    for cap in &caps {
                        let c = closest_point_on_seg(pos[i], cap.a, cap.b);
                        let diff = pos[i] - c;
                        let dist = diff.len();
                        if dist < cap.radius {
                            let dir = if dist > 1e-5 { diff * (1.0 / dist) } else { Vec3::new(0.0, 0.0, 1.0) };
                            pos[i] = c + dir * cap.radius;
                        }
                    }
                }
            }
        }

        // Convert world positions back into object-local vertex deltas relative to rest positions
        let mut deltas = Vec::with_capacity(n);
        for i in 0..n {
            let local_p = inv_wm.transform_point(pos[i]);
            let rest_p = Vec3::from_arr(mesh.positions[i]);
            deltas.push((local_p - rest_p).to_arr());
        }
        let sample_t = (f as f32 / (frames - 1) as f32) * cfg.dur;
        out.push((sample_t, deltas));
    }
    out
}
