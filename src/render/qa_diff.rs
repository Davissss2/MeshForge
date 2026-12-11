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
    pub delta_e_mean: f32,
    pub silhouette_iou: f32,
    pub whiteout_pct: f32,
    pub dark_clip_pct: f32,
    pub palette_delta_e: f32,
    pub cur_bbox_ndc: [f32; 4],
    pub ref_bbox_ndc: [f32; 4],
    pub size_ratio: f32,
    pub quadrants: [f32; 4], // [TL, TR, BL, BR] similarity %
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

            let de = delta_e(rgb_to_lab(cc[0], cc[1], cc[2]), rgb_to_lab(rc[0], rc[1], rc[2]));
            sum_de += de as f64;

            if cc[0] >= 248 && cc[1] >= 248 && cc[2] >= 248 { whiteout_cnt += 1; }
            if cc[0] <= 5 && cc[1] <= 5 && cc[2] <= 5 { dark_cnt += 1; }

            let cfg = is_foreground(cc, cur_bg, cur_alpha);
            let rfg = is_foreground(rc, ref_bg, ref_alpha);
            cur_fg[idx] = cfg;
            ref_fg[idx] = rfg;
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

    // Block-wise SSIM (8x8 blocks)
    let c1 = 0.01f64 * 0.01;
    let c2 = 0.03f64 * 0.03;
    let mut ssim_sum = 0.0f64;
    let mut ssim_blocks = 0u64;
    let mut by = 0;
    while by + 8 <= ah {
        let mut bx = 0;
        while bx + 8 <= aw {
            let mut mx = 0.0f64;
            let mut my = 0.0f64;
            for dy in 0..8 {
                let row = ((by + dy) * aw + bx) as usize;
                for dx in 0..8 {
                    mx += cur_luma[row + dx] as f64;
                    my += ref_luma[row + dx] as f64;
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
            ssim_sum += (num / den.max(1e-9)).clamp(-1.0, 1.0);
            ssim_blocks += 1;
            bx += 8;
        }
        by += 8;
    }
    let ssim = (ssim_sum / ssim_blocks.max(1) as f64).clamp(0.0, 1.0) as f32;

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
            delta_e_mean,
            silhouette_iou,
            whiteout_pct,
            dark_clip_pct,
            palette_delta_e: (palette_delta_e * 10.0).round() / 10.0,
            cur_bbox_ndc: cur_bbox,
            ref_bbox_ndc: ref_bbox,
            size_ratio: (size_ratio * 100.0).round() / 100.0,
            quadrants,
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
