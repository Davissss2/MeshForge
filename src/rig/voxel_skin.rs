// Voxel Geodesic Heat Diffusion Skinning (Clean-Room MIT)
// Rasterizes mesh into a solid voxel volume (surface shell + interior flood-fill),
// seeds bones strictly inside the volume, runs geodesic BFS + SOR Laplace heat diffusion
// per bone in parallel via `crate::pool`, and extracts top-4 normalized bone weights.
// Eliminates arm-to-torso and leg-to-leg weight bleed permanently.

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::math::{Mat4, Vec3};
use crate::mesh::Mesh;
use super::{compute_auto_skin_weights_for, RigDef, SkinWeights};

#[inline]
fn dist_point_to_segment_sq(p: Vec3, a: Vec3, ab: Vec3, inv_len2: f32) -> f32 {
    if inv_len2 == 0.0 {
        return (p - a).len_sq();
    }
    let t = ((p - a).dot(ab) * inv_len2).clamp(0.0, 1.0);
    (p - (a + ab * t)).len_sq()
}

/// Exact squared distance from point `p` to triangle `(a, b, c)` (Ericson Voronoi regions).
#[inline]
fn dist_point_to_tri_sq(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> f32 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return ap.len_sq();
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return bp.len_sq();
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3).max(1e-12);
        return (p - (a + ab * v)).len_sq();
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return cp.len_sq();
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6).max(1e-12);
        return (p - (a + ac * w)).len_sq();
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6)).max(1e-12);
        return (p - (b + (c - b) * w)).len_sq();
    }
    let denom = 1.0 / (va + vb + vc).max(1e-12);
    let v = vb * denom;
    let w = vc * denom;
    (p - (a + ab * v + ac * w)).len_sq()
}

/// Compute volume-aware voxel geodesic heat-diffusion skin weights (`grid_res`: 32..64, 0 -> 48).
pub fn compute_voxel_heat_skin_weights(mesh: &Mesh, rig: &RigDef, grid_res: usize) -> SkinWeights {
    compute_voxel_heat_skin_weights_world(mesh, Mat4::identity(), rig, grid_res)
}

/// World-transformed variant of voxel heat skinning (useful when mesh is not yet in rig world space).
pub fn compute_voxel_heat_skin_weights_world(
    mesh: &Mesh,
    obj_world: Mat4,
    rig: &RigDef,
    grid_res: usize,
) -> SkinWeights {
    let vcount = mesh.positions.len();
    let nbones = rig.bones.len();
    let bone_heads: Vec<[f32; 3]> = rig.bones.iter().map(|b| b.head).collect();
    if nbones == 0 || vcount == 0 {
        return SkinWeights {
            joints: vec![[0u16; 4]; vcount],
            weights: vec![[1.0, 0.0, 0.0, 0.0]; vcount],
            bone_heads,
        };
    }

    let res = if grid_res == 0 { 48 } else { grid_res.clamp(32, 64) };

    // Transform vertices once to world space and compute combined mesh + rig AABB
    let mut wpos: Vec<Vec3> = Vec::with_capacity(vcount);
    let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    for &lp in &mesh.positions {
        let wp = obj_world.transform_point(Vec3::from_arr(lp));
        bmin = bmin.min(wp);
        bmax = bmax.max(wp);
        wpos.push(wp);
    }
    for b in &rig.bones {
        let h = Vec3::from_arr(b.head);
        let tl = Vec3::from_arr(b.tail);
        bmin = bmin.min(h).min(tl);
        bmax = bmax.max(h).max(tl);
    }

    let ext = (bmax - bmin).max(Vec3::new(0.05, 0.05, 0.05));
    let max_ext = ext.x.max(ext.y).max(ext.z);
    let cell = max_ext / (res - 4).max(8) as f32;
    let inv_cell = 1.0 / cell;
    // Pad by 2 empty air cells on all 6 sides so exterior flood-fill wraps completely around the mesh
    let origin = bmin - Vec3::new(cell * 2.0, cell * 2.0, cell * 2.0);
    let nx = ((ext.x * inv_cell).ceil() as usize + 5).clamp(6, res + 2);
    let ny = ((ext.y * inv_cell).ceil() as usize + 5).clamp(6, res + 2);
    let nz = ((ext.z * inv_cell).ceil() as usize + 5).clamp(6, res + 2);
    let total_voxels = nx * ny * nz;
    let idx_of = |x: usize, y: usize, z: usize| -> usize { (z * ny + y) * nx + x };

    // 1. Conservative surface shell voxelization: 0=empty, 1=surface, 2=exterior air, 3=interior solid
    let mut occ = vec![0u8; total_voxels];
    let surf_r2 = (cell * 0.72) * (cell * 0.72);
    for tri in mesh.indices.chunks_exact(3) {
        let a = wpos[tri[0] as usize];
        let b = wpos[tri[1] as usize];
        let c = wpos[tri[2] as usize];
        let tmin = a.min(b).min(c) - Vec3::new(cell * 0.75, cell * 0.75, cell * 0.75);
        let tmax = a.max(b).max(c) + Vec3::new(cell * 0.75, cell * 0.75, cell * 0.75);
        let x0 = (((tmin.x - origin.x) * inv_cell).floor() as isize).clamp(1, nx as isize - 2) as usize;
        let y0 = (((tmin.y - origin.y) * inv_cell).floor() as isize).clamp(1, ny as isize - 2) as usize;
        let z0 = (((tmin.z - origin.z) * inv_cell).floor() as isize).clamp(1, nz as isize - 2) as usize;
        let x1 = (((tmax.x - origin.x) * inv_cell).ceil() as isize).clamp(1, nx as isize - 2) as usize;
        let y1 = (((tmax.y - origin.y) * inv_cell).ceil() as isize).clamp(1, ny as isize - 2) as usize;
        let z1 = (((tmax.z - origin.z) * inv_cell).ceil() as isize).clamp(1, nz as isize - 2) as usize;
        for iz in z0..=z1 {
            let cz = origin.z + (iz as f32 + 0.5) * cell;
            for iy in y0..=y1 {
                let cy = origin.y + (iy as f32 + 0.5) * cell;
                for ix in x0..=x1 {
                    let gi = idx_of(ix, iy, iz);
                    if occ[gi] != 0 {
                        continue;
                    }
                    let cx = origin.x + (ix as f32 + 0.5) * cell;
                    if dist_point_to_tri_sq(Vec3::new(cx, cy, cz), a, b, c) <= surf_r2 {
                        occ[gi] = 1;
                    }
                }
            }
        }
    }
    // Guarantee every vertex cell is marked surface so no vertex is missed on degenerate faces
    for &wp in &wpos {
        let ix = (((wp.x - origin.x) * inv_cell).floor() as isize).clamp(1, nx as isize - 2) as usize;
        let iy = (((wp.y - origin.y) * inv_cell).floor() as isize).clamp(1, ny as isize - 2) as usize;
        let iz = (((wp.z - origin.z) * inv_cell).floor() as isize).clamp(1, nz as isize - 2) as usize;
        occ[idx_of(ix, iy, iz)] = 1;
    }

    // 2. Exterior 6-neighbor BFS flood-fill from boundary cell (0, 0, 0)
    let mut queue: VecDeque<usize> = VecDeque::with_capacity(total_voxels / 4);
    occ[0] = 2;
    queue.push_back(0);
    while let Some(cur) = queue.pop_front() {
        let x = cur % nx;
        let rem = cur / nx;
        let y = rem % ny;
        let z = rem / ny;
        if x > 0 {
            let n = cur - 1;
            if occ[n] == 0 { occ[n] = 2; queue.push_back(n); }
        }
        if x + 1 < nx {
            let n = cur + 1;
            if occ[n] == 0 { occ[n] = 2; queue.push_back(n); }
        }
        if y > 0 {
            let n = cur - nx;
            if occ[n] == 0 { occ[n] = 2; queue.push_back(n); }
        }
        if y + 1 < ny {
            let n = cur + nx;
            if occ[n] == 0 { occ[n] = 2; queue.push_back(n); }
        }
        if z > 0 {
            let n = cur - nx * ny;
            if occ[n] == 0 { occ[n] = 2; queue.push_back(n); }
        }
        if z + 1 < nz {
            let n = cur + nx * ny;
            if occ[n] == 0 { occ[n] = 2; queue.push_back(n); }
        }
    }
    for v in &mut occ {
        if *v == 0 {
            *v = 3; // interior solid
        }
    }

    // 3. Compact solid voxel graph (surface + interior) for cache-friendly BFS & SOR heat diffusion
    let mut grid_to_solid = vec![u32::MAX; total_voxels];
    let mut solid_coords: Vec<(u16, u16, u16)> = Vec::new();
    for iz in 0..nz {
        for iy in 0..ny {
            for ix in 0..nx {
                let gi = idx_of(ix, iy, iz);
                if occ[gi] == 1 || occ[gi] == 3 {
                    grid_to_solid[gi] = solid_coords.len() as u32;
                    solid_coords.push((ix as u16, iy as u16, iz as u16));
                }
            }
        }
    }
    let solid_count = solid_coords.len();
    if solid_count == 0 {
        return compute_auto_skin_weights_for(None, mesh, obj_world, rig);
    }

    let mut neighbors: Vec<[u32; 6]> = vec![[u32::MAX; 6]; solid_count];
    for (si, &(sx, sy, sz)) in solid_coords.iter().enumerate() {
        let (x, y, z) = (sx as usize, sy as usize, sz as usize);
        let gi = idx_of(x, y, z);
        if x > 0 { neighbors[si][0] = grid_to_solid[gi - 1]; }
        if x + 1 < nx { neighbors[si][1] = grid_to_solid[gi + 1]; }
        if y > 0 { neighbors[si][2] = grid_to_solid[gi - nx]; }
        if y + 1 < ny { neighbors[si][3] = grid_to_solid[gi + nx]; }
        if z > 0 { neighbors[si][4] = grid_to_solid[gi - nx * ny]; }
        if z + 1 < nz { neighbors[si][5] = grid_to_solid[gi + nx * ny]; }
    }

    // 4. Seed bone segments inside the solid volume (nearest-bone ownership resolves overlapping joints cleanly)
    let bone_segs: Vec<(Vec3, Vec3, f32)> = rig
        .bones
        .iter()
        .map(|b| {
            let a = Vec3::from_arr(b.head);
            let ab = Vec3::from_arr(b.tail) - a;
            let l2 = ab.len_sq();
            (a, ab, if l2 < 1e-8 { 0.0 } else { 1.0 / l2 })
        })
        .collect();

    let mut bone_owner = vec![u16::MAX; solid_count];
    let mut bone_owner_d2 = vec![f32::MAX; solid_count];
    let mut bone_has_seed = vec![false; nbones];
    let seed_r2 = (cell * 0.95) * (cell * 0.95);

    for (bi, &(a, ab, inv_l2)) in bone_segs.iter().enumerate() {
        let len = ab.len();
        let steps = ((len * inv_cell * 2.5).ceil() as usize).max(2);
        for s in 0..=steps {
            let frac = s as f32 / steps as f32;
            let p = a + ab * frac;
            let ix = (((p.x - origin.x) * inv_cell).floor() as isize).clamp(0, nx as isize - 1) as usize;
            let iy = (((p.y - origin.y) * inv_cell).floor() as isize).clamp(0, ny as isize - 1) as usize;
            let iz = (((p.z - origin.z) * inv_cell).floor() as isize).clamp(0, nz as isize - 1) as usize;
            for dz in -1isize..=1 {
                let nz_i = iz as isize + dz;
                if nz_i < 0 || nz_i >= nz as isize { continue; }
                for dy in -1isize..=1 {
                    let ny_i = iy as isize + dy;
                    if ny_i < 0 || ny_i >= ny as isize { continue; }
                    for dx in -1isize..=1 {
                        let nx_i = ix as isize + dx;
                        if nx_i < 0 || nx_i >= nx as isize { continue; }
                        let si = grid_to_solid[idx_of(nx_i as usize, ny_i as usize, nz_i as usize)];
                        if si == u32::MAX { continue; }
                        let vc = Vec3::new(
                            origin.x + (nx_i as f32 + 0.5) * cell,
                            origin.y + (ny_i as f32 + 0.5) * cell,
                            origin.z + (nz_i as f32 + 0.5) * cell,
                        );
                        let d2 = dist_point_to_segment_sq(vc, a, ab, inv_l2);
                        let siu = si as usize;
                        if d2 <= seed_r2 && d2 < bone_owner_d2[siu] {
                            bone_owner_d2[siu] = d2;
                            bone_owner[siu] = bi as u16;
                            bone_has_seed[bi] = true;
                        }
                    }
                }
            }
        }
    }

    // Fallback seed for bones lying slightly outside thin meshes: pick nearest solid voxel within 5 cells
    for bi in 0..nbones {
        if bone_has_seed[bi] { continue; }
        let (a, ab, inv_l2) = bone_segs[bi];
        let mid = a + ab * 0.5;
        let ix = (((mid.x - origin.x) * inv_cell).floor() as isize).clamp(0, nx as isize - 1) as usize;
        let iy = (((mid.y - origin.y) * inv_cell).floor() as isize).clamp(0, ny as isize - 1) as usize;
        let iz = (((mid.z - origin.z) * inv_cell).floor() as isize).clamp(0, nz as isize - 1) as usize;
        let mut best_si = u32::MAX;
        let mut best_d2 = f32::MAX;
        for dz in -5isize..=5 {
            let nz_i = iz as isize + dz;
            if nz_i < 0 || nz_i >= nz as isize { continue; }
            for dy in -5isize..=5 {
                let ny_i = iy as isize + dy;
                if ny_i < 0 || ny_i >= ny as isize { continue; }
                for dx in -5isize..=5 {
                    let nx_i = ix as isize + dx;
                    if nx_i < 0 || nx_i >= nx as isize { continue; }
                    let si = grid_to_solid[idx_of(nx_i as usize, ny_i as usize, nz_i as usize)];
                    if si == u32::MAX { continue; }
                    let vc = Vec3::new(
                        origin.x + (nx_i as f32 + 0.5) * cell,
                        origin.y + (ny_i as f32 + 0.5) * cell,
                        origin.z + (nz_i as f32 + 0.5) * cell,
                    );
                    let d2 = dist_point_to_segment_sq(vc, a, ab, inv_l2);
                    if d2 < best_d2 {
                        best_d2 = d2;
                        best_si = si;
                    }
                }
            }
        }
        if best_si != u32::MAX && bone_owner[best_si as usize] == u16::MAX {
            bone_owner[best_si as usize] = bi as u16;
        }
    }

    // Collect seed lists per bone
    let mut bone_seeds: Vec<Vec<usize>> = vec![Vec::new(); nbones];
    for (si, &own) in bone_owner.iter().enumerate() {
        if own != u16::MAX {
            bone_seeds[own as usize].push(si);
        }
    }

    // 5. Parallel per-bone geodesic BFS + SOR Laplace heat diffusion strictly inside solid volume
    let heat_slots: Vec<Mutex<Option<Vec<f32>>>> = (0..nbones).map(|_| Mutex::new(None)).collect();
    let power = rig.smooth_power.clamp(1.4, 6.0);
    crate::pool::parallel_for(nbones, |bi| {
        let seeds = &bone_seeds[bi];
        if seeds.is_empty() {
            *heat_slots[bi].lock().unwrap() = Some(Vec::new());
            return;
        }
        // Geodesic BFS inside solid volume (blocked by exterior air -> zero limb bleed!)
        let mut gdist = vec![u16::MAX; solid_count];
        let mut q: VecDeque<usize> = VecDeque::with_capacity(seeds.len() * 4);
        for &si in seeds {
            gdist[si] = 0;
            q.push_back(si);
        }
        while let Some(u) = q.pop_front() {
            let nd = gdist[u].saturating_add(1);
            for &nb in &neighbors[u] {
                if nb == u32::MAX { continue; }
                let nbu = nb as usize;
                if gdist[nbu] == u16::MAX {
                    gdist[nbu] = nd;
                    q.push_back(nbu);
                }
            }
        }

        // Initialize heat field from smooth geodesic falloff + bone Dirichlet boundary conditions
        let mut h = vec![0.0f32; solid_count];
        for si in 0..solid_count {
            let own = bone_owner[si];
            if own as usize == bi {
                h[si] = 1.0;
            } else if own != u16::MAX {
                h[si] = 0.0;
            } else if gdist[si] != u16::MAX {
                let d = gdist[si] as f32;
                h[si] = 1.0 / (1.0 + (d * 0.35).powf(power * 0.75));
            }
        }

        // 28 iterations of SOR Laplace heat equilibrium (omega = 1.5) strictly on free solid voxels
        const OMEGA: f32 = 1.5;
        for _iter in 0..28 {
            for si in 0..solid_count {
                if bone_owner[si] != u16::MAX || gdist[si] == u16::MAX {
                    continue;
                }
                let mut sum = 0.0f32;
                let mut cnt = 0.0f32;
                for &nb in &neighbors[si] {
                    if nb != u32::MAX {
                        sum += h[nb as usize];
                        cnt += 1.0;
                    }
                }
                if cnt > 0.0 {
                    let avg = sum / cnt;
                    h[si] = (h[si] + OMEGA * (avg - h[si])).clamp(0.0, 1.0);
                }
            }
        }
        *heat_slots[bi].lock().unwrap() = Some(h);
    });

    let bone_heats: Vec<Vec<f32>> = heat_slots
        .into_iter()
        .map(|m| m.into_inner().unwrap().unwrap())
        .collect();

    // 6. Sample top-4 normalized bone weights per vertex (fallback to Euclidean only for isolated vertices)
    let mut joints = vec![[0u16; 4]; vcount];
    let mut weights = vec![[1.0f32, 0.0, 0.0, 0.0]; vcount];
    let mut needs_fallback = false;
    let mut fallback_mask = vec![false; vcount];

    for (vi, &wp) in wpos.iter().enumerate() {
        let fx = (wp.x - origin.x) * inv_cell - 0.5;
        let fy = (wp.y - origin.y) * inv_cell - 0.5;
        let fz = (wp.z - origin.z) * inv_cell - 0.5;
        let ix0 = (fx.floor() as isize).clamp(0, nx as isize - 2) as usize;
        let iy0 = (fy.floor() as isize).clamp(0, ny as isize - 2) as usize;
        let iz0 = (fz.floor() as isize).clamp(0, nz as isize - 2) as usize;
        let tx = (fx - ix0 as f32).clamp(0.0, 1.0);
        let ty = (fy - iy0 as f32).clamp(0.0, 1.0);
        let tz = (fz - iz0 as f32).clamp(0.0, 1.0);

        // Collect trilinear solid-voxel samples in the 2x2x2 cell around `wp`
        let mut taps: [(usize, f32); 8] = [(0, 0.0); 8];
        let mut tap_cnt = 0usize;
        let mut w_sum = 0.0f32;
        for dz in 0..=1usize {
            let wz = if dz == 0 { 1.0 - tz } else { tz };
            for dy in 0..=1usize {
                let wy = if dy == 0 { 1.0 - ty } else { ty };
                for dx in 0..=1usize {
                    let wx = if dx == 0 { 1.0 - tx } else { tx };
                    let si = grid_to_solid[idx_of(ix0 + dx, iy0 + dy, iz0 + dz)];
                    if si != u32::MAX {
                        let tw = wx * wy * wz;
                        taps[tap_cnt] = (si as usize, tw);
                        tap_cnt += 1;
                        w_sum += tw;
                    }
                }
            }
        }
        // If trilinear weights summed to ~0 on a corner, grab the nearest cell center directly
        if w_sum <= 1e-6 {
            let ix = (((wp.x - origin.x) * inv_cell).floor() as isize).clamp(0, nx as isize - 1) as usize;
            let iy = (((wp.y - origin.y) * inv_cell).floor() as isize).clamp(0, ny as isize - 1) as usize;
            let iz = (((wp.z - origin.z) * inv_cell).floor() as isize).clamp(0, nz as isize - 1) as usize;
            let si = grid_to_solid[idx_of(ix, iy, iz)];
            if si != u32::MAX {
                taps[0] = (si as usize, 1.0);
                tap_cnt = 1;
                w_sum = 1.0;
            }
        }

        if tap_cnt == 0 || w_sum <= 1e-6 {
            needs_fallback = true;
            fallback_mask[vi] = true;
            continue;
        }
        let inv_w = 1.0 / w_sum;
        let mut best = [(0u16, 0.0f32); 4];
        for bi in 0..nbones {
            let bh = &bone_heats[bi];
            if bh.is_empty() { continue; }
            let mut val = 0.0f32;
            for t_idx in 0..tap_cnt {
                let (si, tw) = taps[t_idx];
                val += bh[si] * tw;
            }
            val *= inv_w;
            if val > best[3].1 {
                best[3] = (bi as u16, val);
                let mut k = 3;
                while k > 0 && best[k].1 > best[k - 1].1 {
                    best.swap(k, k - 1);
                    k -= 1;
                }
            }
        }
        let sum = best[0].1 + best[1].1 + best[2].1 + best[3].1;
        if sum > 1e-5 {
            let inv_s = 1.0 / sum;
            for k in 0..4 {
                joints[vi][k] = best[k].0;
                weights[vi][k] = best[k].1 * inv_s;
            }
        } else {
            needs_fallback = true;
            fallback_mask[vi] = true;
        }
    }

    if needs_fallback {
        let euc = compute_auto_skin_weights_for(None, mesh, obj_world, rig);
        for vi in 0..vcount {
            if fallback_mask[vi] {
                joints[vi] = euc.joints[vi];
                weights[vi] = euc.weights[vi];
            }
        }
    }

    SkinWeights { joints, weights, bone_heads }
}
