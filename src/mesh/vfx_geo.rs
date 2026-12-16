use crate::math::{quat_from_two_vecs, quat_rotate_vec3, Vec2, Vec3};
use super::Mesh;
use super::primitives::*;
use super::shapes::*;


pub fn make_vfx_quad(w: f32, h: f32) -> Mesh {
    let mut m = Mesh::new();
    let hw = w * 0.5;
    let hh = h * 0.5;
    let n = Vec3::new(0.0, 0.0, 1.0);
    let a = m.push_vert(Vec3::new(-hw, -hh, 0.0), n, Vec2::new(0.0, 0.0));
    let b = m.push_vert(Vec3::new(hw, -hh, 0.0), n, Vec2::new(1.0, 0.0));
    let c = m.push_vert(Vec3::new(hw, hh, 0.0), n, Vec2::new(1.0, 1.0));
    let d = m.push_vert(Vec3::new(-hw, hh, 0.0), n, Vec2::new(0.0, 1.0));
    m.push_quad(a, b, c, d);
    m
}

// Curved tapered 3D sword-slash ribbon mesh (U along arc 0..1, V inner->outer 0..1)
pub fn make_vfx_arc(inner_r: f32, outer_r: f32, sweep_deg: f32, twist_deg: f32, seg: u32) -> Mesh {
    let mut m = Mesh::new();
    let s = seg.max(8) as usize;
    let sweep = sweep_deg.to_radians();
    let twist = twist_deg.to_radians();
    let start = -sweep * 0.5;
    let up = Vec3::new(0.0, 1.0, 0.0);
    for i in 0..=s {
        let u = i as f32 / s as f32;
        let ang = start + u * sweep;
        let (sa, ca) = ang.sin_cos();
        let taper = (u * std::f32::consts::PI).sin().max(0.0).powf(0.45);
        let r0 = inner_r + (outer_r - inner_r) * (1.0 - taper) * 0.35;
        let r1 = outer_r;
        let lift = (u - 0.5) * twist * (outer_r - inner_r) * 0.6;
        m.push_vert(Vec3::new(ca * r0, -lift * 0.35, sa * r0), up, Vec2::new(u, 0.0));
        m.push_vert(Vec3::new(ca * r1, lift, sa * r1), up, Vec2::new(u, 1.0));
    }
    for i in 0..s {
        let base = (i * 2) as u32;
        m.push_quad(base, base + 1, base + 3, base + 2);
    }
    m.compute_smooth_normals();
    m
}

// Energy dome / forcefield hemisphere (open bottom, clean spherical UVs)
pub fn make_vfx_dome(radius: f32, height: f32, seg: u32, rings: u32) -> Mesh {
    let mut m = Mesh::new();
    let s = seg.max(12) as usize;
    let r = rings.max(6) as usize;
    for j in 0..=r {
        let v = j as f32 / r as f32;
        let phi = v * std::f32::consts::FRAC_PI_2;
        let ring_r = radius * phi.cos();
        let y = height * phi.sin();
        for i in 0..=s {
            let u = i as f32 / s as f32;
            let theta = u * std::f32::consts::TAU;
            let (st, ct) = theta.sin_cos();
            let p = Vec3::new(ct * ring_r, y, st * ring_r);
            let n = Vec3::new(ct * phi.cos(), phi.sin(), st * phi.cos()).norm();
            m.push_vert(p, n, Vec2::new(u, v));
        }
    }
    let row = (s + 1) as u32;
    for j in 0..r {
        for i in 0..s {
            let a = j as u32 * row + i as u32;
            let b = a + 1;
            let c = a + row + 1;
            let d = a + row;
            m.push_quad(a, b, c, d);
        }
    }
    m
}

// Hollow open-ended tapered cone/beam/vortex funnel (continuous wrap U, bottom->top V)
pub fn make_vfx_cone(r_bot: f32, r_top: f32, height: f32, seg: u32) -> Mesh {
    let mut m = Mesh::new();
    let s = seg.max(12) as usize;
    let rings = 6usize;
    for j in 0..=rings {
        let v = j as f32 / rings as f32;
        let rad = r_bot + (r_top - r_bot) * v;
        let y = (v - 0.5) * height;
        for i in 0..=s {
            let u = i as f32 / s as f32;
            let theta = u * std::f32::consts::TAU;
            let (st, ct) = theta.sin_cos();
            let n = Vec3::new(ct, (r_bot - r_top) / height.max(0.01), st).norm();
            m.push_vert(Vec3::new(ct * rad, y, st * rad), n, Vec2::new(u, v));
        }
    }
    let row = (s + 1) as u32;
    for j in 0..rings {
        for i in 0..s {
            let a = j as u32 * row + i as u32;
            let b = a + 1;
            let c = a + row + 1;
            let d = a + row;
            m.push_quad(a, b, c, d);
        }
    }
    m
}

// Flat radial disc/ring for ground AoE, magic circles, shockwaves (centered UV 0..1)
pub fn make_vfx_ring(inner_r: f32, outer_r: f32, seg: u32) -> Mesh {
    let mut m = Mesh::new();
    let s = seg.max(3) as usize;
    let up = Vec3::new(0.0, 1.0, 0.0);
    for i in 0..=s {
        let u = i as f32 / s as f32;
        let theta = u * std::f32::consts::TAU;
        let (st, ct) = theta.sin_cos();
        let r0 = inner_r.max(0.0);
        let r1 = outer_r.max(r0 + 0.01);
        let uv0 = Vec2::new(0.5 + ct * (r0 / r1) * 0.5, 0.5 + st * (r0 / r1) * 0.5);
        let uv1 = Vec2::new(0.5 + ct * 0.5, 0.5 + st * 0.5);
        m.push_vert(Vec3::new(ct * r0, 0.0, st * r0), up, uv0);
        m.push_vert(Vec3::new(ct * r1, 0.0, st * r1), up, uv1);
    }
    for i in 0..s {
        let base = (i * 2) as u32;
        m.push_quad(base, base + 1, base + 3, base + 2);
    }
    m
}

/// Seamless closed VFX energy sphere / distortion shell (clean spherical UV 0..1)
pub fn make_vfx_sphere(radius: f32, seg: u32, rings: u32) -> Mesh {
    make_sphere(radius.max(0.05), seg.clamp(12, 48), rings.clamp(8, 32))
}

/// Dynamic tapered 3D motion ribbon swept along a sequence of world-space trail points
pub fn make_vfx_ribbon(pts: &[Vec3], width: f32, twist_deg: f32) -> Mesh {
    let mut m = Mesh::new();
    if pts.len() < 2 {
        return make_vfx_arc(0.4, 1.2, 160.0, twist_deg, 24);
    }
    let n = pts.len();
    let half_w = width.max(0.02) * 0.5;
    let twist = twist_deg.to_radians();
    // Parallel-transport (Bishop) frame propagation eliminates vertical pinch/flip singularities
    let raw_t0 = pts[1] - pts[0];
    let mut prev_t = if raw_t0.len_sq() > 1e-8 { raw_t0.norm() } else { Vec3::new(0.0, 0.0, 1.0) };
    let init_ref = if prev_t.y.abs() < 0.92 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let mut base_side = prev_t.cross(init_ref).norm();

    for i in 0..n {
        let u = i as f32 / (n - 1) as f32;
        let raw_t = if i == 0 {
            pts[1] - pts[0]
        } else if i + 1 == n {
            pts[n - 1] - pts[n - 2]
        } else {
            pts[i + 1] - pts[i - 1]
        };
        let tangent = if raw_t.len_sq() > 1e-8 { raw_t.norm() } else { prev_t };
        if i > 0 {
            if prev_t.cross(tangent).len_sq() > 1e-10 {
                let dq = quat_from_two_vecs(prev_t, tangent);
                base_side = quat_rotate_vec3(dq, base_side);
            }
            base_side = base_side - tangent * base_side.dot(tangent);
            base_side = if base_side.len_sq() > 1e-8 {
                base_side.norm()
            } else {
                let fb = if tangent.y.abs() < 0.92 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
                tangent.cross(fb).norm()
            };
            prev_t = tangent;
        }
        let base_normal = base_side.cross(tangent).norm();
        let (side, normal) = if twist.abs() > 1e-4 {
            let (st, ct) = ((u - 0.5) * twist).sin_cos();
            (base_side * ct + base_normal * st, base_normal * ct - base_side * st)
        } else {
            (base_side, base_normal)
        };
        // Taper tail smoothly to 0 and keep head crisp
        let taper = (u.powf(0.55) * (1.0 - (u - 0.96).max(0.0) * 12.0)).clamp(0.06, 1.0);
        let w = half_w * taper;
        m.push_vert(pts[i] - side * w, normal, Vec2::new(u, 0.0));
        m.push_vert(pts[i] + side * w, normal, Vec2::new(u, 1.0));
    }
    for i in 0..(n - 1) {
        let b = (i * 2) as u32;
        m.push_quad(b, b + 1, b + 3, b + 2);
    }
    m.compute_smooth_normals();
    m
}

/// Animated procedural normal displacement for pulsing energy shells, portals, and beams
pub fn displace_vfx_mesh_at_time(mesh: &mut Mesh, t: f32, amp: f32, freq: f32) {
    if amp.abs() <= 1e-5 || mesh.positions.is_empty() {
        return;
    }
    let f = freq.max(0.5);
    for (p, n) in mesh.positions.iter_mut().zip(mesh.normals.iter()) {
        let w1 = (p[0] * f + t * 4.2).sin() * (p[1] * f * 1.15 - t * 3.6).cos();
        let w2 = (p[2] * f * 1.3 + t * 5.1).sin();
        let d = (w1 * 0.65 + w2 * 0.35) * amp;
        p[0] += n[0] * d;
        p[1] += n[1] * d;
        p[2] += n[2] * d;
    }
    mesh.compute_smooth_normals();
}

pub fn create_primitive(kind: &str, params: &[String]) -> Mesh {
    match kind.to_lowercase().as_str() {
        "box" | "cube" => {
            let w = param_f(params, 0, 1.0);
            let h = param_f(params, 1, w);
            let d = param_f(params, 2, w);
            let seg = param_u(params, 3, 1, 1, 16);
            make_box(w, h, d, seg)
        }
        "rbox" | "bbox" => {
            let pos: Vec<&String> = params.iter().filter(|p| !p.contains('=')).collect();
            let mut w = pos.first().and_then(|s| s.parse::<f32>().ok()).unwrap_or(1.0);
            let mut h = pos.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(w);
            let mut d = pos.get(2).and_then(|s| s.parse::<f32>().ok()).unwrap_or(w);
            let mut bev_opt: Option<f32> = pos.get(3).and_then(|s| s.parse::<f32>().ok());
            let mut seg = pos.get(4).and_then(|s| s.parse::<u32>().ok()).unwrap_or(3).clamp(1, 6);
            let mut chamfer = false;
            for p in params {
                if let Some((k, v)) = p.split_once('=') {
                    match k.to_ascii_lowercase().as_str() {
                        "w" | "width" => if let Ok(x) = v.parse() { w = x; },
                        "h" | "height" => if let Ok(x) = v.parse() { h = x; },
                        "d" | "depth" => if let Ok(x) = v.parse() { d = x; },
                        "bev" | "bevel" | "rad" => if let Ok(x) = v.parse() { bev_opt = Some(x); },
                        "seg" | "segs" => if let Ok(x) = v.parse::<u32>() { seg = x.clamp(1, 6); },
                        "chamfer" | "cham" => {
                            chamfer = v != "0" && !v.eq_ignore_ascii_case("false");
                            if let Ok(x) = v.parse::<f32>() {
                                if x > 0.0 && x != 1.0 {
                                    bev_opt = Some(x);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            let min_dim = w.abs().min(h.abs()).min(d.abs()).max(0.0005);
            let bev = bev_opt.unwrap_or(min_dim * 0.12).min(min_dim * 0.25);
            if chamfer || seg <= 1 {
                make_chamfered_box(w, h, d, bev)
            } else {
                make_rounded_box(w, h, d, bev, seg)
            }
        }
        "rcyl" | "bcyl" => {
            let (mut rt, mut rb, mut h, mut bev, mut seg) = (0.5f32, 0.5f32, 1.0f32, -1.0f32, 28u32);
            let pos: Vec<&String> = params.iter().filter(|p| !p.contains('=')).collect();
            match pos.len() {
                0 => {}
                1 => { rt = pos[0].parse().unwrap_or(0.5); rb = rt; }
                2 => {
                    // 2 positional params: radius, height (real height!)
                    rt = pos[0].parse().unwrap_or(0.5);
                    rb = rt;
                    h = pos[1].parse().unwrap_or(1.0);
                }
                _ => {
                    rt = pos[0].parse().unwrap_or(0.5);
                    rb = pos[1].parse().unwrap_or(rt);
                    h = pos[2].parse().unwrap_or(1.0);
                    if let Some(p3) = pos.get(3) { bev = p3.parse().unwrap_or(-1.0); }
                    if let Some(p4) = pos.get(4) { seg = p4.parse::<u32>().unwrap_or(28).clamp(8, 64); }
                }
            }
            for p in params {
                if let Some((k, v)) = p.split_once('=') {
                    match k.to_lowercase().as_str() {
                        "r" | "rad" | "radius" => if let Ok(x) = v.parse() { rt = x; rb = x; },
                        "rt" | "r_top" | "top" => if let Ok(x) = v.parse() { rt = x; },
                        "rb" | "r_bot" | "bot" => if let Ok(x) = v.parse() { rb = x; },
                        "h" | "height" => if let Ok(x) = v.parse() { h = x; },
                        "bev" | "bevel" => if let Ok(x) = v.parse() { bev = x; },
                        "seg" | "segs" => if let Ok(x) = v.parse::<u32>() { seg = x.clamp(8, 64); },
                        _ => {}
                    }
                }
            }
            if bev < 0.0 { bev = rt.min(rb).min(h) * 0.1; }
            make_rounded_cylinder(rt, rb, h, bev, seg)
        }
        "spring" | "helix" => {
            make_spring(param_f(params, 0, 0.5), param_f(params, 1, 0.08), param_f(params, 2, 4.0), param_f(params, 3, 1.6))
        }
        "loft" => {
            let mut spec = "";
            let mut subdiv_z = 4u32;
            let mut sharp_corners = false;
            let mut pos_idx = 0usize;
            for p in params {
                if let Some((k, v)) = p.split_once('=') {
                    match k.to_lowercase().as_str() {
                        "sharp_corners" | "sharp" | "hard_corners" => {
                            sharp_corners = v != "0" && !v.eq_ignore_ascii_case("false");
                        }
                        "corners" => {
                            sharp_corners = v.eq_ignore_ascii_case("sharp") || v.eq_ignore_ascii_case("hard");
                        }
                        "subdiv" | "subdiv_z" | "subdivz" | "steps" => {
                            if let Ok(x) = v.parse::<u32>() { subdiv_z = x.clamp(1, 8); }
                        }
                        _ => {}
                    }
                } else {
                    if pos_idx == 0 {
                        spec = p.as_str();
                    } else if pos_idx == 1 {
                        if let Ok(x) = p.parse::<u32>() { subdiv_z = x.clamp(1, 8); }
                    }
                    pos_idx += 1;
                }
            }
            make_loft(spec, subdiv_z, sharp_corners)
        }
        "sdf" | "sculpt" | "meta" => {
            crate::sdf::build_sdf_mesh(params.first().map(|s| s.as_str()).unwrap_or(""), param_u(params, 1, 44, 16, 128))
        }
        "sweep" | "profile_sweep" => {
            super::sweep::make_profile_sweep(params)
        }
        "tube_path" | "tubepath" => {
            super::tube_hull::make_tube_path(params)
        }
        "loft_hull" | "lofthull" | "hull" | "boat_hull" | "boathull" => {
            super::tube_hull::make_loft_hull(params)
        }
        "truss_beam" | "truss" => {
            super::truss::make_truss_beam(params)
        }
        "sphere" | "ball" => {
            let pos: Vec<&String> = params.iter().filter(|p| !p.contains('=')).collect();
            let mut r = pos.first().and_then(|s| s.parse().ok()).unwrap_or(0.5);
            let mut seg = pos.get(1).and_then(|s| s.parse::<u32>().ok()).unwrap_or(24).clamp(6, 48);
            let mut rings = pos.get(2).and_then(|s| s.parse::<u32>().ok()).unwrap_or(16).clamp(4, 32);
            for p in params {
                if let Some((k, v)) = p.split_once('=') {
                    match k.to_lowercase().as_str() {
                        "r" | "rad" | "radius" => if let Ok(x) = v.parse() { r = x; },
                        "seg" | "segs" => if let Ok(x) = v.parse::<u32>() { seg = x.clamp(6, 48); },
                        "rings" => if let Ok(x) = v.parse::<u32>() { rings = x.clamp(4, 32); },
                        _ => {}
                    }
                }
            }
            make_sphere(r, seg, rings)
        }
        "cyl" | "cylinder" => {
            let (mut rt, mut rb, mut h, mut seg, mut hseg) = (0.5f32, 0.5f32, 1.0f32, 20u32, 1u32);
            let pos: Vec<&String> = params.iter().filter(|p| !p.contains('=')).collect();
            match pos.len() {
                0 => {}
                1 => { rt = pos[0].parse().unwrap_or(0.5); rb = rt; }
                2 => {
                    // 2 positional params: radius, height (real height!)
                    rt = pos[0].parse().unwrap_or(0.5);
                    rb = rt;
                    h = pos[1].parse().unwrap_or(1.0);
                }
                _ => {
                    rt = pos[0].parse().unwrap_or(0.5);
                    rb = pos[1].parse().unwrap_or(rt);
                    h = pos[2].parse().unwrap_or(1.0);
                    if let Some(p3) = pos.get(3) { seg = p3.parse::<u32>().unwrap_or(20).clamp(3, 48); }
                    if let Some(p4) = pos.get(4) { hseg = p4.parse::<u32>().unwrap_or(1).clamp(1, 16); }
                }
            }
            for p in params {
                if let Some((k, v)) = p.split_once('=') {
                    match k.to_lowercase().as_str() {
                        "r" | "rad" | "radius" => if let Ok(x) = v.parse() { rt = x; rb = x; },
                        "rt" | "r_top" | "top" => if let Ok(x) = v.parse() { rt = x; },
                        "rb" | "r_bot" | "bot" => if let Ok(x) = v.parse() { rb = x; },
                        "h" | "height" => if let Ok(x) = v.parse() { h = x; },
                        "seg" | "segs" => if let Ok(x) = v.parse::<u32>() { seg = x.clamp(3, 48); },
                        "hseg" | "hsegs" => if let Ok(x) = v.parse::<u32>() { hseg = x.clamp(1, 16); },
                        _ => {}
                    }
                }
            }
            make_cylinder(rt, rb, h, seg, hseg)
        }
        "cone" => {
            let pos: Vec<&String> = params.iter().filter(|p| !p.contains('=')).collect();
            let mut rb = pos.first().and_then(|s| s.parse().ok()).unwrap_or(0.5);
            let mut h = pos.get(1).and_then(|s| s.parse().ok()).unwrap_or(1.0);
            let mut seg = pos.get(2).and_then(|s| s.parse::<u32>().ok()).unwrap_or(20).clamp(3, 48);
            for p in params {
                if let Some((k, v)) = p.split_once('=') {
                    match k.to_lowercase().as_str() {
                        "r" | "rad" | "radius" | "rb" => if let Ok(x) = v.parse() { rb = x; },
                        "h" | "height" => if let Ok(x) = v.parse() { h = x; },
                        "seg" | "segs" => if let Ok(x) = v.parse::<u32>() { seg = x.clamp(3, 48); },
                        _ => {}
                    }
                }
            }
            make_cylinder(0.0, rb, h, seg, 1)
        }
        "pyramid" => {
            let mut m = make_cylinder(0.0, param_f(params, 0, 0.6), param_f(params, 1, 1.0), param_u(params, 2, 4, 3, 16), 1);
            m.make_flat();
            m
        }
        "torus" | "donut" => {
            let mut major = param_f(params, 0, 0.6);
            let mut minor = param_f(params, 1, 0.2);
            let mut tube_seg = param_u(params, 2, 14, 6, 32);
            let mut ring_seg = param_u(params, 3, 28, 8, 96);
            for p in params {
                if let Some((k, v)) = p.split_once('=') {
                    match k {
                        "R" | "major" | "rad" | "radius" => if let Ok(x) = v.parse::<f32>() { major = x.max(0.02); },
                        "r" | "minor" | "tube_r" => if let Ok(x) = v.parse::<f32>() { minor = x.max(0.002); },
                        "seg" | "segs" | "ring_seg" | "major_seg" => if let Ok(x) = v.parse::<u32>() { ring_seg = x.clamp(8, 96); },
                        "tube" | "tube_seg" | "minor_seg" => if let Ok(x) = v.parse::<u32>() { tube_seg = x.clamp(6, 32); },
                        _ => {}
                    }
                }
            }
            make_torus(major, minor, tube_seg, ring_seg)
        }
        "knot" => make_torus_knot(param_f(params, 0, 0.6), param_f(params, 1, 0.16), param_f(params, 2, 2.0), param_f(params, 3, 3.0)),
        "plane" | "floor" => {
            let w = param_f(params, 0, 4.0);
            let ws = param_u(params, 2, 1, 1, 48);
            make_plane(w, param_f(params, 1, w), ws, param_u(params, 3, ws, 1, 48))
        }
        "capsule" => make_capsule(param_f(params, 0, 0.35), param_f(params, 1, 0.8), param_u(params, 2, 18, 6, 36)),
        "ico" => make_icosahedron(param_f(params, 0, 0.6), param_u(params, 1, 1, 0, 3)),
        "dodeca" => {
            let mut m = make_icosahedron(param_f(params, 0, 0.6), 0);
            m.make_flat();
            m
        }
        "ring" => make_ring(param_f(params, 0, 0.3), param_f(params, 1, 0.6), param_u(params, 2, 24, 6, 48)),
        "lathe" => make_lathe(&parse_points_2d(params.first().map(|s| s.as_str()).unwrap_or("")), param_u(params, 1, 24, 6, 48)),
        "extrude" | "extrude2d" => {
            let outer = super::cad_prims::parse_2d_loop(params.first().map(|s| s.as_str()).unwrap_or(""));
            let mut depth = param_f(params, 1, 0.4);
            let mut bevel = 0.0f32;
            let mut holes: Vec<Vec<Vec2>> = Vec::new();
            for p in params.iter().skip(1) {
                if let Some((k, v)) = p.split_once('=') {
                    match k.to_ascii_lowercase().as_str() {
                        "holes" | "hole" => {
                            for hloop in v.split('|').filter(|s| !s.trim().is_empty()) {
                                let pts = super::cad_prims::parse_2d_loop(hloop);
                                if pts.len() >= 3 {
                                    holes.push(pts);
                                }
                            }
                        }
                        "depth" | "d" | "h" | "thick" => {
                            if let Ok(x) = v.parse::<f32>() { depth = x; }
                        }
                        "bevel" | "bev" | "chamfer" => {
                            if let Ok(x) = v.parse::<f32>() { bevel = x.max(0.0); }
                        }
                        _ => {}
                    }
                }
            }
            if bevel > 1e-6 {
                super::cad_prims::make_extrude2d_holes_beveled(&outer, &holes, depth, bevel)
            } else if kind.eq_ignore_ascii_case("extrude2d") || !holes.is_empty() {
                super::cad_prims::make_extrude2d_holes(&outer, &holes, depth)
            } else {
                make_extrude(&outer, depth)
            }
        }
        "pipe" => {
            let kv = |keys: &[&str], pos_idx: usize, def: f32| -> f32 {
                for tok in params {
                    if let Some((k, v)) = tok.split_once('=') {
                        let kl = k.to_ascii_lowercase();
                        if keys.iter().any(|&w| kl == w) {
                            if let Ok(x) = v.parse::<f32>() { return x; }
                        }
                    }
                }
                param_f(params, pos_idx, def)
            };
            let ro = kv(&["ro", "r_out", "outer", "r"], 0, 0.5);
            let ri = kv(&["ri", "r_in", "inner"], 1, (ro * 0.7).max(0.005));
            let h = kv(&["h", "height", "len"], 2, 1.0);
            let seg = (kv(&["seg", "segs", "sides"], 3, 32.0).round() as u32).clamp(6, 128);
            super::cad_prims::make_pipe(ro, ri, h, seg)
        }
        "arc_tube" | "arctube" => super::cad_prims::make_arc_tube(
            param_f(params, 0, 0.4),
            param_f(params, 1, 0.4),
            param_f(params, 2, -90.0),
            param_f(params, 3, 90.0),
            param_f(params, 4, 0.08),
            param_u(params, 5, 24, 6, 96),
            param_u(params, 6, 14, 6, 48),
        ),
        "plate" | "curved_plate" | "shell_plate" => super::curved_prims::make_curved_plate(params),
        "drape" | "cloth_panel" | "banner" => super::curved_prims::make_drape_cloth(params),
        "thread" | "screw" => super::cad_prims::make_thread(
            param_f(params, 0, 0.3),
            param_f(params, 1, 0.38),
            param_f(params, 2, 0.16),
            param_f(params, 3, 6.0),
            param_u(params, 4, 28, 12, 72),
        ),
        "text3d" | "vtext" => super::cad_prims::make_vector_text3d(
            params.first().map(|s| s.as_str()).unwrap_or("MESHFORGE"),
            param_f(params, 1, 0.5),
            param_f(params, 2, 0.12),
        ),
        "tube" => {
            let raw = parse_points_3d(params.first().map(|s| s.as_str()).unwrap_or(""));
            let smooth = resample_catmull(&raw, 6, false);
            make_tube_from_points(&smooth, param_f(params, 1, 0.1), param_u(params, 2, 14, 4, 24), false)
        }
        "spline" | "taper_tube" => {
            make_tapered_spline(params.first().map(|s| s.as_str()).unwrap_or(""), param_u(params, 1, 12, 6, 28))
        }
        "terrain" => make_terrain(
            param_f(params, 0, 8.0), param_f(params, 1, param_f(params, 0, 8.0)),
            param_f(params, 2, 1.2), param_f(params, 3, 0.45), param_u(params, 4, 32, 4, 64), param_f(params, 5, 1.0) as i32
        ),
        "gear" => make_gear_from_params(params),
        "arch" => make_arch(param_f(params, 0, 2.0), param_f(params, 1, 2.4), param_f(params, 2, 0.5), param_f(params, 3, 0.35)),
        "stairs" => make_stairs(param_u(params, 0, 8, 2, 32), param_f(params, 1, 1.4), param_f(params, 2, 2.0), param_f(params, 3, 2.4)),
        "text" => make_text3d(params.first().map(|s| s.as_str()).unwrap_or("MESHFORGE"), param_f(params, 1, 0.25), param_f(params, 2, 1.0)),
        "vfx_quad" | "billboard" | "quad" => make_vfx_quad(param_f(params, 0, 1.6), param_f(params, 1, param_f(params, 0, 1.6))),
        "empty" | "pivot" | "group" => Mesh::new(),
        "vfx_arc" | "slash" => {
            let pos: Vec<&String> = params.iter().filter(|p| !p.contains('=')).collect();
            let mut inner_r = pos.first().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.65);
            let mut outer_r = pos.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(1.65);
            let mut sweep = pos.get(2).and_then(|s| s.parse::<f32>().ok()).unwrap_or(210.0);
            let mut twist = pos.get(3).and_then(|s| s.parse::<f32>().ok()).unwrap_or(25.0);
            let mut seg = pos.get(4).and_then(|s| s.parse::<u32>().ok()).unwrap_or(32).clamp(8, 64);
            let mut r_opt: Option<f32> = None;
            let mut w_opt: Option<f32> = None;
            let mut r0_set = false;
            let mut r1_set = false;
            for p in params {
                if let Some((k, v)) = p.split_once('=') {
                    match k.to_lowercase().as_str() {
                        "r" | "rad" | "radius" => if let Ok(x) = v.parse::<f32>() { r_opt = Some(x.max(0.05)); },
                        "r0" | "inner" | "inner_r" => if let Ok(x) = v.parse::<f32>() { inner_r = x.max(0.0); r0_set = true; },
                        "r1" | "outer" | "outer_r" => if let Ok(x) = v.parse::<f32>() { outer_r = x.max(0.05); r1_set = true; },
                        "w" | "width" => if let Ok(x) = v.parse::<f32>() { w_opt = Some(x.max(0.02)); },
                        "sweep" | "arc" | "angle" => if let Ok(x) = v.parse::<f32>() { sweep = x.clamp(15.0, 355.0); },
                        "twist" => if let Ok(x) = v.parse::<f32>() { twist = x; },
                        "seg" | "segs" => if let Ok(x) = v.parse::<u32>() { seg = x.clamp(8, 64); },
                        _ => {}
                    }
                }
            }
            if let Some(r) = r_opt {
                let w = w_opt.unwrap_or((r * 0.45).max(0.08));
                if !r1_set { outer_r = r; }
                if !r0_set { inner_r = (outer_r - w).max(0.02); }
            } else if let Some(w) = w_opt {
                if r0_set && !r1_set { outer_r = inner_r + w; }
                else if !r0_set { inner_r = (outer_r - w).max(0.02); }
            }
            make_vfx_arc(inner_r, outer_r.max(inner_r + 0.02), sweep, twist, seg)
        }
        "vfx_dome" | "dome" => make_vfx_dome(param_f(params, 0, 1.2), param_f(params, 1, param_f(params, 0, 1.2)), param_u(params, 2, 28, 12, 48), param_u(params, 3, 14, 6, 24)),
        "vfx_cone" | "beam" => make_vfx_cone(param_f(params, 0, 0.45), param_f(params, 1, 1.1), param_f(params, 2, 2.2), param_u(params, 3, 28, 12, 48)),
        "vfx_ring" | "disc" => make_vfx_ring(param_f(params, 0, 0.0), param_f(params, 1, 1.6), param_u(params, 2, 36, 3, 64)),
        "vfx_sigil" | "sigil" | "magic_circle" => super::vfx_sigil::make_vfx_sigil(params),
        "vfx_blossom" | "blossom" | "vfx_petal" | "petal" => super::vfx_blossom::make_vfx_blossom(params),
        "vfx_flares" | "vfx_spikes" | "vfx_crown" => super::vfx_flares::make_vfx_flares(params),
        "vfx_cloud" | "vfx_smoke_cloud" | "vfx_plume" => super::vfx_cinematic::make_vfx_cloud(params),
        "vfx_impact_lines" | "vfx_speedlines" | "impact_lines" => super::vfx_cinematic::make_vfx_impact_lines(params),
        "vfx_sphere" | "vfx_shell" | "orb" => make_vfx_sphere(param_f(params, 0, 0.85), param_u(params, 1, 24, 12, 48), param_u(params, 2, 16, 8, 32)),
        "hair_lock" | "hair" | "hair_strand" => super::anime_geo::make_hair_lock(params),
        "hair_crown" | "hair_cluster" => super::organic_sheets::make_hair_crown(params),
        "membrane" | "wing_sheet" | "cape_sheet" => super::organic_sheets::make_membrane(params),
        "ribbon_curve" => super::anime_geo::make_ribbon_curve(params),
        "chain_links" | "chain_spline" => super::chain::make_chain(params),
        "vfx_beam" => super::roblox_vfx_geo::make_vfx_beam(params, 0.0),
        "vfx_trail" => super::roblox_vfx_geo::make_vfx_trail_helix(params, 0.0),
        "vfx_lightning" => super::roblox_vfx_geo::make_vfx_lightning(params, 0.0),
        "vfx_orb" => super::roblox_vfx_geo::make_vfx_orb(params),
        "vfx_burst" => super::roblox_vfx_geo::make_vfx_burst(params, 0.15),
        "vfx_mesh_slash" => super::vfx_aaa_geo::make_vfx_mesh_slash(params, 0.0),
        "vfx_vortex_cone" => super::vfx_aaa_geo::make_vfx_vortex_cone(params, 0.0),
        "vfx_pillar" => super::vfx_aaa_geo::make_vfx_pillar(params, 0.0),
        "vfx_mesh" => super::vfx_aaa_geo::make_vfx_mesh(params, 0.0),
        "vfx_vox_orb" => super::vfx_vox_geo::make_vfx_vox_orb(params),
        "vfx_vox_spiral" => super::vfx_vox_geo::make_vfx_vox_spiral(params),
        "vfx_vox_plume" => super::vfx_vox_geo::make_vfx_vox_plume(params),
        "vfx_vox_debris" => super::vfx_vox_geo::make_vfx_vox_debris(params),
        "vfx_tendril" | "vfx_black_flash" => super::vfx_black_flash::make_vfx_black_flash(params),
        "vfx_ground_veins" | "vfx_crimson_pools" => super::vfx_black_flash::make_vfx_crimson_pools(params),
        "anime_head" => super::voxel_hero::make_anime_head(params),
        "blade" | "katana_blade" | "sword_blade" => super::weapon_kit::make_blade(params),
        "wrap_handle" | "tsuka_wrap" => super::weapon_kit::make_wrap_handle(params),
        "wing_kit" | "wings" => super::character_kit::make_wing_kit(params),
        "garment" | "haori" | "kimono" | "sleeve" | "hakama" => super::character_kit::make_garment(kind, params),
        "hand_l" => super::character_kit::make_stylized_hand("l", params),
        "hand_r" => super::character_kit::make_stylized_hand("r", params),
        "hand" => super::character_kit::make_stylized_hand("l", params),
        "vox_hair" => super::voxel_hero::make_vox_hair(params),
        "vox_pagoda" | "vox_shrine" => super::voxel_hero::make_vox_pagoda(params),
        "lego_leaf" | "brick_leaf" => super::lego_forge::make_lego_leaf(params),
        "lego_floor" | "brick_floor" => super::lego_forge::make_lego_floor(params),
        "vfx_debris" => super::vfx_aaa_geo::make_vfx_debris(params, 0.25, 0.0),
        "vfx_ground_crack" => super::vfx_aaa_geo::make_vfx_ground_crack(params, 0.25, 0.0),
        "vfx_ribbon" | "ribbon" => {
            let pts = parse_points_3d(params.first().map(|s| s.as_str()).unwrap_or(""));
            if pts.len() >= 2 {
                let smooth = resample_catmull(&pts, 5, false);
                make_vfx_ribbon(&smooth, param_f(params, 1, 0.45), param_f(params, 2, 18.0))
            } else {
                make_vfx_arc(0.55, 1.45, 195.0, param_f(params, 2, 20.0), 28)
            }
        }
        _ => make_box(1.0, 1.0, 1.0, 1),
    }
}
