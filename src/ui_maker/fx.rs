// Pure-Rust UI Visual FX: Frosted Glass Blur, Soft Drop Shadow, Multi-Angle Gradients, Shine & Patterns

use crate::math::lerp_f32;
use super::draw::Canvas;

#[inline]
pub(super) fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let k = t.clamp(0.0, 1.0);
    [
        lerp_f32(a[0] as f32, b[0] as f32, k).round() as u8,
        lerp_f32(a[1] as f32, b[1] as f32, k).round() as u8,
        lerp_f32(a[2] as f32, b[2] as f32, k).round() as u8,
    ]
}

/// Fast separable box-blur over a rectangular region of `canvas` (2 passes -> smooth Gaussian look).
pub(super) fn blur_region(canvas: &mut Canvas, x0: i32, y0: i32, rw: i32, rh: i32, radius: u32) {
    let r = (radius as i32).clamp(1, 24);
    let sx = x0.max(0) as usize;
    let sy = y0.max(0) as usize;
    let ex = (x0 + rw).min(canvas.w as i32).max(0) as usize;
    let ey = (y0 + rh).min(canvas.h as i32).max(0) as usize;
    if ex <= sx + 1 || ey <= sy + 1 {
        return;
    }
    let bw = ex - sx;
    let bh = ey - sy;
    let mut buf = vec![[0u8; 3]; bw * bh];
    let mut tmp = vec![[0u8; 3]; bw * bh];

    for y in 0..bh {
        let row = (sy + y) * canvas.w;
        for x in 0..bw {
            let i = (row + sx + x) * 4;
            buf[y * bw + x] = [canvas.px[i], canvas.px[i + 1], canvas.px[i + 2]];
        }
    }

    let r_u = r as usize;
    for _pass in 0..2 {
        // Horizontal pass with sliding sum
        for y in 0..bh {
            let off = y * bw;
            let (mut sr, mut sg, mut sb, mut cnt) = (0u32, 0u32, 0u32, 0u32);
            for k in 0..=r_u.min(bw - 1) {
                let c = buf[off + k];
                sr += c[0] as u32; sg += c[1] as u32; sb += c[2] as u32; cnt += 1;
            }
            for x in 0..bw {
                tmp[off + x] = [(sr / cnt) as u8, (sg / cnt) as u8, (sb / cnt) as u8];
                if x + r_u + 1 < bw {
                    let c = buf[off + x + r_u + 1];
                    sr += c[0] as u32; sg += c[1] as u32; sb += c[2] as u32; cnt += 1;
                }
                if x >= r_u {
                    let c = buf[off + x - r_u];
                    sr -= c[0] as u32; sg -= c[1] as u32; sb -= c[2] as u32; cnt -= 1;
                }
            }
        }
        // Vertical pass with sliding sum
        for x in 0..bw {
            let (mut sr, mut sg, mut sb, mut cnt) = (0u32, 0u32, 0u32, 0u32);
            for k in 0..=r_u.min(bh - 1) {
                let c = tmp[k * bw + x];
                sr += c[0] as u32; sg += c[1] as u32; sb += c[2] as u32; cnt += 1;
            }
            for y in 0..bh {
                buf[y * bw + x] = [(sr / cnt) as u8, (sg / cnt) as u8, (sb / cnt) as u8];
                if y + r_u + 1 < bh {
                    let c = tmp[(y + r_u + 1) * bw + x];
                    sr += c[0] as u32; sg += c[1] as u32; sb += c[2] as u32; cnt += 1;
                }
                if y >= r_u {
                    let c = tmp[(y - r_u) * bw + x];
                    sr -= c[0] as u32; sg -= c[1] as u32; sb -= c[2] as u32; cnt -= 1;
                }
            }
        }
    }

    for y in 0..bh {
        let row = (sy + y) * canvas.w;
        for x in 0..bw {
            let i = (row + sx + x) * 4;
            let c = buf[y * bw + x];
            canvas.px[i] = c[0];
            canvas.px[i + 1] = c[1];
            canvas.px[i + 2] = c[2];
        }
    }
}

/// Soft SDF-feathered drop shadow for rounded rectangles.
pub(super) fn draw_soft_shadow(
    canvas: &mut Canvas,
    x0: i32,
    y0: i32,
    rw: i32,
    rh: i32,
    radius: i32,
    blur: i32,
    alpha: f32,
) {
    let b = blur.clamp(2, 28) as f32;
    let pad = b.ceil() as i32;
    let hw = rw as f32 * 0.5;
    let hh = rh as f32 * 0.5;
    let rad = (radius.min(rw / 2).min(rh / 2).max(0)) as f32;

    for ly in -pad..(rh + pad) {
        let py = (ly as f32 + 0.5 - hh).abs() - (hh - rad);
        for lx in -pad..(rw + pad) {
            let px = (lx as f32 + 0.5 - hw).abs() - (hw - rad);
            let sd = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rad;
            if sd >= b {
                continue;
            }
            let t = if sd <= 0.0 { 1.0 } else { (1.0 - sd / b).powi(2) };
            canvas.blend(x0 + lx, y0 + ly, [4, 8, 18], alpha * t);
        }
    }
}

/// Samples linear (0=vertical, 90=horizontal, 45=diag) or radial (`angle < 0`) gradient.
#[inline]
pub(super) fn sample_gradient(top: [u8; 3], bot: [u8; 3], tx: f32, ty: f32, angle_deg: f32) -> [u8; 3] {
    if angle_deg < -0.5 {
        let r = ((tx - 0.5) * 2.0).hypot((ty - 0.5) * 2.0).clamp(0.0, 1.0);
        return lerp_rgb(top, bot, r);
    }
    if angle_deg.abs() < 0.5 {
        return lerp_rgb(top, bot, ty);
    }
    let rad = angle_deg.to_radians();
    let dx = rad.sin();
    let dy = rad.cos();
    let t = ((tx - 0.5) * dx + (ty - 0.5) * dy + 0.5).clamp(0.0, 1.0);
    lerp_rgb(top, bot, t)
}

pub(super) fn sample_rainbow(u: f32) -> [u8; 3] {
    const STOPS: [[u8; 3]; 7] = [
        [255, 42, 128],
        [124, 58, 237],
        [37, 99, 235],
        [0, 236, 255],
        [52, 245, 76],
        [255, 224, 36],
        [255, 42, 128],
    ];
    let t = u.rem_euclid(1.0) * 6.0;
    let i = (t.floor() as usize).min(5);
    lerp_rgb(STOPS[i], STOPS[i + 1], t - i as f32)
}

pub(super) fn apply_pattern_rgb(
    base: [u8; 3],
    pattern: &str,
    lx: i32,
    ly: i32,
    rw: i32,
    ty: f32,
    anim_t: f32,
) -> [u8; 3] {
    match pattern {
        "rainbow" => {
            let u = (lx as f32 / rw.max(1) as f32) + ty * 0.14 - anim_t;
            let mut c = sample_rainbow(u);
            if ty < 0.22 {
                c = lerp_rgb(c, [255, 255, 255], (0.22 - ty) * 0.9);
            } else if ty > 0.78 {
                c = lerp_rgb(c, [0, 0, 0], (ty - 0.78) * 0.85);
            }
            c
        }
        "studs" => {
            const TILE: i32 = 22;
            let (tx, ty_i) = (lx.rem_euclid(TILE), ly.rem_euclid(TILE));
            let dx = tx as f32 + 0.5 - TILE as f32 * 0.5;
            let dy = ty_i as f32 + 0.5 - TILE as f32 * 0.5;
            let r = dx.hypot(dy);
            if tx == 0 || ty_i == 0 {
                lerp_rgb(base, [0, 0, 0], 0.06)
            } else if (r - 6.2).abs() <= 1.1 {
                if dy < 0.0 { lerp_rgb(base, [255, 255, 255], 0.07) } else { lerp_rgb(base, [0, 0, 0], 0.08) }
            } else if r < 5.0 {
                lerp_rgb(base, [255, 255, 255], 0.03)
            } else {
                base
            }
        }
        "stripes" => {
            let phase = (lx + ly + (anim_t * 28.0) as i32).rem_euclid(26);
            if phase < 12 { lerp_rgb(base, [255, 255, 255], 0.16) } else { lerp_rgb(base, [0, 0, 0], 0.06) }
        }
        "halftone" => {
            let gx = (lx.rem_euclid(10)) - 5;
            let gy = (ly.rem_euclid(10)) - 5;
            if (gx * gx + gy * gy) < 6 { lerp_rgb(base, [255, 255, 255], 0.12) } else { base }
        }
        "grid" => {
            if lx.rem_euclid(20) == 0 || ly.rem_euclid(20) == 0 {
                lerp_rgb(base, [255, 255, 255], 0.10)
            } else {
                base
            }
        }
        "hex" => {
            let row = ly / 14;
            let ox = if row & 1 == 1 { 12 } else { 0 };
            let gx = (lx + ox).rem_euclid(24) - 12;
            let gy = ly.rem_euclid(14) - 7;
            let d = (gx.abs() as f32 * 0.5 + gy.abs() as f32 * 0.866).max(gx.abs() as f32);
            if (d - 10.5).abs() < 1.1 { lerp_rgb(base, [255, 255, 255], 0.12) } else { base }
        }
        _ => base,
    }
}

/// Optional diagonal specular shine sweep when `anim == "shine"`.
#[inline]
pub(super) fn apply_shine_rgb(base: [u8; 3], tx: f32, ty: f32, anim_t: f32) -> [u8; 3] {
    let band_pos = (anim_t * 1.6 - 0.3).rem_euclid(1.6) - 0.3;
    let d = ((tx + ty * 0.45) - band_pos).abs();
    if d < 0.14 {
        let strength = (1.0 - d / 0.14).powi(2) * 0.45;
        lerp_rgb(base, [255, 255, 255], strength)
    } else {
        base
    }
}

/// Draws subtle sci-fi / RPG ornate corner L-brackets around a panel.
pub(super) fn draw_corner_brackets(canvas: &mut Canvas, x0: i32, y0: i32, rw: i32, rh: i32, len: i32, col: [u8; 3]) {
    let l = len.min(rw / 4).min(rh / 4).max(6);
    let t = 3;
    // Top-left
    canvas.fill_rect(x0, y0, l, t, col);
    canvas.fill_rect(x0, y0, t, l, col);
    // Top-right
    canvas.fill_rect(x0 + rw - l, y0, l, t, col);
    canvas.fill_rect(x0 + rw - t, y0, t, l, col);
    // Bottom-left
    canvas.fill_rect(x0, y0 + rh - t, l, t, col);
    canvas.fill_rect(x0, y0 + rh - l, t, l, col);
    // Bottom-right
    canvas.fill_rect(x0 + rw - l, y0 + rh - t, l, t, col);
    canvas.fill_rect(x0 + rw - t, y0 + rh - l, t, l, col);
}
