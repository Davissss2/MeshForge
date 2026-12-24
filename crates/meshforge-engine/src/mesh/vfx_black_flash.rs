// AAA Black Flash (Kokusen) Organic Sakuga Ink Lightning + Blazing Crimson Energy Primitives (Clean-Room MIT)
//   - `vfx_black_flash`: Ultra-sharp multi-level branching jet-black ink lightning + glowing fiery crimson
//                        plasma wisps & splatter droplets (ZERO blocky cubes, ZERO thick wireframe pipes!)
//   - `vfx_crimson_pools`: Organic molten crimson-black ground energy veins & fiery puddles

use std::f32::consts::{PI, TAU};

use crate::math::{lerp_f32, Vec3};
use crate::textures::hex_to_rgb_f32;
use super::Mesh;

fn param_f(params: &[String], keys: &[&str], def: f32) -> f32 {
    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            let kl = k.to_lowercase();
            if keys.iter().any(|&want| kl == want) {
                if let Ok(x) = v.parse::<f32>() {
                    return x;
                }
            }
        }
    }
    def
}

fn param_s<'a>(params: &'a [String], keys: &[&str]) -> Option<&'a str> {
    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            let kl = k.to_lowercase();
            if keys.iter().any(|&want| kl == want) {
                return Some(v);
            }
        }
    }
    None
}

#[inline]
fn hash_u32(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x & 0x00ff_ffff) as f32 / 16_777_215.0
}

#[inline]
fn srgb_lin(c: [f32; 3]) -> [f32; 3] {
    [c[0].powf(2.2), c[1].powf(2.2), c[2].powf(2.2)]
}

#[inline]
fn hex_lin(hex: &str) -> [f32; 3] {
    srgb_lin(hex_to_rgb_f32(hex))
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp_f32(a[0], b[0], t), lerp_f32(a[1], b[1], t), lerp_f32(a[2], b[2], t)]
}

fn parse_pts_3d(spec: &str) -> Vec<Vec3> {
    spec.split('|')
        .filter_map(|seg| {
            let nums: Vec<f32> = seg.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect();
            if nums.len() >= 3 { Some(Vec3::new(nums[0], nums[1], nums[2])) } else { None }
        })
        .collect()
}

fn eval_catmull(pts: &[Vec3], u: f32) -> Vec3 {
    let n = pts.len();
    if n == 0 { return Vec3::ZERO; }
    if n == 1 { return pts[0]; }
    let segs = (n - 1) as f32;
    let sc = (u.clamp(0.0, 1.0) * segs).min(segs - 1e-5);
    let i1 = sc.floor() as usize;
    let t = sc - i1 as f32;
    let p0 = pts[i1.saturating_sub(1)];
    let p1 = pts[i1];
    let p2 = pts[(i1 + 1).min(n - 1)];
    let p3 = pts[(i1 + 2).min(n - 1)];
    let t2 = t * t;
    let t3 = t2 * t;
    (p1 * 2.0
        + (p2 - p0) * t
        + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2
        + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * t3)
        * 0.5
}

/// Push a pure uniform-color organic Sakuga calligraphic ribbon (ZERO color bleed from edges!)
fn push_solid_ribbon(
    m: &mut Mesh,
    pts: &[Vec3],
    half_w: f32,
    col: [f32; 3],
    taper_ends: bool,
    seed: u32,
) {
    let n = pts.len();
    if n < 2 { return; }
    for plane in 0..2 {
        let mut rings: Vec<[u32; 2]> = Vec::with_capacity(n);
        for i in 0..n {
            let u = i as f32 / (n - 1) as f32;
            let tg = if i == 0 {
                (pts[1] - pts[0]).norm()
            } else if i + 1 == n {
                (pts[n - 1] - pts[n - 2]).norm()
            } else {
                (pts[i + 1] - pts[i - 1]).norm()
            };
            let up_r = if tg.y.abs() < 0.88 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
            let s1 = tg.cross(up_r).norm();
            let s2 = tg.cross(s1).norm();
            let side = if plane == 0 { s1 } else { s2 };
            let nrm = if plane == 0 { s2 } else { s1 };
            let base_tp = if taper_ends {
                (u * PI).sin().powf(0.55).max(0.05)
            } else {
                (1.0 - u * 0.94).powf(0.80).max(0.04)
            };
            // Smooth calligraphic Sakuga brushstroke thick-thin modulation
            let wave = 0.60 + 0.55 * (u * 14.0 + hash_u32(seed) * TAU).sin().abs();
            let w = half_w * base_tp * wave;
            let c4 = [col[0], col[1], col[2], 1.0];
            let v0 = m.positions.len() as u32;
            m.positions.push((pts[i] - side * w).to_arr());
            m.normals.push(nrm.to_arr());
            m.uvs.push([u, 0.0]);
            m.colors.push(c4);
            let v1 = m.positions.len() as u32;
            m.positions.push((pts[i] + side * w).to_arr());
            m.normals.push(nrm.to_arr());
            m.uvs.push([u, 1.0]);
            m.colors.push(c4);
            rings.push([v0, v1]);
        }
        for i in 0..(n - 1) {
            let r0 = rings[i];
            let r1 = rings[i + 1];
            m.indices.extend_from_slice(&[r0[0], r0[1], r1[1], r0[0], r1[1], r1[0]]);
        }
    }
}

/// Push a razor-sharp TWO-LAYER Sakuga ink ribbon:
/// Front layer = 100% PURE JET-BLACK `(0,0,0)` (ZERO red vertex bleed!)
/// Back layer = Slightly wider glowing pure-crimson rim offset behind along -Z!
fn push_ink_rimmed_ribbon(
    m: &mut Mesh,
    pts: &[Vec3],
    half_w: f32,
    core_col: [f32; 3],
    rim_col: [f32; 3],
    _core_frac: f32,
    taper_ends: bool,
    seed: u32,
) {
    let is_ink_core = (core_col[0] + core_col[1] + core_col[2]) < 0.05;
    if is_ink_core {
        // Bold pure pitch-black front calligraphic ribbon (never washed out by bloom!)
        push_solid_ribbon(m, pts, half_w, [0.0, 0.0, 0.0], taper_ends, seed);
        // Razor-tight dark-crimson rim tucked behind (-Z) so jet-black core dominates silhouette!
        let back_pts: Vec<Vec3> = pts.iter().map(|&p| p + Vec3::new(0.0, 0.0, -half_w * 0.85)).collect();
        push_solid_ribbon(m, &back_pts, half_w * 1.26, rim_col, taper_ends, seed);
    } else {
        push_solid_ribbon(m, pts, half_w, core_col, taper_ends, seed);
    }
}

fn push_shard(m: &mut Mesh, center: Vec3, dir: Vec3, len: f32, rad: f32, col: [f32; 3]) {
    let fwd = if dir.len_sq() > 1e-6 { dir.norm() } else { Vec3::new(0.0, 1.0, 0.0) };
    let up_r = if fwd.y.abs() < 0.88 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let s1 = fwd.cross(up_r).norm() * rad;
    let s2 = fwd.cross(s1).norm() * rad;
    let tip = center + fwd * (len * 0.65);
    let tail = center - fwd * (len * 0.35);
    let ring = [center + s1, center + s2, center - s1, center - s2];
    let c4 = [col[0], col[1], col[2], 1.0];

    let b = m.positions.len() as u32;
    for &p in &[tip, tail, ring[0], ring[1], ring[2], ring[3]] {
        m.positions.push(p.to_arr());
        m.normals.push((p - center).norm().to_arr());
        m.uvs.push([0.5, 0.5]);
        m.colors.push(c4);
    }
    for k in 0..4u32 {
        let kn = (k + 1) % 4;
        m.indices.extend_from_slice(&[b, b + 2 + k, b + 2 + kn]);
        m.indices.extend_from_slice(&[b + 1, b + 2 + kn, b + 2 + k]);
    }
}

fn fractal_bolt_pts(a: Vec3, b: Vec3, segs: usize, jag: f32, seed: u32) -> Vec<Vec3> {
    let mut pts = Vec::with_capacity(segs + 1);
    let dir = (b - a).norm();
    let up_r = if dir.y.abs() < 0.88 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let s1 = dir.cross(up_r).norm();
    let s2 = dir.cross(s1).norm();
    for i in 0..=segs {
        let u = i as f32 / segs.max(1) as f32;
        let env = (u * PI).sin();
        let base = a.lerp(b, u);
        let h1 = hash_u32(seed.wrapping_mul(374761393).wrapping_add(i as u32 * 668265263)) * 2.0 - 1.0;
        let h2 = hash_u32(seed.wrapping_mul(2147483647).wrapping_add(i as u32 * 1442695041)) * 2.0 - 1.0;
        let k1 = h1.signum() * h1.abs().powf(0.55);
        let k2 = h2.signum() * h2.abs().powf(0.55);
        pts.push(base + s1 * (k1 * jag * env) + s2 * (k2 * jag * env));
    }
    pts
}

/// Universal Sakuga Energy Tendril / Multi-Branching Arc Primitive (`vfx_tendril` / alias `vfx_black_flash`):
/// Full-RGB chroma-preserving calligraphic ribbons, branching arcs & shards!
/// Supports `core=ink|bright|solid`, `c1=#.. c2=#.. c3=#..`, `pts="x,y,z|..."`, `bolts=N`, `w=..`, `jag=..`, `ink=0..1`, `sparks=N`.
pub fn make_vfx_black_flash(params: &[String]) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 1.4).clamp(0.15, 20.0);
    let bolts = param_f(params, &["bolts", "count", "n"], 18.0).round().clamp(3.0, 64.0) as u32;
    let width = param_f(params, &["w", "width"], 0.022).clamp(0.004, 0.45);
    let jag = param_f(params, &["jag", "jitter"], r * 0.13).clamp(0.015, 3.0);
    let core_mode = param_s(params, &["core", "core_mode", "mode"]).unwrap_or("ink").to_lowercase();
    let default_ink = if core_mode == "bright" || core_mode == "solid" { 0.0 } else { 0.68 };
    let ink_ratio = param_f(params, &["ink", "black"], default_ink).clamp(0.0, 0.98);
    let sparks = param_f(params, &["sparks", "motes", "drops"], 96.0).round().clamp(0.0, 260.0) as u32;
    let seed = param_f(params, &["seed"], 7.0).round() as u32;
    let c_hot = hex_lin(param_s(params, &["c1", "core"]).unwrap_or("#ffe4dc"));
    let c_mid = hex_lin(param_s(params, &["c2", "mid", "color"]).unwrap_or("#ff0e28"));
    let c_dark = hex_lin(param_s(params, &["c3", "edge"]).unwrap_or("#620210"));
    let custom_pts = param_s(params, &["pts", "path"]).map(parse_pts_3d).filter(|v| v.len() >= 2);

    let ink_black = [0.0f32, 0.0, 0.0];
    // Full-RGB chroma-preserving multipliers (works for emerald wind, cyan lightning, gold holy, crimson anti-magic!)
    let ink_rim = [c_mid[0] * 1.45, c_mid[1] * 1.45, c_mid[2] * 1.45];
    let crimson_mid = [c_mid[0] * 2.15, c_mid[1] * 2.15, c_mid[2] * 2.15];
    let crimson_hot = [c_hot[0] * 2.45, c_hot[1] * 2.45, c_hot[2] * 2.45];
    let crimson_edge = [c_dark[0] * 1.25, c_dark[1] * 1.25, c_dark[2] * 1.25];

    let mut m = Mesh::new();

    if let Some(cp) = custom_pts {
        let segs = 40usize;
        let mut spine = Vec::with_capacity(segs + 1);
        for i in 0..=segs {
            spine.push(eval_catmull(&cp, i as f32 / segs as f32));
        }

        for bi in 0..bolts {
            let s = seed.wrapping_mul(1664525).wrapping_add(bi.wrapping_mul(1013904223) + 13);
            let is_black = (bi as f32 / bolts as f32) < ink_ratio;
            let mut bpts = Vec::with_capacity(segs + 1);
            let phase = hash_u32(s + 1) * TAU;
            let freq = 2.4 + hash_u32(s + 4) * 3.2;
            let twist_rad = (0.45 + hash_u32(s + 2) * 1.35) * width * 4.5;
            let local_jag = jag * (0.28 + hash_u32(s + 3) * 0.55);

            for (i, &p) in spine.iter().enumerate() {
                let u = i as f32 / segs as f32;
                let tg = if i == 0 {
                    (spine[1] - spine[0]).norm()
                } else if i == segs {
                    (spine[segs] - spine[segs - 1]).norm()
                } else {
                    (spine[i + 1] - spine[i - 1]).norm()
                };
                let up_r = if tg.y.abs() < 0.88 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
                let s1 = tg.cross(up_r).norm();
                let s2 = tg.cross(s1).norm();
                let ang = phase + u * freq;
                let env = (u * PI).sin().powf(0.45);
                // Smooth sinuous Sakuga whip wave + light jagged crackle (NO stiff zig-zag sticks!)
                let wave1 = (u * 9.0 + phase).sin() * local_jag * 0.65;
                let wave2 = (u * 13.0 - phase * 1.3).cos() * local_jag * 0.45;
                let j1 = (hash_u32(s + i as u32 * 17 + 7) * 2.0 - 1.0) * local_jag * 0.35;
                let j2 = (hash_u32(s + i as u32 * 31 + 11) * 2.0 - 1.0) * local_jag * 0.35;
                let z_bias = if is_black { width * 2.2 } else { -width * 1.8 };
                let off = s1 * (ang.cos() * twist_rad * env + (wave1 + j1) * env)
                    + s2 * (ang.sin() * twist_rad * env + (wave2 + j2) * env)
                    + Vec3::new(0.0, 0.0, z_bias);
                bpts.push(p + off);
            }

            if is_black {
                let bw = width * (0.65 + hash_u32(s + 5) * 1.25);
                push_ink_rimmed_ribbon(&mut m, &bpts, bw, ink_black, ink_rim, 0.86, true, s);
                // Sharp curving black ink whips & splatter offshoots tearing outward!
                for fk in 0..2u32 {
                    let fi = (5 + (bi as usize * 7 + fk as usize * 11) % (bpts.len() - 8)).min(bpts.len() - 2);
                    let start = bpts[fi];
                    let out_dir = Vec3::new(
                        (hash_u32(s + 9 + fk * 7) - 0.58) * 2.2,
                        (hash_u32(s + 10 + fk * 7) - 0.35) * 2.0,
                        (hash_u32(s + 11 + fk * 7) - 0.30) * 0.45,
                    ).norm();
                    let fork = fractal_bolt_pts(
                        start,
                        start + out_dir * (r * (0.22 + hash_u32(s + 12 + fk * 7) * 0.38)),
                        10,
                        jag * 0.55,
                        s + 99 + fk * 37,
                    );
                    push_ink_rimmed_ribbon(&mut m, &fork, width * 0.52, ink_black, ink_rim, 0.84, false, s + fk * 19);
                }
            } else {
                let c_ctr = if bi % 2 == 0 { crimson_hot } else { crimson_mid };
                push_ink_rimmed_ribbon(&mut m, &bpts, width * (0.70 + hash_u32(s + 6) * 0.75), c_ctr, crimson_edge, 0.42, true, s);
            }
        }

        // Dense chaotic Sakuga ink droplets & incandescent crimson sparks splashing off the lightning!
        for i in 0..sparks {
            let s = seed.wrapping_mul(2654435761).wrapping_add(i.wrapping_mul(1664525) + 41);
            let u = 0.03 + hash_u32(s + 1) * 0.94;
            let base = eval_catmull(&cp, u);
            let spread = r * 0.34;
            let off = Vec3::new(
                (hash_u32(s + 2) - 0.5) * spread * 2.2,
                (hash_u32(s + 3) - 0.5) * spread * 2.0,
                (hash_u32(s + 4) - 0.4) * spread * 0.85,
            );
            let dir = if off.len_sq() > 1e-5 { off.norm() } else { Vec3::new(-0.7, 0.7, 0.0) };
            let is_ink = ink_ratio > 0.05 && i % 4 != 0;
            let sz = width * (0.38 + hash_u32(s + 5) * 0.85);
            if is_ink {
                push_shard(&mut m, base + off, dir, sz * 3.0, sz * 0.36, ink_black);
            } else {
                let sc = if i % 3 == 0 { crimson_hot } else { crimson_mid };
                push_shard(&mut m, base + off, dir, sz * 1.65, sz * 0.20, sc);
            }
        }
    } else {
        for bi in 0..bolts {
            let s = seed.wrapping_mul(1664525).wrapping_add(bi.wrapping_mul(1013904223) + 23);
            let th = (bi as f32 / bolts as f32) * TAU + (hash_u32(s + 1) - 0.5) * 0.40;
            let el = (hash_u32(s + 2) - 0.42) * 1.25;
            let dir = Vec3::new(el.cos() * th.cos(), el.sin(), el.cos() * th.sin() * 0.40).norm();
            let len = r * (0.48 + hash_u32(s + 3) * 0.65);
            let is_black = (bi as f32 / bolts as f32) < ink_ratio;
            let pts = fractal_bolt_pts(dir * (r * 0.14), dir * len, 12, jag, s + 7);
            if is_black {
                push_ink_rimmed_ribbon(&mut m, &pts, width * (0.55 + hash_u32(s + 4) * 0.70), ink_black, ink_rim, 0.86, false, s);
            } else {
                let c_ctr = if bi % 2 == 0 { crimson_hot } else { crimson_mid };
                push_ink_rimmed_ribbon(&mut m, &pts, width * (0.75 + hash_u32(s + 4) * 0.65), c_ctr, crimson_edge, 0.42, false, s);
            }
        }
        for i in 0..sparks {
            let s = seed.wrapping_mul(2654435761).wrapping_add(i.wrapping_mul(1664525) + 59);
            let th = hash_u32(s + 1) * TAU;
            let el = (hash_u32(s + 2) - 0.5) * 1.4;
            let rad = r * (0.22 + hash_u32(s + 3) * 0.90);
            let dir = Vec3::new(el.cos() * th.cos(), el.sin(), el.cos() * th.sin() * 0.4).norm();
            let sz = width * (0.28 + hash_u32(s + 4) * 0.85);
            let col = if ink_ratio > 0.05 && i % 2 == 0 { ink_black } else if i % 5 == 0 { crimson_hot } else { crimson_mid };
            push_shard(&mut m, dir * rad, dir, sz * 2.8, sz * 0.36, col);
        }
    }

    m
}

/// Branching molten crimson-black energy veins & glowing cracks scattered across a dark courtyard ground.
pub fn make_vfx_crimson_pools(params: &[String]) -> Mesh {
    let r = param_f(params, &["r", "rad", "radius"], 6.0).clamp(0.5, 40.0);
    let count = param_f(params, &["count", "n"], 18.0).round().clamp(4.0, 64.0) as u32;
    let seed = param_f(params, &["seed"], 11.0).round() as u32;
    let c_hot = hex_lin(param_s(params, &["c1", "core"]).unwrap_or("#ff8c6a"));
    let c_mid = hex_lin(param_s(params, &["c2", "mid", "color"]).unwrap_or("#ff101c"));
    let c_edge = hex_lin(param_s(params, &["c3", "edge"]).unwrap_or("#340208"));

    let mut m = Mesh::new();
    let up = Vec3::new(0.0, 1.0, 0.0);
    let hot_col = [c_hot[0] * 2.1, c_hot[1] * 2.1, c_hot[2] * 2.1];
    let mid_col = [c_mid[0] * 1.85, c_mid[1] * 1.85, c_mid[2] * 1.85];
    let edge_col = [c_edge[0] * 1.1, c_edge[1] * 1.1, c_edge[2] * 1.1];

    for i in 0..count {
        let s = seed.wrapping_mul(1664525).wrapping_add(i.wrapping_mul(1013904223) + 17);
        let ang = hash_u32(s + 1) * TAU;
        let d0 = r * (0.08 + hash_u32(s + 2) * 0.65);
        let cx = ang.cos() * d0;
        let cz = ang.sin() * d0 * 0.62;
        let vdir = Vec3::new((hash_u32(s + 3) - 0.5) * 2.0, 0.0, (hash_u32(s + 4) - 0.5) * 1.4).norm();
        let len = r * (0.22 + hash_u32(s + 5) * 0.42);
        let segs = 10usize;
        let side = up.cross(vdir).norm();
        let mut pts = Vec::with_capacity(segs + 1);
        for k in 0..=segs {
            let u = k as f32 / segs as f32;
            let jag = (hash_u32(s + 10 + k as u32 * 13) * 2.0 - 1.0) * (len * 0.16) * (u * PI).sin();
            pts.push(Vec3::new(cx, 0.025, cz) + vdir * ((u - 0.5) * len) + side * jag);
        }
        let hw = 0.06 + hash_u32(s + 6) * 0.14;
        let ctr = lerp3(mid_col, hot_col, hash_u32(s + 7) * 0.6);
        let mut rings: Vec<[u32; 3]> = Vec::with_capacity(segs + 1);
        for (k, &p) in pts.iter().enumerate() {
            let u = k as f32 / segs as f32;
            let tp = (u * PI).sin().powf(0.5).max(0.08);
            let w = hw * tp;
            let tg = if k == 0 {
                (pts[1] - pts[0]).norm()
            } else if k == segs {
                (pts[segs] - pts[segs - 1]).norm()
            } else {
                (pts[k + 1] - pts[k - 1]).norm()
            };
            let sw = up.cross(tg).norm() * w;
            let vl = m.positions.len() as u32;
            m.positions.push((p - sw).to_arr());
            m.normals.push(up.to_arr());
            m.uvs.push([u, 0.0]);
            m.colors.push([edge_col[0], edge_col[1], edge_col[2], 1.0]);

            let vc = m.positions.len() as u32;
            m.positions.push(p.to_arr());
            m.normals.push(up.to_arr());
            m.uvs.push([u, 0.5]);
            m.colors.push([ctr[0], ctr[1], ctr[2], 1.0]);

            let vr = m.positions.len() as u32;
            m.positions.push((p + sw).to_arr());
            m.normals.push(up.to_arr());
            m.uvs.push([u, 1.0]);
            m.colors.push([edge_col[0], edge_col[1], edge_col[2], 1.0]);
            rings.push([vl, vc, vr]);
        }
        for k in 0..segs {
            let r0 = rings[k];
            let r1 = rings[k + 1];
            m.indices.extend_from_slice(&[r0[0], r0[1], r1[1], r0[0], r1[1], r1[0]]);
            m.indices.extend_from_slice(&[r0[1], r0[2], r1[2], r0[1], r1[2], r1[1]]);
        }
    }
    m
}
