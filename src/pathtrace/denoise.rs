use std::thread;
use crate::math::Vec3;

// Reuses `hdr` as ping-pong buffer (halves denoiser RAM!) and parallelizes demod/remod.
pub(super) fn denoise_atrous_demod(
    hdr: &mut [[f32; 3]],
    guide_alb: &[[f32; 3]],
    guide_n: &[Vec3],
    guide_z: &[f32],
    w: usize,
    h: usize,
) {
    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 24);
    let rows_per_band = (h + threads - 1) / threads;

    // Parallel in-place demodulate into `hdr` (ping-pong buffer A)
    thread::scope(|scope| {
        for ((hc, ac), zc) in hdr
            .chunks_mut(rows_per_band * w)
            .zip(guide_alb.chunks(rows_per_band * w))
            .zip(guide_z.chunks(rows_per_band * w))
        {
            scope.spawn(move || {
                for i in 0..hc.len() {
                    if zc[i].is_finite() {
                        let a = ac[i];
                        hc[i] = [hc[i][0] / a[0].max(0.22), hc[i][1] / a[1].max(0.22), hc[i][2] / a[2].max(0.22)];
                    }
                }
            });
        }
    });

    let mut scratch = vec![[0.0f32; 3]; w * h];
    let k_w = [1.0f32 / 16.0, 1.0 / 4.0, 3.0 / 8.0, 1.0 / 4.0, 1.0 / 16.0];

    for step_idx in 0..3 {
        let step = 1i32 << step_idx;
        let (src, dst): (&[[f32; 3]], &mut [[f32; 3]]) = if step_idx % 2 == 0 {
            (&*hdr, &mut scratch)
        } else {
            (&scratch, hdr)
        };

        thread::scope(|scope| {
            let mut y0 = 0usize;
            for chunk in dst.chunks_mut(rows_per_band * w) {
                let start_y = y0;
                let band_h = chunk.len() / w;
                y0 += band_h;
                scope.spawn(move || {
                    for ly in 0..band_h {
                        let y = start_y + ly;
                        for x in 0..w {
                            let ci = y * w + x;
                            let nc = guide_n[ci];
                            let zc = guide_z[ci];
                            let cc = src[ci];
                            if !zc.is_finite() {
                                chunk[ly * w + x] = cc;
                                continue;
                            }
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
                                        sum[0] += cc[0] * wt; sum[1] += cc[1] * wt; sum[2] += cc[2] * wt;
                                        wsum += wt;
                                        continue;
                                    }
                                    let zs = guide_z[si];
                                    if !zs.is_finite() { continue; }
                                    let dz = (zc - zs) * inv_zc;
                                    let wz = 1.0 / (1.0 + dz * dz * 140.0);
                                    let d_n = nc.dot(guide_n[si]).max(0.0);
                                    let d2 = d_n * d_n;
                                    let d4 = d2 * d2;
                                    let d8 = d4 * d4;
                                    let wn = d8 * d8;
                                    let sc = src[si];
                                    let dc = (cc[0] - sc[0]).abs() + (cc[1] - sc[1]).abs() + (cc[2] - sc[2]).abs();
                                    let wc = 1.0 / (1.0 + dc * dc * 0.16);
                                    let wt = k_w[(kx + 2) as usize] * wy * wz * wn * wc;
                                    sum[0] += sc[0] * wt; sum[1] += sc[1] * wt; sum[2] += sc[2] * wt;
                                    wsum += wt;
                                }
                            }
                            chunk[ly * w + x] = if wsum > 1e-6 {
                                let inv_w = 1.0 / wsum;
                                [sum[0] * inv_w, sum[1] * inv_w, sum[2] * inv_w]
                            } else { cc };
                        }
                    }
                });
            }
        });
    }

    // After 3 passes (0: hdr->scratch, 1: scratch->hdr, 2: hdr->scratch), final denoised result is in `scratch`
    thread::scope(|scope| {
        for (((hc, sc), ac), zc) in hdr
            .chunks_mut(rows_per_band * w)
            .zip(scratch.chunks(rows_per_band * w))
            .zip(guide_alb.chunks(rows_per_band * w))
            .zip(guide_z.chunks(rows_per_band * w))
        {
            scope.spawn(move || {
                for i in 0..hc.len() {
                    if zc[i].is_finite() {
                        let a = ac[i];
                        hc[i] = [sc[i][0] * a[0].max(0.22), sc[i][1] * a[1].max(0.22), sc[i][2] * a[2].max(0.22)];
                    } else {
                        hc[i] = sc[i];
                    }
                }
            });
        }
    });
}

