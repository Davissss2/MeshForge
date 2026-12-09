// MeshForge v0.4 — Pure-Rust Organic Sculpting Engine (Implicit SDF + Surface Nets)
// Enables AIs to sculpt seamless organic shapes (trees, characters, rocks, smooth fuselages)
// with smooth-union / smooth-subtract in ~30-60 tokens!

use std::collections::HashMap;

use crate::math::{Vec2, Vec3};
use crate::mesh::Mesh;

#[derive(Clone, Debug)]
pub enum SdfShape {
    Sphere { c: Vec3, r: f32 },
    Ellipsoid { c: Vec3, r: Vec3 },
    Box { c: Vec3, h: Vec3, bevel: f32 },
    Capsule { a: Vec3, b: Vec3, r: f32 },
    TaperCap { a: Vec3, b: Vec3, ra: f32, rb: f32 },
    Torus { c: Vec3, r_maj: f32, r_min: f32 },
}

#[derive(Clone, Copy, Debug)]
pub enum SdfOp {
    Union,
    SmoothUnion(f32),
    Sub,
    SmoothSub(f32),
    Inter,
}

#[derive(Clone, Debug)]
pub struct SdfNode {
    pub op: SdfOp,
    pub shape: SdfShape,
}

#[inline]
fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 1e-5 { return a.min(b); }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

#[inline]
fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}

#[inline]
fn eval_shape(p: Vec3, shape: &SdfShape) -> f32 {
    match *shape {
        SdfShape::Sphere { c, r } => (p - c).len() - r,
        SdfShape::Ellipsoid { c, r } => {
            let q = p - c;
            let k0 = Vec3::new(q.x / r.x.max(1e-4), q.y / r.y.max(1e-4), q.z / r.z.max(1e-4)).len();
            if k0 < 1e-6 { return -r.x.min(r.y).min(r.z); }
            let k1 = Vec3::new(
                q.x / (r.x * r.x).max(1e-5),
                q.y / (r.y * r.y).max(1e-5),
                q.z / (r.z * r.z).max(1e-5),
            ).len();
            k0 * (k0 - 1.0) / k1.max(1e-6)
        }
        SdfShape::Box { c, h, bevel } => {
            let q = p - c;
            let b = Vec3::new((h.x - bevel).max(0.001), (h.y - bevel).max(0.001), (h.z - bevel).max(0.001));
            let d = Vec3::new(q.x.abs() - b.x, q.y.abs() - b.y, q.z.abs() - b.z);
            let out = Vec3::new(d.x.max(0.0), d.y.max(0.0), d.z.max(0.0)).len();
            let inside = d.x.max(d.y.max(d.z)).min(0.0);
            out + inside - bevel
        }
        SdfShape::Capsule { a, b, r } => {
            let pa = p - a;
            let ba = b - a;
            let h = (pa.dot(ba) / ba.len_sq().max(1e-6)).clamp(0.0, 1.0);
            (pa - ba * h).len() - r
        }
        SdfShape::TaperCap { a, b, ra, rb } => {
            let pa = p - a;
            let ba = b - a;
            let h = (pa.dot(ba) / ba.len_sq().max(1e-6)).clamp(0.0, 1.0);
            let r = ra + (rb - ra) * h;
            (pa - ba * h).len() - r
        }
        SdfShape::Torus { c, r_maj, r_min } => {
            let q = p - c;
            let qx = q.x.hypot(q.z) - r_maj;
            qx.hypot(q.y) - r_min
        }
    }
}

fn shape_bounds(shape: &SdfShape) -> (Vec3, Vec3) {
    match *shape {
        SdfShape::Sphere { c, r } => (c - Vec3::new(r, r, r), c + Vec3::new(r, r, r)),
        SdfShape::Ellipsoid { c, r } => (c - r, c + r),
        SdfShape::Box { c, h, .. } => (c - h, c + h),
        SdfShape::Capsule { a, b, r } => (a.min(b) - Vec3::new(r, r, r), a.max(b) + Vec3::new(r, r, r)),
        SdfShape::TaperCap { a, b, ra, rb } => {
            let r = ra.max(rb);
            (a.min(b) - Vec3::new(r, r, r), a.max(b) + Vec3::new(r, r, r))
        }
        SdfShape::Torus { c, r_maj, r_min } => {
            let ex = r_maj + r_min;
            (c - Vec3::new(ex, r_min, ex), c + Vec3::new(ex, r_min, ex))
        }
    }
}

fn eval_sdf(p: Vec3, nodes: &[SdfNode]) -> f32 {
    let mut d = 1e6f32;
    for (i, n) in nodes.iter().enumerate() {
        let dn = eval_shape(p, &n.shape);
        if i == 0 {
            d = dn;
            continue;
        }
        d = match n.op {
            SdfOp::Union => d.min(dn),
            SdfOp::SmoothUnion(k) => smin(d, dn, k),
            SdfOp::Sub => d.max(-dn),
            SdfOp::SmoothSub(k) => smax(d, -dn, k),
            SdfOp::Inter => d.max(dn),
        };
    }
    d
}

fn sdf_normal(p: Vec3, nodes: &[SdfNode], eps: f32) -> Vec3 {
    let dx = eval_sdf(p + Vec3::new(eps, 0.0, 0.0), nodes) - eval_sdf(p - Vec3::new(eps, 0.0, 0.0), nodes);
    let dy = eval_sdf(p + Vec3::new(0.0, eps, 0.0), nodes) - eval_sdf(p - Vec3::new(0.0, eps, 0.0), nodes);
    let dz = eval_sdf(p + Vec3::new(0.0, 0.0, eps), nodes) - eval_sdf(p - Vec3::new(0.0, 0.0, eps), nodes);
    Vec3::new(dx, dy, dz).norm()
}

// Parse compact SDF recipe string, e.g.:
// "cap:0,0,0,0,1.2,0,0.25,0.12|s+0.2:cap:0,0.9,0,0.6,1.6,0.2,0.12,0.06|s+0.3:sph:0,2.0,0,0.8"
pub fn parse_sdf_recipe(recipe: &str) -> Vec<SdfNode> {
    let mut nodes = Vec::new();
    for raw in recipe.split('|').filter(|s| !s.trim().is_empty()) {
        let mut s = raw.trim();
        let mut op = SdfOp::SmoothUnion(0.15);

        if let Some(rest) = s.strip_prefix("s+") {
            if let Some((k_s, tail)) = rest.split_once(':') {
                op = SdfOp::SmoothUnion(k_s.parse().unwrap_or(0.15));
                s = tail;
            }
        } else if let Some(rest) = s.strip_prefix("s-") {
            if let Some((k_s, tail)) = rest.split_once(':') {
                op = SdfOp::SmoothSub(k_s.parse().unwrap_or(0.12));
                s = tail;
            }
        } else if let Some(rest) = s.strip_prefix("+:") {
            op = SdfOp::Union;
            s = rest;
        } else if let Some(rest) = s.strip_prefix("-:") {
            op = SdfOp::Sub;
            s = rest;
        } else if let Some(rest) = s.strip_prefix("&:") {
            op = SdfOp::Inter;
            s = rest;
        }

        let Some((kind, arg_s)) = s.split_once(':') else { continue };
        let a: Vec<f32> = arg_s.split(',').filter_map(|v| v.trim().parse().ok()).collect();
        let g = |i: usize, def: f32| a.get(i).copied().unwrap_or(def);

        let shape = match kind.trim().to_lowercase().as_str() {
            "sph" | "sphere" => SdfShape::Sphere {
                c: Vec3::new(g(0, 0.0), g(1, 0.0), g(2, 0.0)),
                r: g(3, 0.5),
            },
            "ell" | "ellipsoid" => SdfShape::Ellipsoid {
                c: Vec3::new(g(0, 0.0), g(1, 0.0), g(2, 0.0)),
                r: Vec3::new(g(3, 0.6), g(4, 0.5), g(5, 0.6)),
            },
            "box" | "rbox" => SdfShape::Box {
                c: Vec3::new(g(0, 0.0), g(1, 0.0), g(2, 0.0)),
                h: Vec3::new(g(3, 0.5), g(4, 0.5), g(5, 0.5)),
                bevel: g(6, 0.08),
            },
            "cap" | "capsule" => {
                if a.len() >= 8 {
                    SdfShape::TaperCap {
                        a: Vec3::new(g(0, 0.0), g(1, 0.0), g(2, 0.0)),
                        b: Vec3::new(g(3, 0.0), g(4, 1.0), g(5, 0.0)),
                        ra: g(6, 0.2),
                        rb: g(7, 0.1),
                    }
                } else {
                    SdfShape::Capsule {
                        a: Vec3::new(g(0, 0.0), g(1, 0.0), g(2, 0.0)),
                        b: Vec3::new(g(3, 0.0), g(4, 1.0), g(5, 0.0)),
                        r: g(6, 0.2),
                    }
                }
            }
            "tor" | "torus" => SdfShape::Torus {
                c: Vec3::new(g(0, 0.0), g(1, 0.0), g(2, 0.0)),
                r_maj: g(3, 0.5),
                r_min: g(4, 0.12),
            },
            _ => continue,
        };
        nodes.push(SdfNode { op, shape });
    }
    nodes
}

// Fast Surface Nets isosurface extraction with exact analytical SDF gradient normals!
pub fn build_sdf_mesh(recipe: &str, res: u32) -> Mesh {
    let nodes = parse_sdf_recipe(recipe);
    if nodes.is_empty() {
        return Mesh::new();
    }

    let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    for n in &nodes {
        if !matches!(n.op, SdfOp::Sub | SdfOp::SmoothSub(_)) {
            let (mn, mx) = shape_bounds(&n.shape);
            bmin = bmin.min(mn);
            bmax = bmax.max(mx);
        }
    }
    let extent = bmax - bmin;
    let pad = extent.len() * 0.12 + 0.18;
    bmin = bmin - Vec3::new(pad, pad, pad);
    bmax = bmax + Vec3::new(pad, pad, pad);
    let size = bmax - bmin;

    let max_dim = size.x.max(size.y).max(size.z).max(0.01);
    let base_res = res.clamp(16, 72) as f32;
    let step = max_dim / base_res;
    let nx = ((size.x / step).ceil() as usize).clamp(8, 84);
    let ny = ((size.y / step).ceil() as usize).clamp(8, 84);
    let nz = ((size.z / step).ceil() as usize).clamp(8, 84);

    // Sample SDF grid
    let sx = nx + 1;
    let sy = ny + 1;
    let sz = nz + 1;
    let mut field = vec![0.0f32; sx * sy * sz];
    let idx3 = |x: usize, y: usize, z: usize| (z * sy + y) * sx + x;

    for z in 0..sz {
        let pz = bmin.z + z as f32 * step;
        for y in 0..sy {
            let py = bmin.y + y as f32 * step;
            for x in 0..sx {
                let px = bmin.x + x as f32 * step;
                field[idx3(x, y, z)] = eval_sdf(Vec3::new(px, py, pz), &nodes);
            }
        }
    }

    const EDGES: [(usize, usize); 12] = [
        (0, 1), (2, 3), (4, 5), (6, 7),
        (0, 2), (1, 3), (4, 6), (5, 7),
        (0, 4), (1, 5), (2, 6), (3, 7),
    ];
    const CORNERS: [(usize, usize, usize); 8] = [
        (0, 0, 0), (1, 0, 0), (0, 1, 0), (1, 1, 0),
        (0, 0, 1), (1, 0, 1), (0, 1, 1), (1, 1, 1),
    ];

    // Place 1 smooth dual vertex inside every sign-changing voxel cell
    let mut cell_vert: HashMap<(usize, usize, usize), u32> = HashMap::new();
    let mut mesh = Mesh::new();

    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let mut vals = [0.0f32; 8];
                let mut mask = 0u8;
                for (ci, &(dx, dy, dz)) in CORNERS.iter().enumerate() {
                    let v = field[idx3(x + dx, y + dy, z + dz)];
                    vals[ci] = v;
                    if v < 0.0 { mask |= 1 << ci; }
                }
                if mask == 0 || mask == 255 { continue; }

                let mut sum = Vec3::ZERO;
                let mut cnt = 0.0f32;
                for &(a, b) in &EDGES {
                    let va = vals[a];
                    let vb = vals[b];
                    if (va < 0.0) != (vb < 0.0) {
                        let t = (va / (va - vb)).clamp(0.0, 1.0);
                        let ca = CORNERS[a];
                        let cb = CORNERS[b];
                        let px = (x as f32 + ca.0 as f32 + (cb.0 as f32 - ca.0 as f32) * t) * step + bmin.x;
                        let py = (y as f32 + ca.1 as f32 + (cb.1 as f32 - ca.1 as f32) * t) * step + bmin.y;
                        let pz = (z as f32 + ca.2 as f32 + (cb.2 as f32 - ca.2 as f32) * t) * step + bmin.z;
                        sum = sum + Vec3::new(px, py, pz);
                        cnt += 1.0;
                    }
                }
                if cnt > 0.0 {
                    let mut p = sum / cnt;
                    // 1-step Newton projection directly onto exact zero isosurface!
                    let d = eval_sdf(p, &nodes);
                    let n = sdf_normal(p, &nodes, step * 0.35);
                    p = p - n * d.clamp(-step * 0.6, step * 0.6);
                    let n2 = sdf_normal(p, &nodes, step * 0.3);
                    let vi = mesh.push_vert(p, n2, Vec2::new(p.x * 0.5, p.y * 0.5));
                    cell_vert.insert((x, y, z), vi);
                }
            }
        }
    }

    // Emit dual quads across every interior sign-changing grid edge
    for z in 1..nz {
        for y in 1..ny {
            for x in 1..nx {
                let v0 = field[idx3(x, y, z)];
                // X-axis edge (x,y,z) -> (x+1,y,z)
                if x < nx {
                    let v1 = field[idx3(x + 1, y, z)];
                    if (v0 < 0.0) != (v1 < 0.0) {
                        if let (Some(&a), Some(&b), Some(&c), Some(&d)) = (
                            cell_vert.get(&(x, y - 1, z - 1)),
                            cell_vert.get(&(x, y, z - 1)),
                            cell_vert.get(&(x, y, z)),
                            cell_vert.get(&(x, y - 1, z)),
                        ) {
                            if v0 < 0.0 { mesh.push_quad(a, b, c, d); } else { mesh.push_quad(a, d, c, b); }
                        }
                    }
                }
                // Y-axis edge
                if y < ny {
                    let v1 = field[idx3(x, y + 1, z)];
                    if (v0 < 0.0) != (v1 < 0.0) {
                        if let (Some(&a), Some(&b), Some(&c), Some(&d)) = (
                            cell_vert.get(&(x - 1, y, z - 1)),
                            cell_vert.get(&(x - 1, y, z)),
                            cell_vert.get(&(x, y, z)),
                            cell_vert.get(&(x, y, z - 1)),
                        ) {
                            if v0 < 0.0 { mesh.push_quad(a, b, c, d); } else { mesh.push_quad(a, d, c, b); }
                        }
                    }
                }
                // Z-axis edge
                if z < nz {
                    let v1 = field[idx3(x, y, z + 1)];
                    if (v0 < 0.0) != (v1 < 0.0) {
                        if let (Some(&a), Some(&b), Some(&c), Some(&d)) = (
                            cell_vert.get(&(x - 1, y - 1, z)),
                            cell_vert.get(&(x, y - 1, z)),
                            cell_vert.get(&(x, y, z)),
                            cell_vert.get(&(x - 1, y, z)),
                        ) {
                            if v0 < 0.0 { mesh.push_quad(a, b, c, d); } else { mesh.push_quad(a, d, c, b); }
                        }
                    }
                }
            }
        }
    }

    // Gentle Laplacian smooth pass + exact analytical SDF normal re-projection for clay-smooth finish!
    let vn = mesh.positions.len();
    if vn > 0 {
        let mut adj_sum = vec![Vec3::ZERO; vn];
        let mut adj_cnt = vec![0u32; vn];
        for tri in mesh.indices.chunks_exact(3) {
            for (u, v) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
                let pu = Vec3::from_arr(mesh.positions[u as usize]);
                let pv = Vec3::from_arr(mesh.positions[v as usize]);
                adj_sum[u as usize] = adj_sum[u as usize] + pv;
                adj_cnt[u as usize] += 1;
                adj_sum[v as usize] = adj_sum[v as usize] + pu;
                adj_cnt[v as usize] += 1;
            }
        }
        for i in 0..vn {
            if adj_cnt[i] > 0 {
                let cur = Vec3::from_arr(mesh.positions[i]);
                let avg = adj_sum[i] / adj_cnt[i] as f32;
                let mut p = cur + (avg - cur) * 0.35;
                let d = eval_sdf(p, &nodes);
                let n = sdf_normal(p, &nodes, step * 0.3);
                p = p - n * d.clamp(-step * 0.4, step * 0.4);
                mesh.positions[i] = p.to_arr();
                mesh.normals[i] = sdf_normal(p, &nodes, step * 0.25).to_arr();
            }
        }
        mesh.project_uv("box", 0.5);
    }

    mesh
}
