// Layer-1 Universal Stylized & Architectural Procedural PBR Patterns
// Every pattern is 100% parametric (custom c1/c2/scale/seed) — zero hardcoded themes.

use std::f32::consts::TAU;

use crate::math::{clamp01, lerp_f32};
use super::noise::*;

/// Overlapping curved cylindrical ceramic roof tiles (`roof_tiles` / `roof_tiles_jp`).
#[inline]
pub(super) fn eval_roof_tiles(u: f32, v: f32, scale: f32, seed: i32) -> (f32, f32, f32) {
    let cols = (scale * 2.0).max(2.0).round();
    let rows = (scale * 1.5).max(2.0).round();
    let rx = u * cols;
    let ry = v * rows;
    let col = rx.floor() as i32;
    let row = ry.floor() as i32;
    let fx = rx.fract();
    let fy = ry.fract();
    // Semicircular barrel tile profile across X + stepped overlap lip shadow along Y
    let arch = (1.0 - (fx * 2.0 - 1.0).powi(2)).max(0.0).sqrt();
    let lip_shadow = smoothstep(0.0, 0.14, fy);
    let tile_var = hash2(col.rem_euclid(cols as i32), row.rem_euclid(rows as i32), seed) * 0.18;
    let fine = fbm(u, v, scale * 6.0, 3, seed + 17) * 0.12;
    let groove = smoothstep(0.05, 0.14, fx) * smoothstep(0.05, 0.14, 1.0 - fx);
    let h = clamp01(arch * 0.72 * groove + fy * 0.24 + fine * 0.08);
    let tv = clamp01(lerp_f32(0.08, 0.35 + arch * 0.45 + tile_var - (1.0 - lip_shadow) * 0.38 + fine, groove));
    let rough = clamp01(0.42 + (1.0 - arch) * 0.28 + (1.0 - lip_shadow) * 0.18 + fine * 0.2);
    (tv, h, rough)
}

/// Framed wooden lattice screen over translucent fibrous paper (`lattice_screen` / `shoji_screen`).
#[inline]
pub(super) fn eval_lattice_screen(u: f32, v: f32, scale: f32, seed: i32) -> (f32, f32, f32) {
    let cols = scale.max(2.0).round();
    let rows = (scale * 1.5).max(3.0).round();
    let fx = (u * cols).fract();
    let fy = (v * rows).fract();
    let bar_x = fx < 0.09 || fx > 0.91;
    let bar_y = fy < 0.08 || fy > 0.92;
    let outer_frame = u < 0.045 || u > 0.955 || v < 0.045 || v > 0.955;
    let is_wood = bar_x || bar_y || outer_frame;
    if is_wood {
        let grain = fbm_xy(u, v, scale * 14.0, scale * 3.0, 3, seed + 11) * 0.22;
        (clamp01(0.82 + grain * 0.18), 0.88, clamp01(0.76 + grain * 0.15))
    } else {
        // Subtle translucent paper fibers + soft inner edge AO near mullions
        let dx = fx.min(1.0 - fx);
        let dy = fy.min(1.0 - fy);
        let edge_ao = smoothstep(0.08, 0.20, dx.min(dy));
        let fiber = fbm(u, v, scale * 10.0, 3, seed + 37) * 0.14;
        let tv = clamp01((1.0 - edge_ao) * 0.22 + fiber);
        (tv, clamp01(0.32 + fiber * 0.2), clamp01(0.86 + fiber * 0.1))
    }
}

/// Woven rush mat with cloth border strips (`woven_mat` / `tatami`).
#[inline]
pub(super) fn eval_woven_mat(u: f32, v: f32, scale: f32, seed: i32) -> (f32, f32, f32) {
    let cols = (scale * 0.5).max(1.0).round();
    let rows = scale.max(2.0).round();
    let fx = (u * cols).fract();
    let fy = (v * rows).fract();
    let is_border = fx < 0.06 || fx > 0.94;
    let fine = fbm(u, v, scale * 8.0, 2, seed + 23) * 0.12;
    if is_border {
        let seam = (fy * 18.0 * TAU).sin().abs() * 0.08;
        (clamp01(0.88 + seam), 0.62, 0.88)
    } else {
        let reed = (fy * 36.0 * TAU).sin() * 0.5 + 0.5;
        let cross = ((fx * 8.0).fract() - 0.5).abs() * 2.0;
        let weave = clamp01(reed * 0.65 + (1.0 - cross) * 0.25 + fine);
        (clamp01(0.18 + weave * 0.42), clamp01(0.45 + reed * 0.25), clamp01(0.78 + (1.0 - reed) * 0.14))
    }
}

/// Irregular dressed masonry ashlar stone blocks (`ashlar_stone` / `stone_ashlar`).
#[inline]
pub(super) fn eval_ashlar_stone(u: f32, v: f32, scale: f32, seed: i32) -> (f32, f32, f32) {
    let w_u = u + (fbm(u, v, scale * 1.5, 2, seed + 5) - 0.5) * 0.035;
    let w_v = v + (fbm(u + 0.3, v + 0.1, scale * 1.5, 2, seed + 19) - 0.5) * 0.035;
    let rows = (scale * 1.5).max(2.0).round();
    let ry = w_v * rows;
    let row = ry.floor() as i32;
    let row_h = hash2(0, row.rem_euclid(rows as i32), seed + 3);
    let cols = (scale * (0.85 + row_h * 0.55)).max(2.0).round();
    let rx = w_u * cols + hash2(1, row.rem_euclid(rows as i32), seed + 9) * 0.85;
    let col = rx.floor() as i32;
    let fx = rx.fract();
    let fy = ry.fract();
    let bx = smoothstep(0.025, 0.09, fx) * smoothstep(0.025, 0.09, 1.0 - fx);
    let by = smoothstep(0.035, 0.11, fy) * smoothstep(0.035, 0.11, 1.0 - fy);
    let mask = bx * by;
    let block_tone = hash2(col.rem_euclid(cols as i32), row.rem_euclid(rows as i32), seed + 41);
    let grain = fbm(u, v, scale * 8.0, 4, seed + 71);
    let chisel = ridged_fbm_xy(u, v, scale * 14.0, scale * 14.0, 3, seed + 109);
    // Dark recessed mortar crevices (low t -> c1 dark) vs varied chiseled stone blocks (high t -> c2 light)
    let block_t = clamp01(0.32 + block_tone * 0.36 + grain * 0.24 + chisel * 0.10);
    let tv = lerp_f32(0.05 + grain * 0.08, block_t, mask);
    let h = lerp_f32(0.04 + grain * 0.06, clamp01(0.56 + grain * 0.22 + chisel * 0.14 + block_tone * 0.08), mask);
    let rough = lerp_f32(0.97, clamp01(0.68 + grain * 0.22 - chisel * 0.08), mask);
    (tv, h, rough)
}

/// Smooth satiny bark with characteristic horizontal lenticels (`bark_striated` / `bark_cherry`).
#[inline]
pub(super) fn eval_bark_striated(u: f32, v: f32, scale: f32, seed: i32) -> (f32, f32, f32) {
    let warp = (fbm(u, v, scale * 2.0, 2, seed + 3) - 0.5) * 0.03;
    let bands = ridged_fbm_xy(u, v + warp, (scale * 2.0).max(2.0), scale * 22.0, 4, seed + 13);
    let lenticel = smoothstep(0.58, 0.84, bands);
    let grain = fbm_xy(u, v, scale * 6.0, scale * 16.0, 3, seed + 47);
    let tv = clamp01(grain * 0.45 + lenticel * 0.55);
    let h = clamp01(0.48 + grain * 0.18 + lenticel * 0.34);
    let rough = clamp01(0.66 + lenticel * 0.26 + grain * 0.08);
    (tv, h, rough)
}

/// Layered wave-forged Damascus steel + undulating quench temper line (`forged_steel` / `damascus_steel`).
#[inline]
pub(super) fn eval_forged_steel(u: f32, v: f32, scale: f32, seed: i32) -> (f32, f32, f32) {
    let fold_warp = fbm_xy(u, v, scale * 2.5, scale * 6.0, 4, seed + 7);
    let layers = ((u * scale * 12.0 + fold_warp * 6.5).sin() * 0.5 + 0.5).powf(0.85);
    // Undulating hamon quench wave along the lower blade edge (u around 0.22..0.38)
    let hamon_line = 0.28 + 0.07 * (v * scale * 3.5 * TAU).sin() + 0.03 * (v * scale * 8.0 * TAU).cos();
    let hamon = smoothstep(hamon_line - 0.06, hamon_line + 0.04, u);
    let edge_bright = 1.0 - hamon;
    let tv = clamp01(lerp_f32(0.06 + layers * 0.18, 0.35 + layers * 0.52, hamon));
    let h = clamp01(0.46 + layers * 0.18 + edge_bright * 0.16);
    let rough = clamp01(lerp_f32(0.10, 0.26 + layers * 0.12, hamon));
    (tv, h, rough)
}

/// Braided diamond-fold cord grip wrap (`diamond_wrap` / `tsuka_ito`).
#[inline]
pub(super) fn eval_diamond_wrap(u: f32, v: f32, scale: f32, seed: i32) -> (f32, f32, f32) {
    let sx = (u * scale * 2.0).fract() - 0.5;
    let sy = (v * scale * 3.0).fract() - 0.5;
    // Manhattan diamond distance: center exposes recessed underlay (rayskin/metal), borders are braided cord
    let d_diamond = sx.abs() + sy.abs();
    let is_wrap = d_diamond >= 0.32;
    let edge = smoothstep(0.28, 0.36, d_diamond);
    let cord_weave = ((sx * 18.0 + sy * 18.0).sin() * 0.5 + 0.5) * 0.22;
    let underlay_pebble = tile_noise(u, v, scale * 28.0, seed + 61);
    let tv = lerp_f32(0.82 + underlay_pebble * 0.16, clamp01(0.14 + cord_weave), edge);
    let h = lerp_f32(0.22 + underlay_pebble * 0.16, clamp01(0.72 + cord_weave * 0.25 + if is_wrap { 0.08 } else { 0.0 }), edge);
    let rough = lerp_f32(0.55, 0.86, edge);
    (tv, h, rough)
}
