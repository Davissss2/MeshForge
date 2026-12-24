// Pure-Rust 1-Click Nano Banana Icon Sheet Pipeline (`prep_icons`):
// 1. Slice 2x2 / 3x3 / MxN PNG sheet into individual cells
// 2. Auto-detect studio chroma background (corners) + Exterior flood-fill removal
// 3. Interior enclosed-hole chroma removal (mug handles, donuts, rings, letters)
// 4. Edge chroma despill + anti-aliased alpha fringe cleanup
// 5. Tight foreground bbox trim + centered 512x512 1:1 bilinear normalization
// 6. Optional Open Cloud upload (SHA-256 cached) + `--!strict AssetIds.luau` generation

use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::Path;

use meshforge_engine::roblox_cloud::{upload_assets_parallel, BatchUploadItem, RobloxCloudConfig};
use meshforge_engine::textures::encode_png;
use super::img_decode::decode_image_rgba;
use super::roblox_assets::merge_and_write_asset_ids_section;

#[derive(Clone, Debug)]
pub struct PrepIconsOptions {
    pub sheet_path: String,
    pub cols: u32,
    pub rows: u32,
    pub names: Vec<String>,
    pub out_dir: String,
    pub target_size: u32,
    pub chroma_tol: f32,
    pub margin_ratio: f32,
    pub upload: bool,
    pub creator_id: Option<String>,
    pub is_group: bool,
    pub out_assets: Option<String>,
    pub polaris_root: Option<String>,
    pub concurrency: usize,
}

impl Default for PrepIconsOptions {
    fn default() -> Self {
        Self {
            sheet_path: String::new(),
            cols: 2,
            rows: 2,
            names: Vec::new(),
            out_dir: "icons_512".into(),
            target_size: 512,
            chroma_tol: 46.0,
            margin_ratio: 0.08,
            upload: false,
            creator_id: None,
            is_group: false,
            out_assets: None,
            polaris_root: None,
            concurrency: 4,
        }
    }
}

#[inline]
fn rgb_dist(a: [u8; 3], b: [u8; 3]) -> f32 {
    let dr = a[0] as f32 - b[0] as f32;
    let dg = a[1] as f32 - b[1] as f32;
    let db = a[2] as f32 - b[2] as f32;
    (dr * dr + dg * dg + db * db).sqrt()
}

fn detect_corner_chroma(rgba: &[u8], w: usize, h: usize) -> ([u8; 3], bool) {
    let coords = [
        (1usize.min(w - 1), 1usize.min(h - 1)),
        (w.saturating_sub(2), 1usize.min(h - 1)),
        (1usize.min(w - 1), h.saturating_sub(2)),
        (w.saturating_sub(2), h.saturating_sub(2)),
    ];
    let mut sum = [0u32; 3];
    let mut opaque_cnt = 0u32;
    for &(x, y) in &coords {
        let i = (y * w + x) * 4;
        if rgba[i + 3] > 20 {
            sum[0] += rgba[i] as u32;
            sum[1] += rgba[i + 1] as u32;
            sum[2] += rgba[i + 2] as u32;
            opaque_cnt += 1;
        }
    }
    if opaque_cnt == 0 {
        return ([0, 0, 0], false); // Already transparent background
    }
    (
        [
            (sum[0] / opaque_cnt) as u8,
            (sum[1] / opaque_cnt) as u8,
            (sum[2] / opaque_cnt) as u8,
        ],
        true,
    )
}

/// Remove exterior chroma background, interior enclosed chroma holes, and despill boundary fringe.
pub fn clean_icon_chroma(rgba: &mut [u8], w: usize, h: usize, tol: f32) {
    if w < 4 || h < 4 || rgba.len() < w * h * 4 { return; }
    let (key, has_opaque_bg) = detect_corner_chroma(rgba, w, h);
    if !has_opaque_bg { return; }

    let tol = tol.clamp(12.0, 140.0);
    let is_green_screen = key[1] as i32 > key[0] as i32 + 60 && key[1] as i32 > key[2] as i32 + 60;
    let is_blue_screen = key[2] as i32 > key[0] as i32 + 60 && key[2] as i32 > key[1] as i32 + 60;
    let is_magenta_screen = key[0] as i32 > key[1] as i32 + 60 && key[2] as i32 > key[1] as i32 + 60;
    let is_bg_pixel = |px: [u8; 4]| -> bool {
        if px[3] < 16 { return true; }
        let rgb = [px[0], px[1], px[2]];
        let d = rgb_dist(rgb, key);
        if d <= tol { return true; }
        if is_green_screen {
            let g_ex = px[1] as i32 - (px[0].max(px[2]) as i32);
            if g_ex > 72 && px[0] < 95 && d <= tol * 2.0 {
                return true;
            }
        }
        false
    };

    let mut is_bg = vec![false; w * h];
    let mut q: VecDeque<(usize, usize)> = VecDeque::with_capacity(w * 2 + h * 2);

    // 1. Exterior BFS flood-fill from all 4 border edges
    let try_seed = |x: usize, y: usize, q: &mut VecDeque<(usize, usize)>, is_bg: &mut [bool]| {
        let idx = y * w + x;
        if is_bg[idx] { return; }
        let p = idx * 4;
        if is_bg_pixel([rgba[p], rgba[p + 1], rgba[p + 2], rgba[p + 3]]) {
            is_bg[idx] = true;
            q.push_back((x, y));
        }
    };
    for x in 0..w {
        try_seed(x, 0, &mut q, &mut is_bg);
        try_seed(x, h - 1, &mut q, &mut is_bg);
    }
    for y in 0..h {
        try_seed(0, y, &mut q, &mut is_bg);
        try_seed(w - 1, y, &mut q, &mut is_bg);
    }
    while let Some((x, y)) = q.pop_front() {
        let dirs = [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)];
        for (nx, ny) in dirs {
            if nx < w && ny < h {
                let nidx = ny * w + nx;
                if !is_bg[nidx] {
                    let p = nidx * 4;
                    if is_bg_pixel([rgba[p], rgba[p + 1], rgba[p + 2], rgba[p + 3]]) {
                        is_bg[nidx] = true;
                        q.push_back((nx, ny));
                    }
                }
            }
        }
    }

    // 2. Interior enclosed chroma-hole cleanup (tighter tolerance to protect true interior highlights)
    let hole_tol = tol * 0.72;
    let is_vivid_chroma = {
        let mx = key[0].max(key[1]).max(key[2]) as i32;
        let mn = key[0].min(key[1]).min(key[2]) as i32;
        (mx - mn) >= 65 // bright magenta/green/cyan key
    };
    let eff_hole_tol = if is_vivid_chroma { hole_tol } else { (tol * 0.45).min(24.0) };
    for idx in 0..(w * h) {
        if is_bg[idx] { continue; }
        let p = idx * 4;
        if rgba[p + 3] > 16 && rgb_dist([rgba[p], rgba[p + 1], rgba[p + 2]], key) <= eff_hole_tol {
            is_bg[idx] = true;
        }
    }

    for idx in 0..(w * h) {
        if is_bg[idx] {
            let p = idx * 4;
            rgba[p] = 0; rgba[p + 1] = 0; rgba[p + 2] = 0; rgba[p + 3] = 0;
        }
    }

    // 3. Exact color-line chroma decontamination + primary-channel spill suppression over resolution-scaled border band
    let max_ring = ((w.max(h) / 24).clamp(10, 28)) as u8;
    let mut bg_dist = vec![255u8; w * h];
    for i in 0..(w * h) {
        if is_bg[i] { bg_dist[i] = 0; }
    }
    for ring in 1u8..=max_ring {
        let prev = ring - 1;
        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                if bg_dist[idx] != 255 { continue; }
                let mut adj = false;
                for dy in -1isize..=1 {
                    let ny = y as isize + dy;
                    if ny < 0 || ny >= h as isize { continue; }
                    for dx in -1isize..=1 {
                        if dx == 0 && dy == 0 { continue; }
                        let nx = x as isize + dx;
                        if nx >= 0 && nx < w as isize && bg_dist[ny as usize * w + nx as usize] == prev {
                            adj = true;
                            break;
                        }
                    }
                    if adj { break; }
                }
                if adj { bg_dist[idx] = ring; }
            }
        }
    }

    let key_f = [key[0] as f32, key[1] as f32, key[2] as f32];
    let snap = rgba.to_vec();
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let ring = bg_dist[idx];
            let p = idx * 4;
            if ring == 0 || snap[p + 3] == 0 { continue; }
            let is_semi = snap[p + 3] < 245;
            if ring > max_ring && !is_semi { continue; }

            let px = [snap[p] as f32, snap[p + 1] as f32, snap[p + 2] as f32];
            if ring <= 3 || is_semi {
                let mut nr = 0.0f32; let mut ng = 0.0f32; let mut nb = 0.0f32; let mut nw = 0.0f32;
                for min_ring in [255u8, max_ring.max(3), 2u8] {
                    for dy in -4isize..=4 {
                        let ny = y as isize + dy;
                        if ny < 0 || ny >= h as isize { continue; }
                        for dx in -4isize..=4 {
                            let nx = x as isize + dx;
                            if nx < 0 || nx >= w as isize { continue; }
                            let ni = ny as usize * w + nx as usize;
                            if bg_dist[ni] >= min_ring && snap[ni * 4 + 3] > 220 {
                                let nd = rgb_dist([snap[ni * 4], snap[ni * 4 + 1], snap[ni * 4 + 2]], key);
                                if nd > tol * 1.4 {
                                    let wt = (if bg_dist[ni] == 255 { 3.0 } else { 1.0 }) / (1.0 + (dx * dx + dy * dy) as f32 * 0.45);
                                    nr += snap[ni * 4] as f32 * wt;
                                    ng += snap[ni * 4 + 1] as f32 * wt;
                                    nb += snap[ni * 4 + 2] as f32 * wt;
                                    nw += wt;
                                }
                            }
                        }
                    }
                    if nw > 0.0 { break; }
                }

                if nw > 0.0 {
                    let ir = nr / nw; let ig = ng / nw; let ib = nb / nw;
                    let ki = [key_f[0] - ir, key_f[1] - ig, key_f[2] - ib];
                    let ki_len2 = ki[0] * ki[0] + ki[1] * ki[1] + ki[2] * ki[2];
                    if ki_len2 > 400.0 {
                        let pi = [px[0] - ir, px[1] - ig, px[2] - ib];
                        let t = ((pi[0] * ki[0] + pi[1] * ki[1] + pi[2] * ki[2]) / ki_len2).clamp(0.0, 1.0);
                        let is_bleed = t > 0.035;
                        if is_bleed {
                            if ring == 1 && t > 0.65 {
                                rgba[p] = 0; rgba[p + 1] = 0; rgba[p + 2] = 0; rgba[p + 3] = 0;
                                continue;
                            }
                            let pull = if ring == 1 {
                                1.0
                            } else if ring == 2 {
                                (t * 3.5).clamp(0.65, 1.0)
                            } else {
                                (t * 2.2).clamp(0.35, 0.92)
                            };
                            rgba[p]     = (px[0] * (1.0 - pull) + ir * pull).round().clamp(0.0, 255.0) as u8;
                            rgba[p + 1] = (px[1] * (1.0 - pull) + ig * pull).round().clamp(0.0, 255.0) as u8;
                            rgba[p + 2] = (px[2] * (1.0 - pull) + ib * pull).round().clamp(0.0, 255.0) as u8;
                            if ring == 1 {
                                let new_a = ((1.0 - t) / 0.72).clamp(0.0, 1.0);
                                rgba[p + 3] = ((snap[p + 3] as f32) * new_a).round().clamp(0.0, 255.0) as u8;
                            } else if ring == 2 && t > 0.30 {
                                let new_a = (1.0 - (t - 0.30) * 0.85).clamp(0.25, 1.0);
                                rgba[p + 3] = ((snap[p + 3] as f32) * new_a).round().clamp(0.0, 255.0) as u8;
                            }
                        }
                    }
                } else if ring == 1 && rgb_dist([snap[p], snap[p + 1], snap[p + 2]], key) < tol * 1.65 {
                    rgba[p] = 0; rgba[p + 1] = 0; rgba[p + 2] = 0; rgba[p + 3] = 0;
                    continue;
                }
            }

            // 4. Primary-channel chroma despill + smooth soft alpha across full border band
            // (eliminates green halo on bright cyan/blue glowing icons over #00FF00!)
            if rgba[p + 3] > 0 {
                let r = rgba[p] as f32;
                let g = rgba[p + 1] as f32;
                let b = rgba[p + 2] as f32;
                let ring_w = if ring <= 6 {
                    1.0f32
                } else {
                    (1.0 - (ring.saturating_sub(6) as f32) / (max_ring.saturating_sub(5).max(1) as f32)).clamp(0.55, 1.0)
                };
                if is_green_screen {
                    let lim = r.max(b);
                    if g > lim {
                        let excess = g - lim;
                        let is_cool_glow = b > r + 15.0 || r < 110.0;
                        let eff_w = if is_cool_glow { 1.0 } else { ring_w };
                        rgba[p + 1] = (g - excess * eff_w).round().clamp(0.0, 255.0) as u8;
                        // Smooth soft-alpha attenuation on green-contaminated outer glow halo (no hard b<200 cliff!)
                        if (ring <= 8 || is_semi) && excess > 10.0 && r < 125.0 {
                            let spill_frac = (excess / g.max(1.0)).clamp(0.0, 1.0);
                            let band_k = if ring <= 2 {
                                1.25
                            } else if ring <= 4 {
                                0.95
                            } else {
                                0.65 * (1.0 - ((ring - 4) as f32 / 6.0).clamp(0.0, 0.75))
                            };
                            let keep = (1.0 - spill_frac * band_k).clamp(0.0, 1.0);
                            rgba[p + 3] = ((rgba[p + 3] as f32) * keep).round().clamp(0.0, 255.0) as u8;
                        }
                    }
                } else if is_blue_screen {
                    let lim = r.max(g);
                    if b > lim {
                        let excess = b - lim;
                        rgba[p + 2] = (b - excess * ring_w).round().clamp(0.0, 255.0) as u8;
                    }
                } else if is_magenta_screen {
                    let mn_rb = r.min(b);
                    if mn_rb > g + 12.0 {
                        let excess = mn_rb - g;
                        let drop = excess * 0.85 * ring_w;
                        rgba[p] = (r - drop).round().clamp(0.0, 255.0) as u8;
                        rgba[p + 2] = (b - drop).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }

    // 5. Interior cyan/blue glow green-spill cleanup on green-screen sheets (pixels beyond max_ring)
    if is_green_screen {
        for idx in 0..(w * h) {
            if bg_dist[idx] <= max_ring { continue; }
            let p = idx * 4;
            if rgba[p + 3] == 0 { continue; }
            let r = rgba[p] as f32;
            let g = rgba[p + 1] as f32;
            let b = rgba[p + 2] as f32;
            let lim = r.max(b);
            // Target cool cyan/blue glow contaminated by #00FF00 spill while preserving pure warm/emerald interior art
            if g > lim + 16.0 && b > r + 28.0 && r < 115.0 {
                let excess = g - lim;
                rgba[p + 1] = (g - excess * 0.85).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Crop tight foreground bbox and resample centered into a square `target x target` 1:1 RGBA icon.
pub fn normalize_icon_square(rgba: &[u8], w: usize, h: usize, target: u32, margin_ratio: f32) -> Vec<u8> {
    let t = target.clamp(64, 1024) as usize;
    let mut out = vec![0u8; t * t * 4];
    let (mut mn_x, mut mn_y, mut mx_x, mut mx_y) = (w, h, 0usize, 0usize);
    let (mut mass_x, mut mass_y, mut mass_w) = (0.0f64, 0.0f64, 0.0f64);
    for y in 0..h {
        for x in 0..w {
            let a = rgba[(y * w + x) * 4 + 3];
            if a > 12 {
                mn_x = mn_x.min(x); mn_y = mn_y.min(y);
                mx_x = mx_x.max(x); mx_y = mx_y.max(y);
                let wt = a as f64 / 255.0;
                mass_x += (x as f64 + 0.5) * wt;
                mass_y += (y as f64 + 0.5) * wt;
                mass_w += wt;
            }
        }
    }
    if mn_x > mx_x || mn_y > mx_y { return out; }
    let bw = (mx_x - mn_x + 1) as f32;
    let bh = (mx_y - mn_y + 1) as f32;
    let pad = (t as f32 * margin_ratio.clamp(0.0, 0.25)).round();
    let avail = (t as f32 - pad * 2.0).max(8.0);
    let scale = (avail / bw.max(bh)).max(1e-4);
    let dw = (bw * scale).round().max(1.0);
    let dh = (bh * scale).round().max(1.0);
    // Optical centering: blend geometric bbox center (65%) with visual alpha-mass centroid (35%), clamped inside [pad, t-pad]
    let bbox_cx = mn_x as f32 + bw * 0.5;
    let bbox_cy = mn_y as f32 + bh * 0.5;
    let (com_x, com_y) = if mass_w > 1e-6 {
        ((mass_x / mass_w) as f32, (mass_y / mass_w) as f32)
    } else {
        (bbox_cx, bbox_cy)
    };
    let shift_x = (bbox_cx - com_x) * scale * 0.35;
    let shift_y = (bbox_cy - com_y) * scale * 0.35;
    let min_ox = pad;
    let max_ox = (t as f32 - pad - dw).max(min_ox);
    let min_oy = pad;
    let max_oy = (t as f32 - pad - dh).max(min_oy);
    let ox = ((t as f32 - dw) * 0.5 + shift_x).clamp(min_ox, max_ox);
    let oy = ((t as f32 - dh) * 0.5 + shift_y).clamp(min_oy, max_oy);

    for y in 0..t {
        let fy = (y as f32 + 0.5 - oy) / scale + mn_y as f32 - 0.5;
        if fy < mn_y as f32 - 0.5 || fy > mx_y as f32 + 0.5 { continue; }
        let y0 = (fy.floor() as isize).clamp(0, h as isize - 1) as usize;
        let y1 = (y0 + 1).min(h - 1);
        let ty = (fy - y0 as f32).clamp(0.0, 1.0);
        for x in 0..t {
            let fx = (x as f32 + 0.5 - ox) / scale + mn_x as f32 - 0.5;
            if fx < mn_x as f32 - 0.5 || fx > mx_x as f32 + 0.5 { continue; }
            let x0 = (fx.floor() as isize).clamp(0, w as isize - 1) as usize;
            let x1 = (x0 + 1).min(w - 1);
            let tx = (fx - x0 as f32).clamp(0.0, 1.0);

            let c00 = (y0 * w + x0) * 4;
            let c10 = (y0 * w + x1) * 4;
            let c01 = (y1 * w + x0) * 4;
            let c11 = (y1 * w + x1) * 4;
            let w00 = (1.0 - tx) * (1.0 - ty);
            let w10 = tx * (1.0 - ty);
            let w01 = (1.0 - tx) * ty;
            let w11 = tx * ty;
            let a = rgba[c00 + 3] as f32 * w00 + rgba[c10 + 3] as f32 * w10 + rgba[c01 + 3] as f32 * w01 + rgba[c11 + 3] as f32 * w11;
            if a <= 1.0 { continue; }
            // Premultiplied bilinear interpolation avoids dark/chroma halo bleeding from transparent pixels
            let mut rgb = [0.0f32; 3];
            for ch in 0..3 {
                let p_sum = rgba[c00 + ch] as f32 * rgba[c00 + 3] as f32 * w00
                    + rgba[c10 + ch] as f32 * rgba[c10 + 3] as f32 * w10
                    + rgba[c01 + ch] as f32 * rgba[c01 + 3] as f32 * w01
                    + rgba[c11 + ch] as f32 * rgba[c11 + 3] as f32 * w11;
                rgb[ch] = (p_sum / a).clamp(0.0, 255.0);
            }
            let di = (y * t + x) * 4;
            out[di] = rgb[0].round() as u8;
            out[di + 1] = rgb[1].round() as u8;
            out[di + 2] = rgb[2].round() as u8;
            out[di + 3] = a.round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

pub fn run_prep_icons(opts: &PrepIconsOptions) -> Result<Value, String> {
    let raw = fs::read(&opts.sheet_path).map_err(|e| format!("Failed reading sheet {}: {}", opts.sheet_path, e))?;
    let (sw, sh, srgba) = decode_image_rgba(&raw).ok_or_else(|| format!("Unsupported or invalid image (expected PNG, JPEG, or WebP): {}", opts.sheet_path))?;
    let cols = opts.cols.clamp(1, 8) as usize;
    let rows = opts.rows.clamp(1, 8) as usize;
    let cw = (sw as usize) / cols;
    let ch = (sh as usize) / rows;
    if cw < 8 || ch < 8 {
        return Err(format!("Sheet {}x{} too small for {}x{} grid", sw, sh, cols, rows));
    }
    fs::create_dir_all(&opts.out_dir).map_err(|e| format!("Failed creating {}: {}", opts.out_dir, e))?;

    let cloud_cfg = if opts.upload {
        Some(RobloxCloudConfig::from_env_or(None, opts.creator_id.as_deref(), opts.is_group)?)
    } else {
        None
    };

    let mut asset_map: HashMap<String, String> = HashMap::new();
    let total = cols * rows;
    let mut prepared: Vec<(String, std::path::PathBuf, usize)> = Vec::with_capacity(total);
    let mut batch_items: Vec<BatchUploadItem> = if cloud_cfg.is_some() {
        Vec::with_capacity(total)
    } else {
        Vec::new()
    };

    for idx in 0..total {
        let r = idx / cols;
        let c = idx % cols;
        let name = opts.names.get(idx).cloned().unwrap_or_else(|| format!("icon_{:02}", idx + 1));
        let mut cell = vec![0u8; cw * ch * 4];
        for y in 0..ch {
            let src_y = r * ch + y;
            let src_off = (src_y * sw as usize + c * cw) * 4;
            let dst_off = y * cw * 4;
            cell[dst_off..dst_off + cw * 4].copy_from_slice(&srgba[src_off..src_off + cw * 4]);
        }
        clean_icon_chroma(&mut cell, cw, ch, opts.chroma_tol);
        let norm = normalize_icon_square(&cell, cw, ch, opts.target_size, opts.margin_ratio);
        let out_png = Path::new(&opts.out_dir).join(format!("{}.png", name));
        let png_bytes = encode_png(opts.target_size, opts.target_size, &norm);
        fs::write(&out_png, &png_bytes).map_err(|e| format!("Failed writing {:?}: {}", out_png, e))?;
        let byte_len = png_bytes.len();
        if cloud_cfg.is_some() {
            batch_items.push(BatchUploadItem {
                key: name.clone(),
                display_name: name.clone(),
                asset_type: "Image".into(),
                filename: format!("{}.png", name),
                mime: "image/png".into(),
                bytes: png_bytes,
            });
        }
        prepared.push((name, out_png, byte_len));
    }

    let mut uploaded_map: HashMap<String, (String, bool)> = HashMap::new();
    if let Some(ref cfg) = cloud_cfg {
        let conc = if opts.concurrency == 0 { 4 } else { opts.concurrency.clamp(1, 6) };
        let results = upload_assets_parallel(cfg, &batch_items, conc);
        let mut failures: Vec<String> = Vec::new();
        for (key, res) in results {
            match res {
                Ok(mut up) => {
                    if let Some(ref iid) = up.image_id {
                        if !iid.is_empty() && up.asset_id != *iid {
                            up.asset_id = iid.clone();
                            up.rbx_url = format!("rbxassetid://{}", iid);
                        }
                    }
                    asset_map.insert(key.clone(), up.rbx_url.clone());
                    uploaded_map.insert(key, (up.rbx_url, up.cached));
                }
                Err(e) => failures.push(format!("{}: {}", key, e)),
            }
        }
        if !failures.is_empty() {
            return Err(format!(
                "prep_icons parallel upload failed ({} icon(s)): {}",
                failures.len(),
                failures.join(" | ")
            ));
        }
    }

    let mut items: Vec<Value> = Vec::with_capacity(prepared.len());
    for (name, out_png, byte_len) in prepared {
        let (rbx_url, cached) = uploaded_map.remove(&name).unwrap_or_default();
        items.push(json!({
            "name": name,
            "path": out_png.to_string_lossy(),
            "size": opts.target_size,
            "bytes": byte_len,
            "asset_id": rbx_url,
            "cached": cached,
        }));
    }

    let mut assets_written: Option<String> = None;
    let assets_target = opts.out_assets.clone().or_else(|| {
        opts.polaris_root.as_ref().map(|pr| {
            Path::new(pr).join("src/Shared/AssetIds.luau").to_string_lossy().to_string()
        })
    });
    if let Some(apath) = assets_target {
        let _ = merge_and_write_asset_ids_section(Path::new(&apath), Some("UI"), &asset_map)?;
        assets_written = Some(apath);
    }

    Ok(json!({
        "sheet": opts.sheet_path,
        "grid": format!("{}x{}", cols, rows),
        "target_size": opts.target_size,
        "concurrency": if opts.concurrency == 0 { 4 } else { opts.concurrency.clamp(1, 6) },
        "icons": items,
        "uploaded": asset_map.len(),
        "assets_luau": assets_written,
    }))
}
