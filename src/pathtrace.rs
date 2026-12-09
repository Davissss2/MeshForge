// MeshForge v0.5 — Pure-Rust Multithreaded BVH Monte Carlo Path Tracer ("Mini-Cycles")
// Up to 4K (3840x2160) & 512 spp + Bilinear Albedo/Normal/Roughness Maps + Clearcoat + SSS
// + Albedo-Demodulated Joint-Bilateral À-Trous Denoiser (preserves 100% razor-sharp texture detail!)

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use crate::math::{clamp01, lerp_f32, Vec3};
use crate::scene::{MaterialDef, SceneEngine};
use crate::textures::{encode_png, generate_texture_maps_min_res, hex_to_rgb_f32, TextureMaps};
use crate::vfx::{evaluate_vfx_frame, VfxFrame};

#[inline]
fn srgb_to_lin(c: [f32; 3]) -> [f32; 3] {
    let f = |x: f32| x * (x * (x * 0.305306011 + 0.682171111) + 0.012522878);
    [f(c[0]), f(c[1]), f(c[2])]
}

#[inline]
fn lin_to_srgb_u8(x: f32) -> u8 {
    static LUT: OnceLock<[u8; 1025]> = OnceLock::new();
    let lut = LUT.get_or_init(|| {
        let mut t = [0u8; 1025];
        for i in 0..=1024 {
            t[i] = ((i as f32 / 1024.0).powf(1.0 / 2.2) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        t
    });
    lut[(clamp01(x) * 1024.0) as usize]
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn aces(x: f32) -> f32 {
    ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0)
}

struct Rng(u32);
impl Rng {
    #[inline]
    fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(747796405).wrapping_add(2891336453);
        let word = ((self.0 >> ((self.0 >> 28).wrapping_add(4))) ^ self.0).wrapping_mul(277803737);
        let res = (word >> 22) ^ word;
        (res as f32) * (1.0 / 4294967296.0)
    }
}

#[derive(Clone, Copy)]
struct Aabb {
    mn: Vec3,
    mx: Vec3,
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

struct PtTri {
    p0: Vec3,
    e1: Vec3,
    e2: Vec3,
    n0: Vec3,
    n1: Vec3,
    n2: Vec3,
    wt: Vec3,
    uv0: [f32; 2],
    uv1: [f32; 2],
    uv2: [f32; 2],
    centroid: Vec3,
    mat_idx: usize,
}

struct BvhNode {
    bounds: Aabb,
    left: u32,
    right: u32,
    start: u32,
    count: u32,
}

struct Bvh {
    nodes: Vec<BvhNode>,
    tris: Vec<PtTri>,
}

impl Bvh {
    fn build(mut tris: Vec<PtTri>) -> Self {
        let n = tris.len();
        let mut nodes = Vec::with_capacity(n * 2 + 1);
        if n == 0 { return Self { nodes, tris }; }
        nodes.push(BvhNode { bounds: Aabb::empty(), left: 0, right: 0, start: 0, count: n as u32 });
        Self::subdivide(0, &mut nodes, &mut tris);
        Self { nodes, tris }
    }

    fn compute_bounds(tris: &[PtTri], start: usize, count: usize) -> Aabb {
        let mut bb = Aabb::empty();
        for t in &tris[start..start + count] {
            bb.grow(t.p0);
            bb.grow(t.p0 + t.e1);
            bb.grow(t.p0 + t.e2);
        }
        bb
    }

    fn subdivide(node_idx: usize, nodes: &mut Vec<BvhNode>, tris: &mut [PtTri]) {
        let start = nodes[node_idx].start as usize;
        let count = nodes[node_idx].count as usize;
        let bounds = Self::compute_bounds(tris, start, count);
        nodes[node_idx].bounds = bounds;
        if count <= 4 { return; }

        let ext = bounds.mx - bounds.mn;
        let axis = if ext.x >= ext.y && ext.x >= ext.z { 0 } else if ext.y >= ext.z { 1 } else { 2 };
        let mid_val = match axis {
            0 => (bounds.mn.x + bounds.mx.x) * 0.5,
            1 => (bounds.mn.y + bounds.mx.y) * 0.5,
            _ => (bounds.mn.z + bounds.mx.z) * 0.5,
        };

        let mut i = start;
        let mut j = start + count - 1;
        while i <= j {
            let c = match axis { 0 => tris[i].centroid.x, 1 => tris[i].centroid.y, _ => tris[i].centroid.z };
            if c < mid_val { i += 1; }
            else { tris.swap(i, j); if j == 0 { break; } j -= 1; }
        }
        let left_cnt = if i == start || i == start + count { count / 2 } else { i - start };
        let li = nodes.len() as u32;
        nodes.push(BvhNode { bounds: Aabb::empty(), left: 0, right: 0, start: start as u32, count: left_cnt as u32 });
        let ri = nodes.len() as u32;
        nodes.push(BvhNode { bounds: Aabb::empty(), left: 0, right: 0, start: (start + left_cnt) as u32, count: (count - left_cnt) as u32 });
        nodes[node_idx].left = li;
        nodes[node_idx].right = ri;
        nodes[node_idx].count = 0;
        Self::subdivide(li as usize, nodes, tris);
        Self::subdivide(ri as usize, nodes, tris);
    }

    #[inline]
    fn intersect(&self, orig: Vec3, dir: Vec3, mut t_max: f32) -> Option<(f32, usize, f32, f32)> {
        if self.nodes.is_empty() { return None; }
        let inv_dir = Vec3::new(
            if dir.x.abs() > 1e-8 { 1.0 / dir.x } else { 1e8 },
            if dir.y.abs() > 1e-8 { 1.0 / dir.y } else { 1e8 },
            if dir.z.abs() > 1e-8 { 1.0 / dir.z } else { 1e8 },
        );
        let root_t = self.nodes[0].bounds.hit_t(orig, inv_dir, t_max);
        if !root_t.is_finite() { return None; }
        let mut stack = [(0usize, 0.0f32); 64];
        let mut sp = 1usize;
        stack[0] = (0, root_t);
        let mut best: Option<(f32, usize, f32, f32)> = None;

        while sp > 0 {
            sp -= 1;
            let (idx, node_t) = stack[sp];
            if node_t >= t_max { continue; }
            let node = &self.nodes[idx];
            if node.count > 0 {
                let s = node.start as usize;
                let e = s + node.count as usize;
                for ti in s..e {
                    let tr = &self.tris[ti];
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
                let l = node.left as usize;
                let r = node.right as usize;
                let tl = self.nodes[l].bounds.hit_t(orig, inv_dir, t_max);
                let tr = self.nodes[r].bounds.hit_t(orig, inv_dir, t_max);
                if tl.is_finite() && tr.is_finite() {
                    if tl < tr {
                        if sp < 63 { stack[sp] = (r, tr); sp += 1; }
                        if sp < 63 { stack[sp] = (l, tl); sp += 1; }
                    } else {
                        if sp < 63 { stack[sp] = (l, tl); sp += 1; }
                        if sp < 63 { stack[sp] = (r, tr); sp += 1; }
                    }
                } else if tl.is_finite() && sp < 63 {
                    stack[sp] = (l, tl); sp += 1;
                } else if tr.is_finite() && sp < 63 {
                    stack[sp] = (r, tr); sp += 1;
                }
            }
        }
        best
    }

    #[inline]
    fn occluded(&self, orig: Vec3, dir: Vec3, t_max: f32) -> bool {
        if self.nodes.is_empty() { return false; }
        let inv_dir = Vec3::new(
            if dir.x.abs() > 1e-8 { 1.0 / dir.x } else { 1e8 },
            if dir.y.abs() > 1e-8 { 1.0 / dir.y } else { 1e8 },
            if dir.z.abs() > 1e-8 { 1.0 / dir.z } else { 1e8 },
        );
        if !self.nodes[0].bounds.hit_t(orig, inv_dir, t_max).is_finite() { return false; }
        let mut stack = [0usize; 64];
        let mut sp = 1usize;
        stack[0] = 0;
        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp]];
            if node.count > 0 {
                let s = node.start as usize;
                let e = s + node.count as usize;
                for ti in s..e {
                    let tr = &self.tris[ti];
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
                let l = node.left as usize;
                let r = node.right as usize;
                if self.nodes[l].bounds.hit_t(orig, inv_dir, t_max).is_finite() && sp < 63 { stack[sp] = l; sp += 1; }
                if self.nodes[r].bounds.hit_t(orig, inv_dir, t_max).is_finite() && sp < 63 { stack[sp] = r; sp += 1; }
            }
        }
        false
    }
}

struct PtMat {
    base: [f32; 3],
    emissive: [f32; 3],
    em_int: f32,
    rough: f32,
    metal: f32,
    clearcoat: f32,
    sss: f32,
    transmission: f32,
    ior: f32,
    bump_scale: f32,
    uv_scale: [f32; 2],
    tex: Option<Arc<TextureMaps>>,
    vfx: Option<Arc<VfxFrame>>,
    vfx_add: bool,
}

#[inline]
fn sample_nearest_raw(buf: &[u8], w: u32, h: u32, u: f32, v: f32) -> [f32; 3] {
    let uu = u.rem_euclid(1.0) * w as f32;
    let vv = (1.0 - v).rem_euclid(1.0) * h as f32;
    let x = (uu.floor() as u32).min(w.saturating_sub(1));
    let y = (vv.floor() as u32).min(h.saturating_sub(1));
    let i = (y as usize * w as usize + x as usize) * 4;
    [buf[i] as f32 / 255.0, buf[i + 1] as f32 / 255.0, buf[i + 2] as f32 / 255.0]
}

#[inline]
fn sample_bilinear_raw(buf: &[u8], w: u32, h: u32, u: f32, v: f32) -> [f32; 3] {
    let uu = u.rem_euclid(1.0) * w as f32;
    let vv = (1.0 - v).rem_euclid(1.0) * h as f32;
    let x0 = (uu.floor() as u32) % w;
    let y0 = (vv.floor() as u32) % h;
    let x1 = (x0 + 1) % w;
    let y1 = (y0 + 1) % h;
    let fx = uu.fract();
    let fy = vv.fract();
    let get = |x: u32, y: u32| {
        let i = (y as usize * w as usize + x as usize) * 4;
        [buf[i] as f32 / 255.0, buf[i + 1] as f32 / 255.0, buf[i + 2] as f32 / 255.0]
    };
    let c00 = get(x0, y0);
    let c10 = get(x1, y0);
    let c01 = get(x0, y1);
    let c11 = get(x1, y1);
    [
        lerp_f32(lerp_f32(c00[0], c10[0], fx), lerp_f32(c01[0], c11[0], fx), fy),
        lerp_f32(lerp_f32(c00[1], c10[1], fx), lerp_f32(c01[1], c11[1], fx), fy),
        lerp_f32(lerp_f32(c00[2], c10[2], fx), lerp_f32(c01[2], c11[2], fx), fy),
    ]
}

#[inline]
fn sample_env(dir: Vec3, env: &str, for_bg: bool) -> [f32; 3] {
    let d = dir.norm();
    let t = smoothstep(-0.35, 0.72, d.y);
    let (low, mid, high, sun_dir, sun_col, strip_col) = match env {
        "day" => (
            [0.24, 0.30, 0.28], [0.58, 0.78, 0.96], [0.16, 0.44, 0.88],
            Vec3::new(0.55, 0.72, 0.42).norm(), [6.5, 5.8, 4.6], [1.2, 1.35, 1.55],
        ),
        "sunset" => (
            [0.14, 0.08, 0.09], [0.72, 0.34, 0.16], [0.09, 0.13, 0.28],
            Vec3::new(0.65, 0.42, 0.55).norm(), [7.2, 3.6, 1.4], [1.3, 0.85, 0.55],
        ),
        "neon" => (
            [0.025, 0.02, 0.055], [0.09, 0.045, 0.16], [0.02, 0.018, 0.065],
            Vec3::new(0.5, 0.7, 0.5).norm(), [1.6, 3.8, 4.8], [1.4, 0.5, 1.8],
        ),
        "night" => (
            [0.015, 0.02, 0.04], [0.045, 0.07, 0.13], [0.015, 0.025, 0.06],
            Vec3::new(0.5, 0.7, 0.5).norm(), [2.0, 2.4, 3.4], [0.8, 1.0, 1.5],
        ),
        _ => (
            [0.075, 0.082, 0.096], [0.165, 0.178, 0.202], [0.085, 0.095, 0.115],
            Vec3::new(0.55, 0.75, 0.45).norm(), [4.2, 3.9, 3.5], [3.6, 3.7, 3.9],
        ),
    };
    let h_band = (-((d.y - 0.05) * 3.0).powi(2)).exp();
    let mut r = lerp_f32(lerp_f32(low[0], high[0], t), mid[0], h_band * 0.65);
    let mut g = lerp_f32(lerp_f32(low[1], high[1], t), mid[1], h_band * 0.65);
    let mut b = lerp_f32(lerp_f32(low[2], high[2], t), mid[2], h_band * 0.65);

    if !for_bg {
        let overhead = smoothstep(0.68, 0.88, d.y) * smoothstep(0.58, 0.22, d.x.abs());
        let key_box = d.dot(sun_dir).max(0.0).powi(18);
        let rim_box = d.dot(Vec3::new(-0.72, 0.45, -0.52).norm()).max(0.0).powi(14);
        r += strip_col[0] * overhead + sun_col[0] * key_box + 0.75 * rim_box;
        g += strip_col[1] * overhead + sun_col[1] * key_box + 1.05 * rim_box;
        b += strip_col[2] * overhead + sun_col[2] * key_box + 1.65 * rim_box;
    }
    [r, g, b]
}

#[inline]
fn make_basis(n: Vec3) -> (Vec3, Vec3) {
    let up = if n.y.abs() < 0.95 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let t = up.cross(n).norm();
    let b = n.cross(t);
    (t, b)
}

#[inline]
fn sample_cosine_hemisphere(n: Vec3, rng: &mut Rng) -> Vec3 {
    let r1 = rng.next_f32();
    let r2 = rng.next_f32();
    let phi = TAU * r1;
    let rad = r2.sqrt();
    let (t, b) = make_basis(n);
    (t * (rad * phi.cos()) + b * (rad * phi.sin()) + n * (1.0 - r2).max(0.0).sqrt()).norm()
}

#[inline]
fn sample_cone(dir: Vec3, spread: f32, rng: &mut Rng) -> Vec3 {
    let (t, b) = make_basis(dir);
    let r = rng.next_f32().sqrt() * spread;
    let a = rng.next_f32() * TAU;
    (dir + t * (r * a.cos()) + b * (r * a.sin())).norm()
}

// Albedo-Demodulated 3-step À-Trous Denoiser:
// Divides out first-hit albedo BEFORE filtering lighting, then multiplies albedo back!
// -> Preserves 100% of razor-sharp procedural wood, brick, foliage, bark & marble texture detail!
fn denoise_atrous_demod(
    hdr: &mut [[f32; 3]],
    guide_alb: &[[f32; 3]],
    guide_n: &[Vec3],
    guide_z: &[f32],
    w: usize,
    h: usize,
) {
    // Demodulate irradiance = hdr / max(albedo, 0.06)
    let mut buf_a = vec![[0.0f32; 3]; w * h];
    for i in 0..hdr.len() {
        if guide_z[i].is_finite() {
            let a = guide_alb[i];
            buf_a[i] = [
                hdr[i][0] / a[0].max(0.22),
                hdr[i][1] / a[1].max(0.22),
                hdr[i][2] / a[2].max(0.22),
            ];
        } else {
            buf_a[i] = hdr[i];
        }
    }

    let mut buf_b = vec![[0.0f32; 3]; w * h];
    let k_w = [1.0f32 / 16.0, 1.0 / 4.0, 3.0 / 8.0, 1.0 / 4.0, 1.0 / 16.0];

    for step_idx in 0..3 {
        let step = 1i32 << step_idx;
        let (src, dst) = if step_idx % 2 == 0 { (&buf_a, &mut buf_b) } else { (&buf_b, &mut buf_a) };

        let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 24);
        let rows_per_band = (h + threads - 1) / threads;

        thread::scope(|scope| {
            let mut y0 = 0usize;
            for chunk in dst.chunks_mut(rows_per_band * w) {
                let start_y = y0;
                let band_h = chunk.len() / w;
                y0 += band_h;
                scope.spawn(move || {
                    for ly in 0..band_h {
                        let y = start_y + ly;
                        for x in 0..w {
                            let ci = y * w + x;
                            let nc = guide_n[ci];
                            let zc = guide_z[ci];
                            let cc = src[ci];
                            if !zc.is_finite() {
                                chunk[ly * w + x] = cc;
                                continue;
                            }
                            let mut sum = [0.0f32; 3];
                            let mut wsum = 0.0f32;
                            for ky in -2..=2 {
                                let sy = (y as i32 + ky * step).clamp(0, h as i32 - 1) as usize;
                                let wy = k_w[(ky + 2) as usize];
                                for kx in -2..=2 {
                                    let sx = (x as i32 + kx * step).clamp(0, w as i32 - 1) as usize;
                                    let si = sy * w + sx;
                                    let zs = guide_z[si];
                                    if !zs.is_finite() { continue; }
                                    let dz = (zc - zs).abs() / zc.max(0.5);
                                    let wz = 1.0 / (1.0 + dz * dz * 140.0);
                                    let d_n = nc.dot(guide_n[si]).max(0.0);
                                    let d2 = d_n * d_n;
                                    let d4 = d2 * d2;
                                    let wn = d4 * d4 * d4 * d4;
                                    let sc = src[si];
                                    let dc = (cc[0] - sc[0]).abs() + (cc[1] - sc[1]).abs() + (cc[2] - sc[2]).abs();
                                    let wc = 1.0 / (1.0 + dc * dc * 0.16);
                                    let wt = k_w[(kx + 2) as usize] * wy * wz * wn * wc;
                                    sum[0] += sc[0] * wt; sum[1] += sc[1] * wt; sum[2] += sc[2] * wt;
                                    wsum += wt;
                                }
                            }
                            chunk[ly * w + x] = if wsum > 1e-6 {
                                [sum[0] / wsum, sum[1] / wsum, sum[2] / wsum]
                            } else { cc };
                        }
                    }
                });
            }
        });
    }

    // Remodulate denoised irradiance * crisp original albedo!
    let final_irr = &buf_b;
    for i in 0..hdr.len() {
        if guide_z[i].is_finite() {
            let a = guide_alb[i];
            hdr[i] = [
                final_irr[i][0] * a[0].max(0.22),
                final_irr[i][1] * a[1].max(0.22),
                final_irr[i][2] * a[2].max(0.22),
            ];
        } else {
            hdr[i] = final_irr[i];
        }
    }
}

#[allow(dead_code)]
pub fn pathtrace_png(engine: &SceneEngine, width: u32, height: u32, samples: u32) -> Vec<u8> {
    pathtrace_png_ex(engine, width, height, samples, 512)
}

pub fn pathtrace_png_ex(engine: &SceneEngine, width: u32, height: u32, samples: u32, min_tex_res: u32) -> Vec<u8> {
    let w = width.clamp(64, 3840) as usize;
    let h = height.clamp(64, 2160) as usize;
    let spp = samples.clamp(8, 512);

    let default_mat = MaterialDef::default_mat("default");
    let mut mats: Vec<PtMat> = Vec::new();
    let mut mat_map: HashMap<String, usize> = HashMap::new();
    let cur_t = engine.state.timeline.time;
    for (id, mat) in &engine.state.materials {
        mat_map.insert(id.clone(), mats.len());
        let vfx_frame = mat
            .vfx
            .as_ref()
            .and_then(|vid| engine.state.vfx_stacks.get(vid))
            .map(|stack| Arc::new(evaluate_vfx_frame(stack, cur_t, 256)));
        mats.push(PtMat {
            base: srgb_to_lin(hex_to_rgb_f32(&mat.color)),
            emissive: srgb_to_lin(hex_to_rgb_f32(&mat.emissive)),
            em_int: mat.emissive_intensity,
            rough: mat.roughness.clamp(0.04, 1.0),
            metal: mat.metallic.clamp(0.0, 1.0),
            clearcoat: mat.clearcoat.clamp(0.0, 1.0),
            sss: mat.sss.clamp(0.0, 1.0),
            transmission: mat.transmission.clamp(0.0, 1.0),
            ior: mat.ior.clamp(1.0, 2.6),
            bump_scale: mat.texture.as_ref().map(|t| t.bump).unwrap_or(0.0),
            uv_scale: mat.uv_scale,
            tex: mat.texture.as_ref().map(|r| generate_texture_maps_min_res(r, min_tex_res)),
            vfx_add: mat.blend != "alpha",
            vfx: vfx_frame,
        });
    }
    let def_idx = *mat_map.get("default").unwrap_or(&0);
    if mats.is_empty() {
        mats.push(PtMat {
            base: srgb_to_lin(hex_to_rgb_f32(&default_mat.color)),
            emissive: [0.0; 3], em_int: 0.0, rough: 0.55, metal: 0.1,
            clearcoat: 0.0, sss: 0.0, transmission: 0.0, ior: 1.5, bump_scale: 0.0, uv_scale: [1.0, 1.0], tex: None, vfx: None, vfx_add: true,
        });
    }

    let built = engine.build_all_meshes();
    let mut tris = Vec::new();
    let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    let mut has_ground = false;

    for (obj, mesh_arc, wm) in built {
        if obj.kind == "plane" || obj.kind == "terrain" || obj.kind == "floor" { has_ground = true; }
        let mat_idx = *mat_map.get(&obj.material).unwrap_or(&def_idx);
        let wpos: Vec<Vec3> = mesh_arc.positions.iter().map(|&p| wm.transform_point(Vec3::from_arr(p))).collect();
        let wnrm: Vec<Vec3> = mesh_arc.normals.iter().map(|&n| wm.transform_normal(Vec3::from_arr(n))).collect();
        for &p in &wpos { bmin = bmin.min(p); bmax = bmax.max(p); }
        for t in mesh_arc.indices.chunks_exact(3) {
            let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
            let (p0, p1, p2) = (wpos[i0], wpos[i1], wpos[i2]);
            let e1 = p1 - p0;
            let e2 = p2 - p0;
            let (uv0, uv1, uv2) = (mesh_arc.uvs[i0], mesh_arc.uvs[i1], mesh_arc.uvs[i2]);
            let (du1, dv1) = (uv1[0] - uv0[0], uv1[1] - uv0[1]);
            let (du2, dv2) = (uv2[0] - uv0[0], uv2[1] - uv0[1]);
            let det = du1 * dv2 - du2 * dv1;
            let wt = if det.abs() > 1e-6 {
                ((e1 * dv2 - e2 * dv1) * (1.0 / det)).norm()
            } else {
                let fn_v = wnrm[i0];
                let up = if fn_v.y.abs() < 0.95 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
                up.cross(fn_v).norm()
            };
            tris.push(PtTri {
                p0, e1, e2, n0: wnrm[i0], n1: wnrm[i1], n2: wnrm[i2], wt,
                uv0, uv1, uv2,
                centroid: (p0 + p1 + p2) * (1.0 / 3.0),
                mat_idx,
            });
        }
    }

    let bvh = Bvh::build(tris);
    let scenter = if bvh.tris.is_empty() { Vec3::ZERO } else { (bmin + bmax) * 0.5 };
    let srad = if bvh.tris.is_empty() { 3.0 } else { (bmax - bmin).len() * 0.5 };
    let floor_y = if bvh.tris.is_empty() { 0.0 } else { bmin.y.min(0.0) };
    let show_floor = !has_ground && !bvh.tris.is_empty();

    let eye = Vec3::from_arr(engine.state.camera.pos);
    let target = Vec3::from_arr(engine.state.camera.target);
    let fwd = (target - eye).norm();
    let base_r = fwd.cross(Vec3::new(0.0, 1.0, 0.0)).norm();
    let base_u = base_r.cross(fwd).norm();
    let (rs, rc) = engine.state.camera.roll.to_radians().sin_cos();
    let right = (base_r * rc + base_u * rs).norm();
    let up = (base_u * rc - base_r * rs).norm();
    let tan_hf = (engine.state.camera.fov.to_radians() * 0.5).tan();
    let focus_dist = (target - eye).len().max(0.2);
    let dof_aperture = engine.state.camera.dof.clamp(0.0, 0.35);
    let aspect = w as f32 / h as f32;
    let env_name = engine.state.env.as_str();

    let lights: Vec<(bool, Vec3, [f32; 3], f32)> = engine
        .state
        .lights
        .iter()
        .map(|l| (l.kind == "dir", Vec3::from_arr(l.pos), srgb_to_lin(hex_to_rgb_f32(&l.color)), l.intensity * 2.4))
        .collect();

    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 24);
    let tile_rows = 4usize;

    let mut hdr = vec![[0.0f32; 3]; w * h];
    let mut em_buf = vec![[0.0f32; 3]; w * h];
    let mut guide_alb = vec![[1.0f32; 3]; w * h];
    let mut guide_n = vec![Vec3::new(0.0, 1.0, 0.0); w * h];
    let mut guide_z = vec![f32::INFINITY; w * h];

    let bvh_ref = &bvh;
    let mats_ref = &mats;
    let lights_ref = &lights;

    let tiles: Mutex<Vec<(usize, &mut [[f32; 3]], &mut [[f32; 3]], &mut [[f32; 3]], &mut [Vec3], &mut [f32])>> = Mutex::new(
        hdr.chunks_mut(tile_rows * w)
            .zip(em_buf.chunks_mut(tile_rows * w))
            .zip(guide_alb.chunks_mut(tile_rows * w))
            .zip(guide_n.chunks_mut(tile_rows * w))
            .zip(guide_z.chunks_mut(tile_rows * w))
            .enumerate()
            .map(|(i, ((((hc, ec), ga), gn), gz))| (i * tile_rows, hc, ec, ga, gn, gz))
            .collect(),
    );
    let tiles_ref = &tiles;

    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(move || {
                while let Some((start_y, hdr_c, em_c, ga_c, gn_c, gz_c)) =
                    tiles_ref.lock().ok().and_then(|mut v| v.pop())
                {
                    let band_h = hdr_c.len() / w;
                    for ly in 0..band_h {
                        let py = start_y + ly;
                        for px in 0..w {
                            let mut rng = Rng(((py * 73856093) ^ (px * 19349663) ^ 0x9e3779b9) as u32);
                            let mut acc = [0.0f32; 3];
                            let mut em_acc = [0.0f32; 3];
                            let mut alb_acc = [0.0f32; 3];
                            let mut alb_hits = 0.0f32;
                            let mut first_n = Vec3::new(0.0, 1.0, 0.0);
                            let mut first_z = f32::INFINITY;
                            let mut sky_misses = 0u32;
                            let mut actual_spp = 0u32;

                            for s in 0..spp {
                                actual_spp += 1;
                                let nx = 2.0 * (px as f32 + rng.next_f32()) / w as f32 - 1.0;
                                let ny = 1.0 - 2.0 * (py as f32 + rng.next_f32()) / h as f32;
                                let mut ro = eye;
                                let mut rd = (fwd + right * (nx * aspect * tan_hf) + up * (ny * tan_hf)).norm();
                                if dof_aperture > 0.0005 {
                                    let ang = rng.next_f32() * std::f32::consts::TAU;
                                    let rad = rng.next_f32().sqrt() * dof_aperture;
                                    let focal_pt = eye + rd * focus_dist;
                                    ro = eye + right * (ang.cos() * rad) + up * (ang.sin() * rad);
                                    rd = (focal_pt - ro).norm();
                                }

                                let mut throughput = [1.0f32; 3];
                                let mut rad = [0.0f32; 3];

                                for bounce in 0..6u32 {
                                    let mesh_hit = bvh_ref.intersect(ro, rd, 1e6);
                                    let mut floor_t = f32::INFINITY;
                                    if show_floor && rd.y < -1e-4 && ro.y > floor_y {
                                        let tf = (floor_y - ro.y) / rd.y;
                                        if tf > 1e-4 && tf < mesh_hit.map(|h| h.0).unwrap_or(1e6) {
                                            let hp = ro + rd * tf;
                                            if (hp.x - scenter.x).hypot(hp.z - scenter.z) < srad * 4.5 + 4.0 {
                                                floor_t = tf;
                                            }
                                        }
                                    }

                                    if floor_t.is_finite() {
                                        let hp = ro + rd * floor_t;
                                        let n = Vec3::new(0.0, 1.0, 0.0);
                                        let dist_xz = (hp.x - scenter.x).hypot(hp.z - scenter.z);
                                        let fade = 1.0 - smoothstep(srad * 1.15, srad * 3.8 + 2.5, dist_xz);
                                        if bounce == 0 {
                                            let bg = sample_env(rd, env_name, true);
                                            for c in 0..3 { rad[c] += throughput[c] * (1.0 - fade) * bg[c]; }
                                            if fade < 0.005 { sky_misses += 1; break; }
                                            for c in 0..3 { throughput[c] *= fade; }
                                            if s == 0 { first_n = n; first_z = floor_t; }
                                            for c in 0..3 { alb_acc[c] += 1.0; }
                                            alb_hits += 1.0;
                                        } else if fade < 0.01 {
                                            let bg = sample_env(rd, env_name, false);
                                            for c in 0..3 { rad[c] += throughput[c] * bg[c]; }
                                            break;
                                        }
                                        let floor_col = match env_name {
                                            "day" => [0.22, 0.28, 0.24],
                                            "sunset" => [0.18, 0.12, 0.11],
                                            "neon" => [0.04, 0.045, 0.075],
                                            _ => [0.11, 0.12, 0.14],
                                        };
                                        for &(is_dir, lpos, lcol, lint) in lights_ref {
                                            let (ldir, max_d, atten) = if is_dir {
                                                (sample_cone(lpos.norm(), 0.11, &mut rng), 1e5, lint)
                                            } else {
                                                let dv = lpos - hp;
                                                let d = dv.len().max(0.1);
                                                (dv / d, d - 0.05, lint / (1.0 + d * d * 0.18))
                                            };
                                            let ndl = n.dot(ldir).max(0.0);
                                            if ndl > 0.0 && !bvh_ref.occluded(hp + n * 0.002, ldir, max_d) {
                                                for c in 0..3 { rad[c] += throughput[c] * (floor_col[c] / PI) * lcol[c] * atten * ndl; }
                                            }
                                        }
                                        let fres = (1.0 - (-rd.y).max(0.0)).powi(4) * 0.26;
                                        if rng.next_f32() < fres {
                                            rd = sample_cone(Vec3::new(rd.x, -rd.y, rd.z), 0.14, &mut rng);
                                            for c in 0..3 { throughput[c] *= 0.6; }
                                        } else {
                                            rd = sample_cosine_hemisphere(n, &mut rng);
                                            for c in 0..3 { throughput[c] *= floor_col[c]; }
                                        }
                                        ro = hp + n * 0.002;
                                        if bounce >= 2 {
                                            let p = throughput[0].max(throughput[1]).max(throughput[2]).clamp(0.15, 0.92);
                                            if rng.next_f32() > p { break; }
                                            for c in 0..3 { throughput[c] /= p; }
                                        }
                                        continue;
                                    }

                                    let Some((t_hit, ti, u_b, v_b)) = mesh_hit else {
                                        if bounce == 0 { sky_misses += 1; }
                                        let bg = sample_env(rd, env_name, bounce == 0);
                                        for c in 0..3 { rad[c] += throughput[c] * bg[c]; }
                                        break;
                                    };

                                let tr = &bvh_ref.tris[ti];
                                let w_b = 1.0 - u_b - v_b;
                                let hp = ro + rd * t_hit;
                                let raw_gn = (tr.n0 * w_b + tr.n1 * u_b + tr.n2 * v_b).norm();
                                let front_face = raw_gn.dot(rd) < 0.0;
                                let gn = if front_face { raw_gn } else { -raw_gn };
                                let mut n = gn;

                                let mat = &mats_ref[tr.mat_idx];
                                let uu = (tr.uv0[0] * w_b + tr.uv1[0] * u_b + tr.uv2[0] * v_b) * mat.uv_scale[0];
                                let vv = (tr.uv0[1] * w_b + tr.uv1[1] * u_b + tr.uv2[1] * v_b) * mat.uv_scale[1];

                                // Translucent / Additive AAA VFX pass-through emission
                                if let Some(ref vf) = mat.vfx {
                                    let fw = vf.width as usize;
                                    let fh = vf.height as usize;
                                    let ix = ((uu.clamp(0.0, 0.9999)) * (fw - 1) as f32) as usize;
                                    let iy = ((vv.clamp(0.0, 0.9999)) * (fh - 1) as f32) as usize;
                                    let p = iy * fw + ix;
                                    let rgb = vf.hdr_emissive[p];
                                    let a = vf.rgba[p * 4 + 3] as f32 / 255.0;
                                    if a > 0.004 {
                                        for c in 0..3 {
                                            let contrib = throughput[c] * rgb[c] * a;
                                            rad[c] += contrib;
                                            if bounce == 0 { em_acc[c] += contrib * 0.7; }
                                        }
                                        if !mat.vfx_add {
                                            for c in 0..3 { throughput[c] *= 1.0 - a; }
                                        }
                                    }
                                    ro = hp + rd * 0.0025;
                                    continue;
                                }

                                let mut rough = mat.rough;
                                let mut px_em = [0.0f32; 3];
                                let albedo = if let Some(ref tm) = mat.tex {
                                    let raw_a = if tm.nearest {
                                        sample_nearest_raw(&tm.albedo, tm.width, tm.height, uu, vv)
                                    } else {
                                        sample_bilinear_raw(&tm.albedo, tm.width, tm.height, uu, vv)
                                    };
                                    let alb = srgb_to_lin(raw_a);
                                    if let Some(ref em_map) = tm.emissive {
                                        let raw_e = if tm.nearest {
                                            sample_nearest_raw(em_map, tm.width, tm.height, uu, vv)
                                        } else {
                                            sample_bilinear_raw(em_map, tm.width, tm.height, uu, vv)
                                        };
                                        px_em = srgb_to_lin(raw_e);
                                    }
                                    let r_map = if tm.nearest {
                                        sample_nearest_raw(&tm.roughness, tm.width, tm.height, uu, vv)[0]
                                    } else {
                                        sample_bilinear_raw(&tm.roughness, tm.width, tm.height, uu, vv)[0]
                                    };
                                    rough = (mat.rough * 0.65 + r_map * 0.35).clamp(0.05, 1.0);
                                    if mat.bump_scale > 0.01 {
                                        let ns = sample_bilinear_raw(&tm.normal, tm.width, tm.height, uu, vv);
                                        let amp = (mat.bump_scale * 0.55).min(0.65);
                                        let tx = (ns[0] * 2.0 - 1.0) * amp;
                                        let ty = (ns[1] * 2.0 - 1.0) * amp;
                                        let t_vec = (tr.wt - gn * tr.wt.dot(gn)).norm();
                                        let b_vec = gn.cross(t_vec);
                                        let perturbed = (gn + t_vec * tx + b_vec * ty).norm();
                                        if perturbed.dot(-rd) > 0.02 { n = perturbed; }
                                    }
                                    alb
                                } else {
                                    mat.base
                                };

                                if bounce == 0 {
                                    if s == 0 { first_n = gn; first_z = t_hit; }
                                    // Demodulate only textured non-emissive surfaces so dark untextured gloss/tires stay firefly-free
                                    let g_alb = if mat.tex.is_some() && mat.em_int <= 0.01 { albedo } else { [1.0, 1.0, 1.0] };
                                    for c in 0..3 { alb_acc[c] += g_alb[c]; }
                                    alb_hits += 1.0;
                                }

                                if px_em[0] > 0.005 || px_em[1] > 0.005 || px_em[2] > 0.005 {
                                    let er = px_em[0] * 2.2;
                                    let eg = px_em[1] * 2.2;
                                    let eb = px_em[2] * 2.2;
                                    rad[0] += throughput[0] * er; rad[1] += throughput[1] * eg; rad[2] += throughput[2] * eb;
                                    if bounce == 0 { em_acc[0] += er; em_acc[1] += eg; em_acc[2] += eb; }
                                } else if mat.em_int > 0.01 {
                                    let er = mat.emissive[0] * mat.em_int * 2.2;
                                    let eg = mat.emissive[1] * mat.em_int * 2.2;
                                    let eb = mat.emissive[2] * mat.em_int * 2.2;
                                    rad[0] += throughput[0] * er; rad[1] += throughput[1] * eg; rad[2] += throughput[2] * eb;
                                    if bounce == 0 { em_acc[0] += er; em_acc[1] += eg; em_acc[2] += eb; }
                                }

                                let view_d = -rd;
                                let ndv = n.dot(view_d).max(0.001);
                                for &(is_dir, lpos, lcol, lint) in lights_ref {
                                    let (ldir, max_d, atten) = if is_dir {
                                        (sample_cone(lpos.norm(), 0.085, &mut rng), 1e5, lint)
                                    } else {
                                        let dv = lpos - hp;
                                        let d = dv.len().max(0.1);
                                        (dv / d, d - 0.05, lint / (1.0 + d * d * 0.16))
                                    };
                                    let ndl_raw = n.dot(ldir);
                                    if ndl_raw > 0.0 {
                                        if !bvh_ref.occluded(hp + gn * 0.0025, ldir, max_d) {
                                            let half = (ldir + view_d).norm();
                                            let ndh = n.dot(half).max(0.0);
                                            let hdv = half.dot(view_d).max(0.0);
                                            let spec_exp = lerp_f32(180.0, 4.0, rough);
                                            let smoothness = (1.0 - rough).max(0.0);
                                            let f_die = 0.04 + 0.96 * (1.0 - hdv).powi(5);
                                            let spec_amp = lerp_f32(f_die * smoothness * smoothness * 2.2, 1.35 * smoothness, mat.metal);
                                            let spec = ndh.powf(spec_exp) * spec_amp;
                                            let cc_spec = if mat.clearcoat > 0.01 {
                                                ndh.powf(260.0) * mat.clearcoat * (0.12 + 0.88 * (1.0 - hdv).powi(5)) * 2.2
                                            } else { 0.0 };
                                            let diff_k = (1.0 - mat.metal * 0.88) * (1.0 - mat.transmission) / PI;
                                            for c in 0..3 {
                                                let st = lerp_f32(1.0, albedo[c], mat.metal);
                                                let brdf = albedo[c] * diff_k + st * spec + cc_spec;
                                                rad[c] += throughput[c] * brdf * lcol[c] * atten * ndl_raw;
                                            }
                                        }
                                    } else if mat.sss > 0.01 {
                                        let wrap = ((-ndl_raw) * 0.55 + 0.25) * mat.sss * 0.55;
                                        for c in 0..3 { rad[c] += throughput[c] * albedo[c] * lcol[c] * atten * wrap; }
                                    }
                                }

                                // Physical Dielectric Refraction (Snell's Law + Schlick Fresnel + Tinted Absorption)
                                if mat.transmission > 0.01 && rng.next_f32() < mat.transmission {
                                    let eta = if front_face { 1.0 / mat.ior } else { mat.ior };
                                    let cos_t = (-rd.dot(n)).clamp(0.0, 1.0);
                                    let sin2_t = eta * eta * (1.0 - cos_t * cos_t);
                                    let r0 = ((1.0 - mat.ior) / (1.0 + mat.ior)).powi(2);
                                    let schlick = r0 + (1.0 - r0) * (1.0 - cos_t).powi(5);
                                    if sin2_t > 1.0 || rng.next_f32() < schlick {
                                        let refl = (rd - n * (2.0 * rd.dot(n))).norm();
                                        rd = sample_cone(refl, rough * rough * 0.35, &mut rng);
                                        ro = hp + gn * 0.0025;
                                    } else {
                                        let refr = (rd * eta + n * (eta * cos_t - (1.0 - sin2_t).sqrt())).norm();
                                        rd = sample_cone(refr, rough * rough * 0.35, &mut rng);
                                        for c in 0..3 { throughput[c] *= lerp_f32(0.98, albedo[c].max(0.2), 0.32); }
                                        ro = hp - gn * 0.0025;
                                    }
                                    continue;
                                }

                                let fres = (1.0 - ndv).powi(5);
                                let smooth_k = (1.0 - rough).max(0.0);
                                let cc_prob = mat.clearcoat * (0.06 + 0.84 * fres);
                                let die_spec = (0.04 + 0.5 * fres) * smooth_k * smooth_k;
                                let spec_prob = lerp_f32(die_spec, 0.88, mat.metal).clamp(0.0, 0.94);

                                let r_choice = rng.next_f32();
                                if r_choice < cc_prob {
                                    let refl = (rd - n * (2.0 * rd.dot(n))).norm();
                                    rd = sample_cone(refl, 0.03, &mut rng);
                                    for c in 0..3 { throughput[c] *= 0.92; }
                                } else if r_choice < cc_prob + spec_prob * (1.0 - cc_prob) {
                                    let refl = (rd - n * (2.0 * rd.dot(n))).norm();
                                    rd = sample_cone(refl, rough * rough * 0.85, &mut rng);
                                    if rd.dot(gn) <= 0.0 { rd = sample_cosine_hemisphere(n, &mut rng); }
                                    for c in 0..3 { throughput[c] *= lerp_f32(1.0, albedo[c], mat.metal); }
                                } else {
                                    rd = sample_cosine_hemisphere(n, &mut rng);
                                    for c in 0..3 { throughput[c] *= albedo[c] * (1.0 - mat.metal * 0.5); }
                                }
                                ro = hp + gn * 0.0025;
                                for c in 0..3 { throughput[c] = throughput[c].min(1.5); }
                                if bounce >= 2 {
                                    let p = throughput[0].max(throughput[1]).max(throughput[2]);
                                    if p < 0.02 { break; }
                                    let surv = p.clamp(0.15, 0.92);
                                    if rng.next_f32() > surv { break; }
                                    for c in 0..3 { throughput[c] /= surv; }
                                }
                            }
                            for c in 0..3 { acc[c] += rad[c].min(10.0); }
                            if s == 3 && sky_misses == 4 && dof_aperture <= 0.0005 { break; }
                        }

                        let inv_s = 1.0 / actual_spp.max(1) as f32;
                        let idx = ly * w + px;
                        hdr_c[idx] = [acc[0] * inv_s, acc[1] * inv_s, acc[2] * inv_s];
                        em_c[idx] = [em_acc[0] * inv_s, em_acc[1] * inv_s, em_acc[2] * inv_s];
                        ga_c[idx] = if alb_hits > 0.0 {
                            [alb_acc[0] / alb_hits, alb_acc[1] / alb_hits, alb_acc[2] / alb_hits]
                        } else { [1.0; 3] };
                        gn_c[idx] = first_n;
                        gz_c[idx] = first_z;
                    }
                }
            }
            });
        }
    });

    // Albedo-Demodulated Edge-Preserving Denoiser -> keeps 100% razor-sharp texture detail!
    denoise_atrous_demod(&mut hdr, &guide_alb, &guide_n, &guide_z, w, h);

    // Smooth Emissive Bloom
    let bw = (w / 4).max(16);
    let bh = (h / 4).max(16);
    let mut bright = vec![[0.0f32; 3]; bw * bh];
    for by in 0..bh {
        let sy = (by * h / bh).min(h - 1);
        for bx in 0..bw {
            let sx = (bx * w / bw).min(w - 1);
            bright[by * bw + bx] = em_buf[sy * w + sx];
        }
    }
    let mut tmp = vec![[0.0f32; 3]; bw * bh];
    let wts = [0.12f32, 0.22, 0.32, 0.22, 0.12];
    for _ in 0..2 {
        for y in 0..bh {
            for x in 0..bw {
                let mut a = [0.0f32; 3];
                for (k, &wt) in wts.iter().enumerate() {
                    let c = bright[y * bw + (x as i32 + k as i32 - 2).clamp(0, bw as i32 - 1) as usize];
                    a[0] += c[0] * wt; a[1] += c[1] * wt; a[2] += c[2] * wt;
                }
                tmp[y * bw + x] = a;
            }
        }
        for y in 0..bh {
            for x in 0..bw {
                let mut a = [0.0f32; 3];
                for (k, &wt) in wts.iter().enumerate() {
                    let c = tmp[(y as i32 + k as i32 - 2).clamp(0, bh as i32 - 1) as usize * bw + x];
                    a[0] += c[0] * wt; a[1] += c[1] * wt; a[2] += c[2] * wt;
                }
                bright[y * bw + x] = a;
            }
        }
    }

    let mut fb = vec![0u8; w * h * 4];
    for y in 0..h {
        let fy = (y as f32 / h as f32) * (bh - 1) as f32;
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(bh - 1);
        let ty = fy - y0 as f32;
        let ny = (y as f32 / h as f32) * 2.0 - 1.0;
        for x in 0..w {
            let fx = (x as f32 / w as f32) * (bw - 1) as f32;
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(bw - 1);
            let tx = fx - x0 as f32;
            let nx = (x as f32 / w as f32) * 2.0 - 1.0;
            let vig = 1.0 - (nx * nx + ny * ny) * 0.05;
            let p = hdr[y * w + x];
            let c00 = bright[y0 * bw + x0]; let c10 = bright[y0 * bw + x1];
            let c01 = bright[y1 * bw + x0]; let c11 = bright[y1 * bw + x1];
            let bl = [
                lerp_f32(lerp_f32(c00[0], c10[0], tx), lerp_f32(c01[0], c11[0], tx), ty),
                lerp_f32(lerp_f32(c00[1], c10[1], tx), lerp_f32(c01[1], c11[1], tx), ty),
                lerp_f32(lerp_f32(c00[2], c10[2], tx), lerp_f32(c01[2], c11[2], tx), ty),
            ];
            let p4 = (y * w + x) * 4;
            fb[p4] = lin_to_srgb_u8(aces((p[0] + bl[0] * 0.75) * vig));
            fb[p4 + 1] = lin_to_srgb_u8(aces((p[1] + bl[1] * 0.75) * vig));
            fb[p4 + 2] = lin_to_srgb_u8(aces((p[2] + bl[2] * 0.75) * vig));
            fb[p4 + 3] = 255;
        }
    }
    encode_png(w as u32, h as u32, &fb)
}
