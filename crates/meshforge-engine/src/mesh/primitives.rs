use std::f32::consts::{PI, TAU};
use crate::math::{lerp_f32, Vec2, Vec3};
use super::Mesh;
use super::shapes::make_tube_from_points;


pub(super) fn hash3(x: i32, y: i32, z: i32, seed: i32) -> f32 {
    let mut n = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263))
        .wrapping_add(z.wrapping_mul(2_147_483_647))
        .wrapping_add(seed.wrapping_mul(1_442_695_041)) as u32;
    n ^= n >> 13;
    n = n.wrapping_mul(1_274_126_177);
    n ^= n >> 16;
    n as f32 / u32::MAX as f32
}

pub(super) fn fade(t: f32) -> f32 { t * t * t * (t * (t * 6.0 - 15.0) + 10.0) }

pub(super) fn noise3(x: f32, y: f32, z: f32, seed: i32) -> f32 {
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let z0 = z.floor() as i32;
    let fx = fade(x - x0 as f32);
    let fy = fade(y - y0 as f32);
    let fz = fade(z - z0 as f32);
    let c000 = hash3(x0, y0, z0, seed);
    let c100 = hash3(x0 + 1, y0, z0, seed);
    let c010 = hash3(x0, y0 + 1, z0, seed);
    let c110 = hash3(x0 + 1, y0 + 1, z0, seed);
    let c001 = hash3(x0, y0, z0 + 1, seed);
    let c101 = hash3(x0 + 1, y0, z0 + 1, seed);
    let c011 = hash3(x0, y0 + 1, z0 + 1, seed);
    let c111 = hash3(x0 + 1, y0 + 1, z0 + 1, seed);
    let x00 = lerp_f32(c000, c100, fx);
    let x10 = lerp_f32(c010, c110, fx);
    let x01 = lerp_f32(c001, c101, fx);
    let x11 = lerp_f32(c011, c111, fx);
    lerp_f32(lerp_f32(x00, x10, fy), lerp_f32(x01, x11, fy), fz) * 2.0 - 1.0
}

pub(super) fn fbm3(x: f32, y: f32, z: f32, seed: i32) -> f32 {
    noise3(x, y, z, seed) * 0.55
        + noise3(x * 2.03, y * 2.03, z * 2.03, seed + 19) * 0.30
        + noise3(x * 4.07, y * 4.07, z * 4.07, seed + 47) * 0.15
}

pub(super) fn param_f(params: &[String], idx: usize, def: f32) -> f32 {
    params.get(idx).and_then(|s| s.parse::<f32>().ok()).unwrap_or(def)
}

pub(super) fn param_u(params: &[String], idx: usize, def: u32, min: u32, max: u32) -> u32 {
    params
        .get(idx)
        .and_then(|s| s.parse::<f32>().ok())
        .map(|v| (v.round() as u32).clamp(min, max))
        .unwrap_or(def)
}

pub fn make_box(w: f32, h: f32, d: f32, seg: u32) -> Mesh {
    let mut m = Mesh::new();
    let (hw, hh, hd) = (w * 0.5, h * 0.5, d * 0.5);
    let faces = [
        (Vec3::new(-hw, -hh, hd), Vec3::new(w, 0.0, 0.0), Vec3::new(0.0, h, 0.0), Vec3::new(0.0, 0.0, 1.0)),
        (Vec3::new(hw, -hh, -hd), Vec3::new(-w, 0.0, 0.0), Vec3::new(0.0, h, 0.0), Vec3::new(0.0, 0.0, -1.0)),
        (Vec3::new(hw, -hh, hd), Vec3::new(0.0, 0.0, -d), Vec3::new(0.0, h, 0.0), Vec3::new(1.0, 0.0, 0.0)),
        (Vec3::new(-hw, -hh, -hd), Vec3::new(0.0, 0.0, d), Vec3::new(0.0, h, 0.0), Vec3::new(-1.0, 0.0, 0.0)),
        (Vec3::new(-hw, hh, hd), Vec3::new(w, 0.0, 0.0), Vec3::new(0.0, 0.0, -d), Vec3::new(0.0, 1.0, 0.0)),
        (Vec3::new(-hw, -hh, -hd), Vec3::new(w, 0.0, 0.0), Vec3::new(0.0, 0.0, d), Vec3::new(0.0, -1.0, 0.0)),
    ];
    for (orig, du, dv, n) in faces {
        let base = m.positions.len() as u32;
        for iy in 0..=seg {
            let v = iy as f32 / seg as f32;
            for ix in 0..=seg {
                let u = ix as f32 / seg as f32;
                m.push_vert(orig + du * u + dv * v, n, Vec2::new(u, v));
            }
        }
        let stride = seg + 1;
        for iy in 0..seg {
            for ix in 0..seg {
                let a = base + iy * stride + ix;
                m.push_quad(a, a + 1, a + stride + 1, a + stride);
            }
        }
    }
    m
}

pub(super) fn make_sphere(r: f32, ws: u32, hs: u32) -> Mesh {
    let mut m = Mesh::new();
    for iy in 0..=hs {
        let v = iy as f32 / hs as f32;
        let phi = v * PI;
        for ix in 0..=ws {
            let u = ix as f32 / ws as f32;
            let theta = u * TAU;
            let n = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
            m.push_vert(n * r, n, Vec2::new(u, 1.0 - v));
        }
    }
    let stride = ws + 1;
    for iy in 0..hs {
        for ix in 0..ws {
            let a = iy * stride + ix;
            let b = a + stride;
            let c = b + 1;
            let d = a + 1;
            if iy != 0 { m.push_tri(a, d, b); }
            if iy != hs - 1 { m.push_tri(b, d, c); }
        }
    }
    m
}

pub(super) fn make_cylinder(rt: f32, rb: f32, h: f32, seg: u32, hseg: u32) -> Mesh {
    let mut m = Mesh::new();
    let hh = h * 0.5;
    let slope = (rb - rt) / h.max(1e-5);
    let base = m.positions.len() as u32;
    for iy in 0..=hseg {
        let v = iy as f32 / hseg as f32;
        let y = -hh + v * h;
        let rad = lerp_f32(rb, rt, v);
        for ix in 0..=seg {
            let u = ix as f32 / seg as f32;
            let (s, c) = (u * TAU).sin_cos();
            m.push_vert(Vec3::new(c * rad, y, s * rad), Vec3::new(c, slope, s).norm(), Vec2::new(u, v));
        }
    }
    let stride = seg + 1;
    for iy in 0..hseg {
        let r0 = lerp_f32(rb, rt, iy as f32 / hseg as f32);
        let r1 = lerp_f32(rb, rt, (iy + 1) as f32 / hseg as f32);
        for ix in 0..seg {
            let a = base + iy * stride + ix;
            if r1 <= 1e-5 {
                m.push_tri(a, a + stride, a + 1);
            } else if r0 <= 1e-5 {
                m.push_tri(a, a + stride, a + stride + 1);
            } else {
                m.push_quad(a, a + stride, a + stride + 1, a + 1);
            }
        }
    }
    if rt > 1e-5 {
        let n = Vec3::new(0.0, 1.0, 0.0);
        let center = m.push_vert(Vec3::new(0.0, hh, 0.0), n, Vec2::new(0.5, 0.5));
        let start = m.positions.len() as u32;
        for ix in 0..=seg {
            let (s, c) = ((ix as f32 / seg as f32) * TAU).sin_cos();
            m.push_vert(Vec3::new(c * rt, hh, s * rt), n, Vec2::new(c * 0.5 + 0.5, s * 0.5 + 0.5));
        }
        for ix in 0..seg { m.push_tri(center, start + ix + 1, start + ix); }
    }
    if rb > 1e-5 {
        let n = Vec3::new(0.0, -1.0, 0.0);
        let center = m.push_vert(Vec3::new(0.0, -hh, 0.0), n, Vec2::new(0.5, 0.5));
        let start = m.positions.len() as u32;
        for ix in 0..=seg {
            let (s, c) = ((ix as f32 / seg as f32) * TAU).sin_cos();
            m.push_vert(Vec3::new(c * rb, -hh, s * rb), n, Vec2::new(c * 0.5 + 0.5, s * 0.5 + 0.5));
        }
        for ix in 0..seg { m.push_tri(center, start + ix, start + ix + 1); }
    }
    m
}

pub(super) fn make_torus(r: f32, tube: f32, rseg: u32, tseg: u32) -> Mesh {
    let mut m = Mesh::new();
    for j in 0..=rseg {
        let v = j as f32 / rseg as f32;
        let (sp, cp) = (v * TAU).sin_cos();
        for i in 0..=tseg {
            let u = i as f32 / tseg as f32;
            let (st, ct) = (u * TAU).sin_cos();
            let rad = r + tube * cp;
            let p = Vec3::new(rad * ct, tube * sp, rad * st);
            let center = Vec3::new(r * ct, 0.0, r * st);
            m.push_vert(p, (p - center).norm(), Vec2::new(u, v));
        }
    }
    let stride = tseg + 1;
    for j in 0..rseg {
        for i in 0..tseg {
            let a = j * stride + i;
            m.push_quad(a, a + stride, a + stride + 1, a + 1);
        }
    }
    m
}

pub(super) fn make_torus_knot(r: f32, tube: f32, p_val: f32, q_val: f32) -> Mesh {
    let segs = 96u32;
    let mut pts = Vec::with_capacity(segs as usize);
    for i in 0..segs {
        let t = (i as f32 / segs as f32) * TAU;
        let rad = r * (0.65 + 0.35 * (q_val * t).cos());
        pts.push(Vec3::new(rad * (p_val * t).cos(), r * 0.35 * (q_val * t).sin(), rad * (p_val * t).sin()));
    }
    make_tube_from_points(&pts, tube, 12, true)
}

pub(super) fn make_plane(w: f32, d: f32, ws: u32, ds: u32) -> Mesh {
    let mut m = Mesh::new();
    let (hw, hd) = (w * 0.5, d * 0.5);
    let n = Vec3::new(0.0, 1.0, 0.0);
    for iz in 0..=ds {
        let v = iz as f32 / ds as f32;
        for ix in 0..=ws {
            let u = ix as f32 / ws as f32;
            m.push_vert(Vec3::new(-hw + u * w, 0.0, -hd + v * d), n, Vec2::new(u, v));
        }
    }
    let stride = ws + 1;
    for iz in 0..ds {
        for ix in 0..ws {
            let a = iz * stride + ix;
            m.push_quad(a, a + stride, a + stride + 1, a + 1);
        }
    }
    m
}

pub(super) fn make_capsule(r: f32, len: f32, seg: u32) -> Mesh {
    let mut pts = Vec::new();
    let hemi = 6;
    let hh = len * 0.5;
    for i in 0..=hemi {
        let a = -PI * 0.5 + (i as f32 / hemi as f32) * (PI * 0.5);
        pts.push(Vec2::new(a.cos() * r, -hh + a.sin() * r));
    }
    for i in 0..=hemi {
        let a = (i as f32 / hemi as f32) * (PI * 0.5);
        pts.push(Vec2::new(a.cos() * r, hh + a.sin() * r));
    }
    make_lathe(&pts, seg)
}

pub(super) fn make_icosahedron(r: f32, detail: u32) -> Mesh {
    let t = (1.0 + 5.0f32.sqrt()) * 0.5;
    let raw_v = [
        Vec3::new(-1.0, t, 0.0), Vec3::new(1.0, t, 0.0), Vec3::new(-1.0, -t, 0.0), Vec3::new(1.0, -t, 0.0),
        Vec3::new(0.0, -1.0, t), Vec3::new(0.0, 1.0, t), Vec3::new(0.0, -1.0, -t), Vec3::new(0.0, 1.0, -t),
        Vec3::new(t, 0.0, -1.0), Vec3::new(t, 0.0, 1.0), Vec3::new(-t, 0.0, -1.0), Vec3::new(-t, 0.0, 1.0),
    ];
    let faces = [
        [0,11,5],[0,5,1],[0,1,7],[0,7,10],[0,10,11],
        [1,5,9],[5,11,4],[11,10,2],[10,7,6],[7,1,8],
        [3,9,4],[3,4,2],[3,2,6],[3,6,8],[3,8,9],
        [4,9,5],[2,4,11],[6,2,10],[8,6,7],[9,8,1],
    ];
    let mut m = Mesh::new();
    for v in raw_v {
        let n = v.norm();
        m.push_vert(n * r, n, Vec2::new(0.5 + n.z.atan2(n.x) / TAU, 0.5 - n.y.asin() / PI));
    }
    for f in faces { m.push_tri(f[0], f[1], f[2]); }
    for _ in 0..detail.min(3) {
        m.subdivide_smooth(0.0);
        for i in 0..m.positions.len() {
            let n = Vec3::from_arr(m.positions[i]).norm();
            m.positions[i] = (n * r).to_arr();
            m.normals[i] = n.to_arr();
        }
    }
    m
}

pub(super) fn make_ring(ri: f32, ro: f32, seg: u32) -> Mesh {
    let mut m = Mesh::new();
    let n = Vec3::new(0.0, 1.0, 0.0);
    for i in 0..=seg {
        let u = i as f32 / seg as f32;
        let (s, c) = (u * TAU).sin_cos();
        m.push_vert(Vec3::new(c * ri, 0.0, s * ri), n, Vec2::new(u, 0.0));
        m.push_vert(Vec3::new(c * ro, 0.0, s * ro), n, Vec2::new(u, 1.0));
    }
    for i in 0..seg {
        let b = i * 2;
        m.push_quad(b, b + 1, b + 3, b + 2);
    }
    m
}

pub(super) fn parse_points_2d(s: &str) -> Vec<Vec2> {
    let mut pts = Vec::new();
    for pair in s.split(';').filter(|p| !p.trim().is_empty()) {
        let mut it = pair.split(',');
        let x = it.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0.0);
        let y = it.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0.0);
        pts.push(Vec2::new(x, y));
    }
    if pts.len() < 2 {
        pts = vec![Vec2::new(0.0, 0.0), Vec2::new(0.45, 0.0), Vec2::new(0.35, 0.5), Vec2::new(0.5, 1.0), Vec2::new(0.0, 1.0)];
    }
    pts
}

/// Parse 3D points separated by `;` or `|` without silent fallback (used by curve primitives & lint).
pub(crate) fn parse_points_3d_raw(s: &str) -> Vec<Vec3> {
    let mut pts = Vec::new();
    for trip in s.split(|c| c == ';' || c == '|').filter(|p| !p.trim().is_empty()) {
        let vals: Vec<f32> = trip
            .trim()
            .split(',')
            .filter_map(|v| v.trim().parse::<f32>().ok())
            .collect();
        if vals.len() >= 3 {
            pts.push(Vec3::new(vals[0], vals[1], vals[2]));
        }
    }
    pts
}

pub(super) fn parse_points_3d(s: &str) -> Vec<Vec3> {
    let pts = parse_points_3d_raw(s);
    if pts.len() < 2 {
        vec![
            Vec3::new(-0.8, 0.0, 0.0),
            Vec3::new(0.0, 0.5, 0.0),
            Vec3::new(0.8, 0.0, 0.0),
        ]
    } else {
        pts
    }
}

pub(super) fn make_lathe(pts: &[Vec2], seg: u32) -> Mesh {
    let mut m = Mesh::new();
    let rows = pts.len();
    for (r_idx, pt) in pts.iter().enumerate() {
        let v = r_idx as f32 / (rows.saturating_sub(1).max(1)) as f32;
        for ix in 0..=seg {
            let u = ix as f32 / seg as f32;
            let (s, c) = (u * TAU).sin_cos();
            m.push_vert(Vec3::new(pt.x * c, pt.y, pt.x * s), Vec3::new(c, 0.0, s).norm(), Vec2::new(u, v));
        }
    }
    let stride = seg + 1;
    for r in 0..(rows.saturating_sub(1)) as u32 {
        for ix in 0..seg {
            let a = r * stride + ix;
            m.push_quad(a, a + stride, a + stride + 1, a + 1);
        }
    }
    m.compute_smooth_normals();
    super::ensure_outward_winding(&mut m);
    m
}

// Ear-clipping 2D triangulation (handles both convex and concave polygons!)
pub(super) fn signed_area_2d(pts: &[Vec2]) -> f32 {
    let mut area = 0.0;
    for i in 0..pts.len() {
        let p0 = pts[i];
        let p1 = pts[(i + 1) % pts.len()];
        area += p0.x * p1.y - p1.x * p0.y;
    }
    area * 0.5
}

pub(super) fn cross_2d(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

pub(super) fn point_in_tri_2d(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let c1 = cross_2d(a, b, p);
    let c2 = cross_2d(b, c, p);
    let c3 = cross_2d(c, a, p);
    c1 >= -1e-6 && c2 >= -1e-6 && c3 >= -1e-6
}

pub(super) fn earclip_2d(pts: &[Vec2]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 { return Vec::new(); }
    let mut idx: Vec<usize> = (0..n).collect();
    if signed_area_2d(pts) < 0.0 {
        idx.reverse();
    }
    let mut tris = Vec::new();
    let mut guard = n * n + 8;
    while idx.len() > 3 && guard > 0 {
        guard -= 1;
        let len = idx.len();
        let mut clipped = false;
        for i in 0..len {
            let ia = idx[(i + len - 1) % len];
            let ib = idx[i];
            let ic = idx[(i + 1) % len];
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            if cross_2d(a, b, c) <= 1e-6 { continue; }
            let mut has_inside = false;
            for &k in &idx {
                if k == ia || k == ib || k == ic { continue; }
                if point_in_tri_2d(pts[k], a, b, c) {
                    has_inside = true;
                    break;
                }
            }
            if !has_inside {
                tris.push([ia, ib, ic]);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped { break; }
    }
    if idx.len() == 3 {
        tris.push([idx[0], idx[1], idx[2]]);
    }
    tris
}

pub(super) fn make_extrude(pts: &[Vec2], depth: f32) -> Mesh {
    let mut m = Mesh::new();
    let n = pts.len();
    if n < 3 {
        return make_box(1.0, 1.0, depth.max(0.1), 1);
    }
    let hd = depth * 0.5;
    let tris = earclip_2d(pts);

    let (mut min_x, mut max_x, mut min_y, mut max_y) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for p in pts {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    let inv_dx = 1.0 / (max_x - min_x).max(1e-5);
    let inv_dy = 1.0 / (max_y - min_y).max(1e-5);

    // Front cap (+Z) — normalized [0..1] UV across polygon bounds
    let nf = Vec3::new(0.0, 0.0, 1.0);
    let sf = m.positions.len() as u32;
    for p in pts {
        m.push_vert(
            Vec3::new(p.x, p.y, hd),
            nf,
            Vec2::new((p.x - min_x) * inv_dx, (p.y - min_y) * inv_dy),
        );
    }
    for [a, b, c] in &tris {
        m.push_tri(sf + *a as u32, sf + *b as u32, sf + *c as u32);
    }

    // Back cap (-Z) — normalized [0..1] UV across polygon bounds
    let nb = Vec3::new(0.0, 0.0, -1.0);
    let sb = m.positions.len() as u32;
    for p in pts {
        m.push_vert(
            Vec3::new(p.x, p.y, -hd),
            nb,
            Vec2::new((p.x - min_x) * inv_dx, (p.y - min_y) * inv_dy),
        );
    }
    for [a, b, c] in &tris {
        m.push_tri(sb + *a as u32, sb + *c as u32, sb + *b as u32);
    }

    // Side walls — each face gets clean [0..1] U along edge, [0..1] V along depth (-hd..+hd)
    let ccw = signed_area_2d(pts) >= 0.0;
    for i in 0..n {
        let p0 = pts[i];
        let p1 = pts[(i + 1) % n];
        let edge = Vec2::new(p1.x - p0.x, p1.y - p0.y);
        let sn = if ccw { Vec3::new(edge.y, -edge.x, 0.0).norm() } else { Vec3::new(-edge.y, edge.x, 0.0).norm() };
        let a = m.push_vert(Vec3::new(p0.x, p0.y, -hd), sn, Vec2::new(0.0, 0.0));
        let b = m.push_vert(Vec3::new(p1.x, p1.y, -hd), sn, Vec2::new(1.0, 0.0));
        let c = m.push_vert(Vec3::new(p1.x, p1.y, hd), sn, Vec2::new(1.0, 1.0));
        let d = m.push_vert(Vec3::new(p0.x, p0.y, hd), sn, Vec2::new(0.0, 1.0));
        if ccw { m.push_quad(a, b, c, d); } else { m.push_quad(a, d, c, b); }
    }
    m
}
