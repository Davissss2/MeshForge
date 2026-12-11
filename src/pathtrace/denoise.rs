use crate::math::Vec3;
use crate::pool::{parallel_for_chunks_mut, pool_threads};

/// Pack linear RGB albedo (sqrt-encoded for dark precision) + roughness into compact 4 B/px.
#[inline(always)]
pub(super) fn pack_guide_alb(alb: [f32; 3], rough: f32) -> [u8; 4] {
    [
        (alb[0].clamp(0.0, 1.0).sqrt() * 255.0 + 0.5) as u8,
        (alb[1].clamp(0.0, 1.0).sqrt() * 255.0 + 0.5) as u8,
        (alb[2].clamp(0.0, 1.0).sqrt() * 255.0 + 0.5) as u8,
        (rough.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
    ]
}

#[inline(always)]
fn unpack_guide_alb(p: [u8; 4]) -> [f32; 3] {
    const INV255: f32 = 1.0 / 255.0;
    let r = p[0] as f32 * INV255;
    let g = p[1] as f32 * INV255;
    let b = p[2] as f32 * INV255;
    [r * r, g * g, b * b]
}

/// Pack unit normal (quantized to `[-127..127]`) + effective surface roughness (`[0..127]`) into 4 B/px.
#[inline(always)]
pub(super) fn pack_guide_n(n: Vec3, rough: f32) -> [i8; 4] {
    [
        (n.x.clamp(-1.0, 1.0) * 127.0).round() as i8,
        (n.y.clamp(-1.0, 1.0) * 127.0).round() as i8,
        (n.z.clamp(-1.0, 1.0) * 127.0).round() as i8,
        (rough.clamp(0.0, 1.0) * 127.0).round() as i8,
    ]
}

#[inline(always)]
fn dot_packed_n(a: [i8; 4], b: [i8; 4]) -> f32 {
    const INV_127_SQ: f32 = 1.0 / (127.0 * 127.0);
    let d = (a[0] as i32 * b[0] as i32
        + a[1] as i32 * b[1] as i32
        + a[2] as i32 * b[2] as i32) as f32;
    (d * INV_127_SQ).clamp(0.0, 1.0)
}

// Reuses `hdr` as ping-pong buffer with compact 4 B/px guide_alb & guide_n (~40% lower PT RAM!)
// and roughness-modulated color edge stopping so glossy/mirror reflections stay razor sharp.
pub(super) fn denoise_atrous_demod(
    hdr: &mut [[f32; 3]],
    guide_alb: &[[u8; 4]],
    guide_n: &[[i8; 4]],
    guide_z: &[f32],
    coc_buf: Option<&[f32]>,
    w: usize,
    h: usize,
) {
    let threads = pool_threads();
    let rows_per_band = (h + threads - 1) / threads;

    // Parallel in-place demodulate into `hdr` (ping-pong buffer A); skip demod on out-of-focus bokeh!
    {
        let mut bands: Vec<(usize, &mut [[f32; 3]], &[[u8; 4]], &[f32])> = hdr
            .chunks_mut(rows_per_band * w)
            .zip(guide_alb.chunks(rows_per_band * w))
            .zip(guide_z.chunks(rows_per_band * w))
            .enumerate()
            .map(|(bi, ((hc, ac), zc))| (bi * rows_per_band * w, hc, ac, zc))
            .collect();
        parallel_for_chunks_mut(&mut bands, 1, |_, slot| {
            let (base_off, hc, ac, zc) = &mut slot[0];
            let off = *base_off;
            for i in 0..hc.len() {
                if zc[i].is_finite() {
                    let blur_k = coc_buf
                        .map(|cb| ((cb[off + i] - 0.005) / 0.030).clamp(0.0, 1.0))
                        .unwrap_or(0.0);
                    let a = unpack_guide_alb(ac[i]);
                    let d0 = a[0].max(0.10) * (1.0 - blur_k) + blur_k;
                    let d1 = a[1].max(0.10) * (1.0 - blur_k) + blur_k;
                    let d2 = a[2].max(0.10) * (1.0 - blur_k) + blur_k;
                    hc[i] = [hc[i][0] / d0, hc[i][1] / d1, hc[i][2] / d2];
                }
            }
        });
    }

    let mut scratch = vec![[0.0f32; 3]; w * h];
    let k_w = [1.0f32 / 16.0, 1.0 / 4.0, 3.0 / 8.0, 1.0 / 4.0, 1.0 / 16.0];
    const INV127: f32 = 1.0 / 127.0;

    for step_idx in 0..3 {
        let step = 1i32 << step_idx;
        let step_f = step_idx as f32;
        let (src, dst): (&[[f32; 3]], &mut [[f32; 3]]) = if step_idx % 2 == 0 {
            (&*hdr, &mut scratch)
        } else {
            (&scratch, hdr)
        };

        parallel_for_chunks_mut(dst, rows_per_band * w, |bi, chunk| {
            let start_y = bi * rows_per_band;
            let band_h = chunk.len() / w;
            for ly in 0..band_h {
                let y = start_y + ly;
                for x in 0..w {
                    let ci = y * w + x;
                    let zc = guide_z[ci];
                    let cc = src[ci];
                    let coc_c = coc_buf.map(|cb| cb[ci]).unwrap_or(0.0);
                    let blur_k = ((coc_c - 0.005) / 0.030).clamp(0.0, 1.0);
                    if !zc.is_finite() && blur_k < 0.05 {
                        chunk[ly * w + x] = cc;
                        continue;
                    }
                    let nc = guide_n[ci];
                    let ac_c = guide_alb[ci];
                    let rough_c = (nc[3].max(0) as f32) * INV127;
                    let gloss = (1.0 - rough_c).clamp(0.0, 1.0) * (1.0 - blur_k);
                    // Preserve fine speculars, stud chamfers, and brick seams via albedo + normal + color edge stopping!
                    let c_scale = (0.34 + gloss * gloss * 3.40) * (1.0 + step_f * gloss * 1.8) * (1.0 - blur_k * 0.65);
                    let inv_zc = 1.0 / zc.max(0.5);
                    let mut sum = [0.0f32; 3];
                    let mut wsum = 0.0f32;
                    for ky in -2..=2 {
                        let sy = (y as i32 + ky * step).clamp(0, h as i32 - 1) as usize;
                        let wy = k_w[(ky + 2) as usize];
                        let row_s = sy * w;
                        for kx in -2..=2 {
                            let sx = (x as i32 + kx * step).clamp(0, w as i32 - 1) as usize;
                            let si = row_s + sx;
                            if si == ci {
                                let wt = k_w[2] * wy;
                                sum[0] += cc[0] * wt;
                                sum[1] += cc[1] * wt;
                                sum[2] += cc[2] * wt;
                                wsum += wt;
                                continue;
                            }
                            let zs = guide_z[si];
                            let coc_s = coc_buf.map(|cb| cb[si]).unwrap_or(0.0);
                            if !zs.is_finite() && blur_k < 0.05 {
                                continue;
                            }
                            let (wz, wn, wr) = if blur_k > 0.02 {
                                let dcoc = (coc_c - coc_s).abs();
                                let w_coc = 1.0 / (1.0 + dcoc * dcoc * 1400.0);
                                let sharp_w = 1.0 - blur_k;
                                let wz_s = if zc.is_finite() && zs.is_finite() {
                                    let dz = (zc - zs) * inv_zc;
                                    1.0 / (1.0 + dz * dz * 140.0)
                                } else { 0.0 };
                                let ns = guide_n[si];
                                let d_n = dot_packed_n(nc, ns);
                                let d2 = d_n * d_n;
                                let d4 = d2 * d2;
                                let d8 = d4 * d4;
                                let wn_s = d8 * d8;
                                (
                                    wz_s * sharp_w + w_coc * blur_k,
                                    wn_s * sharp_w + blur_k,
                                    1.0,
                                )
                            } else {
                                let dz = (zc - zs) * inv_zc;
                                let wz = 1.0 / (1.0 + dz * dz * 140.0);
                                let ns = guide_n[si];
                                let d_n = dot_packed_n(nc, ns);
                                let d2 = d_n * d_n;
                                let d4 = d2 * d2;
                                let d8 = d4 * d4;
                                let wn = d8 * d8;
                                let rough_s = (ns[3].max(0) as f32) * INV127;
                                let dr = rough_c - rough_s;
                                let wr = 1.0 / (1.0 + dr * dr * 48.0);
                                (wz, wn, wr)
                            };
                            let sc = src[si];
                            let dc =
                                (cc[0] - sc[0]).abs() + (cc[1] - sc[1]).abs() + (cc[2] - sc[2]).abs();
                            let wc = 1.0 / (1.0 + dc * dc * c_scale);
                            // Albedo edge-stopping prevents smearing across brick seams, vertex colors, and textures!
                            let ac_s = guide_alb[si];
                            let da = ((ac_c[0] as i32 - ac_s[0] as i32).abs()
                                + (ac_c[1] as i32 - ac_s[1] as i32).abs()
                                + (ac_c[2] as i32 - ac_s[2] as i32).abs()) as f32 * (1.0 / 255.0);
                            let wa_sharp = 1.0 / (1.0 + da * da * 28.0);
                            let wa = wa_sharp * (1.0 - blur_k) + blur_k;
                            let wt = k_w[(kx + 2) as usize] * wy * wz * wn * wr * wc * wa;
                            sum[0] += sc[0] * wt;
                            sum[1] += sc[1] * wt;
                            sum[2] += sc[2] * wt;
                            wsum += wt;
                        }
                    }
                    chunk[ly * w + x] = if wsum > 1e-6 {
                        let inv_w = 1.0 / wsum;
                        [sum[0] * inv_w, sum[1] * inv_w, sum[2] * inv_w]
                    } else {
                        cc
                    };
                }
            }
        });
    }

    // After 3 passes (0: hdr->scratch, 1: scratch->hdr, 2: hdr->scratch), final denoised result is in `scratch`
    {
        let mut bands: Vec<(usize, &mut [[f32; 3]], &[[f32; 3]], &[[u8; 4]], &[f32])> = hdr
            .chunks_mut(rows_per_band * w)
            .zip(scratch.chunks(rows_per_band * w))
            .zip(guide_alb.chunks(rows_per_band * w))
            .zip(guide_z.chunks(rows_per_band * w))
            .enumerate()
            .map(|(bi, (((hc, sc), ac), zc))| (bi * rows_per_band * w, hc, sc, ac, zc))
            .collect();
        parallel_for_chunks_mut(&mut bands, 1, |_, slot| {
            let (base_off, hc, sc, ac, zc) = &mut slot[0];
            let off = *base_off;
            for i in 0..hc.len() {
                if zc[i].is_finite() {
                    let blur_k = coc_buf
                        .map(|cb| ((cb[off + i] - 0.005) / 0.030).clamp(0.0, 1.0))
                        .unwrap_or(0.0);
                    let a = unpack_guide_alb(ac[i]);
                    let d0 = a[0].max(0.10) * (1.0 - blur_k) + blur_k;
                    let d1 = a[1].max(0.10) * (1.0 - blur_k) + blur_k;
                    let d2 = a[2].max(0.10) * (1.0 - blur_k) + blur_k;
                    hc[i] = [sc[i][0] * d0, sc[i][1] * d1, sc[i][2] * d2];
                } else {
                    hc[i] = sc[i];
                }
            }
        });
    }
}
