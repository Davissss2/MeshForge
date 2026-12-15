// Pure-Rust Quantitative Visual QA Diff Engine (0 deps)
// Computes SSIM, CIELAB Delta-E, Silhouette IoU, Whiteout/Dark-Clip %, NDC BBox Coverage,
// Dominant Palette Delta-E, Quadrant Scores, Actionable Fix Hints, and Optional Diff Heatmap PNG.

use serde::Serialize;

use crate::textures::encode_png;
use crate::ui_maker::decode_image_rgba;

#[derive(Clone, Debug, Serialize)]
pub struct QaDiffReport {
    pub similarity_pct: f32,
    pub ssim: f32,
    pub fg_ssim: f32,
    pub delta_e_mean: f32,
    pub fg_ciede2000: f32,
    pub silhouette_iou: f32,
    pub edge_iou: f32,
    pub whiteout_pct: f32,
    pub dark_clip_pct: f32,
    pub palette_delta_e: f32,
    pub cur_bbox_ndc: [f32; 4],
    pub ref_bbox_ndc: [f32; 4],
    pub size_ratio: f32,
    pub quadrants: [f32; 4], // [TL, TR, BL, BR] similarity %
    pub border_clip_sides: Vec<String>,
    pub ref_size: [u32; 2],
    pub render_size: [u32; 2],
    pub fix_hints: Vec<String>,
}

#[inline]
fn srgb_to_lin(u: u8) -> f32 {
    let c = u as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

#[inline]
fn rgb_to_lab(r: u8, g: u8, b: u8) -> [f32; 3] {
    let rl = srgb_to_lin(r);
    let gl = srgb_to_lin(g);
    let bl = srgb_to_lin(b);
    let x = (0.4124564 * rl + 0.3575761 * gl + 0.1804375 * bl) / 0.95047;
    let y = 0.2126729 * rl + 0.7151522 * gl + 0.0721750 * bl;
    let z = (0.0193339 * rl + 0.1191920 * gl + 0.9503041 * bl) / 1.08883;
    let f = |t: f32| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    let fx = f(x);
    let fy = f(y);
    let fz = f(z);
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

#[inline]
fn delta_e(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dl = a[0] - b[0];
    let da = a[1] - b[1];
    let db = a[2] - b[2];
    (dl * dl + da * da + db * db).sqrt()
}

/// Perceptually accurate CIEDE2000 color difference (kL = kC = kH = 1.0).
fn ciede2000(lab1: [f32; 3], lab2: [f32; 3]) -> f32 {
    let (l1, a1, b1) = (lab1[0] as f64, lab1[1] as f64, lab1[2] as f64);
    let (l2, a2, b2) = (lab2[0] as f64, lab2[1] as f64, lab2[2] as f64);
    let c1 = (a1 * a1 + b1 * b1).sqrt();
    let c2 = (a2 * a2 + b2 * b2).sqrt();
    let c_bar = 0.5 * (c1 + c2);
    let c_bar7 = c_bar.powi(7);
    let g = 0.5 * (1.0 - (c_bar7 / (c_bar7 + 6_103_515_625.0)).sqrt()); // 25^7
    let a1p = (1.0 + g) * a1;
    let a2p = (1.0 + g) * a2;
    let c1p = (a1p * a1p + b1 * b1).sqrt();
    let c2p = (a2p * a2p + b2 * b2).sqrt();
    let h_deg = |b: f64, ap: f64| -> f64 {
        if b.abs() < 1e-12 && ap.abs() < 1e-12 {
            0.0
        } else {
            let mut h = b.atan2(ap).to_degrees();
            if h < 0.0 { h += 360.0; }
            h
        }
    };
    let h1p = h_deg(b1, a1p);
    let h2p = h_deg(b2, a2p);
    let dlp = l2 - l1;
    let dcp = c2p - c1p;
    let dhp_deg = if c1p * c2p < 1e-12 {
        0.0
    } else {
        let dh = h2p - h1p;
        if dh.abs() <= 180.0 { dh } else if dh > 180.0 { dh - 360.0 } else { dh + 360.0 }
    };
    let dhp = 2.0 * (c1p * c2p).sqrt() * (dhp_deg * 0.5).to_radians().sin();
    let lp_bar = 0.5 * (l1 + l2);
    let cp_bar = 0.5 * (c1p + c2p);
    let hp_bar = if c1p * c2p < 1e-12 {
        h1p + h2p
    } else if (h1p - h2p).abs() <= 180.0 {
        0.5 * (h1p + h2p)
    } else if (h1p + h2p) < 360.0 {
        0.5 * (h1p + h2p + 360.0)
    } else {
        0.5 * (h1p + h2p - 360.0)
    };
    let t = 1.0
        - 0.17 * (hp_bar - 30.0).to_radians().cos()
        + 0.24 * (2.0 * hp_bar).to_radians().cos()
        + 0.32 * (3.0 * hp_bar + 6.0).to_radians().cos()
        - 0.20 * (4.0 * hp_bar - 63.0).to_radians().cos();
    let d_theta = 30.0 * (-((hp_bar - 275.0) / 25.0).powi(2)).exp();
    let cp_bar7 = cp_bar.powi(7);
    let rc = 2.0 * (cp_bar7 / (cp_bar7 + 6_103_515_625.0)).sqrt();
    let l50 = lp_bar - 50.0;
    let sl = 1.0 + (0.015 * l50 * l50) / (20.0 + l50 * l50).sqrt();
    let sc = 1.0 + 0.045 * cp_bar;
    let sh = 1.0 + 0.015 * cp_bar * t;
    let rt = -(2.0 * d_theta).to_radians().sin() * rc;
    let dl_s = dlp / sl;
    let dc_s = dcp / sc;
    let dh_s = dhp / sh;
    (dl_s * dl_s + dc_s * dc_s + dh_s * dh_s + rt * dc_s * dh_s).max(0.0).sqrt() as f32
}

fn detect_border_clip_sides(fg: &[bool], w: usize, h: usize) -> Vec<String> {
    let mut sides = Vec::new();
    if w < 2 || h < 2 {
        return sides;
    }
    let thresh_x = ((w as f32 * 0.02).ceil() as usize).max(2);
    let thresh_y = ((h as f32 * 0.02).ceil() as usize).max(2);
    let top_cnt = (0..w).filter(|&x| fg[x]).count();
    let bot_cnt = (0..w).filter(|&x| fg[(h - 1) * w + x]).count();
    let left_cnt = (0..h).filter(|&y| fg[y * w]).count();
    let right_cnt = (0..h).filter(|&y| fg[y * w + (w - 1)]).count();
    if left_cnt >= thresh_y { sides.push("left".to_string()); }
    if right_cnt >= thresh_y { sides.push("right".to_string()); }
    if top_cnt >= thresh_x { sides.push("top".to_string()); }
    if bot_cnt >= thresh_x { sides.push("bottom".to_string()); }
    sides
}

fn sobel_edge_iou(cur_luma: &[f32], ref_luma: &[f32], w: usize, h: usize) -> f32 {
    if w < 3 || h < 3 {
        return 1.0;
    }
    const EDGE_THR: f32 = 0.22;
    let mut inter = 0u64;
    let mut union = 0u64;
    for y in 1..(h - 1) {
        let rm = (y - 1) * w;
        let r0 = y * w;
        let rp = (y + 1) * w;
        for x in 1..(w - 1) {
            let cgx = -cur_luma[rm + x - 1] + cur_luma[rm + x + 1]
                - 2.0 * cur_luma[r0 + x - 1] + 2.0 * cur_luma[r0 + x + 1]
                - cur_luma[rp + x - 1] + cur_luma[rp + x + 1];
            let cgy = -cur_luma[rm + x - 1] - 2.0 * cur_luma[rm + x] - cur_luma[rm + x + 1]
                + cur_luma[rp + x - 1] + 2.0 * cur_luma[rp + x] + cur_luma[rp + x + 1];
            let ce = (cgx * cgx + cgy * cgy) > EDGE_THR * EDGE_THR;

            let rgx = -ref_luma[rm + x - 1] + ref_luma[rm + x + 1]
                - 2.0 * ref_luma[r0 + x - 1] + 2.0 * ref_luma[r0 + x + 1]
                - ref_luma[rp + x - 1] + ref_luma[rp + x + 1];
            let rgy = -ref_luma[rm + x - 1] - 2.0 * ref_luma[rm + x] - ref_luma[rm + x + 1]
                + ref_luma[rp + x - 1] + 2.0 * ref_luma[rp + x] + ref_luma[rp + x + 1];
            let re = (rgx * rgx + rgy * rgy) > EDGE_THR * EDGE_THR;

            if ce && re { inter += 1; }
            if ce || re { union += 1; }
        }
    }
    if union == 0 {
        1.0
    } else {
        (inter as f32 / union as f32 * 1000.0).round() / 1000.0
    }
}

/// Zero-reference single-render health check JSON for autonomous AI visual QA.
pub fn compute_render_qa_json(rgba: &[u8], w: u32, h: u32) -> String {
    let aw = w.min(384).max(16);
    let ah = ((aw as f64 * h as f64 / w.max(1) as f64).round() as u32).clamp(16, 384);
    let (_, has_alpha) = estimate_bg_rgb(rgba, w, h);
    let tl = sample_rgba_nearest(rgba, w, h, 0, 0);
    let tr = sample_rgba_nearest(rgba, w, h, w.saturating_sub(1), 0);
    let bl = sample_rgba_nearest(rgba, w, h, 0, h.saturating_sub(1));
    let br = sample_rgba_nearest(rgba, w, h, w.saturating_sub(1), h.saturating_sub(1));
    let top_bg = [(tl[0] as f32 + tr[0] as f32) * 0.5, (tl[1] as f32 + tr[1] as f32) * 0.5, (tl[2] as f32 + tr[2] as f32) * 0.5];
    let bot_bg = [(bl[0] as f32 + br[0] as f32) * 0.5, (bl[1] as f32 + br[1] as f32) * 0.5, (bl[2] as f32 + br[2] as f32) * 0.5];
    let n_px = (aw * ah) as usize;
    let mut fg = vec![false; n_px];
    let mut fg_cnt = 0u64;
    let mut whiteout_cnt = 0u64;
    let mut dark_cnt = 0u64;
    let mut luma_sum = 0.0f64;
    let mut luma_sq_sum = 0.0f64;
    let mut fg_sat_sum = 0.0f64;
    let mut fg_x_sum = 0.0f64;
    let mut fg_y_sum = 0.0f64;

    for y in 0..ah {
        let sy = ((y as u64 * h as u64) / ah as u64).min(h.saturating_sub(1) as u64) as u32;
        let fy = if ah > 1 { y as f32 / (ah - 1) as f32 } else { 0.0 };
        let grad_bg = [
            top_bg[0] + (bot_bg[0] - top_bg[0]) * fy,
            top_bg[1] + (bot_bg[1] - top_bg[1]) * fy,
            top_bg[2] + (bot_bg[2] - top_bg[2]) * fy,
        ];
        let el = sample_rgba_nearest(rgba, w, h, 0, sy);
        let er = sample_rgba_nearest(rgba, w, h, w.saturating_sub(1), sy);
        let lr_d2 = (el[0] as f32 - er[0] as f32).powi(2)
            + (el[1] as f32 - er[1] as f32).powi(2)
            + (el[2] as f32 - er[2] as f32).powi(2);
        let row_bg = if !has_alpha && lr_d2 <= 20.0 * 20.0 {
            [(el[0] as f32 + er[0] as f32) * 0.5, (el[1] as f32 + er[1] as f32) * 0.5, (el[2] as f32 + er[2] as f32) * 0.5]
        } else {
            grad_bg
        };
        for x in 0..aw {
            let sx = ((x as u64 * w as u64) / aw as u64).min(w.saturating_sub(1) as u64) as u32;
            let c = sample_rgba_nearest(rgba, w, h, sx, sy);
            let lu = luma(c[0], c[1], c[2]) as f64;
            luma_sum += lu;
            luma_sq_sum += lu * lu;
            if c[0] >= 248 && c[1] >= 248 && c[2] >= 248 { whiteout_cnt += 1; }
            if c[0] <= 5 && c[1] <= 5 && c[2] <= 5 { dark_cnt += 1; }
            let is_f = is_foreground(c, row_bg, has_alpha);
            fg[(y * aw + x) as usize] = is_f;
            if is_f {
                fg_cnt += 1;
                let mx = c[0].max(c[1]).max(c[2]) as f64;
                let mn = c[0].min(c[1]).min(c[2]) as f64;
                if mx > 1.0 {
                    fg_sat_sum += (mx - mn) / mx;
                }
                fg_x_sum += (x as f64 + 0.5) / aw as f64;
                fg_y_sum += (y as f64 + 0.5) / ah as f64;
            }
        }
    }

    let fill_pct = ((fg_cnt as f32 / n_px.max(1) as f32) * 1000.0).round() / 10.0;
    let whiteout_pct = ((whiteout_cnt as f32 / n_px.max(1) as f32) * 1000.0).round() / 10.0;
    let dark_clip_pct = ((dark_cnt as f32 / n_px.max(1) as f32) * 1000.0).round() / 10.0;
    let mean_luma_f = luma_sum / n_px.max(1) as f64;
    let mean_luma = (mean_luma_f * 1000.0).round() as f32 / 1000.0;
    let luma_var = (luma_sq_sum / n_px.max(1) as f64 - mean_luma_f * mean_luma_f).max(0.0);
    let luma_std = (luma_var.sqrt() * 1000.0).round() as f32 / 1000.0;
    let sat_mean = if fg_cnt > 0 {
        ((fg_sat_sum / fg_cnt as f64) * 1000.0).round() as f32 / 1000.0
    } else {
        0.0
    };
    let center_offset = if fg_cnt > 0 {
        let cx = ((fg_x_sum / fg_cnt as f64 - 0.5) * 2.0 * 1000.0).round() as f32 / 1000.0;
        let cy = ((fg_y_sum / fg_cnt as f64 - 0.5) * 2.0 * 1000.0).round() as f32 / 1000.0;
        [cx, cy]
    } else {
        [0.0, 0.0]
    };
    let border_clip_sides = detect_border_clip_sides(&fg, aw as usize, ah as usize);

    let mut hints = Vec::new();
    if fill_pct < 3.0 {
        hints.push(format!("Subject nearly invisible or missing (fill {:.1}%): frame camera with `cam auto`.", fill_pct));
    } else if fill_pct > 92.0 {
        hints.push(format!("Subject overfills frame (fill {:.1}%): pull camera back (`cam auto pad=1.35`).", fill_pct));
    }
    if !border_clip_sides.is_empty() {
        hints.push(format!("Subject clipped at frame border ({}): widen framing or pan camera target.", border_clip_sides.join(",")));
    }
    if fill_pct >= 3.0 && (center_offset[0].abs() > 0.42 || center_offset[1].abs() > 0.42) {
        hints.push(format!("Subject heavily off-center (offset [{:.2}, {:.2}]): re-aim camera target.", center_offset[0], center_offset[1]));
    }
    if fill_pct >= 5.0 && luma_std < 0.055 {
        hints.push(format!("Low tonal contrast (luma_std {:.3}): add directional key/rim light separation.", luma_std));
    }
    if whiteout_pct > 12.0 {
        hints.push(format!("High whiteout clipping ({:.1}%): reduce light/emissive intensity or use `env tonemap=agx`.", whiteout_pct));
    }
    if dark_clip_pct > 85.0 || mean_luma < 0.04 {
        hints.push(format!("Frame severely underexposed (mean_luma {:.3}, dark {:.1}%): increase key/fill light or env brightness.", mean_luma, dark_clip_pct));
    }

    let ok = hints.is_empty();
    serde_json::json!({
        "fill_pct": fill_pct,
        "border_clip_sides": border_clip_sides,
        "center_offset": center_offset,
        "whiteout_pct": whiteout_pct,
        "dark_clip_pct": dark_clip_pct,
        "mean_luma": mean_luma,
        "luma_std": luma_std,
        "sat_mean": sat_mean,
        "ok": ok,
        "hints": hints,
    })
    .to_string()
}

#[inline]
fn luma(r: u8, g: u8, b: u8) -> f32 {
    (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) / 255.0
}

fn sample_rgba_nearest(rgba: &[u8], w: u32, h: u32, x: u32, y: u32) -> [u8; 4] {
    let xi = x.min(w.saturating_sub(1)) as usize;
    let yi = y.min(h.saturating_sub(1)) as usize;
    let i = (yi * w as usize + xi) * 4;
    if i + 3 < rgba.len() {
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    } else {
        [0, 0, 0, 255]
    }
}

/// Estimate border background color (average of 4 corners) for opaque images without alpha.
fn estimate_bg_rgb(rgba: &[u8], w: u32, h: u32) -> ([f32; 3], bool) {
    let mut transparent_count = 0usize;
    let sample_pts = [
        (0, 0),
        (w.saturating_sub(1), 0),
        (0, h.saturating_sub(1)),
        (w.saturating_sub(1), h.saturating_sub(1)),
        (w / 2, 0),
        (w / 2, h.saturating_sub(1)),
    ];
    let mut sum = [0.0f32; 3];
    for &(px, py) in &sample_pts {
        let c = sample_rgba_nearest(rgba, w, h, px, py);
        if c[3] < 200 { transparent_count += 1; }
        sum[0] += c[0] as f32;
        sum[1] += c[1] as f32;
        sum[2] += c[2] as f32;
    }
    let inv = 1.0 / sample_pts.len() as f32;
    ([sum[0] * inv, sum[1] * inv, sum[2] * inv], transparent_count >= 2)
}

#[inline]
fn is_foreground(c: [u8; 4], bg: [f32; 3], has_alpha: bool) -> bool {
    if has_alpha {
        return c[3] >= 32;
    }
    let dr = c[0] as f32 - bg[0];
    let dg = c[1] as f32 - bg[1];
    let db = c[2] as f32 - bg[2];
    (dr * dr + dg * dg + db * db) > 22.0 * 22.0
}

/// Extract top-5 quantized RGB bins (4x4x4 color cube) for foreground pixels.
fn dominant_palette_lab(rgba: &[u8], w: u32, h: u32, step: u32) -> Vec<[f32; 3]> {
    let mut bins = vec![(0u64, 0u64, 0u64, 0u64); 64]; // (count, sumR, sumG, sumB)
    let (bg, has_alpha) = estimate_bg_rgb(rgba, w, h);
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            let c = sample_rgba_nearest(rgba, w, h, x, y);
            if is_foreground(c, bg, has_alpha) {
                let bi = (((c[0] >> 6) as usize) << 4) | (((c[1] >> 6) as usize) << 2) | ((c[2] >> 6) as usize);
                let b = &mut bins[bi];
                b.0 += 1;
                b.1 += c[0] as u64;
                b.2 += c[1] as u64;
                b.3 += c[2] as u64;
            }
            x += step;
        }
        y += step;
    }
    bins.sort_by(|a, b| b.0.cmp(&a.0));
    bins.into_iter()
        .filter(|b| b.0 > 0)
        .take(5)
        .map(|(cnt, sr, sg, sb)| rgb_to_lab((sr / cnt) as u8, (sg / cnt) as u8, (sb / cnt) as u8))
        .collect()
}

pub fn compare_rgba_vs_ref(
    cur_rgba: &[u8],
    cw: u32,
    ch: u32,
    ref_rgba: &[u8],
    rw: u32,
    rh: u32,
    want_heatmap: bool,
) -> (QaDiffReport, Option<Vec<u8>>) {
    // Work on a normalized analysis grid (up to 384px wide) for ultra-fast O(1ms) perceptual metrics
    let aw = rw.min(384).max(16);
    let ah = ((aw as f64 * rh as f64 / rw.max(1) as f64).round() as u32).clamp(16, 384);

    let (cur_bg, cur_alpha) = estimate_bg_rgb(cur_rgba, cw, ch);
    let (ref_bg, ref_alpha) = estimate_bg_rgb(ref_rgba, rw, rh);

    let n_px = (aw * ah) as usize;
    let mut cur_luma = vec![0.0f32; n_px];
    let mut ref_luma = vec![0.0f32; n_px];
    let mut cur_fg = vec![false; n_px];
    let mut ref_fg = vec![false; n_px];
    let mut heatmap = if want_heatmap { vec![0u8; n_px * 4] } else { Vec::new() };

    let mut sum_rgb_err = 0.0f64;
    let mut sum_de = 0.0f64;
    let mut sum_fg_de2000 = 0.0f64;
    let mut fg_de_cnt = 0u64;
    let mut quad_err = [0.0f64; 4];
    let mut quad_cnt = [0u64; 4];
    let mut inter_fg = 0u64;
    let mut union_fg = 0u64;
    let mut whiteout_cnt = 0u64;
    let mut dark_cnt = 0u64;

    let mut c_mn = [aw, ah];
    let mut c_mx = [0u32, 0u32];
    let mut r_mn = [aw, ah];
    let mut r_mx = [0u32, 0u32];

    for y in 0..ah {
        let cy = ((y as u64 * ch as u64) / ah as u64).min(ch.saturating_sub(1) as u64) as u32;
        let ry = ((y as u64 * rh as u64) / ah as u64).min(rh.saturating_sub(1) as u64) as u32;
        let qy = if y < ah / 2 { 0 } else { 2 };
        for x in 0..aw {
            let cx = ((x as u64 * cw as u64) / aw as u64).min(cw.saturating_sub(1) as u64) as u32;
            let rx = ((x as u64 * rw as u64) / aw as u64).min(rw.saturating_sub(1) as u64) as u32;
            let qi = qy + if x < aw / 2 { 0 } else { 1 };
            let idx = (y * aw + x) as usize;

            let cc = sample_rgba_nearest(cur_rgba, cw, ch, cx, cy);
            let rc = sample_rgba_nearest(ref_rgba, rw, rh, rx, ry);

            cur_luma[idx] = luma(cc[0], cc[1], cc[2]);
            ref_luma[idx] = luma(rc[0], rc[1], rc[2]);

            let dr = (rc[0] as f64 - cc[0] as f64).abs();
            let dg = (rc[1] as f64 - cc[1] as f64).abs();
            let db = (rc[2] as f64 - cc[2] as f64).abs();
            let rgb_e = (dr + dg + db) / (3.0 * 255.0);
            sum_rgb_err += rgb_e;
            quad_err[qi] += rgb_e;
            quad_cnt[qi] += 1;

            let clab = rgb_to_lab(cc[0], cc[1], cc[2]);
            let rlab = rgb_to_lab(rc[0], rc[1], rc[2]);
            let de = delta_e(clab, rlab);
            sum_de += de as f64;

            if cc[0] >= 248 && cc[1] >= 248 && cc[2] >= 248 { whiteout_cnt += 1; }
            if cc[0] <= 5 && cc[1] <= 5 && cc[2] <= 5 { dark_cnt += 1; }

            let cfg = is_foreground(cc, cur_bg, cur_alpha);
            let rfg = is_foreground(rc, ref_bg, ref_alpha);
            cur_fg[idx] = cfg;
            ref_fg[idx] = rfg;
            if cfg || rfg {
                sum_fg_de2000 += ciede2000(clab, rlab) as f64;
                fg_de_cnt += 1;
            }
            if cfg {
                c_mn[0] = c_mn[0].min(x); c_mn[1] = c_mn[1].min(y);
                c_mx[0] = c_mx[0].max(x); c_mx[1] = c_mx[1].max(y);
            }
            if rfg {
                r_mn[0] = r_mn[0].min(x); r_mn[1] = r_mn[1].min(y);
                r_mx[0] = r_mx[0].max(x); r_mx[1] = r_mx[1].max(y);
            }
            if cfg && rfg { inter_fg += 1; }
            if cfg || rfg { union_fg += 1; }

            if want_heatmap {
                let norm_e = (de / 50.0).clamp(0.0, 1.0);
                let hi = idx * 4;
                // Dark blue -> yellow -> red perceptual error heatmap
                heatmap[hi] = (norm_e.sqrt() * 255.0) as u8;
                heatmap[hi + 1] = ((1.0 - (norm_e - 0.45).abs() * 2.2).clamp(0.0, 1.0) * 230.0) as u8;
                heatmap[hi + 2] = ((1.0 - norm_e) * 120.0) as u8;
                heatmap[hi + 3] = 255;
            }
        }
    }

    // Overlay silhouette contours on heatmap (green = ref silhouette edge, cyan = cur silhouette edge)
    if want_heatmap {
        for y in 1..ah.saturating_sub(1) {
            for x in 1..aw.saturating_sub(1) {
                let idx = (y * aw + x) as usize;
                let r_edge = ref_fg[idx] && (!ref_fg[idx - 1] || !ref_fg[idx + 1] || !ref_fg[idx - aw as usize] || !ref_fg[idx + aw as usize]);
                let c_edge = cur_fg[idx] && (!cur_fg[idx - 1] || !cur_fg[idx + 1] || !cur_fg[idx - aw as usize] || !cur_fg[idx + aw as usize]);
                if r_edge {
                    let hi = idx * 4;
                    heatmap[hi] = 40; heatmap[hi + 1] = 255; heatmap[hi + 2] = 90;
                } else if c_edge {
                    let hi = idx * 4;
                    heatmap[hi] = 60; heatmap[hi + 1] = 220; heatmap[hi + 2] = 255;
                }
            }
        }
    }

    // Block-wise SSIM (8x8 blocks) + Foreground-masked SSIM
    let c1 = 0.01f64 * 0.01;
    let c2 = 0.03f64 * 0.03;
    let mut ssim_sum = 0.0f64;
    let mut ssim_blocks = 0u64;
    let mut fg_ssim_sum = 0.0f64;
    let mut fg_ssim_blocks = 0u64;
    let mut by = 0;
    while by + 8 <= ah {
        let mut bx = 0;
        while bx + 8 <= aw {
            let mut mx = 0.0f64;
            let mut my = 0.0f64;
            let mut fg_in_block = 0u32;
            for dy in 0..8 {
                let row = ((by + dy) * aw + bx) as usize;
                for dx in 0..8 {
                    mx += cur_luma[row + dx] as f64;
                    my += ref_luma[row + dx] as f64;
                    if cur_fg[row + dx] || ref_fg[row + dx] {
                        fg_in_block += 1;
                    }
                }
            }
            mx /= 64.0;
            my /= 64.0;
            let mut vx = 0.0f64;
            let mut vy = 0.0f64;
            let mut cov = 0.0f64;
            for dy in 0..8 {
                let row = ((by + dy) * aw + bx) as usize;
                for dx in 0..8 {
                    let ax = cur_luma[row + dx] as f64 - mx;
                    let ay = ref_luma[row + dx] as f64 - my;
                    vx += ax * ax;
                    vy += ay * ay;
                    cov += ax * ay;
                }
            }
            vx /= 63.0;
            vy /= 63.0;
            cov /= 63.0;
            let num = (2.0 * mx * my + c1) * (2.0 * cov + c2);
            let den = (mx * mx + my * my + c1) * (vx + vy + c2);
            let b_ssim = (num / den.max(1e-9)).clamp(-1.0, 1.0);
            ssim_sum += b_ssim;
            ssim_blocks += 1;
            if fg_in_block >= 4 {
                fg_ssim_sum += b_ssim;
                fg_ssim_blocks += 1;
            }
            bx += 8;
        }
        by += 8;
    }
    let ssim = (ssim_sum / ssim_blocks.max(1) as f64).clamp(0.0, 1.0) as f32;
    let fg_ssim = if fg_ssim_blocks > 0 {
        (fg_ssim_sum / fg_ssim_blocks as f64).clamp(0.0, 1.0) as f32
    } else {
        ssim
    };
    let edge_iou = sobel_edge_iou(&cur_luma, &ref_luma, aw as usize, ah as usize);
    let border_clip_sides = detect_border_clip_sides(&cur_fg, aw as usize, ah as usize);
    let fg_ciede2000 = if fg_de_cnt > 0 {
        ((sum_fg_de2000 / fg_de_cnt as f64) * 10.0).round() as f32 / 10.0
    } else {
        0.0
    };

    // Dominant palette distance (nearest-match mean Delta-E between top 5 foreground colors)
    let pal_cur = dominant_palette_lab(cur_rgba, cw, ch, (cw / 96).max(1));
    let pal_ref = dominant_palette_lab(ref_rgba, rw, rh, (rw / 96).max(1));
    let palette_delta_e = if pal_cur.is_empty() || pal_ref.is_empty() {
        0.0
    } else {
        let mut s = 0.0f32;
        for &rp in &pal_ref {
            let best = pal_cur.iter().map(|&cp| delta_e(cp, rp)).fold(f32::MAX, f32::min);
            s += best;
        }
        s / pal_ref.len() as f32
    };

    let inv_w = 1.0 / aw as f32;
    let inv_h = 1.0 / ah as f32;
    let cur_bbox = if c_mx[0] >= c_mn[0] && c_mx[1] >= c_mn[1] {
        [c_mn[0] as f32 * inv_w, c_mn[1] as f32 * inv_h, (c_mx[0] + 1) as f32 * inv_w, (c_mx[1] + 1) as f32 * inv_h]
    } else {
        [0.0; 4]
    };
    let ref_bbox = if r_mx[0] >= r_mn[0] && r_mx[1] >= r_mn[1] {
        [r_mn[0] as f32 * inv_w, r_mn[1] as f32 * inv_h, (r_mx[0] + 1) as f32 * inv_w, (r_mx[1] + 1) as f32 * inv_h]
    } else {
        [0.0; 4]
    };
    let cur_area = ((cur_bbox[2] - cur_bbox[0]).max(0.0) * (cur_bbox[3] - cur_bbox[1]).max(0.0)).max(1e-5);
    let ref_area = ((ref_bbox[2] - ref_bbox[0]).max(0.0) * (ref_bbox[3] - ref_bbox[1]).max(0.0)).max(1e-5);
    let size_ratio = (cur_area / ref_area).sqrt();

    let pct = |err: f64, cnt: u64| (((1.0 - err / cnt.max(1) as f64).clamp(0.0, 1.0) * 1000.0).round() / 10.0) as f32;
    let similarity_pct = pct(sum_rgb_err, n_px as u64);
    let quadrants = [
        pct(quad_err[0], quad_cnt[0]),
        pct(quad_err[1], quad_cnt[1]),
        pct(quad_err[2], quad_cnt[2]),
        pct(quad_err[3], quad_cnt[3]),
    ];
    let delta_e_mean = ((sum_de / n_px.max(1) as f64) * 10.0).round() as f32 / 10.0;
    let silhouette_iou = if union_fg > 0 { (inter_fg as f32 / union_fg as f32 * 1000.0).round() / 1000.0 } else { 1.0 };
    let whiteout_pct = ((whiteout_cnt as f32 / n_px.max(1) as f32) * 1000.0).round() / 10.0;
    let dark_clip_pct = ((dark_cnt as f32 / n_px.max(1) as f32) * 1000.0).round() / 10.0;

    // Actionable AI fix hints
    let mut fix_hints = Vec::new();
    if size_ratio < 0.82 {
        fix_hints.push(format!("Subject too small ({:.2}x ref): zoom camera closer (`cam auto pad=1.1`) or scale subject up.", size_ratio));
    } else if size_ratio > 1.22 {
        fix_hints.push(format!("Subject too large/clipped ({:.2}x ref): pull camera back (`cam auto pad=1.35`).", size_ratio));
    }
    let dx_c = (cur_bbox[0] + cur_bbox[2]) * 0.5 - (ref_bbox[0] + ref_bbox[2]) * 0.5;
    let dy_c = (cur_bbox[1] + cur_bbox[3]) * 0.5 - (ref_bbox[1] + ref_bbox[3]) * 0.5;
    if dx_c.abs() > 0.08 {
        fix_hints.push(format!("Subject horizontally offset ({:+.2} NDC): adjust camera target X.", dx_c));
    }
    if dy_c.abs() > 0.08 {
        fix_hints.push(format!("Subject vertically offset ({:+.2} NDC): adjust camera target Y.", dy_c));
    }
    if whiteout_pct > 8.0 {
        fix_hints.push(format!("High whiteout clipping ({:.1}%): reduce emissive `ei` or bloom/additive overdraw.", whiteout_pct));
    }
    if silhouette_iou < 0.65 {
        fix_hints.push(format!("Low silhouette IoU ({:.2}): match reference camera yaw/pitch, pose, and main silhouette proportions.", silhouette_iou));
    }
    if palette_delta_e > 18.0 {
        fix_hints.push(format!("Dominant palette mismatch (Delta-E {:.1}): recalibrate material albedo/emissive hues and env lighting.", palette_delta_e));
    }
    if !border_clip_sides.is_empty() {
        fix_hints.push(format!("Render foreground clipped at border ({}): pull camera back or center target.", border_clip_sides.join(",")));
    }
    if edge_iou < 0.35 {
        fix_hints.push(format!("Low Sobel edge IoU ({:.2}): check silhouette contours, bevels, and camera angle.", edge_iou));
    }
    let q_names = ["TL", "TR", "BL", "BR"];
    if let Some((wi, &wv)) = quadrants.iter().enumerate().min_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)) {
        if wv < similarity_pct - 6.0 {
            fix_hints.push(format!("Worst quadrant is {} ({:.1}% vs {:.1}% overall): focus adjustments there.", q_names[wi], wv, similarity_pct));
        }
    }

    let heatmap_png = if want_heatmap {
        Some(encode_png(aw, ah, &heatmap))
    } else {
        None
    };

    (
        QaDiffReport {
            similarity_pct,
            ssim: (ssim * 1000.0).round() / 1000.0,
            fg_ssim: (fg_ssim * 1000.0).round() / 1000.0,
            delta_e_mean,
            fg_ciede2000,
            silhouette_iou,
            edge_iou,
            whiteout_pct,
            dark_clip_pct,
            palette_delta_e: (palette_delta_e * 10.0).round() / 10.0,
            cur_bbox_ndc: cur_bbox,
            ref_bbox_ndc: ref_bbox,
            size_ratio: (size_ratio * 100.0).round() / 100.0,
            quadrants,
            border_clip_sides,
            ref_size: [rw, rh],
            render_size: [cw, ch],
            fix_hints,
        },
        heatmap_png,
    )
}

pub fn compare_image_files(
    cur_path: &str,
    ref_path: &str,
    heatmap_out: Option<&str>,
) -> Result<QaDiffReport, String> {
    let cur_bytes = std::fs::read(cur_path).map_err(|e| format!("Failed reading {}: {}", cur_path, e))?;
    let ref_bytes = std::fs::read(ref_path).map_err(|e| format!("Failed reading {}: {}", ref_path, e))?;
    let (cw, ch, cur_rgba) = decode_image_rgba(&cur_bytes).ok_or_else(|| format!("Invalid image: {}", cur_path))?;
    let (rw, rh, ref_rgba) = decode_image_rgba(&ref_bytes).ok_or_else(|| format!("Invalid image: {}", ref_path))?;
    let (rep, hmap) = compare_rgba_vs_ref(&cur_rgba, cw, ch, &ref_rgba, rw, rh, heatmap_out.is_some());
    if let (Some(hp), Some(png)) = (heatmap_out, hmap) {
        crate::mcp_roblox::ensure_parent_dir(hp);
        std::fs::write(hp, png).map_err(|e| format!("Failed writing heatmap {}: {}", hp, e))?;
    }
    Ok(rep)
}
