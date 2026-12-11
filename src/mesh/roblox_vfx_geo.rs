// Roblox Anime VFX Native 3D Primitives (Clean-Room MIT)
// - vfx_beam: Cubic Bezier ribbon a0 -> a1 with curve0/curve1, tapered width0 -> width1, UV scroll
// - vfx_trail: Bone/socket trajectory ribbon OR helical orbiter ribbon (w0 -> w1)
// - vfx_lightning: Procedural 3D jagged zigzag bolt with branches & temporal flicker
// - vfx_orb: Core sphere + outer Fresnel shell (maps 1:1 to Neon core + ForceField halo in Roblox)

use std::f32::consts::TAU;

use crate::math::{quat_from_two_vecs, quat_rotate_vec3, Vec2, Vec3};
use super::primitives::make_sphere;
use super::Mesh;

fn parse_v3(s: &str, def: Vec3) -> Vec3 {
    let p: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    if p.len() >= 3 { Vec3::new(p[0], p[1], p[2]) } else { def }
}

fn hash_f(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x & 0x00ff_ffff) as f32 / 16_777_216.0
}

fn push_cross_ribbon(m: &mut Mesh, pts: &[Vec3], widths: &[f32], u_scroll: f32, double_cross: bool) {
    if pts.len() < 2 { return; }
    let n = pts.len();
    // Precompute parallel-transport (Bishop) frames once along polyline (zero vertical pinch/flip!)
    let mut frames: Vec<(Vec3, Vec3)> = Vec::with_capacity(n);
    let raw_t0 = pts[1] - pts[0];
    let mut prev_t = if raw_t0.len_sq() > 1e-8 { raw_t0.norm() } else { Vec3::new(0.0, 0.0, 1.0) };
    let init_ref = if prev_t.y.abs() < 0.92 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let mut base_side = prev_t.cross(init_ref).norm();
    for i in 0..n {
        let raw_t = if i == 0 {
            pts[1] - pts[0]
        } else if i + 1 == n {
            pts[n - 1] - pts[n - 2]
        } else {
            pts[i + 1] - pts[i - 1]
        };
        let tg = if raw_t.len_sq() > 1e-8 { raw_t.norm() } else { prev_t };
        if i > 0 {
            if prev_t.cross(tg).len_sq() > 1e-10 {
                let dq = quat_from_two_vecs(prev_t, tg);
                base_side = quat_rotate_vec3(dq, base_side);
            }
            base_side = base_side - tg * base_side.dot(tg);
            base_side = if base_side.len_sq() > 1e-8 {
                base_side.norm()
            } else {
                let fb = if tg.y.abs() < 0.92 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
                tg.cross(fb).norm()
            };
            prev_t = tg;
        }
        let n0 = base_side.cross(tg).norm();
        frames.push((base_side, n0));
    }

    let planes: &[(f32, f32)] = if double_cross { &[(1.0, 0.0), (0.0, 1.0)] } else { &[(1.0, 0.0)] };
    for &(ca, sa) in planes {
        let base_v = m.positions.len() as u32;
        for i in 0..n {
            let u = i as f32 / (n - 1).max(1) as f32;
            let (s0, n0) = frames[i];
            let side = s0 * ca + n0 * sa;
            let nrm = n0 * ca - s0 * sa;
            let hw = widths[i].max(0.002) * 0.5;
            let uu = u - u_scroll;
            // Smooth head & tail fade via vertex alpha so beams/ribbons/bolts have zero hard quad cutoffs
            let end_a = ((u / 0.10).min(1.0) * ((1.0 - u) / 0.14).min(1.0)).clamp(0.0, 1.0);
            let hot = 1.0 + (1.0 - (u - 0.35).abs().min(1.0)) * 0.35;
            let vc = [hot, hot, hot, end_a];
            m.push_vert(pts[i] - side * hw, nrm, Vec2::new(uu, 0.0));
            m.colors.push(vc);
            m.push_vert(pts[i] + side * hw, nrm, Vec2::new(uu, 1.0));
            m.colors.push(vc);
        }
        for i in 0..(n - 1) {
            let b = base_v + (i * 2) as u32;
            m.push_quad(b, b + 1, b + 3, b + 2);
            // Backface so beam/ribbon is visible from both sides
            m.push_quad(b + 2, b + 3, b + 1, b);
        }
    }
}

/// Cubic Bezier Beam `a0 -> a1` with `curve0`, `curve1`, `w0 -> w1` taper, optional animated `width_scale`, and UV `tex_speed`.
pub fn make_vfx_beam(params: &[String], t: f32) -> Mesh {
    make_vfx_beam_ex(params, t, None)
}

pub fn make_vfx_beam_ex(params: &[String], t: f32, width_override: Option<[f32; 3]>) -> Mesh {
    let mut a0 = Vec3::new(0.0, 0.0, 0.0);
    let mut a1 = Vec3::new(0.0, 0.0, 2.4);
    let mut curve0 = 0.0f32;
    let mut curve1 = 0.0f32;
    let mut w0 = 0.42f32;
    let mut w1 = 0.06f32;
    let mut segs = 20usize;
    let mut tex_speed = 1.6f32;

    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            match k.to_lowercase().as_str() {
                "a0" | "from" | "start" => a0 = parse_v3(v, a0),
                "a1" | "to" | "end" => a1 = parse_v3(v, a1),
                "curve0" | "c0" => if let Ok(x) = v.parse() { curve0 = x; },
                "curve1" | "c1" => if let Ok(x) = v.parse() { curve1 = x; },
                "w0" | "width0" => if let Ok(x) = v.parse::<f32>() { w0 = x.clamp(0.005, 8.0); },
                "w1" | "width1" => if let Ok(x) = v.parse::<f32>() { w1 = x.clamp(0.002, 8.0); },
                "w" | "width" => if let Ok(x) = v.parse::<f32>() { w0 = x.clamp(0.005, 8.0); w1 = w0 * 0.15; },
                "segs" | "seg" => if let Ok(x) = v.parse::<usize>() { segs = x.clamp(4, 48); },
                "tex_speed" | "speed" => if let Ok(x) = v.parse() { tex_speed = x; },
                _ => {}
            }
        }
    }
    if let Some(wo) = width_override {
        w0 = wo[0].max(0.002);
        if wo[1] > 1e-4 { w1 = wo[1].max(0.001); } else { w1 = (w1 * (w0 / 0.42)).max(0.002); }
    }

    let delta = a1 - a0;
    let len = delta.len().max(0.05);
    let dir = delta * (1.0 / len);
    let up_ref = if dir.y.abs() < 0.92 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let side = dir.cross(up_ref).norm();

    let p0 = a0;
    let p1 = a0 + dir * (len * 0.33) + side * curve0;
    let p2 = a1 - dir * (len * 0.33) + side * curve1;
    let p3 = a1;

    let mut pts = Vec::with_capacity(segs + 1);
    let mut widths = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let u = i as f32 / segs as f32;
        let om = 1.0 - u;
        let pt = p0 * (om * om * om)
            + p1 * (3.0 * om * om * u)
            + p2 * (3.0 * om * u * u)
            + p3 * (u * u * u);
        pts.push(pt);
        widths.push(w0 + (w1 - w0) * u);
    }

    let mut m = Mesh::new();
    push_cross_ribbon(&mut m, &pts, &widths, t * tex_speed, true);
    m.compute_smooth_normals();
    m
}

/// Tapered motion trail ribbon from sampled world trajectory points (`w0` head -> `w1` tail).
pub fn make_vfx_trail_points(pts: &[Vec3], w0: f32, w1: f32, tex_speed: f32, t: f32) -> Mesh {
    let mut m = Mesh::new();
    if pts.len() < 2 { return m; }
    let n = pts.len();
    let mut widths = Vec::with_capacity(n);
    for i in 0..n {
        // i=0 is oldest tail, i=n-1 is newest head
        let u = i as f32 / (n - 1).max(1) as f32;
        widths.push(w1 + (w0 - w1) * u.powf(0.65));
    }
    push_cross_ribbon(&mut m, pts, &widths, t * tex_speed, false);
    m.compute_smooth_normals();
    m
}

/// Helical orbiter trail ribbon (for anime orbiting energy ribbons, e.g. Gojo Red).
pub fn make_vfx_trail_helix(params: &[String], t: f32) -> Mesh {
    let mut radius = 0.72f32;
    let mut turns = 1.35f32;
    let mut speed = 3.2f32;
    let mut height = 0.55f32;
    let mut w0 = 0.24f32;
    let mut w1 = 0.02f32;
    let mut segs = 28usize;
    let mut tex_speed = 1.2f32;

    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            match k.to_lowercase().as_str() {
                "orbit" => {
                    let nums: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if let Some(&x) = nums.first() { radius = x.clamp(0.05, 8.0); }
                    if let Some(&x) = nums.get(1) { turns = x.clamp(0.2, 6.0); }
                    if let Some(&x) = nums.get(2) { speed = x; }
                    if let Some(&x) = nums.get(3) { height = x; }
                }
                "r" | "rad" | "radius" => if let Ok(x) = v.parse::<f32>() { radius = x.clamp(0.05, 8.0); },
                "turns" => if let Ok(x) = v.parse::<f32>() { turns = x.clamp(0.2, 6.0); },
                "speed" | "orbit_speed" => if let Ok(x) = v.parse() { speed = x; },
                "h" | "height" => if let Ok(x) = v.parse() { height = x; },
                "w0" | "w" | "width" => if let Ok(x) = v.parse::<f32>() { w0 = x.clamp(0.01, 4.0); },
                "w1" | "taper" => if let Ok(x) = v.parse::<f32>() { w1 = x.clamp(0.002, 4.0); },
                "segs" | "seg" => if let Ok(x) = v.parse::<usize>() { segs = x.clamp(8, 64); },
                "tex_speed" => if let Ok(x) = v.parse() { tex_speed = x; },
                _ => {}
            }
        }
    }

    let phase = t * speed;
    let mut pts = Vec::with_capacity(segs + 1);
    let mut widths = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let u = i as f32 / segs as f32;
        let ang = phase + u * turns * TAU;
        let r_local = radius * (0.75 + 0.25 * (u * std::f32::consts::PI).sin());
        let y = (u - 0.5) * height + (ang * 0.5).sin() * 0.08 * radius;
        pts.push(Vec3::new(ang.cos() * r_local, y, ang.sin() * r_local));
        widths.push(w1 + (w0 - w1) * (u * std::f32::consts::PI).sin().powf(0.55));
    }
    let mut m = Mesh::new();
    push_cross_ribbon(&mut m, &pts, &widths, t * tex_speed, false);
    m.compute_smooth_normals();
    m
}

/// Procedural 3D zigzag lightning bolt with branches & discrete temporal flicker.
pub fn make_vfx_lightning(params: &[String], t: f32) -> Mesh {
    make_vfx_lightning_ex(params, t, None)
}

pub fn make_vfx_lightning_ex(params: &[String], t: f32, width_override: Option<[f32; 3]>) -> Mesh {
    let mut a0 = Vec3::new(0.0, 0.0, 0.0);
    let mut a1 = Vec3::new(0.0, 0.0, 2.6);
    let mut width = 0.055f32;
    let mut jag = 0.22f32;
    let mut branches = 3usize;
    let mut segs = 14usize;
    let mut flicker = 16.0f32;
    let mut seed = 7u32;

    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            match k.to_lowercase().as_str() {
                "a0" | "from" | "start" => a0 = parse_v3(v, a0),
                "a1" | "to" | "end" => a1 = parse_v3(v, a1),
                "w" | "width" => if let Ok(x) = v.parse::<f32>() { width = x.clamp(0.005, 1.5); },
                "jag" | "jitter" | "amp" => if let Ok(x) = v.parse::<f32>() { jag = x.clamp(0.01, 2.0); },
                "branches" | "forks" => if let Ok(x) = v.parse::<usize>() { branches = x.clamp(0, 8); },
                "segs" | "seg" => if let Ok(x) = v.parse::<usize>() { segs = x.clamp(4, 36); },
                "flicker" | "hz" => if let Ok(x) = v.parse::<f32>() { flicker = x.clamp(1.0, 60.0); },
                "seed" => if let Ok(x) = v.parse::<u32>() { seed = x; },
                _ => {}
            }
        }
    }
    if let Some(wo) = width_override {
        width = wo[0].max(0.003);
    }

    let tick = (t.max(0.0) * flicker).floor() as u32;
    let base_s = seed.wrapping_mul(1664525).wrapping_add(tick.wrapping_mul(1013904223));

    let delta = a1 - a0;
    let len = delta.len().max(0.05);
    let dir = delta * (1.0 / len);
    let up_ref = if dir.y.abs() < 0.92 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let side = dir.cross(up_ref).norm();
    let ortho = side.cross(dir).norm();

    let mut main_pts = Vec::with_capacity(segs + 1);
    let mut main_w = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let u = i as f32 / segs as f32;
        let pin = (u * std::f32::consts::PI).sin().powf(0.6);
        let j1 = (hash_f(base_s.wrapping_add(i as u32 * 37)) * 2.0 - 1.0) * jag * len * 0.28 * pin;
        let j2 = (hash_f(base_s.wrapping_add(i as u32 * 91 + 13)) * 2.0 - 1.0) * jag * len * 0.28 * pin;
        main_pts.push(a0 + delta * u + side * j1 + ortho * j2);
        main_w.push(width * (1.0 - u * 0.45));
    }

    let mut m = Mesh::new();
    push_cross_ribbon(&mut m, &main_pts, &main_w, 0.0, true);

    // Procedural forked sub-branches
    for b in 0..branches {
        let bs = base_s.wrapping_add((b as u32 + 1).wrapping_mul(4999));
        let start_i = ((hash_f(bs) * 0.6 + 0.18) * segs as f32).round() as usize;
        let start_i = start_i.clamp(1, segs.saturating_sub(2).max(1));
        let start_pt = main_pts[start_i];
        let b_segs = 5usize;
        let b_len = len * (0.22 + hash_f(bs + 7) * 0.24);
        let sgn1 = if b % 2 == 0 { 1.0 } else { -1.0 };
        let b_dir = (dir * 0.65 + side * (sgn1 * (0.45 + hash_f(bs + 11) * 0.4)) + ortho * ((hash_f(bs + 19) * 2.0 - 1.0) * 0.55)).norm();
        let mut b_pts = Vec::with_capacity(b_segs + 1);
        let mut b_w = Vec::with_capacity(b_segs + 1);
        for k in 0..=b_segs {
            let u = k as f32 / b_segs as f32;
            let k_jag = (1.0 - u) * u * 4.0;
            let ox = (hash_f(bs + k as u32 * 29 + 3) * 2.0 - 1.0) * jag * b_len * 0.35 * k_jag;
            let oy = (hash_f(bs + k as u32 * 53 + 5) * 2.0 - 1.0) * jag * b_len * 0.35 * k_jag;
            b_pts.push(start_pt + b_dir * (b_len * u) + side * ox + ortho * oy);
            b_w.push(width * 0.58 * (1.0 - u * 0.85));
        }
        push_cross_ribbon(&mut m, &b_pts, &b_w, 0.0, true);
    }

    m.compute_smooth_normals();
    m
}

/// Core sphere + outer Fresnel aura shell (compiles 1:1 to Neon core + ForceField halo in Roblox).
pub fn make_vfx_orb(params: &[String]) -> Mesh {
    let mut r = 0.42f32;
    let mut halo = 1.42f32;
    let mut seg = 22u32;
    let mut rings = 14u32;
    let pos: Vec<&String> = params.iter().filter(|p| !p.contains('=')).collect();
    if let Some(s) = pos.first() { if let Ok(x) = s.parse::<f32>() { r = x.clamp(0.02, 8.0); } }
    if let Some(s) = pos.get(1) { if let Ok(x) = s.parse::<f32>() { halo = x.clamp(1.05, 3.0); } }
    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            match k.to_lowercase().as_str() {
                "r" | "rad" | "radius" => if let Ok(x) = v.parse::<f32>() { r = x.clamp(0.02, 8.0); },
                "halo" | "shell" => if let Ok(x) = v.parse::<f32>() { halo = x.clamp(1.05, 3.0); },
                "seg" | "segs" => if let Ok(x) = v.parse::<u32>() { seg = x.clamp(8, 40); },
                "rings" => if let Ok(x) = v.parse::<u32>() { rings = x.clamp(6, 28); },
                _ => {}
            }
        }
    }
    let mut core = make_sphere(r, seg, rings);
    // White-hot incandescent inner core vs softer translucent Fresnel outer aura shell
    core.colors = vec![[1.75, 1.70, 1.65, 1.0]; core.positions.len()];
    let mut shell = make_sphere(r * halo, seg, rings);
    shell.colors = vec![[0.62, 0.62, 0.62, 0.48]; shell.positions.len()];
    core.merge(&shell);
    core
}

/// Expanding shockwave ring (`vfx_ring ... expand_from=0.3 expand_to=3.2 tilt=15,0,0`).
pub fn make_vfx_ring_animated(params: &[String], t: f32, dur: f32) -> Mesh {
    let mut r_from = 0.35f32;
    let mut r_to = 2.6f32;
    let mut thick = 0.28f32;
    let mut segs = 36u32;
    let mut t_start = 0.0f32;
    let mut tilt = Vec3::ZERO;
    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            match k.to_lowercase().as_str() {
                "expand_from" | "from" => if let Ok(x) = v.parse::<f32>() { r_from = x.max(0.02); },
                "expand_to" | "to" => if let Ok(x) = v.parse::<f32>() { r_to = x.max(0.05); },
                "w" | "width" | "thick" => if let Ok(x) = v.parse::<f32>() { thick = x.clamp(0.02, 4.0); },
                "start" | "t0" => if let Ok(x) = v.parse::<f32>() { t_start = x.max(0.0); },
                "tilt" => {
                    let nums: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if nums.len() == 1 { tilt = Vec3::new(nums[0], 0.0, 0.0); }
                    else if nums.len() >= 3 { tilt = Vec3::new(nums[0], nums[1], nums[2]); }
                }
                "segs" | "seg" => if let Ok(x) = v.parse::<u32>() { segs = x.clamp(12, 64); },
                _ => {}
            }
        }
    }
    let span = (dur - t_start).max(0.15);
    let u = ((t - t_start) / span).clamp(0.0, 1.0);
    // Expo-out anime shockwave expansion!
    let e = if u >= 1.0 { 1.0 } else { 1.0 - 2.0f32.powf(-8.0 * u) };
    let r_out = r_from + (r_to - r_from) * e;
    let r_in = (r_out - thick * (1.0 - u * 0.45)).max(0.01);
    let mut m = super::vfx_geo::make_vfx_ring(r_in, r_out, segs);
    if tilt.len_sq() > 1e-4 {
        m.transform(crate::math::Mat4::from_trs([0.0; 3], tilt.to_arr(), [1.0; 3]));
    }
    m
}

/// Velocity-parallel anime particle burst (`vfx_burst <id> count=32 speed=6 spread=65 velocity_parallel=true`).
pub fn make_vfx_burst(params: &[String], t: f32) -> Mesh {
    let mut count = 28usize;
    let mut speed = 5.5f32;
    let mut spread_deg = 70.0f32;
    let mut vel_parallel = true;
    let mut size0 = 0.24f32;
    let mut size1 = 0.04f32;
    let mut life = 0.55f32;
    let mut t_start = 0.0f32;
    let mut seed = 11u32;

    for p in params {
        if let Some((k, v)) = p.split_once('=') {
            match k.to_lowercase().as_str() {
                "count" | "n" => if let Ok(x) = v.parse::<usize>() { count = x.clamp(1, 96); },
                "speed" | "spd" => if let Ok(x) = v.parse::<f32>() { speed = x.clamp(0.1, 40.0); },
                "spread" => if let Ok(x) = v.parse::<f32>() { spread_deg = x.clamp(0.0, 180.0); },
                "velocity_parallel" | "vp" => vel_parallel = v != "0" && !v.eq_ignore_ascii_case("false"),
                "size" => {
                    let nums: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if let Some(&a) = nums.first() { size0 = a.clamp(0.02, 3.0); size1 = a * 0.2; }
                    if let Some(&b) = nums.get(1) { size1 = b.clamp(0.005, 3.0); }
                }
                "life" | "lifetime" => if let Ok(x) = v.parse::<f32>() { life = x.clamp(0.08, 4.0); },
                "start" | "t0" => if let Ok(x) = v.parse::<f32>() { t_start = x.max(0.0); },
                "seed" => if let Ok(x) = v.parse::<u32>() { seed = x; },
                _ => {}
            }
        }
    }

    let mut m = Mesh::new();
    let local_t = t - t_start;
    if local_t < -0.001 || local_t > life {
        return m;
    }
    let u = (local_t.max(0.0) / life).clamp(0.0, 1.0);
    let spread_rad = spread_deg.to_radians();

    for i in 0..count {
        let s = seed.wrapping_mul(1664525).wrapping_add((i as u32 + 1).wrapping_mul(2654435761));
        let phi = hash_f(s) * TAU;
        let cos_t = 1.0 - hash_f(s + 17) * (1.0 - spread_rad.cos()).max(0.02);
        let sin_t = (1.0 - cos_t * cos_t).max(0.0).sqrt();
        // Cone oriented around +Z (MeshForge front)
        let dir = Vec3::new(sin_t * phi.cos(), sin_t * phi.sin(), cos_t).norm();
        let spd = speed * (0.55 + 0.75 * hash_f(s + 31));
        // Drag curve (fast burst then sharp slow-down = anime snap!)
        let dist = spd * life * (1.0 - (-3.2 * u).exp()) * 0.34;
        let center = dir * dist;
        let sz = size0 + (size1 - size0) * u;
        let up_ref = if dir.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        let side = dir.cross(up_ref).norm();
        let ortho = side.cross(dir).norm();
        let (ax_len, ax_w) = if vel_parallel { (dir * (sz * 2.4), side * (sz * 0.32)) } else { (ortho * sz, side * sz) };

        let b = m.positions.len() as u32;
        let head_a = (1.0 - u * 0.85).clamp(0.0, 1.0);
        let tail_a = head_a * 0.18;
        m.push_vert(center - ax_len - ax_w, ortho, Vec2::new(0.0, 0.0));
        m.colors.push([0.85, 0.85, 0.85, tail_a]);
        m.push_vert(center + ax_len - ax_w, ortho, Vec2::new(1.0, 0.0));
        m.colors.push([1.65, 1.65, 1.65, head_a]);
        m.push_vert(center + ax_len + ax_w, ortho, Vec2::new(1.0, 1.0));
        m.colors.push([1.65, 1.65, 1.65, head_a]);
        m.push_vert(center - ax_len + ax_w, ortho, Vec2::new(0.0, 1.0));
        m.colors.push([0.85, 0.85, 0.85, tail_a]);
        m.push_quad(b, b + 1, b + 2, b + 3);
        m.push_quad(b + 3, b + 2, b + 1, b);
    }
    m
}
