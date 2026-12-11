// Clean-room Concavity-Guided Recursive Plane-Splitting Convex Decomposition (V-HACD).
// Produces compact, outward-wound, watertight convex hull meshes for AAA concave physics colliders.

use std::collections::{HashMap, HashSet};

use crate::math::{Mat4, Vec2, Vec3};
use super::Mesh;

#[derive(Clone, Copy)]
struct SplitTri {
    v: [Vec3; 3],
}

struct Part {
    voxels: Vec<Vec3>,
    tris: Vec<SplitTri>,
    hull: Mesh,
    hull_vol: f32,
    concavity: f32,
    done: bool,
}

#[inline]
fn tri_normal(a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    (b - a).cross(c - a)
}

/// Generates 66 well-distributed unit directions (26 canonical + 40 golden-spiral)
/// for fast extremal point extraction on convex hull construction.
fn hull_sample_dirs() -> Vec<Vec3> {
    let mut dirs = Vec::with_capacity(66);
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                if dx == 0 && dy == 0 && dz == 0 {
                    continue;
                }
                dirs.push(Vec3::new(dx as f32, dy as f32, dz as f32).norm());
            }
        }
    }
    let n = 40usize;
    let ga = std::f32::consts::PI * (3.0 - 5.0f32.sqrt());
    for i in 0..n {
        let y = 1.0 - (i as f32 + 0.5) * (2.0 / n as f32);
        let r = (1.0 - y * y).max(0.0).sqrt();
        let theta = ga * i as f32;
        let (st, ct) = theta.sin_cos();
        dirs.push(Vec3::new(r * ct, y, r * st).norm());
    }
    dirs
}

/// Extracts up to `dirs.len()` deduplicated extreme points from `pts`.
fn extract_extreme_points(pts: &[Vec3], dirs: &[Vec3], eps_sq: f32) -> Vec<Vec3> {
    let mut out: Vec<Vec3> = Vec::with_capacity(dirs.len());
    if pts.is_empty() {
        return out;
    }
    for &d in dirs {
        let mut best_dot = f32::NEG_INFINITY;
        let mut best_p = pts[0];
        for &p in pts {
            let dp = p.dot(d);
            if dp > best_dot {
                best_dot = dp;
                best_p = p;
            }
        }
        if !out.iter().any(|e| (*e - best_p).len_sq() <= eps_sq) {
            out.push(best_p);
        }
    }
    out
}

#[derive(Clone, Copy)]
struct HullFace {
    v: [usize; 3],
    n: Vec3,
    d: f32,
    alive: bool,
}

fn make_box_mesh(mn: Vec3, mx: Vec3) -> Mesh {
    let c = (mn + mx) * 0.5;
    let s = (mx - mn).max(Vec3::new(0.02, 0.02, 0.02));
    let mut bx = super::create_primitive("box", &[format!("{:.4},{:.4},{:.4}", s.x, s.y, s.z)]);
    bx.transform(Mat4::from_translation(c.to_arr()));
    bx
}

fn bounds_of_pts(pts: &[Vec3]) -> (Vec3, Vec3) {
    let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    for &p in pts {
        mn = mn.min(p);
        mx = mx.max(p);
    }
    (mn, mx)
}

/// Clean-room incremental 3D convex hull (beneath-beyond) over a point cloud.
/// Produces a watertight, outward-wound, coplanar-deduplicated convex polyhedron.
fn build_convex_hull(pts: &[Vec3], dirs: &[Vec3]) -> Mesh {
    if pts.len() < 4 {
        if pts.is_empty() {
            return Mesh::new();
        }
        let (mn, mx) = bounds_of_pts(pts);
        return make_box_mesh(mn, mx);
    }
    let (mn, mx) = bounds_of_pts(pts);
    let diag = (mx - mn).len().max(1e-4);
    let eps = diag * 2e-4;
    let verts = extract_extreme_points(pts, dirs, (eps * 2.0) * (eps * 2.0));
    if verts.len() < 4 {
        return make_box_mesh(mn, mx);
    }

    // 1. Seed non-degenerate initial tetrahedron (i0, i1, i2, i3)
    let mut i0 = 0usize;
    for i in 1..verts.len() {
        if verts[i].x < verts[i0].x {
            i0 = i;
        }
    }
    let mut i1 = i0;
    let mut best_d2 = -1.0f32;
    for i in 0..verts.len() {
        if i == i0 { continue; }
        let d2 = (verts[i] - verts[i0]).len_sq();
        if d2 > best_d2 {
            best_d2 = d2;
            i1 = i;
        }
    }
    if best_d2 < eps * eps {
        return make_box_mesh(mn, mx);
    }
    let line_dir = (verts[i1] - verts[i0]).norm();
    let mut i2 = i0;
    let mut best_line_d2 = -1.0f32;
    for i in 0..verts.len() {
        if i == i0 || i == i1 { continue; }
        let rel = verts[i] - verts[i0];
        let perp = rel - line_dir * rel.dot(line_dir);
        let d2 = perp.len_sq();
        if d2 > best_line_d2 {
            best_line_d2 = d2;
            i2 = i;
        }
    }
    if best_line_d2 < eps * eps {
        return make_box_mesh(mn, mx);
    }
    let base_n = tri_normal(verts[i0], verts[i1], verts[i2]).norm();
    let mut i3 = i0;
    let mut best_plane_d = -1.0f32;
    for i in 0..verts.len() {
        if i == i0 || i == i1 || i == i2 { continue; }
        let d = (verts[i] - verts[i0]).dot(base_n).abs();
        if d > best_plane_d {
            best_plane_d = d;
            i3 = i;
        }
    }
    if best_plane_d < eps {
        return make_box_mesh(mn, mx);
    }

    let interior = (verts[i0] + verts[i1] + verts[i2] + verts[i3]) * 0.25;
    let make_face = |a: usize, b: usize, c: usize| -> Option<HullFace> {
        let mut n = tri_normal(verts[a], verts[b], verts[c]);
        let len = n.len();
        if len < 1e-9 {
            return None;
        }
        n = n * (1.0 / len);
        let mut v = [a, b, c];
        if n.dot(interior - verts[a]) > 0.0 {
            n = -n;
            v.swap(1, 2);
        }
        let d = n.dot(verts[v[0]]);
        Some(HullFace { v, n, d, alive: true })
    };

    let mut faces: Vec<HullFace> = Vec::with_capacity(verts.len() * 3);
    for &[a, b, c] in &[
        [i0, i1, i2],
        [i0, i2, i3],
        [i0, i3, i1],
        [i1, i3, i2],
    ] {
        if let Some(f) = make_face(a, b, c) {
            faces.push(f);
        }
    }
    if faces.len() < 4 {
        return make_box_mesh(mn, mx);
    }

    // 2. Incremental beneath-beyond insertion with manifold horizon verification
    for pi in 0..verts.len() {
        if pi == i0 || pi == i1 || pi == i2 || pi == i3 {
            continue;
        }
        let p = verts[pi];
        let mut visible: Vec<usize> = Vec::new();
        for (fi, f) in faces.iter().enumerate() {
            if f.alive && (f.n.dot(p) - f.d) > eps {
                visible.push(fi);
            }
        }
        if visible.is_empty() {
            continue;
        }

        // Collect directed edges of visible faces; an edge (a, b) is on the horizon iff (b, a) is NOT visible.
        let mut vis_edges: HashSet<(usize, usize)> = HashSet::with_capacity(visible.len() * 3);
        for &fi in &visible {
            let [a, b, c] = faces[fi].v;
            vis_edges.insert((a, b));
            vis_edges.insert((b, c));
            vis_edges.insert((c, a));
        }
        let mut horizon: Vec<(usize, usize)> = Vec::new();
        for &(a, b) in &vis_edges {
            if !vis_edges.contains(&(b, a)) {
                horizon.push((a, b));
            }
        }
        if horizon.len() < 3 {
            continue;
        }

        // Verify simple manifold horizon loop (each vertex has out-degree == 1 and in-degree == 1)
        let mut out_deg: HashMap<usize, usize> = HashMap::with_capacity(horizon.len());
        let mut in_deg: HashMap<usize, usize> = HashMap::with_capacity(horizon.len());
        let mut simple = true;
        for &(a, b) in &horizon {
            let od = out_deg.entry(a).or_insert(0);
            *od += 1;
            let id = in_deg.entry(b).or_insert(0);
            *id += 1;
            if *od > 1 || *id > 1 {
                simple = false;
                break;
            }
        }
        if !simple || out_deg.len() != horizon.len() || in_deg.len() != horizon.len() {
            continue;
        }

        // Verify all new triangles are non-degenerate before committing
        let mut new_faces: Vec<HullFace> = Vec::with_capacity(horizon.len());
        let mut ok = true;
        for &(a, b) in &horizon {
            match make_face(a, b, pi) {
                Some(nf) => new_faces.push(nf),
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok {
            continue;
        }
        for &fi in &visible {
            faces[fi].alive = false;
        }
        faces.extend(new_faces);
    }

    // 3. Merge coplanar faces (group alive faces with nearly identical plane (n, d)) and fan-triangulate each convex polygon
    let alive_faces: Vec<HullFace> = faces.into_iter().filter(|f| f.alive).collect();
    if alive_faces.len() < 4 {
        return make_box_mesh(mn, mx);
    }

    let mut visited = vec![false; alive_faces.len()];
    let mut out = Mesh::new();
    let coplanar_cos = 0.9998f32; // ~1.1 deg tolerance for clean flat-face deduplication
    let coplanar_d = eps * 1.2;

    for i in 0..alive_faces.len() {
        if visited[i] { continue; }
        visited[i] = true;
        let base_n = alive_faces[i].n;
        let base_d = alive_faces[i].d;
        let mut poly_verts: Vec<usize> = Vec::new();
        for &vi in &alive_faces[i].v {
            if !poly_verts.contains(&vi) {
                poly_verts.push(vi);
            }
        }
        for j in (i + 1)..alive_faces.len() {
            if visited[j] { continue; }
            if alive_faces[j].n.dot(base_n) >= coplanar_cos
                && (alive_faces[j].d - base_d).abs() <= coplanar_d
            {
                visited[j] = true;
                for &vi in &alive_faces[j].v {
                    if !poly_verts.contains(&vi) {
                        poly_verts.push(vi);
                    }
                }
            }
        }
        if poly_verts.len() < 3 { continue; }

        if poly_verts.len() == 3 {
            let [a, b, c] = alive_faces[i].v;
            let pa = verts[a];
            let pb = verts[b];
            let pc = verts[c];
            let base = out.positions.len() as u32;
            out.push_vert(pa, base_n, Vec2::new(0.0, 0.0));
            out.push_vert(pb, base_n, Vec2::new(1.0, 0.0));
            out.push_vert(pc, base_n, Vec2::new(0.5, 1.0));
            out.push_tri(base, base + 1, base + 2);
            continue;
        }

        // Order coplanar polygon vertices CCW around base_n and fan-triangulate
        let mut center = Vec3::ZERO;
        for &vi in &poly_verts {
            center = center + verts[vi];
        }
        center = center * (1.0 / poly_verts.len() as f32);
        let up = if base_n.y.abs() < 0.9 {
            Vec3::new(0.0, 1.0, 0.0)
        } else {
            Vec3::new(1.0, 0.0, 0.0)
        };
        let tx = up.cross(base_n).norm();
        let ty = base_n.cross(tx).norm();
        poly_verts.sort_by(|&a, &b| {
            let da = verts[a] - center;
            let db = verts[b] - center;
            let aa = da.dot(ty).atan2(da.dot(tx));
            let ab = db.dot(ty).atan2(db.dot(tx));
            aa.total_cmp(&ab)
        });

        let base = out.positions.len() as u32;
        for &vi in &poly_verts {
            let p = verts[vi];
            let rel = p - center;
            out.push_vert(p, base_n, Vec2::new(rel.dot(tx), rel.dot(ty)));
        }
        let p0 = verts[poly_verts[0]];
        for k in 1..(poly_verts.len() - 1) {
            let p1 = verts[poly_verts[k]];
            let p2 = verts[poly_verts[k + 1]];
            if tri_normal(p0, p1, p2).dot(base_n) >= 0.0 {
                out.push_tri(base, base + k as u32, base + k as u32 + 1);
            } else {
                out.push_tri(base, base + k as u32 + 1, base + k as u32);
            }
        }
    }

    if out.indices.is_empty() {
        return make_box_mesh(mn, mx);
    }
    super::ensure_outward_winding(&mut out);
    out
}

/// Computes fast convex hull volume for a candidate voxel subset (uses compact 26-dir hull).
fn quick_hull_volume(pts: &[Vec3], dirs26: &[Vec3]) -> f32 {
    if pts.len() < 4 {
        return 0.0;
    }
    let hull = build_convex_hull(pts, dirs26);
    super::signed_volume(&hull).abs()
}

/// Clips a triangle against plane `p.dot(normal) <= d` (left) and `p.dot(normal) >= d` (right).
fn split_tri_by_plane(tri: SplitTri, normal: Vec3, d: f32, left: &mut Vec<SplitTri>, right: &mut Vec<SplitTri>) {
    let eps = 1e-5;
    let s = [
        tri.v[0].dot(normal) - d,
        tri.v[1].dot(normal) - d,
        tri.v[2].dot(normal) - d,
    ];
    let mut neg_cnt = 0usize;
    let mut pos_cnt = 0usize;
    for &sd in &s {
        if sd < -eps { neg_cnt += 1; }
        else if sd > eps { pos_cnt += 1; }
    }
    if pos_cnt == 0 {
        left.push(tri);
        return;
    }
    if neg_cnt == 0 {
        right.push(tri);
        return;
    }

    let mut poly_l: Vec<Vec3> = Vec::with_capacity(4);
    let mut poly_r: Vec<Vec3> = Vec::with_capacity(4);
    for k in 0..3 {
        let kn = (k + 1) % 3;
        let p0 = tri.v[k];
        let p1 = tri.v[kn];
        let s0 = s[k];
        let s1 = s[kn];
        if s0 <= eps { poly_l.push(p0); }
        if s0 >= -eps { poly_r.push(p0); }
        if (s0 < -eps && s1 > eps) || (s0 > eps && s1 < -eps) {
            let t = (s0 / (s0 - s1)).clamp(0.0, 1.0);
            let ip = p0 + (p1 - p0) * t;
            poly_l.push(ip);
            poly_r.push(ip);
        }
    }
    if poly_l.len() >= 3 {
        for k in 1..(poly_l.len() - 1) {
            left.push(SplitTri { v: [poly_l[0], poly_l[k], poly_l[k + 1]] });
        }
    }
    if poly_r.len() >= 3 {
        for k in 1..(poly_r.len() - 1) {
            right.push(SplitTri { v: [poly_r[0], poly_r[k], poly_r[k + 1]] });
        }
    }
}

/// Voxelizes mesh interior + surface into a coarse grid for accurate solid-volume concavity measurement.
fn voxelize_for_vhacd(mesh: &Mesh, res: usize) -> (Vec<Vec3>, f32) {
    let (mn, mx) = mesh.bounds();
    let ext = mx - mn;
    let max_d = ext.x.max(ext.y).max(ext.z).max(1e-3);
    let step = max_d / res as f32;
    let nx = ((ext.x / step).ceil() as usize).clamp(1, res);
    let ny = ((ext.y / step).ceil() as usize).clamp(1, res);
    let nz = ((ext.z / step).ceil() as usize).clamp(1, res);

    let bvh = super::bvh_bake::SimpleBvh::from_mesh(mesh);
    let mut occ = vec![false; nx * ny * nz];
    let idx = |x: usize, y: usize, z: usize| (z * ny + y) * nx + x;

    // 1. Interior fill via +X ray parity
    for z in 0..nz {
        let pz = mn.z + (z as f32 + 0.5) * step;
        for y in 0..ny {
            let py = mn.y + (y as f32 + 0.5) * step;
            let hits = bvh.ray_all_x_hits(mn.x - step, py, pz);
            if hits.len() < 2 { continue; }
            let mut hi = 0usize;
            for x in 0..nx {
                let px = mn.x + (x as f32 + 0.5) * step;
                while hi < hits.len() && hits[hi] < px { hi += 1; }
                if (hi & 1) == 1 {
                    occ[idx(x, y, z)] = true;
                }
            }
        }
    }

    // 2. Surface rasterization so thin walls / open shells are always captured
    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() {
            continue;
        }
        let p0 = Vec3::from_arr(mesh.positions[i0]);
        let p1 = Vec3::from_arr(mesh.positions[i1]);
        let p2 = Vec3::from_arr(mesh.positions[i2]);
        let longest = (p1 - p0).len().max((p2 - p0).len()).max((p2 - p1).len());
        let steps = ((longest / (step * 0.75)).ceil() as usize).clamp(1, 24);
        for iu in 0..=steps {
            for iv in 0..=(steps - iu) {
                let u = iu as f32 / steps as f32;
                let v = iv as f32 / steps as f32;
                let w = 1.0 - u - v;
                let p = p0 * w + p1 * u + p2 * v;
                let gx = (((p.x - mn.x) / step).floor() as isize).clamp(0, nx as isize - 1) as usize;
                let gy = (((p.y - mn.y) / step).floor() as isize).clamp(0, ny as isize - 1) as usize;
                let gz = (((p.z - mn.z) / step).floor() as isize).clamp(0, nz as isize - 1) as usize;
                occ[idx(gx, gy, gz)] = true;
            }
        }
    }

    let mut voxels = Vec::new();
    for z in 0..nz {
        let pz = mn.z + (z as f32 + 0.5) * step;
        for y in 0..ny {
            let py = mn.y + (y as f32 + 0.5) * step;
            for x in 0..nx {
                if occ[idx(x, y, z)] {
                    let px = mn.x + (x as f32 + 0.5) * step;
                    voxels.push(Vec3::new(px, py, pz));
                }
            }
        }
    }
    (voxels, step * step * step)
}

fn collect_part_points(tris: &[SplitTri], voxels: &[Vec3]) -> Vec<Vec3> {
    if !tris.is_empty() {
        let mut pts = Vec::with_capacity(tris.len() * 3);
        for t in tris {
            pts.push(t.v[0]);
            pts.push(t.v[1]);
            pts.push(t.v[2]);
        }
        pts
    } else {
        voxels.to_vec()
    }
}

/// Clean-room concavity-guided recursive plane-splitting convex decomposition (V-HACD).
/// Splits concave meshes along highest-concavity planes up to `max_hulls` (default 8 if 0),
/// returning clean, outward-wound, watertight convex hull meshes for AAA game physics colliders.
pub fn decompose_convex_hulls(mesh: &Mesh, max_hulls: usize) -> Vec<Mesh> {
    if mesh.positions.is_empty() || mesh.indices.len() < 3 {
        return Vec::new();
    }
    let max_h = if max_hulls == 0 { 8 } else { max_hulls.clamp(1, 32) };
    let dirs_full = hull_sample_dirs();
    let dirs_fast = &dirs_full[..26];

    let mut root_tris = Vec::with_capacity(mesh.indices.len() / 3);
    let mut all_pts = Vec::with_capacity(mesh.positions.len());
    for &p in &mesh.positions {
        all_pts.push(Vec3::from_arr(p));
    }
    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() {
            continue;
        }
        let a = Vec3::from_arr(mesh.positions[i0]);
        let b = Vec3::from_arr(mesh.positions[i1]);
        let c = Vec3::from_arr(mesh.positions[i2]);
        if tri_normal(a, b, c).len_sq() > 1e-12 {
            root_tris.push(SplitTri { v: [a, b, c] });
        }
    }
    if root_tris.is_empty() {
        return Vec::new();
    }

    let root_hull = build_convex_hull(&all_pts, &dirs_full);
    let root_hull_vol = super::signed_volume(&root_hull).abs().max(1e-6);
    if max_h == 1 {
        return vec![root_hull];
    }

    // Fast exit if the mesh is already closed & convex
    let closed = super::is_mostly_closed(mesh);
    let true_mesh_vol = if closed { super::signed_volume(mesh).abs() } else { 0.0 };
    if closed && true_mesh_vol > 1e-6 && ((root_hull_vol - true_mesh_vol) / root_hull_vol) < 0.035 {
        return vec![root_hull];
    }

    let (root_voxels, raw_vox_vol) = voxelize_for_vhacd(mesh, 20);
    if root_voxels.len() < 12 {
        return vec![root_hull];
    }
    // Calibrate voxel volume to match closed mesh volume accurately
    let vox_vol = if closed && true_mesh_vol > 1e-6 {
        let raw_total = (root_voxels.len() as f32 * raw_vox_vol).max(1e-6);
        raw_vox_vol * (true_mesh_vol / raw_total).clamp(0.45, 1.5)
    } else {
        raw_vox_vol
    };

    let root_actual = root_voxels.len() as f32 * vox_vol;
    let root_concavity = (root_hull_vol - root_actual).max(0.0);
    if root_concavity / root_hull_vol < 0.035 {
        return vec![root_hull];
    }

    let mut parts: Vec<Part> = vec![Part {
        voxels: root_voxels,
        tris: root_tris,
        hull: root_hull,
        hull_vol: root_hull_vol,
        concavity: root_concavity,
        done: false,
    }];

    // Candidate split axes: 3 cardinal + 3 diagonal axes (handles L-brackets, arches, rings, cross-shapes)
    let split_axes = [
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(0.70710677, 0.70710677, 0.0),
        Vec3::new(0.70710677, 0.0, 0.70710677),
        Vec3::new(0.0, 0.70710677, 0.70710677),
    ];
    let quantiles = [0.22f32, 0.36, 0.50, 0.64, 0.78];

    while parts.len() < max_h {
        // Select part with highest concavity
        let mut best_pi = None;
        let mut best_conc = 0.0f32;
        for (pi, p) in parts.iter().enumerate() {
            if !p.done && p.voxels.len() >= 10 && p.concavity > best_conc {
                best_conc = p.concavity;
                best_pi = Some(pi);
            }
        }
        let Some(pi) = best_pi else { break };
        if best_conc / root_hull_vol < 0.025 {
            break;
        }

        // Subsample voxels if dense to keep candidate search < 2ms
        let part_vox = &parts[pi].voxels;
        let stride = (part_vox.len() / 1200).max(1);
        let sample_vox: Vec<Vec3> = if stride > 1 {
            part_vox.iter().step_by(stride).copied().collect()
        } else {
            part_vox.clone()
        };
        let eff_vox_vol = vox_vol * stride as f32;
        let cur_hull_vol = parts[pi].hull_vol;
        let cur_conc = parts[pi].concavity;

        let mut best_plane: Option<(Vec3, f32)> = None;
        let mut best_score = cur_conc * 0.96; // Require meaningful concavity reduction

        let mut proj_buf: Vec<f32> = Vec::with_capacity(sample_vox.len());
        let mut left_s: Vec<Vec3> = Vec::with_capacity(sample_vox.len());
        let mut right_s: Vec<Vec3> = Vec::with_capacity(sample_vox.len());

        for (ai, &axis) in split_axes.iter().enumerate() {
            proj_buf.clear();
            let mut pmin = f32::MAX;
            let mut pmax = f32::MIN;
            for &v in &sample_vox {
                let pr = v.dot(axis);
                pmin = pmin.min(pr);
                pmax = pmax.max(pr);
                proj_buf.push(pr);
            }
            if (pmax - pmin) < 1e-4 {
                continue;
            }
            let qs: &[f32] = if ai < 3 { &quantiles } else { &[0.50] };
            for &q in qs {
                let split_d = pmin + (pmax - pmin) * q;
                left_s.clear();
                right_s.clear();
                for (vi, &pr) in proj_buf.iter().enumerate() {
                    if pr <= split_d {
                        left_s.push(sample_vox[vi]);
                    } else {
                        right_s.push(sample_vox[vi]);
                    }
                }
                if left_s.len() < 4 || right_s.len() < 4 {
                    continue;
                }
                let lv_hull = quick_hull_volume(&left_s, dirs_fast);
                let rv_hull = quick_hull_volume(&right_s, dirs_fast);
                let lv_act = left_s.len() as f32 * eff_vox_vol;
                let rv_act = right_s.len() as f32 * eff_vox_vol;
                let new_conc = (lv_hull - lv_act).max(0.0) + (rv_hull - rv_act).max(0.0);
                let imbalance = ((left_s.len() as f32 - right_s.len() as f32).abs()
                    / sample_vox.len() as f32)
                    * 0.04
                    * cur_hull_vol;
                let score = new_conc + imbalance;
                if score < best_score {
                    best_score = score;
                    best_plane = Some((axis, split_d));
                }
            }
        }

        let Some((split_n, split_d)) = best_plane else {
            parts[pi].done = true;
            continue;
        };

        // Commit split on both voxels and exact mesh triangles
        let old = parts.swap_remove(pi);
        let mut l_vox = Vec::with_capacity(old.voxels.len());
        let mut r_vox = Vec::with_capacity(old.voxels.len());
        for v in old.voxels {
            if v.dot(split_n) <= split_d {
                l_vox.push(v);
            } else {
                r_vox.push(v);
            }
        }
        let mut l_tris = Vec::with_capacity(old.tris.len());
        let mut r_tris = Vec::with_capacity(old.tris.len());
        for tri in old.tris {
            split_tri_by_plane(tri, split_n, split_d, &mut l_tris, &mut r_tris);
        }
        if l_vox.len() < 4 || r_vox.len() < 4 {
            // Rollback degenerate split
            let restored = Part {
                voxels: l_vox.into_iter().chain(r_vox).collect(),
                tris: l_tris.into_iter().chain(r_tris).collect(),
                hull: old.hull,
                hull_vol: old.hull_vol,
                concavity: old.concavity,
                done: true,
            };
            parts.push(restored);
            continue;
        }

        for (vox_sub, tri_sub) in [(l_vox, l_tris), (r_vox, r_tris)] {
            let pts = collect_part_points(&tri_sub, &vox_sub);
            let hull = build_convex_hull(&pts, &dirs_full);
            let hvol = super::signed_volume(&hull).abs().max(1e-6);
            let aval = vox_sub.len() as f32 * vox_vol;
            let conc = (hvol - aval).max(0.0);
            parts.push(Part {
                voxels: vox_sub,
                tris: tri_sub,
                hull,
                hull_vol: hvol,
                concavity: conc,
                done: false,
            });
        }
    }

    parts
        .into_iter()
        .filter(|p| !p.hull.indices.is_empty())
        .map(|p| p.hull)
        .collect()
}
