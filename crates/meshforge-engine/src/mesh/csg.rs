use std::collections::HashMap;
use crate::math::{lerp_f32, Vec2, Vec3};
use super::Mesh;

// =========================================================================
// PURE-RUST BSP-TREE CSG BOOLEANS (Union, Subtract, Intersect)
// =========================================================================

#[derive(Clone, Copy)]
struct CsgVertex {
    pos: Vec3,
    normal: Vec3,
    uv: Vec2,
}

impl CsgVertex {
    #[inline]
    fn interp(self, other: Self, t: f32) -> Self {
        Self {
            pos: self.pos + (other.pos - self.pos) * t,
            normal: (self.normal + (other.normal - self.normal) * t).norm(),
            uv: Vec2::new(lerp_f32(self.uv.x, other.uv.x, t), lerp_f32(self.uv.y, other.uv.y, t)),
        }
    }
}

#[derive(Clone, Copy)]
struct Plane {
    normal: Vec3,
    w: f32,
}

impl Plane {
    fn from_points(a: Vec3, b: Vec3, c: Vec3) -> Option<Self> {
        let n = (b - a).cross(c - a);
        let l = n.len();
        if l < 1e-6 { return None; }
        let normal = n / l;
        Some(Self { normal, w: normal.dot(a) })
    }
    fn flip(&mut self) {
        self.normal = -self.normal;
        self.w = -self.w;
    }
}

#[derive(Clone)]
struct Polygon {
    verts: Vec<CsgVertex>,
    plane: Plane,
}

impl Polygon {
    fn flip(&mut self) {
        self.verts.reverse();
        for v in &mut self.verts {
            v.normal = -v.normal;
        }
        self.plane.flip();
    }
}

const CSG_EPS: f32 = 1e-4;

fn split_polygon(
    plane: &Plane,
    poly: Polygon,
    mut coplanar: Option<&mut Vec<Polygon>>,
    front: &mut Vec<Polygon>,
    back: &mut Vec<Polygon>,
) {
    let n = poly.verts.len();
    let mut ptype = 0u8; // 1=front, 2=back
    let mut stack_vt = [0u8; 16];
    let mut heap_vt = Vec::new();
    let vtypes: &mut [u8] = if n <= 16 {
        &mut stack_vt[..n]
    } else {
        heap_vt.resize(n, 0);
        &mut heap_vt
    };
    for (i, v) in poly.verts.iter().enumerate() {
        let t = plane.normal.dot(v.pos) - plane.w;
        let vt = if t < -CSG_EPS { 2 } else if t > CSG_EPS { 1 } else { 0 };
        ptype |= vt;
        vtypes[i] = vt;
    }
    match ptype {
        0 => {
            if let Some(ref mut cop) = coplanar {
                cop.push(poly);
            } else if plane.normal.dot(poly.plane.normal) > 0.0 {
                front.push(poly);
            } else {
                back.push(poly);
            }
        }
        1 => front.push(poly),
        2 => back.push(poly),
        _ => {
            let mut f = Vec::with_capacity(n + 1);
            let mut b = Vec::with_capacity(n + 1);
            for i in 0..n {
                let j = (i + 1) % n;
                let ti = vtypes[i];
                let tj = vtypes[j];
                let vi = poly.verts[i];
                let vj = poly.verts[j];
                if ti != 2 { f.push(vi); }
                if ti != 1 { b.push(vi); }
                if (ti | tj) == 3 {
                    let denom = plane.normal.dot(vj.pos - vi.pos);
                    if denom.abs() > 1e-7 {
                        let t = ((plane.w - plane.normal.dot(vi.pos)) / denom).clamp(0.0, 1.0);
                        let mid = vi.interp(vj, t);
                        f.push(mid);
                        b.push(mid);
                    }
                }
            }
            if f.len() >= 3 {
                front.push(Polygon { verts: f, plane: poly.plane });
            }
            if b.len() >= 3 {
                back.push(Polygon { verts: b, plane: poly.plane });
            }
        }
    }
}

struct BspNode {
    plane: Option<Plane>,
    front: Option<Box<BspNode>>,
    back: Option<Box<BspNode>>,
    polygons: Vec<Polygon>,
}

impl BspNode {
    fn new(polygons: Vec<Polygon>, depth: usize) -> Self {
        let mut node = Self { plane: None, front: None, back: None, polygons: Vec::new() };
        node.build(polygons, depth);
        node
    }

    fn build(&mut self, polygons: Vec<Polygon>, depth: usize) {
        if polygons.is_empty() { return; }
        if depth > 220 {
            self.polygons.extend(polygons);
            return;
        }
        if self.plane.is_none() {
            // Choose balanced splitting plane among up to 8 sampled candidates
            let n = polygons.len();
            let step = (n / 8).max(1);
            let mut best_idx = n / 2;
            let mut best_score = usize::MAX;
            for cand in (0..n).step_by(step).take(8) {
                let pl = &polygons[cand].plane;
                let (mut fc, mut bc, mut sc) = (0usize, 0usize, 0usize);
                for other in polygons.iter().step_by((n / 24).max(1)) {
                    let mut ptype = 0u8;
                    for v in &other.verts {
                        let d = pl.normal.dot(v.pos) - pl.w;
                        if d > CSG_EPS { ptype |= 1; } else if d < -CSG_EPS { ptype |= 2; }
                    }
                    match ptype { 1 => fc += 1, 2 => bc += 1, 3 => sc += 1, _ => {} }
                }
                let score = sc * 4 + fc.abs_diff(bc);
                if score < best_score {
                    best_score = score;
                    best_idx = cand;
                }
            }
            self.plane = Some(polygons[best_idx].plane.clone());
        }
        let plane = self.plane.as_ref().unwrap().clone();
        let mut front = Vec::new();
        let mut back = Vec::new();
        for p in polygons {
            split_polygon(&plane, p, Some(&mut self.polygons), &mut front, &mut back);
        }
        if !front.is_empty() {
            if let Some(ref mut f) = self.front {
                f.build(front, depth + 1);
            } else {
                self.front = Some(Box::new(BspNode::new(front, depth + 1)));
            }
        }
        if !back.is_empty() {
            if let Some(ref mut b) = self.back {
                b.build(back, depth + 1);
            } else {
                self.back = Some(Box::new(BspNode::new(back, depth + 1)));
            }
        }
    }

    fn invert(&mut self) {
        for p in &mut self.polygons { p.flip(); }
        if let Some(ref mut pl) = self.plane { pl.flip(); }
        if let Some(ref mut f) = self.front { f.invert(); }
        if let Some(ref mut b) = self.back { b.invert(); }
        std::mem::swap(&mut self.front, &mut self.back);
    }

    fn clip_polygons(&self, polygons: Vec<Polygon>) -> Vec<Polygon> {
        let Some(ref plane) = self.plane else { return polygons };
        let mut front = Vec::new();
        let mut back = Vec::new();
        for p in polygons {
            split_polygon(plane, p, None, &mut front, &mut back);
        }
        let mut out = if let Some(ref f) = self.front { f.clip_polygons(front) } else { front };
        if let Some(ref b) = self.back {
            out.extend(b.clip_polygons(back));
        }
        out
    }

    fn clip_to(&mut self, other: &BspNode) {
        self.polygons = other.clip_polygons(std::mem::take(&mut self.polygons));
        if let Some(ref mut f) = self.front { f.clip_to(other); }
        if let Some(ref mut b) = self.back { b.clip_to(other); }
    }

    fn into_polygons(self, out: &mut Vec<Polygon>) {
        out.extend(self.polygons);
        if let Some(f) = self.front { f.into_polygons(out); }
        if let Some(b) = self.back { b.into_polygons(out); }
    }
}

fn mesh_to_polys(m: &Mesh) -> Vec<Polygon> {
    let mut polys = Vec::with_capacity(m.indices.len() / 3);
    for tri in m.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let p0 = Vec3::from_arr(m.positions[i0]);
        let p1 = Vec3::from_arr(m.positions[i1]);
        let p2 = Vec3::from_arr(m.positions[i2]);
        if let Some(plane) = Plane::from_points(p0, p1, p2) {
            polys.push(Polygon {
                verts: vec![
                    CsgVertex { pos: p0, normal: Vec3::from_arr(m.normals[i0]), uv: Vec2::new(m.uvs[i0][0], m.uvs[i0][1]) },
                    CsgVertex { pos: p1, normal: Vec3::from_arr(m.normals[i1]), uv: Vec2::new(m.uvs[i1][0], m.uvs[i1][1]) },
                    CsgVertex { pos: p2, normal: Vec3::from_arr(m.normals[i2]), uv: Vec2::new(m.uvs[i2][0], m.uvs[i2][1]) },
                ],
                plane,
            });
        }
    }
    polys
}

fn polys_to_mesh(polys: Vec<Polygon>) -> Mesh {
    let mut m = Mesh::new();
    for poly in polys {
        if poly.verts.len() < 3 { continue; }
        let base = m.positions.len() as u32;
        for v in &poly.verts {
            m.push_vert(v.pos, poly.plane.normal, v.uv);
        }
        for i in 1..(poly.verts.len() as u32 - 1) {
            m.push_tri(base, base + i, base + i + 1);
        }
    }
    // Crease-angle normal smoothing (<36 deg smooth for curved CSG bores, sharp on 90 deg corners!)
    let inv = 1000.0f32;
    let mut buckets: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
    for (i, &p) in m.positions.iter().enumerate() {
        let key = ((p[0] * inv).round() as i32, (p[1] * inv).round() as i32, (p[2] * inv).round() as i32);
        buckets.entry(key).or_default().push(i);
    }
    let orig_n = m.normals.clone();
    let cos_thresh = 36.0f32.to_radians().cos();
    for indices in buckets.values() {
        if indices.len() <= 1 { continue; }
        for &i in indices {
            let ni = Vec3::from_arr(orig_n[i]);
            let mut acc = ni;
            for &j in indices {
                if i == j { continue; }
                let nj = Vec3::from_arr(orig_n[j]);
                if ni.dot(nj) >= cos_thresh {
                    acc = acc + nj;
                }
            }
            m.normals[i] = acc.norm().to_arr();
        }
    }
    m
}

pub fn csg_boolean(op: &str, mesh_a: &Mesh, mesh_b: &Mesh) -> Mesh {
    if mesh_a.positions.is_empty() || mesh_a.indices.is_empty() {
        return match op {
            "sub" | "diff" | "subtract" | "cut" | "inter" | "intersect" => Mesh::new(),
            _ => mesh_b.clone(),
        };
    }
    if mesh_b.positions.is_empty() || mesh_b.indices.is_empty() {
        return match op {
            "inter" | "intersect" => Mesh::new(),
            _ => mesh_a.clone(),
        };
    }

    // Fast O(N) short-circuit when AABBs are completely disjoint
    let (amin, amax) = mesh_a.bounds();
    let (bmin, bmax) = mesh_b.bounds();
    let disjoint = amax.x < bmin.x - CSG_EPS || amin.x > bmax.x + CSG_EPS
        || amax.y < bmin.y - CSG_EPS || amin.y > bmax.y + CSG_EPS
        || amax.z < bmin.z - CSG_EPS || amin.z > bmax.z + CSG_EPS;
    if disjoint {
        return match op {
            "sub" | "diff" | "subtract" | "cut" => mesh_a.clone(),
            "inter" | "intersect" => Mesh::new(),
            _ => {
                let mut m = mesh_a.clone();
                m.merge(mesh_b);
                m
            }
        };
    }

    let mut a = BspNode::new(mesh_to_polys(mesh_a), 0);
    let mut b = BspNode::new(mesh_to_polys(mesh_b), 0);

    match op {
        "sub" | "diff" | "subtract" | "cut" => {
            a.invert();
            a.clip_to(&b);
            b.clip_to(&a);
            b.invert();
            b.clip_to(&a);
            b.invert();
            let mut bp = Vec::new();
            b.into_polygons(&mut bp);
            a.build(bp, 0);
            a.invert();
        }
        "inter" | "intersect" => {
            a.invert();
            b.clip_to(&a);
            b.invert();
            a.clip_to(&b);
            b.clip_to(&a);
            let mut bp = Vec::new();
            b.into_polygons(&mut bp);
            a.build(bp, 0);
            a.invert();
        }
        _ => {
            // union
            a.clip_to(&b);
            b.clip_to(&a);
            b.invert();
            b.clip_to(&a);
            b.invert();
            let mut bp = Vec::new();
            b.into_polygons(&mut bp);
            a.build(bp, 0);
        }
    }
    let mut res = Vec::new();
    a.into_polygons(&mut res);
    let mut m = polys_to_mesh(res);
    m.project_uv("box", 1.0);
    m
}

// =========================================================================
// NOISE & PRIMITIVE GENERATORS
// =========================================================================
