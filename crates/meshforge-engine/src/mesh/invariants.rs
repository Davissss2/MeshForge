// Clean-Room Topological Mesh Invariants, Semantic Face/Edge Selectors,
// 2D Cross-Section Analysis, and Inward-Ray Wall Thickness Probing.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::math::{Mat4, Vec3};
use super::Mesh;

pub type QuantPos = (i64, i64, i64);

#[inline]
pub fn quantize_pos(p: [f32; 3], scale: f64) -> QuantPos {
    (
        (p[0] as f64 * scale).round() as i64,
        (p[1] as f64 * scale).round() as i64,
        (p[2] as f64 * scale).round() as i64,
    )
}

#[derive(Clone, Debug, Default)]
pub struct MeshInvariants {
    pub verts: usize,
    pub unique_verts: usize,
    pub tris: usize,
    pub boundary_edges: usize,
    pub non_manifold_edges: usize,
    pub inconsistent_winding_edges: usize,
    pub degenerate_tris: usize,
    pub nan_verts: usize,
    pub connected_components: usize,
    pub watertight: bool,
    pub volume: f64,
    pub surface_area: f64,
    pub compactness: f64,
    pub genus: i32,
    pub bbox_min: [f32; 3],
    pub bbox_max: [f32; 3],
    pub problem_centroid: Option<[f32; 3]>,
}

impl MeshInvariants {
    pub fn compact_tag(&self) -> String {
        let wt = if self.watertight { "ok" } else { "OPEN" };
        format!(
            "WT={} NM={} B={} g={} comp={} vol={:.3}",
            wt, self.non_manifold_edges, self.boundary_edges, self.genus, self.connected_components, self.volume
        )
    }
}

/// Computes single-pass geometric topology invariants on any triangle `Mesh`.
/// Quantizes vertices at 1e-4 precision so split-normal hard-surface meshes are
/// evaluated on their true geometric adjacency without false boundary edges.
pub fn compute_invariants(mesh: &Mesh) -> MeshInvariants {
    let mut inv = MeshInvariants {
        verts: mesh.positions.len(),
        tris: mesh.indices.len() / 3,
        ..Default::default()
    };
    if mesh.positions.is_empty() || inv.tris == 0 {
        return inv;
    }

    let mut bmin = [f32::INFINITY; 3];
    let mut bmax = [f32::NEG_INFINITY; 3];
    for &p in &mesh.positions {
        if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
            inv.nan_verts += 1;
            continue;
        }
        for k in 0..3 {
            bmin[k] = bmin[k].min(p[k]);
            bmax[k] = bmax[k].max(p[k]);
        }
    }
    if bmin[0].is_finite() {
        inv.bbox_min = bmin;
        inv.bbox_max = bmax;
    }
    let diag = (((bmax[0] - bmin[0]) as f64).powi(2)
        + ((bmax[1] - bmin[1]) as f64).powi(2)
        + ((bmax[2] - bmin[2]) as f64).powi(2))
    .sqrt()
    .max(1e-4);
    let qscale = (1e5 / diag).clamp(1e3, 1e6);

    let mut vert_id_map: HashMap<QuantPos, usize> = HashMap::with_capacity(mesh.positions.len());
    let mut vert_remap = vec![0usize; mesh.positions.len()];
    let mut unique_pos: Vec<[f64; 3]> = Vec::with_capacity(mesh.positions.len());

    for (i, &p) in mesh.positions.iter().enumerate() {
        if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
            vert_remap[i] = usize::MAX;
            continue;
        }
        let qp = quantize_pos(p, qscale);
        let uid = *vert_id_map.entry(qp).or_insert_with(|| {
            let id = unique_pos.len();
            unique_pos.push([p[0] as f64, p[1] as f64, p[2] as f64]);
            id
        });
        vert_remap[i] = uid;
    }
    inv.unique_verts = unique_pos.len();

    // Track undirected edge incidence: (forward_count, reverse_count, sum_midpoint)
    let mut edge_counts: HashMap<(usize, usize), (u32, u32)> = HashMap::with_capacity(inv.tris * 2);
    let mut adj_vert: Vec<Vec<usize>> = vec![Vec::new(); inv.unique_verts];
    let mut vol6 = 0.0f64;
    let mut area2 = 0.0f64;
    let mut valid_tris = 0usize;

    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() {
            inv.degenerate_tris += 1;
            continue;
        }
        let (u0, u1, u2) = (vert_remap[i0], vert_remap[i1], vert_remap[i2]);
        if u0 == usize::MAX || u1 == usize::MAX || u2 == usize::MAX || u0 == u1 || u1 == u2 || u2 == u0 {
            inv.degenerate_tris += 1;
            continue;
        }
        let p0 = unique_pos[u0];
        let p1 = unique_pos[u1];
        let p2 = unique_pos[u2];
        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let cx = e1[1] * e2[2] - e1[2] * e2[1];
        let cy = e1[2] * e2[0] - e1[0] * e2[2];
        let cz = e1[0] * e2[1] - e1[1] * e2[0];
        let cross_len = (cx * cx + cy * cy + cz * cz).sqrt();
        if cross_len < 1e-12 {
            inv.degenerate_tris += 1;
            continue;
        }
        valid_tris += 1;
        area2 += cross_len;
        // Signed tetrahedron volume * 6 = dot(p0, cross(p1, p2))
        let c12x = p1[1] * p2[2] - p1[2] * p2[1];
        let c12y = p1[2] * p2[0] - p1[0] * p2[2];
        let c12z = p1[0] * p2[1] - p1[1] * p2[0];
        vol6 += p0[0] * c12x + p0[1] * c12y + p0[2] * c12z;

        for (a, b) in [(u0, u1), (u1, u2), (u2, u0)] {
            adj_vert[a].push(b);
            adj_vert[b].push(a);
            if a < b {
                edge_counts.entry((a, b)).or_insert((0, 0)).0 += 1;
            } else {
                edge_counts.entry((b, a)).or_insert((0, 0)).1 += 1;
            }
        }
    }

    let mut prob_sum = [0.0f64; 3];
    let mut prob_cnt = 0usize;
    let total_edges = edge_counts.len();

    for (&(a, b), &(fwd, rev)) in &edge_counts {
        let tot = fwd + rev;
        let is_bad = if tot == 1 {
            inv.boundary_edges += 1;
            true
        } else if tot > 2 {
            inv.non_manifold_edges += 1;
            true
        } else if fwd != 1 || rev != 1 {
            inv.inconsistent_winding_edges += 1;
            true
        } else {
            false
        };
        if is_bad {
            let pa = unique_pos[a];
            let pb = unique_pos[b];
            prob_sum[0] += 0.5 * (pa[0] + pb[0]);
            prob_sum[1] += 0.5 * (pa[1] + pb[1]);
            prob_sum[2] += 0.5 * (pa[2] + pb[2]);
            prob_cnt += 1;
        }
    }
    if prob_cnt > 0 {
        inv.problem_centroid = Some([
            (prob_sum[0] / prob_cnt as f64) as f32,
            (prob_sum[1] / prob_cnt as f64) as f32,
            (prob_sum[2] / prob_cnt as f64) as f32,
        ]);
    }

    // Connected components via BFS on unique vertex adjacency
    let mut visited = vec![false; inv.unique_verts];
    let mut q = VecDeque::new();
    let mut comps = 0usize;
    for s in 0..inv.unique_verts {
        if visited[s] || adj_vert[s].is_empty() {
            continue;
        }
        comps += 1;
        visited[s] = true;
        q.push_back(s);
        while let Some(u) = q.pop_front() {
            for &v in &adj_vert[u] {
                if !visited[v] {
                    visited[v] = true;
                    q.push_back(v);
                }
            }
        }
    }
    inv.connected_components = comps;
    inv.surface_area = 0.5 * area2;
    inv.volume = vol6 / 6.0;
    inv.compactness = if inv.surface_area > 1e-12 {
        inv.volume.abs() / inv.surface_area.powf(1.5)
    } else {
        0.0
    };
    inv.watertight = valid_tris >= 4
        && inv.nan_verts == 0
        && inv.boundary_edges == 0
        && inv.non_manifold_edges == 0
        && inv.inconsistent_winding_edges == 0
        && inv.volume.abs() > 1e-10;

    if inv.watertight && inv.connected_components > 0 {
        let chi = inv.unique_verts as i64 - total_edges as i64 + valid_tris as i64;
        // For C closed orientable components: chi = 2*C - 2*g => g = C - chi/2
        inv.genus = (inv.connected_components as i64 - chi / 2).max(0) as i32;
    }
    inv
}

/// Resolve semantic face selector into matching triangle indices (0..tris).
/// Coordinate convention (MeshForge Y-up, +Z front):
/// `all`, `top` (+Y), `bottom` (-Y), `front` (+Z), `back` (-Z), `right` (+X), `left` (-X),
/// `sides` (|ny| < 0.45), `outer` (top-half distance from center), `inner`, `bevel` (diagonal normals),
/// plus numeric filters `y>0.5`, `y<0.2`, `x>0`, `z<0`, and `+` unions (`top+front`).
pub fn select_triangles(mesh: &Mesh, selector: &str) -> Vec<usize> {
    let tri_cnt = mesh.indices.len() / 3;
    if tri_cnt == 0 {
        return Vec::new();
    }
    let clean = selector.trim().to_ascii_lowercase();
    if clean.is_empty() || clean == "all" || clean == "*" {
        return (0..tri_cnt).collect();
    }
    let (mn, mx) = mesh.bounds();
    let center = (mn + mx) * 0.5;
    let ext = (mx - mn).max(Vec3::new(1e-4, 1e-4, 1e-4));
    let parts: Vec<&str> = clean.split('+').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();

    let mut out = Vec::new();
    for ti in 0..tri_cnt {
        let i0 = mesh.indices[ti * 3] as usize;
        let i1 = mesh.indices[ti * 3 + 1] as usize;
        let i2 = mesh.indices[ti * 3 + 2] as usize;
        if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() {
            continue;
        }
        let p0 = Vec3::from_arr(mesh.positions[i0]);
        let p1 = Vec3::from_arr(mesh.positions[i1]);
        let p2 = Vec3::from_arr(mesh.positions[i2]);
        let n = (p1 - p0).cross(p2 - p0).norm();
        let c = (p0 + p1 + p2) * (1.0 / 3.0);

        let matched = parts.iter().any(|&tok| match tok {
            "all" | "*" => true,
            "top" | "up" => n.y > 0.72,
            "bottom" | "bot" | "down" => n.y < -0.72,
            "front" => n.z > 0.72,
            "back" | "rear" => n.z < -0.72,
            "right" => n.x > 0.72,
            "left" => n.x < -0.72,
            "sides" | "side" | "walls" => n.y.abs() < 0.48,
            "top_cap" => n.y > 0.72 && (mx.y - c.y) <= ext.y * 0.12,
            "bottom_cap" | "bot_cap" => n.y < -0.72 && (c.y - mn.y) <= ext.y * 0.12,
            "bevel" | "chamfer" | "slant" => {
                let ax = n.x.abs();
                let ay = n.y.abs();
                let az = n.z.abs();
                ax.max(ay).max(az) < 0.92
            }
            "outer" => (c - center).dot(n) > 0.0,
            "inner" | "cavity" => (c - center).dot(n) < -1e-3,
            _ => eval_axis_predicate(tok, c),
        });
        if matched {
            out.push(ti);
        }
    }
    out
}

fn eval_axis_predicate(tok: &str, c: Vec3) -> bool {
    let bytes = tok.as_bytes();
    if bytes.len() < 3 {
        return false;
    }
    let val = match bytes[0] {
        b'x' => c.x,
        b'y' => c.y,
        b'z' => c.z,
        _ => return false,
    };
    if let Some(rhs) = tok[1..].strip_prefix(">=") {
        rhs.parse::<f32>().map(|v| val >= v).unwrap_or(false)
    } else if let Some(rhs) = tok[1..].strip_prefix("<=") {
        rhs.parse::<f32>().map(|v| val <= v).unwrap_or(false)
    } else if let Some(rhs) = tok[1..].strip_prefix('>') {
        rhs.parse::<f32>().map(|v| val > v).unwrap_or(false)
    } else if let Some(rhs) = tok[1..].strip_prefix('<') {
        rhs.parse::<f32>().map(|v| val < v).unwrap_or(false)
    } else {
        false
    }
}

/// Resolve semantic edge selector into quantized undirected edges `((i32,i32,i32),(i32,i32,i32))`
/// compatible with `src/mesh/bevel.rs` (`qpos` at 2000.0).
/// Selectors: `sharp`, `sharp:<deg>`, `all`, `vertical`, `horizontal`, `top_rim`, `bottom_rim`, `outer_rim`, `boundary`.
pub fn select_bevel_edges(
    mesh: &Mesh,
    selector: &str,
    default_crease_deg: f32,
) -> HashSet<((i32, i32, i32), (i32, i32, i32))> {
    let mut out = HashSet::new();
    let tri_cnt = mesh.indices.len() / 3;
    if tri_cnt == 0 {
        return out;
    }
    let clean = selector.trim().to_ascii_lowercase();
    let (sel_kind, deg) = if let Some(rest) = clean.strip_prefix("sharp:") {
        ("sharp", rest.parse::<f32>().unwrap_or(default_crease_deg))
    } else {
        (clean.as_str(), default_crease_deg)
    };
    let cos_thresh = deg.clamp(2.0, 175.0).to_radians().cos();
    let (mn, mx) = mesh.bounds();
    let ext = (mx - mn).max(Vec3::new(1e-4, 1e-4, 1e-4));
    let q3 = |p: [f32; 3]| (
        (p[0] * 2000.0).round() as i32,
        (p[1] * 2000.0).round() as i32,
        (p[2] * 2000.0).round() as i32,
    );

    // Map undirected quantized edge -> list of (face_normal, endpoint_a, endpoint_b)
    let mut edge_faces: HashMap<((i32, i32, i32), (i32, i32, i32)), Vec<(Vec3, Vec3, Vec3)>> =
        HashMap::with_capacity(tri_cnt * 2);

    for t in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
        if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() {
            continue;
        }
        let p = [
            Vec3::from_arr(mesh.positions[i0]),
            Vec3::from_arr(mesh.positions[i1]),
            Vec3::from_arr(mesh.positions[i2]),
        ];
        let fnrm = (p[1] - p[0]).cross(p[2] - p[0]).norm();
        if fnrm.len_sq() < 1e-10 {
            continue;
        }
        let qp = [q3(mesh.positions[i0]), q3(mesh.positions[i1]), q3(mesh.positions[i2])];
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            if qp[a] == qp[b] {
                continue;
            }
            let key = if qp[a] <= qp[b] { (qp[a], qp[b]) } else { (qp[b], qp[a]) };
            edge_faces.entry(key).or_default().push((fnrm, p[a], p[b]));
        }
    }

    for (key, faces) in edge_faces {
        if faces.is_empty() {
            continue;
        }
        let (_, pa, pb) = faces[0];
        let dir = (pb - pa).norm();
        let mid = (pa + pb) * 0.5;
        let is_boundary = faces.len() == 1;
        let mut is_sharp = false;
        let mut has_top = false;
        let mut has_bot = false;
        let mut has_side = false;
        for i in 0..faces.len() {
            let n = faces[i].0;
            if n.y > 0.72 { has_top = true; }
            if n.y < -0.72 { has_bot = true; }
            if n.y.abs() < 0.48 { has_side = true; }
            for j in (i + 1)..faces.len() {
                if faces[i].0.dot(faces[j].0) < cos_thresh {
                    is_sharp = true;
                }
            }
        }

        let keep = match sel_kind {
            "" | "sharp" | "crease" => is_sharp,
            "all" => is_sharp || is_boundary,
            "boundary" => is_boundary,
            "vertical" | "vert" => is_sharp && dir.y.abs() > 0.78,
            "horizontal" | "horiz" => is_sharp && dir.y.abs() < 0.25,
            "top_rim" | "top" => (is_sharp || is_boundary) && ((has_top && has_side) || (mx.y - mid.y) <= ext.y * 0.08 && dir.y.abs() < 0.3),
            "bottom_rim" | "bot_rim" | "bottom" => (is_sharp || is_boundary) && ((has_bot && has_side) || (mid.y - mn.y) <= ext.y * 0.08 && dir.y.abs() < 0.3),
            "outer_rim" | "rim" => {
                let cx = (mn.x + mx.x) * 0.5;
                let cz = (mn.z + mx.z) * 0.5;
                let rx = (mid.x - cx).abs() / (ext.x * 0.5);
                let rz = (mid.z - cz).abs() / (ext.z * 0.5);
                (is_sharp || is_boundary) && rx.max(rz) > 0.75
            }
            _ => is_sharp,
        };
        if keep {
            out.insert(key);
        }
    }
    out
}

#[derive(Clone, Debug, Default)]
pub struct SectionReport {
    pub loops: usize,
    pub segments: usize,
    pub area: f64,
    pub perimeter: f64,
    pub min_2d: [f32; 2],
    pub max_2d: [f32; 2],
}

/// Computes exact 2D cross-section loops, area, and perimeter by slicing world-space mesh on `axis == coord`.
pub fn compute_mesh_section(mesh: &Mesh, wm: Mat4, axis: char, coord: f32) -> SectionReport {
    let (ax, u_ax, v_ax) = match axis.to_ascii_lowercase() {
        'x' => (0usize, 2usize, 1usize),
        'z' => (2usize, 0usize, 1usize),
        _ => (1usize, 0usize, 2usize),
    };
    let mut segs: Vec<([f64; 2], [f64; 2])> = Vec::new();
    let eps = 1e-6f64;
    let c64 = coord as f64;

    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() {
            continue;
        }
        let wp = [
            wm.transform_point(Vec3::from_arr(mesh.positions[i0])).to_arr(),
            wm.transform_point(Vec3::from_arr(mesh.positions[i1])).to_arr(),
            wm.transform_point(Vec3::from_arr(mesh.positions[i2])).to_arr(),
        ];
        let d = [wp[0][ax] as f64 - c64, wp[1][ax] as f64 - c64, wp[2][ax] as f64 - c64];
        let mut hits: Vec<[f64; 2]> = Vec::with_capacity(2);
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let da = d[a];
            let db = d[b];
            if (da > eps && db < -eps) || (da < -eps && db > eps) {
                let t = da / (da - db);
                let pu = wp[a][u_ax] as f64 + (wp[b][u_ax] as f64 - wp[a][u_ax] as f64) * t;
                let pv = wp[a][v_ax] as f64 + (wp[b][v_ax] as f64 - wp[a][v_ax] as f64) * t;
                hits.push([pu, pv]);
            } else if da.abs() <= eps && db.abs() > eps {
                hits.push([wp[a][u_ax] as f64, wp[a][v_ax] as f64]);
            }
        }
        // Deduplicate near-identical hit points
        let mut uniq: Vec<[f64; 2]> = Vec::with_capacity(2);
        for h in hits {
            if !uniq.iter().any(|u| (u[0] - h[0]).hypot(u[1] - h[1]) < 1e-5) {
                uniq.push(h);
            }
        }
        if uniq.len() >= 2 {
            segs.push((uniq[0], uniq[1]));
        }
    }

    let mut rep = SectionReport {
        segments: segs.len(),
        ..Default::default()
    };
    if segs.is_empty() {
        return rep;
    }

    let mut mn = [f64::INFINITY; 2];
    let mut mx = [f64::NEG_INFINITY; 2];
    for &(a, b) in &segs {
        rep.perimeter += (b[0] - a[0]).hypot(b[1] - a[1]);
        for p in [a, b] {
            mn[0] = mn[0].min(p[0]);
            mn[1] = mn[1].min(p[1]);
            mx[0] = mx[0].max(p[0]);
            mx[1] = mx[1].max(p[1]);
        }
    }
    rep.min_2d = [mn[0] as f32, mn[1] as f32];
    rep.max_2d = [mx[0] as f32, mx[1] as f32];

    // Chain 2D segments into loops via quantized endpoints
    let q2 = |p: [f64; 2]| ((p[0] * 1e4).round() as i64, (p[1] * 1e4).round() as i64);
    let mut adj: HashMap<(i64, i64), Vec<(usize, [f64; 2], (i64, i64))>> = HashMap::new();
    for (si, &(a, b)) in segs.iter().enumerate() {
        let qa = q2(a);
        let qb = q2(b);
        if qa == qb {
            continue;
        }
        adj.entry(qa).or_default().push((si, b, qb));
        adj.entry(qb).or_default().push((si, a, qa));
    }

    let mut used = vec![false; segs.len()];
    let mut loop_areas: Vec<f64> = Vec::new();
    for si in 0..segs.len() {
        if used[si] {
            continue;
        }
        used[si] = true;
        let (p0, p1) = segs[si];
        let start_q = q2(p0);
        let mut cur_q = q2(p1);
        let mut poly = vec![p0, p1];
        let mut closed = false;
        for _ in 0..segs.len() {
            if cur_q == start_q {
                closed = true;
                break;
            }
            let next = adj.get(&cur_q).and_then(|list| {
                list.iter().find(|&&(idx, _, _)| !used[idx]).copied()
            });
            if let Some((nidx, np, nq)) = next {
                used[nidx] = true;
                poly.push(np);
                cur_q = nq;
            } else {
                break;
            }
        }
        if closed && poly.len() >= 3 {
            let mut a2 = 0.0f64;
            for i in 0..poly.len() {
                let j = (i + 1) % poly.len();
                a2 += poly[i][0] * poly[j][1] - poly[j][0] * poly[i][1];
            }
            loop_areas.push(0.5 * a2.abs());
        }
    }
    rep.loops = loop_areas.len();
    // Outer loop(s) minus nested hole loop(s): sort descending; largest is outer, subsequent nested are subtracted if inside
    loop_areas.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    if !loop_areas.is_empty() {
        let mut net = loop_areas[0];
        for &a in &loop_areas[1..] {
            if a < loop_areas[0] * 0.99 {
                net = (net - a).max(0.0);
            } else {
                net += a;
            }
        }
        rep.area = net;
    }
    rep
}

/// Estimates wall thickness (`min`, `p05`, `median`) via inward-ray shooting from sampled triangle centroids.
pub fn probe_wall_thickness(mesh: &Mesh, max_samples: usize) -> Option<(f32, f32, f32)> {
    let tri_cnt = mesh.indices.len() / 3;
    if tri_cnt < 4 {
        return None;
    }
    let (mn, mx) = mesh.bounds();
    let diag = (mx - mn).len().max(1e-4);
    let eps = diag * 1e-4;
    let step = (tri_cnt / max_samples.max(16)).max(1);

    let mut tris: Vec<(Vec3, Vec3, Vec3, Vec3)> = Vec::with_capacity(tri_cnt);
    for t in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
        if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() {
            continue;
        }
        let a = Vec3::from_arr(mesh.positions[i0]);
        let b = Vec3::from_arr(mesh.positions[i1]);
        let c = Vec3::from_arr(mesh.positions[i2]);
        let cr = (b - a).cross(c - a);
        let len = cr.len();
        if len > 1e-8 {
            tris.push((a, b, c, cr * (1.0 / len)));
        }
    }
    if tris.len() < 4 {
        return None;
    }

    let mut dists: Vec<f32> = Vec::with_capacity(max_samples);
    for (ti, &(a, b, c, n)) in tris.iter().enumerate().step_by(step) {
        let orig = (a + b + c) * (1.0 / 3.0) - n * eps;
        let dir = -n;
        let mut best = f32::INFINITY;
        for (oi, &(v0, v1, v2, on)) in tris.iter().enumerate() {
            if oi == ti || on.dot(n) > 0.25 {
                continue;
            }
            let e1 = v1 - v0;
            let e2 = v2 - v0;
            let p = dir.cross(e2);
            let det = e1.dot(p);
            if det.abs() < 1e-8 {
                continue;
            }
            let inv = 1.0 / det;
            let tv = orig - v0;
            let u = tv.dot(p) * inv;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let q = tv.cross(e1);
            let v = dir.dot(q) * inv;
            if v < 0.0 || u + v > 1.0 {
                continue;
            }
            let t = e2.dot(q) * inv;
            if t > eps && t < best {
                best = t;
            }
        }
        if best.is_finite() {
            dists.push(best);
        }
    }
    if dists.is_empty() {
        return None;
    }
    dists.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = dists.len();
    Some((dists[0], dists[n / 20], dists[n / 2]))
}
