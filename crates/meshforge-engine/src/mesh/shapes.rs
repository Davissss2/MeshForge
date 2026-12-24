use std::f32::consts::{PI, TAU};
use crate::math::{Mat4, Vec2, Vec3};
use super::Mesh;
use super::primitives::{fbm3, make_box, make_cylinder, make_extrude, make_lathe, make_plane};


pub(super) fn catmull_rom(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let t2 = t * t;
    let t3 = t2 * t;
    let c0 = p1 * 2.0;
    let c1 = p2 - p0;
    let c2 = p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3;
    let c3 = -p0 + p1 * 3.0 - p2 * 3.0 + p3;
    (c0 + c1 * t + c2 * t2 + c3 * t3) * 0.5
}

pub(super) fn resample_catmull(pts: &[Vec3], steps_per_seg: usize, closed: bool) -> Vec<Vec3> {
    let n = pts.len();
    if n < 3 { return pts.to_vec(); }
    let segs = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(segs * steps_per_seg + 1);
    for i in 0..segs {
        let p0 = if closed { pts[(i + n - 1) % n] } else { pts[i.saturating_sub(1)] };
        let p1 = pts[i % n];
        let p2 = pts[(i + 1) % n];
        let p3 = if closed { pts[(i + 2) % n] } else { pts[(i + 2).min(n - 1)] };
        for s in 0..steps_per_seg {
            out.push(catmull_rom(p0, p1, p2, p3, s as f32 / steps_per_seg as f32));
        }
    }
    if !closed { out.push(pts[n - 1]); }
    out
}

/// Machined flat 45-degree chamfered box (1-segment bevel, zero marshmallow bloat on thin plates).
pub(super) fn make_chamfered_box(w: f32, h: f32, d: f32, bevel: f32) -> Mesh {
    let w = w.abs().max(0.0005);
    let h = h.abs().max(0.0005);
    let d = d.abs().max(0.0005);
    let max_r = w.min(h).min(d) * 0.25;
    let r = bevel.clamp(0.0, max_r);
    if r <= 1e-6 {
        return make_box(w, h, d, 1);
    }
    let (hx, hy, hz) = (w * 0.5, h * 0.5, d * 0.5);
    let (ix, iy, iz) = ((hx - r).max(0.0), (hy - r).max(0.0), (hz - r).max(0.0));
    let mut m = Mesh::new();

    let push_oquad = |m: &mut Mesh, a: Vec3, b: Vec3, c: Vec3, d: Vec3, n: Vec3| {
        let n = n.norm();
        let ia = m.push_vert(a, n, Vec2::new(0.0, 0.0));
        let ib = m.push_vert(b, n, Vec2::new(1.0, 0.0));
        let ic = m.push_vert(c, n, Vec2::new(1.0, 1.0));
        let id = m.push_vert(d, n, Vec2::new(0.0, 1.0));
        if (b - a).cross(c - a).dot(n) >= 0.0 {
            m.push_quad(ia, ib, ic, id);
        } else {
            m.push_quad(ia, id, ic, ib);
        }
    };
    let push_otri = |m: &mut Mesh, a: Vec3, b: Vec3, c: Vec3, n: Vec3| {
        let n = n.norm();
        let ia = m.push_vert(a, n, Vec2::new(0.0, 0.0));
        let ib = m.push_vert(b, n, Vec2::new(1.0, 0.0));
        let ic = m.push_vert(c, n, Vec2::new(0.5, 1.0));
        if (b - a).cross(c - a).dot(n) >= 0.0 {
            m.push_tri(ia, ib, ic);
        } else {
            m.push_tri(ia, ic, ib);
        }
    };

    // 6 crisp flat faces
    for &sx in &[-1.0f32, 1.0] {
        push_oquad(
            &mut m,
            Vec3::new(sx * hx, -iy, -iz),
            Vec3::new(sx * hx, -iy, iz),
            Vec3::new(sx * hx, iy, iz),
            Vec3::new(sx * hx, iy, -iz),
            Vec3::new(sx, 0.0, 0.0),
        );
    }
    for &sy in &[-1.0f32, 1.0] {
        push_oquad(
            &mut m,
            Vec3::new(-ix, sy * hy, -iz),
            Vec3::new(ix, sy * hy, -iz),
            Vec3::new(ix, sy * hy, iz),
            Vec3::new(-ix, sy * hy, iz),
            Vec3::new(0.0, sy, 0.0),
        );
    }
    for &sz in &[-1.0f32, 1.0] {
        push_oquad(
            &mut m,
            Vec3::new(-ix, -iy, sz * hz),
            Vec3::new(ix, -iy, sz * hz),
            Vec3::new(ix, iy, sz * hz),
            Vec3::new(-ix, iy, sz * hz),
            Vec3::new(0.0, 0.0, sz),
        );
    }

    // 12 machined 45-degree edge bevel quads
    for &sy in &[-1.0f32, 1.0] {
        for &sz in &[-1.0f32, 1.0] {
            push_oquad(
                &mut m,
                Vec3::new(-ix, sy * hy, sz * iz),
                Vec3::new(ix, sy * hy, sz * iz),
                Vec3::new(ix, sy * iy, sz * hz),
                Vec3::new(-ix, sy * iy, sz * hz),
                Vec3::new(0.0, sy, sz),
            );
        }
    }
    for &sx in &[-1.0f32, 1.0] {
        for &sz in &[-1.0f32, 1.0] {
            push_oquad(
                &mut m,
                Vec3::new(sx * hx, -iy, sz * iz),
                Vec3::new(sx * hx, iy, sz * iz),
                Vec3::new(sx * ix, iy, sz * hz),
                Vec3::new(sx * ix, -iy, sz * hz),
                Vec3::new(sx, 0.0, sz),
            );
        }
    }
    for &sx in &[-1.0f32, 1.0] {
        for &sy in &[-1.0f32, 1.0] {
            push_oquad(
                &mut m,
                Vec3::new(sx * hx, sy * iy, -iz),
                Vec3::new(sx * hx, sy * iy, iz),
                Vec3::new(sx * ix, sy * hy, iz),
                Vec3::new(sx * ix, sy * hy, -iz),
                Vec3::new(sx, sy, 0.0),
            );
        }
    }

    // 8 corner bevel triangles
    for &sx in &[-1.0f32, 1.0] {
        for &sy in &[-1.0f32, 1.0] {
            for &sz in &[-1.0f32, 1.0] {
                push_otri(
                    &mut m,
                    Vec3::new(sx * hx, sy * iy, sz * iz),
                    Vec3::new(sx * ix, sy * hy, sz * iz),
                    Vec3::new(sx * ix, sy * iy, sz * hz),
                    Vec3::new(sx, sy, sz),
                );
            }
        }
    }

    m.weld(1e-6);
    super::ensure_outward_winding(&mut m);
    super::smart_uv_unwrap(&mut m, 66.0, 0.008);
    m
}

pub(super) fn make_rounded_box(w: f32, h: f32, d: f32, bevel: f32, seg: u32) -> Mesh {
    let w = w.abs().max(0.0005);
    let h = h.abs().max(0.0005);
    let d = d.abs().max(0.0005);
    let max_r = w.min(h).min(d) * 0.25;
    let r = bevel.clamp(0.0, max_r);
    if r <= 1e-6 {
        return make_box(w, h, d, 1);
    }
    if seg <= 1 {
        return make_chamfered_box(w, h, d, r);
    }
    let s = seg.clamp(2, 6) as usize;
    let (hx, hy, hz) = (w * 0.5, h * 0.5, d * 0.5);
    let (ix, iy, iz) = ((hx - r).max(0.0), (hy - r).max(0.0), (hz - r).max(0.0));

    // 3-zone axis samples keep large flat faces razor-flat even on ultra-thin plates (no marshmallow bloat!)
    let axis_stops = |half: f32, inner: f32| -> Vec<f32> {
        let mut v = Vec::with_capacity(2 * s + 2);
        for k in 0..=s {
            let f = k as f32 / s as f32;
            v.push(-half + (half - inner) * f);
        }
        for k in 0..=s {
            let f = k as f32 / s as f32;
            v.push(inner + (half - inner) * f);
        }
        v
    };
    let xs = axis_stops(hx, ix);
    let ys = axis_stops(hy, iy);
    let zs = axis_stops(hz, iz);

    let project = |p: Vec3| -> (Vec3, Vec3) {
        let clamped = Vec3::new(p.x.clamp(-ix, ix), p.y.clamp(-iy, iy), p.z.clamp(-iz, iz));
        let diff = p - clamped;
        let len = diff.len();
        if len > 1e-7 {
            let n = diff / len;
            (clamped + n * r, n)
        } else {
            (p, Vec3::new(0.0, 1.0, 0.0))
        }
    };

    let mut m = Mesh::new();
    let nu = xs.len();
    let nv = ys.len();
    let nw = zs.len();

    let mut add_grid = |u_len: usize, v_len: usize, make_p: &dyn Fn(usize, usize) -> Vec3, face_n: Vec3| {
        let base = m.positions.len() as u32;
        for iv in 0..v_len {
            for iu in 0..u_len {
                let raw = make_p(iu, iv);
                let (pp, pn) = project(raw);
                let n = if (raw - Vec3::new(raw.x.clamp(-ix, ix), raw.y.clamp(-iy, iy), raw.z.clamp(-iz, iz))).len_sq() > 1e-12 {
                    pn
                } else {
                    face_n
                };
                let uv = Vec2::new(iu as f32 / (u_len - 1) as f32, iv as f32 / (v_len - 1) as f32);
                m.push_vert(pp, n, uv);
            }
        }
        let stride = u_len as u32;
        for iv in 0..(v_len - 1) as u32 {
            for iu in 0..(u_len - 1) as u32 {
                let a = base + iv * stride + iu;
                let b = a + 1;
                let c = a + stride + 1;
                let d = a + stride;
                let pa = Vec3::from_arr(m.positions[a as usize]);
                let pb = Vec3::from_arr(m.positions[b as usize]);
                let pc = Vec3::from_arr(m.positions[c as usize]);
                let pd = Vec3::from_arr(m.positions[d as usize]);
                if (pb - pa).cross(pc - pa).dot(face_n) + (pc - pa).cross(pd - pa).dot(face_n) >= 0.0 {
                    m.push_quad(a, b, c, d);
                } else {
                    m.push_quad(a, d, c, b);
                }
            }
        }
    };

    add_grid(nu, nv, &|iu, iv| Vec3::new(xs[iu], ys[iv], hz), Vec3::new(0.0, 0.0, 1.0));
    add_grid(nu, nv, &|iu, iv| Vec3::new(xs[iu], ys[iv], -hz), Vec3::new(0.0, 0.0, -1.0));
    add_grid(nw, nv, &|iw, iv| Vec3::new(hx, ys[iv], zs[iw]), Vec3::new(1.0, 0.0, 0.0));
    add_grid(nw, nv, &|iw, iv| Vec3::new(-hx, ys[iv], zs[iw]), Vec3::new(-1.0, 0.0, 0.0));
    add_grid(nu, nw, &|iu, iw| Vec3::new(xs[iu], hy, zs[iw]), Vec3::new(0.0, 1.0, 0.0));
    add_grid(nu, nw, &|iu, iw| Vec3::new(xs[iu], -hy, zs[iw]), Vec3::new(0.0, -1.0, 0.0));

    m.weld(1e-6);
    super::ensure_outward_winding(&mut m);
    super::smart_uv_unwrap(&mut m, 66.0, 0.008);
    m
}

// Beveled Cylinder — separate crisp flat caps (ZERO radial star-pinching!) + smooth chamfered rim
pub(super) fn make_rounded_cylinder(rt: f32, rb: f32, h: f32, bevel: f32, seg: u32) -> Mesh {
    let rt = rt.abs().max(0.01);
    let rb = rb.abs().max(0.01);
    let h = h.abs().max(0.012);
    let max_b = ((rt.min(rb) * 0.45).min(h * 0.35)).max(0.004);
    let b = bevel.clamp(0.004, max_b);
    let hh = h * 0.5;
    let r_top_in = (rt - b).max(0.001);
    let r_bot_in = (rb - b).max(0.001);

    // Side wall + beveled rings only (no flat center poles in lathe)
    let pts = vec![
        Vec2::new(r_bot_in, -hh),
        Vec2::new((rb - b * 0.29).max(0.001), -hh + b * 0.29),
        Vec2::new(rb, -hh + b),
        Vec2::new(rt, hh - b),
        Vec2::new((rt - b * 0.29).max(0.001), hh - b * 0.29),
        Vec2::new(r_top_in, hh),
    ];
    let mut m = make_lathe(&pts, seg);

    // Clean separate top flat cap with exact (0,1,0) normals
    let nt = Vec3::new(0.0, 1.0, 0.0);
    let ct = m.push_vert(Vec3::new(0.0, hh, 0.0), nt, Vec2::new(0.5, 0.5));
    let st = m.positions.len() as u32;
    for ix in 0..=seg {
        let (s, c) = ((ix as f32 / seg as f32) * TAU).sin_cos();
        m.push_vert(Vec3::new(c * r_top_in, hh, s * r_top_in), nt, Vec2::new(c * 0.5 + 0.5, s * 0.5 + 0.5));
    }
    for ix in 0..seg { m.push_tri(ct, st + ix + 1, st + ix); }

    // Clean separate bottom flat cap with exact (0,-1,0) normals
    let nb = Vec3::new(0.0, -1.0, 0.0);
    let cb = m.push_vert(Vec3::new(0.0, -hh, 0.0), nb, Vec2::new(0.5, 0.5));
    let sb = m.positions.len() as u32;
    for ix in 0..=seg {
        let (s, c) = ((ix as f32 / seg as f32) * TAU).sin_cos();
        m.push_vert(Vec3::new(c * r_bot_in, -hh, s * r_bot_in), nb, Vec2::new(c * 0.5 + 0.5, s * 0.5 + 0.5));
    }
    for ix in 0..seg { m.push_tri(cb, sb + ix, sb + ix + 1); }

    m
}

pub(super) fn make_spring(r: f32, tube: f32, turns: f32, height: f32) -> Mesh {
    let steps = ((turns.max(0.5) * 24.0) as usize).clamp(16, 240);
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = t * turns * TAU;
        pts.push(Vec3::new(a.cos() * r, (t - 0.5) * height, a.sin() * r));
    }
    make_tube_from_points(&pts, tube, 10, false)
}

// Smooth Bi-Cubic Catmull-Rom Multi-Section Loft (smooth around rings AND along Z + '!' crease support!)
// Format: "z0:x0,y0;x1,y1!;...|z1:x0,y0;..." — every cross-section has matching ring vertex count
pub(super) fn make_loft(spec: &str, subdiv_z: u32, sharp_corners: bool) -> Mesh {
    let mut rings: Vec<Vec<Vec3>> = Vec::new();
    let mut creases: Vec<Vec<bool>> = Vec::new();
    for sec in spec.split('|').filter(|s| !s.trim().is_empty()) {
        let Some((z_str, pts_str)) = sec.trim().split_once(':') else { continue };
        let z: f32 = z_str.trim().parse().unwrap_or(0.0);
        let mut ring = Vec::new();
        let mut cr = Vec::new();
        for pair in pts_str.split(';').filter(|p| !p.trim().is_empty()) {
            let p_clean = pair.trim();
            let is_crease = p_clean.ends_with('!');
            let p_body = p_clean.trim_end_matches('!');
            let mut it = p_body.split(',');
            let x: f32 = it.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0.0);
            let y: f32 = it.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0.0);
            ring.push(Vec3::new(x, y, z));
            cr.push(is_crease);
        }
        if ring.len() >= 3 {
            rings.push(ring);
            creases.push(cr);
        }
    }
    if rings.len() < 2 {
        return make_box(1.0, 1.0, 2.0, 2);
    }
    let all_same = rings.iter().all(|r| r.len() == rings[0].len());
    let (rings, filtered_creases) = if all_same {
        (rings, creases)
    } else {
        // Resample mismatched cross-section rings cleanly by perimeter arc length (e.g. square -> circle duct!)
        let target_len = rings.iter().map(|r| r.len()).max().unwrap_or(16).clamp(12, 64);
        let mut r_out = Vec::with_capacity(rings.len());
        let mut c_out = Vec::with_capacity(rings.len());
        for ring in &rings {
            let n = ring.len();
            let mut cum = Vec::with_capacity(n + 1);
            cum.push(0.0f32);
            let mut tot = 0.0f32;
            for i in 0..n {
                tot += (ring[(i + 1) % n] - ring[i]).len();
                cum.push(tot);
            }
            let tot = tot.max(1e-5);
            let mut nr = Vec::with_capacity(target_len);
            for k in 0..target_len {
                let d = (k as f32 / target_len as f32) * tot;
                let mut seg = 0usize;
                while seg + 1 < n && cum[seg + 1] < d {
                    seg += 1;
                }
                let s0 = cum[seg];
                let s1 = cum[seg + 1];
                let t = if (s1 - s0).abs() > 1e-6 { (d - s0) / (s1 - s0) } else { 0.0 };
                nr.push(ring[seg] + (ring[(seg + 1) % n] - ring[seg]) * t);
            }
            r_out.push(nr);
            c_out.push(vec![false; target_len]);
        }
        // Align cyclic starting index of each ring to the previous ring to eliminate any twist!
        for ri in 1..r_out.len() {
            let prev = &r_out[ri - 1];
            let cur = &r_out[ri];
            let mut best_shift = 0usize;
            let mut best_cost = f32::INFINITY;
            for shift in 0..target_len {
                let mut cost = 0.0f32;
                for k in 0..target_len {
                    let a = prev[k];
                    let b = cur[(k + shift) % target_len];
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    cost += dx * dx + dy * dy;
                }
                if cost < best_cost {
                    best_cost = cost;
                    best_shift = shift;
                }
            }
            if best_shift > 0 {
                r_out[ri].rotate_left(best_shift);
            }
        }
        (r_out, c_out)
    };
    let raw_ring_len = rings[0].len();
    if rings.len() < 2 {
        return make_box(1.0, 1.0, 2.0, 2);
    }

    // 1. Closed Catmull-Rom resampling AROUND each cross-section ring (disabled when sharp_corners=1 for crisp architecture!)
    let ring_steps: usize = if sharp_corners {
        1
    } else if raw_ring_len <= 14 && subdiv_z >= 3 {
        3
    } else if raw_ring_len <= 20 && subdiv_z >= 2 {
        2
    } else {
        1
    };
    let resampled_rings: Vec<Vec<Vec3>> = rings
        .iter()
        .enumerate()
        .map(|(ri, ring)| {
            if ring_steps == 1 {
                return ring.clone();
            }
            let n = ring.len();
            let cr = &filtered_creases[ri];
            let mut out = Vec::with_capacity(n * ring_steps);
            for i in 0..n {
                let p1 = ring[i];
                let p2 = ring[(i + 1) % n];
                let p0 = if cr[i] { p1 } else { ring[(i + n - 1) % n] };
                let p3 = if cr[(i + 1) % n] { p2 } else { ring[(i + 2) % n] };
                for k in 0..ring_steps {
                    let t = k as f32 / ring_steps as f32;
                    if cr[i] && cr[(i + 1) % n] {
                        out.push(p1 + (p2 - p1) * t);
                    } else {
                        out.push(catmull_rom(p0, p1, p2, p3, t));
                    }
                }
            }
            out
        })
        .collect();
    let ring_len = resampled_rings[0].len();

    // 2. Smoothly interpolate rings along Z using Catmull-Rom splines
    let steps = subdiv_z.clamp(1, 8) as usize;
    let n_sec = resampled_rings.len();
    let mut smooth_rings: Vec<Vec<Vec3>> = Vec::new();
    for s in 0..(n_sec - 1) {
        let r0 = &resampled_rings[s.saturating_sub(1)];
        let r1 = &resampled_rings[s];
        let r2 = &resampled_rings[s + 1];
        let r3 = &resampled_rings[(s + 2).min(n_sec - 1)];
        for k in 0..steps {
            let t = k as f32 / steps as f32;
            let mut interp = Vec::with_capacity(ring_len);
            for vi in 0..ring_len {
                interp.push(catmull_rom(r0[vi], r1[vi], r2[vi], r3[vi], t));
            }
            smooth_rings.push(interp);
        }
    }
    smooth_rings.push(resampled_rings[n_sec - 1].clone());

    let mut m = Mesh::new();
    let nr = smooth_rings.len();
    for (ri, ring) in smooth_rings.iter().enumerate() {
        let v = ri as f32 / (nr - 1).max(1) as f32;
        for (vi, &p) in ring.iter().enumerate() {
            let u = vi as f32 / ring_len as f32;
            m.push_vert(p, Vec3::new(0.0, 1.0, 0.0), Vec2::new(u, v));
        }
        // Duplicate seam vertex for clean UV wrap
        m.push_vert(ring[0], Vec3::new(0.0, 1.0, 0.0), Vec2::new(1.0, v));
    }
    let stride = (ring_len + 1) as u32;
    for ri in 0..(nr - 1) as u32 {
        for vi in 0..ring_len as u32 {
            let a = ri * stride + vi;
            let b = a + 1;
            let c = a + stride + 1;
            let d = a + stride;
            m.push_quad(a, b, c, d);
        }
    }

    // Front & back end caps
    for &(ring_idx, flip) in &[(0usize, true), (nr - 1, false)] {
        let ring = &smooth_rings[ring_idx];
        let mut c = Vec3::ZERO;
        for &p in ring { c = c + p; }
        c = c / ring_len as f32;
        let cn = if flip { Vec3::new(0.0, 0.0, -1.0) } else { Vec3::new(0.0, 0.0, 1.0) };
        let ci = m.push_vert(c, cn, Vec2::new(0.5, 0.5));
        let base = m.positions.len() as u32;
        for &p in ring { m.push_vert(p, cn, Vec2::new(p.x * 0.5 + 0.5, p.y * 0.5 + 0.5)); }
        for vi in 0..ring_len as u32 {
            let nxt = (vi + 1) % ring_len as u32;
            if flip { m.push_tri(ci, base + nxt, base + vi); }
            else { m.push_tri(ci, base + vi, base + nxt); }
        }
    }

    if sharp_corners {
        m.compute_autosmooth_normals(42.0);
    } else {
        m.compute_smooth_normals();
    }
    super::ensure_outward_winding(&mut m);
    super::smart_uv_unwrap(&mut m, 66.0, 0.008);
    m
}

pub(super) fn make_tube_from_points(pts: &[Vec3], radius: f32, rseg: u32, closed: bool) -> Mesh {
    let mut m = Mesh::new();
    let n = pts.len();
    if n < 2 { return make_cylinder(radius, radius, 1.0, rseg, 1); }
    let total = if closed { n + 1 } else { n };
    for i in 0..total {
        let idx = i % n;
        let prev = if i == 0 { if closed { pts[n - 1] } else { pts[0] } } else { pts[(i - 1) % n] };
        let next = if i + 1 >= total { if closed { pts[0] } else { pts[n - 1] } } else { pts[(i + 1) % n] };
        let tan = (next - prev).norm();
        let up = if tan.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        let side = tan.cross(up).norm();
        let binorm = side.cross(tan).norm();
        let v = i as f32 / (total - 1).max(1) as f32;
        for j in 0..=rseg {
            let u = j as f32 / rseg as f32;
            let (sa, ca) = (u * TAU).sin_cos();
            let dir = (side * ca + binorm * sa).norm();
            m.push_vert(pts[idx] + dir * radius, dir, Vec2::new(u, v * 4.0));
        }
    }
    let stride = rseg + 1;
    for i in 0..(total - 1) as u32 {
        for j in 0..rseg {
            let a = i * stride + j;
            m.push_quad(a, a + stride, a + stride + 1, a + 1);
        }
    }
    m
}

// Smooth Catmull-Rom 3D Tapered Spline Tube ("x,y,z,r|x,y,z,r|...") with parallel-transport frames & sealed caps
pub(super) fn make_tapered_spline(spec: &str, rseg: u32) -> Mesh {
    let mut raw_p: Vec<Vec3> = Vec::new();
    let mut raw_r: Vec<f32> = Vec::new();
    for tok in spec.split(|c| c == '|' || c == ';').filter(|s| !s.trim().is_empty()) {
        let vals: Vec<f32> = tok.trim().split(',').filter_map(|v| v.trim().parse::<f32>().ok()).collect();
        if vals.len() >= 3 {
            raw_p.push(Vec3::new(vals[0], vals[1], vals[2]));
            raw_r.push(vals.get(3).copied().unwrap_or(0.08).max(0.002));
        }
    }
    if raw_p.len() < 2 {
        return make_cylinder(0.05, 0.1, 1.0, rseg, 1);
    }
    let steps = 5usize;
    let n_in = raw_p.len();
    let mut pts: Vec<Vec3> = Vec::with_capacity((n_in - 1) * steps + 1);
    let mut rads: Vec<f32> = Vec::with_capacity((n_in - 1) * steps + 1);
    for i in 0..(n_in - 1) {
        let p0 = raw_p[i.saturating_sub(1)];
        let p1 = raw_p[i];
        let p2 = raw_p[i + 1];
        let p3 = raw_p[(i + 2).min(n_in - 1)];
        let r0 = raw_r[i.saturating_sub(1)];
        let r1 = raw_r[i];
        let r2 = raw_r[i + 1];
        let r3 = raw_r[(i + 2).min(n_in - 1)];
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            pts.push(catmull_rom(p0, p1, p2, p3, t));
            let t2 = t * t;
            let t3 = t2 * t;
            let rv = 0.5 * ((2.0 * r1) + (r2 - r0) * t + (2.0 * r0 - 5.0 * r1 + 4.0 * r2 - r3) * t2 + (-r0 + 3.0 * r1 - 3.0 * r2 + r3) * t3);
            rads.push(rv.max(0.002));
        }
    }
    pts.push(raw_p[n_in - 1]);
    rads.push(raw_r[n_in - 1]);

    let mut m = Mesh::new();
    let n = pts.len();
    let rs = rseg.clamp(6, 28);
    let mut prev_tan = (pts[1] - pts[0]).norm();
    let init_up = if prev_tan.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let mut side = prev_tan.cross(init_up).norm();

    for i in 0..n {
        let prev = pts[i.saturating_sub(1)];
        let next = pts[(i + 1).min(n - 1)];
        let tan = (next - prev).norm();
        // Parallel-transport side vector to eliminate sudden flipping
        let proj = side - tan * side.dot(tan);
        if proj.len() > 1e-4 {
            side = proj.norm();
        } else {
            let up = if tan.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
            side = tan.cross(up).norm();
        }
        prev_tan = tan;
        let _ = prev_tan;
        let binorm = side.cross(tan).norm();
        let v = i as f32 / (n - 1).max(1) as f32;
        let r = rads[i];
        for j in 0..=rs {
            let u = j as f32 / rs as f32;
            let (sa, ca) = (u * TAU).sin_cos();
            let dir = (side * ca + binorm * sa).norm();
            m.push_vert(pts[i] + dir * r, dir, Vec2::new(u, v * 3.0));
        }
    }
    let stride = rs + 1;
    for i in 0..(n - 1) as u32 {
        for j in 0..rs {
            let a = i * stride + j;
            m.push_quad(a, a + stride, a + stride + 1, a + 1);
        }
    }
    // Seal start & end caps cleanly with outward CCW winding
    for &(ring_i, flip) in &[(0usize, true), (n - 1, false)] {
        let tan = if flip { (pts[0] - pts[1]).norm() } else { (pts[n - 1] - pts[n - 2]).norm() };
        let ci = m.push_vert(pts[ring_i], tan, Vec2::new(0.5, 0.5));
        let base = ring_i as u32 * stride;
        for j in 0..rs {
            if flip { m.push_tri(ci, base + j, base + j + 1); }
            else { m.push_tri(ci, base + j + 1, base + j); }
        }
    }
    m.compute_smooth_normals();
    super::ensure_outward_winding(&mut m);
    m
}

pub(super) fn make_terrain(w: f32, d: f32, amp: f32, scale: f32, seg: u32, seed: i32) -> Mesh {
    let mut m = make_plane(w, d, seg, seg);
    for p in &mut m.positions {
        p[1] = fbm3(p[0] * scale, 0.5, p[2] * scale, seed) * amp;
    }
    m.compute_smooth_normals();
    m
}

pub(super) fn make_gear_from_params(params: &[String]) -> Mesh {
    let mut pos_vals: Vec<f32> = Vec::new();
    let mut teeth_opt: Option<u32> = None;
    let mut r_opt: Option<f32> = None;
    let mut h_opt: Option<f32> = None;
    let mut bore_opt: Option<f32> = None;
    let mut spokes_opt: Option<u32> = None;
    let mut bevel_opt: Option<f32> = None;

    for tok in params {
        if let Some((k, v)) = tok.split_once('=') {
            match k.to_ascii_lowercase().as_str() {
                "teeth" | "t" | "n" => teeth_opt = v.parse::<u32>().ok(),
                "r" | "rad" | "radius" => r_opt = v.parse::<f32>().ok(),
                "h" | "thick" | "thickness" | "depth" | "d" => h_opt = v.parse::<f32>().ok(),
                "bore" | "hole" | "inner" | "ri" => bore_opt = v.parse::<f32>().ok(),
                "spokes" | "spoke" => spokes_opt = v.parse::<u32>().ok(),
                "bevel" | "bev" => bevel_opt = v.parse::<f32>().ok(),
                _ => {}
            }
        } else {
            for part in tok.split(',') {
                if let Ok(v) = part.trim().parse::<f32>() {
                    pos_vals.push(v);
                }
            }
        }
    }

    let teeth = teeth_opt
        .unwrap_or_else(|| pos_vals.first().copied().unwrap_or(12.0).round().max(4.0) as u32)
        .clamp(4, 64);
    let radius = r_opt
        .unwrap_or_else(|| pos_vals.get(1).copied().unwrap_or(0.8))
        .max(0.01);
    let height = h_opt
        .unwrap_or_else(|| pos_vals.get(2).copied().unwrap_or(0.25))
        .max(0.004);
    let bore = bore_opt
        .unwrap_or_else(|| pos_vals.get(3).copied().unwrap_or(0.0))
        .clamp(0.0, radius * 0.65);
    let spokes = spokes_opt
        .unwrap_or_else(|| pos_vals.get(4).copied().unwrap_or(0.0).round().max(0.0) as u32)
        .min(12);
    let bevel = bevel_opt.unwrap_or(0.0).clamp(0.0, height * 0.35);

    make_gear_ex(teeth, radius, height, bore, spokes, bevel)
}

pub(super) fn make_gear_ex(teeth: u32, radius: f32, height: f32, bore: f32, spokes: u32, bevel: f32) -> Mesh {
    let n = teeth.clamp(4, 64);
    let inner = radius * 0.79;
    let mut pts = Vec::with_capacity((n * 4) as usize);
    for i in 0..n {
        let a0 = (i as f32 / n as f32) * TAU;
        let a1 = ((i as f32 + 0.22) / n as f32) * TAU;
        let a2 = ((i as f32 + 0.48) / n as f32) * TAU;
        let a3 = ((i as f32 + 0.72) / n as f32) * TAU;
        pts.push(Vec2::new(a0.cos() * inner, a0.sin() * inner));
        pts.push(Vec2::new(a1.cos() * radius, a1.sin() * radius));
        pts.push(Vec2::new(a2.cos() * radius, a2.sin() * radius));
        pts.push(Vec2::new(a3.cos() * inner, a3.sin() * inner));
    }

    let mut holes: Vec<Vec<Vec2>> = Vec::new();
    let hub_r = if spokes > 0 {
        (bore * 1.55).max(radius * 0.28).min(inner * 0.55)
    } else {
        bore
    };
    let rim_in_r = (inner * 0.78).max(hub_r + radius * 0.08);

    if bore > 0.002 {
        let bseg = 24usize;
        let mut hole = Vec::with_capacity(bseg);
        for i in 0..bseg {
            let a = (i as f32 / bseg as f32) * TAU;
            hole.push(Vec2::new(a.cos() * bore, a.sin() * bore));
        }
        holes.push(hole);
    }

    if spokes >= 2 && rim_in_r > hub_r + radius * 0.06 {
        let s_n = spokes as usize;
        let step = TAU / s_n as f32;
        let half_spoke = (step * 0.16).min(0.28);
        let arc_steps = 5usize;
        for si in 0..s_n {
            let a_start = si as f32 * step + half_spoke;
            let a_end = (si + 1) as f32 * step - half_spoke;
            if a_end <= a_start + 0.08 {
                continue;
            }
            let mut win = Vec::with_capacity((arc_steps + 1) * 2);
            for k in 0..=arc_steps {
                let a = a_start + (a_end - a_start) * (k as f32 / arc_steps as f32);
                win.push(Vec2::new(a.cos() * rim_in_r, a.sin() * rim_in_r));
            }
            for k in (0..=arc_steps).rev() {
                let a = a_start + (a_end - a_start) * (k as f32 / arc_steps as f32);
                win.push(Vec2::new(a.cos() * hub_r, a.sin() * hub_r));
            }
            holes.push(win);
        }
    }

    let mut m = if holes.is_empty() {
        make_extrude(&pts, height)
    } else {
        super::cad_prims::make_extrude2d_holes(&pts, &holes, height)
    };
    if bevel > 0.0005 {
        super::bevel::bevel_mesh_edges(&mut m, bevel, 35.0);
        super::bevel::compute_weighted_normals(&mut m, 22.0);
    } else {
        super::bevel::compute_weighted_normals(&mut m, 40.0);
    }
    m
}

pub(super) fn make_arch(w: f32, h: f32, d: f32, thick: f32) -> Mesh {
    let mut m = Mesh::new();
    let hw = w * 0.5;
    let t = thick.clamp(0.05, hw * 0.8);
    let r_out = hw;
    let r_in = (hw - t).max(0.05);
    let wall_h = (h - r_out).max(0.1);
    let mut lp = make_box(t, wall_h, d, 1);
    lp.transform(Mat4::from_trs([-hw + t * 0.5, wall_h * 0.5, 0.0], [0.0; 3], [1.0; 3]));
    m.merge(&lp);
    let mut rp = make_box(t, wall_h, d, 1);
    rp.transform(Mat4::from_trs([hw - t * 0.5, wall_h * 0.5, 0.0], [0.0; 3], [1.0; 3]));
    m.merge(&rp);
    let segs = 12u32;
    let r_mid = (r_out + r_in) * 0.5;
    let seg_len = (PI * r_out / segs as f32) * 1.08;
    for i in 0..segs {
        let ang = ((i as f32 + 0.5) / segs as f32) * PI;
        let x = ang.cos() * r_mid;
        let y = wall_h + ang.sin() * r_mid;
        let mut blk = make_box(seg_len, t, d, 1);
        blk.transform(Mat4::from_trs([x, y, 0.0], [0.0, 0.0, (ang - PI * 0.5).to_degrees()], [1.0; 3]));
        m.merge(&blk);
    }
    m
}

pub(super) fn make_stairs(steps: u32, w: f32, h: f32, d: f32) -> Mesh {
    let n = steps.clamp(2, 32);
    let step_h = h / n as f32;
    let step_d = d / n as f32;
    let mut m = Mesh::new();
    for i in 0..n {
        let ch = step_h * (i + 1) as f32;
        let mut blk = make_box(w, ch, step_d, 1);
        blk.transform(Mat4::from_trs([0.0, ch * 0.5, -d * 0.5 + step_d * (i as f32 + 0.5)], [0.0; 3], [1.0; 3]));
        m.merge(&blk);
    }
    m
}

// Compact 5x7 bitmap 3D typography (zero font files needed!)
pub fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0b01110,0b10001,0b10001,0b11111,0b10001,0b10001,0b10001],
        'B' => [0b11110,0b10001,0b10001,0b11110,0b10001,0b10001,0b11110],
        'C' => [0b01110,0b10001,0b10000,0b10000,0b10000,0b10001,0b01110],
        'D' => [0b11100,0b10010,0b10001,0b10001,0b10001,0b10010,0b11100],
        'E' => [0b11111,0b10000,0b10000,0b11110,0b10000,0b10000,0b11111],
        'F' => [0b11111,0b10000,0b10000,0b11110,0b10000,0b10000,0b10000],
        'G' => [0b01110,0b10001,0b10000,0b10111,0b10001,0b10001,0b01110],
        'H' => [0b10001,0b10001,0b10001,0b11111,0b10001,0b10001,0b10001],
        'I' => [0b01110,0b00100,0b00100,0b00100,0b00100,0b00100,0b01110],
        'J' => [0b00111,0b00010,0b00010,0b00010,0b10010,0b10010,0b01100],
        'K' => [0b10001,0b10010,0b10100,0b11000,0b10100,0b10010,0b10001],
        'L' => [0b10000,0b10000,0b10000,0b10000,0b10000,0b10000,0b11111],
        'M' => [0b10001,0b11011,0b10101,0b10101,0b10001,0b10001,0b10001],
        'N' => [0b10001,0b11001,0b10101,0b10011,0b10001,0b10001,0b10001],
        'O' | '0' => [0b01110,0b10001,0b10001,0b10001,0b10001,0b10001,0b01110],
        'P' => [0b11110,0b10001,0b10001,0b11110,0b10000,0b10000,0b10000],
        'Q' => [0b01110,0b10001,0b10001,0b10001,0b10101,0b10010,0b01101],
        'R' => [0b11110,0b10001,0b10001,0b11110,0b10100,0b10010,0b10001],
        'S' => [0b01111,0b10000,0b10000,0b01110,0b00001,0b00001,0b11110],
        'T' => [0b11111,0b00100,0b00100,0b00100,0b00100,0b00100,0b00100],
        'U' => [0b10001,0b10001,0b10001,0b10001,0b10001,0b10001,0b01110],
        'V' => [0b10001,0b10001,0b10001,0b10001,0b10001,0b01010,0b00100],
        'W' => [0b10001,0b10001,0b10001,0b10101,0b10101,0b11011,0b10001],
        'X' => [0b10001,0b10001,0b01010,0b00100,0b01010,0b10001,0b10001],
        'Y' => [0b10001,0b10001,0b01010,0b00100,0b00100,0b00100,0b00100],
        'Z' => [0b11111,0b00001,0b00010,0b00100,0b01000,0b10000,0b11111],
        '1' => [0b00100,0b01100,0b00100,0b00100,0b00100,0b00100,0b01110],
        '2' => [0b01110,0b10001,0b00001,0b00110,0b01000,0b10000,0b11111],
        '3' => [0b11110,0b00001,0b00001,0b01110,0b00001,0b00001,0b11110],
        '4' => [0b10010,0b10010,0b10010,0b11111,0b00010,0b00010,0b00010],
        '5' => [0b11111,0b10000,0b11110,0b00001,0b00001,0b10001,0b01110],
        '6' => [0b01110,0b10000,0b11110,0b10001,0b10001,0b10001,0b01110],
        '7' => [0b11111,0b00001,0b00010,0b00100,0b01000,0b01000,0b01000],
        '8' => [0b01110,0b10001,0b10001,0b01110,0b10001,0b10001,0b01110],
        '9' => [0b01110,0b10001,0b10001,0b01111,0b00001,0b00001,0b01110],
        '-' => [0,0,0,0b11111,0,0,0],
        '!' => [0b00100,0b00100,0b00100,0b00100,0b00100,0,0b00100],
        '.' => [0,0,0,0,0,0,0b00100],
        _ => [0; 7],
    }
}

pub(super) fn make_text3d(text: &str, depth: f32, size: f32) -> Mesh {
    let mut m = Mesh::new();
    let s = (size / 7.0).max(0.04);
    let chars: Vec<char> = text.chars().take(32).collect();
    let total_w = chars.len() as f32 * 6.0 * s;
    let start_x = -total_w * 0.5;
    let cell = make_box(s * 1.02, s * 1.02, depth.max(0.05), 1);

    for (ci, ch) in chars.into_iter().enumerate() {
        let rows = glyph_5x7(ch);
        let cx = start_x + ci as f32 * 6.0 * s;
        for (ry, &bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits & (1 << (4 - rx))) != 0 {
                    let mut b = cell.clone();
                    b.transform(Mat4::from_trs(
                        [cx + rx as f32 * s, (6 - ry) as f32 * s, 0.0],
                        [0.0; 3],
                        [1.0; 3],
                    ));
                    m.merge(&b);
                }
            }
        }
    }
    m
}

// --- AAA VFX Geometry Primitives (clean continuous UVs for scrolling/polar shaders) ---
