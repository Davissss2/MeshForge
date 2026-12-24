// Clean-Room Watertight Polygonal Modeling Operations:
// - 2D Ear-Clipping Triangulation + Hole Bridging (reused by extrude2d, bisect, inset)
// - Shell / Hollowing with semantic open face (`shell_mesh`)
// - Planar Face Inset & Recessed Pocket (`inset_faces`)
// - Face Extrusion (`extrude_faces`)
// - Arbitrary Plane Bisect with Watertight Cap (`bisect_mesh`)
// - Crease-Aware Subdivision (`crease_subdiv`)

use std::collections::{HashMap, HashSet};

use crate::math::{Vec2, Vec3};
use super::bevel::compute_weighted_normals;
use super::invariants::{quantize_pos, select_triangles, QuantPos};
use super::Mesh;

#[inline]
fn cross2(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

pub fn polygon_signed_area_2d(pts: &[[f64; 2]]) -> f64 {
    if pts.len() < 3 {
        return 0.0;
    }
    let mut s = 0.0f64;
    for i in 0..pts.len() {
        let j = (i + 1) % pts.len();
        s += pts[i][0] * pts[j][1] - pts[j][0] * pts[i][1];
    }
    0.5 * s
}

fn point_in_tri_2d(p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> bool {
    let c1 = cross2(a, b, p);
    let c2 = cross2(b, c, p);
    let c3 = cross2(c, a, p);
    c1 >= -1e-11 && c2 >= -1e-11 && c3 >= -1e-11
}

/// Clean-room ear-clipping triangulator for any simple 2D polygon (convex or concave).
/// Returns CCW triangle index triples into `pts`.
pub fn earclip_polygon_2d(pts: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let area = polygon_signed_area_2d(pts);
    let ccw = area >= 0.0;
    let mut idx: Vec<usize> = if ccw { (0..n).collect() } else { (0..n).rev().collect() };
    let mut out = Vec::with_capacity(n.saturating_sub(2));
    let mut guard = n * n + 16;

    while idx.len() > 3 && guard > 0 {
        guard -= 1;
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let prev = idx[(i + m - 1) % m];
            let curr = idx[i];
            let next = idx[(i + 1) % m];
            let (a, b, c) = (pts[prev], pts[curr], pts[next]);
            if cross2(a, b, c) <= 1e-11 {
                continue;
            }
            let mut inside = false;
            for &other in &idx {
                if other == prev || other == curr || other == next {
                    continue;
                }
                let op = pts[other];
                if (op[0] - a[0]).hypot(op[1] - a[1]) < 1e-10
                    || (op[0] - b[0]).hypot(op[1] - b[1]) < 1e-10
                    || (op[0] - c[0]).hypot(op[1] - c[1]) < 1e-10
                {
                    continue;
                }
                if point_in_tri_2d(op, a, b, c) {
                    inside = true;
                    break;
                }
            }
            if !inside {
                out.push([prev, curr, next]);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            // Fallback: pick ear with largest positive area (handles collinear/sliver cases)
            let mut best = None;
            let mut best_a = -1.0f64;
            for i in 0..m {
                let prev = idx[(i + m - 1) % m];
                let curr = idx[i];
                let next = idx[(i + 1) % m];
                let cr = cross2(pts[prev], pts[curr], pts[next]);
                if cr > best_a {
                    best_a = cr;
                    best = Some((i, [prev, curr, next]));
                }
            }
            if let Some((bi, tri)) = best {
                if best_a > -1e-10 {
                    out.push(tri);
                }
                idx.remove(bi);
            } else {
                break;
            }
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

/// Bridges inner CW hole loops into an outer CCW polygon to produce one simple polygon for ear-clipping.
pub fn merge_polygon_with_holes(outer: &[[f64; 2]], holes: &[Vec<[f64; 2]>]) -> Vec<[f64; 2]> {
    let mut poly: Vec<[f64; 2]> = outer.to_vec();
    if polygon_signed_area_2d(&poly) < 0.0 {
        poly.reverse();
    }
    if holes.is_empty() {
        return poly;
    }
    // Sort holes by rightmost X descending so each bridge only connects to already-merged boundary
    let mut sorted_holes: Vec<(f64, usize, Vec<[f64; 2]>)> = holes
        .iter()
        .filter(|h| h.len() >= 3)
        .map(|h| {
            let mut hh = h.clone();
            if polygon_signed_area_2d(&hh) > 0.0 {
                hh.reverse(); // holes must be CW
            }
            let (mi, mx) = hh
                .iter()
                .enumerate()
                .max_by(|a, b| a.1[0].total_cmp(&b.1[0]))
                .map(|(i, p)| (i, p[0]))
                .unwrap_or((0, f64::NEG_INFINITY));
            (mx, mi, hh)
        })
        .collect();
    sorted_holes.sort_by(|a, b| b.0.total_cmp(&a.0));

    for (_, h_max_i, hole) in sorted_holes {
        let m_pt = hole[h_max_i];
        // Cast +X ray from m_pt to find nearest outer edge intersection, then pick mutually visible outer vertex
        let n = poly.len();
        let mut best_x = f64::INFINITY;
        let mut best_edge = None;
        for i in 0..n {
            let a = poly[i];
            let b = poly[(i + 1) % n];
            if (a[1] <= m_pt[1] && b[1] > m_pt[1]) || (b[1] <= m_pt[1] && a[1] > m_pt[1]) {
                let t = (m_pt[1] - a[1]) / (b[1] - a[1]);
                let ix = a[0] + t * (b[0] - a[0]);
                if ix >= m_pt[0] - 1e-10 && ix < best_x {
                    best_x = ix;
                    best_edge = Some((i, [ix, m_pt[1]]));
                }
            }
        }
        let target_v = if let Some((ei, ipt)) = best_edge {
            let a = poly[ei];
            let b = poly[(ei + 1) % n];
            let mut cand = if a[0] >= b[0] { ei } else { (ei + 1) % n };
            // Check if any reflex vertex lies inside triangle (m_pt, ipt, poly[cand])
            let p_cand = poly[cand];
            let mut best_ang = f64::INFINITY;
            for i in 0..n {
                if i == cand {
                    continue;
                }
                let p = poly[i];
                if p[0] < m_pt[0] - 1e-10 {
                    continue;
                }
                let in_tri = point_in_tri_2d(p, m_pt, ipt, p_cand) || point_in_tri_2d(p, m_pt, p_cand, ipt);
                if in_tri {
                    let ang = (p[1] - m_pt[1]).abs().atan2((p[0] - m_pt[0]).max(1e-12));
                    if ang < best_ang {
                        best_ang = ang;
                        cand = i;
                    }
                }
            }
            cand
        } else {
            // Fallback: closest vertex on poly
            (0..n)
                .min_by(|&i, &j| {
                    let di = (poly[i][0] - m_pt[0]).hypot(poly[i][1] - m_pt[1]);
                    let dj = (poly[j][0] - m_pt[0]).hypot(poly[j][1] - m_pt[1]);
                    di.total_cmp(&dj)
                })
                .unwrap_or(0)
        };

        // Splice hole into poly at target_v with bridge edge target_v -> m_pt -> hole... -> m_pt -> target_v
        let mut merged = Vec::with_capacity(poly.len() + hole.len() + 2);
        merged.extend_from_slice(&poly[..=target_v]);
        for k in 0..=hole.len() {
            merged.push(hole[(h_max_i + k) % hole.len()]);
        }
        merged.push(poly[target_v]);
        merged.extend_from_slice(&poly[(target_v + 1)..]);
        poly = merged;
    }
    poly
}

fn basis_from_normal(n: Vec3) -> (Vec3, Vec3) {
    let up = if n.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let tx = up.cross(n).norm();
    let ty = n.cross(tx).norm();
    (tx, ty)
}

/// Watertight Shell / Hollowing with optional open face selector (`open_selector`: `Some("top")`, `Some("front")`, or `None`).
pub fn shell_mesh(mesh: &mut Mesh, thickness: f32, open_selector: Option<&str>) {
    let tri_cnt = mesh.indices.len() / 3;
    if tri_cnt < 4 || mesh.positions.is_empty() {
        return;
    }
    let (mn, mx) = mesh.bounds();
    let diag = (mx - mn).len().max(0.05);
    let thick = thickness.abs().clamp(0.002, diag * 0.35);

    let removed: HashSet<usize> = match open_selector {
        Some(sel) if !sel.is_empty() && sel != "none" && sel != "closed" => {
            select_triangles(mesh, sel).into_iter().collect()
        }
        _ => HashSet::new(),
    };

    // Weld vertices spatially so smooth inward offsets stay watertight across hard seams
    let qscale = (1e4 / diag as f64).clamp(500.0, 5e4);
    let mut qmap: HashMap<QuantPos, usize> = HashMap::new();
    let mut u_pos: Vec<Vec3> = Vec::new();
    let mut u_uv: Vec<[f32; 2]> = Vec::new();
    let mut remap = vec![0usize; mesh.positions.len()];
    for (i, &p) in mesh.positions.iter().enumerate() {
        let qp = quantize_pos(p, qscale);
        let uid = *qmap.entry(qp).or_insert_with(|| {
            let id = u_pos.len();
            u_pos.push(Vec3::from_arr(p));
            u_uv.push(mesh.uvs.get(i).copied().unwrap_or([0.0, 0.0]));
            id
        });
        remap[i] = uid;
    }

    let mut kept_tris: Vec<[usize; 3]> = Vec::with_capacity(tri_cnt);
    let mut v_nrm_acc = vec![Vec3::ZERO; u_pos.len()];
    let mut v_face_nrms: Vec<Vec<Vec3>> = vec![Vec::new(); u_pos.len()];
    let mut dir_edges: HashMap<(usize, usize), u32> = HashMap::new();

    for (ti, t) in mesh.indices.chunks_exact(3).enumerate() {
        if removed.contains(&ti) {
            continue;
        }
        let (a, b, c) = (remap[t[0] as usize], remap[t[1] as usize], remap[t[2] as usize]);
        if a == b || b == c || c == a {
            continue;
        }
        let fn_raw = (u_pos[b] - u_pos[a]).cross(u_pos[c] - u_pos[a]);
        let fl = fn_raw.len();
        if fl < 1e-8 {
            continue;
        }
        let fn_unit = fn_raw * (1.0 / fl);
        kept_tris.push([a, b, c]);
        for v in [a, b, c] {
            v_nrm_acc[v] = v_nrm_acc[v] + fn_raw;
            if !v_face_nrms[v].iter().any(|n| n.dot(fn_unit) > 0.98) {
                v_face_nrms[v].push(fn_unit);
            }
        }
        for (u, v) in [(a, b), (b, c), (c, a)] {
            *dir_edges.entry((u, v)).or_insert(0) += 1;
        }
    }
    if kept_tris.is_empty() {
        return;
    }

    // Compute miter-corrected inward offset for each unique vertex so walls have uniform thickness `thick`
    let mut inner_pos = Vec::with_capacity(u_pos.len());
    for i in 0..u_pos.len() {
        let avg = if v_nrm_acc[i].len_sq() > 1e-10 {
            v_nrm_acc[i].norm()
        } else {
            Vec3::new(0.0, 1.0, 0.0)
        };
        // Miter scale = 1 / avg(dot(avg, n_k)), clamped to <= 1.75
        let mut min_dot = 1.0f32;
        for &fn_u in &v_face_nrms[i] {
            let d = avg.dot(fn_u);
            if d > 0.2 {
                min_dot = min_dot.min(d);
            }
        }
        let scale = (1.0 / min_dot).min(1.75);
        inner_pos.push(u_pos[i] - avg * (thick * scale));
    }

    let mut out = Mesh::new();
    let mut outer_idx = Vec::with_capacity(u_pos.len());
    let mut inner_idx = Vec::with_capacity(u_pos.len());
    for i in 0..u_pos.len() {
        let n = if v_nrm_acc[i].len_sq() > 1e-10 { v_nrm_acc[i].norm() } else { Vec3::new(0.0, 1.0, 0.0) };
        let uv = Vec2::new(u_uv[i][0], u_uv[i][1]);
        outer_idx.push(out.push_vert(u_pos[i], n, uv));
    }
    for i in 0..u_pos.len() {
        let n = if v_nrm_acc[i].len_sq() > 1e-10 { -v_nrm_acc[i].norm() } else { Vec3::new(0.0, -1.0, 0.0) };
        let uv = Vec2::new(u_uv[i][0], u_uv[i][1]);
        inner_idx.push(out.push_vert(inner_pos[i], n, uv));
    }

    // Outer triangles + reversed inner triangles
    for &[a, b, c] in &kept_tris {
        out.push_tri(outer_idx[a], outer_idx[b], outer_idx[c]);
        out.push_tri(inner_idx[a], inner_idx[c], inner_idx[b]);
    }

    // Stitch every open boundary directed edge (u -> v where reverse v -> u is absent)
    for (&(u, v), &cnt) in &dir_edges {
        if cnt == 1 && !dir_edges.contains_key(&(v, u)) {
            let ou = outer_idx[u];
            let ov = outer_idx[v];
            let iv = inner_idx[v];
            let iu = inner_idx[u];
            // Outward rim quad matching outer CCW orientation
            out.push_quad(ou, iu, iv, ov);
        }
    }

    compute_weighted_normals(&mut out, 35.0);
    *mesh = out;
}

/// Extrudes selected connected face patches along their normal by `distance` (+ = boss, - = pocket)
/// and stitches watertight side walls along the patch boundary loops.
pub fn extrude_faces(mesh: &mut Mesh, selector: &str, distance: f32) {
    if distance.abs() < 1e-6 || mesh.indices.len() < 3 {
        return;
    }
    let sel_set: HashSet<usize> = select_triangles(mesh, selector).into_iter().collect();
    if sel_set.is_empty() {
        return;
    }
    let (mn, mx) = mesh.bounds();
    let diag = (mx - mn).len().max(0.05);
    let qscale = (1e4 / diag as f64).clamp(500.0, 5e4);

    let mut qmap: HashMap<QuantPos, usize> = HashMap::new();
    let mut u_pos: Vec<Vec3> = Vec::new();
    let mut u_uv: Vec<[f32; 2]> = Vec::new();
    let mut remap = vec![0usize; mesh.positions.len()];
    for (i, &p) in mesh.positions.iter().enumerate() {
        let uid = *qmap.entry(quantize_pos(p, qscale)).or_insert_with(|| {
            let id = u_pos.len();
            u_pos.push(Vec3::from_arr(p));
            u_uv.push(mesh.uvs.get(i).copied().unwrap_or([0.0, 0.0]));
            id
        });
        remap[i] = uid;
    }

    // Collect selected triangles and compute average extrusion normal
    let mut sel_tris = Vec::new();
    let mut other_tris = Vec::new();
    let mut n_acc = Vec3::ZERO;
    let mut sel_edges: HashMap<(usize, usize), u32> = HashMap::new();
    for (ti, t) in mesh.indices.chunks_exact(3).enumerate() {
        let (a, b, c) = (remap[t[0] as usize], remap[t[1] as usize], remap[t[2] as usize]);
        if a == b || b == c || c == a {
            continue;
        }
        if sel_set.contains(&ti) {
            let fn_r = (u_pos[b] - u_pos[a]).cross(u_pos[c] - u_pos[a]);
            n_acc = n_acc + fn_r;
            sel_tris.push([a, b, c]);
            for (u, v) in [(a, b), (b, c), (c, a)] {
                *sel_edges.entry((u, v)).or_insert(0) += 1;
            }
        } else {
            other_tris.push([a, b, c]);
        }
    }
    if sel_tris.is_empty() || n_acc.len_sq() < 1e-10 {
        return;
    }
    let dir = n_acc.norm() * distance;

    let mut out = Mesh::new();
    let mut base_v = Vec::with_capacity(u_pos.len());
    let mut ext_v = Vec::with_capacity(u_pos.len());
    for i in 0..u_pos.len() {
        let uv = Vec2::new(u_uv[i][0], u_uv[i][1]);
        base_v.push(out.push_vert(u_pos[i], Vec3::new(0.0, 1.0, 0.0), uv));
    }
    for i in 0..u_pos.len() {
        let uv = Vec2::new(u_uv[i][0], u_uv[i][1]);
        ext_v.push(out.push_vert(u_pos[i] + dir, Vec3::new(0.0, 1.0, 0.0), uv));
    }

    for &[a, b, c] in &other_tris {
        out.push_tri(base_v[a], base_v[b], base_v[c]);
    }
    for &[a, b, c] in &sel_tris {
        out.push_tri(ext_v[a], ext_v[b], ext_v[c]);
    }
    // Stitch boundary loop edges between base and extruded cap
    for (&(u, v), &cnt) in &sel_edges {
        if cnt == 1 && !sel_edges.contains_key(&(v, u)) {
            if distance > 0.0 {
                out.push_quad(base_v[u], base_v[v], ext_v[v], ext_v[u]);
            } else {
                out.push_quad(base_v[u], base_v[v], ext_v[v], ext_v[u]);
            }
        }
    }
    compute_weighted_normals(&mut out, 35.0);
    *mesh = out;
}

/// Planar Face Inset with optional depth (`depth > 0` = raised bevel boss, `depth < 0` = recessed screen/pocket).
pub fn inset_faces(mesh: &mut Mesh, selector: &str, amount: f32, depth: f32) {
    if amount <= 1e-5 || mesh.indices.len() < 3 {
        return;
    }
    let sel_set: HashSet<usize> = select_triangles(mesh, selector).into_iter().collect();
    if sel_set.is_empty() {
        return;
    }
    let (mn, mx) = mesh.bounds();
    let diag = (mx - mn).len().max(0.05);
    let qscale = (1e4 / diag as f64).clamp(500.0, 5e4);

    let mut qmap: HashMap<QuantPos, usize> = HashMap::new();
    let mut u_pos: Vec<Vec3> = Vec::new();
    let mut u_uv: Vec<[f32; 2]> = Vec::new();
    let mut remap = vec![0usize; mesh.positions.len()];
    for (i, &p) in mesh.positions.iter().enumerate() {
        let uid = *qmap.entry(quantize_pos(p, qscale)).or_insert_with(|| {
            let id = u_pos.len();
            u_pos.push(Vec3::from_arr(p));
            u_uv.push(mesh.uvs.get(i).copied().unwrap_or([0.0, 0.0]));
            id
        });
        remap[i] = uid;
    }

    let mut sel_tris = Vec::new();
    let mut other_tris = Vec::new();
    let mut n_acc = Vec3::ZERO;
    let mut sel_edges: HashMap<(usize, usize), u32> = HashMap::new();
    for (ti, t) in mesh.indices.chunks_exact(3).enumerate() {
        let (a, b, c) = (remap[t[0] as usize], remap[t[1] as usize], remap[t[2] as usize]);
        if a == b || b == c || c == a {
            continue;
        }
        if sel_set.contains(&ti) {
            n_acc = n_acc + (u_pos[b] - u_pos[a]).cross(u_pos[c] - u_pos[a]);
            sel_tris.push([a, b, c]);
            for (u, v) in [(a, b), (b, c), (c, a)] {
                *sel_edges.entry((u, v)).or_insert(0) += 1;
            }
        } else {
            other_tris.push([a, b, c]);
        }
    }
    if sel_tris.is_empty() || n_acc.len_sq() < 1e-10 {
        return;
    }
    let n_unit = n_acc.norm();

    // Extract boundary directed edges and chain into ordered boundary loops
    let mut next_map: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut boundary_edges: Vec<(usize, usize)> = Vec::new();
    for (&(u, v), &cnt) in &sel_edges {
        if cnt == 1 && !sel_edges.contains_key(&(v, u)) {
            next_map.entry(u).or_default().push(v);
            boundary_edges.push((u, v));
        }
    }
    if boundary_edges.is_empty() {
        return;
    }

    // Chain loops
    let mut used_e: HashSet<(usize, usize)> = HashSet::new();
    let mut loops: Vec<Vec<usize>> = Vec::new();
    for &(su, sv) in &boundary_edges {
        if used_e.contains(&(su, sv)) {
            continue;
        }
        used_e.insert((su, sv));
        let mut lp = vec![su, sv];
        let mut cur = sv;
        for _ in 0..boundary_edges.len() {
            if cur == su {
                lp.pop();
                break;
            }
            if let Some(cands) = next_map.get(&cur) {
                if let Some(&nx) = cands.iter().find(|&&nx| !used_e.contains(&(cur, nx))) {
                    used_e.insert((cur, nx));
                    lp.push(nx);
                    cur = nx;
                    continue;
                }
            }
            break;
        }
        if lp.len() >= 3 {
            loops.push(lp);
        }
    }
    if loops.is_empty() {
        return;
    }

    let mut out = Mesh::new();
    let mut base_v = Vec::with_capacity(u_pos.len());
    for i in 0..u_pos.len() {
        base_v.push(out.push_vert(u_pos[i], n_unit, Vec2::new(u_uv[i][0], u_uv[i][1])));
    }
    for &[a, b, c] in &other_tris {
        out.push_tri(base_v[a], base_v[b], base_v[c]);
    }

    let (tx, ty) = basis_from_normal(n_unit);
    for lp in &loops {
        let m = lp.len();
        let mut centroid = Vec3::ZERO;
        for &vi in lp {
            centroid = centroid + u_pos[vi];
        }
        centroid = centroid * (1.0 / m as f32);

        // Compute inward miter offset at each boundary corner in the patch plane;
        // if miter rays fold/invert on tight rounded corners, fall back cleanly to radial centroid inset
        let mut inner_pts = Vec::with_capacity(m);
        for i in 0..m {
            let prev = u_pos[lp[(i + m - 1) % m]];
            let curr = u_pos[lp[i]];
            let next = u_pos[lp[(i + 1) % m]];
            let e0 = (curr - prev).norm();
            let e1 = (next - curr).norm();
            let in0 = n_unit.cross(e0).norm();
            let in1 = n_unit.cross(e1).norm();
            let bis = in0 + in1;
            let len_b = bis.len();
            let miter_dir = if len_b > 1e-4 { bis * (1.0 / len_b) } else { (centroid - curr).norm() };
            let cos_half = miter_dir.dot(in0).max(0.35);
            let max_step = (centroid - curr).len() * 0.85;
            let step = (amount / cos_half).min(max_step);
            let mut pt = curr + miter_dir * step + n_unit * depth;
            let proj_d = (pt - curr).dot(n_unit);
            pt = pt + n_unit * (depth - proj_d);
            inner_pts.push(pt);
        }
        let miter_folded = (0..m).any(|i| {
            let j = (i + 1) % m;
            let orig_e = u_pos[lp[j]] - u_pos[lp[i]];
            let new_e = inner_pts[j] - inner_pts[i];
            new_e.dot(orig_e) <= orig_e.len_sq() * 0.02
        });
        if miter_folded {
            let avg_r = (lp.iter().map(|&vi| (u_pos[vi] - centroid).len()).sum::<f32>() / m as f32).max(1e-4);
            let shrink = (amount / avg_r).clamp(0.04, 0.85);
            inner_pts.clear();
            for &vi in lp {
                let curr = u_pos[vi];
                let mut pt = curr + (centroid - curr) * shrink + n_unit * depth;
                let proj_d = (pt - curr).dot(n_unit);
                pt = pt + n_unit * (depth - proj_d);
                inner_pts.push(pt);
            }
        }

        let mut inner_v = Vec::with_capacity(m);
        let mut inner_2d = Vec::with_capacity(m);
        for (i, &p) in inner_pts.iter().enumerate() {
            let uv = Vec2::new(u_uv[lp[i]][0], u_uv[lp[i]][1]);
            inner_v.push(out.push_vert(p, n_unit, uv));
            let rel = p - centroid;
            inner_2d.push([rel.dot(tx) as f64, rel.dot(ty) as f64]);
        }

        // Stitch ring quads from outer loop to inner inset loop
        for i in 0..m {
            let j = (i + 1) % m;
            out.push_quad(base_v[lp[i]], base_v[lp[j]], inner_v[j], inner_v[i]);
        }

        // Triangulate inner inset face with ear-clipping
        let tris_2d = earclip_polygon_2d(&inner_2d);
        for [a, b, c] in tris_2d {
            // Check winding aligns with n_unit
            let fn_t = (inner_pts[b] - inner_pts[a]).cross(inner_pts[c] - inner_pts[a]);
            if fn_t.dot(n_unit) >= 0.0 {
                out.push_tri(inner_v[a], inner_v[b], inner_v[c]);
            } else {
                out.push_tri(inner_v[a], inner_v[c], inner_v[b]);
            }
        }
    }

    compute_weighted_normals(&mut out, 35.0);
    *mesh = out;
}

/// Arbitrary-plane bisect with exact edge-split caching and watertight ear-clipped cap.
/// Keeps the half where `dot(p, normal) <= offset` (if `clear_pos == true`) or `>= offset` (if `clear_pos == false`).
pub fn bisect_mesh(mesh: &mut Mesh, normal: Vec3, offset: f32, clear_pos: bool, cap: bool) {
    if mesh.indices.len() < 3 || normal.len_sq() < 1e-10 {
        return;
    }
    let n_plane = normal.norm();
    let keep_sign = if clear_pos { -1.0f32 } else { 1.0f32 };
    let eps = 1e-5f32;
    let has_col = mesh.colors.len() == mesh.positions.len();

    let mut out = Mesh::new();
    let mut v_cache: HashMap<QuantPos, u32> = HashMap::new();
    let qscale = 1e5f64;
    let get_or_push = |dest: &mut Mesh, cache: &mut HashMap<QuantPos, u32>, p: Vec3, n: Vec3, uv: Vec2, col: Option<[f32; 4]>| -> u32 {
        let qp = quantize_pos(p.to_arr(), qscale);
        *cache.entry(qp).or_insert_with(|| {
            let id = dest.push_vert(p, n, uv);
            if has_col {
                dest.colors.push(col.unwrap_or([1.0; 4]));
            }
            id
        })
    };

    // Directed segments on the cut plane (oriented so cap normal = outward cut normal)
    let mut cap_segs: Vec<(Vec3, Vec3)> = Vec::new();

    for tri in mesh.indices.chunks_exact(3) {
        let idx = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
        if idx[0] >= mesh.positions.len() || idx[1] >= mesh.positions.len() || idx[2] >= mesh.positions.len() {
            continue;
        }
        let p = [
            Vec3::from_arr(mesh.positions[idx[0]]),
            Vec3::from_arr(mesh.positions[idx[1]]),
            Vec3::from_arr(mesh.positions[idx[2]]),
        ];
        let n = [
            Vec3::from_arr(mesh.normals.get(idx[0]).copied().unwrap_or([0.0, 1.0, 0.0])),
            Vec3::from_arr(mesh.normals.get(idx[1]).copied().unwrap_or([0.0, 1.0, 0.0])),
            Vec3::from_arr(mesh.normals.get(idx[2]).copied().unwrap_or([0.0, 1.0, 0.0])),
        ];
        let uv = [
            Vec2::new(mesh.uvs.get(idx[0]).map(|u| u[0]).unwrap_or(0.0), mesh.uvs.get(idx[0]).map(|u| u[1]).unwrap_or(0.0)),
            Vec2::new(mesh.uvs.get(idx[1]).map(|u| u[0]).unwrap_or(0.0), mesh.uvs.get(idx[1]).map(|u| u[1]).unwrap_or(0.0)),
            Vec2::new(mesh.uvs.get(idx[2]).map(|u| u[0]).unwrap_or(0.0), mesh.uvs.get(idx[2]).map(|u| u[1]).unwrap_or(0.0)),
        ];
        let col = if has_col {
            [Some(mesh.colors[idx[0]]), Some(mesh.colors[idx[1]]), Some(mesh.colors[idx[2]])]
        } else {
            [None, None, None]
        };
        // Positive `s` means KEPT side
        let s = [
            (p[0].dot(n_plane) - offset) * keep_sign,
            (p[1].dot(n_plane) - offset) * keep_sign,
            (p[2].dot(n_plane) - offset) * keep_sign,
        ];
        let mut poly: Vec<(Vec3, Vec3, Vec2, Option<[f32; 4]>)> = Vec::with_capacity(4);
        let mut cut_pts: Vec<Vec3> = Vec::with_capacity(2);

        for k in 0..3 {
            let kn = (k + 1) % 3;
            let sk = s[k];
            let skn = s[kn];
            if sk >= -eps {
                poly.push((p[k], n[k], uv[k], col[k]));
                if sk.abs() <= eps {
                    cut_pts.push(p[k]);
                }
            }
            if (sk > eps && skn < -eps) || (sk < -eps && skn > eps) {
                let t = (sk / (sk - skn)).clamp(0.0, 1.0);
                let ip = p[k] + (p[kn] - p[k]) * t;
                let inrm = (n[k] * (1.0 - t) + n[kn] * t).norm();
                let iuv = Vec2::new(uv[k].x + (uv[kn].x - uv[k].x) * t, uv[k].y + (uv[kn].y - uv[k].y) * t);
                let icol = match (col[k], col[kn]) {
                    (Some(a), Some(b)) => Some([
                        a[0] + (b[0] - a[0]) * t,
                        a[1] + (b[1] - a[1]) * t,
                        a[2] + (b[2] - a[2]) * t,
                        a[3] + (b[3] - a[3]) * t,
                    ]),
                    _ => None,
                };
                poly.push((ip, inrm, iuv, icol));
                cut_pts.push(ip);
            }
        }
        if poly.len() >= 3 {
            let i0 = get_or_push(&mut out, &mut v_cache, poly[0].0, poly[0].1, poly[0].2, poly[0].3);
            for k in 1..(poly.len() - 1) {
                let i1 = get_or_push(&mut out, &mut v_cache, poly[k].0, poly[k].1, poly[k].2, poly[k].3);
                let i2 = get_or_push(&mut out, &mut v_cache, poly[k + 1].0, poly[k + 1].1, poly[k + 1].2, poly[k + 1].3);
                if i0 != i1 && i1 != i2 && i2 != i0 {
                    out.push_tri(i0, i1, i2);
                }
            }
        }
        // Record directed cut segment if triangle crossed the plane
        let mut uniq_cut = Vec::with_capacity(2);
        for cp in cut_pts {
            if !uniq_cut.iter().any(|u: &Vec3| (*u - cp).len() < 1e-4) {
                uniq_cut.push(cp);
            }
        }
        if uniq_cut.len() >= 2 {
            cap_segs.push((uniq_cut[0], uniq_cut[1]));
        }
    }

    // Watertight cap on the cut plane
    if cap && !cap_segs.is_empty() {
        let cap_n = if clear_pos { n_plane } else { -n_plane };
        let (tx, ty) = basis_from_normal(cap_n);
        let origin = n_plane * offset;

        let mut adj: HashMap<QuantPos, Vec<(usize, Vec3, QuantPos)>> = HashMap::new();
        for (si, &(a, b)) in cap_segs.iter().enumerate() {
            let qa = quantize_pos(a.to_arr(), 1e4);
            let qb = quantize_pos(b.to_arr(), 1e4);
            if qa == qb { continue; }
            adj.entry(qa).or_default().push((si, b, qb));
            adj.entry(qb).or_default().push((si, a, qa));
        }
        let mut used = vec![false; cap_segs.len()];
        let mut loops_3d: Vec<(f64, Vec<Vec3>, Vec<[f64; 2]>)> = Vec::new();
        for si in 0..cap_segs.len() {
            if used[si] { continue; }
            used[si] = true;
            let (p0, p1) = cap_segs[si];
            let sq = quantize_pos(p0.to_arr(), 1e4);
            let mut cq = quantize_pos(p1.to_arr(), 1e4);
            let mut pts = vec![p0, p1];
            let mut closed = false;
            for _ in 0..cap_segs.len() {
                if cq == sq {
                    pts.pop();
                    closed = true;
                    break;
                }
                if let Some((ni, np, nq)) = adj.get(&cq).and_then(|l| l.iter().find(|&&(i, _, _)| !used[i]).copied()) {
                    used[ni] = true;
                    pts.push(np);
                    cq = nq;
                } else {
                    break;
                }
            }
            if closed && pts.len() >= 3 {
                let p2d: Vec<[f64; 2]> = pts
                    .iter()
                    .map(|&p| {
                        let r = p - origin;
                        [r.dot(tx) as f64, r.dot(ty) as f64]
                    })
                    .collect();
                let area = polygon_signed_area_2d(&p2d).abs();
                if area > 1e-8 {
                    loops_3d.push((area, pts, p2d));
                }
            }
        }
        // Sort largest area first; treat smaller loops as holes when nested
        loops_3d.sort_by(|a, b| b.0.total_cmp(&a.0));
        if !loops_3d.is_empty() {
            let outer_2d = &loops_3d[0].2;
            let holes_2d: Vec<Vec<[f64; 2]>> = loops_3d[1..].iter().map(|l| l.2.clone()).collect();
            let merged_2d = merge_polygon_with_holes(outer_2d, &holes_2d);
            let tris = earclip_polygon_2d(&merged_2d);
            let mut cap_v = Vec::with_capacity(merged_2d.len());
            for &[u, v] in &merged_2d {
                let p3 = origin + tx * (u as f32) + ty * (v as f32);
                let id = out.push_vert(p3, cap_n, Vec2::new(u as f32 * 0.5 + 0.5, v as f32 * 0.5 + 0.5));
                if has_col {
                    out.colors.push([1.0; 4]);
                }
                cap_v.push(id);
            }
            for [a, b, c] in tris {
                let pa = Vec3::from_arr(out.positions[cap_v[a] as usize]);
                let pb = Vec3::from_arr(out.positions[cap_v[b] as usize]);
                let pc = Vec3::from_arr(out.positions[cap_v[c] as usize]);
                if (pb - pa).cross(pc - pa).dot(cap_n) >= 0.0 {
                    out.push_tri(cap_v[a], cap_v[b], cap_v[c]);
                } else {
                    out.push_tri(cap_v[a], cap_v[c], cap_v[b]);
                }
            }
        }
    }

    compute_weighted_normals(&mut out, 35.0);
    *mesh = out;
}

/// Crease-aware Loop subdivision (`levels` in 1..=3): preserves sharp edges >= `crease_deg`
/// while smoothly rounding curved regions.
pub fn crease_subdiv(mesh: &mut Mesh, levels: u32, crease_deg: f32) {
    let iters = levels.clamp(1, 3);
    let cos_lim = crease_deg.clamp(5.0, 175.0).to_radians().cos();
    for _ in 0..iters {
        if mesh.indices.len() < 3 || mesh.indices.len() / 3 > 120_000 {
            break;
        }
        let (mn, mx) = mesh.bounds();
        let diag = (mx - mn).len().max(0.05);
        let qscale = (1e4 / diag as f64).clamp(500.0, 5e4);
        let mut qmap: HashMap<QuantPos, usize> = HashMap::new();
        let mut v_pos: Vec<Vec3> = Vec::new();
        let mut v_uv: Vec<[f32; 2]> = Vec::new();
        let mut remap = vec![0usize; mesh.positions.len()];
        for (i, &p) in mesh.positions.iter().enumerate() {
            let uid = *qmap.entry(quantize_pos(p, qscale)).or_insert_with(|| {
                let id = v_pos.len();
                v_pos.push(Vec3::from_arr(p));
                v_uv.push(mesh.uvs.get(i).copied().unwrap_or([0.0, 0.0]));
                id
            });
            remap[i] = uid;
        }

        let mut tris: Vec<[usize; 3]> = Vec::new();
        let mut fnorm: Vec<Vec3> = Vec::new();
        let mut edge_opp: HashMap<(usize, usize), Vec<(usize, usize)>> = HashMap::new(); // (u,v) -> [(tri_idx, opp_vert)]
        for t in mesh.indices.chunks_exact(3) {
            let (a, b, c) = (remap[t[0] as usize], remap[t[1] as usize], remap[t[2] as usize]);
            if a == b || b == c || c == a { continue; }
            let ti = tris.len();
            let n = (v_pos[b] - v_pos[a]).cross(v_pos[c] - v_pos[a]).norm();
            tris.push([a, b, c]);
            fnorm.push(n);
            for (u, v, opp) in [(a, b, c), (b, c, a), (c, a, b)] {
                let k = if u < v { (u, v) } else { (v, u) };
                edge_opp.entry(k).or_default().push((ti, opp));
            }
        }
        let nv = v_pos.len();
        let mut v_neighbors: Vec<HashSet<usize>> = vec![HashSet::new(); nv];
        let mut v_crease_nb: Vec<Vec<usize>> = vec![Vec::new(); nv];
        let mut edge_mid_idx: HashMap<(usize, usize), usize> = HashMap::new();
        let mut new_pos = v_pos.clone();
        let mut new_uv = v_uv.clone();

        for (&(u, v), list) in &edge_opp {
            v_neighbors[u].insert(v);
            v_neighbors[v].insert(u);
            let is_crease = list.len() != 2 || fnorm[list[0].0].dot(fnorm[list[1].0]) < cos_lim;
            let mp = if is_crease {
                v_crease_nb[u].push(v);
                v_crease_nb[v].push(u);
                (v_pos[u] + v_pos[v]) * 0.5
            } else {
                let o0 = v_pos[list[0].1];
                let o1 = v_pos[list[1].1];
                (v_pos[u] + v_pos[v]) * 0.375 + (o0 + o1) * 0.125
            };
            let muv = [0.5 * (v_uv[u][0] + v_uv[v][0]), 0.5 * (v_uv[u][1] + v_uv[v][1])];
            let mid = new_pos.len();
            new_pos.push(mp);
            new_uv.push(muv);
            edge_mid_idx.insert((u, v), mid);
        }

        // Update original vertices with Loop weights (locking corners with >=3 creases)
        for i in 0..nv {
            let cn = v_crease_nb[i].len();
            if cn >= 3 {
                // Sharp corner stays pinned
                continue;
            } else if cn == 2 {
                // Smooth crease curve: 1/8 * (n0 + n1) + 3/4 * v
                let a = v_pos[v_crease_nb[i][0]];
                let b = v_pos[v_crease_nb[i][1]];
                new_pos[i] = v_pos[i] * 0.75 + (a + b) * 0.125;
            } else if cn == 0 && !v_neighbors[i].is_empty() {
                let k = v_neighbors[i].len() as f32;
                let beta = if v_neighbors[i].len() == 3 { 3.0 / 16.0 } else { 3.0 / (8.0 * k) };
                let mut sum = Vec3::ZERO;
                for &nb in &v_neighbors[i] {
                    sum = sum + v_pos[nb];
                }
                new_pos[i] = v_pos[i] * (1.0 - k * beta) + sum * beta;
            }
        }

        let mut out = Mesh::new();
        for i in 0..new_pos.len() {
            out.push_vert(new_pos[i], Vec3::new(0.0, 1.0, 0.0), Vec2::new(new_uv[i][0], new_uv[i][1]));
        }
        let get_m = |u: usize, v: usize| -> u32 {
            let k = if u < v { (u, v) } else { (v, u) };
            edge_mid_idx[&k] as u32
        };
        for &[a, b, c] in &tris {
            let ab = get_m(a, b);
            let bc = get_m(b, c);
            let ca = get_m(c, a);
            out.push_tri(a as u32, ab, ca);
            out.push_tri(ab, b as u32, bc);
            out.push_tri(ca, bc, c as u32);
            out.push_tri(ab, bc, ca);
        }
        compute_weighted_normals(&mut out, crease_deg);
        *mesh = out;
    }
}
