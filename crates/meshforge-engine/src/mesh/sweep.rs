// 3D Profile Sweep (`sweep`): sweeps any 2D cross-section profile (rect, bevel, hex, diamond,
// blade, arch, star, circle, or custom "x0,y0;x1,y1;...") along a smooth 3D Catmull-Rom curve
// with per-knot scale + twist and parallel-transport frames (zero gimbal twist!).

use std::f32::consts::TAU;

use crate::math::{Vec2, Vec3};
use super::shapes::catmull_rom;
use super::Mesh;

fn build_2d_profile(profile: &str, w: f32, h: f32) -> Vec<Vec2> {
    let hw = (w * 0.5).max(0.005);
    let hh = (h * 0.5).max(0.005);
    let p = profile.trim();
    if p.contains(';') {
        let pts: Vec<Vec2> = p.split(';').filter(|s| !s.trim().is_empty()).filter_map(|pair| {
            let mut it = pair.split(',');
            let x: f32 = it.next()?.trim().parse().ok()?;
            let y: f32 = it.next()?.trim().parse().ok()?;
            Some(Vec2::new(x, y))
        }).collect();
        if pts.len() >= 3 {
            return pts;
        }
    }
    match p.to_ascii_lowercase().as_str() {
        "rect" | "box" => vec![
            Vec2::new(-hw, -hh), Vec2::new(hw, -hh), Vec2::new(hw, hh), Vec2::new(-hw, hh),
        ],
        "bevel" | "bevel_rect" | "rrect" | "armor" => {
            let b = (hw.min(hh) * 0.28).max(0.004);
            vec![
                Vec2::new(-hw + b, -hh), Vec2::new(hw - b, -hh),
                Vec2::new(hw, -hh + b),  Vec2::new(hw, hh - b),
                Vec2::new(hw - b, hh),   Vec2::new(-hw + b, hh),
                Vec2::new(-hw, hh - b),  Vec2::new(-hw, -hh + b),
            ]
        }
        "blade" | "sword" | "katana" => vec![
            Vec2::new(0.0, -hh),
            Vec2::new(hw * 0.65, -hh * 0.15),
            Vec2::new(hw, hh * 0.35),
            Vec2::new(0.0, hh),
            Vec2::new(-hw, hh * 0.35),
            Vec2::new(-hw * 0.65, -hh * 0.15),
        ],
        "feather" | "quill" | "plume" => vec![
            Vec2::new(-hw, -hh * 0.12),
            Vec2::new(-hw * 0.55, -hh * 0.42),
            Vec2::new(0.0, -hh * 0.52),
            Vec2::new(hw * 0.55, -hh * 0.42),
            Vec2::new(hw, -hh * 0.12),
            Vec2::new(hw * 0.88, hh * 0.16),
            Vec2::new(hw * 0.22, hh * 0.46),
            Vec2::new(0.0, hh),
            Vec2::new(-hw * 0.22, hh * 0.46),
            Vec2::new(-hw * 0.88, hh * 0.16),
        ],
        "crown" | "plate" | "scale" | "shield" => vec![
            Vec2::new(-hw * 0.92, -hh * 0.55),
            Vec2::new(0.0, -hh * 0.62),
            Vec2::new(hw * 0.92, -hh * 0.55),
            Vec2::new(hw, -hh * 0.10),
            Vec2::new(hw * 0.82, hh * 0.45),
            Vec2::new(hw * 0.40, hh * 0.88),
            Vec2::new(0.0, hh),
            Vec2::new(-hw * 0.40, hh * 0.88),
            Vec2::new(-hw * 0.82, hh * 0.45),
            Vec2::new(-hw, -hh * 0.10),
        ],
        "lens" | "leaf" | "almond" => vec![
            Vec2::new(-hw, 0.0),
            Vec2::new(-hw * 0.55, -hh * 0.72),
            Vec2::new(0.0, -hh),
            Vec2::new(hw * 0.55, -hh * 0.72),
            Vec2::new(hw, 0.0),
            Vec2::new(hw * 0.55, hh * 0.72),
            Vec2::new(0.0, hh),
            Vec2::new(-hw * 0.55, hh * 0.72),
        ],
        "rib" | "fluted" | "molding" => vec![
            Vec2::new(-hw, -hh * 0.65),
            Vec2::new(hw, -hh * 0.65),
            Vec2::new(hw, hh * 0.15),
            Vec2::new(hw * 0.62, hh * 0.25),
            Vec2::new(hw * 0.48, hh * 0.75),
            Vec2::new(0.0, hh),
            Vec2::new(-hw * 0.48, hh * 0.75),
            Vec2::new(-hw * 0.62, hh * 0.25),
            Vec2::new(-hw, hh * 0.15),
        ],
        "diamond" | "rhombus" => vec![
            Vec2::new(0.0, -hh), Vec2::new(hw, 0.0), Vec2::new(0.0, hh), Vec2::new(-hw, 0.0),
        ],
        "tri" | "triangle" => vec![
            Vec2::new(-hw, -hh), Vec2::new(hw, -hh), Vec2::new(0.0, hh),
        ],
        "hex" | "hexagon" => (0..6).map(|i| {
            let a = (i as f32 / 6.0) * TAU;
            Vec2::new(a.cos() * hw, a.sin() * hh)
        }).collect(),
        "oct" | "octagon" => (0..8).map(|i| {
            let a = (i as f32 / 8.0) * TAU + std::f32::consts::FRAC_PI_8;
            Vec2::new(a.cos() * hw, a.sin() * hh)
        }).collect(),
        "star" => (0..10).map(|i| {
            let a = (i as f32 / 10.0) * TAU;
            let k = if i % 2 == 0 { 1.0 } else { 0.45 };
            Vec2::new(a.cos() * hw * k, a.sin() * hh * k)
        }).collect(),
        "rope" | "braid" | "cord" => (0..18).map(|i| {
            let a = (i as f32 / 18.0) * TAU;
            let lobe = 0.78 + 0.24 * (a * 3.0).cos();
            Vec2::new(a.cos() * hw * lobe, a.sin() * hh * lobe)
        }).collect(),
        "arch" | "dome" => vec![
            Vec2::new(-hw, -hh), Vec2::new(hw, -hh),
            Vec2::new(hw, hh * 0.1), Vec2::new(hw * 0.72, hh * 0.72),
            Vec2::new(0.0, hh), Vec2::new(-hw * 0.72, hh * 0.72), Vec2::new(-hw, hh * 0.1),
        ],
        "c" | "channel" | "trim" => vec![
            Vec2::new(-hw, -hh), Vec2::new(hw, -hh), Vec2::new(hw, -hh * 0.35),
            Vec2::new(hw * 0.45, -hh * 0.35), Vec2::new(hw * 0.45, hh * 0.35),
            Vec2::new(hw, hh * 0.35), Vec2::new(hw, hh), Vec2::new(-hw, hh),
        ],
        _ => (0..12).map(|i| {
            let a = (i as f32 / 12.0) * TAU;
            Vec2::new(a.cos() * hw, a.sin() * hh)
        }).collect(),
    }
}

/// Sweep a 2D cross-section along `"x,y,z[,scale[,twist_deg]]|..."`.
pub fn make_profile_sweep(params: &[String]) -> Mesh {
    let path_spec = params.first().map(|s| s.as_str()).unwrap_or("0,0,0,1|0,1,0.2,0.8|0,2,0,0.2");
    let mut profile = "bevel".to_string();
    let mut w = 0.22f32;
    let mut h = 0.14f32;
    let mut total_twist = 0.0f32;
    let mut base_roll = 0.0f32;
    let mut camber = 0.0f32;
    let mut up_vec: Option<Vec3> = None;
    let mut subdiv = 5usize;
    let mut closed_loop = false;
    let mut uv_repeat = 1.0f32;
    let mut uv_world_scale = 0.0f32;
    let mut flutes = 0usize;
    let mut flute_amp = 0.14f32;
    let mut flute_sharp = 1.0f32;
    let mut flute_var = 0.0f32;

    for tok in params.get(1..).unwrap_or(&[]) {
        if let Some((k, v)) = tok.split_once('=') {
            match k.to_ascii_lowercase().as_str() {
                "profile" | "prof" | "sec" | "shape" => profile = v.to_string(),
                "w" | "width" => w = v.parse().unwrap_or(w),
                "h" | "height" | "t" | "thick" => h = v.parse().unwrap_or(h),
                "twist" => total_twist = v.parse().unwrap_or(total_twist),
                "roll" | "bank" => base_roll = v.parse().unwrap_or(base_roll),
                "camber" | "cup" | "arch" => camber = v.parse().unwrap_or(camber),
                "up" | "normal" => {
                    let c: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if c.len() >= 3 {
                        let u = Vec3::new(c[0], c[1], c[2]);
                        if u.len_sq() > 1e-6 { up_vec = Some(u.norm()); }
                    }
                }
                "subdiv" | "seg" | "segs" | "steps" => subdiv = v.parse::<usize>().unwrap_or(subdiv).clamp(1, 14),
                "closed" | "loop" => closed_loop = v == "1" || v.eq_ignore_ascii_case("true"),
                "uv_repeat" | "uv_len" => uv_repeat = v.parse::<f32>().unwrap_or(1.0).clamp(0.1, 32.0),
                "uv_world_scale" | "uv_world" => {
                    uv_world_scale = if v.eq_ignore_ascii_case("true") { 1.0 } else { v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 16.0) };
                }
                "flutes" | "ribs" | "lobes" => flutes = v.parse::<usize>().unwrap_or(0).clamp(0, 32),
                "flute_amp" | "rib_amp" | "lobe_amp" => flute_amp = v.parse::<f32>().unwrap_or(0.14).clamp(0.0, 0.45),
                "flute_sharp" | "rib_sharp" => flute_sharp = v.parse::<f32>().unwrap_or(1.0).clamp(0.35, 3.0),
                "flute_var" | "rib_var" => flute_var = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 0.65),
                _ => {}
            }
        } else if profile == "bevel" && !tok.chars().next().map(|c| c.is_ascii_digit() || c == '-').unwrap_or(false) {
            profile = tok.clone();
        }
    }

    let mut raw_p: Vec<Vec3> = Vec::new();
    let mut raw_s: Vec<f32> = Vec::new();
    let mut raw_tw: Vec<f32> = Vec::new();
    for knot in path_spec.split(|c| c == '|' || c == ';').filter(|s| !s.trim().is_empty()) {
        let vals: Vec<f32> = knot.trim().split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if vals.len() >= 3 {
            raw_p.push(Vec3::new(vals[0], vals[1], vals[2]));
            raw_s.push(vals.get(3).copied().unwrap_or(1.0).max(0.02));
            raw_tw.push(vals.get(4).copied().unwrap_or(0.0));
        }
    }
    if raw_p.len() < 2 {
        return super::primitives::make_box(w, h, 1.0, 1);
    }

    let is_open_strip = matches!(
        profile.trim().to_ascii_lowercase().as_str(),
        "ribbon" | "strip" | "sheet" | "cloth" | "arc" | "slash"
    );
    let mut prof = if is_open_strip {
        let hw = (w * 0.5).max(0.005);
        let segs_x = 6usize;
        (0..=segs_x)
            .map(|i| {
                let f = i as f32 / segs_x as f32; // 0..1 across ribbon width
                let xn = f * 2.0 - 1.0; // -1..+1
                let cy = h * (1.0 - xn * xn);
                Vec2::new(xn * hw, cy)
            })
            .collect()
    } else if flutes > 0 && flute_amp > 1e-4 {
        let hw = (w * 0.5).max(0.005);
        let hh = (h * 0.5).max(0.005);
        let segs_c = (flutes * 6).clamp(24, 96);
        let nf = flutes as f32;
        (0..segs_c)
            .map(|i| {
                let a = (i as f32 / segs_c as f32) * TAU;
                let primary = (0.5 + 0.5 * (a * nf).cos()).powf(flute_sharp) * 2.0 - 1.0;
                let asym = if flute_var > 1e-4 {
                    flute_var * (0.38 * (a * (nf - 1.0).max(1.0) + 1.1).sin() + 0.24 * (a * (nf * 0.5).max(1.0) - 0.7).cos())
                } else {
                    0.0
                };
                let r_mod = (1.0 + flute_amp * (primary + asym)).max(0.35);
                Vec2::new(a.cos() * hw * r_mod, a.sin() * hh * r_mod)
            })
            .collect()
    } else {
        build_2d_profile(&profile, w, h)
    };
    if camber.abs() > 1e-4 {
        let hw_inv = 1.0 / (w * 0.5).max(0.005);
        for pt in &mut prof {
            let xn = (pt.x * hw_inv).clamp(-1.5, 1.5);
            // Parabolic transverse cupping: center rises +camber, outer edges curve inward
            pt.y += camber * (1.0 - xn * xn);
        }
    }
    let plen = prof.len();
    let ring_verts = if is_open_strip { plen } else { plen + 1 };
    let ring_quads = if is_open_strip { plen - 1 } else { plen };
    let n_in = raw_p.len();
    let segs = if closed_loop { n_in } else { n_in - 1 };

    let mut pts: Vec<Vec3> = Vec::with_capacity(segs * subdiv + 1);
    let mut scls: Vec<f32> = Vec::with_capacity(segs * subdiv + 1);
    let mut twists: Vec<f32> = Vec::with_capacity(segs * subdiv + 1);
    for i in 0..segs {
        let i0 = if closed_loop { (i + n_in - 1) % n_in } else { i.saturating_sub(1) };
        let i1 = i % n_in;
        let i2 = (i + 1) % n_in;
        let i3 = if closed_loop { (i + 2) % n_in } else { (i + 2).min(n_in - 1) };
        for s in 0..subdiv {
            let t = s as f32 / subdiv as f32;
            pts.push(catmull_rom(raw_p[i0], raw_p[i1], raw_p[i2], raw_p[i3], t));
            scls.push((raw_s[i1] + (raw_s[i2] - raw_s[i1]) * t).max(0.02));
            twists.push(raw_tw[i1] + (raw_tw[i2] - raw_tw[i1]) * t);
        }
    }
    if !closed_loop {
        pts.push(raw_p[n_in - 1]);
        scls.push(raw_s[n_in - 1]);
        twists.push(raw_tw[n_in - 1]);
    }

    let n = pts.len();
    let total_rings = if closed_loop { n + 1 } else { n };
    // Arc-length parameterization along the swept curve so fade_u / streaks / textures stay uniform
    let mut cum_len = vec![0.0f32; total_rings];
    for ri in 1..total_rings {
        let a = pts[(ri - 1) % n];
        let b = pts[ri % n];
        cum_len[ri] = cum_len[ri - 1] + (b - a).len();
    }
    let total_arc = cum_len[total_rings - 1].max(1e-5);
    let first_tan = (pts[1 % n] - pts[0]).norm();
    let init_up = if let Some(u) = up_vec {
        if first_tan.dot(u).abs() < 0.98 { u } else if first_tan.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(0.0, 0.0, 1.0) }
    } else if first_tan.y.abs() < 0.9 {
        Vec3::new(0.0, 1.0, 0.0)
    } else {
        // Vertical ±Y sweep: use +Z up so `side = tan x up = +X` (width `w`) and `binorm = +Z` (thickness `h`), matching extrude2d/rbox/gear!
        Vec3::new(0.0, 0.0, 1.0)
    };
    let mut side = first_tan.cross(init_up).norm();

    let mut m = Mesh::new();
    for ri in 0..total_rings {
        let idx = ri % n;
        let prev = if ri == 0 { if closed_loop { pts[n - 1] } else { pts[0] } } else { pts[(ri - 1) % n] };
        let next = if ri + 1 >= total_rings { if closed_loop { pts[0] } else { pts[n - 1] } } else { pts[(ri + 1) % n] };
        let tan = (next - prev).norm();
        if let Some(u) = up_vec {
            // Stable locked up-vector frame (zero Frenet roll on 3D horns, wings & trim rails!)
            let c = tan.cross(u);
            if c.len_sq() > 1e-6 {
                side = c.norm();
            } else {
                let proj = side - tan * side.dot(tan);
                if proj.len_sq() > 1e-6 { side = proj.norm(); }
            }
        } else {
            let proj = side - tan * side.dot(tan);
            if proj.len_sq() > 1e-6 {
                side = proj.norm();
            } else {
                let up = if tan.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(0.0, 0.0, 1.0) };
                side = tan.cross(up).norm();
            }
        }
        let binorm = side.cross(tan).norm();
        let u_path = (cum_len[ri] / total_arc).clamp(0.0, 1.0);
        let ang = (base_roll + twists[idx] + total_twist * u_path).to_radians();
        let (sa, ca) = ang.sin_cos();
        let rx_axis = side * ca + binorm * sa;
        let ry_axis = binorm * ca - side * sa;
        let sc = scls[idx];
        for pi in 0..ring_verts {
            let pt2 = prof[pi % plen];
            let p = pts[idx] + rx_axis * (pt2.x * sc) + ry_axis * (pt2.y * sc);
            let n_approx = if is_open_strip {
                ry_axis
            } else {
                (rx_axis * pt2.x + ry_axis * pt2.y).norm()
            };
            let v_prof = pi as f32 / (ring_verts - 1).max(1) as f32;
            let (uu, vv) = if uv_world_scale > 1e-4 {
                (cum_len[ri] * uv_world_scale, v_prof * (w.max(h) * 2.0 * uv_world_scale))
            } else {
                (u_path * uv_repeat, v_prof)
            };
            // Normalized U along path [0..uv_repeat] (or real meters when uv_world_scale > 0)
            m.push_vert(p, n_approx, Vec2::new(uu, vv));
        }
    }

    let stride = ring_verts as u32;
    for ri in 0..(total_rings - 1) as u32 {
        for pi in 0..ring_quads as u32 {
            let a = ri * stride + pi;
            m.push_quad(a, a + stride, a + stride + 1, a + 1);
        }
    }

    if !closed_loop && !is_open_strip {
        for &(ring_i, flip) in &[(0usize, true), (n - 1, false)] {
            let tan = if flip { (pts[0] - pts[1]).norm() } else { (pts[n - 1] - pts[n - 2]).norm() };
            let ci = m.push_vert(pts[ring_i], tan, Vec2::new(0.5, 0.5));
            let ring_base = ring_i as u32 * stride;
            let cap_base = m.positions.len() as u32;
            for pi in 0..plen as u32 {
                let p = Vec3::from_arr(m.positions[(ring_base + pi) as usize]);
                let pt2 = prof[pi as usize];
                m.push_vert(p, tan, Vec2::new(pt2.x / w.max(0.01) + 0.5, pt2.y / h.max(0.01) + 0.5));
            }
            for pi in 0..plen as u32 {
                let nxt = (pi + 1) % plen as u32;
                if flip { m.push_tri(ci, cap_base + pi, cap_base + nxt); }
                else { m.push_tri(ci, cap_base + nxt, cap_base + pi); }
            }
        }
    }

    if is_open_strip {
        m.compute_smooth_normals();
    } else {
        super::ensure_outward_winding(&mut m);
        super::bevel::compute_weighted_normals(&mut m, 38.0);
    }
    m
}
