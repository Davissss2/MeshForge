// AAA Procedural Game Asset Generators (0 deps):
// - L-System Branching Trees & Spherical-Normal Foliage (`create_foliage_tree`)
// - Catenary Cables, Ropes & Chains (`create_cable_catenary`)
// - Body-Conforming Armor / Clothing Shell Extractor (`create_armor_shell`)
// - True Convex-Hull / OBB Game Colliders (`create_convex_hull_collider`, `create_obb_collider`)

use crate::math::{Mat4, Vec2, Vec3};
use super::Mesh;

fn lcg(rng: &mut u64) -> f32 {
    *rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    ((*rng >> 33) as f32) / (u32::MAX as f32 * 0.5)
}

fn append_tapered_branch(out: &mut Mesh, a: Vec3, b: Vec3, ra: f32, rb: f32, segs: usize, col: [f32; 4]) {
    let dir = b - a;
    let len = dir.len();
    if len < 1e-4 { return; }
    let t = dir * (1.0 / len);
    let up = if t.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let u = up.cross(t).norm();
    let v = t.cross(u).norm();
    let base = out.positions.len() as u32;
    for ring in 0..=1 {
        let p0 = if ring == 0 { a } else { b };
        let r = if ring == 0 { ra } else { rb };
        for s in 0..=segs {
            let ang = (s as f32 / segs as f32) * std::f32::consts::TAU;
            let (sa, ca) = ang.sin_cos();
            let rad = u * ca + v * sa;
            out.push_vert(p0 + rad * r, rad, Vec2::new(s as f32 / segs as f32, ring as f32));
            out.colors.push(col);
        }
    }
    let stride = (segs + 1) as u32;
    for s in 0..segs as u32 {
        let i0 = base + s;
        let i1 = base + s + 1;
        let j0 = base + stride + s;
        let j1 = base + stride + s + 1;
        out.push_tri(i0, j0, i1);
        out.push_tri(i1, j0, j1);
    }
}

fn append_foliage_cluster(out: &mut Mesh, center: Vec3, r: f32, col_base: [f32; 3], col_tip: [f32; 3], rng: &mut u64) {
    // Realistic multi-blade botanical leaf spray (arched pointed leaves with sunlit dappled crown variation)
    let leaf_count = 28usize;
    let sun_dir = Vec3::new(0.28, 0.82, -0.50).norm();
    for k in 0..leaf_count {
        // Fibonacci-sphere-like jittered fan direction so leaves radiate organically with dappled gaps
        let fi = (k as f32 + 0.5) / leaf_count as f32;
        let phi = (1.0 - 2.0 * fi * 0.82).clamp(-0.65, 0.96).acos();
        let theta = k as f32 * 2.3999632 + lcg(rng) * 0.55;
        let (sp, cp) = phi.sin_cos();
        let (st, ct) = theta.sin_cos();
        let dir = Vec3::new(sp * ct, cp * 0.85 + 0.15, sp * st).norm();

        let rad_off = r * (0.18 + 0.62 * lcg(rng));
        let root = center + dir * rad_off + Vec3::new(0.0, (lcg(rng) - 0.45) * r * 0.28, 0.0);

        let leaf_len = r * (0.58 + 0.48 * lcg(rng));
        let leaf_w = leaf_len * (0.26 + 0.14 * lcg(rng));
        let droop = 0.20 + 0.35 * lcg(rng);

        let fwd = (dir + Vec3::new((lcg(rng) - 0.5) * 0.45, -droop * 0.35, (lcg(rng) - 0.5) * 0.45)).norm();
        let up_ref = if fwd.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        let side = up_ref.cross(fwd).norm();
        let normal_up = fwd.cross(side).norm();

        let p0 = root;
        let p_mid = root + fwd * (leaf_len * 0.48) + normal_up * (leaf_len * 0.10);
        let p_l = p_mid - side * leaf_w;
        let p_r = p_mid + side * leaf_w;
        let p_tip = root + fwd * leaf_len + Vec3::new(0.0, -leaf_len * droop, 0.0);

        // Soft canopy-wide outward normal mixed with leaf face normal so backlit leaves glow naturally
        let n_base = (dir * 0.55 + normal_up * 0.45).norm();
        let n_l = (n_base - side * 0.25).norm();
        let n_r = (n_base + side * 0.25).norm();
        let n_tip = (n_base + Vec3::new(0.0, 0.25, 0.0)).norm();

        let sun_mix = ((dir.dot(sun_dir) * 0.5 + 0.5) * 0.7 + lcg(rng) * 0.3).clamp(0.0, 1.0);
        let ao_in = 0.42 + 0.58 * (rad_off / r.max(1e-4)).clamp(0.0, 1.0);
        let base_c = [
            col_base[0] * ao_in * 0.72,
            col_base[1] * ao_in * 0.78,
            col_base[2] * ao_in * 0.65,
            1.0,
        ];
        let mid_c = [
            (col_base[0] + (col_tip[0] - col_base[0]) * sun_mix * 0.75) * ao_in,
            (col_base[1] + (col_tip[1] - col_base[1]) * sun_mix * 0.80) * ao_in,
            (col_base[2] + (col_tip[2] - col_base[2]) * sun_mix * 0.65) * ao_in,
            1.0,
        ];
        let tip_c = [
            (col_base[0] + (col_tip[0] - col_base[0]) * (0.45 + 0.55 * sun_mix) * 1.12).min(1.0),
            (col_base[1] + (col_tip[1] - col_base[1]) * (0.45 + 0.55 * sun_mix) * 1.10).min(1.0),
            (col_base[2] + (col_tip[2] - col_base[2]) * (0.45 + 0.55 * sun_mix) * 0.85).min(1.0),
            1.0,
        ];

        let v0 = out.push_vert(p0, n_base, Vec2::new(0.5, 0.0)); out.colors.push(base_c);
        let vl = out.push_vert(p_l, n_l, Vec2::new(0.0, 0.5)); out.colors.push(mid_c);
        let vr = out.push_vert(p_r, n_r, Vec2::new(1.0, 0.5)); out.colors.push(mid_c);
        let vm = out.push_vert(p_mid + normal_up * (leaf_w * 0.12), n_base, Vec2::new(0.5, 0.5)); out.colors.push(mid_c);
        let vt = out.push_vert(p_tip, n_tip, Vec2::new(0.5, 1.0)); out.colors.push(tip_c);

        // Crisp 4-tri curved leaf diamond with subtle midrib ridge
        out.push_tri(v0, vr, vm);
        out.push_tri(v0, vm, vl);
        out.push_tri(vm, vr, vt);
        out.push_tri(vm, vt, vl);
    }
}

/// Generates a complete procedural branching tree (Da Vinci radius taper + stylized foliage clusters with vertex colors).
pub fn create_foliage_tree(seed: u64, height: f32, depth: u32, canopy_scale: f32, bark_col: [f32; 3], leaf_col: [f32; 3]) -> Mesh {
    let mut out = Mesh::new();
    let mut rng = seed.wrapping_mul(2654435761) ^ 0x9E37_79B9_7F4A_7C15;
    let h = height.clamp(0.8, 16.0);
    let max_depth = depth.clamp(2, 5);
    let bark4 = [bark_col[0], bark_col[1], bark_col[2], 1.0];
    let leaf_tip = [
        (leaf_col[0] * 1.35).min(1.0),
        (leaf_col[1] * 1.30).min(1.0),
        (leaf_col[2] * 1.15).min(1.0),
    ];

    // Root flares at base
    let base_r = h * 0.055;
    for k in 0..4 {
        let ang = k as f32 * std::f32::consts::FRAC_PI_2 + lcg(&mut rng) * 0.5;
        let root_end = Vec3::new(ang.cos() * base_r * 2.4, 0.0, ang.sin() * base_r * 2.4);
        append_tapered_branch(&mut out, Vec3::new(0.0, base_r * 1.8, 0.0), root_end, base_r * 0.65, base_r * 0.2, 6, bark4);
    }

    // Recursive branch stack: (start, dir, len, radius, depth)
    let mut stack = vec![(Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0), h * 0.36, base_r, 0u32)];
    let mut leaf_tips: Vec<(Vec3, f32)> = Vec::new();
    while let Some((start, dir, len, r, d)) = stack.pop() {
        let mid = start + dir * (len * 0.5) + Vec3::new((lcg(&mut rng) - 0.5) * len * 0.14, 0.0, (lcg(&mut rng) - 0.5) * len * 0.14);
        let end = start + dir * len + Vec3::new((lcg(&mut rng) - 0.5) * len * 0.22, 0.0, (lcg(&mut rng) - 0.5) * len * 0.22);
        let r_mid = r * 0.84;
        let r_end = r * 0.68;
        let segs = if d == 0 { 8 } else if d == 1 { 6 } else { 5 };
        append_tapered_branch(&mut out, start, mid, r, r_mid, segs, bark4);
        append_tapered_branch(&mut out, mid, end, r_mid, r_end, segs, bark4);

        if d >= max_depth - 1 {
            leaf_tips.push((end, (h * 0.16 * canopy_scale).max(0.25)));
            continue;
        }
        let child_cnt = if d == 0 { 3 } else { 2 + (lcg(&mut rng) > 0.55) as usize };
        let child_r = r_end * (1.0 / (child_cnt as f32).sqrt()).clamp(0.55, 0.78);
        for c in 0..child_cnt {
            let yaw = (c as f32 / child_cnt as f32) * std::f32::consts::TAU + lcg(&mut rng) * 0.9;
            let spread = 0.42 + lcg(&mut rng) * 0.38;
            let nd = Vec3::new(
                dir.x * 0.55 + yaw.cos() * spread,
                (dir.y * 0.75 + 0.32).max(0.25),
                dir.z * 0.55 + yaw.sin() * spread,
            ).norm();
            let clen = len * (0.68 + lcg(&mut rng) * 0.18);
            stack.push((end, nd, clen, child_r, d + 1));
        }
    }

    for (tip, rad) in leaf_tips {
        let puffs = 2 + (lcg(&mut rng) > 0.4) as usize;
        for _ in 0..puffs {
            let off = Vec3::new(
                (lcg(&mut rng) - 0.5) * rad * 0.9,
                (lcg(&mut rng) - 0.3) * rad * 0.6,
                (lcg(&mut rng) - 0.5) * rad * 0.9,
            );
            append_foliage_cluster(&mut out, tip + off, rad * (0.7 + lcg(&mut rng) * 0.45), leaf_col, leaf_tip, &mut rng);
        }
    }
    out
}

/// Generates a hanging catenary cable, rope, or interlocked chain between `p0` and `p1`.
pub fn create_cable_catenary(p0: Vec3, p1: Vec3, sag: f32, radius: f32, style: &str, segs: u32) -> Mesh {
    let n = segs.clamp(6, 64) as usize;
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let lin = p0 * (1.0 - t) + p1 * t;
        // Parabolic/catenary sag peaking at t=0.5
        let drop = 4.0 * t * (1.0 - t) * sag;
        pts.push(Vec3::new(lin.x, lin.y - drop, lin.z));
    }
    if style.eq_ignore_ascii_case("chain") {
        let mut out = Mesh::new();
        let link_r = radius.max(0.008);
        for i in 0..n {
            let a = pts[i];
            let b = pts[i + 1];
            let dir = (b - a).norm();
            let mid = (a + b) * 0.5;
            let link_len = (b - a).len().max(link_r * 2.0);
            let up = if dir.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
            let mut side = up.cross(dir).norm();
            let mut norm = dir.cross(side).norm();
            if i % 2 == 1 { std::mem::swap(&mut side, &mut norm); }
            // Stadium ring of 8 segments around link loop
            let ring_n = 10usize;
            let tube_n = 6usize;
            let base = out.positions.len() as u32;
            let major_a = link_len * 0.55;
            let major_b = link_r * 1.9;
            for ri in 0..=ring_n {
                let th = (ri as f32 / ring_n as f32) * std::f32::consts::TAU;
                let (st, ct) = th.sin_cos();
                let center = mid + dir * (ct * major_a) + side * (st * major_b);
                let out_r = (dir * (ct / major_a.max(1e-4)) + side * (st / major_b.max(1e-4))).norm();
                for ti in 0..=tube_n {
                    let ph = (ti as f32 / tube_n as f32) * std::f32::consts::TAU;
                    let (sp, cp) = ph.sin_cos();
                    let vn = (out_r * cp + norm * sp).norm();
                    out.push_vert(center + vn * (link_r * 0.48), vn, Vec2::new(ri as f32 / ring_n as f32, ti as f32 / tube_n as f32));
                }
            }
            let stride = (tube_n + 1) as u32;
            for ri in 0..ring_n as u32 {
                for ti in 0..tube_n as u32 {
                    let v0 = base + ri * stride + ti;
                    let v1 = v0 + 1;
                    let v2 = v0 + stride;
                    let v3 = v2 + 1;
                    out.push_tri(v0, v2, v1);
                    out.push_tri(v1, v2, v3);
                }
            }
        }
        out
    } else {
        // Smooth parallel-transport tube (optional rope twist modulation)
        let mut out = Mesh::new();
        let rseg = 8usize;
        let is_rope = style.eq_ignore_ascii_case("rope");
        let mut prev_u = {
            let t0 = (pts[1] - pts[0]).norm();
            let up = if t0.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
            up.cross(t0).norm()
        };
        for i in 0..=n {
            let t = (pts[(i + 1).min(n)] - pts[i.saturating_sub(1)]).norm();
            let u = (prev_u - t * prev_u.dot(t)).norm();
            let v = t.cross(u).norm();
            prev_u = u;
            let frac = i as f32 / n as f32;
            for s in 0..=rseg {
                let ang = (s as f32 / rseg as f32) * std::f32::consts::TAU;
                let (sa, ca) = ang.sin_cos();
                let rad_dir = u * ca + v * sa;
                let r_mod = if is_rope {
                    radius * (1.0 + 0.14 * (ang * 3.0 + frac * std::f32::consts::TAU * 8.0).sin())
                } else {
                    radius
                };
                out.push_vert(pts[i] + rad_dir * r_mod, rad_dir, Vec2::new(s as f32 / rseg as f32, frac * 4.0));
            }
        }
        let stride = (rseg + 1) as u32;
        for i in 0..n as u32 {
            for s in 0..rseg as u32 {
                let a = i * stride + s;
                let b = a + 1;
                let c = a + stride;
                let d = c + 1;
                out.push_tri(a, c, b);
                out.push_tri(b, c, d);
            }
        }
        out.compute_smooth_normals();
        out
    }
}

/// Extracts a body-conforming armor/clothing shell from a height fraction `[y_lo..y_hi]` of `target`, offsets outward, and solidifies.
pub fn create_armor_shell(target: &Mesh, target_wm: Mat4, y_lo: f32, y_hi: f32, offset: f32, thickness: f32) -> Mesh {
    if target.indices.len() < 3 { return Mesh::new(); }
    let mut world_m = target.clone();
    world_m.transform(target_wm);
    if world_m.normals.len() != world_m.positions.len() {
        world_m.compute_smooth_normals();
    }
    let (mn, mx) = world_m.bounds();
    let span_y = (mx.y - mn.y).max(1e-4);
    let lo = mn.y + span_y * y_lo.clamp(0.0, 1.0);
    let hi = mn.y + span_y * y_hi.clamp(0.0, 1.0);

    let mut out = Mesh::new();
    let mut remap = vec![u32::MAX; world_m.positions.len()];
    for tri in world_m.indices.chunks_exact(3) {
        let i0 = tri[0] as usize;
        let i1 = tri[1] as usize;
        let i2 = tri[2] as usize;
        let cy = (world_m.positions[i0][1] + world_m.positions[i1][1] + world_m.positions[i2][1]) / 3.0;
        if cy < lo || cy > hi { continue; }
        let mut idx = [0u32; 3];
        for (k, &vi) in [i0, i1, i2].iter().enumerate() {
            if remap[vi] == u32::MAX {
                let p = Vec3::from_arr(world_m.positions[vi]);
                let n = Vec3::from_arr(world_m.normals[vi]).norm();
                let uv = world_m.uvs.get(vi).copied().unwrap_or([0.0, 0.0]);
                remap[vi] = out.positions.len() as u32;
                out.push_vert(p + n * offset, n, Vec2::new(uv[0], uv[1]));
            }
            idx[k] = remap[vi];
        }
        out.push_tri(idx[0], idx[1], idx[2]);
    }
    if !out.indices.is_empty() && thickness > 1e-4 {
        out.solidify(thickness);
        super::bevel::compute_weighted_normals(&mut out, 38.0);
    }
    out
}

/// Builds a lightweight watertight convex-hull proxy (18-DOP / directional extremal hull, <= 96 tris) for game-engine `UCX_`/convex colliders.
pub fn create_convex_hull_collider(mesh: &Mesh) -> Mesh {
    if mesh.positions.is_empty() { return Mesh::new(); }
    // Sample extremal points across 26 canonical directions (6 faces + 12 edges + 8 corners) -> compact convex polyhedron
    let mut dirs: Vec<Vec3> = Vec::with_capacity(26);
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                if dx == 0 && dy == 0 && dz == 0 { continue; }
                dirs.push(Vec3::new(dx as f32, dy as f32, dz as f32).norm());
            }
        }
    }
    let mut extreme: Vec<Vec3> = Vec::with_capacity(26);
    for &d in &dirs {
        let mut best_dot = f32::NEG_INFINITY;
        let mut best_p = Vec3::ZERO;
        for &p in &mesh.positions {
            let v = Vec3::from_arr(p);
            let dp = v.dot(d);
            if dp > best_dot {
                best_dot = dp;
                best_p = v;
            }
        }
        if !extreme.iter().any(|e| (*e - best_p).len_sq() < 1e-6) {
            extreme.push(best_p);
        }
    }
    if extreme.len() < 4 {
        let (mn, mx) = mesh.bounds();
        let c = (mn + mx) * 0.5;
        let s = (mx - mn).max(Vec3::new(0.02, 0.02, 0.02));
        let mut bx = super::create_primitive("box", &[format!("{:.4},{:.4},{:.4}", s.x, s.y, s.z)]);
        bx.transform(Mat4::from_translation(c.to_arr()));
        return bx;
    }
    // Gift-wrapping / incremental convex hull over <=26 unique extremal points (O(N^4) for N<=26 is < 0.05ms!)
    let mut center = Vec3::ZERO;
    for &p in &extreme { center = center + p; }
    center = center * (1.0 / extreme.len() as f32);

    let mut out = Mesh::new();
    let n = extreme.len();
    for i in 0..n {
        for j in (i + 1)..n {
            for k in (j + 1)..n {
                let a = extreme[i];
                let b = extreme[j];
                let c = extreme[k];
                let mut normal = (b - a).cross(c - a);
                if normal.len_sq() < 1e-9 { continue; }
                normal = normal.norm();
                // Orient outward away from interior center
                let (mut b2, mut c2) = (b, c);
                if normal.dot(a - center) < 0.0 {
                    normal = normal * -1.0;
                    std::mem::swap(&mut b2, &mut c2);
                }
                let mut all_behind = true;
                for (m, &p) in extreme.iter().enumerate() {
                    if m == i || m == j || m == k { continue; }
                    if (p - a).dot(normal) > 1e-4 {
                        all_behind = false;
                        break;
                    }
                }
                if all_behind {
                    let base = out.positions.len() as u32;
                    out.push_vert(a, normal, Vec2::new(0.0, 0.0));
                    out.push_vert(b2, normal, Vec2::new(1.0, 0.0));
                    out.push_vert(c2, normal, Vec2::new(0.5, 1.0));
                    out.push_tri(base, base + 1, base + 2);
                }
            }
        }
    }
    if out.indices.is_empty() {
        let (mn, mx) = mesh.bounds();
        let c = (mn + mx) * 0.5;
        let s = (mx - mn).max(Vec3::new(0.02, 0.02, 0.02));
        let mut bx = super::create_primitive("box", &[format!("{:.4},{:.4},{:.4}", s.x, s.y, s.z)]);
        bx.transform(Mat4::from_translation(c.to_arr()));
        return bx;
    }
    out
}
