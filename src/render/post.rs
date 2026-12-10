use std::thread;
use crate::math::lerp_f32;

pub(super) fn apply_ssao(hdr: &mut [[f32; 3]], depth: &[f32], flags: &[u8], w: usize, h: usize) {
    let aw = (w / 2).max(32);
    let ah = (h / 2).max(32);
    let radius_scale = (aw as f32 / 360.0).max(0.8);
    let raw_offsets: [(i32, i32); 8] = [
        (2, 0), (-2, 0), (0, 2), (0, -2),
        (4, 3), (-4, 3), (4, -3), (-4, -3),
    ];
    let offsets: [(i32, i32); 8] = raw_offsets.map(|(ox, oy)| {
        ((ox as f32 * 2.0 * radius_scale) as i32, (oy as f32 * 2.0 * radius_scale) as i32)
    });
    let mut ao = vec![1.0f32; aw * ah];
    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 24);
    let rows_per_band = (ah + threads - 1) / threads;

    thread::scope(|scope| {
        let mut y0 = 0usize;
        for chunk in ao.chunks_mut(rows_per_band * aw) {
            let start_y = y0;
            let band_h = chunk.len() / aw;
            y0 += band_h;
            scope.spawn(move || {
                for ly in 0..band_h {
                    let ay = start_y + ly;
                    let fy = (ay * h / ah).min(h - 1);
                    for ax in 0..aw {
                        let fx = (ax * w / aw).min(w - 1);
                        let zc = depth[fy * w + fx];
                        if !zc.is_finite() { continue; }
                        let mut occ = 0.0f32;
                        for &(ox, oy) in &offsets {
                            let sx = (fx as i32 + ox).clamp(0, w as i32 - 1) as usize;
                            let sy = (fy as i32 + oy).clamp(0, h as i32 - 1) as usize;
                            let zs = depth[sy * w + sx];
                            if zs.is_finite() {
                                let diff = zc - zs;
                                if diff > 0.0003 && diff < 0.028 {
                                    occ += 1.0 - (diff * (1.0 / 0.028));
                                }
                            }
                        }
                        chunk[ly * aw + ax] = (1.0 - (occ * 0.125) * 0.68).clamp(0.35, 1.0);
                    }
                }
            });
        }
    });

    // Parallel SSAO application
    let ao_ref = &ao;
    let rows_full = (h + threads - 1) / threads;
    thread::scope(|scope| {
        let mut y0 = 0usize;
        for (h_chunk, f_chunk) in hdr.chunks_mut(rows_full * w).zip(flags.chunks(rows_full * w)) {
            let start_y = y0;
            let band_h = h_chunk.len() / w;
            y0 += band_h;
            scope.spawn(move || {
                for ly in 0..band_h {
                    let y = start_y + ly;
                    let ay = (y * ah / h).min(ah - 1);
                    let ao_row = ay * aw;
                    let row = ly * w;
                    for x in 0..w {
                        let i = row + x;
                        if (f_chunk[i] & 1) != 0 { continue; }
                        let ax = (x * aw / w).min(aw - 1);
                        let a = ao_ref[ao_row + ax];
                        h_chunk[i][0] *= a; h_chunk[i][1] *= a; h_chunk[i][2] *= a;
                    }
                }
            });
        }
    });
}

// Soft 2D UI drop-shadow for `env icon` (pure white studio card with crisp silhouette shadow!)
pub(super) fn apply_icon_drop_shadow(hdr: &mut [[f32; 3]], flags: &[u8], w: usize, h: usize) {
    let bw = (w / 4).max(32);
    let bh = (h / 4).max(32);
    let mut mask = vec![0.0f32; bw * bh];
    for by in 0..bh {
        let sy0 = by * h / bh;
        let sy1 = ((by + 1) * h / bh).min(h).max(sy0 + 1);
        for bx in 0..bw {
            let sx0 = bx * w / bw;
            let sx1 = ((bx + 1) * w / bw).min(w).max(sx0 + 1);
            let mut acc = 0.0f32;
            let mut n = 0.0f32;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    if (flags[sy * w + sx] & 2) != 0 { acc += 1.0; }
                    n += 1.0;
                }
            }
            mask[by * bw + bx] = if n > 0.0 { acc / n } else { 0.0 };
        }
    }
    let mut tmp = vec![0.0f32; bw * bh];
    let weights = [0.10f32, 0.22, 0.36, 0.22, 0.10];
    for _ in 0..3 {
        for y in 0..bh {
            for x in 0..bw {
                let mut a = 0.0f32;
                for (k, &wt) in weights.iter().enumerate() {
                    let sx = (x as i32 + k as i32 - 2).clamp(0, bw as i32 - 1) as usize;
                    a += mask[y * bw + sx] * wt;
                }
                tmp[y * bw + x] = a;
            }
        }
        for y in 0..bh {
            for x in 0..bw {
                let mut a = 0.0f32;
                for (k, &wt) in weights.iter().enumerate() {
                    let sy = (y as i32 + k as i32 - 2).clamp(0, bh as i32 - 1) as usize;
                    a += tmp[sy * bw + x] * wt;
                }
                mask[y * bw + x] = a;
            }
        }
    }
    let off_x = (bw as f32 * 0.022).max(1.5);
    let off_y = (bh as f32 * 0.032).max(2.0);
    for y in 0..h {
        let fy = ((y as f32 / h as f32) * (bh - 1) as f32 - off_y).clamp(0.0, (bh - 1) as f32);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(bh - 1);
        let ty = fy - y0 as f32;
        for x in 0..w {
            let idx = y * w + x;
            if (flags[idx] & 2) != 0 { continue; }
            let fx = ((x as f32 / w as f32) * (bw - 1) as f32 - off_x).clamp(0.0, (bw - 1) as f32);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(bw - 1);
            let tx = fx - x0 as f32;
            let s = lerp_f32(
                lerp_f32(mask[y0 * bw + x0], mask[y0 * bw + x1], tx),
                lerp_f32(mask[y1 * bw + x0], mask[y1 * bw + x1], tx),
                ty,
            );
            let shade = (1.0 - s * 0.24).clamp(0.72, 1.0);
            hdr[idx] = [shade, shade, (shade + s * 0.015).min(1.0)];
        }
    }
}

// Dedicated Emissive-Only Bloom (skips cleanly if zero emissive pixels!)
pub(super) fn apply_emissive_bloom(hdr: &mut [[f32; 3]], em_buf: &[[f32; 3]], w: usize, h: usize) {
    if !em_buf.iter().any(|p| p[0] > 0.002 || p[1] > 0.002 || p[2] > 0.002) {
        return;
    }
    let bw = (w / 4).max(16);
    let bh = (h / 4).max(16);
    let mut bright = vec![[0.0f32; 3]; bw * bh];

    for by in 0..bh {
        let sy0 = by * h / bh;
        let sy1 = ((by + 1) * h / bh).min(h).max(sy0 + 1);
        for bx in 0..bw {
            let sx0 = bx * w / bw;
            let sx1 = ((bx + 1) * w / bw).min(w).max(sx0 + 1);
            let mut acc = [0.0f32; 3];
            let mut n = 0.0f32;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    let p = em_buf[sy * w + sx];
                    acc[0] += p[0]; acc[1] += p[1]; acc[2] += p[2];
                    n += 1.0;
                }
            }
            if n > 0.0 {
                bright[by * bw + bx] = [acc[0] / n, acc[1] / n, acc[2] / n];
            }
        }
    }

    let mut tmp = vec![[0.0f32; 3]; bw * bh];
    let weights = [0.10f32, 0.22, 0.36, 0.22, 0.10];
    for _ in 0..3 {
        for y in 0..bh {
            for x in 0..bw {
                let mut acc = [0.0f32; 3];
                for (k, &wt) in weights.iter().enumerate() {
                    let sx = (x as i32 + k as i32 - 2).clamp(0, bw as i32 - 1) as usize;
                    let c = bright[y * bw + sx];
                    acc[0] += c[0] * wt; acc[1] += c[1] * wt; acc[2] += c[2] * wt;
                }
                tmp[y * bw + x] = acc;
            }
        }
        for y in 0..bh {
            for x in 0..bw {
                let mut acc = [0.0f32; 3];
                for (k, &wt) in weights.iter().enumerate() {
                    let sy = (y as i32 + k as i32 - 2).clamp(0, bh as i32 - 1) as usize;
                    let c = tmp[sy * bw + x];
                    acc[0] += c[0] * wt; acc[1] += c[1] * wt; acc[2] += c[2] * wt;
                }
                bright[y * bw + x] = acc;
            }
        }
    }

    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 24);
    let rows_full = (h + threads - 1) / threads;
    let bright_ref = &bright;
    thread::scope(|scope| {
        let mut y0_row = 0usize;
        for h_chunk in hdr.chunks_mut(rows_full * w) {
            let start_y = y0_row;
            let band_h = h_chunk.len() / w;
            y0_row += band_h;
            scope.spawn(move || {
                let inv_h = (bh - 1) as f32 / h as f32;
                let inv_w = (bw - 1) as f32 / w as f32;
                for ly in 0..band_h {
                    let y = start_y + ly;
                    let fy = y as f32 * inv_h;
                    let y0 = fy.floor() as usize;
                    let y1 = (y0 + 1).min(bh - 1);
                    let ty = fy - y0 as f32;
                    let row = ly * w;
                    for x in 0..w {
                        let fx = x as f32 * inv_w;
                        let x0 = fx.floor() as usize;
                        let x1 = (x0 + 1).min(bw - 1);
                        let tx = fx - x0 as f32;
                        let c00 = bright_ref[y0 * bw + x0];
                        let c10 = bright_ref[y0 * bw + x1];
                        let c01 = bright_ref[y1 * bw + x0];
                        let c11 = bright_ref[y1 * bw + x1];
                        let p = &mut h_chunk[row + x];
                        for c in 0..3 {
                            let bval = lerp_f32(lerp_f32(c00[c], c10[c], tx), lerp_f32(c01[c], c11[c], tx), ty);
                            p[c] += bval * 0.95;
                        }
                    }
                }
            });
        }
    });
}

