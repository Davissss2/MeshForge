// Pure-Rust UI Visual FX: Frosted Glass Blur, Soft Drop Shadow, Multi-Angle Gradients, Shine & Patterns

use meshforge_engine::math::lerp_f32;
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

/// Fast separable box-blur over a rectangular region of `canvas` (2 passes -> smooth Gaussian look),
/// masked to the rounded-rectangle SDF (`corner_rad`) so frosted glass panels never bleed outside rounded corners.
pub(super) fn blur_region(
    canvas: &mut Canvas,
    x0: i32,
    y0: i32,
    rw: i32,
    rh: i32,
    radius: u32,
    corner_rad: f32,
) {
    let r = (radius as i32).clamp(1, 24);
    let (cx0, cy0, cx1, cy1) = canvas.effective_bounds();
    let sx = x0.max(cx0).max(0) as usize;
    let sy = y0.max(cy0).max(0) as usize;
    let ex = (x0 + rw).min(cx1).max(0) as usize;
    let ey = (y0 + rh).min(cy1).max(0) as usize;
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

    let hw = rw as f32 * 0.5;
    let hh = rh as f32 * 0.5;
    let rad = corner_rad.min(hw).min(hh).max(0.0);

    if rad <= 0.01 {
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
    } else {
        for y in 0..bh {
            let wy = (sy + y) as i32;
            let ly = wy - y0;
            let py = (ly as f32 + 0.5 - hh).abs() - (hh - rad);
            let row = (sy + y) * canvas.w;
            for x in 0..bw {
                let wx = (sx + x) as i32;
                let lx = wx - x0;
                let px = (lx as f32 + 0.5 - hw).abs() - (hw - rad);
                let sd = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rad;
                if sd > 0.5 {
                    continue;
                }
                let c = buf[y * bw + x];
                let i = (row + sx + x) * 4;
                let cov = (0.5 - sd).clamp(0.0, 1.0);
                if cov >= 0.99 {
                    canvas.px[i] = c[0];
                    canvas.px[i + 1] = c[1];
                    canvas.px[i + 2] = c[2];
                } else {
                    let inv = 1.0 - cov;
                    canvas.px[i] = (c[0] as f32 * cov + canvas.px[i] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                    canvas.px[i + 1] = (c[1] as f32 * cov + canvas.px[i + 1] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                    canvas.px[i + 2] = (c[2] as f32 * cov + canvas.px[i + 2] as f32 * inv).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

/// Soft SDF-feathered drop shadow for rounded rectangles.
/// Skips interior pixels strictly covered by `opaque_fg = Some((fx, fy, fw, fh, frad))` for massive speedup.
pub(super) fn draw_soft_shadow(
    canvas: &mut Canvas,
    x0: i32,
    y0: i32,
    rw: i32,
    rh: i32,
    radius: i32,
    blur: i32,
    alpha: f32,
    opaque_fg: Option<(i32, i32, i32, i32, i32)>,
) {
    let b = blur.clamp(2, 28) as f32;
    let pad = b.ceil() as i32;
    let hw = rw as f32 * 0.5;
    let hh = rh as f32 * 0.5;
    let rad = (radius.min(rw / 2).min(rh / 2).max(0)) as f32;
    let (cx0, cy0, cx1, cy1) = canvas.effective_bounds();

    let ly_start = (-pad).max(cy0 - y0);
    let ly_end = (rh + pad).min(cy1 - y0);
    let lx_start = (-pad).max(cx0 - x0);
    let lx_end = (rw + pad).min(cx1 - x0);
    if ly_start >= ly_end || lx_start >= lx_end {
        return;
    }

    for ly in ly_start..ly_end {
        let wy = y0 + ly;
        let py = (ly as f32 + 0.5 - hh).abs() - (hh - rad);

        // Compute strictly-opaque foreground horizontal skip span on this scanline
        let skip_span = opaque_fg.and_then(|(fx, fy, fw, fh, frad)| {
            let fr = frad.min(fw / 2).min(fh / 2).max(0);
            if wy >= fy + fr + 2 && wy < fy + fh - fr - 2 {
                let s0 = fx + 2 - x0;
                let s1 = fx + fw - 2 - x0;
                if s0 < s1 { Some((s0, s1)) } else { None }
            } else if wy >= fy + 2 && wy < fy + fh - 2 {
                let s0 = fx + fr + 2 - x0;
                let s1 = fx + fw - fr - 2 - x0;
                if s0 < s1 { Some((s0, s1)) } else { None }
            } else {
                None
            }
        });

        let mut draw_lx = |lx: i32| {
            let px = (lx as f32 + 0.5 - hw).abs() - (hw - rad);
            let sd = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rad;
            if sd < b {
                let t = if sd <= 0.0 { 1.0 } else { (1.0 - sd / b).powi(2) };
                canvas.blend(x0 + lx, wy, [4, 8, 18], alpha * t);
            }
        };

        if let Some((s0, s1)) = skip_span {
            let left_end = s0.clamp(lx_start, lx_end);
            for lx in lx_start..left_end {
                draw_lx(lx);
            }
            let right_start = s1.clamp(lx_start, lx_end);
            for lx in right_start..lx_end {
                draw_lx(lx);
            }
        } else {
            for lx in lx_start..lx_end {
                draw_lx(lx);
            }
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
        "studs" | "studs_stripes" => {
            // Classic Roblox square-grid stud tile (crisp bevelled tile + embossed circular stud cap)
            const TILE: i32 = 24;
            let (tx, ty_i) = (lx.rem_euclid(TILE), ly.rem_euclid(TILE));
            let dx = tx as f32 + 0.5 - TILE as f32 * 0.5;
            let dy = ty_i as f32 + 0.5 - TILE as f32 * 0.5;
            let r = dx.hypot(dy);
            let mut c = if tx == 0 || ty_i == 0 {
                lerp_rgb(base, [255, 255, 255], 0.10)
            } else if tx == TILE - 1 || ty_i == TILE - 1 {
                lerp_rgb(base, [0, 0, 0], 0.14)
            } else if (r - 6.6).abs() <= 1.25 {
                if dx + dy < 0.0 {
                    lerp_rgb(base, [255, 255, 255], 0.18)
                } else {
                    lerp_rgb(base, [0, 0, 0], 0.18)
                }
            } else if r < 5.5 {
                let top_hi = (1.0 - ((dy + 5.5) / 11.0)).clamp(0.0, 1.0);
                lerp_rgb(base, [255, 255, 255], 0.04 + top_hi * 0.09)
            } else {
                base
            };
            if pattern == "studs_stripes" {
                let phase = (lx + ly + (anim_t * 28.0) as i32).rem_euclid(36);
                if phase < 14 {
                    let stripe_fade = 1.0 - ty * 0.35;
                    c = lerp_rgb(c, [255, 255, 255], 0.17 * stripe_fade);
                } else if phase >= 18 && phase < 22 {
                    c = lerp_rgb(c, [255, 255, 255], 0.07);
                }
            }
            c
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
        "star_grid" | "stars" => {
            // Overlapping-circle quatrefoil / 4-point concave diamond star lattice (anime/casual storefronts)
            const CELL: f32 = 84.0;
            let fx = (lx as f32).rem_euclid(CELL) / CELL - 0.5;
            let fy = (ly as f32).rem_euclid(CELL) / CELL - 0.5;
            let d_corner = (fx.abs() - 0.5).hypot(fy.abs() - 0.5);
            let d_center = fx.hypot(fy);
            // Crisp 4-point concave astroid star in cell center + subtle overlapping petal rings
            if d_corner > 0.515 {
                let edge_t = ((d_corner - 0.515) / 0.04).clamp(0.0, 1.0);
                lerp_rgb(base, [255, 255, 255], 0.13 * edge_t)
            } else if (d_corner - 0.50).abs() < 0.025 || (d_center - 0.50).abs() < 0.025 {
                lerp_rgb(base, [255, 255, 255], 0.045)
            } else if d_center < 0.48 {
                lerp_rgb(base, [255, 255, 255], 0.055)
            } else {
                lerp_rgb(base, [0, 0, 0], 0.04)
            }
        }
        "sunburst" | "rays" => {
            // Soft radial sunburst rays from panel center (shop cards, gacha banners, rewards)
            let cx = (rw.max(1) as f32) * 0.5;
            let cy = if ty > 0.001 { (ly as f32) / ty * 0.5 } else { cx };
            let dx = lx as f32 - cx;
            let dy = ly as f32 - cy;
            let ang = dy.atan2(dx) + anim_t * std::f32::consts::TAU * 0.12;
            let wave = (ang * 14.0).sin();
            if wave > 0.0 {
                let r = dx.hypot(dy) / (cx.max(1.0) * 1.4);
                let fade = (1.0 - r * 0.45).clamp(0.18, 1.0);
                lerp_rgb(base, [255, 255, 255], 0.16 * wave.powf(0.75) * fade)
            } else {
                base
            }
        }
        "diamonds" => {
            // 45-degree rotated diamond lattice with soft inner glint
            const CELL: i32 = 22;
            let gx = (lx.rem_euclid(CELL) as f32 + 0.5) / (CELL as f32) - 0.5;
            let gy = (ly.rem_euclid(CELL) as f32 + 0.5) / (CELL as f32) - 0.5;
            let md = gx.abs() + gy.abs();
            if md < 0.34 {
                lerp_rgb(base, [255, 255, 255], 0.16)
            } else if md > 0.46 {
                lerp_rgb(base, [0, 0, 0], 0.06)
            } else {
                base
            }
        }
        "sunburst_diamonds" => {
            // Layered sunburst rays + diagonal diamond halftone lattice (AAA collectible/store cards)
            let cx = (rw.max(1) as f32) * 0.5;
            let cy = if ty > 0.001 { (ly as f32) / ty * 0.5 } else { cx };
            let dx = lx as f32 - cx;
            let dy = ly as f32 - cy;
            let ang = dy.atan2(dx) + anim_t * std::f32::consts::TAU * 0.10;
            let wave = (ang * 12.0).sin().max(0.0);
            let center_glow = (1.0 - (dx.hypot(dy) / (cx.max(1.0) * 1.15))).clamp(0.0, 1.0).powf(1.5);
            let mut c = lerp_rgb(base, [255, 255, 255], 0.24 * center_glow);
            if wave > 0.0 {
                c = lerp_rgb(c, [255, 255, 255], 0.22 * wave.powf(0.75));
            }
            const CELL: i32 = 22;
            let gx = (lx.rem_euclid(CELL) as f32 + 0.5) / (CELL as f32) - 0.5;
            let gy = (ly.rem_euclid(CELL) as f32 + 0.5) / (CELL as f32) - 0.5;
            let md = gx.abs() + gy.abs();
            let rad_w = (dx.hypot(dy) / (cx.max(1.0) * 1.10)).clamp(0.18, 1.0);
            if md < 0.34 {
                c = lerp_rgb(c, [255, 255, 255], 0.22 * rad_w);
            }
            c
        }
        "sunburst_halftone" => {
            // Layered sunburst rays + comic/anime circular halftone dot matrix intensifying outward
            let cx = (rw.max(1) as f32) * 0.5;
            let cy = if ty > 0.001 { (ly as f32) / ty * 0.5 } else { cx };
            let dx = lx as f32 - cx;
            let dy = ly as f32 - cy;
            let ang = dy.atan2(dx) + anim_t * std::f32::consts::TAU * 0.10;
            let wave = (ang * 12.0).sin().max(0.0);
            let center_glow = (1.0 - (dx.hypot(dy) / (cx.max(1.0) * 1.15))).clamp(0.0, 1.0).powf(1.4);
            let mut c = lerp_rgb(base, [255, 255, 255], 0.26 * center_glow);
            if wave > 0.0 {
                c = lerp_rgb(c, [255, 255, 255], 0.24 * wave.powf(0.70));
            }
            let rad_w = (dx.hypot(dy) / (cx.max(1.0) * 1.08)).clamp(0.12, 1.0);
            let cell = 11i32;
            let row = ly.div_euclid(cell);
            let ox = if row & 1 == 1 { cell / 2 } else { 0 };
            let gx = (lx + ox).rem_euclid(cell) as f32 + 0.5 - (cell as f32 * 0.5);
            let gy = ly.rem_euclid(cell) as f32 + 0.5 - (cell as f32 * 0.5);
            let dot_r = 1.6 + rad_w * 2.2;
            let d = gx.hypot(gy);
            if d < dot_r {
                let cov = (dot_r - d).clamp(0.0, 1.0);
                c = lerp_rgb(c, [255, 255, 255], 0.26 * rad_w * cov);
            }
            c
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

/// Soft SDF-feathered colored outer neon bloom/glow around rounded or skewed rectangles.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_colored_glow(
    canvas: &mut Canvas,
    x0: i32,
    y0: i32,
    rw: i32,
    rh: i32,
    radius: i32,
    skew_px: i32,
    blur: i32,
    col: [u8; 3],
    alpha: f32,
) {
    if alpha <= 0.005 || rw <= 0 || rh <= 0 { return; }
    let b = blur.clamp(3, 48) as f32;
    let pad = b.ceil() as i32;
    let hw = rw as f32 * 0.5;
    let hh = rh as f32 * 0.5;
    let rad = if skew_px != 0 { 0.0 } else { (radius.min(rw / 2).min(rh / 2).max(0)) as f32 };
    let (cx0, cy0, cx1, cy1) = canvas.effective_bounds();

    let sk_pad = skew_px.abs() / 2 + 2;
    let ly_start = (-pad).max(cy0 - y0);
    let ly_end = (rh + pad).min(cy1 - y0);
    let lx_start = (-pad - sk_pad).max(cx0 - x0);
    let lx_end = (rw + pad + sk_pad).min(cx1 - x0);
    if ly_start >= ly_end || lx_start >= lx_end {
        return;
    }

    for ly in ly_start..ly_end {
        let wy = y0 + ly;
        let ty = (ly as f32 / (rh - 1).max(1) as f32).clamp(-0.5, 1.5);
        let row_shift = ((0.5 - ty) * skew_px as f32).round();
        let py = (ly as f32 + 0.5 - hh).abs() - (hh - rad);
        for lx in lx_start..lx_end {
            let px = (lx as f32 - row_shift + 0.5 - hw).abs() - (hw - rad);
            let sd = px.max(0.0).hypot(py.max(0.0)) + px.max(py).min(0.0) - rad;
            if sd < b {
                let t = if sd <= 0.0 {
                    // Subtle inner aura falloff near border
                    let inset = (-sd / (b * 0.65)).clamp(0.0, 1.0);
                    (1.0 - inset) * 0.45
                } else {
                    (1.0 - sd / b).powf(2.1)
                };
                if t > 0.004 {
                    canvas.blend_add_soft(x0 + lx, wy, col, alpha * t);
                }
            }
        }
    }
}
