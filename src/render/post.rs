use crate::math::lerp_f32;
use crate::pool::{parallel_for_chunks_mut, pool_threads};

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
    let threads = pool_threads();
    let rows_per_band = (ah + threads - 1) / threads;

    parallel_for_chunks_mut(&mut ao, rows_per_band * aw, |bi, chunk| {
        let start_y = bi * rows_per_band;
        let band_h = chunk.len() / aw;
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

    // Parallel depth-aware 3x3 bilateral blur on half-res AO buffer (eliminates blocky SSAO artifacts & halo ringing)
    let mut ao_blur = vec![1.0f32; aw * ah];
    let ao_src = &ao;
    parallel_for_chunks_mut(&mut ao_blur, rows_per_band * aw, |bi, chunk| {
        let start_y = bi * rows_per_band;
        let band_h = chunk.len() / aw;
        for ly in 0..band_h {
            let ay = start_y + ly;
            let fy0 = (ay * h / ah).min(h - 1);
            for ax in 0..aw {
                let fx0 = (ax * w / aw).min(w - 1);
                let z0 = depth[fy0 * w + fx0];
                if !z0.is_finite() {
                    chunk[ly * aw + ax] = ao_src[ay * aw + ax];
                    continue;
                }
                let mut sum = 0.0f32;
                let mut wsum = 0.0f32;
                for dy in -1i32..=1 {
                    let ny = (ay as i32 + dy).clamp(0, ah as i32 - 1) as usize;
                    let nfy = (ny * h / ah).min(h - 1);
                    for dx in -1i32..=1 {
                        let nx = (ax as i32 + dx).clamp(0, aw as i32 - 1) as usize;
                        let nfx = (nx * w / aw).min(w - 1);
                        let zn = depth[nfy * w + nfx];
                        let dz = if zn.is_finite() { (z0 - zn).abs() } else { 1.0 };
                        let spatial = if dx == 0 && dy == 0 { 1.0 } else if dx == 0 || dy == 0 { 0.6 } else { 0.35 };
                        let wt = spatial * (-dz * 140.0).exp();
                        sum += ao_src[ny * aw + nx] * wt;
                        wsum += wt;
                    }
                }
                chunk[ly * aw + ax] = if wsum > 1e-5 { sum / wsum } else { ao_src[ay * aw + ax] };
            }
        }
    });

    // Parallel bilinear SSAO application
    let ao_ref = &ao_blur;
    let rows_full = (h + threads - 1) / threads;
    let mut bands: Vec<(&mut [[f32; 3]], &[u8])> = hdr
        .chunks_mut(rows_full * w)
        .zip(flags.chunks(rows_full * w))
        .collect();
    parallel_for_chunks_mut(&mut bands, 1, |bi, slot| {
        let (h_chunk, f_chunk) = &mut slot[0];
        let start_y = bi * rows_full;
        let band_h = h_chunk.len() / w;
        for ly in 0..band_h {
            let y = start_y + ly;
            let fy = (y as f32 + 0.5) * (ah as f32 / h as f32) - 0.5;
            let ay0 = (fy.floor() as i32).clamp(0, ah as i32 - 1) as usize;
            let ay1 = (ay0 + 1).min(ah - 1);
            let ty = (fy - ay0 as f32).clamp(0.0, 1.0);
            let row = ly * w;
            for x in 0..w {
                let i = row + x;
                if (f_chunk[i] & 1) != 0 { continue; }
                let fx = (x as f32 + 0.5) * (aw as f32 / w as f32) - 0.5;
                let ax0 = (fx.floor() as i32).clamp(0, aw as i32 - 1) as usize;
                let ax1 = (ax0 + 1).min(aw - 1);
                let tx = (fx - ax0 as f32).clamp(0.0, 1.0);
                let a00 = ao_ref[ay0 * aw + ax0];
                let a10 = ao_ref[ay0 * aw + ax1];
                let a01 = ao_ref[ay1 * aw + ax0];
                let a11 = ao_ref[ay1 * aw + ax1];
                let a = (a00 * (1.0 - tx) + a10 * tx) * (1.0 - ty) + (a01 * (1.0 - tx) + a11 * tx) * ty;
                h_chunk[i][0] *= a; h_chunk[i][1] *= a; h_chunk[i][2] *= a;
            }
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

fn downsample_rgb(src: &[[f32; 3]], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<[f32; 3]> {
    let mut dst = vec![[0.0f32; 3]; dw * dh];
    let threads = pool_threads().clamp(1, 16);
    let rows_per = (dh + threads - 1) / threads;
    parallel_for_chunks_mut(&mut dst, rows_per * dw, |bi, chunk| {
        let start_y = bi * rows_per;
        let band_h = chunk.len() / dw;
        for ly in 0..band_h {
            let by = start_y + ly;
            let sy0 = by * sh / dh;
            let sy1 = ((by + 1) * sh / dh).min(sh).max(sy0 + 1);
            let row = ly * dw;
            for bx in 0..dw {
                let sx0 = bx * sw / dw;
                let sx1 = ((bx + 1) * sw / dw).min(sw).max(sx0 + 1);
                let mut acc = [0.0f32; 3];
                let mut n = 0.0f32;
                for sy in sy0..sy1 {
                    for sx in sx0..sx1 {
                        let p = src[sy * sw + sx];
                        acc[0] += p[0]; acc[1] += p[1]; acc[2] += p[2];
                        n += 1.0;
                    }
                }
                if n > 0.0 {
                    let inv = 1.0 / n;
                    chunk[row + bx] = [acc[0] * inv, acc[1] * inv, acc[2] * inv];
                }
            }
        }
    });
    dst
}

fn blur_separable_rgb(buf: &mut [[f32; 3]], w: usize, h: usize, passes: usize) {
    let mut tmp = vec![[0.0f32; 3]; w * h];
    let weights = [0.10f32, 0.22, 0.36, 0.22, 0.10];
    let threads = if w * h >= 16384 {
        pool_threads().clamp(1, 16)
    } else {
        1
    };
    let rows_per = (h + threads - 1) / threads;
    for _ in 0..passes {
        if threads > 1 {
            let src_ref: &[[f32; 3]] = &*buf;
            parallel_for_chunks_mut(&mut tmp, rows_per * w, |bi, t_chunk| {
                let start_y = bi * rows_per;
                let band_h = t_chunk.len() / w;
                for ly in 0..band_h {
                    let row = (start_y + ly) * w;
                    let lrow = ly * w;
                    for x in 0..w {
                        let mut acc = [0.0f32; 3];
                        for (k, &wt) in weights.iter().enumerate() {
                            let sx = (x as i32 + k as i32 - 2).clamp(0, w as i32 - 1) as usize;
                            let c = src_ref[row + sx];
                            acc[0] += c[0] * wt; acc[1] += c[1] * wt; acc[2] += c[2] * wt;
                        }
                        t_chunk[lrow + x] = acc;
                    }
                }
            });
            let tmp_ref: &[[f32; 3]] = &tmp;
            parallel_for_chunks_mut(buf, rows_per * w, |bi, b_chunk| {
                let start_y = bi * rows_per;
                let band_h = b_chunk.len() / w;
                for ly in 0..band_h {
                    let y = start_y + ly;
                    let lrow = ly * w;
                    for x in 0..w {
                        let mut acc = [0.0f32; 3];
                        for (k, &wt) in weights.iter().enumerate() {
                            let sy = (y as i32 + k as i32 - 2).clamp(0, h as i32 - 1) as usize;
                            let c = tmp_ref[sy * w + x];
                            acc[0] += c[0] * wt; acc[1] += c[1] * wt; acc[2] += c[2] * wt;
                        }
                        b_chunk[lrow + x] = acc;
                    }
                }
            });
        } else {
            for y in 0..h {
                let row = y * w;
                for x in 0..w {
                    let mut acc = [0.0f32; 3];
                    for (k, &wt) in weights.iter().enumerate() {
                        let sx = (x as i32 + k as i32 - 2).clamp(0, w as i32 - 1) as usize;
                        let c = buf[row + sx];
                        acc[0] += c[0] * wt; acc[1] += c[1] * wt; acc[2] += c[2] * wt;
                    }
                    tmp[row + x] = acc;
                }
            }
            for y in 0..h {
                let row = y * w;
                for x in 0..w {
                    let mut acc = [0.0f32; 3];
                    for (k, &wt) in weights.iter().enumerate() {
                        let sy = (y as i32 + k as i32 - 2).clamp(0, h as i32 - 1) as usize;
                        let c = tmp[sy * w + x];
                        acc[0] += c[0] * wt; acc[1] += c[1] * wt; acc[2] += c[2] * wt;
                    }
                    buf[row + x] = acc;
                }
            }
        }
    }
}

#[inline]
fn sample_bilinear_rgb(buf: &[[f32; 3]], bw: usize, bh: usize, fx: f32, fy: f32) -> [f32; 3] {
    let x0 = (fx.floor() as usize).min(bw - 1);
    let y0 = (fy.floor() as usize).min(bh - 1);
    let x1 = (x0 + 1).min(bw - 1);
    let y1 = (y0 + 1).min(bh - 1);
    let tx = (fx - x0 as f32).clamp(0.0, 1.0);
    let ty = (fy - y0 as f32).clamp(0.0, 1.0);
    let c00 = buf[y0 * bw + x0];
    let c10 = buf[y0 * bw + x1];
    let c01 = buf[y1 * bw + x0];
    let c11 = buf[y1 * bw + x1];
    [
        lerp_f32(lerp_f32(c00[0], c10[0], tx), lerp_f32(c01[0], c11[0], tx), ty),
        lerp_f32(lerp_f32(c00[1], c10[1], tx), lerp_f32(c01[1], c11[1], tx), ty),
        lerp_f32(lerp_f32(c00[2], c10[2], tx), lerp_f32(c01[2], c11[2], tx), ty),
    ]
}

/// Smooth soft-knee HDR pre-bloom compression preserving chromaticity while capping peak energy
/// below `bloom_clamp` so overlapping white wings + emissive swords never blow out to solid `#FFFFFF`.
#[inline]
pub(crate) fn soft_knee_hdr_clamp(c: [f32; 3], bloom_clamp: f32) -> [f32; 3] {
    let cap = bloom_clamp.clamp(0.2, 8.0);
    let peak = c[0].max(c[1]).max(c[2]);
    let knee = cap * 0.55;
    if peak <= knee || peak <= 1e-5 {
        return c;
    }
    let span = (cap - knee).max(0.05);
    let excess = peak - knee;
    let compressed = knee + (excess * span) / (excess + span);
    let scale = compressed / peak;
    [c[0] * scale, c[1] * scale, c[2] * scale]
}

// 3-Level Multi-Scale Pyramid HDR Bloom + soft-knee HDR protection (anti-whiteout!)
pub(super) fn apply_emissive_bloom(hdr: &mut [[f32; 3]], em_buf: &[[f32; 3]], w: usize, h: usize) {
    apply_emissive_bloom_clamped(hdr, em_buf, w, h, 1.65);
}

pub(super) fn apply_emissive_bloom_clamped(
    hdr: &mut [[f32; 3]],
    em_buf: &[[f32; 3]],
    w: usize,
    h: usize,
    bloom_clamp: f32,
) {
    if !em_buf.iter().any(|p| p[0] > 0.002 || p[1] > 0.002 || p[2] > 0.002) {
        return;
    }
    let (w1, h1) = ((w / 2).max(16), (h / 2).max(16));
    let (w2, h2) = ((w / 4).max(16), (h / 4).max(16));
    let (w3, h3) = ((w / 8).max(8), (h / 8).max(8));
    let (w4, h4) = ((w / 16).max(6), (h / 16).max(6));

    let mut mip1 = downsample_rgb(em_buf, w, h, w1, h1);
    // Apply soft-knee HDR pre-bloom clamp before pyramid blur so intense overlapping emissives keep clean silhouette edges
    for p in &mut mip1 {
        *p = soft_knee_hdr_clamp(*p, bloom_clamp);
    }
    let mut mip2 = downsample_rgb(&mip1, w1, h1, w2, h2);
    // Soft bloom threshold knee on wide halo mips (keeps razor-sharp core edges without milky fog!)
    for p in &mut mip2 {
        let m = p[0].max(p[1]).max(p[2]);
        if m > 1e-4 {
            let k = ((m - 0.16).max(0.0) / m).clamp(0.0, 1.0);
            p[0] *= k; p[1] *= k; p[2] *= k;
        }
    }
    let mut mip3 = downsample_rgb(&mip2, w2, h2, w3, h3);
    let mut mip4 = downsample_rgb(&mip3, w3, h3, w4, h4);

    blur_separable_rgb(&mut mip1, w1, h1, 1);
    blur_separable_rgb(&mut mip2, w2, h2, 2);
    blur_separable_rgb(&mut mip3, w3, h3, 3);
    blur_separable_rgb(&mut mip4, w4, h4, 4);

    let threads = pool_threads();
    let rows_full = (h + threads - 1) / threads;
    let m1_ref = &mip1;
    let m2_ref = &mip2;
    let m3_ref = &mip3;
    let m4_ref = &mip4;
    parallel_for_chunks_mut(hdr, rows_full * w, |bi, h_chunk| {
        let start_y = bi * rows_full;
        let band_h = h_chunk.len() / w;
        let (ih1, iw1) = ((h1 - 1) as f32 / h as f32, (w1 - 1) as f32 / w as f32);
        let (ih2, iw2) = ((h2 - 1) as f32 / h as f32, (w2 - 1) as f32 / w as f32);
        let (ih3, iw3) = ((h3 - 1) as f32 / h as f32, (w3 - 1) as f32 / w as f32);
        let (ih4, iw4) = ((h4 - 1) as f32 / h as f32, (w4 - 1) as f32 / w as f32);
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        for ly in 0..band_h {
            let y = start_y + ly;
            let fy1 = y as f32 * ih1;
            let fy2 = y as f32 * ih2;
            let fy3 = y as f32 * ih3;
            let fy4 = y as f32 * ih4;
            let ny = (y as f32 - cy) / cy.max(1.0);
            let row = ly * w;
            for x in 0..w {
                let fx1 = x as f32 * iw1;
                let fx2 = x as f32 * iw2;
                let fx3 = x as f32 * iw3;
                let fx4 = x as f32 * iw4;
                let b1 = sample_bilinear_rgb(m1_ref, w1, h1, fx1, fy1);
                let b2 = sample_bilinear_rgb(m2_ref, w2, h2, fx2, fy2);
                let b3 = sample_bilinear_rgb(m3_ref, w3, h3, fx3, fy3);
                let b4 = sample_bilinear_rgb(m4_ref, w4, h4, fx4, fy4);
                // Tight crisp core halo + subtle chromatic dispersion on wide halo only (zero out-of-focus haze!)
                let nx = (x as f32 - cx) / cx.max(1.0);
                let ca_r = sample_bilinear_rgb(m2_ref, w2, h2, (fx2 + nx * 0.45).clamp(0.0, (w2 - 1) as f32), (fy2 + ny * 0.45).clamp(0.0, (h2 - 1) as f32))[0];
                let ca_b = sample_bilinear_rgb(m2_ref, w2, h2, (fx2 - nx * 0.45).clamp(0.0, (w2 - 1) as f32), (fy2 - ny * 0.45).clamp(0.0, (h2 - 1) as f32))[2];
                let p = &mut h_chunk[row + x];
                p[0] += b1[0] * 0.27 + (b2[0] * 0.80 + ca_r * 0.20) * 0.19 + b3[0] * 0.11 + b4[0] * 0.06;
                p[1] += b1[1] * 0.27 + b2[1] * 0.19 + b3[1] * 0.11 + b4[1] * 0.06;
                p[2] += b1[2] * 0.27 + (b2[2] * 0.80 + ca_b * 0.20) * 0.19 + b3[2] * 0.11 + b4[2] * 0.06;
            }
        }
    });
}

/// Fast depth-aware CoC Bokeh preview pass for the GGX rasterizer when `camera.dof > 0.002`.
pub(super) fn apply_dof_preview(
    hdr: &mut [[f32; 3]],
    depth: &[f32],
    w: usize,
    h: usize,
    focus_dist: f32,
    dof_aperture: f32,
    z_near: f32,
    z_far: f32,
) {
    if dof_aperture <= 0.002 || w < 16 || h < 16 {
        return;
    }
    let src = hdr.to_vec();
    let max_rad = (w.min(h) as f32 * 0.022).clamp(4.0, 26.0);
    let scale_k = (w.min(h) as f32 * 0.042) * dof_aperture;
    let taps: [(f32, f32); 12] = [
        (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0),
        (0.707, 0.707), (-0.707, 0.707), (0.707, -0.707), (-0.707, -0.707),
        (0.45, 0.18), (-0.45, -0.18), (-0.18, 0.45), (0.18, -0.45),
    ];
    let lin_z = |ndc_z: f32| -> f32 {
        if !ndc_z.is_finite() || ndc_z >= 0.9999 {
            return z_far;
        }
        let zn = ndc_z.clamp(0.0, 0.9999);
        (2.0 * z_near * z_far) / (z_far + z_near - (zn * 2.0 - 1.0) * (z_far - z_near))
    };
    let threads = pool_threads();
    let rows_full = (h + threads - 1) / threads;
    let src_ref = &src;
    parallel_for_chunks_mut(hdr, rows_full * w, |bi, chunk| {
        let start_y = bi * rows_full;
        let band_h = chunk.len() / w;
        for ly in 0..band_h {
            let y = start_y + ly;
            let row = ly * w;
            for x in 0..w {
                let ci = y * w + x;
                let zc = lin_z(depth[ci]);
                let coc = (((zc - focus_dist).abs() / zc.max(0.25)) * scale_k).clamp(0.0, max_rad);
                if coc < 0.75 {
                    continue;
                }
                let mut sum = src_ref[ci];
                let mut wsum = 1.0f32;
                for &(tx, ty) in &taps {
                    let sx = (x as f32 + tx * coc).round().clamp(0.0, (w - 1) as f32) as usize;
                    let sy = (y as f32 + ty * coc).round().clamp(0.0, (h - 1) as f32) as usize;
                    let si = sy * w + sx;
                    let zs = lin_z(depth[si]);
                    // Prevent background bleed onto sharp foreground/in-focus edges
                    let scoc = (((zs - focus_dist).abs() / zs.max(0.25)) * scale_k).clamp(0.0, max_rad);
                    let wt = if zs < zc - 0.15 { (scoc / coc.max(0.5)).clamp(0.0, 1.0) } else { 1.0 };
                    let sc = src_ref[si];
                    sum[0] += sc[0] * wt;
                    sum[1] += sc[1] * wt;
                    sum[2] += sc[2] * wt;
                    wsum += wt;
                }
                let inv = 1.0 / wsum;
                chunk[row + x] = [sum[0] * inv, sum[1] * inv, sum[2] * inv];
            }
        }
    });
}

/// Volumetric atmospheric light scattering / god-ray glow around active point/VFX lights when fog is enabled
pub(super) fn apply_volumetric_light_glow(
    hdr: &mut [[f32; 3]],
    depth: &[f32],
    w: usize,
    h: usize,
    screen_lights: &[(f32, f32, f32, [f32; 3], f32)], // (sx, sy, sz, col, strength)
    fog_density: f32,
) {
    if screen_lights.is_empty() || fog_density <= 0.002 {
        return;
    }
    let threads = pool_threads();
    let rows_full = (h + threads - 1) / threads;
    let wf = w as f32;
    let hf = h as f32;
    let rad_norm = (wf.min(hf) * 0.32).max(24.0);
    let inv_rad = 1.0 / rad_norm;
    let dens = (fog_density * 5.0).clamp(0.08, 1.0);
    let mut bands: Vec<(&mut [[f32; 3]], &[f32])> = hdr
        .chunks_mut(rows_full * w)
        .zip(depth.chunks(rows_full * w))
        .collect();
    parallel_for_chunks_mut(&mut bands, 1, |bi, slot| {
        let (h_chunk, z_chunk) = &mut slot[0];
        let start_y = bi * rows_full;
        let band_h = h_chunk.len() / w;
        for ly in 0..band_h {
            let y = (start_y + ly) as f32 + 0.5;
            let row = ly * w;
            for x in 0..w {
                let xf = x as f32 + 0.5;
                let lidx = row + x;
                let zbuf = z_chunk[lidx];
                let mut add = [0.0f32; 3];
                for &(lx, ly_s, lz, lcol, lstr) in screen_lights {
                    let dx = (xf - lx) * inv_rad;
                    let dy = (y - ly_s) * inv_rad;
                    let d2 = dx * dx + dy * dy;
                    if d2 >= 2.2 { continue; }
                    // Smooth windowed radial falloff (zero circular cutoff banding in dark void!)
                    let win = (1.0 - d2 * (1.0 / 2.2)).max(0.0);
                    let occ = if zbuf < lz { 0.35 } else { 1.0 };
                    let g = (1.0 / (1.0 + d2 * 10.0)) * win * win * lstr * dens * occ;
                    add[0] += lcol[0] * g;
                    add[1] += lcol[1] * g;
                    add[2] += lcol[2] * g;
                }
                h_chunk[lidx][0] += add[0];
                h_chunk[lidx][1] += add[1];
                h_chunk[lidx][2] += add[2];
            }
        }
    });
}

