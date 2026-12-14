// Blender-Compositor-Grade Post-FX Pass (0 external deps, pure-Rust parallel HDR):
// - Anamorphic Horizontal Glare Streaks (long cinema lens flares off hot VFX peaks)
// - 4-Point Diagonal/Cross Star Glare
// - Radial Impact Zoom-Blur (centered at arbitrary screen UV for anime/combat impact punch)
// - Radial Lens Chromatic Aberration (R/G/B edge dispersion)
// - Controllable Vignette, Vibrance/Saturation & Contrast Grading

use crate::math::{clamp01, lerp_f32};
use crate::pool::{parallel_for_chunks_mut, pool_threads};
use crate::scene::PostFxDef;

#[inline]
fn sample_bilinear(buf: &[[f32; 3]], w: usize, h: usize, fx: f32, fy: f32) -> [f32; 3] {
    let x = fx.clamp(0.0, (w - 1) as f32);
    let y = fy.clamp(0.0, (h - 1) as f32);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let c00 = buf[y0 * w + x0];
    let c10 = buf[y0 * w + x1];
    let c01 = buf[y1 * w + x0];
    let c11 = buf[y1 * w + x1];
    [
        lerp_f32(lerp_f32(c00[0], c10[0], tx), lerp_f32(c01[0], c11[0], tx), ty),
        lerp_f32(lerp_f32(c00[1], c10[1], tx), lerp_f32(c01[1], c11[1], tx), ty),
        lerp_f32(lerp_f32(c00[2], c10[2], tx), lerp_f32(c01[2], c11[2], tx), ty),
    ]
}

/// Downsample bright HDR highlights above `thresh` with soft-knee `bloom_clamp` for clean glare streaks.
fn extract_glare_quarter(
    hdr: &[[f32; 3]],
    em_buf: &[[f32; 3]],
    w: usize,
    h: usize,
    thresh: f32,
    bloom_clamp: f32,
) -> (Vec<[f32; 3]>, usize, usize) {
    let qw = (w / 4).max(16);
    let qh = (h / 4).max(16);
    let mut dst = vec![[0.0f32; 3]; qw * qh];
    let threads = pool_threads().clamp(1, 16);
    let rows_per = (qh + threads - 1) / threads;
    parallel_for_chunks_mut(&mut dst, rows_per * qw, |bi, chunk| {
        let start_y = bi * rows_per;
        let band_h = chunk.len() / qw;
        for ly in 0..band_h {
            let qy = start_y + ly;
            let sy0 = qy * h / qh;
            let sy1 = ((qy + 1) * h / qh).min(h).max(sy0 + 1);
            let row = ly * qw;
            for qx in 0..qw {
                let sx0 = qx * w / qw;
                let sx1 = ((qx + 1) * w / qw).min(w).max(sx0 + 1);
                let mut acc = [0.0f32; 3];
                let mut n = 0.0f32;
                for sy in sy0..sy1 {
                    let srow = sy * w;
                    for sx in sx0..sx1 {
                        let p = hdr[srow + sx];
                        let e = em_buf[srow + sx];
                        let r = p[0].max(e[0] * 1.15);
                        let g = p[1].max(e[1] * 1.15);
                        let b = p[2].max(e[2] * 1.15);
                        let peak = r.max(g).max(b);
                        if peak > thresh {
                            // Soft-knee HDR clamp + chroma-preserve so anamorphic streaks stay cleanly around edges without whiteout!
                            let raw_ex = peak - thresh;
                            let cap = bloom_clamp.clamp(0.2, 8.0);
                            let soft_ex = (raw_ex * cap) / (raw_ex + cap);
                            let scale = soft_ex / peak.max(1e-4);
                            let min_c = r.min(g).min(b);
                            acc[0] += (r - min_c * 0.25).max(0.0) * scale;
                            acc[1] += (g - min_c * 0.25).max(0.0) * scale;
                            acc[2] += (b - min_c * 0.25).max(0.0) * scale;
                        }
                        n += 1.0;
                    }
                }
                if n > 0.0 {
                    let inv = 1.0 / n;
                    chunk[row + qx] = [acc[0] * inv, acc[1] * inv, acc[2] * inv];
                }
            }
        }
    });
    (dst, qw, qh)
}

/// Multi-pass Kawase directional streak sweep (Blender Compositor Glare -> Streaks algorithm).
fn directional_streak_pass(src: &[[f32; 3]], w: usize, h: usize, dx: f32, dy: f32, decay: f32, passes: usize) -> Vec<[f32; 3]> {
    let mut cur = src.to_vec();
    let mut nxt = vec![[0.0f32; 3]; w * h];
    for p in 0..passes {
        let step = (1usize << p) as f32;
        let w1 = decay.powf(step);
        let w2 = decay.powf(step * 2.0);
        let w3 = decay.powf(step * 3.0);
        let norm = 1.0 / (1.0 + 2.0 * (w1 + w2 + w3));
        let cur_ref: &[[f32; 3]] = &cur;
        let threads = if w * h >= 4096 { pool_threads().clamp(1, 16) } else { 1 };
        let rows_per = (h + threads - 1) / threads;
        parallel_for_chunks_mut(&mut nxt, rows_per * w, |bi, chunk| {
            let start_y = bi * rows_per;
            let band_h = chunk.len() / w;
            for ly in 0..band_h {
                let y = (start_y + ly) as f32;
                let row = ly * w;
                for x in 0..w {
                    let xf = x as f32;
                    let c0 = cur_ref[(start_y + ly) * w + x];
                    let p1 = sample_bilinear(cur_ref, w, h, xf + dx * step, y + dy * step);
                    let m1 = sample_bilinear(cur_ref, w, h, xf - dx * step, y - dy * step);
                    let p2 = sample_bilinear(cur_ref, w, h, xf + dx * step * 2.0, y + dy * step * 2.0);
                    let m2 = sample_bilinear(cur_ref, w, h, xf - dx * step * 2.0, y - dy * step * 2.0);
                    let p3 = sample_bilinear(cur_ref, w, h, xf + dx * step * 3.0, y + dy * step * 3.0);
                    let m3 = sample_bilinear(cur_ref, w, h, xf - dx * step * 3.0, y - dy * step * 3.0);
                    chunk[row + x] = [
                        (c0[0] + (p1[0] + m1[0]) * w1 + (p2[0] + m2[0]) * w2 + (p3[0] + m3[0]) * w3) * norm,
                        (c0[1] + (p1[1] + m1[1]) * w1 + (p2[1] + m2[1]) * w2 + (p3[1] + m3[1]) * w3) * norm,
                        (c0[2] + (p1[2] + m1[2]) * w1 + (p2[2] + m2[2]) * w2 + (p3[2] + m3[2]) * w3) * norm,
                    ];
                }
            }
        });
        std::mem::swap(&mut cur, &mut nxt);
    }
    cur
}

/// Applies Blender-grade Compositor Post-FX in HDR space before tonemapping.
/// Completely skipped (0 overhead) when `post.is_inactive()`.
pub(crate) fn apply_cinematic_post_fx(
    hdr: &mut [[f32; 3]],
    em_buf: &[[f32; 3]],
    w: usize,
    h: usize,
    post: &PostFxDef,
) {
    if post.is_inactive() || w < 16 || h < 16 {
        return;
    }

    // 1. Anamorphic Horizontal Streaks & 4-Point Star Glare (quarter-res Kawase streak sweeps)
    let want_streaks = post.glare_streaks > 0.005;
    let want_star = post.glare_star > 0.005;
    if want_streaks || want_star {
        let (bright, qw, qh) = extract_glare_quarter(
            hdr,
            em_buf,
            w,
            h,
            post.glare_thresh.clamp(0.15, 4.0),
            post.bloom_clamp,
        );
        let has_bright = bright.iter().any(|p| p[0] > 0.002 || p[1] > 0.002 || p[2] > 0.002);
        if has_bright {
            let falloff = post.streaks_falloff.clamp(0.25, 4.0);
            let mut glare = vec![[0.0f32; 3]; qw * qh];
            if want_streaks {
                // Exponential decay controlled by `streaks_falloff` so glow wraps softly without rigid full-width bars!
                let streak_decay = (0.86f32).powf(falloff).clamp(0.45, 0.95);
                let s_h = directional_streak_pass(&bright, qw, qh, 1.15, 0.0, streak_decay, 4);
                let k = post.glare_streaks.clamp(0.0, 3.0) * 0.72;
                let cap = post.bloom_clamp.clamp(0.2, 8.0);
                for i in 0..glare.len() {
                    let g0 = s_h[i][0] * k * 0.95;
                    let g1 = s_h[i][1] * k * 0.98;
                    let g2 = s_h[i][2] * k * 1.08;
                    let pk = g0.max(g1).max(g2);
                    let sc = if pk > cap { cap / pk } else { 1.0 };
                    glare[i][0] += g0 * sc;
                    glare[i][1] += g1 * sc;
                    glare[i][2] += g2 * sc;
                }
            }
            if want_star {
                let star_decay = (0.84f32).powf(falloff).clamp(0.42, 0.92);
                let d1 = directional_streak_pass(&bright, qw, qh, 0.82, 0.82, star_decay, 3);
                let d2 = directional_streak_pass(&bright, qw, qh, 0.82, -0.82, star_decay, 3);
                let k = post.glare_star.clamp(0.0, 3.0) * 0.50;
                for i in 0..glare.len() {
                    glare[i][0] += (d1[i][0] + d2[i][0]) * k;
                    glare[i][1] += (d1[i][1] + d2[i][1]) * k;
                    glare[i][2] += (d1[i][2] + d2[i][2]) * k;
                }
            }
            let threads = pool_threads().clamp(1, 16);
            let rows_per = (h + threads - 1) / threads;
            let glare_ref = &glare;
            parallel_for_chunks_mut(hdr, rows_per * w, |bi, chunk| {
                let start_y = bi * rows_per;
                let band_h = chunk.len() / w;
                let sx_k = (qw - 1) as f32 / w as f32;
                let sy_k = (qh - 1) as f32 / h as f32;
                for ly in 0..band_h {
                    let fy = (start_y + ly) as f32 * sy_k;
                    let row = ly * w;
                    for x in 0..w {
                        let g = sample_bilinear(glare_ref, qw, qh, x as f32 * sx_k, fy);
                        let p = &mut chunk[row + x];
                        p[0] += g[0];
                        p[1] += g[1];
                        p[2] += g[2];
                    }
                }
            });
        }
    }

    // 2. Radial Impact Zoom-Blur + Radial Lens Chromatic Aberration (single fused copy pass!)
    let want_rblur = post.radial_blur > 0.005;
    let want_chroma = post.chroma > 0.005;
    if want_rblur || want_chroma {
        let src = hdr.to_vec();
        let src_ref = &src;
        let cx = post.blur_center[0].clamp(0.0, 1.0) * w as f32;
        let cy = post.blur_center[1].clamp(0.0, 1.0) * h as f32;
        let rb_amt = post.radial_blur.clamp(0.0, 1.0) * 0.14;
        let ca_px = post.chroma.clamp(0.0, 2.0) * (w as f32 * 0.0065);
        let threads = pool_threads().clamp(1, 16);
        let rows_per = (h + threads - 1) / threads;
        parallel_for_chunks_mut(hdr, rows_per * w, |bi, chunk| {
            let start_y = bi * rows_per;
            let band_h = chunk.len() / w;
            let inv_hx = 1.0 / (w as f32 * 0.5).max(1.0);
            let inv_hy = 1.0 / (h as f32 * 0.5).max(1.0);
            for ly in 0..band_h {
                let yf = (start_y + ly) as f32;
                let dy = yf - cy;
                let ny = (yf - h as f32 * 0.5) * inv_hy;
                let row = ly * w;
                for x in 0..w {
                    let xf = x as f32;
                    let dx = xf - cx;
                    let nx = (xf - w as f32 * 0.5) * inv_hx;
                    let mut col = if want_rblur {
                        let dist_norm = ((dx * inv_hx).hypot(dy * inv_hy)).clamp(0.0, 1.5);
                        let step_k = rb_amt * dist_norm * dist_norm;
                        if step_k > 0.0015 {
                            let mut acc = [0.0f32; 3];
                            const TAPS: usize = 7;
                            for k in 0..TAPS {
                                let frac = (k as f32 / (TAPS - 1) as f32) * step_k;
                                let s = sample_bilinear(src_ref, w, h, xf - dx * frac, yf - dy * frac);
                                acc[0] += s[0];
                                acc[1] += s[1];
                                acc[2] += s[2];
                            }
                            let inv = 1.0 / TAPS as f32;
                            [acc[0] * inv, acc[1] * inv, acc[2] * inv]
                        } else {
                            src_ref[(start_y + ly) * w + x]
                        }
                    } else {
                        src_ref[(start_y + ly) * w + x]
                    };
                    if want_chroma {
                        // Edge-weighted radial chromatic aberration with HDR highlight guard (eliminates neon-green halos around bright white wings!)
                        let r2 = (nx * nx + ny * ny).min(2.0);
                        let edge_w = ((r2 - 0.14) / 0.86).clamp(0.0, 1.0);
                        if edge_w > 0.005 {
                            let ox = nx * ca_px * edge_w;
                            let oy = ny * ca_px * edge_w;
                            let r_s = sample_bilinear(src_ref, w, h, xf + ox, yf + oy)[0];
                            let b_s = sample_bilinear(src_ref, w, h, xf - ox, yf - oy)[2];
                            // Guard against bright-white peak separating G from R/B -> green fringe
                            let g_cur = col[1];
                            let peak_diff = (g_cur - r_s.min(b_s)).max(0.0);
                            let safe_blend = (0.58 * edge_w / (1.0 + peak_diff * 0.85)).clamp(0.0, 0.58);
                            col[0] = lerp_f32(col[0], r_s.min(g_cur * 1.45 + 0.35), safe_blend);
                            col[2] = lerp_f32(col[2], b_s.min(g_cur * 1.45 + 0.35), safe_blend);
                        }
                    }
                    chunk[row + x] = col;
                }
            }
        });
    }

    // 3. Controllable Vignette, Saturation & Contrast Grading
    let want_vig = post.vignette > 0.005;
    let want_sat = (post.saturation - 1.0).abs() > 0.01;
    let want_con = (post.contrast - 1.0).abs() > 0.01;
    if want_vig || want_sat || want_con {
        let vig_k = post.vignette.clamp(0.0, 1.0) * 0.55;
        let sat = post.saturation.clamp(0.0, 2.0);
        let con = post.contrast.clamp(0.5, 1.8);
        let threads = pool_threads().clamp(1, 16);
        let rows_per = (h + threads - 1) / threads;
        parallel_for_chunks_mut(hdr, rows_per * w, |bi, chunk| {
            let start_y = bi * rows_per;
            let band_h = chunk.len() / w;
            let inv_w = 2.0 / w as f32;
            let inv_h = 2.0 / h as f32;
            for ly in 0..band_h {
                let ny = (start_y + ly) as f32 * inv_h - 1.0;
                let ny2 = ny * ny;
                let row = ly * w;
                for x in 0..w {
                    let nx = x as f32 * inv_w - 1.0;
                    let p = &mut chunk[row + x];
                    if want_vig {
                        let v = clamp01(1.0 - (nx * nx + ny2) * vig_k);
                        p[0] *= v; p[1] *= v; p[2] *= v;
                    }
                    if want_sat {
                        let lum = p[0] * 0.2126 + p[1] * 0.7152 + p[2] * 0.0722;
                        p[0] = (lum + (p[0] - lum) * sat).max(0.0);
                        p[1] = (lum + (p[1] - lum) * sat).max(0.0);
                        p[2] = (lum + (p[2] - lum) * sat).max(0.0);
                    }
                    if want_con {
                        // Gentle HDR-safe filmic pivot contrast around 0.18 middle gray
                        let piv = 0.18f32;
                        for ch in p.iter_mut() {
                            if *ch > 1e-5 {
                                *ch = piv * (*ch / piv).powf(con);
                            }
                        }
                    }
                }
            }
        });
    }
}
