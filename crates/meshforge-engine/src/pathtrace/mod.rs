mod bvh;
mod denoise;
mod trace;

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::{Arc, OnceLock};

use crate::math::{lerp_f32, Mat4, Vec3};
use crate::particles::evaluate_emitter_at;
use crate::render::{load_hdri_cached, HdriMap, TonemapMode};
use crate::scene::{MaterialDef, SceneEngine};
use crate::textures::{encode_png, generate_texture_maps_min_res, hex_to_rgb_f32, TextureMaps};
use crate::vfx::{evaluate_vfx_frame_cached, VfxFrame};
use bvh::{get_or_build_blas, Blas, BlasTriShade, BuildTri, Tlas, TlasInstance, TriGeom};
use trace::{trace_and_resolve_rgba, TraceParams};

#[inline]
pub(super) fn srgb_to_lin(c: [f32; 3]) -> [f32; 3] {
    let f = |x: f32| x * (x * (x * 0.305306011 + 0.682171111) + 0.012522878);
    [f(c[0]), f(c[1]), f(c[2])]
}

pub(super) fn srgb_lut() -> &'static [u8; 1025] {
    static LUT: OnceLock<[u8; 1025]> = OnceLock::new();
    LUT.get_or_init(|| {
        let mut t = [0u8; 1025];
        for i in 0..=1024 {
            t[i] = ((i as f32 / 1024.0).powf(1.0 / 2.2) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        t
    })
}

#[inline]
pub(super) fn pow_u32(mut base: f32, mut exp: u32) -> f32 {
    let mut acc = 1.0f32;
    while exp > 0 {
        if (exp & 1) != 0 { acc *= base; }
        base *= base;
        exp >>= 1;
    }
    acc
}

#[inline]
pub(super) fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) struct Rng(u32);
impl Rng {
    #[inline]
    pub(super) fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(747796405).wrapping_add(2891336453);
        let word = ((self.0 >> ((self.0 >> 28).wrapping_add(4))) ^ self.0).wrapping_mul(277803737);
        let res = (word >> 22) ^ word;
        (res as f32) * (1.0 / 4294967296.0)
    }
}


#[derive(Clone, Copy)]
pub(super) struct PtLight {
    pub(super) kind: u8, // 0=dir, 1=point, 2=area, 3=spot
    pub(super) pos: Vec3,
    pub(super) dir: Vec3,
    pub(super) col: [f32; 3],
    pub(super) intensity: f32,
    pub(super) size: f32,
    pub(super) cos_outer: f32,
    pub(super) cos_inner: f32,
}

#[derive(Clone, Copy)]
pub(super) struct PtFog {
    pub(super) col: [f32; 3],
    pub(super) density: f32,
    pub(super) height: f32,
}

#[derive(Clone)]
pub(super) struct PtMat {
    pub(super) base: [f32; 3],
    pub(super) emissive: [f32; 3],
    pub(super) em_int: f32,
    pub(super) bloom: f32,
    pub(super) rough: f32,
    pub(super) metal: f32,
    pub(super) clearcoat: f32,
    pub(super) sheen: f32,
    pub(super) iridescence: f32,
    pub(super) sss: f32,
    pub(super) transmission: f32,
    pub(super) ior: f32,
    pub(super) bump_scale: f32,
    pub(super) uv_scale: [f32; 2],
    pub(super) triplanar: bool,
    pub(super) top_lin: [f32; 3],
    pub(super) top_amt: f32,
    pub(super) cav_lin: [f32; 3],
    pub(super) cav_amt: f32,
    pub(super) edge_lin: [f32; 3],
    pub(super) edge_amt: f32,
    pub(super) em_mask: u8,
    pub(super) em_thresh: f32,
    pub(super) tex: Option<Arc<TextureMaps>>,
    pub(super) vfx: Option<Arc<VfxFrame>>,
    pub(super) vfx_add: bool,
    pub(super) is_water: bool,
    pub(super) alpha_test: f32,
    pub(super) tex_has_alpha: bool,
    pub(super) has_vfx_shader: bool,
    pub(super) opacity: f32,
    pub(super) fresnel: f32,
    pub(super) fresnel_fade: f32,
    pub(super) fade_u: [f32; 2],
    pub(super) fade_v: [f32; 2],
    pub(super) fade_r: [f32; 2],
    pub(super) clip_u: [f32; 2],
    pub(super) streaks: [f32; 2],
    pub(super) alpha_noise: [f32; 2],
    pub(super) erode: [f32; 2],
    pub(super) alpha_cut: [f32; 2],
    pub(super) uv_scroll: [f32; 2],
    pub(super) uv_swap: bool,
    pub(super) ramp_cols: [[f32; 3]; 3],
    pub(super) ramp_stops: u8,
    pub(super) ramp_mode: u8,
    pub(super) volumetric: f32,
    pub(super) dissolve: [f32; 3],
    pub(super) dissolve_lin: [f32; 3],
    pub(super) dissolve_int: f32,
}

#[derive(Clone, Copy)]
pub(super) struct BilinearTap {
    pub(super) i00: usize,
    pub(super) i10: usize,
    pub(super) i01: usize,
    pub(super) i11: usize,
    pub(super) fx: f32,
    pub(super) fy: f32,
}

#[inline]
pub(super) fn bilinear_tap(w: u32, h: u32, u: f32, v: f32) -> BilinearTap {
    let uu = (u - u.floor()) * w as f32;
    let vv = (1.0 - v - (1.0 - v).floor()) * h as f32;
    let x0f = uu.floor();
    let y0f = vv.floor();
    let x0 = (x0f as u32) % w;
    let y0 = (y0f as u32) % h;
    let x1 = if x0 + 1 == w { 0 } else { x0 + 1 };
    let y1 = if y0 + 1 == h { 0 } else { y0 + 1 };
    let ws = w as usize;
    BilinearTap {
        i00: (y0 as usize * ws + x0 as usize) * 4,
        i10: (y0 as usize * ws + x1 as usize) * 4,
        i01: (y1 as usize * ws + x0 as usize) * 4,
        i11: (y1 as usize * ws + x1 as usize) * 4,
        fx: uu - x0f,
        fy: vv - y0f,
    }
}

#[inline]
pub(super) fn sample_nearest_idx(w: u32, h: u32, u: f32, v: f32) -> usize {
    let uu = (u - u.floor()) * w as f32;
    let vv = (1.0 - v - (1.0 - v).floor()) * h as f32;
    let x = (uu.floor() as u32).min(w.saturating_sub(1)) as usize;
    let y = (vv.floor() as u32).min(h.saturating_sub(1)) as usize;
    (y * w as usize + x) * 4
}

#[inline]
pub(super) fn sample_tap_rgb(buf: &[u8], t: BilinearTap) -> [f32; 3] {
    const INV255: f32 = 1.0 / 255.0;
    [
        lerp_f32(lerp_f32(buf[t.i00] as f32, buf[t.i10] as f32, t.fx), lerp_f32(buf[t.i01] as f32, buf[t.i11] as f32, t.fx), t.fy) * INV255,
        lerp_f32(lerp_f32(buf[t.i00 + 1] as f32, buf[t.i10 + 1] as f32, t.fx), lerp_f32(buf[t.i01 + 1] as f32, buf[t.i11 + 1] as f32, t.fx), t.fy) * INV255,
        lerp_f32(lerp_f32(buf[t.i00 + 2] as f32, buf[t.i10 + 2] as f32, t.fx), lerp_f32(buf[t.i01 + 2] as f32, buf[t.i11 + 2] as f32, t.fx), t.fy) * INV255,
    ]
}

#[inline]
pub(super) fn sample_tap_a(buf: &[u8], t: BilinearTap) -> f32 {
    const INV255: f32 = 1.0 / 255.0;
    lerp_f32(
        lerp_f32(buf[t.i00 + 3] as f32, buf[t.i10 + 3] as f32, t.fx),
        lerp_f32(buf[t.i01 + 3] as f32, buf[t.i11 + 3] as f32, t.fx),
        t.fy,
    ) * INV255
}

fn detect_pt_tex_has_alpha(tm: &TextureMaps) -> bool {
    let step = (tm.albedo.len() / 4 / 2048).max(1);
    for px in tm.albedo.chunks_exact(4).step_by(step) {
        if px[3] < 250 {
            return true;
        }
    }
    false
}

#[inline]
pub(super) fn sample_tap_r(buf: &[u8], t: BilinearTap) -> f32 {
    lerp_f32(
        lerp_f32(buf[t.i00 >> 2] as f32, buf[t.i10 >> 2] as f32, t.fx),
        lerp_f32(buf[t.i01 >> 2] as f32, buf[t.i11 >> 2] as f32, t.fx),
        t.fy,
    ) * (1.0 / 255.0)
}

#[derive(Clone)]
pub(super) struct EnvParams {
    pub(super) low: [f32; 3],
    pub(super) mid: [f32; 3],
    pub(super) high: [f32; 3],
    pub(super) sun_dir: Vec3,
    pub(super) sun_col: [f32; 3],
    pub(super) strip_col: [f32; 3],
    pub(super) rim_dir: Vec3,
    pub(super) floor_col: [f32; 3],
    pub(super) bounce_col: [f32; 3],
    pub(super) is_outdoor: bool,
    pub(super) softbox: f32,
    pub(super) cyclorama: bool,
    pub(super) hdri: Option<Arc<HdriMap>>,
}

impl EnvParams {
    pub(super) fn from_scene(env: &str, def: &crate::scene::EnvDef, hdri: Option<Arc<HdriMap>>) -> Self {
        let mut s = Self::from_name(env, hdri);
        let hex_lin = |h: &str| {
            let c = crate::textures::hex_to_rgb_f32(h);
            [c[0] * c[0], c[1] * c[1], c[2] * c[2]]
        };
        if let Some(ref h) = def.zenith { s.high = hex_lin(h); }
        if let Some(ref h) = def.horizon { s.mid = hex_lin(h); }
        if let Some(ref h) = def.ground {
            s.low = hex_lin(h);
            s.floor_col = s.low;
            if def.bounce.is_none() {
                s.bounce_col = pt_neutral_bounce(s.low);
            }
        }
        if let Some(ref h) = def.bounce {
            s.bounce_col = hex_lin(h);
        }
        if let Some(sd) = def.sun_dir {
            let v = Vec3::from_arr(sd);
            if v.len() > 1e-4 { s.sun_dir = v.norm(); }
        }
        if let Some(ref h) = def.sun_color {
            let c = hex_lin(h);
            let mult = def.sun_intensity.unwrap_or(1.0).max(0.2) * 5.5;
            s.sun_col = [c[0] * mult, c[1] * mult, c[2] * mult];
        } else if let Some(si) = def.sun_intensity {
            let k = si.clamp(0.0, 6.0);
            s.sun_col = [s.sun_col[0] * k, s.sun_col[1] * k, s.sun_col[2] * k];
        }
        if let Some(ref h) = def.key_color {
            let c = hex_lin(h);
            s.sun_col = [c[0] * 6.0, c[1] * 6.0, c[2] * 6.0];
        }
        if let Some(ref h) = def.rim_color {
            let c = hex_lin(h);
            s.strip_col = [c[0] * 2.5, c[1] * 2.5, c[2] * 2.5];
        }
        if let Some(sb) = def.softbox {
            s.softbox = sb.clamp(0.0, 2.5);
        }
        if let Some(cyc) = def.cyclorama {
            s.cyclorama = cyc;
        }
        s
    }

    pub(super) fn from_name(env: &str, hdri: Option<Arc<HdriMap>>) -> Self {
        let rim_dir = Vec3::new(-0.72, 0.45, -0.52).norm();
        let mk = |low: [f32; 3], mid: [f32; 3], high: [f32; 3], sun_dir: Vec3, sun_col: [f32; 3], strip_col: [f32; 3], rim_d: Vec3, floor_col: [f32; 3], is_outdoor: bool, softbox: f32, cyclorama: bool, hdri: Option<Arc<HdriMap>>| Self {
            low, mid, high, sun_dir, sun_col, strip_col, rim_dir: rim_d, floor_col,
            bounce_col: pt_neutral_bounce(low), is_outdoor, softbox, cyclorama, hdri,
        };
        match env {
            "studio_dark" | "dark_studio" | "turntable" => mk(
                [0.022, 0.026, 0.034], [0.029, 0.035, 0.046], [0.011, 0.014, 0.020],
                Vec3::new(0.55, 0.72, 0.45).norm(), [4.2, 3.85, 3.4], [2.8, 2.9, 3.1],
                rim_dir, [0.025, 0.030, 0.040], false, 1.35, true, hdri,
            ),
            "day" => mk(
                [0.24, 0.30, 0.28], [0.58, 0.78, 0.96], [0.16, 0.44, 0.88],
                Vec3::new(0.55, 0.72, 0.42).norm(), [6.5, 5.8, 4.6], [0.0, 0.0, 0.0],
                rim_dir, [0.22, 0.28, 0.24], true, 0.0, false, hdri,
            ),
            "roblox_day" => mk(
                [0.26, 0.30, 0.35], [0.60, 0.74, 0.90], [0.24, 0.48, 0.84],
                Vec3::new(0.50, 0.76, 0.42).norm(), [6.0, 5.65, 5.05], [0.0, 0.0, 0.0],
                rim_dir, [0.24, 0.27, 0.29], true, 0.0, false, hdri,
            ),
            "twilight" | "roblox_twilight" => mk(
                [0.055, 0.052, 0.095], [0.42, 0.20, 0.18], [0.04, 0.075, 0.22],
                Vec3::new(0.76, 0.19, 0.62).norm(), [6.4, 3.1, 1.5], [0.0, 0.0, 0.0],
                rim_dir, [0.08, 0.075, 0.11], true, 0.0, false, hdri,
            ),
            "sunset" => mk(
                [0.11, 0.065, 0.08], [0.64, 0.25, 0.12], [0.06, 0.09, 0.24],
                Vec3::new(0.74, 0.20, 0.64).norm(), [7.4, 3.4, 1.2], [0.0, 0.0, 0.0],
                rim_dir, [0.16, 0.11, 0.11], true, 0.0, false, hdri,
            ),
            "neon" => mk(
                [0.025, 0.02, 0.055], [0.09, 0.045, 0.16], [0.02, 0.018, 0.065],
                Vec3::new(0.5, 0.7, 0.5).norm(), [1.6, 3.8, 4.8], [1.4, 0.5, 1.8],
                rim_dir, [0.04, 0.045, 0.075], false, 0.45, false, hdri,
            ),
            "night" | "night_moon" | "moon_night" | "moon" => mk(
                [0.008, 0.012, 0.026], [0.024, 0.042, 0.088], [0.008, 0.016, 0.046],
                Vec3::new(0.55, 0.48, -0.68).norm(), [1.4, 1.9, 3.0], [0.0, 0.0, 0.0],
                rim_dir, [0.032, 0.04, 0.06], true, 0.0, false, hdri,
            ),
            "forest" | "jungle" => mk(
                [0.045, 0.065, 0.020], [0.145, 0.245, 0.055], [0.220, 0.340, 0.095],
                Vec3::new(-0.55, 0.72, 0.42).norm(), [6.8, 5.6, 3.6], [0.0, 0.0, 0.0],
                rim_dir, [0.11, 0.075, 0.045], true, 0.0, false, hdri,
            ),
            "jungle_sun" | "jungle_mist" => mk(
                [0.035, 0.042, 0.022], [0.36, 0.42, 0.26], [0.92, 0.94, 0.72],
                Vec3::new(0.28, 0.68, -0.68).norm(), [9.5, 7.8, 4.4], [0.0, 0.0, 0.0],
                Vec3::new(-0.42, 0.62, -0.66).norm(), [0.10, 0.07, 0.04], true, 0.0, false, hdri,
            ),
            "void" | "abyss" => mk(
                [0.0008, 0.002, 0.006], [0.0012, 0.003, 0.009], [0.0005, 0.0012, 0.004],
                Vec3::new(0.45, 0.72, 0.55).norm(), [0.9, 2.2, 3.6], [0.25, 0.85, 1.65],
                rim_dir, [0.002, 0.005, 0.014], false, 0.0, false, hdri,
            ),
            _ => mk(
                [0.075, 0.082, 0.096], [0.165, 0.178, 0.202], [0.085, 0.095, 0.115],
                Vec3::new(0.55, 0.75, 0.45).norm(), [4.2, 3.9, 3.5], [3.6, 3.7, 3.9],
                rim_dir, [0.11, 0.12, 0.14], false, 1.0, true, hdri,
            ),
        }
    }
}

#[inline]
fn pt_neutral_bounce(low: [f32; 3]) -> [f32; 3] {
    let lum = (low[0] * 0.2126 + low[1] * 0.7152 + low[2] * 0.0722).clamp(0.003, 0.35);
    [
        lerp_f32(lum, low[0], 0.22),
        lerp_f32(lum, low[1], 0.22),
        lerp_f32(lum, low[2], 0.22),
    ]
}

#[inline]
pub(super) fn sample_env(d: Vec3, env: &EnvParams, for_bg: bool) -> [f32; 3] {
    if let Some(ref hdr) = env.hdri {
        return hdr.sample(d, 0.0);
    }
    let t = smoothstep(-0.42, 0.78, d.y);
    let dy = (d.y - 0.04) * if env.cyclorama { 1.8 } else { 3.0 };
    let h_band = (-dy * dy).exp();
    let hb = h_band * if env.cyclorama { 0.28 } else { 0.65 };
    let low_c = if for_bg { env.low } else { env.bounce_col };
    let mut r = lerp_f32(lerp_f32(low_c[0], env.high[0], t), env.mid[0], hb);
    let mut g = lerp_f32(lerp_f32(low_c[1], env.high[1], t), env.mid[1], hb);
    let mut b = lerp_f32(lerp_f32(low_c[2], env.high[2], t), env.mid[2], hb);

    if !for_bg && (env.low[0] >= 0.002 || env.softbox > 0.005) {
        let key_box = pow_u32(d.dot(env.sun_dir).max(0.0), 18) * smoothstep(-0.06, 0.12, d.y);
        if env.is_outdoor {
            r += env.sun_col[0] * key_box;
            g += env.sun_col[1] * key_box;
            b += env.sun_col[2] * key_box;
            if env.softbox > 0.005 {
                let sb = env.softbox;
                let top_tent = smoothstep(0.28, 0.85, d.y) * 0.45 * sb;
                r += top_tent;
                g += top_tent;
                b += top_tent * 1.04;
            }
        } else {
            let overhead = smoothstep(0.68, 0.88, d.y) * smoothstep(0.58, 0.22, d.x.abs());
            let rim_box = pow_u32(d.dot(env.rim_dir).max(0.0), 14);
            r += env.strip_col[0] * overhead + env.sun_col[0] * key_box + 0.75 * rim_box;
            g += env.strip_col[1] * overhead + env.sun_col[1] * key_box + 1.05 * rim_box;
            b += env.strip_col[2] * overhead + env.sun_col[2] * key_box + 1.65 * rim_box;
            if env.softbox > 0.005 {
                let sb = env.softbox;
                let right_dir = Vec3::new(0.84, 0.36, 0.41).norm();
                let left_dir = Vec3::new(-0.76, 0.46, 0.45).norm();
                let front_dir = Vec3::new(0.18, 0.24, 0.95).norm();
                let right_box = pow_u32(d.dot(right_dir).max(0.0), 4) * 0.62 * sb;
                let left_box = pow_u32(d.dot(left_dir).max(0.0), 4) * 0.54 * sb;
                let top_tent = smoothstep(0.28, 0.85, d.y) * 0.48 * sb;
                let front_card = pow_u32(d.dot(front_dir).max(0.0), 4) * 0.36 * sb;
                r += right_box * 1.12 + left_box * 1.05 + top_tent * 0.96 + front_card * 1.02;
                g += right_box * 1.06 + left_box * 1.04 + top_tent * 0.98 + front_card * 1.00;
                b += right_box * 0.96 + left_box * 1.12 + top_tent * 1.04 + front_card * 1.02;
            }
        }
    }
    [r, g, b]
}

#[inline]
pub(super) fn make_basis(n: Vec3) -> (Vec3, Vec3) {
    let up = if n.y.abs() < 0.95 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let t = up.cross(n).norm();
    let b = n.cross(t);
    (t, b)
}

#[inline]
pub(super) fn sample_cosine_hemisphere(n: Vec3, rng: &mut Rng) -> Vec3 {
    let r1 = rng.next_f32();
    let r2 = rng.next_f32();
    let (sp, cp) = (TAU * r1).sin_cos();
    let rad = r2.sqrt();
    let (t, b) = make_basis(n);
    t * (rad * cp) + b * (rad * sp) + n * (1.0 - r2).max(0.0).sqrt()
}

#[inline]
pub(super) fn sample_cone(dir: Vec3, spread: f32, rng: &mut Rng) -> Vec3 {
    let (t, b) = make_basis(dir);
    let r = rng.next_f32().sqrt() * spread;
    let (sa, ca) = (rng.next_f32() * TAU).sin_cos();
    (dir + t * (r * ca) + b * (r * sa)).norm()
}


#[allow(dead_code)]
pub fn pathtrace_png(engine: &SceneEngine, width: u32, height: u32, samples: u32) -> Vec<u8> {
    pathtrace_png_full(engine, width, height, samples, 512, false)
}

#[allow(dead_code)]
pub fn pathtrace_png_ex(engine: &SceneEngine, width: u32, height: u32, samples: u32, min_tex_res: u32) -> Vec<u8> {
    pathtrace_png_full(engine, width, height, samples, min_tex_res, false)
}

pub fn pathtrace_png_full(engine: &SceneEngine, width: u32, height: u32, samples: u32, min_tex_res: u32, alpha: bool) -> Vec<u8> {
    let w = width.clamp(64, 3840);
    let h = height.clamp(64, 2160);
    let rgba = pathtrace_rgba_full(engine, w, h, samples, min_tex_res, alpha);
    encode_png(w, h, &rgba)
}

pub fn pathtrace_rgba_full(engine: &SceneEngine, width: u32, height: u32, samples: u32, min_tex_res: u32, alpha: bool) -> Vec<u8> {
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
            .map(|stack| evaluate_vfx_frame_cached(stack, cur_t, 256));
        let (anim_col, anim_em_int, anim_op) = engine.resolved_material_at(mat, cur_t);
        let base_col = anim_col.unwrap_or_else(|| hex_to_rgb_f32(&mat.color));
        let em_mask = match mat.em_mask.as_deref() {
            Some("high") | Some("bright") => 1,
            Some("low") | Some("dark") => 2,
            Some("edge") | Some("rim") => 3,
            _ => 0,
        };
        let tex_arc = mat.texture.as_ref().map(|r| generate_texture_maps_min_res(r, min_tex_res));
        let tex_has_alpha = tex_arc.as_deref().map(detect_pt_tex_has_alpha).unwrap_or(false);
        let is_water = mat.blend == "water"
            || ((mat.blend == "opaque" || mat.blend == "water")
                && mat.texture.as_ref().map(|t| {
                    matches!(t.kind.as_str(), "water" | "ocean" | "waves" | "sea")
                }).unwrap_or(false));
        let is_pbr_alpha_cutout = tex_has_alpha
            && !is_water
            && vfx_frame.is_none()
            && anim_em_int <= 0.01
            && mat.volumetric <= 0.01
            && mat.vfx_ramp.is_empty()
            && mat.transmission <= 0.05
            && (mat.blend == "alpha" || mat.alpha_cut[0] > 0.0);
        let alpha_test = if is_pbr_alpha_cutout {
            mat.alpha_cut[0].max(0.45).clamp(0.15, 0.92)
        } else {
            0.0
        };
        let anim_clip_u = engine.resolved_clip_u_at(None, mat, cur_t);
        let has_uv_fx = mat.fade_u[0] > 1e-4
            || mat.fade_u[1] > 1e-4
            || mat.fade_v[0] > 1e-4
            || mat.fade_v[1] > 1e-4
            || mat.fade_r[0] > 1e-4
            || mat.fade_r[1] > 1e-4
            || mat.streaks[1] > 1e-4
            || mat.alpha_noise[1] > 1e-4
            || mat.erode[0] > 1e-4
            || (!is_pbr_alpha_cutout && mat.alpha_cut[0] > 1e-4)
            || anim_clip_u[0] > 1e-4
            || anim_clip_u[1] < 0.9999
            || mat.vfx_ramp.len() >= 2;
        let has_vfx_shader = !is_water
            && !is_pbr_alpha_cutout
            && vfx_frame.is_none()
            && mat.transmission <= 0.05
            && (mat.blend == "add" || mat.blend == "alpha" || mat.volumetric > 0.01 || has_uv_fx || anim_op < 0.99);
        let mut ramp_cols = [[0.0f32; 3]; 3];
        let ramp_stops = mat.vfx_ramp.len().min(3) as u8;
        for (ri, hex) in mat.vfx_ramp.iter().take(3).enumerate() {
            ramp_cols[ri] = srgb_to_lin(hex_to_rgb_f32(hex));
        }
        let ramp_mode = match mat.ramp_mode.as_str() {
            "v" | "across" | "width" => 1,
            "u" | "along" | "length" => 2,
            "radial" | "ring" | "disc" => 3,
            "fresnel" | "rim" => 4,
            _ => 0,
        };
        mats.push(PtMat {
            base: srgb_to_lin(base_col),
            emissive: srgb_to_lin(hex_to_rgb_f32(&mat.emissive)),
            em_int: anim_em_int,
            bloom: mat.bloom.clamp(0.0, 3.0),
            rough: if is_water {
                if mat.roughness >= 0.45 { 0.04 } else { mat.roughness.clamp(0.015, 0.22) }
            } else {
                mat.roughness.clamp(0.008, 1.0)
            },
            metal: if is_water { 0.0 } else { mat.metallic.clamp(0.0, 1.0) },
            clearcoat: if is_water { 0.85 } else { mat.clearcoat.clamp(0.0, 1.0) },
            sheen: mat.sheen.clamp(0.0, 1.0),
            iridescence: mat.iridescence.clamp(0.0, 1.0),
            sss: mat.sss.clamp(0.0, 1.0),
            transmission: if is_water { 0.86 } else { mat.transmission.clamp(0.0, 1.0) },
            ior: if is_water { 1.333 } else { mat.ior.clamp(1.0, 2.6) },
            bump_scale: mat.texture.as_ref().map(|t| t.bump).unwrap_or(0.0),
            uv_scale: if mat.uv_world_scale > 1e-4 { [mat.uv_world_scale * 2.0, mat.uv_world_scale * 2.0] } else { mat.uv_scale },
            triplanar: mat.triplanar || mat.uv_world_scale > 1e-4,
            top_lin: mat.top_color.as_deref().map(|c| {
                let rgb = hex_to_rgb_f32(c);
                let sat = mat.top_sat.clamp(0.0, 2.5);
                let l = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
                srgb_to_lin([
                    (l + (rgb[0] - l) * sat).clamp(0.0, 1.0),
                    (l + (rgb[1] - l) * sat).clamp(0.0, 1.0),
                    (l + (rgb[2] - l) * sat).clamp(0.0, 1.0),
                ])
            }).unwrap_or([0.0; 3]),
            top_amt: if mat.top_color.is_some() { mat.top_amount.clamp(0.0, 1.5) } else { 0.0 },
            cav_lin: mat.cavity_color.as_deref().map(|c| srgb_to_lin(hex_to_rgb_f32(c))).unwrap_or([0.0; 3]),
            cav_amt: if mat.cavity_color.is_some() { mat.cavity_amount.clamp(0.0, 1.0) } else { 0.0 },
            edge_lin: mat.edge_color.as_deref().map(|c| srgb_to_lin(hex_to_rgb_f32(c))).unwrap_or([0.0; 3]),
            edge_amt: if mat.edge_color.is_some() { mat.edge_amount.clamp(0.0, 1.0) } else { 0.0 },
            em_mask,
            em_thresh: mat.em_thresh.clamp(0.05, 0.98),
            tex: tex_arc,
            vfx_add: mat.blend != "alpha",
            vfx: vfx_frame,
            is_water,
            alpha_test,
            tex_has_alpha,
            has_vfx_shader,
            opacity: anim_op.clamp(0.0, 1.0),
            fresnel: mat.fresnel.clamp(0.0, 5.0),
            fresnel_fade: mat.fresnel_fade.clamp(0.0, 6.0),
            fade_u: mat.fade_u,
            fade_v: mat.fade_v,
            fade_r: mat.fade_r,
            clip_u: anim_clip_u,
            streaks: mat.streaks,
            alpha_noise: mat.alpha_noise,
            erode: mat.erode,
            alpha_cut: mat.alpha_cut,
            uv_scroll: mat.uv_scroll,
            uv_swap: mat.uv_swap,
            ramp_cols,
            ramp_stops,
            ramp_mode,
            volumetric: mat.volumetric.clamp(0.0, 1.0),
            dissolve: mat.dissolve,
            dissolve_lin: srgb_to_lin(hex_to_rgb_f32(
                mat.dissolve_color.as_deref().unwrap_or(if mat.emissive_intensity > 0.01 { &mat.emissive } else { "#ffaa33" }),
            )),
            dissolve_int: if mat.dissolve_intensity > 0.01 { mat.dissolve_intensity } else { 3.2 },
        });
    }
    let def_idx = *mat_map.get("default").unwrap_or(&0);
    if mats.is_empty() {
        mats.push(PtMat {
            base: srgb_to_lin(hex_to_rgb_f32(&default_mat.color)),
            emissive: [0.0; 3], em_int: 0.0, bloom: 1.0, rough: 0.55, metal: 0.1,
            clearcoat: 0.0, sheen: 0.0, iridescence: 0.0, sss: 0.0, transmission: 0.0, ior: 1.5, bump_scale: 0.0, uv_scale: [1.0, 1.0],
            triplanar: false, top_lin: [0.0; 3], top_amt: 0.0, cav_lin: [0.0; 3], cav_amt: 0.0, edge_lin: [0.0; 3], edge_amt: 0.0,
            em_mask: 0, em_thresh: 0.55, tex: None, vfx: None, vfx_add: true,
            is_water: false, alpha_test: 0.0, tex_has_alpha: false, has_vfx_shader: false, opacity: 1.0, fresnel: 0.0, fresnel_fade: 0.0,
            fade_u: [0.0; 2], fade_v: [0.0; 2], fade_r: [0.0; 2], clip_u: [0.0, 1.0],
            streaks: [0.0; 2], alpha_noise: [0.0; 2], erode: [0.0; 2], alpha_cut: [0.0; 2],
            uv_scroll: [0.0; 2], uv_swap: false, ramp_cols: [[0.0; 3]; 3], ramp_stops: 0, ramp_mode: 0,
            volumetric: 0.0, dissolve: [0.0; 3], dissolve_lin: [1.0, 0.5, 0.1], dissolve_int: 3.2,
        });
    }

    let built = engine.build_all_meshes();
    let mut frame_blas: HashMap<usize, Arc<Blas>> = HashMap::with_capacity(built.len());
    let mut instances: Vec<TlasInstance> = Vec::with_capacity(built.len() + 1);
    let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    let mut has_ground = false;

    for (obj, mesh_arc, wm) in built {
        if obj.kind == "plane" || obj.kind == "terrain" || obj.kind == "floor" {
            has_ground = true;
        }
        if mesh_arc.indices.len() < 3 {
            continue;
        }
        let mut mat_idx = *mat_map.get(&obj.material).unwrap_or(&def_idx);
        if let Some(src_mat) = engine.state.materials.get(&obj.material) {
            if let Some(ref rec) = src_mat.texture {
                if crate::textures::texture_needs_mesh_geo(rec) {
                    let mut geo_mat = mats[mat_idx].clone();
                    geo_mat.tex = Some(crate::textures::generate_texture_maps_for_mesh(rec, &mesh_arc, &wm, min_tex_res));
                    mat_idx = mats.len();
                    mats.push(geo_mat);
                }
            }
        }
        let det3 = wm.m[0] * (wm.m[5] * wm.m[10] - wm.m[6] * wm.m[9])
            - wm.m[4] * (wm.m[1] * wm.m[10] - wm.m[2] * wm.m[9])
            + wm.m[8] * (wm.m[1] * wm.m[6] - wm.m[2] * wm.m[5]);
        if det3.abs() > 1e-10 && !obj.face_mats.is_empty() {
            let n_tri = mesh_arc.indices.len() / 3;
            let mut tri_mats = vec![mat_idx; n_tri];
            for (sel, mid) in &obj.face_mats {
                if let Some(&fm_idx) = mat_map.get(mid) {
                    for ti in crate::mesh::select_triangles(&mesh_arc, sel) {
                        if ti < n_tri {
                            tri_mats[ti] = fm_idx;
                        }
                    }
                }
            }
            let mut by_mat: std::collections::BTreeMap<usize, Vec<u32>> = std::collections::BTreeMap::new();
            for (ti, t) in mesh_arc.indices.chunks_exact(3).enumerate() {
                by_mat.entry(tri_mats[ti]).or_default().extend_from_slice(t);
            }
            let inv_wm = wm.inverse();
            let normal_mat = wm.normal_matrix();
            for (m_idx, sub_idx) in by_mat {
                if sub_idx.len() < 3 { continue; }
                let sub_mesh = crate::mesh::Mesh {
                    positions: mesh_arc.positions.clone(),
                    normals: mesh_arc.normals.clone(),
                    uvs: mesh_arc.uvs.clone(),
                    indices: sub_idx,
                    colors: mesh_arc.colors.clone(),
                };
                let blas = Arc::new(Blas::build_from_mesh(&sub_mesh));
                if blas.is_empty() { continue; }
                let world_bounds = blas.bounds().transform(&wm);
                bmin = bmin.min(world_bounds.mn);
                bmax = bmax.max(world_bounds.mx);
                instances.push(TlasInstance {
                    blas,
                    wm,
                    inv_wm,
                    normal_mat,
                    world_bounds,
                    centroid: (world_bounds.mn + world_bounds.mx) * 0.5,
                    mat_idx: m_idx,
                    cull_backface: if obj.inverted_hull { if det3 < 0.0 { -1 } else { 1 } } else { 0 },
                });
            }
        } else if det3.abs() > 1e-10 {
            let blas = get_or_build_blas(&mesh_arc, &mut frame_blas);
            if blas.is_empty() {
                continue;
            }
            let world_bounds = blas.bounds().transform(&wm);
            bmin = bmin.min(world_bounds.mn);
            bmax = bmax.max(world_bounds.mx);
            let inv_wm = wm.inverse();
            let normal_mat = wm.normal_matrix();
            instances.push(TlasInstance {
                blas,
                wm,
                inv_wm,
                normal_mat,
                world_bounds,
                centroid: (world_bounds.mn + world_bounds.mx) * 0.5,
                mat_idx,
                cull_backface: if obj.inverted_hull { if det3 < 0.0 { -1 } else { 1 } } else { 0 },
            });
        } else {
            // Degenerate/singular scale fallback: bake triangles in world space into an ephemeral BLAS
            let nm = wm.normal_matrix();
            let v_len = mesh_arc.positions.len();
            let wpos: Vec<Vec3> = mesh_arc
                .positions
                .iter()
                .map(|&p| wm.transform_point(Vec3::from_arr(p)))
                .collect();
            let wnrm: Vec<Vec3> = mesh_arc
                .normals
                .iter()
                .map(|&n| Mat4::transform_normal_with(&nm, Vec3::from_arr(n)))
                .collect();
            let has_vc = mesh_arc.colors.len() == v_len;
            let has_uv = mesh_arc.uvs.len() == v_len;
            let w_curv = crate::render::compute_vertex_curvature(&wpos, &wnrm, &mesh_arc.indices);
            let mut btris = Vec::with_capacity(mesh_arc.indices.len() / 3);
            let mut shades = Vec::with_capacity(mesh_arc.indices.len() / 3);
            for t in mesh_arc.indices.chunks_exact(3) {
                let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
                if i0 >= v_len || i1 >= v_len || i2 >= v_len {
                    continue;
                }
                let (p0, p1, p2) = (wpos[i0], wpos[i1], wpos[i2]);
                let e1 = p1 - p0;
                let e2 = p2 - p0;
                let (uv0, uv1, uv2) = if has_uv {
                    (mesh_arc.uvs[i0], mesh_arc.uvs[i1], mesh_arc.uvs[i2])
                } else {
                    ([0.0, 0.0], [1.0, 0.0], [0.0, 1.0])
                };
                let (du1, dv1) = (uv1[0] - uv0[0], uv1[1] - uv0[1]);
                let (du2, dv2) = (uv2[0] - uv0[0], uv2[1] - uv0[1]);
                let det = du1 * dv2 - du2 * dv1;
                let fn_v = wnrm.get(i0).copied().unwrap_or_else(|| e1.cross(e2).norm());
                let t_obj = if det.abs() > 1e-6 {
                    ((e1 * dv2 - e2 * dv1) * (1.0 / det)).norm()
                } else {
                    let up = if fn_v.y.abs() < 0.95 {
                        Vec3::new(0.0, 1.0, 0.0)
                    } else {
                        Vec3::new(1.0, 0.0, 0.0)
                    };
                    up.cross(fn_v).norm()
                };
                let (vc0, vc1, vc2) = if has_vc {
                    let (c0, c1, c2) = (mesh_arc.colors[i0], mesh_arc.colors[i1], mesh_arc.colors[i2]);
                    ([c0[0], c0[1], c0[2]], [c1[0], c1[1], c1[2]], [c2[0], c2[1], c2[2]])
                } else {
                    ([1.0; 3], [1.0; 3], [1.0; 3])
                };
                let s_idx = shades.len() as u32;
                shades.push(BlasTriShade {
                    n0: wnrm.get(i0).copied().unwrap_or(fn_v),
                    n1: wnrm.get(i1).copied().unwrap_or(fn_v),
                    n2: wnrm.get(i2).copied().unwrap_or(fn_v),
                    t_obj,
                    uv0,
                    uv1,
                    uv2,
                    vc0,
                    vc1,
                    vc2,
                    curv: [
                        w_curv.get(i0).copied().unwrap_or(0.0),
                        w_curv.get(i1).copied().unwrap_or(0.0),
                        w_curv.get(i2).copied().unwrap_or(0.0),
                    ],
                });
                btris.push(BuildTri {
                    geom: TriGeom { p0, e1, e2 },
                    shade_idx: s_idx,
                    centroid: (p0 + p1 + p2) * (1.0 / 3.0),
                });
            }
            let blas = Arc::new(Blas::build(btris, shades));
            if !blas.is_empty() {
                let world_bounds = blas.bounds();
                bmin = bmin.min(world_bounds.mn);
                bmax = bmax.max(world_bounds.mx);
                let id = Mat4::identity();
                instances.push(TlasInstance {
                    blas,
                    wm: id,
                    inv_wm: id,
                    normal_mat: id.normal_matrix(),
                    world_bounds,
                    centroid: (world_bounds.mn + world_bounds.mx) * 0.5,
                    mat_idx,
                    cull_backface: if obj.inverted_hull { 1 } else { 0 },
                });
            }
        }
    }

    let (eye, target, cam_fov, cam_roll) = engine.resolved_camera_full_at(cur_t);
    let fwd = (target - eye).norm();
    let base_r = fwd.cross(Vec3::new(0.0, 1.0, 0.0)).norm();
    let base_u = base_r.cross(fwd).norm();
    let (rs, rc) = cam_roll.to_radians().sin_cos();
    let right = (base_r * rc + base_u * rs).norm();
    let up = (base_u * rc - base_r * rs).norm();
    let tan_hf = (cam_fov.to_radians() * 0.5).tan();
    let auto_focus = (target - eye).len().max(0.2);
    let focus_dist = if engine.state.camera.focus_dist > 0.05 {
        engine.state.camera.focus_dist
    } else {
        auto_focus
    };
    let ortho = engine.state.camera.ortho;
    let ortho_half_h = if engine.state.camera.ortho_height > 0.01 {
        engine.state.camera.ortho_height * 0.5
    } else {
        auto_focus * tan_hf
    };
    let dof_aperture = if ortho { 0.0 } else { engine.state.camera.dof.clamp(0.0, 1.5) };
    let aspect = w as f32 / h as f32;
    let hdri = load_hdri_cached(&engine.state.env_def.hdri_path);
    let tonemap = TonemapMode::parse(&engine.state.env_def.tonemap);
    let env_params = EnvParams::from_scene(engine.state.env.as_str(), &engine.state.env_def, hdri);

    // Inject active 3D particles as camera-facing emissive quads into Path Tracer TLAS (Raster <-> PT parity!)
    if !engine.state.emitters.is_empty() {
        let pt_part_mat_idx = mats.len();
        mats.push(PtMat {
            base: [0.0; 3], emissive: [1.0; 3], em_int: 2.2, bloom: 1.5, rough: 1.0, metal: 0.0,
            clearcoat: 0.0, sheen: 0.0, iridescence: 0.0, sss: 0.0, transmission: 0.0, ior: 1.0, bump_scale: 0.0, uv_scale: [1.0, 1.0],
            triplanar: false, top_lin: [0.0; 3], top_amt: 0.0, cav_lin: [0.0; 3], cav_amt: 0.0, edge_lin: [0.0; 3], edge_amt: 0.0,
            em_mask: 0, em_thresh: 0.55, tex: None, vfx: None, vfx_add: true,
            is_water: false, alpha_test: 0.0, tex_has_alpha: false, has_vfx_shader: false, opacity: 1.0, fresnel: 0.0, fresnel_fade: 0.0,
            fade_u: [0.0; 2], fade_v: [0.0; 2], fade_r: [0.0; 2], clip_u: [0.0, 1.0],
            streaks: [0.0; 2], alpha_noise: [0.0; 2], erode: [0.0; 2], alpha_cut: [0.0; 2],
            uv_scroll: [0.0; 2], uv_swap: false, ramp_cols: [[0.0; 3]; 3], ramp_stops: 0, ramp_mode: 0,
            volumetric: 0.0, dissolve: [0.0; 3], dissolve_lin: [1.0, 0.5, 0.1], dissolve_int: 3.2,
        });
        let mut p_btris = Vec::new();
        let mut p_shades = Vec::new();
        for em in &engine.state.emitters {
            let Some(eff_t) = engine.resolved_emitter_time_at(em, cur_t) else { continue };
            let origin = em.pos;
            for p in evaluate_emitter_at(em, eff_t, origin) {
                if p.alpha < 0.04 { continue; }
                let center = Vec3::from_arr(p.pos);
                let sz = p.size.max(0.008) * 0.5;
                let c = [p.rgb_lin[0] * p.alpha, p.rgb_lin[1] * p.alpha, p.rgb_lin[2] * p.alpha];
                let q0 = center - right * sz - up * sz;
                let q1 = center + right * sz - up * sz;
                let q2 = center + right * sz + up * sz;
                let q3 = center - right * sz + up * sz;
                let n = fwd * -1.0;
                for (a, b, d) in [(q0, q1, q2), (q0, q2, q3)] {
                    let s_idx = p_shades.len() as u32;
                    p_shades.push(BlasTriShade {
                        n0: n, n1: n, n2: n, t_obj: right,
                        uv0: [0.0, 0.0], uv1: [1.0, 0.0], uv2: [1.0, 1.0],
                        vc0: c, vc1: c, vc2: c, curv: [0.0; 3],
                    });
                    p_btris.push(BuildTri {
                        geom: TriGeom { p0: a, e1: b - a, e2: d - a },
                        shade_idx: s_idx,
                        centroid: center,
                    });
                }
            }
        }
        if !p_btris.is_empty() {
            let p_blas = Arc::new(Blas::build(p_btris, p_shades));
            let world_bounds = p_blas.bounds();
            bmin = bmin.min(world_bounds.mn);
            bmax = bmax.max(world_bounds.mx);
            let id = Mat4::identity();
            instances.push(TlasInstance {
                blas: p_blas,
                wm: id,
                inv_wm: id,
                normal_mat: id.normal_matrix(),
                world_bounds,
                centroid: (world_bounds.mn + world_bounds.mx) * 0.5,
                mat_idx: pt_part_mat_idx,
                cull_backface: 0,
            });
        }
    }

    let tlas = Tlas::build(instances);
    let mat_transparent: Vec<bool> = mats
        .iter()
        .map(|m| m.vfx.is_some() || m.has_vfx_shader || m.is_water || m.alpha_test > 0.005 || m.transmission > 0.35 || m.dissolve[0] > 0.005)
        .collect();
    let scenter = if tlas.is_empty() { Vec3::ZERO } else { (bmin + bmax) * 0.5 };
    let srad = if tlas.is_empty() { 3.0 } else { (bmax - bmin).len() * 0.5 };
    let floor_y = if tlas.is_empty() { 0.0 } else { bmin.y.min(0.0) };
    let show_floor = !alpha && !has_ground && !tlas.is_empty();
    let floor_max_r = srad * 4.5 + 4.0;
    let floor_max_r2 = floor_max_r * floor_max_r;

    let lights: Vec<PtLight> = engine
        .state
        .lights
        .iter()
        .map(|l| {
            let (anim_pos, anim_col, anim_int) = engine.resolved_light_at(l, cur_t);
            let kind = match l.kind.as_str() {
                "dir" => 0u8,
                "area" => 2u8,
                "spot" => 3u8,
                _ => 1u8,
            };
            let lp = Vec3::from_arr(anim_pos);
            let lt = Vec3::from_arr(l.target);
            let aim = (lt - lp).norm();
            let half_a = (l.angle.clamp(5.0, 140.0) * 0.5).to_radians();
            let col_rgb = anim_col.unwrap_or_else(|| hex_to_rgb_f32(&l.color));
            PtLight {
                kind,
                pos: if kind == 0 { lp.norm() } else { lp },
                dir: if aim.len_sq() > 1e-4 { aim } else { Vec3::new(0.0, -1.0, 0.0) },
                col: srgb_to_lin(col_rgb),
                intensity: anim_int * 2.4,
                size: l.size.max(0.1),
                cos_outer: half_a.cos(),
                cos_inner: (half_a * 0.65).cos(),
            }
        })
        .collect();
    let fog = if alpha {
        None
    } else {
        engine.state.fog.as_ref().map(|f| PtFog {
            col: srgb_to_lin(hex_to_rgb_f32(&f.color)),
            density: f.density.clamp(0.0, 1.0),
            height: f.height.max(0.2),
        })
    };

    let scene_has_emissive = mats.iter().any(|m| {
        m.em_int > 0.01
            || m.dissolve[0] > 0.005
            || m.vfx.is_some()
            || (m.has_vfx_shader && (m.ramp_stops >= 2 || m.em_int > 0.01))
            || m.tex.as_ref().map(|t| t.emissive.is_some()).unwrap_or(false)
    });

    let post_eff = engine.resolved_post_at(cur_t);
    let impact_opt = engine.active_impact_frame_at(cur_t);
    trace_and_resolve_rgba(&TraceParams {
        w, h, spp, cur_t, eye, fwd, right, up, aspect, tan_hf, ortho, ortho_half_h,
        dof_aperture, focus_dist, floor_y, floor_max_r2, scenter, srad, show_floor, scene_has_emissive, alpha,
        tonemap, tlas: &tlas, mats: &mats, mat_transparent: &mat_transparent, lights: &lights, fog, env_params: &env_params,
        post_fx: &post_eff,
        impact_tint: impact_opt.as_deref(),
    })
}
