use crate::math::Vec3;

#[derive(Clone, Copy)]
pub(super) struct Aabb {
    pub(super) mn: Vec3,
    pub(super) mx: Vec3,
}

impl Aabb {
    fn empty() -> Self {
        Self { mn: Vec3::new(f32::MAX, f32::MAX, f32::MAX), mx: Vec3::new(f32::MIN, f32::MIN, f32::MIN) }
    }
    fn grow(&mut self, p: Vec3) {
        self.mn = self.mn.min(p);
        self.mx = self.mx.max(p);
    }
    #[inline]
    fn grow_aabb(&mut self, o: Aabb) {
        self.mn = self.mn.min(o.mn);
        self.mx = self.mx.max(o.mx);
    }
    #[inline]
    fn half_area(&self) -> f32 {
        let e = self.mx - self.mn;
        e.x * e.y + e.y * e.z + e.z * e.x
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

        if tmax >= tmin.max(1e-4) && tmin < t_max { tmin.max(0.0) } else { f32::INFINITY }
    }
}

// Hot 36-byte ray-triangle intersection geometry (4x smaller than monolithic PtTri -> L1/L2 cache win!)
#[derive(Clone, Copy)]
pub(super) struct TriGeom {
    pub(super) p0: Vec3,
    pub(super) e1: Vec3,
    pub(super) e2: Vec3,
}

// Cold shading attributes read ONLY on closest hit
pub(super) struct TriShade {
    pub(super) n0: Vec3,
    pub(super) n1: Vec3,
    pub(super) n2: Vec3,
    pub(super) wt: Vec3,
    pub(super) uv0: [f32; 2],
    pub(super) uv1: [f32; 2],
    pub(super) uv2: [f32; 2],
    pub(super) vc0: [f32; 3],
    pub(super) vc1: [f32; 3],
    pub(super) vc2: [f32; 3],
    pub(super) mat_idx: usize,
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
    pub(super) first: u32, // leaf: start tri idx; internal: left child idx (right = left + 1)
    pub(super) count: u32, // >0 leaf tri count, 0 = internal node
}

pub(super) struct Bvh {
    pub(super) nodes: Vec<BvhNode>,
    pub(super) geoms: Vec<TriGeom>,
    pub(super) shades: Vec<TriShade>,
    pub(super) shade_idx: Vec<u32>,
}

impl Bvh {
    pub(super) fn build(mut btris: Vec<BuildTri>, shades: Vec<TriShade>) -> Self {
        let n = btris.len();
        let mut nodes = Vec::with_capacity(n.max(1));
        if n == 0 {
            return Self { nodes, geoms: Vec::new(), shades, shade_idx: Vec::new() };
        }
        nodes.push(BvhNode { bounds: Aabb::empty(), first: 0, count: n as u32 });
        Self::subdivide(0, &mut nodes, &mut btris);
        let mut geoms = Vec::with_capacity(n);
        let mut shade_idx = Vec::with_capacity(n);
        for bt in btris {
            geoms.push(bt.geom);
            shade_idx.push(bt.shade_idx);
        }
        Self { nodes, geoms, shades, shade_idx }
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
        if count <= 4 { return; }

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
            if span < 1e-6 { continue; }
            let scale = BINS as f32 / span;
            let mut bin_bb = [Aabb::empty(); BINS];
            let mut bin_cnt = [0u32; BINS];
            for t in &tris[start..start + count] {
                let c = match axis { 0 => t.centroid.x, 1 => t.centroid.y, _ => t.centroid.z };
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
                if bin_cnt[i] > 0 { lbb.grow_aabb(bin_bb[i]); lc += bin_cnt[i]; }
                left_area[i] = if lc > 0 { lbb.half_area() } else { 0.0 };
                left_cnt[i] = lc;
            }
            let mut rbb = Aabb::empty();
            let mut rc = 0u32;
            for i in (1..BINS).rev() {
                if bin_cnt[i] > 0 { rbb.grow_aabb(bin_bb[i]); rc += bin_cnt[i]; }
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
                let c = match best_axis { 0 => tris[i].centroid.x, 1 => tris[i].centroid.y, _ => tris[i].centroid.z };
                if c < best_split { i += 1; }
                else { tris.swap(i, j); if j == 0 { break; } j -= 1; }
            }
            if i == start || i == start + count { count / 2 } else { i - start }
        } else {
            let ext = bounds.mx - bounds.mn;
            let axis = if ext.x >= ext.y && ext.x >= ext.z { 0 } else if ext.y >= ext.z { 1 } else { 2 };
            let mid = count / 2;
            tris[start..start + count].select_nth_unstable_by(mid, |a, b| {
                let ca = match axis { 0 => a.centroid.x, 1 => a.centroid.y, _ => a.centroid.z };
                let cb = match axis { 0 => b.centroid.x, 1 => b.centroid.y, _ => b.centroid.z };
                ca.total_cmp(&cb)
            });
            mid
        };

        let li = nodes.len() as u32;
        nodes.push(BvhNode { bounds: Aabb::empty(), first: start as u32, count: left_cnt as u32 });
        nodes.push(BvhNode { bounds: Aabb::empty(), first: (start + left_cnt) as u32, count: (count - left_cnt) as u32 });
        nodes[node_idx].first = li;
        nodes[node_idx].count = 0;
        Self::subdivide(li as usize, nodes, tris);
        Self::subdivide(li as usize + 1, nodes, tris);
    }

    #[inline(always)]
    pub(super) fn intersect(&self, orig: Vec3, dir: Vec3, mut t_max: f32) -> Option<(f32, usize, f32, f32)> {
        if self.nodes.is_empty() { return None; }
        let inv_dir = Vec3::new(
            if dir.x.abs() > 1e-8 { 1.0 / dir.x } else { 1e8 },
            if dir.y.abs() > 1e-8 { 1.0 / dir.y } else { 1e8 },
            if dir.z.abs() > 1e-8 { 1.0 / dir.z } else { 1e8 },
        );
        let root_t = self.nodes[0].bounds.hit_t(orig, inv_dir, t_max);
        if root_t >= t_max { return None; }
        let mut stack = [(0usize, 0.0f32); 128];
        let mut sp = 1usize;
        stack[0] = (0, root_t);
        let mut best: Option<(f32, usize, f32, f32)> = None;

        while sp > 0 {
            sp -= 1;
            let (idx, node_t) = stack[sp];
            if node_t >= t_max { continue; }
            let node = &self.nodes[idx];
            if node.count > 0 {
                let s = node.first as usize;
                let e = s + node.count as usize;
                for ti in s..e {
                    let tr = &self.geoms[ti];
                    let pvec = dir.cross(tr.e2);
                    let det = tr.e1.dot(pvec);
                    if det.abs() < 1e-7 { continue; }
                    let inv_det = 1.0 / det;
                    let tvec = orig - tr.p0;
                    let u = tvec.dot(pvec) * inv_det;
                    if u < 0.0 || u > 1.0 { continue; }
                    let qvec = tvec.cross(tr.e1);
                    let v = dir.dot(qvec) * inv_det;
                    if v < 0.0 || u + v > 1.0 { continue; }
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
                        if sp < 126 { stack[sp] = (r, tr); stack[sp + 1] = (l, tl); sp += 2; }
                    } else {
                        if sp < 126 { stack[sp] = (l, tl); stack[sp + 1] = (r, tr); sp += 2; }
                    }
                } else if tl < t_max && sp < 127 {
                    stack[sp] = (l, tl); sp += 1;
                } else if tr < t_max && sp < 127 {
                    stack[sp] = (r, tr); sp += 1;
                }
            }
        }
        best
    }

    #[inline(always)]
    pub(super) fn occluded_opaque(&self, orig: Vec3, dir: Vec3, t_max: f32) -> bool {
        if self.nodes.is_empty() { return false; }
        let inv_dir = Vec3::new(
            if dir.x.abs() > 1e-8 { 1.0 / dir.x } else { 1e8 },
            if dir.y.abs() > 1e-8 { 1.0 / dir.y } else { 1e8 },
            if dir.z.abs() > 1e-8 { 1.0 / dir.z } else { 1e8 },
        );
        if self.nodes[0].bounds.hit_t(orig, inv_dir, t_max) >= t_max { return false; }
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
                    if det.abs() < 1e-7 { continue; }
                    let inv_det = 1.0 / det;
                    let tvec = orig - tr.p0;
                    let u = tvec.dot(pvec) * inv_det;
                    if u < 0.0 || u > 1.0 { continue; }
                    let qvec = tvec.cross(tr.e1);
                    let v = dir.dot(qvec) * inv_det;
                    if v < 0.0 || u + v > 1.0 { continue; }
                    let t = tr.e2.dot(qvec) * inv_det;
                    if t > 1e-4 && t < t_max { return true; }
                }
            } else {
                let l = node.first as usize;
                let r = l + 1;
                let tl = self.nodes[l].bounds.hit_t(orig, inv_dir, t_max);
                let tr = self.nodes[r].bounds.hit_t(orig, inv_dir, t_max);
                if tl < t_max && tr < t_max {
                    if tl < tr {
                        if sp < 126 { stack[sp] = r; stack[sp + 1] = l; sp += 2; }
                    } else {
                        if sp < 126 { stack[sp] = l; stack[sp + 1] = r; sp += 2; }
                    }
                } else if tl < t_max && sp < 127 {
                    stack[sp] = l; sp += 1;
                } else if tr < t_max && sp < 127 {
                    stack[sp] = r; sp += 1;
                }
            }
        }
        false
    }

    #[inline]
    pub(super) fn occluded_alpha_aware(&self, orig: Vec3, dir: Vec3, t_max: f32, is_transparent: &[bool]) -> bool {
        if self.nodes.is_empty() { return false; }
        let inv_dir = Vec3::new(
            if dir.x.abs() > 1e-8 { 1.0 / dir.x } else { 1e8 },
            if dir.y.abs() > 1e-8 { 1.0 / dir.y } else { 1e8 },
            if dir.z.abs() > 1e-8 { 1.0 / dir.z } else { 1e8 },
        );
        if self.nodes[0].bounds.hit_t(orig, inv_dir, t_max) >= t_max { return false; }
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
                    let mi = self.shades[self.shade_idx[ti] as usize].mat_idx;
                    if is_transparent.get(mi).copied().unwrap_or(false) { continue; }
                    let tr = &self.geoms[ti];
                    let pvec = dir.cross(tr.e2);
                    let det = tr.e1.dot(pvec);
                    if det.abs() < 1e-7 { continue; }
                    let inv_det = 1.0 / det;
                    let tvec = orig - tr.p0;
                    let u = tvec.dot(pvec) * inv_det;
                    if u < 0.0 || u > 1.0 { continue; }
                    let qvec = tvec.cross(tr.e1);
                    let v = dir.dot(qvec) * inv_det;
                    if v < 0.0 || u + v > 1.0 { continue; }
                    let t = tr.e2.dot(qvec) * inv_det;
                    if t > 1e-4 && t < t_max { return true; }
                }
            } else {
                let l = node.first as usize;
                let r = l + 1;
                let tl = self.nodes[l].bounds.hit_t(orig, inv_dir, t_max);
                let tr = self.nodes[r].bounds.hit_t(orig, inv_dir, t_max);
                if tl < t_max && tr < t_max {
                    if tl < tr {
                        if sp < 126 { stack[sp] = r; stack[sp + 1] = l; sp += 2; }
                    } else {
                        if sp < 126 { stack[sp] = l; stack[sp + 1] = r; sp += 2; }
                    }
                } else if tl < t_max && sp < 127 {
                    stack[sp] = l; sp += 1;
                } else if tr < t_max && sp < 127 {
                    stack[sp] = r; sp += 1;
                }
            }
        }
        false
    }
}

