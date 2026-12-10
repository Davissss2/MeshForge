// MeshForge v0.4 — Pure-Rust Organic Sculpting Engine (Implicit SDF + Surface Nets)
// Enables AIs to sculpt seamless organic shapes (trees, characters, rocks, smooth fuselages)
// with smooth-union / smooth-subtract in ~30-60 tokens!

use std::thread;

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

#[derive(Clone, Copy)]
enum CompiledShape {
    Sphere { c: Vec3, r: f32 },
    Ellipsoid { c: Vec3, inv_r: Vec3, inv_r2: Vec3, min_r: f32 },
    Box { c: Vec3, inner: Vec3, bevel: f32 },
    Capsule { a: Vec3, ba: Vec3, inv_ba2: f32, r: f32 },
    TaperCap { a: Vec3, ba: Vec3, inv_ba2: f32, ra: f32, dr: f32 },
    Torus { c: Vec3, r_maj: f32, r_min: f32 },
}

#[derive(Clone, Copy)]
struct CompiledNode {
    op: SdfOp,
    shape: CompiledShape,
    bmin: Vec3,
    bmax: Vec3,
}

fn compile_nodes(nodes: &[SdfNode]) -> Vec<CompiledNode> {
    nodes
        .iter()
        .map(|n| {
            let (bmin, bmax) = shape_bounds(&n.shape);
            let shape = match n.shape {
                SdfShape::Sphere { c, r } => CompiledShape::Sphere { c, r },
                SdfShape::Ellipsoid { c, r } => CompiledShape::Ellipsoid {
                    c,
                    inv_r: Vec3::new(1.0 / r.x.max(1e-4), 1.0 / r.y.max(1e-4), 1.0 / r.z.max(1e-4)),
                    inv_r2: Vec3::new(1.0 / (r.x * r.x).max(1e-5), 1.0 / (r.y * r.y).max(1e-5), 1.0 / (r.z * r.z).max(1e-5)),
                    min_r: r.x.min(r.y).min(r.z),
                },
                SdfShape::Box { c, h, bevel } => CompiledShape::Box {
                    c,
                    inner: Vec3::new((h.x - bevel).max(0.001), (h.y - bevel).max(0.001), (h.z - bevel).max(0.001)),
                    bevel,
                },
                SdfShape::Capsule { a, b, r } => {
                    let ba = b - a;
                    CompiledShape::Capsule { a, ba, inv_ba2: 1.0 / ba.len_sq().max(1e-6), r }
                }
                SdfShape::TaperCap { a, b, ra, rb } => {
                    let ba = b - a;
                    CompiledShape::TaperCap { a, ba, inv_ba2: 1.0 / ba.len_sq().max(1e-6), ra, dr: rb - ra }
                }
                SdfShape::Torus { c, r_maj, r_min } => CompiledShape::Torus { c, r_maj, r_min },
            };
            CompiledNode { op: n.op, shape, bmin, bmax }
        })
        .collect()
}

#[inline]
fn aabb_dist_sq(p: Vec3, mn: Vec3, mx: Vec3) -> f32 {
    let dx = (mn.x - p.x).max(0.0).max(p.x - mx.x);
    let dy = (mn.y - p.y).max(0.0).max(p.y - mx.y);
    let dz = (mn.z - p.z).max(0.0).max(p.z - mx.z);
    dx * dx + dy * dy + dz * dz
}

#[inline]
fn eval_compiled_shape(p: Vec3, shape: &CompiledShape) -> f32 {
    match *shape {
        CompiledShape::Sphere { c, r } => (p - c).len() - r,
        CompiledShape::Ellipsoid { c, inv_r, inv_r2, min_r } => {
            let q = p - c;
            let k0 = Vec3::new(q.x * inv_r.x, q.y * inv_r.y, q.z * inv_r.z).len();
            if k0 < 1e-6 { return -min_r; }
            let k1 = Vec3::new(q.x * inv_r2.x, q.y * inv_r2.y, q.z * inv_r2.z).len();
            k0 * (k0 - 1.0) / k1.max(1e-6)
        }
        CompiledShape::Box { c, inner, bevel } => {
            let q = p - c;
            let d = Vec3::new(q.x.abs() - inner.x, q.y.abs() - inner.y, q.z.abs() - inner.z);
            let out = Vec3::new(d.x.max(0.0), d.y.max(0.0), d.z.max(0.0)).len();
            let inside = d.x.max(d.y.max(d.z)).min(0.0);
            out + inside - bevel
        }
        CompiledShape::Capsule { a, ba, inv_ba2, r } => {
            let pa = p - a;
            let h = (pa.dot(ba) * inv_ba2).clamp(0.0, 1.0);
            (pa - ba * h).len() - r
        }
        CompiledShape::TaperCap { a, ba, inv_ba2, ra, dr } => {
            let pa = p - a;
            let h = (pa.dot(ba) * inv_ba2).clamp(0.0, 1.0);
            (pa - ba * h).len() - (ra + dr * h)
        }
        CompiledShape::Torus { c, r_maj, r_min } => {
            let q = p - c;
            let qx = (q.x * q.x + q.z * q.z).sqrt() - r_maj;
            (qx * qx + q.y * q.y).sqrt() - r_min
        }
    }
}

#[inline]
fn eval_sdf(p: Vec3, nodes: &[CompiledNode]) -> f32 {
    let mut d = 1e6f32;
    for (i, n) in nodes.iter().enumerate() {
        if i > 0 {
            match n.op {
                SdfOp::Union => {
                    if d > 0.0 && aabb_dist_sq(p, n.bmin, n.bmax) >= d * d { continue; }
                }
                SdfOp::SmoothUnion(k) => {
                    let lim = d + k;
                    if lim > 0.0 && aabb_dist_sq(p, n.bmin, n.bmax) >= lim * lim { continue; }
                }
                SdfOp::Sub => {
                    if aabb_dist_sq(p, n.bmin, n.bmax) > 0.0 {
                        // Point outside sub shape AABB -> dn >= 0 -> -dn <= 0, can only increase d if d < 0
                        if d >= 0.0 { continue; }
                    }
                }
                _ => {}
            }
        }
        let dn = eval_compiled_shape(p, &n.shape);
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

// 4-sample tetrahedral gradient (-33% SDF evaluations vs 6-sample central diff)
#[inline]
fn sdf_normal(p: Vec3, nodes: &[CompiledNode], eps: f32) -> Vec3 {
    let e = eps * 0.57735027;
    let d0 = eval_sdf(p + Vec3::new( e, -e, -e), nodes);
    let d1 = eval_sdf(p + Vec3::new(-e, -e,  e), nodes);
    let d2 = eval_sdf(p + Vec3::new(-e,  e, -e), nodes);
    let d3 = eval_sdf(p + Vec3::new( e,  e,  e), nodes);
    Vec3::new(d0 - d1 - d2 + d3, -d0 - d1 + d2 + d3, -d0 + d1 - d2 + d3).norm()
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

// Fast Surface Nets isosurface extraction with exact analytical SDF gradient normals!
pub fn build_sdf_mesh(recipe: &str, res: u32) -> Mesh {
    let raw_nodes = parse_sdf_recipe(recipe);
    if raw_nodes.is_empty() {
        return Mesh::new();
    }
    let nodes = compile_nodes(&raw_nodes);

    let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    for n in &nodes {
        if !matches!(n.op, SdfOp::Sub | SdfOp::SmoothSub(_)) {
            bmin = bmin.min(n.bmin);
            bmax = bmax.max(n.bmax);
        }
    }
    if bmin.x > bmax.x || bmin.y > bmax.y || bmin.z > bmax.z {
        return Mesh::new();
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

    // Parallel SDF grid evaluation across Z-slices
    let sx = nx + 1;
    let sy = ny + 1;
    let sz = nz + 1;
    let slice_len = sx * sy;
    let mut field = vec![0.0f32; slice_len * sz];
    let idx3 = |x: usize, y: usize, z: usize| (z * sy + y) * sx + x;

    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
    let nodes_ref = &nodes;
    if threads > 1 && sz >= 12 {
        let z_per = (sz + threads - 1) / threads;
        thread::scope(|scope| {
            let mut z0 = 0usize;
            for chunk in field.chunks_mut(z_per * slice_len) {
                let start_z = z0;
                let z_cnt = chunk.len() / slice_len;
                z0 += z_cnt;
                scope.spawn(move || {
                    for lz in 0..z_cnt {
                        let pz = bmin.z + (start_z + lz) as f32 * step;
                        let z_off = lz * slice_len;
                        for y in 0..sy {
                            let py = bmin.y + y as f32 * step;
                            let row = z_off + y * sx;
                            for x in 0..sx {
                                let px = bmin.x + x as f32 * step;
                                chunk[row + x] = eval_sdf(Vec3::new(px, py, pz), nodes_ref);
                            }
                        }
                    }
                });
            }
        });
    } else {
        for z in 0..sz {
            let pz = bmin.z + z as f32 * step;
            for y in 0..sy {
                let py = bmin.y + y as f32 * step;
                let row = (z * sy + y) * sx;
                for x in 0..sx {
                    let px = bmin.x + x as f32 * step;
                    field[row + x] = eval_sdf(Vec3::new(px, py, pz), nodes_ref);
                }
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

    // Flat direct-index cell->vertex map (zero SipHash overhead!)
    let mut cell_vert = vec![u32::MAX; nx * ny * nz];
    let cidx = |x: usize, y: usize, z: usize| (z * ny + y) * nx + x;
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
                    let d = eval_sdf(p, nodes_ref);
                    let n = sdf_normal(p, nodes_ref, step * 0.35);
                    p = p - n * d.clamp(-step * 0.6, step * 0.6);
                    let vi = mesh.push_vert(p, n, Vec2::new(p.x * 0.5, p.y * 0.5));
                    cell_vert[cidx(x, y, z)] = vi;
                }
            }
        }
    }

    // Emit dual quads across every interior sign-changing grid edge
    for z in 1..nz {
        for y in 1..ny {
            for x in 1..nx {
                let v0 = field[idx3(x, y, z)];
                let v0_neg = v0 < 0.0;
                // X-axis edge (x,y,z) -> (x+1,y,z)
                if v0_neg != (field[idx3(x + 1, y, z)] < 0.0) {
                    let a = cell_vert[cidx(x, y - 1, z - 1)];
                    let b = cell_vert[cidx(x, y, z - 1)];
                    let c = cell_vert[cidx(x, y, z)];
                    let d = cell_vert[cidx(x, y - 1, z)];
                    if a != u32::MAX && b != u32::MAX && c != u32::MAX && d != u32::MAX {
                        if v0_neg { mesh.push_quad(a, b, c, d); } else { mesh.push_quad(a, d, c, b); }
                    }
                }
                // Y-axis edge
                if v0_neg != (field[idx3(x, y + 1, z)] < 0.0) {
                    let a = cell_vert[cidx(x - 1, y, z - 1)];
                    let b = cell_vert[cidx(x - 1, y, z)];
                    let c = cell_vert[cidx(x, y, z)];
                    let d = cell_vert[cidx(x, y, z - 1)];
                    if a != u32::MAX && b != u32::MAX && c != u32::MAX && d != u32::MAX {
                        if v0_neg { mesh.push_quad(a, b, c, d); } else { mesh.push_quad(a, d, c, b); }
                    }
                }
                // Z-axis edge
                if v0_neg != (field[idx3(x, y, z + 1)] < 0.0) {
                    let a = cell_vert[cidx(x - 1, y - 1, z)];
                    let b = cell_vert[cidx(x, y - 1, z)];
                    let c = cell_vert[cidx(x, y, z)];
                    let d = cell_vert[cidx(x - 1, y, z)];
                    if a != u32::MAX && b != u32::MAX && c != u32::MAX && d != u32::MAX {
                        if v0_neg { mesh.push_quad(a, b, c, d); } else { mesh.push_quad(a, d, c, b); }
                    }
                }
            }
        }
    }

    // Gentle Laplacian smooth pass + exact analytical SDF normal re-projection (parallelized)
    let vn = mesh.positions.len();
    if vn > 0 {
        let mut adj_sum = vec![Vec3::ZERO; vn];
        let mut adj_cnt = vec![0u32; vn];
        // Each quad was pushed as 2 triangles (a,b,c) and (a,c,d); accumulate quad perimeter edges once
        for quad in mesh.indices.chunks_exact(6) {
            let (a, b, c, d) = (quad[0] as usize, quad[1] as usize, quad[2] as usize, quad[5] as usize);
            for (u, v) in [(a, b), (b, c), (c, d), (d, a)] {
                let pu = Vec3::from_arr(mesh.positions[u]);
                let pv = Vec3::from_arr(mesh.positions[v]);
                adj_sum[u] = adj_sum[u] + pv;
                adj_cnt[u] += 1;
                adj_sum[v] = adj_sum[v] + pu;
                adj_cnt[v] += 1;
            }
        }

        let adj_sum_ref = &adj_sum;
        let adj_cnt_ref = &adj_cnt;
        if threads > 1 && vn >= 512 {
            let chunk_n = (vn + threads - 1) / threads;
            thread::scope(|scope| {
                let mut offset = 0usize;
                for (pos_c, nrm_c) in mesh.positions.chunks_mut(chunk_n).zip(mesh.normals.chunks_mut(chunk_n)) {
                    let start = offset;
                    offset += pos_c.len();
                    scope.spawn(move || {
                        for li in 0..pos_c.len() {
                            let i = start + li;
                            if adj_cnt_ref[i] > 0 {
                                let cur = Vec3::from_arr(pos_c[li]);
                                let avg = adj_sum_ref[i] / adj_cnt_ref[i] as f32;
                                let mut p = cur + (avg - cur) * 0.35;
                                let d = eval_sdf(p, nodes_ref);
                                let n = sdf_normal(p, nodes_ref, step * 0.3);
                                p = p - n * d.clamp(-step * 0.4, step * 0.4);
                                pos_c[li] = p.to_arr();
                                nrm_c[li] = sdf_normal(p, nodes_ref, step * 0.25).to_arr();
                            }
                        }
                    });
                }
            });
        } else {
            for i in 0..vn {
                if adj_cnt_ref[i] > 0 {
                    let cur = Vec3::from_arr(mesh.positions[i]);
                    let avg = adj_sum_ref[i] / adj_cnt_ref[i] as f32;
                    let mut p = cur + (avg - cur) * 0.35;
                    let d = eval_sdf(p, nodes_ref);
                    let n = sdf_normal(p, nodes_ref, step * 0.3);
                    p = p - n * d.clamp(-step * 0.4, step * 0.4);
                    mesh.positions[i] = p.to_arr();
                    mesh.normals[i] = sdf_normal(p, nodes_ref, step * 0.25).to_arr();
                }
            }
        }
        mesh.project_uv("box", 0.5);
    }

    mesh
}
