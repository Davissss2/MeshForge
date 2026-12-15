//! Universal 3D World-Space Surface Painting (`grad3d`, `ell3d`, `stroke3d`) for `tex=graph:`.
//! Layer-1 engine primitive: paints crisp anti-aliased gradients, oriented ellipsoidal patches,
//! variable-width tapered polyline strokes (`x/y/z[/w]`), 2D-projected decals (`proj=z|x`),
//! curve-bounded fills (`fill=below|above|band`), and 360-degree cylindrical wraps (`wrap=cyl`)
//! directly onto any mesh's UV texture from its baked 3D surface positions & normals.

use crate::math::clamp01;
use super::noise::smoothstep;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FillSide {
    Stroke,
    Below,
    Above,
    Band,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum StrokeProj {
    Full3d,
    ProjZ, // Measure XY distance (front/back projected decals & anime markings — zero Z-gap!)
    ProjX, // Measure YZ distance (side-projected stripes & arm markings — zero X-gap!)
}

#[derive(Clone, Copy)]
pub(super) struct Paint3dSpec {
    pub pos: [f32; 3],
    pub rad: [f32; 3],
    pub rot_deg: [f32; 3],
    pub axis: u8,
    pub use_grad_dir: bool,
    pub grad_dir: [f32; 3],
    pub lo3: f32,
    pub hi3: f32,
    pub soft: f32,
    pub sym_x: bool,
    pub use_nrm: bool,
    pub nrm_dir: [f32; 3],
    pub nrm_min: f32,
    pub ymin: f32,
    pub ymax: f32,
    pub zmin: f32,
    pub zmax: f32,
    pub stroke_w: f32,
    pub fill: FillSide,
    pub proj: StrokeProj,
    pub wrap_cyl: bool,
    pub pts: [[f32; 4]; 32], // [x (or deg), y, z, optional per-point width <=0 -> stroke_w]
    pub pts_len: u8,
}

impl Default for Paint3dSpec {
    fn default() -> Self {
        Self {
            pos: [0.0, 0.0, 0.0],
            rad: [0.15, 0.15, 0.15],
            rot_deg: [0.0, 0.0, 0.0],
            axis: 1,
            use_grad_dir: false,
            grad_dir: [0.0, 1.0, 0.0],
            lo3: 0.0,
            hi3: 1.0,
            soft: 0.15,
            sym_x: false,
            use_nrm: false,
            nrm_dir: [0.0, 0.0, 1.0],
            nrm_min: 0.05,
            ymin: -1e9,
            ymax: 1e9,
            zmin: -1e9,
            zmax: 1e9,
            stroke_w: 0.03,
            fill: FillSide::Stroke,
            proj: StrokeProj::Full3d,
            wrap_cyl: false,
            pts: [[0.0; 4]; 32],
            pts_len: 0,
        }
    }
}

pub(super) fn parse_vec3_slash(s: &str, def: [f32; 3]) -> [f32; 3] {
    let mut parts = s.split('/').filter(|x| !x.is_empty());
    let x = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(def[0]);
    let y = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(x);
    let z = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(y);
    [x, y, z]
}

pub(super) fn parse_pts_colon(s: &str, out: &mut [[f32; 4]; 32]) -> u8 {
    let mut n = 0usize;
    for seg in s.split(':').filter(|x| !x.trim().is_empty()) {
        if n >= 32 {
            break;
        }
        let mut parts = seg.split('/');
        let x = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        let y = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        let z = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        let w = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        out[n] = [x, y, z, w];
        n += 1;
    }
    n as u8
}

#[inline]
fn bounds_and_nrm_gate(spec: &Paint3dSpec, p: [f32; 3], n: [f32; 3]) -> f32 {
    let mut g = 1.0f32;
    let feather = (spec.soft * 0.08).max(0.004);
    if spec.ymin > -1e8 {
        g *= smoothstep(spec.ymin - feather, spec.ymin + feather, p[1]);
    }
    if spec.ymax < 1e8 {
        g *= 1.0 - smoothstep(spec.ymax - feather, spec.ymax + feather, p[1]);
    }
    if spec.zmin > -1e8 {
        g *= smoothstep(spec.zmin - feather, spec.zmin + feather, p[2]);
    }
    if spec.zmax < 1e8 {
        g *= 1.0 - smoothstep(spec.zmax - feather, spec.zmax + feather, p[2]);
    }
    if spec.use_nrm {
        let dot = n[0] * spec.nrm_dir[0] + n[1] * spec.nrm_dir[1] + n[2] * spec.nrm_dir[2];
        let nf = (spec.soft * 0.35).clamp(0.04, 0.35);
        g *= smoothstep(spec.nrm_min - nf, spec.nrm_min + nf, dot);
    }
    g
}

#[inline]
fn inv_rotate_deg(v: [f32; 3], deg: [f32; 3]) -> [f32; 3] {
    let (mut x, mut y, mut z) = (v[0], v[1], v[2]);
    if deg[2].abs() > 1e-3 {
        let (s, c) = (-deg[2]).to_radians().sin_cos();
        let nx = x * c - y * s;
        let ny = x * s + y * c;
        x = nx;
        y = ny;
    }
    if deg[1].abs() > 1e-3 {
        let (s, c) = (-deg[1]).to_radians().sin_cos();
        let nx = x * c + z * s;
        let nz = -x * s + z * c;
        x = nx;
        z = nz;
    }
    if deg[0].abs() > 1e-3 {
        let (s, c) = (-deg[0]).to_radians().sin_cos();
        let ny = y * c - z * s;
        let nz = y * s + z * c;
        y = ny;
        z = nz;
    }
    [x, y, z]
}

#[inline]
pub(super) fn eval_grad3d(spec: &Paint3dSpec, p: [f32; 3], n: [f32; 3]) -> f32 {
    let coord = if spec.use_grad_dir {
        let d = spec.grad_dir;
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-5);
        let px = if spec.sym_x { p[0].abs() } else { p[0] };
        (px * d[0] + p[1] * d[1] + p[2] * d[2]) / len
    } else {
        match spec.axis {
            0 => if spec.sym_x { p[0].abs() } else { p[0] },
            2 => p[2],
            _ => p[1],
        }
    };
    let span = (spec.hi3 - spec.lo3).abs().max(1e-4);
    let raw = if spec.hi3 >= spec.lo3 {
        clamp01((coord - spec.lo3) / span)
    } else {
        clamp01((spec.lo3 - coord) / span)
    };
    let g = bounds_and_nrm_gate(spec, p, n);
    clamp01(raw * g)
}

#[inline]
fn eval_ell_single(spec: &Paint3dSpec, p: [f32; 3]) -> f32 {
    let rel = [p[0] - spec.pos[0], p[1] - spec.pos[1], p[2] - spec.pos[2]];
    let r_v = inv_rotate_deg(rel, spec.rot_deg);
    let rx = spec.rad[0].max(1e-4);
    let ry = spec.rad[1].max(1e-4);
    let rz = spec.rad[2].max(1e-4);
    let d = ((r_v[0] / rx).powi(2) + (r_v[1] / ry).powi(2) + (r_v[2] / rz).powi(2)).sqrt();
    let edge = spec.soft.clamp(0.01, 0.99);
    1.0 - smoothstep(1.0 - edge, 1.0, d)
}

#[inline]
pub(super) fn eval_ell3d(spec: &Paint3dSpec, p: [f32; 3], n: [f32; 3]) -> f32 {
    let g = bounds_and_nrm_gate(spec, p, n);
    if g <= 1e-4 {
        return 0.0;
    }
    let mut t = eval_ell_single(spec, p);
    if spec.sym_x {
        let pm = [-p[0], p[1], p[2]];
        t = t.max(eval_ell_single(spec, pm));
    }
    clamp01(t * g)
}

#[inline]
fn seg_dist_and_h(p: [f32; 3], a: [f32; 4], b: [f32; 4], proj: StrokeProj) -> (f32, f32) {
    match proj {
        StrokeProj::ProjZ => {
            let abx = b[0] - a[0];
            let aby = b[1] - a[1];
            let apx = p[0] - a[0];
            let apy = p[1] - a[1];
            let denom = abx * abx + aby * aby;
            let h = if denom > 1e-8 { ((apx * abx + apy * aby) / denom).clamp(0.0, 1.0) } else { 0.0 };
            let dx = apx - abx * h;
            let dy = apy - aby * h;
            ((dx * dx + dy * dy).sqrt(), h)
        }
        StrokeProj::ProjX => {
            let aby = b[1] - a[1];
            let abz = b[2] - a[2];
            let apy = p[1] - a[1];
            let apz = p[2] - a[2];
            let denom = aby * aby + abz * abz;
            let h = if denom > 1e-8 { ((apy * aby + apz * abz) / denom).clamp(0.0, 1.0) } else { 0.0 };
            let dy = apy - aby * h;
            let dz = apz - abz * h;
            ((dy * dy + dz * dz).sqrt(), h)
        }
        StrokeProj::Full3d => {
            let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
            let denom = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
            let h = if denom > 1e-8 {
                ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let dx = ap[0] - ab[0] * h;
            let dy = ap[1] - ab[1] * h;
            let dz = ap[2] - ab[2] * h;
            ((dx * dx + dy * dy + dz * dz).sqrt(), h)
        }
    }
}

#[inline]
fn eval_curve_y(spec: &Paint3dSpec, u: f32) -> (f32, f32) {
    let n = spec.pts_len as usize;
    let first = spec.pts[0];
    let last = spec.pts[n - 1];
    let def_w = spec.stroke_w.max(0.002);
    for i in 0..(n - 1) {
        let a = spec.pts[i];
        let b = spec.pts[i + 1];
        let lo_u = a[0].min(b[0]);
        let hi_u = a[0].max(b[0]);
        if u >= lo_u && u <= hi_u {
            let span = (b[0] - a[0]).abs();
            let f = if span > 1e-5 { ((u - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0) } else { 0.0 };
            let wa = if a[3] > 1e-4 { a[3] } else { def_w };
            let wb = if b[3] > 1e-4 { b[3] } else { def_w };
            return (a[1] + (b[1] - a[1]) * f, wa + (wb - wa) * f);
        }
    }
    if (u - first[0]).abs() < (u - last[0]).abs() {
        (first[1], if first[3] > 1e-4 { first[3] } else { def_w })
    } else {
        (last[1], if last[3] > 1e-4 { last[3] } else { def_w })
    }
}

#[inline]
fn eval_stroke_single(spec: &Paint3dSpec, p: [f32; 3]) -> f32 {
    let n = spec.pts_len as usize;
    if n < 2 {
        return 0.0;
    }
    let def_w = spec.stroke_w.max(0.002);
    match spec.fill {
        FillSide::Stroke => {
            let mut best_t = 0.0f32;
            for i in 0..(n - 1) {
                let a = spec.pts[i];
                let b = spec.pts[i + 1];
                let (d, h) = seg_dist_and_h(p, a, b, spec.proj);
                let wa = if a[3] > 1e-4 { a[3] } else { def_w };
                let wb = if b[3] > 1e-4 { b[3] } else { def_w };
                let w = (wa + (wb - wa) * h).max(0.002);
                if d < w {
                    let edge = (w * spec.soft.clamp(0.05, 0.95)).max(0.001);
                    let t = 1.0 - smoothstep(w - edge, w, d);
                    if t > best_t {
                        best_t = t;
                    }
                }
            }
            best_t
        }
        FillSide::Below | FillSide::Above | FillSide::Band => {
            let (u, u_gate) = if spec.wrap_cyl {
                // 360-degree cylindrical azimuth in degrees [-180, 180] around spec.pos (cx, *, cz)
                let deg = (p[0] - spec.pos[0]).atan2(p[2] - spec.pos[2]).to_degrees();
                (deg, 1.0f32)
            } else {
                let px = if spec.proj == StrokeProj::ProjX { p[2] } else { p[0] };
                let first = spec.pts[0][0];
                let last = spec.pts[n - 1][0];
                let (umin, umax) = (first.min(last), first.max(last));
                let feather_u = (def_w.max(0.02) * 1.5).max(0.015);
                let g = smoothstep(umin - feather_u, umin + feather_u * 0.25, px)
                    * (1.0 - smoothstep(umax - feather_u * 0.25, umax + feather_u, px));
                (px, g)
            };
            if u_gate <= 1e-4 {
                return 0.0;
            }
            let (yc, local_w) = eval_curve_y(spec, u);
            let edge = (local_w * spec.soft.clamp(0.08, 1.0)).max(0.003);
            match spec.fill {
                FillSide::Below => smoothstep(-edge, edge, yc - p[1]) * u_gate,
                FillSide::Above => smoothstep(-edge, edge, p[1] - yc) * u_gate,
                FillSide::Band => (1.0 - smoothstep(local_w - edge, local_w, (p[1] - yc).abs())) * u_gate,
                FillSide::Stroke => 0.0,
            }
        }
    }
}

#[inline]
pub(super) fn eval_stroke3d(spec: &Paint3dSpec, p: [f32; 3], n: [f32; 3]) -> f32 {
    let g = bounds_and_nrm_gate(spec, p, n);
    if g <= 1e-4 {
        return 0.0;
    }
    let mut t = eval_stroke_single(spec, p);
    if spec.sym_x {
        let pm = [-p[0], p[1], p[2]];
        t = t.max(eval_stroke_single(spec, pm));
    }
    clamp01(t * g)
}
