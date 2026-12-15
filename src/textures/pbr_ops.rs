//! Layer-1 Universal PBR Texture Signal Processing Primitives.
//! Multi-scale Scharr normal synthesis, bilinear/normal-preserving resampling,
//! linear-space tinted AO/curvature compositing, alpha-preserving RGB bleed,
//! de-lighting, bilateral height smoothing, and seamless edge blending.

use crate::math::{clamp01, lerp_f32};
use super::SyncMutPtr;

#[inline]
pub fn srgb_u8_to_linear(v: u8) -> f32 {
    let x = v as f32 * (1.0 / 255.0);
    if x <= 0.04045 {
        x * (1.0 / 12.92)
    } else {
        ((x + 0.055) * (1.0 / 1.055)).powf(2.4)
    }
}

#[inline]
pub fn linear_to_srgb_u8(v: f32) -> u8 {
    let x = clamp01(v);
    let s = if x <= 0.0031308 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Fast separable wrapping box blur on a 2D `f32` buffer (used for multi-scale normal pyramids & de-lighting).
pub fn box_blur_f32(src: &[f32], w: usize, h: usize, radius: usize, wrap: bool) -> Vec<f32> {
    if radius == 0 || w < 2 || h < 2 || src.len() < w * h {
        return src.to_vec();
    }
    let rad = radius.min(w.min(h) / 2).max(1);
    let win = (2 * rad + 1) as f32;
    let inv = 1.0 / win;
    let mut tmp = vec![0.0f32; w * h];
    let mut out = vec![0.0f32; w * h];

    // Horizontal pass
    for y in 0..h {
        let row = y * w;
        let mut acc = 0.0f32;
        for dx in -(rad as isize)..=(rad as isize) {
            let sx = if wrap {
                dx.rem_euclid(w as isize) as usize
            } else {
                dx.clamp(0, (w - 1) as isize) as usize
            };
            acc += src[row + sx];
        }
        tmp[row] = acc * inv;
        for x in 1..w {
            let rem_i = x as isize - 1 - rad as isize;
            let add_i = x as isize + rad as isize;
            let rx = if wrap { rem_i.rem_euclid(w as isize) as usize } else { rem_i.clamp(0, (w - 1) as isize) as usize };
            let ax = if wrap { add_i.rem_euclid(w as isize) as usize } else { add_i.clamp(0, (w - 1) as isize) as usize };
            acc += src[row + ax] - src[row + rx];
            tmp[row + x] = acc * inv;
        }
    }

    // Vertical pass
    for x in 0..w {
        let mut acc = 0.0f32;
        for dy in -(rad as isize)..=(rad as isize) {
            let sy = if wrap {
                dy.rem_euclid(h as isize) as usize
            } else {
                dy.clamp(0, (h - 1) as isize) as usize
            };
            acc += tmp[sy * w + x];
        }
        out[x] = acc * inv;
        for y in 1..h {
            let rem_i = y as isize - 1 - rad as isize;
            let add_i = y as isize + rad as isize;
            let ry = if wrap { rem_i.rem_euclid(h as isize) as usize } else { rem_i.clamp(0, (h - 1) as isize) as usize };
            let ay = if wrap { add_i.rem_euclid(h as isize) as usize } else { add_i.clamp(0, (h - 1) as isize) as usize };
            acc += tmp[ay * w + x] - tmp[ry * w + x];
            out[y * w + x] = acc * inv;
        }
    }
    out
}

/// Multi-scale Scharr Normal Map synthesis from a scalar heightfield `[0..1]`.
/// Combines Fine (1px), Meso (blurred r=2), and Macro (blurred r=5) height derivatives so bevels,
/// plank grooves, stone facets, and macro shapes survive GPU mipmapping in Roblox/Unity/Unreal.
pub fn height_to_normal_multiscale(height: &[f32], w: usize, h: usize, bump: f32, wrap: bool) -> Vec<u8> {
    let mut normal = vec![0u8; w * h * 4];
    let strength = bump.clamp(0.0, 2.0) * 1.95 * ((w.max(h) as f32) / 512.0).sqrt();
    if strength <= 1e-4 || w < 2 || h < 2 || height.len() < w * h {
        for px in normal.chunks_exact_mut(4) {
            px[0] = 128;
            px[1] = 128;
            px[2] = 255;
            px[3] = 255;
        }
        return normal;
    }

    let use_meso = w >= 64 && h >= 64;
    let use_macro = w >= 256 && h >= 256;
    let meso = if use_meso {
        box_blur_f32(height, w, h, if w >= 512 { 2 } else { 1 }, wrap)
    } else {
        Vec::new()
    };
    let macro_h = if use_macro {
        let r = if w >= 1024 { 5 } else { 3 };
        box_blur_f32(&meso, w, h, r, wrap)
    } else {
        Vec::new()
    };

    let norm_ptr = SyncMutPtr(normal.as_mut_ptr());
    let eval_rows = |y0: usize, y1: usize| {
        let norm_base = norm_ptr.ptr();
        let scharr = |buf: &[f32], x: usize, y: usize, step: usize| -> (f32, f32) {
            let idx_x = |dx: isize| -> usize {
                let ix = x as isize + dx;
                if wrap { ix.rem_euclid(w as isize) as usize } else { ix.clamp(0, (w - 1) as isize) as usize }
            };
            let idx_y = |dy: isize| -> usize {
                let iy = y as isize + dy;
                if wrap { iy.rem_euclid(h as isize) as usize } else { iy.clamp(0, (h - 1) as isize) as usize }
            };
            let s = step as isize;
            let xm = idx_x(-s);
            let xp = idx_x(s);
            let ym = idx_y(-s) * w;
            let yc = y * w;
            let yp = idx_y(s) * w;
            // Scharr 3x3 weights (3, 10, 3) / 16 -> rotationally isotropic gradients
            let dx = (3.0 * buf[ym + xp] + 10.0 * buf[yc + xp] + 3.0 * buf[yp + xp]
                - (3.0 * buf[ym + xm] + 10.0 * buf[yc + xm] + 3.0 * buf[yp + xm]))
                * (1.0 / 4.0);
            let dy = (3.0 * buf[yp + xm] + 10.0 * buf[yp + x] + 3.0 * buf[yp + xp]
                - (3.0 * buf[ym + xm] + 10.0 * buf[ym + x] + 3.0 * buf[ym + xp]))
                * (1.0 / 4.0);
            (dx, dy)
        };

        for y in y0..y1 {
            let row = y * w;
            for x in 0..w {
                let (dx0, dy0) = scharr(height, x, y, 1);
                let (mut dx, mut dy) = if use_macro {
                    let (dx1, dy1) = scharr(&meso, x, y, 2);
                    let (dx2, dy2) = scharr(&macro_h, x, y, 4);
                    (
                        dx0 * 0.52 + dx1 * 0.34 + dx2 * 0.24,
                        dy0 * 0.52 + dy1 * 0.34 + dy2 * 0.24,
                    )
                } else if use_meso {
                    let (dx1, dy1) = scharr(&meso, x, y, 2);
                    (dx0 * 0.65 + dx1 * 0.40, dy0 * 0.65 + dy1 * 0.40)
                } else {
                    (dx0, dy0)
                };
                dx *= strength;
                dy *= strength;
                let inv = 1.0 / (dx * dx + dy * dy + 1.0).sqrt();
                let p4 = (row + x) * 4;
                // SAFETY: Each (y0..y1) chunk writes strictly disjoint rows.
                unsafe {
                    *norm_base.add(p4) = ((-dx * inv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                    // OpenGL +Y up (top of raised bump faces +Y => G > 128) — matches Roblox SurfaceAppearance & glTF 2.0
                    *norm_base.add(p4 + 1) = ((dy * inv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                    *norm_base.add(p4 + 2) = ((inv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                    *norm_base.add(p4 + 3) = 255;
                }
            }
        }
    };

    if h >= 256 {
        crate::pool::parallel_chunks(h, 16, eval_rows);
    } else {
        eval_rows(0, h);
    }
    normal
}

#[inline]
pub fn sample_bilinear_rgba(buf: &[u8], w: usize, h: usize, u: f32, v: f32, wrap: bool) -> [u8; 4] {
    if w == 0 || h == 0 || buf.len() < w * h * 4 {
        return [128, 128, 128, 255];
    }
    let uu = if wrap { u.rem_euclid(1.0) } else { clamp01(u) };
    let vv = if wrap { v.rem_euclid(1.0) } else { clamp01(v) };
    let fx = uu * w as f32 - 0.5;
    let fy = vv * h as f32 - 0.5;
    let x0i = fx.floor() as isize;
    let y0i = fy.floor() as isize;
    let tx = fx - x0i as f32;
    let ty = fy - y0i as f32;
    let cx = |i: isize| if wrap { i.rem_euclid(w as isize) as usize } else { i.clamp(0, (w - 1) as isize) as usize };
    let cy = |i: isize| if wrap { i.rem_euclid(h as isize) as usize } else { i.clamp(0, (h - 1) as isize) as usize };
    let (x0, x1) = (cx(x0i), cx(x0i + 1));
    let (y0, y1) = (cy(y0i), cy(y0i + 1));
    let p00 = (y0 * w + x0) * 4;
    let p10 = (y0 * w + x1) * 4;
    let p01 = (y1 * w + x0) * 4;
    let p11 = (y1 * w + x1) * 4;
    let w00 = (1.0 - tx) * (1.0 - ty);
    let w10 = tx * (1.0 - ty);
    let w01 = (1.0 - tx) * ty;
    let w11 = tx * ty;
    let mut out = [0u8; 4];
    for c in 0..4 {
        let val = buf[p00 + c] as f32 * w00
            + buf[p10 + c] as f32 * w10
            + buf[p01 + c] as f32 * w01
            + buf[p11 + c] as f32 * w11;
        out[c] = val.round().clamp(0.0, 255.0) as u8;
    }
    out
}

#[inline]
pub fn sample_bilinear_r8(buf: &[u8], w: usize, h: usize, u: f32, v: f32, wrap: bool) -> u8 {
    if w == 0 || h == 0 || buf.len() < w * h {
        return 128;
    }
    let uu = if wrap { u.rem_euclid(1.0) } else { clamp01(u) };
    let vv = if wrap { v.rem_euclid(1.0) } else { clamp01(v) };
    let fx = uu * w as f32 - 0.5;
    let fy = vv * h as f32 - 0.5;
    let x0i = fx.floor() as isize;
    let y0i = fy.floor() as isize;
    let tx = fx - x0i as f32;
    let ty = fy - y0i as f32;
    let cx = |i: isize| if wrap { i.rem_euclid(w as isize) as usize } else { i.clamp(0, (w - 1) as isize) as usize };
    let cy = |i: isize| if wrap { i.rem_euclid(h as isize) as usize } else { i.clamp(0, (h - 1) as isize) as usize };
    let (x0, x1) = (cx(x0i), cx(x0i + 1));
    let (y0, y1) = (cy(y0i), cy(y0i + 1));
    let v00 = buf[y0 * w + x0] as f32;
    let v10 = buf[y0 * w + x1] as f32;
    let v01 = buf[y1 * w + x0] as f32;
    let v11 = buf[y1 * w + x1] as f32;
    let val = v00 * (1.0 - tx) * (1.0 - ty)
        + v10 * tx * (1.0 - ty)
        + v01 * (1.0 - tx) * ty
        + v11 * tx * ty;
    val.round().clamp(0.0, 255.0) as u8
}

#[inline]
pub fn sample_bilinear_normal(buf: &[u8], w: usize, h: usize, u: f32, v: f32, wrap: bool) -> [u8; 4] {
    let raw = sample_bilinear_rgba(buf, w, h, u, v, wrap);
    let nx = raw[0] as f32 * (2.0 / 255.0) - 1.0;
    let ny = raw[1] as f32 * (2.0 / 255.0) - 1.0;
    let nz = (raw[2] as f32 * (2.0 / 255.0) - 1.0).max(0.05);
    let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt().max(1e-5);
    [
        ((nx * inv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((ny * inv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((nz * inv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8,
        255,
    ]
}

pub fn resample_rgba_bilinear(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32, wrap: bool) -> Vec<u8> {
    if sw == dw && sh == dh {
        return src.to_vec();
    }
    let (swu, shu, dwu, dhu) = (sw as usize, sh as usize, dw as usize, dh as usize);
    let mut out = vec![0u8; dwu * dhu * 4];
    for y in 0..dhu {
        let v = (y as f32 + 0.5) / dhu as f32;
        for x in 0..dwu {
            let u = (x as f32 + 0.5) / dwu as f32;
            let px = sample_bilinear_rgba(src, swu, shu, u, v, wrap);
            let di = (y * dwu + x) * 4;
            out[di..di + 4].copy_from_slice(&px);
        }
    }
    out
}

pub fn resample_normal_bilinear(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32, wrap: bool) -> Vec<u8> {
    if sw == dw && sh == dh {
        return src.to_vec();
    }
    let (swu, shu, dwu, dhu) = (sw as usize, sh as usize, dw as usize, dh as usize);
    let mut out = vec![0u8; dwu * dhu * 4];
    for y in 0..dhu {
        let v = (y as f32 + 0.5) / dhu as f32;
        for x in 0..dwu {
            let u = (x as f32 + 0.5) / dwu as f32;
            let px = sample_bilinear_normal(src, swu, shu, u, v, wrap);
            let di = (y * dwu + x) * 4;
            out[di..di + 4].copy_from_slice(&px);
        }
    }
    out
}

pub fn resample_r8_to_rgba_bilinear(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32, wrap: bool) -> Vec<u8> {
    let (swu, shu, dwu, dhu) = (sw as usize, sh as usize, dw as usize, dh as usize);
    let mut out = vec![255u8; dwu * dhu * 4];
    for y in 0..dhu {
        let v = (y as f32 + 0.5) / dhu as f32;
        for x in 0..dwu {
            let u = (x as f32 + 0.5) / dwu as f32;
            let rv = sample_bilinear_r8(src, swu, shu, u, v, wrap);
            let di = (y * dwu + x) * 4;
            out[di] = rv;
            out[di + 1] = rv;
            out[di + 2] = rv;
            out[di + 3] = 255;
        }
    }
    out
}

/// Alpha-preserving RGB bleed (dilation) for transparent cutouts (`AlphaMode=Transparency`, foliage/hair/cards).
/// Floods RGB colors from opaque pixels (`alpha >= 16`) into transparent pixels while keeping exact original Alpha,
/// eliminating dark/white mipmap fringe halos in Roblox/Unity/Unreal.
pub fn bleed_rgb_preserving_alpha(rgba: &mut [u8], w: usize, h: usize, radius: usize) {
    let rad = radius.clamp(1, 24);
    if w < 2 || h < 2 || rgba.len() < w * h * 4 {
        return;
    }
    let n = w * h;
    let mut cur_mask = vec![false; n];
    let mut any_opaque = false;
    let mut any_trans = false;
    for i in 0..n {
        if rgba[i * 4 + 3] >= 16 {
            cur_mask[i] = true;
            any_opaque = true;
        } else {
            any_trans = true;
        }
    }
    if !any_opaque || !any_trans {
        return;
    }
    let mut next_mask = cur_mask.clone();
    let mut next_buf = rgba.to_vec();
    for _ in 0..rad {
        let mut changed = false;
        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                if cur_mask[idx] {
                    continue;
                }
                let (mut sr, mut sg, mut sb, mut cnt) = (0u32, 0u32, 0u32, 0u32);
                for dy in -1isize..=1 {
                    let ny = y as isize + dy;
                    if ny < 0 || ny >= h as isize {
                        continue;
                    }
                    for dx in -1isize..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = x as isize + dx;
                        if nx < 0 || nx >= w as isize {
                            continue;
                        }
                        let ni = ny as usize * w + nx as usize;
                        if cur_mask[ni] {
                            let p = ni * 4;
                            sr += rgba[p] as u32;
                            sg += rgba[p + 1] as u32;
                            sb += rgba[p + 2] as u32;
                            cnt += 1;
                        }
                    }
                }
                if cnt > 0 {
                    let p = idx * 4;
                    next_buf[p] = (sr / cnt) as u8;
                    next_buf[p + 1] = (sg / cnt) as u8;
                    next_buf[p + 2] = (sb / cnt) as u8;
                    // Preserve original alpha untouched!
                    next_mask[idx] = true;
                    changed = true;
                }
            }
        }
        rgba.copy_from_slice(&next_buf);
        cur_mask.copy_from_slice(&next_mask);
        if !changed {
            break;
        }
    }
}

/// Apply linear-space colored AO + 3D curvature edge-wear/cavity dirt + roughness & metallic modulation.
/// Avoids washed-out sRGB grey shadows by compositing AO in linear light with subtle saturation preservation.
#[allow(clippy::too_many_arguments)]
pub fn apply_linear_ao_and_curvature(
    col: &mut [u8],
    rough: &mut [u8],
    metal: &mut [u8],
    ao_rgba: Option<&[u8]>,
    curv_rgba: Option<&[u8]>,
    edge_rgb: Option<[f32; 3]>,
    edge_amt: f32,
    cav_rgb: Option<[f32; 3]>,
    cav_amt: f32,
    ao_strength: f32,
) {
    let n = col.len() / 4;
    let has_ao = ao_rgba.map(|b| b.len() >= n * 4).unwrap_or(false);
    let has_curv = curv_rgba.map(|b| b.len() >= n * 4).unwrap_or(false);
    if !has_ao && !has_curv {
        return;
    }
    let ao_str = clamp01(ao_strength);

    for i in 0..n {
        let p4 = i * 4;
        let mut r = srgb_u8_to_linear(col[p4]);
        let mut g = srgb_u8_to_linear(col[p4 + 1]);
        let mut b = srgb_u8_to_linear(col[p4 + 2]);
        let mut rgh = rough[p4] as f32 * (1.0 / 255.0);
        let mut met = metal[p4] as f32 * (1.0 / 255.0);

        if let Some(curv_buf) = curv_rgba.filter(|_| has_curv) {
            // `bake_curvature_rgba` encodes 0.5 = flat, >0.5 = convex ridge, <0.5 = concave cavity
            let c_signed = (curv_buf[p4] as f32 * (1.0 / 255.0) - 0.5) * 2.0;
            if c_signed > 0.02 {
                let ew = (c_signed * edge_amt.clamp(0.0, 1.0) * 1.35).clamp(0.0, 0.85);
                if let Some(ec) = edge_rgb {
                    if ew > 0.01 {
                        let er = ec[0].powf(2.2);
                        let eg = ec[1].powf(2.2);
                        let eb = ec[2].powf(2.2);
                        r = lerp_f32(r, er, ew);
                        g = lerp_f32(g, eg, ew);
                        b = lerp_f32(b, eb, ew);
                        rgh = (rgh * (1.0 - ew * 0.42)).clamp(0.06, 1.0);
                        // Worn convex edges reveal bare metal when base material has metalness
                        if met > 0.15 {
                            met = (met + ew * 0.35).clamp(0.0, 1.0);
                        }
                    }
                } else if ew > 0.02 {
                    // Subtle automatic AAA rim/edge highlight + polish even without explicit edge_color
                    let lift = 1.0 + ew * 0.18;
                    r = (r * lift).min(1.0);
                    g = (g * lift).min(1.0);
                    b = (b * lift).min(1.0);
                    rgh = (rgh * (1.0 - ew * 0.22)).clamp(0.06, 1.0);
                }
            } else if c_signed < -0.02 {
                let cw = ((-c_signed) * cav_amt.clamp(0.0, 1.0) * 1.45).clamp(0.0, 0.88);
                if let Some(cc) = cav_rgb {
                    if cw > 0.01 {
                        let cr = cc[0].powf(2.2);
                        let cg = cc[1].powf(2.2);
                        let cb = cc[2].powf(2.2);
                        r = lerp_f32(r, cr, cw);
                        g = lerp_f32(g, cg, cw);
                        b = lerp_f32(b, cb, cw);
                        rgh = (rgh + (1.0 - rgh) * cw * 0.50).clamp(0.06, 1.0);
                        met = (met * (1.0 - cw * 0.65)).clamp(0.0, 1.0);
                    }
                } else if cw > 0.02 {
                    let dark = (1.0 - cw * 0.28).max(0.45);
                    r *= dark;
                    g *= dark;
                    b *= dark;
                    rgh = (rgh + (1.0 - rgh) * cw * 0.30).clamp(0.06, 1.0);
                    met = (met * (1.0 - cw * 0.35)).clamp(0.0, 1.0);
                }
            }
        }

        if let Some(ao_buf) = ao_rgba.filter(|_| has_ao) {
            let ao = lerp_f32(1.0, ao_buf[p4] as f32 * (1.0 / 255.0), ao_str);
            // Multi-bounce colored AO approximation (Jimenez 2016): preserves hue saturation in crevices
            let multi_ao = |albedo_ch: f32| -> f32 {
                let a = 2.0404 * albedo_ch - 0.3324;
                let b_c = -4.7951 * albedo_ch + 0.6417;
                let c = 2.7552 * albedo_ch + 0.6903;
                clamp01(ao * ((ao * a + b_c) * ao + c))
            };
            r *= multi_ao(r);
            g *= multi_ao(g);
            b *= multi_ao(b);
            // Occluded crevices trap dust -> slightly rougher & less metallic
            let occ = 1.0 - ao;
            rgh = (rgh + (1.0 - rgh) * occ * 0.38).clamp(0.06, 1.0);
            met = (met * (1.0 - occ * 0.35)).clamp(0.0, 1.0);
        }

        col[p4] = linear_to_srgb_u8(r);
        col[p4 + 1] = linear_to_srgb_u8(g);
        col[p4 + 2] = linear_to_srgb_u8(b);
        let rv = (rgh * 255.0).round().clamp(0.0, 255.0) as u8;
        rough[p4] = rv;
        rough[p4 + 1] = rv;
        rough[p4 + 2] = rv;
        let mv = (met * 255.0).round().clamp(0.0, 255.0) as u8;
        metal[p4] = mv;
        metal[p4 + 1] = mv;
        metal[p4 + 2] = mv;
    }
}

/// Remove low-frequency directional lighting gradients from an external/AI albedo image (De-lighting)
/// while preserving local color, saturation, and micro-texture detail for PBR engines like Roblox.
pub fn delight_albedo_rgba(rgba: &[u8], w: usize, h: usize, strength: f32) -> Vec<u8> {
    let str_c = clamp01(strength);
    if str_c <= 1e-4 || w < 8 || h < 8 || rgba.len() < w * h * 4 {
        return rgba.to_vec();
    }
    let n = w * h;
    let mut log_lum = vec![0.0f32; n];
    let mut mean_log = 0.0f32;
    for i in 0..n {
        let p4 = i * 4;
        let r = srgb_u8_to_linear(rgba[p4]);
        let g = srgb_u8_to_linear(rgba[p4 + 1]);
        let b = srgb_u8_to_linear(rgba[p4 + 2]);
        let lum = (0.2126 * r + 0.7152 * g + 0.0722 * b).max(0.004);
        let ll = lum.ln();
        log_lum[i] = ll;
        mean_log += ll;
    }
    mean_log /= n as f32;

    // Two-pass large-radius separable blur approximates Gaussian low-frequency illumination field
    let rad = (w.min(h) / 14).clamp(4, 48);
    let b1 = box_blur_f32(&log_lum, w, h, rad, false);
    let illum = box_blur_f32(&b1, w, h, rad, false);

    let mut out = rgba.to_vec();
    for i in 0..n {
        let p4 = i * 4;
        let gain = ((mean_log - illum[i]) * str_c).clamp(-0.75, 0.75).exp();
        let r = (srgb_u8_to_linear(rgba[p4]) * gain).min(1.0);
        let g = (srgb_u8_to_linear(rgba[p4 + 1]) * gain).min(1.0);
        let b = (srgb_u8_to_linear(rgba[p4 + 2]) * gain).min(1.0);
        out[p4] = linear_to_srgb_u8(r);
        out[p4 + 1] = linear_to_srgb_u8(g);
        out[p4 + 2] = linear_to_srgb_u8(b);
    }
    out
}

/// Convert a non-tileable image into a seamless tileable texture using half-offset cross-fade
/// with an organic cosine diamond mask (preserves center details cleanly while eliminating edge seams).
pub fn make_seamless_rgba(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    if w < 8 || h < 8 || rgba.len() < w * h * 4 {
        return rgba.to_vec();
    }
    let hw = w / 2;
    let hh = h / 2;
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        let sy = (y + hh) % h;
        let dy = ((y as f32 / h as f32) - 0.5).abs() * 2.0; // 0 at center, 1 at border
        let wy = ((1.0 - dy).clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).sin().powi(2);
        for x in 0..w {
            let sx = (x + hw) % w;
            let dx = ((x as f32 / w as f32) - 0.5).abs() * 2.0;
            let wx = ((1.0 - dx).clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).sin().powi(2);
            let w_orig = wx * wy;
            let w_shift = (1.0 - wx) * (1.0 - wy);
            let sum = (w_orig + w_shift).max(1e-5);
            let t = w_orig / sum;
            let p_o = (y * w + x) * 4;
            let p_s = (sy * w + sx) * 4;
            for c in 0..4 {
                out[p_o + c] = lerp_f32(rgba[p_s + c] as f32, rgba[p_o + c] as f32, t)
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// Edge-aware bilateral luma height extractor for `pbr_from_albedo`:
/// smooths high-frequency painted color noise while keeping real physical relief edges crisp.
pub fn bilateral_luma_height(rgba: &[u8], w: usize, h: usize) -> Vec<f32> {
    let n = w * h;
    let mut luma = vec![0.5f32; n];
    if n == 0 || rgba.len() < n * 4 {
        return luma;
    }
    for i in 0..n {
        let p4 = i * 4;
        luma[i] = (0.2126 * rgba[p4] as f32 + 0.7152 * rgba[p4 + 1] as f32 + 0.0722 * rgba[p4 + 2] as f32)
            * (1.0 / 255.0);
    }
    let mut out = vec![0.5f32; n];
    let sigma_r2 = 0.08f32 * 0.08;
    for y in 0..h {
        for x in 0..w {
            let c = luma[y * w + x];
            let mut sum = 0.0f32;
            let mut wsum = 0.0f32;
            for dy in -1isize..=1 {
                let ny = (y as isize + dy).rem_euclid(h as isize) as usize;
                for dx in -1isize..=1 {
                    let nx = (x as isize + dx).rem_euclid(w as isize) as usize;
                    let v = luma[ny * w + nx];
                    let diff = v - c;
                    let spatial = if dx == 0 && dy == 0 {
                        1.0
                    } else if dx == 0 || dy == 0 {
                        0.6
                    } else {
                        0.36
                    };
                    let weight = spatial * (-(diff * diff) / (2.0 * sigma_r2)).exp();
                    sum += v * weight;
                    wsum += weight;
                }
            }
            out[y * w + x] = if wsum > 1e-5 { sum / wsum } else { c };
        }
    }
    out
}

/// Derive a plausible per-pixel metallic map from albedo saturation & luminance
/// (clean neutral/bright surfaces -> metallic; saturated rust/paint or dark dirt crevices -> dielectric).
pub fn metallic_from_albedo(rgba: &[u8], w: usize, h: usize, base_metal: f32) -> Vec<u8> {
    let n = w * h;
    let bm = clamp01(base_metal);
    let mut out = vec![0u8; n * 4];
    if bm <= 0.01 {
        for px in out.chunks_exact_mut(4) {
            px[3] = 255;
        }
        return out;
    }
    for i in 0..n {
        let p4 = i * 4;
        let r = rgba[p4] as f32 * (1.0 / 255.0);
        let g = rgba[p4 + 1] as f32 * (1.0 / 255.0);
        let b = rgba[p4 + 2] as f32 * (1.0 / 255.0);
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        let sat = if mx > 1e-4 { (mx - mn) / mx } else { 0.0 };
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        // Very dark crevices (dirt) or high warm saturation (rust/moss) suppress metallic; clean bright areas keep metallic
        let crevice_keep = ((lum - 0.08) / 0.22).clamp(0.0, 1.0);
        let rust_suppress = if r > g * 1.15 && sat > 0.35 { 1.0 - ((sat - 0.35) * 1.4).clamp(0.0, 0.85) } else { 1.0 };
        let m = (bm * crevice_keep * rust_suppress).clamp(0.0, 1.0);
        let mv = (m * 255.0).round() as u8;
        out[p4] = mv;
        out[p4 + 1] = mv;
        out[p4 + 2] = mv;
        out[p4 + 3] = 255;
    }
    out
}

/// Renormalize every pixel of an RGBA tangent-space NormalMap buffer to unit length (`Z >= 0.05`).
/// Required after UV seam/gutter dilation so Roblox BC5 normal compression never sees skewed gutters.
pub fn renormalize_normal_rgba(buf: &mut [u8]) {
    for px in buf.chunks_exact_mut(4) {
        let nx = px[0] as f32 * (2.0 / 255.0) - 1.0;
        let ny = px[1] as f32 * (2.0 / 255.0) - 1.0;
        let nz = (px[2] as f32 * (2.0 / 255.0) - 1.0).max(0.05);
        let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt().max(1e-5);
        px[0] = ((nx * inv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
        px[1] = ((ny * inv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
        px[2] = ((nz * inv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
        px[3] = 255;
    }
}

/// Layer-1 Substance-grade height-to-cavity micro-AO, correlated roughness contrast, and macro tonal breakup.
/// Operates in linear color space using the already-computed `height` field so procedural patterns gain
/// tactile crevice shading, micro-specular breakup under Roblox Future lighting, and zero flat-tile look.
pub fn enhance_pbr_from_height(
    albedo: &mut [u8],
    roughness: &mut [u8],
    mut metallic: Option<&mut [u8]>,
    height: &[f32],
    w: usize,
    h: usize,
    seed: i32,
    strength: f32,
) {
    let n = w * h;
    let s = strength.clamp(0.0, 1.5);
    if s <= 1e-4 || w < 16 || h < 16 || albedo.len() < n * 4 || roughness.len() < n || height.len() < n {
        return;
    }
    let r_meso = (w.max(h) / 128).clamp(2, 6);
    let h_blur = box_blur_f32(height, w, h, r_meso, true);
    let inv_w = 1.0 / w as f32;
    let inv_h = 1.0 / h as f32;

    for y in 0..h {
        let vf = y as f32 * inv_h;
        let row = y * w;
        for x in 0..w {
            let uf = x as f32 * inv_w;
            let i = row + x;
            let p4 = i * 4;
            let hv = height[i];
            let cav = (hv - h_blur[i]).clamp(-0.5, 0.5); // <0 recessed groove/pore, >0 raised ridge
            let macro_n = super::noise::fbm(uf, vf, 2.0, 2, seed.wrapping_add(911)) - 0.5;
            let micro_n = super::noise::fbm(uf, vf, 16.0, 2, seed.wrapping_add(1337)) - 0.5;

            let mut r = srgb_u8_to_linear(albedo[p4]);
            let mut g = srgb_u8_to_linear(albedo[p4 + 1]);
            let mut b = srgb_u8_to_linear(albedo[p4 + 2]);

            // 1. Multi-bounce crevice AO in grooves + subtle raised-edge sheen lift
            let groove = (-cav * 3.2).clamp(0.0, 1.0) * s;
            let ridge = (cav * 2.4).clamp(0.0, 1.0) * s;
            let ao = (1.0 - groove * 0.42).clamp(0.45, 1.0);
            let multi_ao = |ch: f32| -> f32 {
                let a = 2.0404 * ch - 0.3324;
                let b_c = -4.7951 * ch + 0.6417;
                let c = 2.7552 * ch + 0.6903;
                clamp01(ao * ((ao * a + b_c) * ao + c))
            };
            r *= multi_ao(r);
            g *= multi_ao(g);
            b *= multi_ao(b);

            // Subtle warm/cool macro variation (±5.5%) + ridge highlight (+5%) breaks tile uniformity
            let val_mod = (1.0 + macro_n * 0.11 * s + ridge * 0.06).clamp(0.82, 1.18);
            let warm_shift = macro_n * 0.035 * s;
            r = (r * val_mod * (1.0 + warm_shift)).clamp(0.003, 0.94);
            g = (g * val_mod).clamp(0.003, 0.94);
            b = (b * val_mod * (1.0 - warm_shift)).clamp(0.003, 0.94);

            albedo[p4] = linear_to_srgb_u8(r);
            albedo[p4 + 1] = linear_to_srgb_u8(g);
            albedo[p4 + 2] = linear_to_srgb_u8(b);

            // 2. Correlated roughness breakup (crevices trap dust -> rougher; ridges burnished -> smoother)
            let mut rgh = roughness[i] as f32 * (1.0 / 255.0);
            rgh = (rgh + groove * 0.16 - ridge * 0.09 + macro_n * 0.09 * s + micro_n * 0.05 * s).clamp(0.06, 0.99);
            roughness[i] = (rgh * 255.0).round().clamp(0.0, 255.0) as u8;

            // 3. Crevice oxidation reduces metallic slightly in deep recessed grooves
            if let Some(ref mut mbuf) = metallic {
                if groove > 0.05 && i < mbuf.len() {
                    let mv = (mbuf[i] as f32 * (1.0 - groove * 0.30)).round().clamp(0.0, 255.0) as u8;
                    mbuf[i] = mv;
                }
            }
        }
    }
}

/// Blend an upward-facing world-space slope layer (`mat.top_color` / `mat.top_amount`: moss, snow, dust)
/// directly into linear-space Albedo + Roughness + Metalness maps with organic fBm clumping & tonal breakup.
pub fn apply_top_layer_rgba(
    col: &mut [u8],
    rough: &mut [u8],
    metal: &mut [u8],
    up_buf: &[f32],
    w: usize,
    h: usize,
    top_rgb: [f32; 3],
    top_amt: f32,
) {
    let n = w * h;
    let amt = clamp01(top_amt);
    if amt <= 1e-4 || up_buf.len() < n || col.len() < n * 4 {
        return;
    }
    let tr_base = top_rgb[0].powf(2.2);
    let tg_base = top_rgb[1].powf(2.2);
    let tb_base = top_rgb[2].powf(2.2);
    let inv_w = 1.0 / w.max(1) as f32;
    let inv_h = 1.0 / h.max(1) as f32;
    for y in 0..h {
        let vf = y as f32 * inv_h;
        let row = y * w;
        for x in 0..w {
            let i = row + x;
            let slope = up_buf[i];
            if slope <= 0.01 {
                continue;
            }
            let uf = x as f32 * inv_w;
            // Multi-scale organic clumping breaks flat horizontal faces into natural patchy moss/snow/dust!
            let clump = super::noise::fbm(uf, vf, 5.0, 4, 701) * 0.65
                + super::noise::fbm(uf, vf, 16.0, 3, 1217) * 0.35;
            let p4 = i * 4;
            let base_luma = (0.2126 * col[p4] as f32 + 0.7152 * col[p4 + 1] as f32 + 0.0722 * col[p4 + 2] as f32) * (1.0 / 255.0);
            // Bias slightly into darker crevices/joints so moss/dust roots in grooves first
            let crevice_bias = (0.55 - base_luma).clamp(0.0, 0.35) * 0.75;
            let patch = super::noise::smoothstep(0.32, 0.68, clump + crevice_bias + (amt - 0.5) * 0.25);
            let m = clamp01(slope * amt * patch);
            if m <= 0.005 {
                continue;
            }
            // Organic 2-tone foliage/moss/snow tint modulation
            let tone = 0.72 + super::noise::fbm(uf, vf, 12.0, 3, 1907) * 0.58;
            let tr = (tr_base * tone).clamp(0.0, 0.96);
            let tg = (tg_base * (tone * 1.04)).clamp(0.0, 0.96);
            let tb = (tb_base * (tone * 0.92)).clamp(0.0, 0.96);
            let r = lerp_f32(srgb_u8_to_linear(col[p4]), tr, m);
            let g = lerp_f32(srgb_u8_to_linear(col[p4 + 1]), tg, m);
            let b = lerp_f32(srgb_u8_to_linear(col[p4 + 2]), tb, m);
            col[p4] = linear_to_srgb_u8(r);
            col[p4 + 1] = linear_to_srgb_u8(g);
            col[p4 + 2] = linear_to_srgb_u8(b);
            let rgh = lerp_f32(rough[p4] as f32 * (1.0 / 255.0), 0.93, m * 0.85);
            let rv = (rgh * 255.0).round().clamp(0.0, 255.0) as u8;
            rough[p4] = rv;
            rough[p4 + 1] = rv;
            rough[p4 + 2] = rv;
            let met = metal[p4] as f32 * (1.0 - m * 0.92);
            let mv = met.round().clamp(0.0, 255.0) as u8;
            metal[p4] = mv;
            metal[p4 + 1] = mv;
            metal[p4 + 2] = mv;
        }
    }
}
