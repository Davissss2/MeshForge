// MeshForge AAA Organic & Hard-Surface Sculpting Engine (Sparse-Brick Implicit SDF + Surface Nets/Sharp-Snap)
// Supports res up to 128 via coarse 4x4x4 brick culling, sharp=1 edge-plane snap,
// cyl/hex/shell/twist/bend, finite domain repeat (`rep:nx,ny,nz:sx,sy,sz`), polar symmetry (`polar:n[,x|y|z]`),
// and per-node `#hex` smooth-blended vertex colors!

use std::cell::UnsafeCell;

use crate::math::{Vec2, Vec3};
use crate::mesh::Mesh;
use crate::textures::hex_to_rgb_f32;

#[derive(Clone, Copy)]
struct SyncMutPtr<T>(*mut T);
unsafe impl<T: Send> Send for SyncMutPtr<T> {}
unsafe impl<T: Send> Sync for SyncMutPtr<T> {}
impl<T> SyncMutPtr<T> {
    #[inline]
    fn ptr(self) -> *mut T { self.0 }
}

struct SliceSlots<T>(Vec<UnsafeCell<T>>);
unsafe impl<T: Send> Sync for SliceSlots<T> {}
impl<T> SliceSlots<T> {
    fn new(n: usize, init: impl Fn() -> T) -> Self {
        Self((0..n).map(|_| UnsafeCell::new(init())).collect())
    }
    #[inline]
    unsafe fn get_mut(&self, i: usize) -> &mut T {
        &mut *self.0[i].get()
    }
}

#[derive(Clone, Debug)]
pub enum SdfShape {
    Sphere { c: Vec3, r: f32 },
    Ellipsoid { c: Vec3, r: Vec3 },
    Box { c: Vec3, h: Vec3, bevel: f32 },
    Capsule { a: Vec3, b: Vec3, r: f32 },
    TaperCap { a: Vec3, b: Vec3, ra: f32, rb: f32 },
    Torus { c: Vec3, r_maj: f32, r_min: f32 },
    Cone { c: Vec3, r: f32, h: f32 },
    Cylinder { c: Vec3, r: f32, h: f32, bevel: f32 },
    HexPrism { c: Vec3, r: f32, h: f32 },
    Plane { n: Vec3, d: f32 },
}

#[derive(Clone, Copy, Debug)]
pub enum SdfOp {
    Union,
    SmoothUnion(f32),
    ChamferUnion(f32),
    Sub,
    SmoothSub(f32),
    ChamferSub(f32),
    Inter,
    SmoothInter(f32),
}

#[derive(Clone, Debug)]
pub struct SdfNode {
    pub op: SdfOp,
    pub shape: SdfShape,
    pub sym: u8,
    pub rot_deg: [f32; 3],
    pub color: Option<[f32; 3]>,
    pub rep_count: [u32; 3],
    pub rep_spacing: [f32; 3],
    pub polar_n: u32,
    pub polar_axis: u8,
    pub onion: f32,
}

#[derive(Clone, Copy, Default)]
struct SdfGlobals {
    noise_amp: f32,
    noise_freq: f32,
    noise_seed: i32,
    shell: f32,
    twist_rad: f32,
    bend_rad: f32,
    sharp: bool,
    has_colors: bool,
}

#[inline]
fn smin_with_h(a: f32, b: f32, k: f32) -> (f32, f32) {
    if k <= 1e-5 {
        return if a <= b { (a, 0.0) } else { (b, 1.0) };
    }
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    let d = b + (a - b) * h - k * h * (1.0 - h);
    (d, 1.0 - h)
}

#[inline]
fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin_with_h(-a, -b, k).0
}

#[inline]
fn chamfer_union(a: f32, b: f32, r: f32) -> f32 {
    a.min(b).min((a - r + b) * std::f32::consts::FRAC_1_SQRT_2)
}

#[inline]
fn chamfer_sub(a: f32, b: f32, r: f32) -> f32 {
    a.max(-b).max((a + r - b) * std::f32::consts::FRAC_1_SQRT_2)
}

#[derive(Clone, Copy)]
enum CompiledShape {
    Sphere { c: Vec3, r: f32 },
    Ellipsoid { c: Vec3, inv_r: Vec3, inv_r2: Vec3, min_r: f32 },
    Box { c: Vec3, inner: Vec3, bevel: f32 },
    Capsule { a: Vec3, ba: Vec3, inv_ba2: f32, r: f32 },
    TaperCap { a: Vec3, ba: Vec3, inv_ba2: f32, ra: f32, dr: f32 },
    Torus { c: Vec3, r_maj: f32, r_min: f32 },
    Cone { c: Vec3, r: f32, half_h: f32 },
    Cylinder { c: Vec3, r: f32, half_h: f32, bevel: f32 },
    HexPrism { c: Vec3, r: f32, half_h: f32 },
    Plane { n: Vec3, d: f32 },
}

#[derive(Clone, Copy)]
struct CompiledNode {
    op: SdfOp,
    shape: CompiledShape,
    sym: u8,
    has_rep: bool,
    rep_count: [u32; 3],
    rep_spacing: [f32; 3],
    polar_n: u32,
    polar_axis: u8,
    onion: f32,
    has_rot: bool,
    pivot: Vec3,
    inv_rot: [f32; 9],
    bmin: Vec3,
    bmax: Vec3,
    unbounded: bool,
    color: [f32; 3],
    has_color: bool,
}

fn inv_euler_mat3(deg: [f32; 3]) -> [f32; 9] {
    let (sx, cx) = deg[0].to_radians().sin_cos();
    let (sy, cy) = deg[1].to_radians().sin_cos();
    let (sz, cz) = deg[2].to_radians().sin_cos();
    [
        cy * cz + sy * sx * sz, cx * sz, -sy * cz + cy * sx * sz,
        -cy * sz + sy * sx * cz, cx * cz, sy * sz + cy * sx * cz,
        sy * cx, -sx, cy * cx,
    ]
}

#[inline]
fn mul_mat3_vec(m: &[f32; 9], v: Vec3) -> Vec3 {
    Vec3::new(
        m[0] * v.x + m[1] * v.y + m[2] * v.z,
        m[3] * v.x + m[4] * v.y + m[5] * v.z,
        m[6] * v.x + m[7] * v.y + m[8] * v.z,
    )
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
        SdfShape::Cone { c, r, h } => {
            let hh = h * 0.5;
            (c - Vec3::new(r, hh, r), c + Vec3::new(r, hh, r))
        }
        SdfShape::Cylinder { c, r, h, .. } => {
            let hh = h * 0.5;
            (c - Vec3::new(r, hh, r), c + Vec3::new(r, hh, r))
        }
        SdfShape::HexPrism { c, r, h } => {
            let hh = h * 0.5;
            let ex = r * 1.16;
            (c - Vec3::new(ex, hh, ex), c + Vec3::new(ex, hh, ex))
        }
        SdfShape::Plane { .. } => (Vec3::ZERO, Vec3::ZERO),
    }
}

fn compile_nodes(nodes: &[SdfNode]) -> Vec<CompiledNode> {
    nodes.iter().map(|n| {
        let (mut bmin, mut bmax) = shape_bounds(&n.shape);
        let unbounded = matches!(n.shape, SdfShape::Plane { .. });
        let pivot = (bmin + bmax) * 0.5;
        let has_rot = n.rot_deg.iter().any(|&a| a.abs() > 1e-3);
        let inv_rot = if has_rot {
            let rad = (bmax - bmin).len() * 0.5;
            bmin = pivot - Vec3::new(rad, rad, rad);
            bmax = pivot + Vec3::new(rad, rad, rad);
            inv_euler_mat3(n.rot_deg)
        } else {
            [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
        };
        if (n.sym & 1) != 0 { let m = bmin.x.abs().max(bmax.x.abs()); bmin.x = -m; bmax.x = m; }
        if (n.sym & 2) != 0 { let m = bmin.y.abs().max(bmax.y.abs()); bmin.y = -m; bmax.y = m; }
        if (n.sym & 4) != 0 { let m = bmin.z.abs().max(bmax.z.abs()); bmin.z = -m; bmax.z = m; }
        if n.polar_n >= 2 {
            match n.polar_axis {
                0 => {
                    let rmax = bmin.y.abs().max(bmax.y.abs()).hypot(bmin.z.abs().max(bmax.z.abs()));
                    bmin.y = -rmax; bmax.y = rmax;
                    bmin.z = -rmax; bmax.z = rmax;
                }
                2 => {
                    let rmax = bmin.x.abs().max(bmax.x.abs()).hypot(bmin.y.abs().max(bmax.y.abs()));
                    bmin.x = -rmax; bmax.x = rmax;
                    bmin.y = -rmax; bmax.y = rmax;
                }
                _ => {
                    let rmax = bmin.x.abs().max(bmax.x.abs()).hypot(bmin.z.abs().max(bmax.z.abs()));
                    bmin.x = -rmax; bmax.x = rmax;
                    bmin.z = -rmax; bmax.z = rmax;
                }
            }
        }
        let has_rep = (n.rep_count[0] > 1 && n.rep_spacing[0] > 1e-5)
            || (n.rep_count[1] > 1 && n.rep_spacing[1] > 1e-5)
            || (n.rep_count[2] > 1 && n.rep_spacing[2] > 1e-5);
        if has_rep {
            if n.rep_count[0] > 1 && n.rep_spacing[0] > 1e-5 {
                let s = (n.rep_count[0] - 1) as f32 * 0.5 * n.rep_spacing[0];
                bmin.x -= s; bmax.x += s;
            }
            if n.rep_count[1] > 1 && n.rep_spacing[1] > 1e-5 {
                let s = (n.rep_count[1] - 1) as f32 * 0.5 * n.rep_spacing[1];
                bmin.y -= s; bmax.y += s;
            }
            if n.rep_count[2] > 1 && n.rep_spacing[2] > 1e-5 {
                let s = (n.rep_count[2] - 1) as f32 * 0.5 * n.rep_spacing[2];
                bmin.z -= s; bmax.z += s;
            }
        }
        if n.onion > 1e-5 {
            let o = n.onion;
            bmin = bmin - Vec3::new(o, o, o);
            bmax = bmax + Vec3::new(o, o, o);
        }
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
            SdfShape::Cone { c, r, h } => CompiledShape::Cone { c, r: r.max(0.01), half_h: (h * 0.5).max(0.01) },
            SdfShape::Cylinder { c, r, h, bevel } => {
                let b = bevel.clamp(0.0, (r * 0.45).min(h * 0.45));
                CompiledShape::Cylinder { c, r: (r - b).max(0.005), half_h: (h * 0.5 - b).max(0.005), bevel: b }
            }
            SdfShape::HexPrism { c, r, h } => CompiledShape::HexPrism { c, r: r.max(0.01), half_h: (h * 0.5).max(0.01) },
            SdfShape::Plane { n, d } => CompiledShape::Plane { n: n.norm(), d },
        };
        CompiledNode {
            op: n.op, shape, sym: n.sym,
            has_rep, rep_count: n.rep_count, rep_spacing: n.rep_spacing,
            polar_n: n.polar_n, polar_axis: n.polar_axis, onion: n.onion,
            has_rot, pivot, inv_rot, bmin, bmax, unbounded,
            color: n.color.unwrap_or([1.0, 1.0, 1.0]),
            has_color: n.color.is_some(),
        }
    }).collect()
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
        CompiledShape::Cone { c, r, half_h } => {
            let q = p - c;
            let qx = (q.x * q.x + q.z * q.z).sqrt();
            let k2x = -r;
            let k2y = 2.0 * half_h;
            let ca_x = qx - qx.min(if q.y < 0.0 { r } else { 0.0 });
            let ca_y = q.y.abs() - half_h;
            let t = (-qx * k2x + (half_h - q.y) * k2y) / (k2x * k2x + k2y * k2y).max(1e-6);
            let tc = t.clamp(0.0, 1.0);
            let cb_x = qx + k2x * tc;
            let cb_y = q.y - half_h + k2y * tc;
            let s = if cb_x < 0.0 && ca_y < 0.0 { -1.0 } else { 1.0 };
            s * (ca_x * ca_x + ca_y * ca_y).min(cb_x * cb_x + cb_y * cb_y).sqrt()
        }
        CompiledShape::Cylinder { c, r, half_h, bevel } => {
            let q = p - c;
            let dx = (q.x * q.x + q.z * q.z).sqrt() - r;
            let dy = q.y.abs() - half_h;
            let out = Vec3::new(dx.max(0.0), dy.max(0.0), 0.0).len();
            let inside = dx.max(dy).min(0.0);
            out + inside - bevel
        }
        CompiledShape::HexPrism { c, r, half_h } => {
            let q = p - c;
            let mut px = q.x.abs();
            let mut pz = q.z.abs();
            let kx = -0.8660254f32;
            let ky = 0.5f32;
            let kz = 0.57735027f32;
            let m = 2.0 * (kx * px + ky * pz).min(0.0);
            px -= m * kx;
            pz -= m * ky;
            let dx = (px - px.clamp(-kz * r, kz * r)).hypot(pz - r) * (pz - r).signum();
            let dy = q.y.abs() - half_h;
            dx.max(dy).min(0.0) + dx.max(0.0).hypot(dy.max(0.0))
        }
        CompiledShape::Plane { n, d } => p.dot(n) - d,
    }
}

#[inline]
fn hash3_f(ix: i32, iy: i32, iz: i32, seed: i32) -> f32 {
    let mut n = ix.wrapping_mul(374761393)
        .wrapping_add(iy.wrapping_mul(668265263))
        .wrapping_add(iz.wrapping_mul(2147483647))
        .wrapping_add(seed.wrapping_mul(1597334677));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) & 0x7fffffff) as f32 / 2147483647.0
}

fn sdf_noise3(p: Vec3, seed: i32) -> f32 {
    let (ix, iy, iz) = (p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
    let (fx, fy, fz) = (p.x - ix as f32, p.y - iy as f32, p.z - iz as f32);
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let uz = fz * fz * (3.0 - 2.0 * fz);
    let x00 = hash3_f(ix, iy, iz, seed) + (hash3_f(ix + 1, iy, iz, seed) - hash3_f(ix, iy, iz, seed)) * ux;
    let x10 = hash3_f(ix, iy + 1, iz, seed) + (hash3_f(ix + 1, iy + 1, iz, seed) - hash3_f(ix, iy + 1, iz, seed)) * ux;
    let x01 = hash3_f(ix, iy, iz + 1, seed) + (hash3_f(ix + 1, iy, iz + 1, seed) - hash3_f(ix, iy, iz + 1, seed)) * ux;
    let x11 = hash3_f(ix, iy + 1, iz + 1, seed) + (hash3_f(ix + 1, iy + 1, iz + 1, seed) - hash3_f(ix, iy + 1, iz + 1, seed)) * ux;
    let y0 = x00 + (x10 - x00) * uy;
    let y1 = x01 + (x11 - x01) * uy;
    (y0 + (y1 - y0) * uz) * 2.0 - 1.0
}

#[inline]
fn warp_domain(mut p: Vec3, g: SdfGlobals) -> Vec3 {
    if g.twist_rad.abs() > 1e-4 {
        let (s, c) = (g.twist_rad * p.y).sin_cos();
        p = Vec3::new(p.x * c - p.z * s, p.y, p.x * s + p.z * c);
    }
    if g.bend_rad.abs() > 1e-4 {
        let (s, c) = (g.bend_rad * p.y).sin_cos();
        p = Vec3::new(p.x * c - p.y * s, p.x * s + p.y * c, p.z);
    }
    p
}

#[inline]
fn fold_rep_axis(v: f32, count: u32, spacing: f32) -> f32 {
    if count <= 1 || spacing <= 1e-5 {
        return v;
    }
    let half = (count - 1) as f32 * 0.5;
    let id = if count % 2 == 1 {
        (v / spacing).round().clamp(-half, half)
    } else {
        ((v / spacing - 0.5).round() + 0.5).clamp(-half, half)
    };
    v - spacing * id
}

#[inline]
fn apply_node_domain(mut q: Vec3, n: &CompiledNode) -> Vec3 {
    if n.has_rep {
        q.x = fold_rep_axis(q.x, n.rep_count[0], n.rep_spacing[0]);
        q.y = fold_rep_axis(q.y, n.rep_count[1], n.rep_spacing[1]);
        q.z = fold_rep_axis(q.z, n.rep_count[2], n.rep_spacing[2]);
    }
    if n.polar_n >= 2 {
        let sector = std::f32::consts::TAU / n.polar_n as f32;
        let half_s = sector * 0.5;
        match n.polar_axis {
            0 => {
                let ang = q.z.atan2(q.y);
                let a = (ang + half_s).rem_euclid(sector) - half_s;
                let r = q.y.hypot(q.z);
                q.y = r * a.cos();
                q.z = r * a.sin();
            }
            2 => {
                let ang = q.y.atan2(q.x);
                let a = (ang + half_s).rem_euclid(sector) - half_s;
                let r = q.x.hypot(q.y);
                q.x = r * a.cos();
                q.y = r * a.sin();
            }
            _ => {
                let ang = q.z.atan2(q.x);
                let a = (ang + half_s).rem_euclid(sector) - half_s;
                let r = q.x.hypot(q.z);
                q.x = r * a.cos();
                q.z = r * a.sin();
            }
        }
    }
    if n.sym != 0 {
        if (n.sym & 1) != 0 { q.x = q.x.abs(); }
        if (n.sym & 2) != 0 { q.y = q.y.abs(); }
        if (n.sym & 4) != 0 { q.z = q.z.abs(); }
    }
    if n.has_rot {
        q = mul_mat3_vec(&n.inv_rot, q - n.pivot) + n.pivot;
    }
    q
}

#[inline]
fn eval_sdf(raw_p: Vec3, nodes: &[CompiledNode], g: SdfGlobals) -> f32 {
    let p = warp_domain(raw_p, g);
    let mut d = 1e6f32;
    for (i, n) in nodes.iter().enumerate() {
        if i > 0 && !n.unbounded {
            match n.op {
                SdfOp::Union => {
                    if d > 0.0 && aabb_dist_sq(p, n.bmin, n.bmax) >= d * d { continue; }
                }
                SdfOp::SmoothUnion(k) | SdfOp::ChamferUnion(k) => {
                    let lim = d + k;
                    if lim > 0.0 && aabb_dist_sq(p, n.bmin, n.bmax) >= lim * lim { continue; }
                }
                SdfOp::Sub => {
                    if aabb_dist_sq(p, n.bmin, n.bmax) > 0.0 && d >= 0.0 { continue; }
                }
                SdfOp::SmoothSub(k) | SdfOp::ChamferSub(k) => {
                    if d > k && aabb_dist_sq(p, n.bmin, n.bmax) > k * k { continue; }
                }
                SdfOp::Inter | SdfOp::SmoothInter(_) => {}
            }
        }
        let q = apply_node_domain(p, n);
        let mut dn = eval_compiled_shape(q, &n.shape);
        if n.onion > 1e-5 {
            dn = dn.abs() - n.onion;
        }
        if i == 0 {
            d = dn;
            continue;
        }
        d = match n.op {
            SdfOp::Union => d.min(dn),
            SdfOp::SmoothUnion(k) => smin_with_h(d, dn, k).0,
            SdfOp::ChamferUnion(k) => chamfer_union(d, dn, k),
            SdfOp::Sub => d.max(-dn),
            SdfOp::SmoothSub(k) => smax(d, -dn, k),
            SdfOp::ChamferSub(k) => chamfer_sub(d, dn, k),
            SdfOp::Inter => d.max(dn),
            SdfOp::SmoothInter(k) => smax(d, dn, k),
        };
    }
    if g.shell > 1e-4 {
        d = d.abs() - g.shell;
    }
    if g.noise_amp.abs() > 1e-5 && d.abs() < g.noise_amp.abs() * 3.0 + 0.35 {
        let f1 = sdf_noise3(p * g.noise_freq, g.noise_seed);
        let f2 = sdf_noise3(p * (g.noise_freq * 2.07), g.noise_seed.wrapping_add(17)) * 0.5;
        d += (f1 + f2) * 0.666 * g.noise_amp;
    }
    d
}

/// Evaluate blended per-node RGB color at a surface point `raw_p`.
fn eval_sdf_color(raw_p: Vec3, nodes: &[CompiledNode], g: SdfGlobals) -> [f32; 3] {
    let p = warp_domain(raw_p, g);
    let mut d = 1e6f32;
    let mut col = [1.0f32, 1.0, 1.0];
    for (i, n) in nodes.iter().enumerate() {
        if i > 0 && !n.unbounded {
            match n.op {
                SdfOp::Union if d > 0.0 && aabb_dist_sq(p, n.bmin, n.bmax) >= d * d => continue,
                SdfOp::SmoothUnion(k) | SdfOp::ChamferUnion(k) if d + k > 0.0 && aabb_dist_sq(p, n.bmin, n.bmax) >= (d + k) * (d + k) => continue,
                SdfOp::Sub if aabb_dist_sq(p, n.bmin, n.bmax) > 0.0 && d >= 0.0 => continue,
                SdfOp::SmoothSub(k) | SdfOp::ChamferSub(k) if d > k && aabb_dist_sq(p, n.bmin, n.bmax) > k * k => continue,
                _ => {}
            }
        }
        let q = apply_node_domain(p, n);
        let mut dn = eval_compiled_shape(q, &n.shape);
        if n.onion > 1e-5 {
            dn = dn.abs() - n.onion;
        }
        let nc = if n.has_color { n.color } else { col };
        if i == 0 {
            d = dn;
            col = n.color;
            continue;
        }
        match n.op {
            SdfOp::Union => {
                if dn < d { d = dn; if n.has_color { col = nc; } }
            }
            SdfOp::SmoothUnion(k) => {
                let (nd, w) = smin_with_h(d, dn, k);
                d = nd;
                if n.has_color {
                    col = [
                        col[0] + (nc[0] - col[0]) * w,
                        col[1] + (nc[1] - col[1]) * w,
                        col[2] + (nc[2] - col[2]) * w,
                    ];
                }
            }
            SdfOp::ChamferUnion(k) => {
                let w = ((d - dn) / k.max(1e-5) * 0.5 + 0.5).clamp(0.0, 1.0);
                d = chamfer_union(d, dn, k);
                if n.has_color {
                    col = [
                        col[0] + (nc[0] - col[0]) * w,
                        col[1] + (nc[1] - col[1]) * w,
                        col[2] + (nc[2] - col[2]) * w,
                    ];
                }
            }
            SdfOp::Sub => {
                if -dn > d { d = -dn; if n.has_color { col = nc; } }
            }
            SdfOp::SmoothSub(k) => {
                let (_, w) = smin_with_h(-d, dn, k);
                d = smax(d, -dn, k);
                if n.has_color {
                    col = [
                        col[0] + (nc[0] - col[0]) * w,
                        col[1] + (nc[1] - col[1]) * w,
                        col[2] + (nc[2] - col[2]) * w,
                    ];
                }
            }
            SdfOp::ChamferSub(k) => {
                let w = ((-dn - d) / k.max(1e-5) * 0.5 + 0.5).clamp(0.0, 1.0);
                d = chamfer_sub(d, dn, k);
                if n.has_color {
                    col = [
                        col[0] + (nc[0] - col[0]) * w,
                        col[1] + (nc[1] - col[1]) * w,
                        col[2] + (nc[2] - col[2]) * w,
                    ];
                }
            }
            SdfOp::Inter => {
                if dn > d { d = dn; if n.has_color { col = nc; } }
            }
            SdfOp::SmoothInter(k) => {
                let (_, w) = smin_with_h(-d, -dn, k);
                d = smax(d, dn, k);
                if n.has_color {
                    col = [
                        col[0] + (nc[0] - col[0]) * w,
                        col[1] + (nc[1] - col[1]) * w,
                        col[2] + (nc[2] - col[2]) * w,
                    ];
                }
            }
        }
    }
    col
}

#[inline]
fn sdf_normal(p: Vec3, nodes: &[CompiledNode], g: SdfGlobals, eps: f32) -> Vec3 {
    let e = eps * 0.57735027;
    let d0 = eval_sdf(p + Vec3::new( e, -e, -e), nodes, g);
    let d1 = eval_sdf(p + Vec3::new(-e, -e,  e), nodes, g);
    let d2 = eval_sdf(p + Vec3::new(-e,  e, -e), nodes, g);
    let d3 = eval_sdf(p + Vec3::new( e,  e,  e), nodes, g);
    Vec3::new(d0 - d1 - d2 + d3, -d0 - d1 + d2 + d3, -d0 + d1 - d2 + d3).norm()
}

#[allow(dead_code)]
pub fn parse_sdf_recipe(recipe: &str) -> Vec<SdfNode> {
    parse_sdf_recipe_ex(recipe).0
}

/// Parse compact SDF recipe string into nodes + global config.
/// Supported stateful domain operators (apply to subsequent nodes until reset):
/// - `sym=x|y|z` (mirror symmetry; `sym=0` clears)
/// - `rep:nx,ny,nz:sx,sy,sz` (finite domain repeat: counts `nx,ny,nz` with spacing `sx,sy,sz`; also `rep:nx,ny,nz,sx,sy,sz`; `rep:0` clears)
/// - `polar:n[,x|y|z]` (N-fold polar symmetry around Y/X/Z axis, default Y; `polar:0` clears)
fn parse_sdf_recipe_ex(recipe: &str) -> (Vec<SdfNode>, SdfGlobals) {
    let mut nodes = Vec::new();
    let mut active_sym: u8 = 0;
    let mut active_rep_count: [u32; 3] = [1, 1, 1];
    let mut active_rep_spacing: [f32; 3] = [0.0, 0.0, 0.0];
    let mut active_polar_n: u32 = 0;
    let mut active_polar_axis: u8 = 1;
    let mut g_cfg = SdfGlobals::default();
    for raw in recipe.split('|').filter(|s| !s.trim().is_empty()) {
        let mut s = raw.trim();
        let sl = s.to_lowercase();
        if let Some(rest) = sl.strip_prefix("sym=").or_else(|| sl.strip_prefix("sym:")) {
            active_sym = 0;
            if rest.contains('x') { active_sym |= 1; }
            if rest.contains('y') { active_sym |= 2; }
            if rest.contains('z') { active_sym |= 4; }
            continue;
        }
        if let Some(rest) = sl.strip_prefix("rep:").or_else(|| sl.strip_prefix("rep=")) {
            let rtrim = rest.trim();
            if rtrim.is_empty() || rtrim == "0" || rtrim == "off" || rtrim == "none" {
                active_rep_count = [1, 1, 1];
                active_rep_spacing = [0.0, 0.0, 0.0];
            } else if let Some((cnt_s, sp_s)) = rtrim.split_once(':') {
                let c: Vec<f32> = cnt_s.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                let sp: Vec<f32> = sp_s.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                active_rep_count = [
                    c.first().copied().unwrap_or(1.0).round().clamp(1.0, 64.0) as u32,
                    c.get(1).copied().unwrap_or(1.0).round().clamp(1.0, 64.0) as u32,
                    c.get(2).copied().unwrap_or(1.0).round().clamp(1.0, 64.0) as u32,
                ];
                let sp0 = sp.first().copied().unwrap_or(0.0).abs();
                active_rep_spacing = [
                    sp0,
                    sp.get(1).copied().unwrap_or(sp0).abs(),
                    sp.get(2).copied().unwrap_or(sp0).abs(),
                ];
            } else {
                let a: Vec<f32> = rtrim.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                if a.len() >= 6 {
                    active_rep_count = [
                        a[0].round().clamp(1.0, 64.0) as u32,
                        a[1].round().clamp(1.0, 64.0) as u32,
                        a[2].round().clamp(1.0, 64.0) as u32,
                    ];
                    active_rep_spacing = [a[3].abs(), a[4].abs(), a[5].abs()];
                }
            }
            continue;
        }
        if let Some(rest) = sl.strip_prefix("polar:").or_else(|| sl.strip_prefix("polar=")) {
            let rtrim = rest.trim();
            if rtrim.is_empty() || rtrim == "0" || rtrim == "1" || rtrim == "off" || rtrim == "none" {
                active_polar_n = 0;
                active_polar_axis = 1;
            } else {
                let mut parts = rtrim.split(',');
                let n_val = parts.next().and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(0.0);
                let n_clamped = n_val.round().clamp(0.0, 64.0) as u32;
                active_polar_n = if n_clamped >= 2 { n_clamped } else { 0 };
                active_polar_axis = match parts.next().map(|a| a.trim()) {
                    Some("x") => 0,
                    Some("z") => 2,
                    _ => 1,
                };
            }
            continue;
        }
        if let Some(rest) = sl.strip_prefix("noise:") {
            let a: Vec<f32> = rest.split(',').filter_map(|v| v.trim().parse().ok()).collect();
            g_cfg.noise_amp = a.first().copied().unwrap_or(0.04).clamp(-0.35, 0.35);
            g_cfg.noise_freq = a.get(1).copied().unwrap_or(3.0).clamp(0.2, 24.0);
            g_cfg.noise_seed = a.get(2).copied().unwrap_or(7.0) as i32;
            continue;
        }
        if let Some(rest) = sl.strip_prefix("shell:").or_else(|| sl.strip_prefix("shell=")) {
            g_cfg.shell = rest.trim().parse::<f32>().unwrap_or(0.04).clamp(0.0, 0.5);
            continue;
        }
        // Standalone `onion:t` hollows the composed SDF; `onion:t:<shape>` is handled per-node below
        if let Some(rest) = sl.strip_prefix("onion:").or_else(|| sl.strip_prefix("onion=")) {
            if !rest.contains(':') {
                g_cfg.shell = rest.trim().parse::<f32>().unwrap_or(0.04).clamp(0.0, 0.5);
                continue;
            }
        }
        if let Some(rest) = sl.strip_prefix("twist:").or_else(|| sl.strip_prefix("twist=")) {
            g_cfg.twist_rad = rest.trim().parse::<f32>().unwrap_or(0.0).to_radians();
            continue;
        }
        if let Some(rest) = sl.strip_prefix("bend:").or_else(|| sl.strip_prefix("bend=")) {
            g_cfg.bend_rad = rest.trim().parse::<f32>().unwrap_or(0.0).to_radians();
            continue;
        }
        if sl == "sharp" || sl == "sharp=1" || sl == "sharp:1" {
            g_cfg.sharp = true;
            continue;
        }

        let mut op = SdfOp::SmoothUnion(0.15);
        if s.len() >= 8 && s[..8].eq_ignore_ascii_case("chamfer+") {
            if let Some((k_s, tail)) = s[8..].split_once(':') {
                op = SdfOp::ChamferUnion(k_s.trim().parse::<f32>().unwrap_or(0.10).max(0.001));
                s = tail;
            }
        } else if s.len() >= 8 && s[..8].eq_ignore_ascii_case("chamfer-") {
            if let Some((k_s, tail)) = s[8..].split_once(':') {
                op = SdfOp::ChamferSub(k_s.trim().parse::<f32>().unwrap_or(0.10).max(0.001));
                s = tail;
            }
        } else if let Some(rest) = s.strip_prefix("s+") {
            if let Some((k_s, tail)) = rest.split_once(':') {
                op = SdfOp::SmoothUnion(k_s.parse().unwrap_or(0.15));
                s = tail;
            }
        } else if let Some(rest) = s.strip_prefix("s-") {
            if let Some((k_s, tail)) = rest.split_once(':') {
                op = SdfOp::SmoothSub(k_s.parse().unwrap_or(0.12));
                s = tail;
            }
        } else if let Some(rest) = s.strip_prefix("s&") {
            if let Some((k_s, tail)) = rest.split_once(':') {
                op = SdfOp::SmoothInter(k_s.parse().unwrap_or(0.12));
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

        // Optional per-node hollow shell wrapper `onion:t:<shape>`
        let mut node_onion = 0.0f32;
        if s.len() >= 6 && s[..6].eq_ignore_ascii_case("onion:") {
            if let Some((t_s, tail)) = s[6..].split_once(':') {
                node_onion = t_s.trim().parse::<f32>().unwrap_or(0.04).clamp(0.0, 0.5);
                s = tail;
            }
        }

        // Optional per-node `#hex` color suffix
        let (s_no_col, color) = if let Some((left, hex_part)) = s.split_once('#') {
            let hex_tok = hex_part.split('@').next().unwrap_or(hex_part).trim();
            let rest_rot = hex_part.split_once('@').map(|(_, r)| format!("@{}", r)).unwrap_or_default();
            g_cfg.has_colors = true;
            (format!("{}{}", left, rest_rot), Some(hex_to_rgb_f32(&format!("#{}", hex_tok))))
        } else {
            (s.to_string(), None)
        };

        let (shape_part, rot_deg) = if let Some((left, rstr)) = s_no_col.split_once('@') {
            let r: Vec<f32> = rstr.split(',').filter_map(|v| v.trim().parse().ok()).collect();
            (left, [r.first().copied().unwrap_or(0.0), r.get(1).copied().unwrap_or(0.0), r.get(2).copied().unwrap_or(0.0)])
        } else {
            (s_no_col.as_str(), [0.0; 3])
        };

        let Some((kind, arg_s)) = shape_part.split_once(':') else { continue };
        // Compact organic SDF spline stroke: `spline:x0,y0,z0,r0;x1,y1,z1,r1;...` -> smooth-unioned TaperCap chain
        if kind.trim().eq_ignore_ascii_case("spline") {
            let pts: Vec<[f32; 4]> = arg_s
                .split(';')
                .filter_map(|seg| {
                    let nums: Vec<f32> = seg.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                    if nums.len() >= 3 {
                        Some([nums[0], nums[1], nums[2], nums.get(3).copied().unwrap_or(0.15)])
                    } else { None }
                })
                .collect();
            for w in pts.windows(2) {
                nodes.push(SdfNode {
                    op,
                    shape: SdfShape::TaperCap {
                        a: Vec3::new(w[0][0], w[0][1], w[0][2]),
                        b: Vec3::new(w[1][0], w[1][1], w[1][2]),
                        ra: w[0][3],
                        rb: w[1][3],
                    },
                    sym: active_sym,
                    rot_deg,
                    color,
                    rep_count: active_rep_count,
                    rep_spacing: active_rep_spacing,
                    polar_n: active_polar_n,
                    polar_axis: active_polar_axis,
                    onion: node_onion,
                });
            }
            continue;
        }
        let a: Vec<f32> = arg_s.split(',').filter_map(|v| v.trim().parse().ok()).collect();
        let g = |i: usize, def: f32| a.get(i).copied().unwrap_or(def);

        let shape = match kind.trim().to_lowercase().as_str() {
            "sph" | "sphere" => SdfShape::Sphere { c: Vec3::new(g(0, 0.0), g(1, 0.0), g(2, 0.0)), r: g(3, 0.5) },
            "ell" | "ellipsoid" => SdfShape::Ellipsoid {
                c: Vec3::new(g(0, 0.0), g(1, 0.0), g(2, 0.0)),
                r: Vec3::new(g(3, 0.6), g(4, 0.5), g(5, 0.6)),
            },
            "box" | "rbox" => SdfShape::Box {
                c: Vec3::new(g(0, 0.0), g(1, 0.0), g(2, 0.0)),
                h: Vec3::new(g(3, 0.5), g(4, 0.5), g(5, 0.5)),
                bevel: g(6, 0.06),
            },
            "cap" | "capsule" => {
                if a.len() >= 8 {
                    SdfShape::TaperCap {
                        a: Vec3::new(g(0, 0.0), g(1, 0.0), g(2, 0.0)),
                        b: Vec3::new(g(3, 0.0), g(4, 1.0), g(5, 0.0)),
                        ra: g(6, 0.2), rb: g(7, 0.1),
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
                r_maj: g(3, 0.5), r_min: g(4, 0.12),
            },
            "cone" => SdfShape::Cone { c: Vec3::new(g(0, 0.0), g(1, 0.0), g(2, 0.0)), r: g(3, 0.35), h: g(4, 0.8) },
            "cyl" | "cylinder" => SdfShape::Cylinder {
                c: Vec3::new(g(0, 0.0), g(1, 0.0), g(2, 0.0)),
                r: g(3, 0.35), h: g(4, 0.8), bevel: g(5, 0.03),
            },
            "hex" | "prism" => SdfShape::HexPrism {
                c: Vec3::new(g(0, 0.0), g(1, 0.0), g(2, 0.0)),
                r: g(3, 0.4), h: g(4, 0.8),
            },
            "plane" | "cut" => SdfShape::Plane { n: Vec3::new(g(0, 0.0), g(1, 1.0), g(2, 0.0)), d: g(3, 0.0) },
            _ => continue,
        };
        nodes.push(SdfNode {
            op, shape, sym: active_sym, rot_deg, color,
            rep_count: active_rep_count,
            rep_spacing: active_rep_spacing,
            polar_n: active_polar_n,
            polar_axis: active_polar_axis,
            onion: node_onion,
        });
    }
    (nodes, g_cfg)
}

/// Fast Sparse-Brick Surface Nets with QEF-style sharp-edge snap (`sharp=1`) & multi-color baking!
pub fn build_sdf_mesh(recipe: &str, res: u32) -> Mesh {
    let (raw_nodes, g) = parse_sdf_recipe_ex(recipe);
    if raw_nodes.is_empty() { return Mesh::new(); }
    let nodes = compile_nodes(&raw_nodes);

    let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    for n in &nodes {
        if !n.unbounded && !matches!(n.op, SdfOp::Sub | SdfOp::SmoothSub(_) | SdfOp::ChamferSub(_)) {
            bmin = bmin.min(n.bmin);
            bmax = bmax.max(n.bmax);
        }
    }
    if bmin.x > bmax.x || bmin.y > bmax.y || bmin.z > bmax.z { return Mesh::new(); }
    let extent = bmax - bmin;
    let warp_pad = if g.twist_rad.abs() > 1e-4 || g.bend_rad.abs() > 1e-4 { extent.len() * 0.25 } else { 0.0 };
    let pad = extent.len() * 0.12 + 0.18 + g.noise_amp.abs() + g.shell + warp_pad;
    bmin = bmin - Vec3::new(pad, pad, pad);
    bmax = bmax + Vec3::new(pad, pad, pad);
    let size = bmax - bmin;

    let max_dim = size.x.max(size.y).max(size.z).max(0.01);
    let base_res = res.clamp(16, 128) as f32;
    let step = max_dim / base_res;
    let nx = ((size.x / step).ceil() as usize).clamp(8, 136);
    let ny = ((size.y / step).ceil() as usize).clamp(8, 136);
    let nz = ((size.z / step).ceil() as usize).clamp(8, 136);
    let (sx, sy, sz) = (nx + 1, ny + 1, nz + 1);
    let slice_len = sx * sy;
    let idx3 = |x: usize, y: usize, z: usize| (z * sy + y) * sx + x;

    // Two-level sparse 4x4x4 brick culling: skips 80%+ empty/deep-interior grid nodes at res=96..128!
    let brick = 4usize;
    let bnx = (nx + brick - 1) / brick;
    let bny = (ny + brick - 1) / brick;
    let bnz = (nz + brick - 1) / brick;
    let brick_diag = (brick as f32 * step) * 0.8660254 + step * 1.6 + g.noise_amp.abs() * 2.0;
    let use_bricks = g.twist_rad.abs() < 1e-4 && g.bend_rad.abs() < 1e-4 && nx * ny * nz >= 24_000;

    let mut active_brick = vec![true; bnx * bny * bnz];
    let mut brick_sign = vec![1.0f32; bnx * bny * bnz];
    let nodes_ref = &nodes;
    if use_bricks {
        let ab_ptr = SyncMutPtr(active_brick.as_mut_ptr());
        let bs_ptr = SyncMutPtr(brick_sign.as_mut_ptr());
        crate::pool::parallel_for(bnz, |bz| {
            let cz = bmin.z + ((bz * brick) as f32 + brick as f32 * 0.5) * step;
            let ab_base = ab_ptr.ptr();
            let bs_base = bs_ptr.ptr();
            for by in 0..bny {
                let cy = bmin.y + ((by * brick) as f32 + brick as f32 * 0.5) * step;
                for bx in 0..bnx {
                    let cx = bmin.x + ((bx * brick) as f32 + brick as f32 * 0.5) * step;
                    let d = eval_sdf(Vec3::new(cx, cy, cz), nodes_ref, g);
                    if d.abs() > brick_diag {
                        let bi = (bz * bny + by) * bnx + bx;
                        // SAFETY: Each `bz` slice owns disjoint indices in `active_brick` and `brick_sign`.
                        unsafe {
                            *ab_base.add(bi) = false;
                            *bs_base.add(bi) = if d < 0.0 { -1.0 } else { 1.0 };
                        }
                    }
                }
            }
        });
    }

    let mut field = vec![1.0f32; slice_len * sz];
    let ab_ref = &active_brick;
    let bs_ref = &brick_sign;
    let field_ptr = SyncMutPtr(field.as_mut_ptr());

    crate::pool::parallel_for(sz, |z| {
        let pz = bmin.z + z as f32 * step;
        let bz0 = (z.saturating_sub(1) / brick).min(bnz - 1);
        let bz1 = (z / brick).min(bnz - 1);
        let z_off = z * slice_len;
        let f_base = field_ptr.ptr();
        for y in 0..sy {
            let py = bmin.y + y as f32 * step;
            let by0 = (y.saturating_sub(1) / brick).min(bny - 1);
            let by1 = (y / brick).min(bny - 1);
            let row = z_off + y * sx;
            for x in 0..sx {
                let val = if use_bricks {
                    let bx0 = (x.saturating_sub(1) / brick).min(bnx - 1);
                    let bx1 = (x / brick).min(bnx - 1);
                    let any_act = ab_ref[(bz0 * bny + by0) * bnx + bx0]
                        || ab_ref[(bz0 * bny + by0) * bnx + bx1]
                        || ab_ref[(bz0 * bny + by1) * bnx + bx0]
                        || ab_ref[(bz0 * bny + by1) * bnx + bx1]
                        || ab_ref[(bz1 * bny + by0) * bnx + bx0]
                        || ab_ref[(bz1 * bny + by0) * bnx + bx1]
                        || ab_ref[(bz1 * bny + by1) * bnx + bx0]
                        || ab_ref[(bz1 * bny + by1) * bnx + bx1];
                    if !any_act {
                        bs_ref[(bz1 * bny + by1) * bnx + bx1]
                    } else {
                        let px = bmin.x + x as f32 * step;
                        eval_sdf(Vec3::new(px, py, pz), nodes_ref, g)
                    }
                } else {
                    let px = bmin.x + x as f32 * step;
                    eval_sdf(Vec3::new(px, py, pz), nodes_ref, g)
                };
                // SAFETY: Each `z` slice writes strictly disjoint indices `[z*slice_len .. (z+1)*slice_len]`.
                unsafe { *f_base.add(row + x) = val; }
            }
        }
    });

    const EDGES: [(usize, usize); 12] = [
        (0, 1), (2, 3), (4, 5), (6, 7),
        (0, 2), (1, 3), (4, 6), (5, 7),
        (0, 4), (1, 5), (2, 6), (3, 7),
    ];
    const CORNERS: [(usize, usize, usize); 8] = [
        (0, 0, 0), (1, 0, 0), (0, 1, 0), (1, 1, 0),
        (0, 0, 1), (1, 0, 1), (0, 1, 1), (1, 1, 1),
    ];

    let mut cell_vert = vec![u32::MAX; nx * ny * nz];
    let cidx = |x: usize, y: usize, z: usize| (z * ny + y) * nx + x;
    let mut mesh = Mesh::new();

    // Parallel Surface Nets cell extraction + sharp=1 QEF plane snap per Z-slice
    let field_ref = &field;
    let slice_verts = SliceSlots::new(nz, Vec::<(usize, Vec3, Vec3, [f32; 3])>::new);
    crate::pool::parallel_for(nz, |z| {
        // SAFETY: `parallel_for(nz, ...)` visits each `z` in `0..nz` exactly once on a single worker.
        let out = unsafe { slice_verts.get_mut(z) };
        for y in 0..ny {
            for x in 0..nx {
                if use_bricks && !ab_ref[((z / brick) * bny + (y / brick)) * bnx + (x / brick)] {
                    continue;
                }
                let mut vals = [0.0f32; 8];
                let mut mask = 0u8;
                for (ci, &(dx, dy, dz)) in CORNERS.iter().enumerate() {
                    let v = field_ref[idx3(x + dx, y + dy, z + dz)];
                    vals[ci] = v;
                    if v < 0.0 { mask |= 1 << ci; }
                }
                if mask == 0 || mask == 255 { continue; }

                let mut sum = Vec3::ZERO;
                let mut cnt = 0.0f32;
                let mut cross_pts = [Vec3::ZERO; 12];
                let mut cross_cnt = 0usize;
                for &(a, b) in &EDGES {
                    let (va, vb) = (vals[a], vals[b]);
                    if (va < 0.0) != (vb < 0.0) {
                        let t = (va / (va - vb)).clamp(0.0, 1.0);
                        let (ca, cb) = (CORNERS[a], CORNERS[b]);
                        let cp = Vec3::new(
                            (x as f32 + ca.0 as f32 + (cb.0 as f32 - ca.0 as f32) * t) * step + bmin.x,
                            (y as f32 + ca.1 as f32 + (cb.1 as f32 - ca.1 as f32) * t) * step + bmin.y,
                            (z as f32 + ca.2 as f32 + (cb.2 as f32 - ca.2 as f32) * t) * step + bmin.z,
                        );
                        sum = sum + cp;
                        cnt += 1.0;
                        if g.sharp && cross_cnt < 12 {
                            cross_pts[cross_cnt] = cp;
                            cross_cnt += 1;
                        }
                    }
                }
                if cnt > 0.0 {
                    let mut p = sum / cnt;
                    if g.sharp && cross_cnt >= 3 {
                        // Iterative QEF-like plane projection onto crossing tangent planes -> crisp hard-surface edges!
                        let cmin = Vec3::new(bmin.x + x as f32 * step, bmin.y + y as f32 * step, bmin.z + z as f32 * step);
                        let cmax = cmin + Vec3::new(step, step, step);
                        let mut cnorms = [Vec3::ZERO; 12];
                        for k in 0..cross_cnt {
                            cnorms[k] = sdf_normal(cross_pts[k], nodes_ref, g, step * 0.22);
                        }
                        for _ in 0..4 {
                            let mut force = Vec3::ZERO;
                            for k in 0..cross_cnt {
                                let n = cnorms[k];
                                let err = n.dot(p - cross_pts[k]);
                                force = force - n * err;
                            }
                            p = (p + force * (0.65 / cross_cnt as f32)).max(cmin).min(cmax);
                        }
                    } else {
                        let d = eval_sdf(p, nodes_ref, g);
                        let n = sdf_normal(p, nodes_ref, g, step * 0.35);
                        p = p - n * d.clamp(-step * 0.6, step * 0.6);
                    }
                    let n = sdf_normal(p, nodes_ref, g, step * 0.28);
                    let col = if g.has_colors { eval_sdf_color(p, nodes_ref, g) } else { [1.0, 1.0, 1.0] };
                    out.push((cidx(x, y, z), p, n, col));
                }
            }
        }
    });

    for z in 0..nz {
        // SAFETY: `parallel_for` has completed; we have exclusive sequential access to `slice_verts`.
        let list = unsafe { slice_verts.get_mut(z) };
        for &(cid, p, n, c) in list.iter() {
            let vi = mesh.push_vert(p, n, Vec2::new(p.x * 0.5, p.y * 0.5));
            if g.has_colors {
                mesh.colors.push([c[0], c[1], c[2], 1.0]);
            }
            cell_vert[cid] = vi;
        }
    }

    for z in 1..nz {
        for y in 1..ny {
            for x in 1..nx {
                let v0_neg = field[idx3(x, y, z)] < 0.0;
                if v0_neg != (field[idx3(x + 1, y, z)] < 0.0) {
                    let (a, b, c, d) = (cell_vert[cidx(x, y - 1, z - 1)], cell_vert[cidx(x, y, z - 1)], cell_vert[cidx(x, y, z)], cell_vert[cidx(x, y - 1, z)]);
                    if a != u32::MAX && b != u32::MAX && c != u32::MAX && d != u32::MAX {
                        if v0_neg { mesh.push_quad(a, b, c, d); } else { mesh.push_quad(a, d, c, b); }
                    }
                }
                if v0_neg != (field[idx3(x, y + 1, z)] < 0.0) {
                    let (a, b, c, d) = (cell_vert[cidx(x - 1, y, z - 1)], cell_vert[cidx(x - 1, y, z)], cell_vert[cidx(x, y, z)], cell_vert[cidx(x, y, z - 1)]);
                    if a != u32::MAX && b != u32::MAX && c != u32::MAX && d != u32::MAX {
                        if v0_neg { mesh.push_quad(a, b, c, d); } else { mesh.push_quad(a, d, c, b); }
                    }
                }
                if v0_neg != (field[idx3(x, y, z + 1)] < 0.0) {
                    let (a, b, c, d) = (cell_vert[cidx(x - 1, y - 1, z)], cell_vert[cidx(x, y - 1, z)], cell_vert[cidx(x, y, z)], cell_vert[cidx(x - 1, y, z)]);
                    if a != u32::MAX && b != u32::MAX && c != u32::MAX && d != u32::MAX {
                        if v0_neg { mesh.push_quad(a, b, c, d); } else { mesh.push_quad(a, d, c, b); }
                    }
                }
            }
        }
    }

    let vn = mesh.positions.len();
    if vn > 0 && !g.sharp {
        let mut adj_sum = vec![Vec3::ZERO; vn];
        let mut adj_cnt = vec![0u32; vn];
        for quad in mesh.indices.chunks_exact(6) {
            let (a, b, c, d) = (quad[0] as usize, quad[1] as usize, quad[2] as usize, quad[5] as usize);
            for (u, v) in [(a, b), (b, c), (c, d), (d, a)] {
                let (pu, pv) = (Vec3::from_arr(mesh.positions[u]), Vec3::from_arr(mesh.positions[v]));
                adj_sum[u] = adj_sum[u] + pv; adj_cnt[u] += 1;
                adj_sum[v] = adj_sum[v] + pu; adj_cnt[v] += 1;
            }
        }
        let adj_sum_ref = &adj_sum;
        let adj_cnt_ref = &adj_cnt;
        let pos_ptr = SyncMutPtr(mesh.positions.as_mut_ptr());
        let nrm_ptr = SyncMutPtr(mesh.normals.as_mut_ptr());
        crate::pool::parallel_chunks(vn, 256, |start, end| {
            let p_base = pos_ptr.ptr();
            let n_base = nrm_ptr.ptr();
            for i in start..end {
                if adj_cnt_ref[i] > 0 {
                    // SAFETY: Each (start..end) chunk owns a strictly disjoint vertex slice.
                    let cur = unsafe { Vec3::from_arr(*p_base.add(i)) };
                    let avg = adj_sum_ref[i] / adj_cnt_ref[i] as f32;
                    let mut p = cur + (avg - cur) * 0.35;
                    let d = eval_sdf(p, nodes_ref, g);
                    let n = sdf_normal(p, nodes_ref, g, step * 0.3);
                    p = p - n * d.clamp(-step * 0.4, step * 0.4);
                    let nn = sdf_normal(p, nodes_ref, g, step * 0.25);
                    unsafe {
                        *p_base.add(i) = p.to_arr();
                        *n_base.add(i) = nn.to_arr();
                    }
                }
            }
        });
    }
    if vn > 0 {
        if g.sharp {
            mesh.compute_autosmooth_normals(36.0);
        }
        crate::mesh::ensure_outward_winding(&mut mesh);
        crate::mesh::smart_uv_unwrap(&mut mesh, 66.0, 0.012);
    }
    mesh
}
