// Clean-Room Precision CAD & Asset Primitives:
// - `make_pipe`: exact watertight hollow cylinder (no CSG needed)
// - `make_arc_tube`: curved elliptical-arc circular tube (mug handles, railings, elbows)
// - `make_thread`: watertight helical V-profile screw/bolt thread with sealed end caps
// - `make_extrude2d_holes`: arbitrary concave 2D polygon extrusion with inner hole loops
// - `make_vector_text3d`: clean polygonal vector 3D extruded signage/text

use std::f32::consts::TAU;

use crate::math::{Vec2, Vec3};
use super::bevel::compute_weighted_normals;
use super::poly_ops::{earclip_polygon_2d, merge_polygon_with_holes, polygon_signed_area_2d};
use super::Mesh;

/// Exact watertight hollow cylindrical pipe (`ro > ri > 0`, height `h` along Y, centered at origin).
pub fn make_pipe(ro: f32, ri: f32, h: f32, seg: u32) -> Mesh {
    let ro = ro.max(0.01);
    let ri = ri.clamp(0.002, ro * 0.96);
    let h = h.max(0.002);
    let n = seg.clamp(6, 128) as usize;
    let hy = h * 0.5;
    let mut m = Mesh::new();

    // Outer wall
    let mut o_bot = Vec::with_capacity(n + 1);
    let mut o_top = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let u = i as f32 / n as f32;
        let (s, c) = (u * TAU).sin_cos();
        let nrm = Vec3::new(c, 0.0, s);
        o_bot.push(m.push_vert(Vec3::new(c * ro, -hy, s * ro), nrm, Vec2::new(u, 0.0)));
        o_top.push(m.push_vert(Vec3::new(c * ro, hy, s * ro), nrm, Vec2::new(u, 1.0)));
    }
    for i in 0..n {
        m.push_quad(o_bot[i], o_top[i], o_top[i + 1], o_bot[i + 1]);
    }

    // Inner wall (inward normals, opposite winding)
    let mut i_bot = Vec::with_capacity(n + 1);
    let mut i_top = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let u = i as f32 / n as f32;
        let (s, c) = (u * TAU).sin_cos();
        let nrm = Vec3::new(-c, 0.0, -s);
        i_bot.push(m.push_vert(Vec3::new(c * ri, -hy, s * ri), nrm, Vec2::new(u, 0.0)));
        i_top.push(m.push_vert(Vec3::new(c * ri, hy, s * ri), nrm, Vec2::new(u, 1.0)));
    }
    for i in 0..n {
        m.push_quad(i_bot[i], i_bot[i + 1], i_top[i + 1], i_top[i]);
    }

    // Top annular cap (+Y)
    let mut t_out = Vec::with_capacity(n + 1);
    let mut t_in = Vec::with_capacity(n + 1);
    let ny_up = Vec3::new(0.0, 1.0, 0.0);
    for i in 0..=n {
        let (s, c) = ((i as f32 / n as f32) * TAU).sin_cos();
        t_out.push(m.push_vert(Vec3::new(c * ro, hy, s * ro), ny_up, Vec2::new(0.5 + 0.5 * c, 0.5 + 0.5 * s)));
        t_in.push(m.push_vert(Vec3::new(c * ri, hy, s * ri), ny_up, Vec2::new(0.5 + 0.5 * (ri / ro) * c, 0.5 + 0.5 * (ri / ro) * s)));
    }
    for i in 0..n {
        m.push_quad(t_out[i], t_in[i], t_in[i + 1], t_out[i + 1]);
    }

    // Bottom annular cap (-Y)
    let mut b_out = Vec::with_capacity(n + 1);
    let mut b_in = Vec::with_capacity(n + 1);
    let ny_dn = Vec3::new(0.0, -1.0, 0.0);
    for i in 0..=n {
        let (s, c) = ((i as f32 / n as f32) * TAU).sin_cos();
        b_out.push(m.push_vert(Vec3::new(c * ro, -hy, s * ro), ny_dn, Vec2::new(0.5 + 0.5 * c, 0.5 + 0.5 * s)));
        b_in.push(m.push_vert(Vec3::new(c * ri, -hy, s * ri), ny_dn, Vec2::new(0.5 + 0.5 * (ri / ro) * c, 0.5 + 0.5 * (ri / ro) * s)));
    }
    for i in 0..n {
        m.push_quad(b_out[i], b_out[i + 1], b_in[i + 1], b_in[i]);
    }
    m
}

/// Watertight circular tube swept along an elliptical XY arc (ideal for mug handles, arches, guardrails).
pub fn make_arc_tube(rx: f32, ry: f32, start_deg: f32, end_deg: f32, tube_r: f32, arc_seg: u32, rseg: u32) -> Mesh {
    let rx = rx.max(0.02);
    let ry = ry.max(0.02);
    let tr = tube_r.max(0.005);
    let a_n = arc_seg.clamp(6, 96) as usize;
    let r_n = rseg.clamp(6, 48) as usize;
    let s0 = start_deg.to_radians();
    let s1 = end_deg.to_radians();
    let closed_loop = (end_deg - start_deg).abs() >= 359.5;
    let mut m = Mesh::new();
    let mut rings: Vec<Vec<u32>> = Vec::with_capacity(a_n + 1);

    for i in 0..=a_n {
        let u = i as f32 / a_n as f32;
        let ang = s0 + (s1 - s0) * u;
        let (sa, ca) = ang.sin_cos();
        let center = Vec3::new(ca * rx, sa * ry, 0.0);
        let tang = Vec3::new(-sa * rx, ca * ry, 0.0).norm();
        let z_ax = Vec3::new(0.0, 0.0, 1.0);
        let rad = tang.cross(z_ax).norm();
        let mut ring = Vec::with_capacity(r_n + 1);
        for j in 0..=r_n {
            let v = j as f32 / r_n as f32;
            let (sr, cr) = (v * TAU).sin_cos();
            let nrm = (rad * cr + z_ax * sr).norm();
            ring.push(m.push_vert(center + nrm * tr, nrm, Vec2::new(u, v)));
        }
        rings.push(ring);
    }
    for i in 0..a_n {
        for j in 0..r_n {
            m.push_quad(rings[i][j], rings[i + 1][j], rings[i + 1][j + 1], rings[i][j + 1]);
        }
    }
    if !closed_loop {
        // Seal start and end caps cleanly
        let (sa0, ca0) = s0.sin_cos();
        let c0 = Vec3::new(ca0 * rx, sa0 * ry, 0.0);
        let t0 = -Vec3::new(-sa0 * rx, ca0 * ry, 0.0).norm();
        let cap0 = m.push_vert(c0, t0, Vec2::new(0.5, 0.5));
        for j in 0..r_n {
            let p1 = Vec3::from_arr(m.positions[rings[0][j] as usize]);
            let p2 = Vec3::from_arr(m.positions[rings[0][j + 1] as usize]);
            let a = m.push_vert(p1, t0, Vec2::new(0.0, 0.0));
            let b = m.push_vert(p2, t0, Vec2::new(1.0, 0.0));
            if (p1 - c0).cross(p2 - c0).dot(t0) >= 0.0 {
                m.push_tri(cap0, a, b);
            } else {
                m.push_tri(cap0, b, a);
            }
        }
        let (sa1, ca1) = s1.sin_cos();
        let c1 = Vec3::new(ca1 * rx, sa1 * ry, 0.0);
        let t1 = Vec3::new(-sa1 * rx, ca1 * ry, 0.0).norm();
        let cap1 = m.push_vert(c1, t1, Vec2::new(0.5, 0.5));
        for j in 0..r_n {
            let p1 = Vec3::from_arr(m.positions[rings[a_n][j] as usize]);
            let p2 = Vec3::from_arr(m.positions[rings[a_n][j + 1] as usize]);
            let a = m.push_vert(p1, t1, Vec2::new(0.0, 0.0));
            let b = m.push_vert(p2, t1, Vec2::new(1.0, 0.0));
            if (p1 - c1).cross(p2 - c1).dot(t1) >= 0.0 {
                m.push_tri(cap1, a, b);
            } else {
                m.push_tri(cap1, b, a);
            }
        }
    }
    super::ensure_outward_winding(&mut m);
    m
}

/// Watertight helical V-profile screw thread solid centered on Y axis.
/// Evaluates a continuous radial modulation `r(theta, y)` over a cylindrical grid so the
/// resulting mesh is 100% manifold and watertight (`WT=ok NM=0`) with flat sealed ends.
pub fn make_thread(r_minor: f32, r_major: f32, pitch: f32, turns: f32, seg: u32) -> Mesh {
    let r0 = r_minor.max(0.01);
    let r1 = r_major.max(r0 + 0.005);
    let p = pitch.max(0.01);
    let t = turns.clamp(0.5, 40.0);
    let h = p * t;
    let hy = h * 0.5;
    let n_ang = seg.clamp(12, 72) as usize;
    let n_y = ((t * 8.0).round() as usize).clamp(16, 256);

    let radius_at = |theta: f32, y: f32| -> f32 {
        // Taper thread depth smoothly to 0 at extreme ends for clean flat caps
        let u_y = (y + hy) / h;
        let end_fade = (u_y * 12.0).min(1.0).min(((1.0 - u_y) * 12.0).min(1.0));
        let phase = ((y + hy) / p - theta / TAU).rem_euclid(1.0);
        // Symmetric trapezoidal/V thread profile
        let ridge = if phase < 0.15 {
            0.0
        } else if phase < 0.45 {
            (phase - 0.15) / 0.30
        } else if phase < 0.55 {
            1.0
        } else if phase < 0.85 {
            1.0 - (phase - 0.55) / 0.30
        } else {
            0.0
        };
        r0 + (r1 - r0) * ridge * end_fade
    };

    let mut m = Mesh::new();
    let mut grid: Vec<Vec<u32>> = Vec::with_capacity(n_y + 1);
    for iy in 0..=n_y {
        let v = iy as f32 / n_y as f32;
        let y = -hy + h * v;
        let mut row = Vec::with_capacity(n_ang);
        for ia in 0..n_ang {
            let u = ia as f32 / n_ang as f32;
            let th = u * TAU;
            let r = radius_at(th, y);
            let (s, c) = th.sin_cos();
            row.push(m.push_vert(Vec3::new(c * r, y, s * r), Vec3::new(c, 0.0, s), Vec2::new(u, v * t)));
        }
        grid.push(row);
    }
    for iy in 0..n_y {
        for ia in 0..n_ang {
            let ia_n = (ia + 1) % n_ang;
            // Outward CCW winding when looking from outside (+radial)
            m.push_quad(grid[iy][ia], grid[iy + 1][ia], grid[iy + 1][ia_n], grid[iy][ia_n]);
        }
    }
    // Bottom cap (-Y)
    let bot_c = m.push_vert(Vec3::new(0.0, -hy, 0.0), Vec3::new(0.0, -1.0, 0.0), Vec2::new(0.5, 0.5));
    for ia in 0..n_ang {
        let ia_n = (ia + 1) % n_ang;
        m.push_tri(bot_c, grid[0][ia], grid[0][ia_n]);
    }
    // Top cap (+Y)
    let top_c = m.push_vert(Vec3::new(0.0, hy, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec2::new(0.5, 0.5));
    for ia in 0..n_ang {
        let ia_n = (ia + 1) % n_ang;
        m.push_tri(top_c, grid[n_y][ia_n], grid[n_y][ia]);
    }
    compute_weighted_normals(&mut m, 42.0);
    m
}

/// Offset a 2D polygon loop inward (for CCW outer -> shrinks inward; for CW hole -> expands into solid).
fn offset_2d_loop_inward(pts: &[[f64; 2]], dist: f64) -> Option<Vec<[f64; 2]>> {
    let n = pts.len();
    if n < 3 || dist <= 1e-8 {
        return Some(pts.to_vec());
    }
    let orig_area = polygon_signed_area_2d(pts);
    if orig_area.abs() < 1e-10 {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let cur = pts[i];
        let next = pts[(i + 1) % n];
        let e0 = [cur[0] - prev[0], cur[1] - prev[1]];
        let e1 = [next[0] - cur[0], next[1] - cur[1]];
        let l0 = (e0[0] * e0[0] + e0[1] * e0[1]).sqrt();
        let l1 = (e1[0] * e1[0] + e1[1] * e1[1]).sqrt();
        if l0 < 1e-9 || l1 < 1e-9 {
            out.push(cur);
            continue;
        }
        // Left normal of edge (dx, dy) is (-dy, dx): inward for CCW outer, outward into solid for CW hole
        let n0 = [-e0[1] / l0, e0[0] / l0];
        let n1 = [-e1[1] / l1, e1[0] / l1];
        let bx = n0[0] + n1[0];
        let by = n0[1] + n1[1];
        let blen = (bx * bx + by * by).sqrt();
        if blen < 1e-6 {
            out.push([cur[0] + n0[0] * dist, cur[1] + n0[1] * dist]);
        } else {
            let ux = bx / blen;
            let uy = by / blen;
            let cos_half = (ux * n0[0] + uy * n0[1]).clamp(0.35, 1.0);
            let miter = (dist / cos_half).min(dist * 2.5);
            out.push([cur[0] + ux * miter, cur[1] + uy * miter]);
        }
    }
    let new_area = polygon_signed_area_2d(&out);
    if new_area * orig_area <= 0.0 {
        return None;
    }
    Some(out)
}

/// Watertight 2D polygon extrusion along Z (`-depth/2..+depth/2`) with concave contours,
/// inner holes, AND optional machined 45-degree edge bevel (`bevel > 0`).
pub fn make_extrude2d_holes_beveled(outer: &[Vec2], holes: &[Vec<Vec2>], depth: f32, bevel: f32) -> Mesh {
    if outer.len() < 3 {
        return Mesh::new();
    }
    let d_abs = depth.abs().max(0.0005);
    let hz = d_abs * 0.5;
    let mut o2: Vec<[f64; 2]> = outer.iter().map(|p| [p.x as f64, p.y as f64]).collect();
    if polygon_signed_area_2d(&o2) < 0.0 {
        o2.reverse();
    }
    let h2: Vec<Vec<[f64; 2]>> = holes
        .iter()
        .filter(|h| h.len() >= 3)
        .map(|h| {
            let mut v: Vec<[f64; 2]> = h.iter().map(|p| [p.x as f64, p.y as f64]).collect();
            if polygon_signed_area_2d(&v) > 0.0 {
                v.reverse();
            }
            v
        })
        .collect();

    let mut b = (bevel.max(0.0) as f64).min((d_abs as f64) * 0.25);
    let mut inset_o: Option<Vec<[f64; 2]>> = None;
    let mut inset_h: Vec<Vec<[f64; 2]>> = Vec::new();
    if b > 1e-6 {
        for _ in 0..5 {
            if let Some(io) = offset_2d_loop_inward(&o2, b) {
                let mut ih_all = Vec::with_capacity(h2.len());
                let mut ok = true;
                for hl in &h2 {
                    if let Some(ih) = offset_2d_loop_inward(hl, b) {
                        ih_all.push(ih);
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    inset_o = Some(io);
                    inset_h = ih_all;
                    break;
                }
            }
            b *= 0.5;
        }
    }
    let Some(cap_o) = inset_o else {
        return make_extrude2d_holes(outer, holes, depth);
    };
    let bf = b as f32;
    let hz_in = (hz - bf).max(0.0);

    let merged = merge_polygon_with_holes(&cap_o, &inset_h);
    let cap_tris = earclip_polygon_2d(&merged);

    let mut mn = [f64::INFINITY; 2];
    let mut mx = [f64::NEG_INFINITY; 2];
    for p in &o2 {
        mn[0] = mn[0].min(p[0]);
        mn[1] = mn[1].min(p[1]);
        mx[0] = mx[0].max(p[0]);
        mx[1] = mx[1].max(p[1]);
    }
    let sx = (mx[0] - mn[0]).max(1e-4);
    let sy = (mx[1] - mn[1]).max(1e-4);

    let mut m = Mesh::new();
    let mut f_idx = Vec::with_capacity(merged.len());
    let mut b_idx = Vec::with_capacity(merged.len());
    for &[x, y] in &merged {
        let uv = Vec2::new(((x - mn[0]) / sx) as f32, ((y - mn[1]) / sy) as f32);
        f_idx.push(m.push_vert(Vec3::new(x as f32, y as f32, hz), Vec3::new(0.0, 0.0, 1.0), uv));
        b_idx.push(m.push_vert(Vec3::new(x as f32, y as f32, -hz), Vec3::new(0.0, 0.0, -1.0), uv));
    }
    for [a, b_i, c] in cap_tris {
        m.push_tri(f_idx[a], f_idx[b_i], f_idx[c]);
        m.push_tri(b_idx[a], b_idx[c], b_idx[b_i]);
    }

    let mut add_ring_strip = |loop_a: &[[f64; 2]], za: f32, loop_b: &[[f64; 2]], zb: f32| {
        let n = loop_a.len().min(loop_b.len());
        for i in 0..n {
            let j = (i + 1) % n;
            let p0 = Vec3::new(loop_a[i][0] as f32, loop_a[i][1] as f32, za);
            let p1 = Vec3::new(loop_a[j][0] as f32, loop_a[j][1] as f32, za);
            let p2 = Vec3::new(loop_b[j][0] as f32, loop_b[j][1] as f32, zb);
            let p3 = Vec3::new(loop_b[i][0] as f32, loop_b[i][1] as f32, zb);
            let nrm = (p3 - p0).cross(p1 - p0).norm();
            let u0 = i as f32 / n as f32;
            let u1 = (i + 1) as f32 / n as f32;
            let v0 = m.push_vert(p0, nrm, Vec2::new(u0, 1.0));
            let v1 = m.push_vert(p1, nrm, Vec2::new(u1, 1.0));
            let v2 = m.push_vert(p2, nrm, Vec2::new(u1, 0.0));
            let v3 = m.push_vert(p3, nrm, Vec2::new(u0, 0.0));
            m.push_quad(v0, v3, v2, v1);
        }
    };

    // Outer loop: front bevel -> side wall -> back bevel
    add_ring_strip(&cap_o, hz, &o2, hz_in);
    add_ring_strip(&o2, hz_in, &o2, -hz_in);
    add_ring_strip(&o2, -hz_in, &cap_o, -hz);
    // Hole loops
    for (hl, ihl) in h2.iter().zip(inset_h.iter()) {
        add_ring_strip(ihl, hz, hl, hz_in);
        add_ring_strip(hl, hz_in, hl, -hz_in);
        add_ring_strip(hl, -hz_in, ihl, -hz);
    }
    m
}

/// Watertight 2D polygon extrusion along Z (`-depth/2..+depth/2`) with concave contours AND arbitrary inner holes!
pub fn make_extrude2d_holes(outer: &[Vec2], holes: &[Vec<Vec2>], depth: f32) -> Mesh {
    if outer.len() < 3 {
        return Mesh::new();
    }
    let hz = depth.abs().max(0.002) * 0.5;
    let mut o2: Vec<[f64; 2]> = outer.iter().map(|p| [p.x as f64, p.y as f64]).collect();
    if polygon_signed_area_2d(&o2) < 0.0 {
        o2.reverse(); // outer CCW in XY
    }
    let mut h2: Vec<Vec<[f64; 2]>> = holes
        .iter()
        .filter(|h| h.len() >= 3)
        .map(|h| {
            let mut v: Vec<[f64; 2]> = h.iter().map(|p| [p.x as f64, p.y as f64]).collect();
            if polygon_signed_area_2d(&v) > 0.0 {
                v.reverse(); // holes CW in XY
            }
            v
        })
        .collect();

    let merged = merge_polygon_with_holes(&o2, &h2);
    let cap_tris = earclip_polygon_2d(&merged);

    let mut mn = [f64::INFINITY; 2];
    let mut mx = [f64::NEG_INFINITY; 2];
    for p in &o2 {
        mn[0] = mn[0].min(p[0]);
        mn[1] = mn[1].min(p[1]);
        mx[0] = mx[0].max(p[0]);
        mx[1] = mx[1].max(p[1]);
    }
    let sx = (mx[0] - mn[0]).max(1e-4);
    let sy = (mx[1] - mn[1]).max(1e-4);

    let mut m = Mesh::new();
    // Front (+Z) and Back (-Z) caps
    let mut f_idx = Vec::with_capacity(merged.len());
    let mut b_idx = Vec::with_capacity(merged.len());
    for &[x, y] in &merged {
        let uv = Vec2::new(((x - mn[0]) / sx) as f32, ((y - mn[1]) / sy) as f32);
        f_idx.push(m.push_vert(Vec3::new(x as f32, y as f32, hz), Vec3::new(0.0, 0.0, 1.0), uv));
        b_idx.push(m.push_vert(Vec3::new(x as f32, y as f32, -hz), Vec3::new(0.0, 0.0, -1.0), uv));
    }
    for [a, b, c] in cap_tris {
        m.push_tri(f_idx[a], f_idx[b], f_idx[c]);
        m.push_tri(b_idx[a], b_idx[c], b_idx[b]);
    }

    // Helper to extrude a closed 2D loop as vertical walls along Z
    let mut add_loop_walls = |loop_pts: &[[f64; 2]]| {
        let n = loop_pts.len();
        for i in 0..n {
            let j = (i + 1) % n;
            let a = loop_pts[i];
            let b = loop_pts[j];
            let dx = (b[0] - a[0]) as f32;
            let dy = (b[1] - a[1]) as f32;
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1e-6 { continue; }
            // For CCW outer loop, outward normal is (dy, -dx, 0); for CW hole loop, inward normal is also (dy, -dx, 0)!
            let nrm = Vec3::new(dy / len, -dx / len, 0.0);
            let p0 = Vec3::new(a[0] as f32, a[1] as f32, hz);
            let p1 = Vec3::new(b[0] as f32, b[1] as f32, hz);
            let p2 = Vec3::new(b[0] as f32, b[1] as f32, -hz);
            let p3 = Vec3::new(a[0] as f32, a[1] as f32, -hz);
            let u0 = i as f32 / n as f32;
            let u1 = (i + 1) as f32 / n as f32;
            let v0 = m.push_vert(p0, nrm, Vec2::new(u0, 1.0));
            let v1 = m.push_vert(p1, nrm, Vec2::new(u1, 1.0));
            let v2 = m.push_vert(p2, nrm, Vec2::new(u1, 0.0));
            let v3 = m.push_vert(p3, nrm, Vec2::new(u0, 0.0));
            m.push_quad(v0, v3, v2, v1);
        }
    };
    add_loop_walls(&o2);
    for h in &mut h2 {
        add_loop_walls(h);
    }
    m
}

/// Parse `"x0,y0;x1,y1;..."` point list into `Vec<Vec2>`.
pub fn parse_2d_loop(spec: &str) -> Vec<Vec2> {
    spec.split(';')
        .filter_map(|p| {
            let mut it = p.trim().split(',');
            let x = it.next()?.trim().parse::<f32>().ok()?;
            let y = it.next()?.trim().parse::<f32>().ok()?;
            Some(Vec2::new(x, y))
        })
        .collect()
}

/// Clean polygonal stroke-based vector 3D text (`text3d "LABEL" size depth`),
/// producing smooth beveled-end extruded strokes (not blocky 5x7 pixels!).
pub fn make_vector_text3d(text: &str, size: f32, depth: f32) -> Mesh {
    let s = size.max(0.05);
    let d = depth.max(0.01);
    let stroke_w = s * 0.14;
    let adv = s * 0.72;
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return Mesh::new();
    }
    let total_w = chars.len() as f32 * adv;
    let mut out = Mesh::new();

    for (ci, ch) in chars.iter().enumerate() {
        let ox = ci as f32 * adv - total_w * 0.5 + adv * 0.1;
        let segs = vector_glyph_strokes(ch.to_ascii_uppercase());
        for &(x0, y0, x1, y1) in segs {
            let a = Vec2::new(ox + x0 * s * 0.55, (y0 - 0.5) * s);
            let b = Vec2::new(ox + x1 * s * 0.55, (y1 - 0.5) * s);
            let dir = Vec2::new(b.x - a.x, b.y - a.y);
            let len = (dir.x * dir.x + dir.y * dir.y).sqrt();
            if len < 1e-5 { continue; }
            let ux = dir.x / len;
            let uy = dir.y / len;
            let px = -uy * (stroke_w * 0.5);
            let py = ux * (stroke_w * 0.5);
            let ext = stroke_w * 0.42;
            let a_ext = Vec2::new(a.x - ux * ext, a.y - uy * ext);
            let b_ext = Vec2::new(b.x + ux * ext, b.y + uy * ext);
            let quad = [
                Vec2::new(a_ext.x - px, a_ext.y - py),
                Vec2::new(b_ext.x - px, b_ext.y - py),
                Vec2::new(b_ext.x + px, b_ext.y + py),
                Vec2::new(a_ext.x + px, a_ext.y + py),
            ];
            out.merge(&make_extrude2d_holes(&quad, &[], d));
        }
    }
    out
}

fn vector_glyph_strokes(ch: char) -> &'static [(f32, f32, f32, f32)] {
    match ch {
        'A' => &[(0.0, 0.0, 0.5, 1.0), (0.5, 1.0, 1.0, 0.0), (0.2, 0.35, 0.8, 0.35)],
        'B' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 0.75, 1.0), (0.75, 1.0, 0.9, 0.75), (0.9, 0.75, 0.7, 0.5), (0.0, 0.5, 0.75, 0.5), (0.75, 0.5, 0.95, 0.25), (0.95, 0.25, 0.75, 0.0), (0.75, 0.0, 0.0, 0.0)],
        'C' => &[(0.95, 0.85, 0.7, 1.0), (0.7, 1.0, 0.25, 1.0), (0.25, 1.0, 0.0, 0.75), (0.0, 0.75, 0.0, 0.25), (0.0, 0.25, 0.25, 0.0), (0.25, 0.0, 0.7, 0.0), (0.7, 0.0, 0.95, 0.15)],
        'D' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 0.65, 1.0), (0.65, 1.0, 1.0, 0.7), (1.0, 0.7, 1.0, 0.3), (1.0, 0.3, 0.65, 0.0), (0.65, 0.0, 0.0, 0.0)],
        'E' => &[(0.95, 1.0, 0.0, 1.0), (0.0, 1.0, 0.0, 0.0), (0.0, 0.0, 0.95, 0.0), (0.0, 0.5, 0.75, 0.5)],
        'F' => &[(0.95, 1.0, 0.0, 1.0), (0.0, 1.0, 0.0, 0.0), (0.0, 0.5, 0.75, 0.5)],
        'G' => &[(0.95, 0.85, 0.7, 1.0), (0.7, 1.0, 0.2, 1.0), (0.2, 1.0, 0.0, 0.75), (0.0, 0.75, 0.0, 0.25), (0.0, 0.25, 0.2, 0.0), (0.2, 0.0, 0.8, 0.0), (0.8, 0.0, 0.95, 0.25), (0.95, 0.25, 0.95, 0.45), (0.95, 0.45, 0.55, 0.45)],
        'H' => &[(0.0, 0.0, 0.0, 1.0), (1.0, 0.0, 1.0, 1.0), (0.0, 0.5, 1.0, 0.5)],
        'I' => &[(0.2, 1.0, 0.8, 1.0), (0.5, 1.0, 0.5, 0.0), (0.2, 0.0, 0.8, 0.0)],
        'J' => &[(0.8, 1.0, 0.8, 0.25), (0.8, 0.25, 0.55, 0.0), (0.55, 0.0, 0.2, 0.0), (0.2, 0.0, 0.0, 0.2)],
        'K' => &[(0.0, 0.0, 0.0, 1.0), (0.95, 1.0, 0.05, 0.48), (0.25, 0.58, 0.95, 0.0)],
        'L' => &[(0.0, 1.0, 0.0, 0.0), (0.0, 0.0, 0.95, 0.0)],
        'M' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 0.5, 0.35), (0.5, 0.35, 1.0, 1.0), (1.0, 1.0, 1.0, 0.0)],
        'N' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 0.0), (1.0, 0.0, 1.0, 1.0)],
        'O' | '0' => &[(0.25, 1.0, 0.75, 1.0), (0.75, 1.0, 1.0, 0.75), (1.0, 0.75, 1.0, 0.25), (1.0, 0.25, 0.75, 0.0), (0.75, 0.0, 0.25, 0.0), (0.25, 0.0, 0.0, 0.25), (0.0, 0.25, 0.0, 0.75), (0.0, 0.75, 0.25, 1.0)],
        'P' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 0.75, 1.0), (0.75, 1.0, 0.95, 0.75), (0.95, 0.75, 0.75, 0.5), (0.75, 0.5, 0.0, 0.5)],
        'Q' => &[(0.25, 1.0, 0.75, 1.0), (0.75, 1.0, 1.0, 0.75), (1.0, 0.75, 1.0, 0.25), (1.0, 0.25, 0.75, 0.0), (0.75, 0.0, 0.25, 0.0), (0.25, 0.0, 0.0, 0.25), (0.0, 0.25, 0.0, 0.75), (0.0, 0.75, 0.25, 1.0), (0.6, 0.3, 1.0, 0.0)],
        'R' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 0.75, 1.0), (0.75, 1.0, 0.95, 0.75), (0.95, 0.75, 0.75, 0.5), (0.75, 0.5, 0.0, 0.5), (0.5, 0.5, 0.95, 0.0)],
        'S' | '5' => &[(0.95, 0.85, 0.7, 1.0), (0.7, 1.0, 0.2, 1.0), (0.2, 1.0, 0.0, 0.78), (0.0, 0.78, 0.2, 0.55), (0.2, 0.55, 0.8, 0.45), (0.8, 0.45, 1.0, 0.22), (1.0, 0.22, 0.75, 0.0), (0.75, 0.0, 0.2, 0.0), (0.2, 0.0, 0.0, 0.15)],
        'T' => &[(0.0, 1.0, 1.0, 1.0), (0.5, 1.0, 0.5, 0.0)],
        'U' => &[(0.0, 1.0, 0.0, 0.25), (0.0, 0.25, 0.25, 0.0), (0.25, 0.0, 0.75, 0.0), (0.75, 0.0, 1.0, 0.25), (1.0, 0.25, 1.0, 1.0)],
        'V' => &[(0.0, 1.0, 0.5, 0.0), (0.5, 0.0, 1.0, 1.0)],
        'W' => &[(0.0, 1.0, 0.2, 0.0), (0.2, 0.0, 0.5, 0.6), (0.5, 0.6, 0.8, 0.0), (0.8, 0.0, 1.0, 1.0)],
        'X' => &[(0.0, 1.0, 1.0, 0.0), (0.0, 0.0, 1.0, 1.0)],
        'Y' => &[(0.0, 1.0, 0.5, 0.5), (1.0, 1.0, 0.5, 0.5), (0.5, 0.5, 0.5, 0.0)],
        'Z' => &[(0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0)],
        '1' => &[(0.2, 0.8, 0.5, 1.0), (0.5, 1.0, 0.5, 0.0), (0.2, 0.0, 0.8, 0.0)],
        '2' => &[(0.0, 0.8, 0.25, 1.0), (0.25, 1.0, 0.75, 1.0), (0.75, 1.0, 0.95, 0.75), (0.95, 0.75, 0.0, 0.0), (0.0, 0.0, 0.95, 0.0)],
        '3' => &[(0.0, 0.85, 0.25, 1.0), (0.25, 1.0, 0.75, 1.0), (0.75, 1.0, 0.95, 0.75), (0.95, 0.75, 0.7, 0.52), (0.35, 0.52, 0.7, 0.52), (0.7, 0.52, 0.95, 0.25), (0.95, 0.25, 0.75, 0.0), (0.75, 0.0, 0.2, 0.0), (0.2, 0.0, 0.0, 0.15)],
        '4' => &[(0.75, 0.0, 0.75, 1.0), (0.75, 1.0, 0.0, 0.35), (0.0, 0.35, 1.0, 0.35)],
        '6' => &[(0.85, 1.0, 0.25, 1.0), (0.25, 1.0, 0.0, 0.7), (0.0, 0.7, 0.0, 0.2), (0.0, 0.2, 0.25, 0.0), (0.25, 0.0, 0.75, 0.0), (0.75, 0.0, 0.95, 0.25), (0.95, 0.25, 0.75, 0.5), (0.75, 0.5, 0.0, 0.5)],
        '7' => &[(0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 0.35, 0.0)],
        '8' => &[(0.25, 1.0, 0.75, 1.0), (0.75, 1.0, 0.95, 0.75), (0.95, 0.75, 0.75, 0.5), (0.75, 0.5, 0.25, 0.5), (0.25, 0.5, 0.05, 0.75), (0.05, 0.75, 0.25, 1.0), (0.75, 0.5, 0.95, 0.25), (0.95, 0.25, 0.75, 0.0), (0.75, 0.0, 0.25, 0.0), (0.25, 0.0, 0.05, 0.25), (0.05, 0.25, 0.25, 0.5)],
        '9' => &[(0.95, 0.5, 0.25, 0.5), (0.25, 0.5, 0.05, 0.75), (0.05, 0.75, 0.25, 1.0), (0.25, 1.0, 0.75, 1.0), (0.75, 1.0, 0.95, 0.75), (0.95, 0.75, 0.95, 0.2), (0.95, 0.2, 0.7, 0.0), (0.7, 0.0, 0.15, 0.0)],
        '-' => &[(0.15, 0.5, 0.85, 0.5)],
        '+' => &[(0.15, 0.5, 0.85, 0.5), (0.5, 0.15, 0.5, 0.85)],
        '.' => &[(0.45, 0.02, 0.55, 0.12)],
        _ => &[],
    }
}
