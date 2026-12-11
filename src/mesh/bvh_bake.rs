// Zero-Dep SAH BVH Baker: True Raytraced Hemisphere AO, Signed Curvature Map,
// High-to-Low Tangent-Space Normal Map Baker, and Fast +X Parity Ray Intersector.

use std::thread;

use crate::math::{Vec3};
use super::Mesh;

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
    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
    let chunk_n = (vn + threads - 1) / threads;
    let bvh_ref = &bvh;
    let pos_ref = &mesh.positions;
    let nrm_ref = &mesh.normals;
    let mn_y = mn.y;

    thread::scope(|scope| {
        let mut offset = 0usize;
        for chunk in out.chunks_mut(chunk_n.max(1)) {
            let start = offset;
            offset += chunk.len();
            scope.spawn(move || {
                for (li, slot) in chunk.iter_mut().enumerate() {
                    let vi = start + li;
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
                    *slot = ao.clamp(0.18, 1.0);
                }
            });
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
    for _ in 0..passes {
        let prev_buf = buf.clone();
        let prev_mask = mask.clone();
        for y in 0..r {
            for x in 0..r {
                let idx = y * r + x;
                if prev_mask[idx] { continue; }
                let (mut sr, mut sg, mut sb, mut cnt) = (0u32, 0u32, 0u32, 0u32);
                for (dx, dy) in [(-1isize, 0), (1, 0), (0, -1), (0, 1)] {
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx >= 0 && nx < r as isize && ny >= 0 && ny < r as isize {
                        let ni = ny as usize * r + nx as usize;
                        if prev_mask[ni] {
                            sr += prev_buf[ni * 4] as u32;
                            sg += prev_buf[ni * 4 + 1] as u32;
                            sb += prev_buf[ni * 4 + 2] as u32;
                            cnt += 1;
                        }
                    }
                }
                if cnt > 0 {
                    buf[idx * 4] = (sr / cnt) as u8;
                    buf[idx * 4 + 1] = (sg / cnt) as u8;
                    buf[idx * 4 + 2] = (sb / cnt) as u8;
                    buf[idx * 4 + 3] = 255;
                    mask[idx] = true;
                }
            }
        }
    }
    for i in 0..(r * r) {
        if !mask[i] {
            buf[i * 4..i * 4 + 4].copy_from_slice(&fill);
        }
    }
}

/// Bake High-to-Low Tangent-Space Normal Map (`res x res` RGBA) via BVH cage raycasting!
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

    for tri in low.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let (u0, v0) = (low.uvs[i0][0].clamp(0.0, 1.0) * rf, low.uvs[i0][1].clamp(0.0, 1.0) * rf);
        let (u1, v1) = (low.uvs[i1][0].clamp(0.0, 1.0) * rf, low.uvs[i1][1].clamp(0.0, 1.0) * rf);
        let (u2, v2) = (low.uvs[i2][0].clamp(0.0, 1.0) * rf, low.uvs[i2][1].clamp(0.0, 1.0) * rf);
        let denom = (v1 - v2) * (u0 - u2) + (u2 - u1) * (v0 - v2);
        if denom.abs() < 1e-5 { continue; }
        let inv_d = 1.0 / denom;

        let p0 = Vec3::from_arr(low.positions[i0]);
        let p1 = Vec3::from_arr(low.positions[i1]);
        let p2 = Vec3::from_arr(low.positions[i2]);
        let n0 = Vec3::from_arr(low.normals[i0]);
        let n1 = Vec3::from_arr(low.normals[i1]);
        let n2 = Vec3::from_arr(low.normals[i2]);

        // Compute triangle tangent basis from UV derivatives
        let du1 = low.uvs[i1][0] - low.uvs[i0][0];
        let dv1 = low.uvs[i1][1] - low.uvs[i0][1];
        let du2 = low.uvs[i2][0] - low.uvs[i0][0];
        let dv2 = low.uvs[i2][1] - low.uvs[i0][1];
        let uv_det = du1 * dv2 - du2 * dv1;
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

        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let w0 = ((v1 - v2) * (px - u2) + (u2 - u1) * (py - v2)) * inv_d;
                let w1 = ((v2 - v0) * (px - u2) + (u0 - u2) * (py - v2)) * inv_d;
                let w2 = 1.0 - w0 - w1;
                if w0 < -0.02 || w1 < -0.02 || w2 < -0.02 { continue; }
                let wp = p0 * w0 + p1 * w1 + p2 * w2;
                let wn = (n0 * w0 + n1 * w1 + n2 * w2).norm();
                let mut t_vec = raw_t - wn * raw_t.dot(wn);
                if t_vec.len_sq() < 1e-8 {
                    let up = if wn.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
                    t_vec = up.cross(wn);
                }
                t_vec = t_vec.norm();
                let b_vec = wn.cross(t_vec).norm();

                // Cast inward from cage outer shell, then fallback outward
                let hit_n = bvh
                    .intersect_normal(wp + wn * cage, -wn, cage * 2.0)
                    .or_else(|| bvh.intersect_normal(wp - wn * (cage * 0.2), wn, cage * 1.4))
                    .map(|(_, hn)| hn)
                    .unwrap_or(wn);
                let tx = hit_n.dot(t_vec).clamp(-1.0, 1.0);
                let ty = hit_n.dot(b_vec).clamp(-1.0, 1.0);
                let tz = hit_n.dot(wn).clamp(0.0, 1.0);
                let idx = y * r + x;
                buf[idx * 4] = ((tx * 0.5 + 0.5) * 255.0).round() as u8;
                buf[idx * 4 + 1] = ((ty * 0.5 + 0.5) * 255.0).round() as u8;
                buf[idx * 4 + 2] = ((tz * 0.5 + 0.5) * 255.0).round() as u8;
                buf[idx * 4 + 3] = 255;
                mask[idx] = true;
            }
        }
    }
    dilate_rgba(&mut buf, &mut mask, r, 4, [128, 128, 255, 255]);
    buf
}

/// Bake Signed Curvature Map (`res x res` RGBA: 128=flat, >128=convex edge, <128=concave cavity).
pub fn bake_curvature_rgba(mesh: &Mesh, res: u32) -> Vec<u8> {
    let r = res.clamp(64, 2048) as usize;
    let vn = mesh.positions.len();
    let mut buf = vec![0u8; r * r * 4];
    let mut mask = vec![false; r * r];
    if vn == 0 || mesh.uvs.len() != vn || mesh.indices.len() < 3 {
        for px in buf.chunks_exact_mut(4) { px.copy_from_slice(&[128, 128, 128, 255]); }
        return buf;
    }
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); vn];
    for t in mesh.indices.chunks_exact(3) {
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        for (u, v) in [(a, b), (b, c), (c, a)] {
            if !adj[u].contains(&v) { adj[u].push(v); }
            if !adj[v].contains(&u) { adj[v].push(u); }
        }
    }
    let mut curv = vec![0.5f32; vn];
    for i in 0..vn {
        if adj[i].is_empty() { continue; }
        let pi = Vec3::from_arr(mesh.positions[i]);
        let ni = Vec3::from_arr(mesh.normals[i]);
        let mut avg = Vec3::ZERO;
        let mut alen = 0.0f32;
        for &j in &adj[i] {
            let pj = Vec3::from_arr(mesh.positions[j]);
            avg = avg + pj;
            alen += (pj - pi).len();
        }
        let inv = 1.0 / adj[i].len() as f32;
        let c = ((pi - avg * inv).dot(ni) / (alen * inv).max(1e-5)).clamp(-1.0, 1.0);
        curv[i] = (0.5 + c * 1.15).clamp(0.0, 1.0);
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
        let (c0, c1, c2) = (curv[i0], curv[i1], curv[i2]);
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
