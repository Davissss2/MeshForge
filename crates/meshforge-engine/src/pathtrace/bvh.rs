use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::math::{Mat4, Vec3};
use crate::mesh::Mesh;

#[derive(Clone, Copy)]
pub(super) struct Aabb {
    pub(super) mn: Vec3,
    pub(super) mx: Vec3,
}

impl Aabb {
    pub(super) fn empty() -> Self {
        Self {
            mn: Vec3::new(f32::MAX, f32::MAX, f32::MAX),
            mx: Vec3::new(f32::MIN, f32::MIN, f32::MIN),
        }
    }

    #[inline]
    pub(super) fn grow(&mut self, p: Vec3) {
        self.mn = self.mn.min(p);
        self.mx = self.mx.max(p);
    }

    #[inline]
    pub(super) fn grow_aabb(&mut self, o: Aabb) {
        self.mn = self.mn.min(o.mn);
        self.mx = self.mx.max(o.mx);
    }

    #[inline]
    fn half_area(&self) -> f32 {
        let e = self.mx - self.mn;
        e.x * e.y + e.y * e.z + e.z * e.x
    }

    #[inline]
    pub(super) fn transform(&self, wm: &Mat4) -> Aabb {
        let xs = [self.mn.x, self.mx.x];
        let ys = [self.mn.y, self.mx.y];
        let zs = [self.mn.z, self.mx.z];
        let mut out = Aabb::empty();
        for &x in &xs {
            for &y in &ys {
                for &z in &zs {
                    out.grow(wm.transform_point(Vec3::new(x, y, z)));
                }
            }
        }
        out
    }

    #[inline(always)]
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

        if tmax >= tmin.max(1e-4) && tmin < t_max {
            tmin.max(0.0)
        } else {
            f32::INFINITY
        }
    }
}

#[inline(always)]
pub(super) fn transform_dir(m: &Mat4, v: Vec3) -> Vec3 {
    Vec3::new(
        m.m[0] * v.x + m.m[4] * v.y + m.m[8] * v.z,
        m.m[1] * v.x + m.m[5] * v.y + m.m[9] * v.z,
        m.m[2] * v.x + m.m[6] * v.y + m.m[10] * v.z,
    )
}

#[inline(always)]
fn safe_inv_dir(dir: Vec3) -> Vec3 {
    Vec3::new(
        if dir.x.abs() > 1e-12 {
            1.0 / dir.x
        } else if dir.x < 0.0 {
            -1e12
        } else {
            1e12
        },
        if dir.y.abs() > 1e-12 {
            1.0 / dir.y
        } else if dir.y < 0.0 {
            -1e12
        } else {
            1e12
        },
        if dir.z.abs() > 1e-12 {
            1.0 / dir.z
        } else if dir.z < 0.0 {
            -1e12
        } else {
            1e12
        },
    )
}

// Hot 36-byte ray-triangle intersection geometry in object space (L1/L2 cache-friendly)
#[derive(Clone, Copy)]
pub(super) struct TriGeom {
    pub(super) p0: Vec3,
    pub(super) e1: Vec3,
    pub(super) e2: Vec3,
}

// Cold object-space shading attributes read ONLY on closest hit (material index lives on TlasInstance!)
#[derive(Clone, Copy)]
pub(super) struct BlasTriShade {
    pub(super) n0: Vec3,
    pub(super) n1: Vec3,
    pub(super) n2: Vec3,
    pub(super) t_obj: Vec3,
    pub(super) uv0: [f32; 2],
    pub(super) uv1: [f32; 2],
    pub(super) uv2: [f32; 2],
    pub(super) vc0: [f32; 3],
    pub(super) vc1: [f32; 3],
    pub(super) vc2: [f32; 3],
    pub(super) curv: [f32; 3],
}

pub(super) struct BuildTri {
    pub(super) geom: TriGeom,
    pub(super) shade_idx: u32,
    pub(super) centroid: Vec3,
}

// Compact 32-byte BVH node (right child is always left + 1 -> 2 nodes per 64B cache line!)
#[derive(Clone, Copy)]
pub(super) struct BvhNode {
    pub(super) bounds: Aabb,
    pub(super) first: u32, // leaf: start idx; internal: left child idx (right = left + 1)
    pub(super) count: u32, // >0 leaf count, 0 = internal node
}

/// Bottom-Level Acceleration Structure (object-space BVH shared across all instances of a mesh).
pub(super) struct Blas {
    pub(super) nodes: Vec<BvhNode>,
    pub(super) geoms: Vec<TriGeom>,
    pub(super) shades: Vec<BlasTriShade>,
}

impl Blas {
    pub(super) fn build(mut btris: Vec<BuildTri>, src_shades: Vec<BlasTriShade>) -> Self {
        let n = btris.len();
        let mut nodes = Vec::with_capacity(n.max(1));
        if n == 0 {
            return Self {
                nodes,
                geoms: Vec::new(),
                shades: Vec::new(),
            };
        }
        nodes.push(BvhNode {
            bounds: Aabb::empty(),
            first: 0,
            count: n as u32,
        });
        Self::subdivide(0, &mut nodes, &mut btris);
        let mut geoms = Vec::with_capacity(n);
        let mut shades = Vec::with_capacity(n);
        for bt in btris {
            geoms.push(bt.geom);
            shades.push(src_shades[bt.shade_idx as usize]);
        }
        Self {
            nodes,
            geoms,
            shades,
        }
    }

    pub(super) fn build_from_mesh(mesh: &Mesh) -> Self {
        let tri_cnt = mesh.indices.len() / 3;
        let mut btris = Vec::with_capacity(tri_cnt);
        let mut shades = Vec::with_capacity(tri_cnt);
        let v_len = mesh.positions.len();
        let has_nrm = mesh.normals.len() == v_len;
        let has_uv = mesh.uvs.len() == v_len;
        let has_vc = mesh.colors.len() == v_len;
        let v_curv = if v_len >= 3 && mesh.indices.len() >= 3 && has_nrm {
            let pos_v: Vec<Vec3> = mesh.positions.iter().map(|&p| Vec3::from_arr(p)).collect();
            let nrm_v: Vec<Vec3> = mesh.normals.iter().map(|&n| Vec3::from_arr(n)).collect();
            crate::render::compute_vertex_curvature(&pos_v, &nrm_v, &mesh.indices)
        } else {
            vec![0.0f32; v_len]
        };

        for t in mesh.indices.chunks_exact(3) {
            let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
            if i0 >= v_len || i1 >= v_len || i2 >= v_len {
                continue;
            }
            let p0 = Vec3::from_arr(mesh.positions[i0]);
            let p1 = Vec3::from_arr(mesh.positions[i1]);
            let p2 = Vec3::from_arr(mesh.positions[i2]);
            let e1 = p1 - p0;
            let e2 = p2 - p0;
            let (n0, n1, n2) = if has_nrm {
                (
                    Vec3::from_arr(mesh.normals[i0]),
                    Vec3::from_arr(mesh.normals[i1]),
                    Vec3::from_arr(mesh.normals[i2]),
                )
            } else {
                let fn_v = e1.cross(e2).norm();
                (fn_v, fn_v, fn_v)
            };
            let (uv0, uv1, uv2) = if has_uv {
                (mesh.uvs[i0], mesh.uvs[i1], mesh.uvs[i2])
            } else {
                ([0.0, 0.0], [1.0, 0.0], [0.0, 1.0])
            };
            let (du1, dv1) = (uv1[0] - uv0[0], uv1[1] - uv0[1]);
            let (du2, dv2) = (uv2[0] - uv0[0], uv2[1] - uv0[1]);
            let det = du1 * dv2 - du2 * dv1;
            let t_obj = if det.abs() > 1e-6 {
                ((e1 * dv2 - e2 * dv1) * (1.0 / det)).norm()
            } else {
                let up = if n0.y.abs() < 0.95 {
                    Vec3::new(0.0, 1.0, 0.0)
                } else {
                    Vec3::new(1.0, 0.0, 0.0)
                };
                up.cross(n0).norm()
            };
            let (vc0, vc1, vc2) = if has_vc {
                let c0 = mesh.colors[i0];
                let c1 = mesh.colors[i1];
                let c2 = mesh.colors[i2];
                ([c0[0], c0[1], c0[2]], [c1[0], c1[1], c1[2]], [c2[0], c2[1], c2[2]])
            } else {
                ([1.0; 3], [1.0; 3], [1.0; 3])
            };
            let s_idx = shades.len() as u32;
            shades.push(BlasTriShade {
                n0,
                n1,
                n2,
                t_obj,
                uv0,
                uv1,
                uv2,
                vc0,
                vc1,
                vc2,
                curv: [
                    v_curv.get(i0).copied().unwrap_or(0.0),
                    v_curv.get(i1).copied().unwrap_or(0.0),
                    v_curv.get(i2).copied().unwrap_or(0.0),
                ],
            });
            btris.push(BuildTri {
                geom: TriGeom { p0, e1, e2 },
                shade_idx: s_idx,
                centroid: (p0 + p1 + p2) * (1.0 / 3.0),
            });
        }
        Self::build(btris, shades)
    }

    #[inline]
    pub(super) fn bounds(&self) -> Aabb {
        self.nodes.first().map(|n| n.bounds).unwrap_or_else(Aabb::empty)
    }

    #[inline]
    pub(super) fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    fn compute_bounds(tris: &[BuildTri], start: usize, count: usize) -> Aabb {
        let mut bb = Aabb::empty();
        for t in &tris[start..start + count] {
            bb.grow(t.geom.p0);
            bb.grow(t.geom.p0 + t.geom.e1);
            bb.grow(t.geom.p0 + t.geom.e2);
        }
        bb
    }

    fn subdivide(node_idx: usize, nodes: &mut Vec<BvhNode>, tris: &mut [BuildTri]) {
        let start = nodes[node_idx].first as usize;
        let count = nodes[node_idx].count as usize;
        let bounds = Self::compute_bounds(tris, start, count);
        nodes[node_idx].bounds = bounds;
        if count <= 4 {
            return;
        }

        // 8-bin centroid Surface Area Heuristic (SAH) split across all 3 axes
        let mut cbounds = Aabb::empty();
        for t in &tris[start..start + count] {
            cbounds.grow(t.centroid);
        }
        const BINS: usize = 8;
        let mut best_cost = f32::INFINITY;
        let mut best_axis = 0usize;
        let mut best_split = 0.0f32;
        let cext = cbounds.mx - cbounds.mn;

        for axis in 0..3 {
            let (cmin, span) = match axis {
                0 => (cbounds.mn.x, cext.x),
                1 => (cbounds.mn.y, cext.y),
                _ => (cbounds.mn.z, cext.z),
            };
            if span < 1e-6 {
                continue;
            }
            let scale = BINS as f32 / span;
            let mut bin_bb = [Aabb::empty(); BINS];
            let mut bin_cnt = [0u32; BINS];
            for t in &tris[start..start + count] {
                let c = match axis {
                    0 => t.centroid.x,
                    1 => t.centroid.y,
                    _ => t.centroid.z,
                };
                let b = (((c - cmin) * scale) as usize).min(BINS - 1);
                bin_cnt[b] += 1;
                bin_bb[b].grow(t.geom.p0);
                bin_bb[b].grow(t.geom.p0 + t.geom.e1);
                bin_bb[b].grow(t.geom.p0 + t.geom.e2);
            }
            let mut left_area = [0.0f32; BINS - 1];
            let mut left_cnt = [0u32; BINS - 1];
            let mut lbb = Aabb::empty();
            let mut lc = 0u32;
            for i in 0..(BINS - 1) {
                if bin_cnt[i] > 0 {
                    lbb.grow_aabb(bin_bb[i]);
                    lc += bin_cnt[i];
                }
                left_area[i] = if lc > 0 { lbb.half_area() } else { 0.0 };
                left_cnt[i] = lc;
            }
            let mut rbb = Aabb::empty();
            let mut rc = 0u32;
            for i in (1..BINS).rev() {
                if bin_cnt[i] > 0 {
                    rbb.grow_aabb(bin_bb[i]);
                    rc += bin_cnt[i];
                }
                let lc_i = left_cnt[i - 1];
                if lc_i > 0 && rc > 0 {
                    let cost = left_area[i - 1] * lc_i as f32 + rbb.half_area() * rc as f32;
                    if cost < best_cost {
                        best_cost = cost;
                        best_axis = axis;
                        best_split = cmin + (i as f32 / BINS as f32) * span;
                    }
                }
            }
        }

        let left_cnt = if best_cost.is_finite() {
            let mut i = start;
            let mut j = start + count - 1;
            while i <= j {
                let c = match best_axis {
                    0 => tris[i].centroid.x,
                    1 => tris[i].centroid.y,
                    _ => tris[i].centroid.z,
                };
                if c < best_split {
                    i += 1;
                } else {
                    tris.swap(i, j);
                    if j == 0 {
                        break;
                    }
                    j -= 1;
                }
            }
            if i == start || i == start + count {
                count / 2
            } else {
                i - start
            }
        } else {
            let ext = bounds.mx - bounds.mn;
            let axis = if ext.x >= ext.y && ext.x >= ext.z {
                0
            } else if ext.y >= ext.z {
                1
            } else {
                2
            };
            let mid = count / 2;
            tris[start..start + count].select_nth_unstable_by(mid, |a, b| {
                let ca = match axis {
                    0 => a.centroid.x,
                    1 => a.centroid.y,
                    _ => a.centroid.z,
                };
                let cb = match axis {
                    0 => b.centroid.x,
                    1 => b.centroid.y,
                    _ => b.centroid.z,
                };
                ca.total_cmp(&cb)
            });
            mid
        };

        let li = nodes.len() as u32;
        nodes.push(BvhNode {
            bounds: Aabb::empty(),
            first: start as u32,
            count: left_cnt as u32,
        });
        nodes.push(BvhNode {
            bounds: Aabb::empty(),
            first: (start + left_cnt) as u32,
            count: (count - left_cnt) as u32,
        });
        nodes[node_idx].first = li;
        nodes[node_idx].count = 0;
        Self::subdivide(li as usize, nodes, tris);
        Self::subdivide(li as usize + 1, nodes, tris);
    }

    #[inline(always)]
    fn intersect(&self, orig: Vec3, dir: Vec3, mut t_max: f32, cull_backface: i8) -> Option<(f32, usize, f32, f32)> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv_dir = safe_inv_dir(dir);
        let root_t = self.nodes[0].bounds.hit_t(orig, inv_dir, t_max);
        if root_t >= t_max {
            return None;
        }
        let mut stack = [(0usize, 0.0f32); 128];
        let mut sp = 1usize;
        stack[0] = (0, root_t);
        let mut best: Option<(f32, usize, f32, f32)> = None;

        while sp > 0 {
            sp -= 1;
            let (idx, node_t) = stack[sp];
            if node_t >= t_max {
                continue;
            }
            let node = &self.nodes[idx];
            if node.count > 0 {
                let s = node.first as usize;
                let e = s + node.count as usize;
                for ti in s..e {
                    let tr = &self.geoms[ti];
                    let pvec = dir.cross(tr.e2);
                    let det = tr.e1.dot(pvec);
                    if cull_backface > 0 {
                        if det <= 1e-9 { continue; }
                    } else if cull_backface < 0 {
                        if det >= -1e-9 { continue; }
                    } else if det.abs() < 1e-9 {
                        continue;
                    }
                    let inv_det = 1.0 / det;
                    let tvec = orig - tr.p0;
                    let u = tvec.dot(pvec) * inv_det;
                    if u < 0.0 || u > 1.0 {
                        continue;
                    }
                    let qvec = tvec.cross(tr.e1);
                    let v = dir.dot(qvec) * inv_det;
                    if v < 0.0 || u + v > 1.0 {
                        continue;
                    }
                    let t = tr.e2.dot(qvec) * inv_det;
                    if t > 1e-4 && t < t_max {
                        t_max = t;
                        best = Some((t, ti, u, v));
                    }
                }
            } else {
                let l = node.first as usize;
                let r = l + 1;
                let tl = self.nodes[l].bounds.hit_t(orig, inv_dir, t_max);
                let tr = self.nodes[r].bounds.hit_t(orig, inv_dir, t_max);
                if tl < t_max && tr < t_max {
                    if tl < tr {
                        if sp < 126 {
                            stack[sp] = (r, tr);
                            stack[sp + 1] = (l, tl);
                            sp += 2;
                        }
                    } else if sp < 126 {
                        stack[sp] = (l, tl);
                        stack[sp + 1] = (r, tr);
                        sp += 2;
                    }
                } else if tl < t_max && sp < 127 {
                    stack[sp] = (l, tl);
                    sp += 1;
                } else if tr < t_max && sp < 127 {
                    stack[sp] = (r, tr);
                    sp += 1;
                }
            }
        }
        best
    }

    #[inline(always)]
    fn occluded_opaque(&self, orig: Vec3, dir: Vec3, t_max: f32) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let inv_dir = safe_inv_dir(dir);
        if self.nodes[0].bounds.hit_t(orig, inv_dir, t_max) >= t_max {
            return false;
        }
        let mut stack = [0usize; 128];
        let mut sp = 1usize;
        stack[0] = 0;
        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp]];
            if node.count > 0 {
                let s = node.first as usize;
                let e = s + node.count as usize;
                for ti in s..e {
                    let tr = &self.geoms[ti];
                    let pvec = dir.cross(tr.e2);
                    let det = tr.e1.dot(pvec);
                    if det.abs() < 1e-9 {
                        continue;
                    }
                    let inv_det = 1.0 / det;
                    let tvec = orig - tr.p0;
                    let u = tvec.dot(pvec) * inv_det;
                    if u < 0.0 || u > 1.0 {
                        continue;
                    }
                    let qvec = tvec.cross(tr.e1);
                    let v = dir.dot(qvec) * inv_det;
                    if v < 0.0 || u + v > 1.0 {
                        continue;
                    }
                    let t = tr.e2.dot(qvec) * inv_det;
                    if t > 1e-4 && t < t_max {
                        return true;
                    }
                }
            } else {
                let l = node.first as usize;
                let r = l + 1;
                let tl = self.nodes[l].bounds.hit_t(orig, inv_dir, t_max);
                let tr = self.nodes[r].bounds.hit_t(orig, inv_dir, t_max);
                if tl < t_max && tr < t_max {
                    if tl < tr {
                        if sp < 126 {
                            stack[sp] = r;
                            stack[sp + 1] = l;
                            sp += 2;
                        }
                    } else if sp < 126 {
                        stack[sp] = l;
                        stack[sp + 1] = r;
                        sp += 2;
                    }
                } else if tl < t_max && sp < 127 {
                    stack[sp] = l;
                    sp += 1;
                } else if tr < t_max && sp < 127 {
                    stack[sp] = r;
                    sp += 1;
                }
            }
        }
        false
    }

    #[inline(always)]
    fn occluded_alpha_tested(
        &self,
        orig: Vec3,
        dir: Vec3,
        t_max: f32,
        tm: &crate::textures::TextureMaps,
        uv_scale: [f32; 2],
        alpha_thr: u8,
    ) -> bool {
        if self.nodes.is_empty() || tm.width == 0 || tm.height == 0 {
            return false;
        }
        let inv_dir = safe_inv_dir(dir);
        if self.nodes[0].bounds.hit_t(orig, inv_dir, t_max) >= t_max {
            return false;
        }
        let mut stack = [0usize; 128];
        let mut sp = 1usize;
        stack[0] = 0;
        let tw = tm.width as f32;
        let th = tm.height as f32;
        let w_max = tm.width - 1;
        let h_max = tm.height - 1;
        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp]];
            if node.count > 0 {
                let s = node.first as usize;
                let e = s + node.count as usize;
                for ti in s..e {
                    let tr = &self.geoms[ti];
                    let pvec = dir.cross(tr.e2);
                    let det = tr.e1.dot(pvec);
                    if det.abs() < 1e-9 {
                        continue;
                    }
                    let inv_det = 1.0 / det;
                    let tvec = orig - tr.p0;
                    let u = tvec.dot(pvec) * inv_det;
                    if u < 0.0 || u > 1.0 {
                        continue;
                    }
                    let qvec = tvec.cross(tr.e1);
                    let v = dir.dot(qvec) * inv_det;
                    if v < 0.0 || u + v > 1.0 {
                        continue;
                    }
                    let t = tr.e2.dot(qvec) * inv_det;
                    if t > 1e-4 && t < t_max {
                        let sh = &self.shades[ti];
                        let w = 1.0 - u - v;
                        let uu = (sh.uv0[0] * w + sh.uv1[0] * u + sh.uv2[0] * v) * uv_scale[0];
                        let vv = (sh.uv0[1] * w + sh.uv1[1] * u + sh.uv2[1] * v) * uv_scale[1];
                        let fu = (uu - uu.floor()) * tw;
                        let fv = (1.0 - vv - (1.0 - vv).floor()) * th;
                        let tx = (fu as u32).min(w_max) as usize;
                        let ty = (fv as u32).min(h_max) as usize;
                        let a = tm.albedo[(ty * tm.width as usize + tx) * 4 + 3];
                        if a >= alpha_thr {
                            return true;
                        }
                    }
                }
            } else {
                let l = node.first as usize;
                let r = l + 1;
                let tl = self.nodes[l].bounds.hit_t(orig, inv_dir, t_max);
                let tr = self.nodes[r].bounds.hit_t(orig, inv_dir, t_max);
                if tl < t_max && tr < t_max {
                    if tl < tr {
                        if sp < 126 {
                            stack[sp] = r;
                            stack[sp + 1] = l;
                            sp += 2;
                        }
                    } else if sp < 126 {
                        stack[sp] = l;
                        stack[sp + 1] = r;
                        sp += 2;
                    }
                } else if tl < t_max && sp < 127 {
                    stack[sp] = l;
                    sp += 1;
                } else if tr < t_max && sp < 127 {
                    stack[sp] = r;
                    sp += 1;
                }
            }
        }
        false
    }
}

#[derive(Clone, Copy, Eq, PartialEq, Hash)]
struct BlasCacheKey {
    h1: u64,
    h2: u64,
    pos_len: usize,
    idx_len: usize,
    col_len: usize,
}

impl BlasCacheKey {
    #[inline]
    fn mix(h: &mut u64, v: u64) {
        *h ^= v;
        *h = h.wrapping_mul(0x1000_0000_01b3);
    }

    #[inline]
    fn f32_bits(x: f32) -> u64 {
        (if x == 0.0 { 0u32 } else { x.to_bits() }) as u64
    }

    fn from_mesh(mesh: &Mesh) -> Self {
        let mut h1 = 0xcbf2_9ce4_8422_2325u64;
        let mut h2 = 0x9e37_79b9_7f4a_7c15u64;
        Self::mix(&mut h1, mesh.positions.len() as u64);
        Self::mix(&mut h1, mesh.indices.len() as u64);
        Self::mix(&mut h2, mesh.normals.len() as u64);
        Self::mix(&mut h2, mesh.uvs.len() as u64);
        Self::mix(&mut h2, mesh.colors.len() as u64);

        for p in &mesh.positions {
            let v = Self::f32_bits(p[0])
                ^ Self::f32_bits(p[1]).rotate_left(21)
                ^ Self::f32_bits(p[2]).rotate_left(42);
            Self::mix(&mut h1, v);
            h2 = h2.wrapping_add(v).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        }
        for &i in &mesh.indices {
            Self::mix(&mut h1, i as u64);
        }
        for n in &mesh.normals {
            let v = Self::f32_bits(n[0])
                ^ Self::f32_bits(n[1]).rotate_left(17)
                ^ Self::f32_bits(n[2]).rotate_left(35);
            Self::mix(&mut h2, v);
        }
        for uv in &mesh.uvs {
            let v = Self::f32_bits(uv[0]) ^ Self::f32_bits(uv[1]).rotate_left(32);
            Self::mix(&mut h2, v);
        }
        for c in &mesh.colors {
            let v = Self::f32_bits(c[0])
                ^ Self::f32_bits(c[1]).rotate_left(16)
                ^ Self::f32_bits(c[2]).rotate_left(32);
            Self::mix(&mut h1, v);
        }
        Self {
            h1,
            h2,
            pos_len: mesh.positions.len(),
            idx_len: mesh.indices.len(),
            col_len: mesh.colors.len(),
        }
    }
}

struct BlasLruCache {
    map: HashMap<BlasCacheKey, (Arc<Blas>, u64)>,
    total_tris: usize,
    max_tris: usize,
    tick: u64,
}

impl BlasLruCache {
    fn new() -> Self {
        let max_tris = std::env::var("MESHFORGE_BLAS_MAX_TRIS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(400_000)
            .clamp(50_000, 3_000_000);
        Self {
            map: HashMap::with_capacity(32),
            total_tris: 0,
            max_tris,
            tick: 0,
        }
    }

    fn get(&mut self, key: &BlasCacheKey) -> Option<Arc<Blas>> {
        self.tick = self.tick.wrapping_add(1);
        let t = self.tick;
        self.map.get_mut(key).map(|(b, last)| {
            *last = t;
            Arc::clone(b)
        })
    }

    fn insert(&mut self, key: BlasCacheKey, blas: Arc<Blas>) {
        const MAX_ENTRIES: usize = 32;
        let max_tris = self.max_tris;
        let tris = blas.geoms.len();
        if tris > max_tris {
            return;
        }
        self.tick = self.tick.wrapping_add(1);
        let t = self.tick;
        if let Some((old, _)) = self.map.insert(key, (blas, t)) {
            self.total_tris = self.total_tris.saturating_sub(old.geoms.len());
        }
        self.total_tris += tris;
        if self.map.len() > MAX_ENTRIES || self.total_tris > max_tris {
            let mut order: Vec<(u64, BlasCacheKey)> = self
                .map
                .iter()
                .map(|(&k, (_, ts))| (*ts, k))
                .collect();
            order.sort_unstable_by_key(|(ts, _)| *ts);
            for (_, k) in order {
                if self.map.len() <= MAX_ENTRIES - 6 && self.total_tris <= max_tris * 3 / 4 {
                    break;
                }
                if let Some((removed, _)) = self.map.remove(&k) {
                    self.total_tris = self.total_tris.saturating_sub(removed.geoms.len());
                }
            }
        }
    }
}

/// Fast 2-level BLAS cache: O(1) `Arc::as_ptr` hit within a frame + bounded global geometry-hash LRU across renders.
pub(super) fn get_or_build_blas(
    mesh: &Arc<Mesh>,
    frame_cache: &mut HashMap<usize, Arc<Blas>>,
) -> Arc<Blas> {
    let ptr_key = Arc::as_ptr(mesh) as usize;
    if let Some(existing) = frame_cache.get(&ptr_key) {
        return Arc::clone(existing);
    }

    static GLOBAL_BLAS: OnceLock<Mutex<BlasLruCache>> = OnceLock::new();
    let cache = GLOBAL_BLAS.get_or_init(|| Mutex::new(BlasLruCache::new()));
    let geom_key = BlasCacheKey::from_mesh(mesh);

    if let Ok(mut guard) = cache.lock() {
        if let Some(hit) = guard.get(&geom_key) {
            frame_cache.insert(ptr_key, Arc::clone(&hit));
            return hit;
        }
    }

    let built = Arc::new(Blas::build_from_mesh(mesh));
    if let Ok(mut guard) = cache.lock() {
        guard.insert(geom_key, Arc::clone(&built));
    }
    frame_cache.insert(ptr_key, Arc::clone(&built));
    built
}

pub(super) struct TlasInstance {
    pub(super) blas: Arc<Blas>,
    pub(super) wm: Mat4,
    pub(super) inv_wm: Mat4,
    pub(super) normal_mat: [f32; 9],
    pub(super) world_bounds: Aabb,
    pub(super) centroid: Vec3,
    pub(super) mat_idx: usize,
    pub(super) cull_backface: i8, // 0=double-sided, 1=keep det>0 (inverted hull), -1=keep det<0 (mirrored hull)
}

#[derive(Clone, Copy)]
pub(super) struct TlasHit {
    pub(super) t: f32,
    pub(super) inst_idx: u32,
    pub(super) tri_idx: u32,
    pub(super) u: f32,
    pub(super) v: f32,
}

/// Top-Level Acceleration Structure over transformed `Arc<Blas>` instances.
pub(super) struct Tlas {
    pub(super) nodes: Vec<BvhNode>,
    pub(super) instances: Vec<TlasInstance>,
}

impl Tlas {
    pub(super) fn build(mut instances: Vec<TlasInstance>) -> Self {
        let n = instances.len();
        let mut nodes = Vec::with_capacity(n.max(1) * 2);
        if n == 0 {
            return Self { nodes, instances };
        }
        nodes.push(BvhNode {
            bounds: Aabb::empty(),
            first: 0,
            count: n as u32,
        });
        Self::subdivide(0, &mut nodes, &mut instances);
        Self { nodes, instances }
    }

    #[inline]
    pub(super) fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    fn compute_bounds(insts: &[TlasInstance], start: usize, count: usize) -> Aabb {
        let mut bb = Aabb::empty();
        for inst in &insts[start..start + count] {
            bb.grow_aabb(inst.world_bounds);
        }
        bb
    }

    fn subdivide(node_idx: usize, nodes: &mut Vec<BvhNode>, insts: &mut [TlasInstance]) {
        let start = nodes[node_idx].first as usize;
        let count = nodes[node_idx].count as usize;
        let bounds = Self::compute_bounds(insts, start, count);
        nodes[node_idx].bounds = bounds;
        if count <= 2 {
            return;
        }

        let mut cbounds = Aabb::empty();
        for inst in &insts[start..start + count] {
            cbounds.grow(inst.centroid);
        }
        const BINS: usize = 8;
        let mut best_cost = f32::INFINITY;
        let mut best_axis = 0usize;
        let mut best_split = 0.0f32;
        let cext = cbounds.mx - cbounds.mn;

        for axis in 0..3 {
            let (cmin, span) = match axis {
                0 => (cbounds.mn.x, cext.x),
                1 => (cbounds.mn.y, cext.y),
                _ => (cbounds.mn.z, cext.z),
            };
            if span < 1e-6 {
                continue;
            }
            let scale = BINS as f32 / span;
            let mut bin_bb = [Aabb::empty(); BINS];
            let mut bin_cnt = [0u32; BINS];
            for inst in &insts[start..start + count] {
                let c = match axis {
                    0 => inst.centroid.x,
                    1 => inst.centroid.y,
                    _ => inst.centroid.z,
                };
                let b = (((c - cmin) * scale) as usize).min(BINS - 1);
                bin_cnt[b] += 1;
                bin_bb[b].grow_aabb(inst.world_bounds);
            }
            let mut left_area = [0.0f32; BINS - 1];
            let mut left_cnt = [0u32; BINS - 1];
            let mut lbb = Aabb::empty();
            let mut lc = 0u32;
            for i in 0..(BINS - 1) {
                if bin_cnt[i] > 0 {
                    lbb.grow_aabb(bin_bb[i]);
                    lc += bin_cnt[i];
                }
                left_area[i] = if lc > 0 { lbb.half_area() } else { 0.0 };
                left_cnt[i] = lc;
            }
            let mut rbb = Aabb::empty();
            let mut rc = 0u32;
            for i in (1..BINS).rev() {
                if bin_cnt[i] > 0 {
                    rbb.grow_aabb(bin_bb[i]);
                    rc += bin_cnt[i];
                }
                let lc_i = left_cnt[i - 1];
                if lc_i > 0 && rc > 0 {
                    let cost = left_area[i - 1] * lc_i as f32 + rbb.half_area() * rc as f32;
                    if cost < best_cost {
                        best_cost = cost;
                        best_axis = axis;
                        best_split = cmin + (i as f32 / BINS as f32) * span;
                    }
                }
            }
        }

        let left_cnt = if best_cost.is_finite() {
            let mut i = start;
            let mut j = start + count - 1;
            while i <= j {
                let c = match best_axis {
                    0 => insts[i].centroid.x,
                    1 => insts[i].centroid.y,
                    _ => insts[i].centroid.z,
                };
                if c < best_split {
                    i += 1;
                } else {
                    insts.swap(i, j);
                    if j == 0 {
                        break;
                    }
                    j -= 1;
                }
            }
            if i == start || i == start + count {
                count / 2
            } else {
                i - start
            }
        } else {
            let ext = bounds.mx - bounds.mn;
            let axis = if ext.x >= ext.y && ext.x >= ext.z {
                0
            } else if ext.y >= ext.z {
                1
            } else {
                2
            };
            let mid = count / 2;
            insts[start..start + count].select_nth_unstable_by(mid, |a, b| {
                let ca = match axis {
                    0 => a.centroid.x,
                    1 => a.centroid.y,
                    _ => a.centroid.z,
                };
                let cb = match axis {
                    0 => b.centroid.x,
                    1 => b.centroid.y,
                    _ => b.centroid.z,
                };
                ca.total_cmp(&cb)
            });
            mid
        };

        let li = nodes.len() as u32;
        nodes.push(BvhNode {
            bounds: Aabb::empty(),
            first: start as u32,
            count: left_cnt as u32,
        });
        nodes.push(BvhNode {
            bounds: Aabb::empty(),
            first: (start + left_cnt) as u32,
            count: (count - left_cnt) as u32,
        });
        nodes[node_idx].first = li;
        nodes[node_idx].count = 0;
        Self::subdivide(li as usize, nodes, insts);
        Self::subdivide(li as usize + 1, nodes, insts);
    }

    #[inline(always)]
    pub(super) fn intersect(&self, orig: Vec3, dir: Vec3, mut t_max: f32, primary_ray: bool) -> Option<TlasHit> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv_dir = safe_inv_dir(dir);
        let root_t = self.nodes[0].bounds.hit_t(orig, inv_dir, t_max);
        if root_t >= t_max {
            return None;
        }
        let mut stack = [(0usize, 0.0f32); 64];
        let mut sp = 1usize;
        stack[0] = (0, root_t);
        let mut best: Option<TlasHit> = None;

        while sp > 0 {
            sp -= 1;
            let (idx, node_t) = stack[sp];
            if node_t >= t_max {
                continue;
            }
            let node = &self.nodes[idx];
            if node.count > 0 {
                let s = node.first as usize;
                let e = s + node.count as usize;
                for ii in s..e {
                    let inst = &self.instances[ii];
                    if !primary_ray && inst.cull_backface != 0 {
                        continue;
                    }
                    if inst.world_bounds.hit_t(orig, inv_dir, t_max) >= t_max {
                        continue;
                    }
                    let ro_obj = inst.inv_wm.transform_point(orig);
                    let rd_obj = transform_dir(&inst.inv_wm, dir);
                    if let Some((t, ti, u, v)) = inst.blas.intersect(ro_obj, rd_obj, t_max, inst.cull_backface) {
                        t_max = t;
                        best = Some(TlasHit {
                            t,
                            inst_idx: ii as u32,
                            tri_idx: ti as u32,
                            u,
                            v,
                        });
                    }
                }
            } else {
                let l = node.first as usize;
                let r = l + 1;
                let tl = self.nodes[l].bounds.hit_t(orig, inv_dir, t_max);
                let tr = self.nodes[r].bounds.hit_t(orig, inv_dir, t_max);
                if tl < t_max && tr < t_max {
                    if tl < tr {
                        if sp < 62 {
                            stack[sp] = (r, tr);
                            stack[sp + 1] = (l, tl);
                            sp += 2;
                        }
                    } else if sp < 62 {
                        stack[sp] = (l, tl);
                        stack[sp + 1] = (r, tr);
                        sp += 2;
                    }
                } else if tl < t_max && sp < 63 {
                    stack[sp] = (l, tl);
                    sp += 1;
                } else if tr < t_max && sp < 63 {
                    stack[sp] = (r, tr);
                    sp += 1;
                }
            }
        }
        best
    }

    #[inline(always)]
    pub(super) fn occluded_opaque(&self, orig: Vec3, dir: Vec3, t_max: f32) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let inv_dir = safe_inv_dir(dir);
        if self.nodes[0].bounds.hit_t(orig, inv_dir, t_max) >= t_max {
            return false;
        }
        let mut stack = [0usize; 64];
        let mut sp = 1usize;
        stack[0] = 0;
        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp]];
            if node.count > 0 {
                let s = node.first as usize;
                let e = s + node.count as usize;
                for ii in s..e {
                    let inst = &self.instances[ii];
                    if inst.cull_backface != 0 || inst.world_bounds.hit_t(orig, inv_dir, t_max) >= t_max {
                        continue;
                    }
                    let ro_obj = inst.inv_wm.transform_point(orig);
                    let rd_obj = transform_dir(&inst.inv_wm, dir);
                    if inst.blas.occluded_opaque(ro_obj, rd_obj, t_max) {
                        return true;
                    }
                }
            } else {
                let l = node.first as usize;
                let r = l + 1;
                let tl = self.nodes[l].bounds.hit_t(orig, inv_dir, t_max);
                let tr = self.nodes[r].bounds.hit_t(orig, inv_dir, t_max);
                if tl < t_max && tr < t_max {
                    if tl < tr {
                        if sp < 62 {
                            stack[sp] = r;
                            stack[sp + 1] = l;
                            sp += 2;
                        }
                    } else if sp < 62 {
                        stack[sp] = l;
                        stack[sp + 1] = r;
                        sp += 2;
                    }
                } else if tl < t_max && sp < 63 {
                    stack[sp] = l;
                    sp += 1;
                } else if tr < t_max && sp < 63 {
                    stack[sp] = r;
                    sp += 1;
                }
            }
        }
        false
    }

    #[inline]
    pub(super) fn occluded_alpha_aware(
        &self,
        orig: Vec3,
        dir: Vec3,
        t_max: f32,
        is_transparent: &[bool],
        mats: &[super::PtMat],
    ) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let inv_dir = safe_inv_dir(dir);
        if self.nodes[0].bounds.hit_t(orig, inv_dir, t_max) >= t_max {
            return false;
        }
        let mut stack = [0usize; 64];
        let mut sp = 1usize;
        stack[0] = 0;
        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp]];
            if node.count > 0 {
                let s = node.first as usize;
                let e = s + node.count as usize;
                for ii in s..e {
                    let inst = &self.instances[ii];
                    if inst.cull_backface != 0 {
                        continue;
                    }
                    let mat_opt = mats.get(inst.mat_idx);
                    let alpha_cut = mat_opt.map(|m| m.alpha_test).unwrap_or(0.0);
                    let is_alpha_tested = alpha_cut > 0.005 && mat_opt.and_then(|m| m.tex.as_ref()).is_some();
                    if !is_alpha_tested && is_transparent.get(inst.mat_idx).copied().unwrap_or(false) {
                        continue;
                    }
                    if inst.world_bounds.hit_t(orig, inv_dir, t_max) >= t_max {
                        continue;
                    }
                    let ro_obj = inst.inv_wm.transform_point(orig);
                    let rd_obj = transform_dir(&inst.inv_wm, dir);
                    if is_alpha_tested {
                        let m = mat_opt.unwrap();
                        if let Some(ref tm) = m.tex {
                            let thr = (alpha_cut * 255.0).round().clamp(1.0, 254.0) as u8;
                            if inst.blas.occluded_alpha_tested(ro_obj, rd_obj, t_max, tm, m.uv_scale, thr) {
                                return true;
                            }
                        }
                    } else if inst.blas.occluded_opaque(ro_obj, rd_obj, t_max) {
                        return true;
                    }
                }
            } else {
                let l = node.first as usize;
                let r = l + 1;
                let tl = self.nodes[l].bounds.hit_t(orig, inv_dir, t_max);
                let tr = self.nodes[r].bounds.hit_t(orig, inv_dir, t_max);
                if tl < t_max && tr < t_max {
                    if tl < tr {
                        if sp < 62 {
                            stack[sp] = r;
                            stack[sp + 1] = l;
                            sp += 2;
                        }
                    } else if sp < 62 {
                        stack[sp] = l;
                        stack[sp + 1] = r;
                        sp += 2;
                    }
                } else if tl < t_max && sp < 63 {
                    stack[sp] = l;
                    sp += 1;
                } else if tr < t_max && sp < 63 {
                    stack[sp] = r;
                    sp += 1;
                }
            }
        }
        false
    }
}
