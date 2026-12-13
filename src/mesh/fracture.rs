// Clean-room Procedural Voronoi Fracture (half-space polygon clipping + watertight cut-plane capping)
// and Taubin Crease-Preserving Smooth (`quad_smooth`) for SDF/CSG joint topology cleanup.

use std::collections::HashMap;

use crate::math::Vec3;
use crate::mesh::Mesh;

fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

fn rand01(seed: u32, idx: u32) -> f32 {
    (hash_u32(seed.wrapping_mul(747796405).wrapping_add(idx.wrapping_mul(2891336453))) as f32)
        / (u32::MAX as f32)
}

fn plane_basis(n: Vec3) -> (Vec3, Vec3) {
    let up = if n.y.abs() < 0.9 {
        Vec3::new(0.0, 1.0, 0.0)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let t = up.cross(n).norm();
    let b = n.cross(t).norm();
    (t, b)
}

#[derive(Clone, Copy)]
struct ClipVert {
    p: Vec3,
    n: Vec3,
    uv: [f32; 2],
}

fn lerp_cv(a: ClipVert, b: ClipVert, t: f32) -> ClipVert {
    ClipVert {
        p: a.p + (b.p - a.p) * t,
        n: (a.n + (b.n - a.n) * t).norm(),
        uv: [
            a.uv[0] + (b.uv[0] - a.uv[0]) * t,
            a.uv[1] + (b.uv[1] - a.uv[1]) * t,
        ],
    }
}

/// Clips `mesh` to the half-space `(p - plane_p) · plane_n <= 0` and caps the cut plane cleanly.
fn clip_mesh_by_plane(mesh: &Mesh, plane_p: Vec3, plane_n: Vec3) -> Mesh {
    let mut out = Mesh::new();
    let mut cut_segs: Vec<(Vec3, Vec3)> = Vec::new();
    let eps = 1e-5f32;

    let push_v = |m: &mut Mesh, cv: ClipVert| -> u32 {
        let idx = m.positions.len() as u32;
        m.positions.push(cv.p.to_arr());
        m.normals.push(cv.n.to_arr());
        m.uvs.push(cv.uv);
        idx
    };

    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() {
            continue;
        }
        let vs = [
            ClipVert {
                p: Vec3::from_arr(mesh.positions[i0]),
                n: Vec3::from_arr(*mesh.normals.get(i0).unwrap_or(&[0.0, 1.0, 0.0])),
                uv: *mesh.uvs.get(i0).unwrap_or(&[0.0, 0.0]),
            },
            ClipVert {
                p: Vec3::from_arr(mesh.positions[i1]),
                n: Vec3::from_arr(*mesh.normals.get(i1).unwrap_or(&[0.0, 1.0, 0.0])),
                uv: *mesh.uvs.get(i1).unwrap_or(&[0.0, 0.0]),
            },
            ClipVert {
                p: Vec3::from_arr(mesh.positions[i2]),
                n: Vec3::from_arr(*mesh.normals.get(i2).unwrap_or(&[0.0, 1.0, 0.0])),
                uv: *mesh.uvs.get(i2).unwrap_or(&[0.0, 0.0]),
            },
        ];
        let ds = [
            (vs[0].p - plane_p).dot(plane_n),
            (vs[1].p - plane_p).dot(plane_n),
            (vs[2].p - plane_p).dot(plane_n),
        ];
        let ins = [ds[0] <= eps, ds[1] <= eps, ds[2] <= eps];
        let in_count = ins.iter().filter(|&&b| b).count();

        if in_count == 3 {
            let a = push_v(&mut out, vs[0]);
            let b = push_v(&mut out, vs[1]);
            let c = push_v(&mut out, vs[2]);
            out.push_tri(a, b, c);
        } else if in_count == 1 {
            // Rotate so k0 is the lone inside vertex
            let k0 = if ins[0] { 0 } else if ins[1] { 1 } else { 2 };
            let k1 = (k0 + 1) % 3;
            let k2 = (k0 + 2) % 3;
            let t01 = (ds[k0] / (ds[k0] - ds[k1])).clamp(0.0, 1.0);
            let t02 = (ds[k0] / (ds[k0] - ds[k2])).clamp(0.0, 1.0);
            let p01 = lerp_cv(vs[k0], vs[k1], t01);
            let p02 = lerp_cv(vs[k0], vs[k2], t02);
            let a = push_v(&mut out, vs[k0]);
            let b = push_v(&mut out, p01);
            let c = push_v(&mut out, p02);
            out.push_tri(a, b, c);
            if (p01.p - p02.p).len_sq() > 1e-10 {
                cut_segs.push((p01.p, p02.p));
            }
        } else if in_count == 2 {
            // Rotate so k0 is the lone outside vertex
            let k0 = if !ins[0] { 0 } else if !ins[1] { 1 } else { 2 };
            let k1 = (k0 + 1) % 3;
            let k2 = (k0 + 2) % 3;
            let t01 = (ds[k0] / (ds[k0] - ds[k1])).clamp(0.0, 1.0);
            let t02 = (ds[k0] / (ds[k0] - ds[k2])).clamp(0.0, 1.0);
            let p01 = lerp_cv(vs[k0], vs[k1], t01);
            let p02 = lerp_cv(vs[k0], vs[k2], t02);
            let v01 = push_v(&mut out, p01);
            let v1 = push_v(&mut out, vs[k1]);
            let v2 = push_v(&mut out, vs[k2]);
            let v02 = push_v(&mut out, p02);
            out.push_tri(v01, v1, v2);
            out.push_tri(v01, v2, v02);
            if (p02.p - p01.p).len_sq() > 1e-10 {
                cut_segs.push((p02.p, p01.p));
            }
        }
    }

    // Cap the cut plane cleanly with centroid fan aligned to outward `plane_n`
    if cut_segs.len() >= 3 {
        let mut center = Vec3::ZERO;
        let mut count = 0.0f32;
        for &(a, b) in &cut_segs {
            center = center + a + b;
            count += 2.0;
        }
        center = center * (1.0 / count.max(1.0));
        let (tu, tv) = plane_basis(plane_n);
        let uv_of = |p: Vec3| -> [f32; 2] {
            let d = p - center;
            [0.5 + d.dot(tu) * 0.5, 0.5 + d.dot(tv) * 0.5]
        };
        let c_idx = push_v(
            &mut out,
            ClipVert {
                p: center,
                n: plane_n,
                uv: [0.5, 0.5],
            },
        );
        for &(a, b) in &cut_segs {
            let tri_n = (a - center).cross(b - center);
            if tri_n.len_sq() < 1e-12 {
                continue;
            }
            let va = push_v(&mut out, ClipVert { p: a, n: plane_n, uv: uv_of(a) });
            let vb = push_v(&mut out, ClipVert { p: b, n: plane_n, uv: uv_of(b) });
            if tri_n.dot(plane_n) >= 0.0 {
                out.push_tri(c_idx, va, vb);
            } else {
                out.push_tri(c_idx, vb, va);
            }
        }
    }

    out
}

/// Splits `mesh` into `cells` watertight Voronoi shards returned as `(local_mesh, centroid_offset)`.
pub fn voronoi_fracture(mesh: &Mesh, cells: usize, seed: u32, gap: f32) -> Vec<(Mesh, [f32; 3])> {
    if mesh.positions.is_empty() || mesh.indices.len() < 3 {
        return Vec::new();
    }
    let cells = cells.clamp(2, 64);
    let gap = gap.clamp(0.0, 0.25);

    let (mn, mx) = mesh.bounds();
    let ext = mx - mn;
    if ext.x.max(ext.y).max(ext.z) < 1e-5 {
        return Vec::new();
    }

    // Stratified jittered 3D sites inside AABB for balanced shard proportions
    let nx = ((cells as f32).cbrt().ceil() as usize).max(1);
    let ny = (((cells + nx - 1) / nx) as f32).sqrt().ceil() as usize;
    let ny = ny.max(1);
    let nz = ((cells + nx * ny - 1) / (nx * ny)).max(1);

    let mut sites: Vec<Vec3> = Vec::with_capacity(cells);
    let mut k = 0u32;
    'outer: for ix in 0..nx {
        for iy in 0..ny {
            for iz in 0..nz {
                if sites.len() >= cells {
                    break 'outer;
                }
                let jx = (ix as f32 + 0.18 + 0.64 * rand01(seed, k * 3)) / nx as f32;
                let jy = (iy as f32 + 0.18 + 0.64 * rand01(seed, k * 3 + 1)) / ny as f32;
                let jz = (iz as f32 + 0.18 + 0.64 * rand01(seed, k * 3 + 2)) / nz as f32;
                sites.push(Vec3::new(mn.x + ext.x * jx, mn.y + ext.y * jy, mn.z + ext.z * jz));
                k += 1;
            }
        }
    }

    let mut shards: Vec<(Mesh, [f32; 3])> = Vec::with_capacity(sites.len());
    for i in 0..sites.len() {
        let mut shard = mesh.clone();
        let si = sites[i];
        let mut alive = true;
        for (j, &sj) in sites.iter().enumerate() {
            if i == j {
                continue;
            }
            let diff = sj - si;
            let len = diff.len();
            if len < 1e-5 {
                continue;
            }
            let n = diff * (1.0 / len);
            let plane_p = (si + sj) * 0.5 - n * (gap * 0.5);

            // Fast AABB slab culling
            let (smn, smx) = shard.bounds();
            let p_max = Vec3::new(
                if n.x >= 0.0 { smx.x } else { smn.x },
                if n.y >= 0.0 { smx.y } else { smn.y },
                if n.z >= 0.0 { smx.z } else { smn.z },
            );
            if (p_max - plane_p).dot(n) <= 1e-5 {
                continue; // Entire shard already inside cell
            }
            let p_min = Vec3::new(
                if n.x >= 0.0 { smn.x } else { smx.x },
                if n.y >= 0.0 { smn.y } else { smx.y },
                if n.z >= 0.0 { smn.z } else { smx.z },
            );
            if (p_min - plane_p).dot(n) >= -1e-5 {
                alive = false;
                break; // Entire shard outside cell
            }

            shard = clip_mesh_by_plane(&shard, plane_p, n);
            if shard.indices.len() < 3 {
                alive = false;
                break;
            }
        }
        if alive && shard.indices.len() >= 3 {
            let (smn, smx) = shard.bounds();
            let c = (smn + smx) * 0.5;
            for p in &mut shard.positions {
                p[0] -= c.x;
                p[1] -= c.y;
                p[2] -= c.z;
            }
            shards.push((shard, c.to_arr()));
        }
    }
    shards
}

/// Taubin volume-preserving crease-aware Laplacian smooth for SDF/CSG joint relaxation.
pub fn quad_smooth_mesh(mesh: &mut Mesh, iters: usize, crease_deg: f32) {
    if mesh.positions.len() < 4 || mesh.indices.len() < 3 {
        return;
    }
    let iters = iters.clamp(1, 24);
    let cos_thresh = crease_deg.clamp(5.0, 175.0).to_radians().cos();

    // Weld spatially coincident vertices into topological IDs so hard-edge duplicates move together
    let mut pos_map: HashMap<(i32, i32, i32), usize> = HashMap::new();
    let mut v_to_weld: Vec<usize> = Vec::with_capacity(mesh.positions.len());
    let mut weld_pos: Vec<Vec3> = Vec::new();
    for p in &mesh.positions {
        let key = (
            (p[0] * 10000.0).round() as i32,
            (p[1] * 10000.0).round() as i32,
            (p[2] * 10000.0).round() as i32,
        );
        let wid = *pos_map.entry(key).or_insert_with(|| {
            let id = weld_pos.len();
            weld_pos.push(Vec3::from_arr(*p));
            id
        });
        v_to_weld.push(wid);
    }

    let nw = weld_pos.len();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); nw];
    let mut edge_normals: HashMap<(usize, usize), Vec<Vec3>> = HashMap::new();
    for tri in mesh.indices.chunks_exact(3) {
        let w = [
            v_to_weld[tri[0] as usize],
            v_to_weld[tri[1] as usize],
            v_to_weld[tri[2] as usize],
        ];
        if w[0] == w[1] || w[1] == w[2] || w[2] == w[0] {
            continue;
        }
        let fnrm = (weld_pos[w[1]] - weld_pos[w[0]])
            .cross(weld_pos[w[2]] - weld_pos[w[0]])
            .norm();
        for e in 0..3 {
            let a = w[e];
            let b = w[(e + 1) % 3];
            if !adj[a].contains(&b) {
                adj[a].push(b);
            }
            if !adj[b].contains(&a) {
                adj[b].push(a);
            }
            let ek = if a < b { (a, b) } else { (b, a) };
            edge_normals.entry(ek).or_default().push(fnrm);
        }
    }

    // Mark crease / boundary vertices (pinned with gentle weight so sharp silhouette edges don't melt)
    let mut crease_mask = vec![false; nw];
    for (&(a, b), ns) in &edge_normals {
        let is_crease = if ns.len() < 2 {
            true
        } else {
            let mut sharp = false;
            for i in 0..ns.len() {
                for j in (i + 1)..ns.len() {
                    if ns[i].dot(ns[j]) < cos_thresh {
                        sharp = true;
                        break;
                    }
                }
                if sharp {
                    break;
                }
            }
            sharp
        };
        if is_crease {
            crease_mask[a] = true;
            crease_mask[b] = true;
        }
    }

    let step = |pts: &mut Vec<Vec3>, factor: f32| {
        let prev = pts.clone();
        for i in 0..nw {
            if adj[i].is_empty() {
                continue;
            }
            let mut avg = Vec3::ZERO;
            for &nb in &adj[i] {
                avg = avg + prev[nb];
            }
            avg = avg * (1.0 / adj[i].len() as f32);
            let k = if crease_mask[i] { factor * 0.15 } else { factor };
            pts[i] = prev[i] + (avg - prev[i]) * k;
        }
    };

    for _ in 0..iters {
        step(&mut weld_pos, 0.45);
        step(&mut weld_pos, -0.47);
    }

    for (vi, p) in mesh.positions.iter_mut().enumerate() {
        *p = weld_pos[v_to_weld[vi]].to_arr();
    }
    mesh.compute_autosmooth_normals(crease_deg);
}
