// Zero-Dep SAH BVH Baker: True Raytraced Hemisphere AO, Signed Curvature Map,
// High-to-Low Tangent-Space Normal Map Baker, and Fast +X Parity Ray Intersector.

use std::collections::HashMap;

use crate::math::{Mat4, Vec3};
use super::Mesh;

#[derive(Clone, Copy)]
struct SyncMutPtr<T>(*mut T);
unsafe impl<T: Send> Send for SyncMutPtr<T> {}
unsafe impl<T: Send> Sync for SyncMutPtr<T> {}
impl<T> SyncMutPtr<T> {
    #[inline]
    fn ptr(self) -> *mut T { self.0 }
}

#[inline]
fn qpos_bake(p: [f32; 3]) -> (i32, i32, i32) {
    (
        (p[0] * 2000.0).round() as i32,
        (p[1] * 2000.0).round() as i32,
        (p[2] * 2000.0).round() as i32,
    )
}

#[inline]
fn closest_point_on_tri(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 { return a; }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 { return b; }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3).max(1e-8);
        return a + ab * v;
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 { return c; }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6).max(1e-8);
        return a + ac * w;
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6)).max(1e-8);
        return b + (c - b) * w;
    }
    let denom = 1.0 / (va + vb + vc).max(1e-8);
    let v = vb * denom;
    let w = vc * denom;
    a + ab * v + ac * w
}

#[derive(Clone, Copy)]
struct BvhAabb {
    mn: Vec3,
    mx: Vec3,
}

impl BvhAabb {
    fn empty() -> Self {
        Self { mn: Vec3::new(f32::MAX, f32::MAX, f32::MAX), mx: Vec3::new(f32::MIN, f32::MIN, f32::MIN) }
    }
    fn grow(&mut self, p: Vec3) {
        self.mn = self.mn.min(p);
        self.mx = self.mx.max(p);
    }
    #[inline]
    fn dist_sq(&self, p: Vec3) -> f32 {
        let dx = (self.mn.x - p.x).max(0.0).max(p.x - self.mx.x);
        let dy = (self.mn.y - p.y).max(0.0).max(p.y - self.mx.y);
        let dz = (self.mn.z - p.z).max(0.0).max(p.z - self.mx.z);
        dx * dx + dy * dy + dz * dz
    }
    #[inline]
    fn hit_t(&self, orig: Vec3, inv_dir: Vec3, t_max: f32) -> f32 {
        let tx1 = (self.mn.x - orig.x) * inv_dir.x;
        let tx2 = (self.mx.x - orig.x) * inv_dir.x;
        let mut tmin = tx1.min(tx2);
        let mut tmax = tx1.max(tx2);
        let ty1 = (self.mn.y - orig.y) * inv_dir.y;
        let ty2 = (self.mx.y - orig.y) * inv_dir.y;
        tmin = tmin.max(ty1.min(ty2));
        tmax = tmax.min(ty1.max(ty2));
        let tz1 = (self.mn.z - orig.z) * inv_dir.z;
        let tz2 = (self.mx.z - orig.z) * inv_dir.z;
        tmin = tmin.max(tz1.min(tz2));
        tmax = tmax.min(tz1.max(tz2));
        if tmax >= tmin.max(1e-5) && tmin < t_max { tmin.max(0.0) } else { f32::INFINITY }
    }
}

#[derive(Clone, Copy)]
struct BvhTri {
    p0: Vec3,
    e1: Vec3,
    e2: Vec3,
    n0: Vec3,
    n1: Vec3,
    n2: Vec3,
    centroid: Vec3,
}

#[derive(Clone, Copy)]
struct Node {
    bb: BvhAabb,
    first: u32,
    count: u32,
}

pub struct SimpleBvh {
    nodes: Vec<Node>,
    tris: Vec<BvhTri>,
}

impl SimpleBvh {
    pub fn from_mesh(mesh: &Mesh) -> Self {
        let n_tris = mesh.indices.len() / 3;
        let mut tris = Vec::with_capacity(n_tris);
        for t in mesh.indices.chunks_exact(3) {
            let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
            if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() { continue; }
            let p0 = Vec3::from_arr(mesh.positions[i0]);
            let p1 = Vec3::from_arr(mesh.positions[i1]);
            let p2 = Vec3::from_arr(mesh.positions[i2]);
            let fnrm = (p1 - p0).cross(p2 - p0).norm();
            let n0 = mesh.normals.get(i0).map(|&v| Vec3::from_arr(v)).unwrap_or(fnrm);
            let n1 = mesh.normals.get(i1).map(|&v| Vec3::from_arr(v)).unwrap_or(fnrm);
            let n2 = mesh.normals.get(i2).map(|&v| Vec3::from_arr(v)).unwrap_or(fnrm);
            tris.push(BvhTri {
                p0, e1: p1 - p0, e2: p2 - p0, n0, n1, n2,
                centroid: (p0 + p1 + p2) * (1.0 / 3.0),
            });
        }
        let n = tris.len();
        let mut nodes = Vec::with_capacity(n.max(1));
        if n > 0 {
            nodes.push(Node { bb: BvhAabb::empty(), first: 0, count: n as u32 });
            Self::subdivide(0, &mut nodes, &mut tris);
        }
        Self { nodes, tris }
    }

    pub fn from_mesh_transformed(mesh: &Mesh, wm: Mat4) -> Self {
        let n_tris = mesh.indices.len() / 3;
        let nm = wm.normal_matrix();
        let mut tris = Vec::with_capacity(n_tris);
        for t in mesh.indices.chunks_exact(3) {
            let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
            if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() { continue; }
            let p0 = wm.transform_point(Vec3::from_arr(mesh.positions[i0]));
            let p1 = wm.transform_point(Vec3::from_arr(mesh.positions[i1]));
            let p2 = wm.transform_point(Vec3::from_arr(mesh.positions[i2]));
            let fnrm = (p1 - p0).cross(p2 - p0).norm();
            let n0 = mesh.normals.get(i0).map(|&v| Mat4::transform_normal_with(&nm, Vec3::from_arr(v))).unwrap_or(fnrm);
            let n1 = mesh.normals.get(i1).map(|&v| Mat4::transform_normal_with(&nm, Vec3::from_arr(v))).unwrap_or(fnrm);
            let n2 = mesh.normals.get(i2).map(|&v| Mat4::transform_normal_with(&nm, Vec3::from_arr(v))).unwrap_or(fnrm);
            tris.push(BvhTri {
                p0, e1: p1 - p0, e2: p2 - p0, n0, n1, n2,
                centroid: (p0 + p1 + p2) * (1.0 / 3.0),
            });
        }
        let n = tris.len();
        let mut nodes = Vec::with_capacity(n.max(1));
        if n > 0 {
            nodes.push(Node { bb: BvhAabb::empty(), first: 0, count: n as u32 });
            Self::subdivide(0, &mut nodes, &mut tris);
        }
        Self { nodes, tris }
    }

    /// Nearest surface point query on BVH: returns `(closest_point, face_normal, dist_sq)`.
    #[inline]
    pub fn nearest_point(&self, p: Vec3) -> Option<(Vec3, Vec3, f32)> {
        if self.nodes.is_empty() { return None; }
        let mut best_d2 = f32::MAX;
        let mut best_pt = p;
        let mut best_n = Vec3::new(0.0, 1.0, 0.0);
        let mut stack = [(0usize, 0.0f32); 96];
        let mut sp = 1usize;
        stack[0] = (0, self.nodes[0].bb.dist_sq(p));
        while sp > 0 {
            sp -= 1;
            let (ni, nd_d2) = stack[sp];
            if nd_d2 >= best_d2 { continue; }
            let nd = &self.nodes[ni];
            if nd.count > 0 {
                let s = nd.first as usize;
                let e = s + nd.count as usize;
                for ti in s..e {
                    let tr = &self.tris[ti];
                    let q = closest_point_on_tri(p, tr.p0, tr.p0 + tr.e1, tr.p0 + tr.e2);
                    let d2 = (p - q).len_sq();
                    if d2 < best_d2 {
                        best_d2 = d2;
                        best_pt = q;
                        best_n = tr.e1.cross(tr.e2).norm();
                    }
                }
            } else {
                let l = nd.first as usize;
                let r = l + 1;
                let dl = self.nodes[l].bb.dist_sq(p);
                let dr = self.nodes[r].bb.dist_sq(p);
                if dl < best_d2 && dr < best_d2 {
                    if dl < dr {
                        if sp < 94 { stack[sp] = (r, dr); stack[sp + 1] = (l, dl); sp += 2; }
                    } else if sp < 94 {
                        stack[sp] = (l, dl); stack[sp + 1] = (r, dr); sp += 2;
                    }
                } else if dl < best_d2 && sp < 95 {
                    stack[sp] = (l, dl); sp += 1;
                } else if dr < best_d2 && sp < 95 {
                    stack[sp] = (r, dr); sp += 1;
                }
            }
        }
        if best_d2 < f32::MAX { Some((best_pt, best_n, best_d2)) } else { None }
    }

    fn subdivide(idx: usize, nodes: &mut Vec<Node>, tris: &mut [BvhTri]) {
        let start = nodes[idx].first as usize;
        let count = nodes[idx].count as usize;
        let mut bb = BvhAabb::empty();
        for tr in &tris[start..start + count] {
            bb.grow(tr.p0);
            bb.grow(tr.p0 + tr.e1);
            bb.grow(tr.p0 + tr.e2);
        }
        nodes[idx].bb = bb;
        if count <= 4 { return; }
        let ext = bb.mx - bb.mn;
        let axis = if ext.x >= ext.y && ext.x >= ext.z { 0 } else if ext.y >= ext.z { 1 } else { 2 };
        let mid = count / 2;
        tris[start..start + count].select_nth_unstable_by(mid, |a, b| {
            let ca = match axis { 0 => a.centroid.x, 1 => a.centroid.y, _ => a.centroid.z };
            let cb = match axis { 0 => b.centroid.x, 1 => b.centroid.y, _ => b.centroid.z };
            ca.total_cmp(&cb)
        });
        let li = nodes.len() as u32;
        nodes.push(Node { bb: BvhAabb::empty(), first: start as u32, count: mid as u32 });
        nodes.push(Node { bb: BvhAabb::empty(), first: (start + mid) as u32, count: (count - mid) as u32 });
        nodes[idx].first = li;
        nodes[idx].count = 0;
        Self::subdivide(li as usize, nodes, tris);
        Self::subdivide(li as usize + 1, nodes, tris);
    }

    #[inline]
    pub fn occluded(&self, orig: Vec3, dir: Vec3, t_max: f32) -> bool {
        if self.nodes.is_empty() { return false; }
        let inv = Vec3::new(
            if dir.x.abs() > 1e-8 { 1.0 / dir.x } else { 1e8 },
            if dir.y.abs() > 1e-8 { 1.0 / dir.y } else { 1e8 },
            if dir.z.abs() > 1e-8 { 1.0 / dir.z } else { 1e8 },
        );
        if self.nodes[0].bb.hit_t(orig, inv, t_max) >= t_max { return false; }
        let mut stack = [0usize; 96];
        let mut sp = 1usize;
        stack[0] = 0;
        while sp > 0 {
            sp -= 1;
            let nd = &self.nodes[stack[sp]];
            if nd.count > 0 {
                let s = nd.first as usize;
                let e = s + nd.count as usize;
                for ti in s..e {
                    let tr = &self.tris[ti];
                    let pvec = dir.cross(tr.e2);
                    let det = tr.e1.dot(pvec);
                    if det.abs() < 1e-7 { continue; }
                    let inv_d = 1.0 / det;
                    let tvec = orig - tr.p0;
                    let u = tvec.dot(pvec) * inv_d;
                    if u < 0.0 || u > 1.0 { continue; }
                    let qvec = tvec.cross(tr.e1);
                    let v = dir.dot(qvec) * inv_d;
                    if v < 0.0 || u + v > 1.0 { continue; }
                    let t = tr.e2.dot(qvec) * inv_d;
                    if t > 1e-4 && t < t_max { return true; }
                }
            } else {
                let l = nd.first as usize;
                let r = l + 1;
                if self.nodes[l].bb.hit_t(orig, inv, t_max) < t_max && sp < 95 { stack[sp] = l; sp += 1; }
                if self.nodes[r].bb.hit_t(orig, inv, t_max) < t_max && sp < 95 { stack[sp] = r; sp += 1; }
            }
        }
        false
    }

    #[inline]
    pub fn intersect_normal(&self, orig: Vec3, dir: Vec3, mut t_max: f32) -> Option<(f32, Vec3)> {
        if self.nodes.is_empty() { return None; }
        let inv = Vec3::new(
            if dir.x.abs() > 1e-8 { 1.0 / dir.x } else { 1e8 },
            if dir.y.abs() > 1e-8 { 1.0 / dir.y } else { 1e8 },
            if dir.z.abs() > 1e-8 { 1.0 / dir.z } else { 1e8 },
        );
        if self.nodes[0].bb.hit_t(orig, inv, t_max) >= t_max { return None; }
        let mut stack = [0usize; 96];
        let mut sp = 1usize;
        stack[0] = 0;
        let mut best: Option<(f32, Vec3)> = None;
        while sp > 0 {
            sp -= 1;
            let nd = &self.nodes[stack[sp]];
            if nd.count > 0 {
                let s = nd.first as usize;
                let e = s + nd.count as usize;
                for ti in s..e {
                    let tr = &self.tris[ti];
                    let pvec = dir.cross(tr.e2);
                    let det = tr.e1.dot(pvec);
                    if det.abs() < 1e-7 { continue; }
                    let inv_d = 1.0 / det;
                    let tvec = orig - tr.p0;
                    let u = tvec.dot(pvec) * inv_d;
                    if u < 0.0 || u > 1.0 { continue; }
                    let qvec = tvec.cross(tr.e1);
                    let v = dir.dot(qvec) * inv_d;
                    if v < 0.0 || u + v > 1.0 { continue; }
                    let t = tr.e2.dot(qvec) * inv_d;
                    if t > 1e-5 && t < t_max {
                        t_max = t;
                        let w = 1.0 - u - v;
                        let n = (tr.n0 * w + tr.n1 * u + tr.n2 * v).norm();
                        best = Some((t, n));
                    }
                }
            } else {
                let l = nd.first as usize;
                let r = l + 1;
                let tl = self.nodes[l].bb.hit_t(orig, inv, t_max);
                let tr = self.nodes[r].bb.hit_t(orig, inv, t_max);
                if tl < t_max && tr < t_max {
                    if tl < tr {
                        if sp < 94 { stack[sp] = r; stack[sp + 1] = l; sp += 2; }
                    } else if sp < 94 {
                        stack[sp] = l; stack[sp + 1] = r; sp += 2;
                    }
                } else if tl < t_max && sp < 95 { stack[sp] = l; sp += 1; }
                else if tr < t_max && sp < 95 { stack[sp] = r; sp += 1; }
            }
        }
        best
    }

    /// Collect all sorted X-hit positions for a +X scanline ray starting at `(start_x, py, pz)`.
    pub fn ray_all_x_hits(&self, start_x: f32, py: f32, pz: f32) -> Vec<f32> {
        let mut hits = Vec::new();
        if self.nodes.is_empty() { return hits; }
        // Tiny irrational offset prevents edge/vertex double-hit parity glitches
        let orig = Vec3::new(start_x, py + 1.13e-4, pz + 1.79e-4);
        let dir = Vec3::new(1.0, 0.0, 0.0);
        let mut stack = [0usize; 96];
        let mut sp = 1usize;
        stack[0] = 0;
        while sp > 0 {
            sp -= 1;
            let nd = &self.nodes[stack[sp]];
            if orig.y < nd.bb.mn.y || orig.y > nd.bb.mx.y || orig.z < nd.bb.mn.z || orig.z > nd.bb.mx.z {
                continue;
            }
            if nd.bb.mx.x < start_x { continue; }
            if nd.count > 0 {
                let s = nd.first as usize;
                let e = s + nd.count as usize;
                for ti in s..e {
                    let tr = &self.tris[ti];
                    let pvec = dir.cross(tr.e2);
                    let det = tr.e1.dot(pvec);
                    if det.abs() < 1e-8 { continue; }
                    let inv_d = 1.0 / det;
                    let tvec = orig - tr.p0;
                    let u = tvec.dot(pvec) * inv_d;
                    if u < 0.0 || u > 1.0 { continue; }
                    let qvec = tvec.cross(tr.e1);
                    let v = dir.dot(qvec) * inv_d;
                    if v < 0.0 || u + v > 1.0 { continue; }
                    let t = tr.e2.dot(qvec) * inv_d;
                    if t > 0.0 {
                        hits.push(start_x + t);
                    }
                }
            } else {
                let l = nd.first as usize;
                if sp < 94 {
                    stack[sp] = l;
                    stack[sp + 1] = l + 1;
                    sp += 2;
                }
            }
        }
        hits.sort_by(|a, b| a.total_cmp(b));
        hits
    }
}

#[inline]
fn cosine_hemisphere_sample(n: Vec3, i: u32, total: u32, seed: u32) -> Vec3 {
    let mut h = (i.wrapping_mul(747796405) ^ seed.wrapping_mul(2891336453)).wrapping_add(277803737);
    h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277803737);
    let j1 = ((h ^ (h >> 22)) & 0xFFFF) as f32 / 65536.0;
    let u1 = ((i as f32 + j1) / total.max(1) as f32).clamp(0.001, 0.999);
    // Golden-angle Fibonacci spiral azimuth for ultra-low variance
    let phi = (i as f32 * 2.3999632 + (seed as f32) * 0.6180339).rem_euclid(std::f32::consts::TAU);
    let r = u1.sqrt();
    let x = r * phi.cos();
    let y = r * phi.sin();
    let z = (1.0 - u1).max(0.0).sqrt();
    let up = if n.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let t = up.cross(n).norm();
    let b = n.cross(t);
    (t * x + b * y + n * z).norm()
}

/// True parallel BVH Raytraced Ambient Occlusion per vertex!
pub fn compute_bvh_vertex_ao(mesh: &Mesh, samples: u32, max_dist_ratio: f32) -> Vec<f32> {
    let vn = mesh.positions.len();
    if vn == 0 || mesh.indices.len() < 3 {
        return vec![1.0; vn];
    }
    let bvh = SimpleBvh::from_mesh(mesh);
    let (mn, mx) = mesh.bounds();
    let diag = (mx - mn).len().max(0.1);
    let max_d = diag * max_dist_ratio.clamp(0.05, 1.5);
    let eps = (diag * 0.0015).max(1e-4);
    let spp = samples.clamp(8, 64);

    let mut out = vec![1.0f32; vn];
    let bvh_ref = &bvh;
    let pos_ref = &mesh.positions;
    let nrm_ref = &mesh.normals;
    let mn_y = mn.y;
    let out_ptr = SyncMutPtr(out.as_mut_ptr());

    crate::pool::parallel_chunks(vn, 128, |start, end| {
        let base = out_ptr.ptr();
        for vi in start..end {
            let p = Vec3::from_arr(pos_ref[vi]);
            let n = nrm_ref.get(vi).map(|&v| Vec3::from_arr(v)).unwrap_or(Vec3::new(0.0, 1.0, 0.0)).norm();
            let orig = p + n * eps;
            let mut hit = 0u32;
            for si in 0..spp {
                let dir = cosine_hemisphere_sample(n, si, spp, vi as u32 + 17);
                if bvh_ref.occluded(orig, dir, max_d) {
                    hit += 1;
                }
            }
            let ground_occ = (1.0 - ((p.y - mn_y) / (diag * 0.30)).clamp(0.0, 1.0)) * 0.14 * (0.5 - 0.5 * n.y).clamp(0.0, 1.0);
            let ao = 1.0 - (hit as f32 / spp as f32) - ground_occ;
            // SAFETY: Each (start..end) chunk owns a strictly disjoint index slice of `out`.
            unsafe { *base.add(vi) = ao.clamp(0.18, 1.0); }
        }
    });
    out
}

/// Apply true BVH raytraced AO directly into mesh vertex colors (`mod <id> rtao:0.8,24`).
pub fn bake_bvh_vertex_ao(mesh: &mut Mesh, strength: f32, samples: u32) {
    let vn = mesh.positions.len();
    if vn == 0 { return; }
    if mesh.colors.len() != vn {
        mesh.colors.resize(vn, [1.0, 1.0, 1.0, 1.0]);
    }
    let s = strength.clamp(0.05, 1.4);
    let aos = compute_bvh_vertex_ao(mesh, samples, 0.45);
    for i in 0..vn {
        let k = (1.0 - (1.0 - aos[i]) * s).clamp(0.15, 1.0);
        mesh.colors[i][0] *= k;
        mesh.colors[i][1] *= k;
        mesh.colors[i][2] *= k;
    }
}

fn dilate_rgba(buf: &mut Vec<u8>, mask: &mut Vec<bool>, r: usize, passes: usize, fill: [u8; 4]) {
    if passes > 0 {
        let mut next_buf = vec![0u8; buf.len()];
        let mut next_mask = vec![false; mask.len()];
        for _ in 0..passes {
            for y in 0..r {
                for x in 0..r {
                    let idx = y * r + x;
                    let p4 = idx * 4;
                    if mask[idx] {
                        next_buf[p4..p4 + 4].copy_from_slice(&buf[p4..p4 + 4]);
                        next_mask[idx] = true;
                        continue;
                    }
                    let (mut sr, mut sg, mut sb, mut cnt) = (0u32, 0u32, 0u32, 0u32);
                    for (dx, dy) in [(-1isize, 0), (1, 0), (0, -1), (0, 1)] {
                        let nx = x as isize + dx;
                        let ny = y as isize + dy;
                        if nx >= 0 && nx < r as isize && ny >= 0 && ny < r as isize {
                            let ni = ny as usize * r + nx as usize;
                            if mask[ni] {
                                sr += buf[ni * 4] as u32;
                                sg += buf[ni * 4 + 1] as u32;
                                sb += buf[ni * 4 + 2] as u32;
                                cnt += 1;
                            }
                        }
                    }
                    if cnt > 0 {
                        next_buf[p4] = (sr / cnt) as u8;
                        next_buf[p4 + 1] = (sg / cnt) as u8;
                        next_buf[p4 + 2] = (sb / cnt) as u8;
                        next_buf[p4 + 3] = 255;
                        next_mask[idx] = true;
                    } else {
                        next_mask[idx] = false;
                    }
                }
            }
            std::mem::swap(buf, &mut next_buf);
            std::mem::swap(mask, &mut next_mask);
        }
    }
    for i in 0..(r * r) {
        if !mask[i] {
            buf[i * 4..i * 4 + 4].copy_from_slice(&fill);
        }
    }
}

struct BakeTri {
    u0: f32, v0: f32,
    u1: f32, v1: f32,
    u2: f32, v2: f32,
    inv_d: f32,
    x0: usize, x1: usize,
    p0: Vec3, p1: Vec3, p2: Vec3,
    n0: Vec3, n1: Vec3, n2: Vec3,
    cn0: Vec3, cn1: Vec3, cn2: Vec3,
    raw_t: Vec3,
    sign: f32,
}

/// Bake High-to-Low Tangent-Space Normal Map (`res x res` RGBA) via parallel BVH welded-cage raycasting!
pub fn bake_high_to_low_normal_rgba(low: &Mesh, high: &Mesh, res: u32, cage_ratio: f32) -> Vec<u8> {
    let r = res.clamp(64, 2048) as usize;
    let mut buf = vec![0u8; r * r * 4];
    let mut mask = vec![false; r * r];
    if low.positions.is_empty() || low.uvs.len() != low.positions.len() || high.indices.len() < 3 {
        for px in buf.chunks_exact_mut(4) { px.copy_from_slice(&[128, 128, 255, 255]); }
        return buf;
    }

    let bvh = SimpleBvh::from_mesh(high);
    let (mn, mx) = low.bounds();
    let diag = (mx - mn).len().max(0.1);
    let cage = diag * cage_ratio.clamp(0.01, 0.25);
    let rf = (r - 1) as f32;

    // Compute spatially welded averaged cage normals so hard edges/UV seams have zero blind-spot wedges!
    let mut cage_acc: HashMap<(i32, i32, i32), Vec3> = HashMap::with_capacity(low.positions.len());
    for tri in low.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= low.positions.len() || i1 >= low.positions.len() || i2 >= low.positions.len() { continue; }
        let p0 = Vec3::from_arr(low.positions[i0]);
        let p1 = Vec3::from_arr(low.positions[i1]);
        let p2 = Vec3::from_arr(low.positions[i2]);
        let fnrm = (p1 - p0).cross(p2 - p0);
        for &vi in &[i0, i1, i2] {
            let entry = cage_acc.entry(qpos_bake(low.positions[vi])).or_insert(Vec3::ZERO);
            *entry = *entry + fnrm;
        }
    }
    let cage_normals: Vec<Vec3> = (0..low.positions.len())
        .map(|i| {
            let acc = cage_acc.get(&qpos_bake(low.positions[i])).copied().unwrap_or(Vec3::ZERO);
            if acc.len_sq() > 1e-12 {
                acc.norm()
            } else {
                low.normals.get(i).map(|&n| Vec3::from_arr(n).norm()).unwrap_or(Vec3::new(0.0, 1.0, 0.0))
            }
        })
        .collect();

    // Pre-bucket low-poly triangles per UV scanline for lock-free row-parallel raycasting
    let mut btris: Vec<BakeTri> = Vec::with_capacity(low.indices.len() / 3);
    let mut row_tris: Vec<Vec<usize>> = vec![Vec::new(); r];
    for tri in low.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= low.positions.len() || i1 >= low.positions.len() || i2 >= low.positions.len() { continue; }
        let (u0, v0) = (low.uvs[i0][0].clamp(0.0, 1.0) * rf, low.uvs[i0][1].clamp(0.0, 1.0) * rf);
        let (u1, v1) = (low.uvs[i1][0].clamp(0.0, 1.0) * rf, low.uvs[i1][1].clamp(0.0, 1.0) * rf);
        let (u2, v2) = (low.uvs[i2][0].clamp(0.0, 1.0) * rf, low.uvs[i2][1].clamp(0.0, 1.0) * rf);
        let denom = (v1 - v2) * (u0 - u2) + (u2 - u1) * (v0 - v2);
        if denom.abs() < 1e-5 { continue; }
        let inv_d = 1.0 / denom;

        let p0 = Vec3::from_arr(low.positions[i0]);
        let p1 = Vec3::from_arr(low.positions[i1]);
        let p2 = Vec3::from_arr(low.positions[i2]);
        let n0 = low.normals.get(i0).map(|&v| Vec3::from_arr(v)).unwrap_or(cage_normals[i0]);
        let n1 = low.normals.get(i1).map(|&v| Vec3::from_arr(v)).unwrap_or(cage_normals[i1]);
        let n2 = low.normals.get(i2).map(|&v| Vec3::from_arr(v)).unwrap_or(cage_normals[i2]);

        // Compute triangle tangent basis & handedness sign for mirrored UVs
        let du1 = low.uvs[i1][0] - low.uvs[i0][0];
        let dv1 = low.uvs[i1][1] - low.uvs[i0][1];
        let du2 = low.uvs[i2][0] - low.uvs[i0][0];
        let dv2 = low.uvs[i2][1] - low.uvs[i0][1];
        let uv_det = du1 * dv2 - du2 * dv1;
        let sign = if uv_det < 0.0 { -1.0 } else { 1.0 };
        let e1 = p1 - p0;
        let e2 = p2 - p0;
        let raw_t = if uv_det.abs() > 1e-7 {
            (e1 * dv2 - e2 * dv1) * (1.0 / uv_det)
        } else {
            e1
        };

        let x0 = u0.min(u1).min(u2).floor().max(0.0) as usize;
        let x1 = u0.max(u1).max(u2).ceil().min(rf) as usize;
        let y0 = v0.min(v1).min(v2).floor().max(0.0) as usize;
        let y1 = v0.max(v1).max(v2).ceil().min(rf) as usize;
        let tid = btris.len();
        btris.push(BakeTri {
            u0, v0, u1, v1, u2, v2, inv_d, x0, x1,
            p0, p1, p2, n0, n1, n2,
            cn0: cage_normals[i0], cn1: cage_normals[i1], cn2: cage_normals[i2],
            raw_t, sign,
        });
        for y in y0..=y1 {
            row_tris[y].push(tid);
        }
    }

    let bvh_ref = &bvh;
    let btris_ref = &btris;
    let row_tris_ref = &row_tris;
    let buf_ptr = SyncMutPtr(buf.as_mut_ptr());
    let mask_ptr = SyncMutPtr(mask.as_mut_ptr());

    crate::pool::parallel_for(r, |y| {
        let tids = &row_tris_ref[y];
        if tids.is_empty() { return; }
        let py = y as f32 + 0.5;
        let buf_base = buf_ptr.ptr();
        let mask_base = mask_ptr.ptr();
        for &tid in tids {
            let t = &btris_ref[tid];
            for x in t.x0..=t.x1 {
                let px = x as f32 + 0.5;
                let w0 = ((t.v1 - t.v2) * (px - t.u2) + (t.u2 - t.u1) * (py - t.v2)) * t.inv_d;
                let w1 = ((t.v2 - t.v0) * (px - t.u2) + (t.u0 - t.u2) * (py - t.v2)) * t.inv_d;
                let w2 = 1.0 - w0 - w1;
                if w0 < -0.02 || w1 < -0.02 || w2 < -0.02 { continue; }
                let wp = t.p0 * w0 + t.p1 * w1 + t.p2 * w2;
                let wn = (t.n0 * w0 + t.n1 * w1 + t.n2 * w2).norm();
                let cage_n = (t.cn0 * w0 + t.cn1 * w1 + t.cn2 * w2).norm();
                let mut t_vec = t.raw_t - wn * t.raw_t.dot(wn);
                if t_vec.len_sq() < 1e-8 {
                    let up = if wn.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
                    t_vec = up.cross(wn);
                }
                t_vec = t_vec.norm();
                let b_vec = (wn.cross(t_vec) * t.sign).norm();

                // Cast inward along continuous welded cage normal, then fallback outward
                let hit_n = bvh_ref
                    .intersect_normal(wp + cage_n * cage, -cage_n, cage * 2.0)
                    .or_else(|| bvh_ref.intersect_normal(wp - cage_n * (cage * 0.2), cage_n, cage * 1.4))
                    .map(|(_, hn)| hn)
                    .unwrap_or(wn);
                let tx = hit_n.dot(t_vec).clamp(-1.0, 1.0);
                let ty = hit_n.dot(b_vec).clamp(-1.0, 1.0);
                let tz = hit_n.dot(wn).clamp(0.0, 1.0);
                let idx = y * r + x;
                let p4 = idx * 4;
                // SAFETY: Each `y` is processed by a single thread; row slice `[y*r .. (y+1)*r]` is disjoint.
                unsafe {
                    *buf_base.add(p4) = ((tx * 0.5 + 0.5) * 255.0).round() as u8;
                    *buf_base.add(p4 + 1) = ((ty * 0.5 + 0.5) * 255.0).round() as u8;
                    *buf_base.add(p4 + 2) = ((tz * 0.5 + 0.5) * 255.0).round() as u8;
                    *buf_base.add(p4 + 3) = 255;
                    *mask_base.add(idx) = true;
                }
            }
        }
    });
    dilate_rgba(&mut buf, &mut mask, r, 4, [128, 128, 255, 255]);
    buf
}

/// Bake Signed Curvature Map (`res x res` RGBA: 128=flat, >128=convex edge, <128=concave cavity).
/// Spatially welds coincident vertices across creases & UV seams for true topological curvature!
pub fn bake_curvature_rgba(mesh: &Mesh, res: u32) -> Vec<u8> {
    let r = res.clamp(64, 2048) as usize;
    let vn = mesh.positions.len();
    let mut buf = vec![0u8; r * r * 4];
    let mut mask = vec![false; r * r];
    if vn == 0 || mesh.uvs.len() != vn || mesh.indices.len() < 3 {
        for px in buf.chunks_exact_mut(4) { px.copy_from_slice(&[128, 128, 128, 255]); }
        return buf;
    }

    // Spatially weld coincident vertices so hard creases and UV seams compute true cross-seam curvature
    let mut weld_map: HashMap<(i32, i32, i32), usize> = HashMap::with_capacity(vn);
    let mut orig_to_w = vec![0usize; vn];
    let mut w_pos: Vec<Vec3> = Vec::with_capacity(vn);
    for i in 0..vn {
        let key = qpos_bake(mesh.positions[i]);
        let wid = *weld_map.entry(key).or_insert_with(|| {
            let id = w_pos.len();
            w_pos.push(Vec3::from_arr(mesh.positions[i]));
            id
        });
        orig_to_w[i] = wid;
    }
    let wn = w_pos.len();
    let mut w_nrm = vec![Vec3::ZERO; wn];
    let mut w_adj: Vec<Vec<usize>> = vec![Vec::new(); wn];
    for t in mesh.indices.chunks_exact(3) {
        let (a, b, c) = (orig_to_w[t[0] as usize], orig_to_w[t[1] as usize], orig_to_w[t[2] as usize]);
        if a == b || b == c || c == a { continue; }
        let fnrm = (w_pos[b] - w_pos[a]).cross(w_pos[c] - w_pos[a]);
        w_nrm[a] = w_nrm[a] + fnrm;
        w_nrm[b] = w_nrm[b] + fnrm;
        w_nrm[c] = w_nrm[c] + fnrm;
        for (u, v) in [(a, b), (b, c), (c, a)] {
            if !w_adj[u].contains(&v) { w_adj[u].push(v); }
            if !w_adj[v].contains(&u) { w_adj[v].push(u); }
        }
    }
    let mut w_curv = vec![0.5f32; wn];
    for i in 0..wn {
        if w_adj[i].is_empty() { continue; }
        let pi = w_pos[i];
        let ni = if w_nrm[i].len_sq() > 1e-12 { w_nrm[i].norm() } else { Vec3::new(0.0, 1.0, 0.0) };
        let mut avg = Vec3::ZERO;
        let mut alen = 0.0f32;
        for &j in &w_adj[i] {
            let pj = w_pos[j];
            avg = avg + pj;
            alen += (pj - pi).len();
        }
        let inv = 1.0 / w_adj[i].len() as f32;
        let c = ((pi - avg * inv).dot(ni) / (alen * inv).max(1e-5)).clamp(-1.0, 1.0);
        w_curv[i] = (0.5 + c * 1.15).clamp(0.0, 1.0);
    }

    let rf = (r - 1) as f32;
    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let (u0, v0) = (mesh.uvs[i0][0].clamp(0.0, 1.0) * rf, mesh.uvs[i0][1].clamp(0.0, 1.0) * rf);
        let (u1, v1) = (mesh.uvs[i1][0].clamp(0.0, 1.0) * rf, mesh.uvs[i1][1].clamp(0.0, 1.0) * rf);
        let (u2, v2) = (mesh.uvs[i2][0].clamp(0.0, 1.0) * rf, mesh.uvs[i2][1].clamp(0.0, 1.0) * rf);
        let denom = (v1 - v2) * (u0 - u2) + (u2 - u1) * (v0 - v2);
        if denom.abs() < 1e-5 { continue; }
        let inv_d = 1.0 / denom;
        let x0 = u0.min(u1).min(u2).floor().max(0.0) as usize;
        let x1 = u0.max(u1).max(u2).ceil().min(rf) as usize;
        let y0 = v0.min(v1).min(v2).floor().max(0.0) as usize;
        let y1 = v0.max(v1).max(v2).ceil().min(rf) as usize;
        let (c0, c1, c2) = (w_curv[orig_to_w[i0]], w_curv[orig_to_w[i1]], w_curv[orig_to_w[i2]]);
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let w0 = ((v1 - v2) * (px - u2) + (u2 - u1) * (py - v2)) * inv_d;
                let w1 = ((v2 - v0) * (px - u2) + (u0 - u2) * (py - v2)) * inv_d;
                let w2 = 1.0 - w0 - w1;
                if w0 >= -0.02 && w1 >= -0.02 && w2 >= -0.02 {
                    let v = ((w0 * c0 + w1 * c1 + w2 * c2).clamp(0.0, 1.0) * 255.0).round() as u8;
                    let idx = y * r + x;
                    buf[idx * 4] = v; buf[idx * 4 + 1] = v; buf[idx * 4 + 2] = v; buf[idx * 4 + 3] = 255;
                    mask[idx] = true;
                }
            }
        }
    }
    dilate_rgba(&mut buf, &mut mask, r, 4, [128, 128, 128, 255]);
    buf
}

fn build_welded_cage_normals(mesh: &Mesh) -> Vec<Vec3> {
    let mut cage_acc: HashMap<(i32, i32, i32), Vec3> = HashMap::with_capacity(mesh.positions.len());
    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= mesh.positions.len() || i1 >= mesh.positions.len() || i2 >= mesh.positions.len() { continue; }
        let p0 = Vec3::from_arr(mesh.positions[i0]);
        let p1 = Vec3::from_arr(mesh.positions[i1]);
        let p2 = Vec3::from_arr(mesh.positions[i2]);
        let fnrm = (p1 - p0).cross(p2 - p0);
        for &vi in &[i0, i1, i2] {
            let entry = cage_acc.entry(qpos_bake(mesh.positions[vi])).or_insert(Vec3::ZERO);
            *entry = *entry + fnrm;
        }
    }
    (0..mesh.positions.len())
        .map(|i| {
            let acc = cage_acc.get(&qpos_bake(mesh.positions[i])).copied().unwrap_or(Vec3::ZERO);
            if acc.len_sq() > 1e-12 {
                acc.norm()
            } else {
                mesh.normals.get(i).map(|&n| Vec3::from_arr(n).norm()).unwrap_or(Vec3::new(0.0, 1.0, 0.0))
            }
        })
        .collect()
}

struct TexelTri {
    u0: f32, v0: f32,
    u1: f32, v1: f32,
    u2: f32, v2: f32,
    inv_d: f32,
    x0: usize, x1: usize,
    p0: Vec3, p1: Vec3, p2: Vec3,
    n0: Vec3, n1: Vec3, n2: Vec3,
    cn0: Vec3, cn1: Vec3, cn2: Vec3,
}

fn bucket_low_uv_tris(low: &Mesh, r: usize) -> (Vec<TexelTri>, Vec<Vec<usize>>) {
    let rf = (r - 1) as f32;
    let cage_normals = build_welded_cage_normals(low);
    let mut tris = Vec::with_capacity(low.indices.len() / 3);
    let mut row_tris: Vec<Vec<usize>> = vec![Vec::new(); r];
    for tri in low.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= low.positions.len() || i1 >= low.positions.len() || i2 >= low.positions.len() { continue; }
        let (u0, v0) = (low.uvs[i0][0].clamp(0.0, 1.0) * rf, low.uvs[i0][1].clamp(0.0, 1.0) * rf);
        let (u1, v1) = (low.uvs[i1][0].clamp(0.0, 1.0) * rf, low.uvs[i1][1].clamp(0.0, 1.0) * rf);
        let (u2, v2) = (low.uvs[i2][0].clamp(0.0, 1.0) * rf, low.uvs[i2][1].clamp(0.0, 1.0) * rf);
        let denom = (v1 - v2) * (u0 - u2) + (u2 - u1) * (v0 - v2);
        if denom.abs() < 1e-5 { continue; }
        let x0 = u0.min(u1).min(u2).floor().max(0.0) as usize;
        let x1 = u0.max(u1).max(u2).ceil().min(rf) as usize;
        let y0 = v0.min(v1).min(v2).floor().max(0.0) as usize;
        let y1 = v0.max(v1).max(v2).ceil().min(rf) as usize;
        let tid = tris.len();
        tris.push(TexelTri {
            u0, v0, u1, v1, u2, v2,
            inv_d: 1.0 / denom,
            x0, x1,
            p0: Vec3::from_arr(low.positions[i0]),
            p1: Vec3::from_arr(low.positions[i1]),
            p2: Vec3::from_arr(low.positions[i2]),
            n0: low.normals.get(i0).map(|&v| Vec3::from_arr(v)).unwrap_or(cage_normals[i0]),
            n1: low.normals.get(i1).map(|&v| Vec3::from_arr(v)).unwrap_or(cage_normals[i1]),
            n2: low.normals.get(i2).map(|&v| Vec3::from_arr(v)).unwrap_or(cage_normals[i2]),
            cn0: cage_normals[i0],
            cn1: cage_normals[i1],
            cn2: cage_normals[i2],
        });
        for y in y0..=y1 {
            row_tris[y].push(tid);
        }
    }
    (tris, row_tris)
}

/// Multithreaded per-texel High-to-Low Cosine-Hemisphere Raytraced AO Baker (`res x res` RGBA).
pub fn bake_high_to_low_ao_rgba(low: &Mesh, high: &Mesh, high_xform: Mat4, res: u32, samples: u32) -> Vec<u8> {
    let r = res.clamp(64, 2048) as usize;
    let mut buf = vec![0u8; r * r * 4];
    let mut mask = vec![false; r * r];
    if low.positions.is_empty() || low.uvs.len() != low.positions.len() || high.indices.len() < 3 {
        for px in buf.chunks_exact_mut(4) { px.copy_from_slice(&[240, 240, 240, 255]); }
        return buf;
    }

    let bvh = SimpleBvh::from_mesh_transformed(high, high_xform);
    let (mn, mx) = low.bounds();
    let diag = (mx - mn).len().max(0.1);
    let cage = diag * 0.06;
    let max_d = diag * 0.45;
    let eps = (diag * 0.002).max(1e-4);
    let spp = samples.clamp(4, 64);

    let (tris, row_tris) = bucket_low_uv_tris(low, r);
    let bvh_ref = &bvh;
    let tris_ref = &tris;
    let row_tris_ref = &row_tris;
    let buf_ptr = SyncMutPtr(buf.as_mut_ptr());
    let mask_ptr = SyncMutPtr(mask.as_mut_ptr());

    crate::pool::parallel_for(r, |y| {
        let tids = &row_tris_ref[y];
        if tids.is_empty() { return; }
        let py = y as f32 + 0.5;
        let buf_base = buf_ptr.ptr();
        let mask_base = mask_ptr.ptr();
        for &tid in tids {
            let t = &tris_ref[tid];
            for x in t.x0..=t.x1 {
                let px = x as f32 + 0.5;
                let w0 = ((t.v1 - t.v2) * (px - t.u2) + (t.u2 - t.u1) * (py - t.v2)) * t.inv_d;
                let w1 = ((t.v2 - t.v0) * (px - t.u2) + (t.u0 - t.u2) * (py - t.v2)) * t.inv_d;
                let w2 = 1.0 - w0 - w1;
                if w0 < -0.02 || w1 < -0.02 || w2 < -0.02 { continue; }
                let wp = t.p0 * w0 + t.p1 * w1 + t.p2 * w2;
                let wn = (t.n0 * w0 + t.n1 * w1 + t.n2 * w2).norm();
                let cage_n = (t.cn0 * w0 + t.cn1 * w1 + t.cn2 * w2).norm();

                // Snap texel onto high-poly surface along welded cage normal when hit
                let (surf_p, surf_n) = if let Some((ht, hn)) =
                    bvh_ref.intersect_normal(wp + cage_n * cage, -cage_n, cage * 2.0)
                {
                    ((wp + cage_n * cage) - cage_n * ht, hn)
                } else {
                    (wp, wn)
                };
                let orig = surf_p + surf_n * eps;
                let seed = ((y * r + x) as u32).wrapping_mul(1664525).wrapping_add(1013904223);
                let mut hit = 0u32;
                for si in 0..spp {
                    let dir = cosine_hemisphere_sample(surf_n, si, spp, seed);
                    if bvh_ref.occluded(orig, dir, max_d) {
                        hit += 1;
                    }
                }
                let ao = (1.0 - hit as f32 / spp as f32).clamp(0.08, 1.0);
                let v = (ao * 255.0).round() as u8;
                let idx = y * r + x;
                let p4 = idx * 4;
                // SAFETY: Each scanline `y` is processed by at most one worker thread.
                unsafe {
                    *buf_base.add(p4) = v;
                    *buf_base.add(p4 + 1) = v;
                    *buf_base.add(p4 + 2) = v;
                    *buf_base.add(p4 + 3) = 255;
                    *mask_base.add(idx) = true;
                }
            }
        }
    });
    dilate_rgba(&mut buf, &mut mask, r, 4, [240, 240, 240, 255]);
    buf
}

/// Multithreaded per-texel High-to-Low Interior Thickness Baker (`res x res` RGBA) for SSS shading.
/// Casts inverted-normal hemisphere rays inward through the high-poly volume to measure local thickness.
pub fn bake_high_to_low_thickness_rgba(low: &Mesh, high: &Mesh, high_xform: Mat4, res: u32, samples: u32) -> Vec<u8> {
    let r = res.clamp(64, 2048) as usize;
    let mut buf = vec![0u8; r * r * 4];
    let mut mask = vec![false; r * r];
    if low.positions.is_empty() || low.uvs.len() != low.positions.len() || high.indices.len() < 3 {
        for px in buf.chunks_exact_mut(4) { px.copy_from_slice(&[200, 200, 200, 255]); }
        return buf;
    }

    let bvh = SimpleBvh::from_mesh_transformed(high, high_xform);
    let (mn, mx) = low.bounds();
    let diag = (mx - mn).len().max(0.1);
    let cage = diag * 0.06;
    let max_d = diag * 0.60;
    let eps = (diag * 0.0025).max(1e-4);
    let spp = samples.clamp(4, 64);

    let (tris, row_tris) = bucket_low_uv_tris(low, r);
    let bvh_ref = &bvh;
    let tris_ref = &tris;
    let row_tris_ref = &row_tris;
    let buf_ptr = SyncMutPtr(buf.as_mut_ptr());
    let mask_ptr = SyncMutPtr(mask.as_mut_ptr());

    crate::pool::parallel_for(r, |y| {
        let tids = &row_tris_ref[y];
        if tids.is_empty() { return; }
        let py = y as f32 + 0.5;
        let buf_base = buf_ptr.ptr();
        let mask_base = mask_ptr.ptr();
        for &tid in tids {
            let t = &tris_ref[tid];
            for x in t.x0..=t.x1 {
                let px = x as f32 + 0.5;
                let w0 = ((t.v1 - t.v2) * (px - t.u2) + (t.u2 - t.u1) * (py - t.v2)) * t.inv_d;
                let w1 = ((t.v2 - t.v0) * (px - t.u2) + (t.u0 - t.u2) * (py - t.v2)) * t.inv_d;
                let w2 = 1.0 - w0 - w1;
                if w0 < -0.02 || w1 < -0.02 || w2 < -0.02 { continue; }
                let wp = t.p0 * w0 + t.p1 * w1 + t.p2 * w2;
                let wn = (t.n0 * w0 + t.n1 * w1 + t.n2 * w2).norm();
                let cage_n = (t.cn0 * w0 + t.cn1 * w1 + t.cn2 * w2).norm();

                let (surf_p, surf_n) = if let Some((ht, hn)) =
                    bvh_ref.intersect_normal(wp + cage_n * cage, -cage_n, cage * 2.0)
                {
                    ((wp + cage_n * cage) - cage_n * ht, hn)
                } else {
                    (wp, wn)
                };
                // Step slightly inward and shoot cosine-hemisphere rays along inverted normal `-surf_n`
                let inv_n = -surf_n;
                let orig = surf_p + inv_n * eps;
                let seed = ((y * r + x) as u32).wrapping_mul(2246822519).wrapping_add(3266489917);
                let mut sum_t = 0.0f32;
                for si in 0..spp {
                    let dir = cosine_hemisphere_sample(inv_n, si, spp, seed);
                    let dist = bvh_ref.intersect_normal(orig, dir, max_d).map(|(ht, _)| ht).unwrap_or(max_d);
                    sum_t += dist;
                }
                let thick = ((sum_t / (spp as f32 * max_d)).clamp(0.0, 1.0)).powf(0.75);
                let v = (thick * 255.0).round() as u8;
                let idx = y * r + x;
                let p4 = idx * 4;
                // SAFETY: Each scanline `y` is processed by at most one worker thread.
                unsafe {
                    *buf_base.add(p4) = v;
                    *buf_base.add(p4 + 1) = v;
                    *buf_base.add(p4 + 2) = v;
                    *buf_base.add(p4 + 3) = 255;
                    *mask_base.add(idx) = true;
                }
            }
        }
    });
    dilate_rgba(&mut buf, &mut mask, r, 4, [200, 200, 200, 255]);
    buf
}
