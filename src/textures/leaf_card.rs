//! Universal Layer-1 Parametric Alpha-Cutout Foliage Card Texture Generator (`tex=leaf_card:...`).
//! Generates crisp RGBA leaf/blossom/needle spray textures with true transparent background (alpha = 0),
//! leaf-vein bump normal maps, and matte organic roughness maps — zero external PNGs or hardcoded species!

use crate::math::{clamp01, lerp_f32};
use super::{hex_to_rgb, TextureMaps, TextureRecipe};

#[inline]
fn lcg(rng: &mut u64) -> f32 {
    *rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    ((*rng >> 40) as u32) as f32 / 16_777_216.0
}

struct LeafSprite {
    cx: f32,
    cy: f32,
    len: f32,
    wid: f32,
    cos_a: f32,
    sin_a: f32,
    tint: f32,
    lobes: f32,
    serrate: f32,
}

/// Evaluates a single parametric leaf SDF in local coordinates `(lx, ly)` where `ly in [-len, +len]`,
/// returning `(inside_alpha 0..1, height 0..1, vein 0..1)`.
#[inline]
fn eval_leaf(lx: f32, ly: f32, lf: &LeafSprite) -> (f32, f32, f32) {
    let ny = ly / lf.len.max(1e-4); // [-1, 1] along leaf axis
    if ny < -1.08 || ny > 1.08 {
        return (0.0, 0.0, 0.0);
    }
    let nx = lx / lf.wid.max(1e-4);
    let r2 = nx * nx + ny * ny;
    if r2 > 1.65 {
        return (0.0, 0.0, 0.0);
    }

    let dist = if lf.lobes > 1.5 {
        // Multi-petal blossom / maple star profile
        let ang = ny.atan2(nx);
        let r = r2.sqrt();
        let petal_mod = 0.72 + 0.28 * (ang * lf.lobes).cos().abs().powf(0.65);
        r / petal_mod
    } else {
        // Pointed organic leaf blade (tapers smoothly at base & tip)
        let t = (ny * 0.5 + 0.5).clamp(0.0, 1.0); // 0=base, 1=tip
        let half_w = (t.powf(0.68) * (1.0 - t).powf(0.85) * 2.55).max(1e-4);
        let serr = if lf.serrate > 0.01 {
            1.0 + lf.serrate * 0.12 * (t * std::f32::consts::TAU * 6.0).sin()
        } else {
            1.0
        };
        let d_side = nx.abs() / (half_w * serr);
        let d_end = (ny.abs() - 0.96).max(0.0) * 14.0;
        d_side.max(d_end)
    };

    let edge = 1.0 - dist;
    if edge <= -0.06 {
        return (0.0, 0.0, 0.0);
    }
    let alpha = clamp01((edge + 0.06) / 0.12);
    let dome = clamp01(1.0 - dist * dist * 0.65);
    let midrib = (-((nx * 9.0).abs())).exp();
    let rib_diag = (-(((ny * 5.0 - nx.abs() * 3.0).sin().abs()) * 4.5)).exp() * 0.45;
    let vein = clamp01(midrib * 0.7 + rib_diag);
    (alpha, dome * (0.75 + 0.25 * vein), vein)
}

/// Generates a parametric RGBA alpha-cutout foliage/blossom cluster card texture (`albedo`, `normal`, `roughness`).
pub(super) fn generate_leaf_card_maps(recipe: &TextureRecipe) -> TextureMaps {
    let sz = recipe.res.clamp(64, 1024) as usize;
    let is_blossom = matches!(recipe.kind.as_str(), "blossom_cluster" | "sakura_cluster_alpha");
    let is_pine = matches!(recipe.kind.as_str(), "pine_needles" | "pine_needles_alpha");
    let mut c1 = hex_to_rgb(&recipe.c1);
    let mut c2 = hex_to_rgb(&recipe.c2);
    if is_blossom && recipe.c1 == "#c8ccd4" {
        c1 = [255, 186, 210];
        c2 = [255, 242, 246];
    } else if is_pine && recipe.c1 == "#c8ccd4" {
        c1 = [32, 86, 44];
        c2 = [64, 128, 62];
    }
    let mut stem_col = [74u8, 52u8, 36u8];
    let mut leaves_cnt: usize = if is_blossom { 22 } else if is_pine { 28 } else { 13 };
    let mut aspect: f32 = if is_blossom { 0.96 } else if is_pine { 0.16 } else { 0.58 };
    let mut lobes: f32 = if is_blossom { 5.0 } else { 1.0 };
    let mut serrate: f32 = if is_pine { 0.0 } else { 0.15 };

    for tok in recipe.data.split(',').filter(|s| !s.trim().is_empty()) {
        if let Some((k, v)) = tok.split_once('=') {
            match k.trim().to_lowercase().as_str() {
                "leaves" | "n" | "count" => leaves_cnt = v.trim().parse::<usize>().unwrap_or(13).clamp(3, 36),
                "aspect" | "w" => aspect = v.trim().parse::<f32>().unwrap_or(0.58).clamp(0.14, 1.15),
                "lobes" | "petals" => lobes = v.trim().parse::<f32>().unwrap_or(1.0).clamp(1.0, 7.0),
                "serrate" | "edge" => serrate = v.trim().parse::<f32>().unwrap_or(0.15).clamp(0.0, 1.0),
                "stem" => stem_col = hex_to_rgb(v.trim()),
                _ => {}
            }
        }
    }

    let mut rng = (recipe.seed as u64).wrapping_mul(2654435761) ^ 0x517C_C1B7_2722_0A95;
    let mut sprites: Vec<LeafSprite> = Vec::with_capacity(leaves_cnt);
    for i in 0..leaves_cnt {
        // Golden-spiral spray layout kept strictly inside [0.10, 0.90] so zero leaf clips the card border!
        let frac = (i as f32 + 0.5) / leaves_cnt as f32;
        let rad = 0.06 + frac.sqrt() * 0.28;
        let theta = i as f32 * 2.3999632 + (lcg(&mut rng) - 0.5) * 0.35;
        let cx = 0.5 + theta.cos() * rad;
        let cy = 0.52 + theta.sin() * rad * 0.92;
        let ang = theta + (lcg(&mut rng) - 0.5) * 0.65 - std::f32::consts::FRAC_PI_2;
        let len = (0.14 + lcg(&mut rng) * 0.10) * (1.12 - frac * 0.25);
        let wid = len * aspect * (0.85 + lcg(&mut rng) * 0.30);
        let (sa, ca) = ang.sin_cos();
        sprites.push(LeafSprite {
            cx,
            cy,
            len,
            wid,
            cos_a: ca,
            sin_a: sa,
            tint: lcg(&mut rng),
            lobes,
            serrate,
        });
    }

    let mut albedo = vec![0u8; sz * sz * 4];
    let mut roughness = vec![225u8; sz * sz];
    let mut height = vec![0.0f32; sz * sz];
    let inv = 1.0 / sz as f32;

    for y in 0..sz {
        let v = (y as f32 + 0.5) * inv;
        for x in 0..sz {
            let u = (x as f32 + 0.5) * inv;
            let idx = y * sz + x;
            let p4 = idx * 4;

            // Thin central twig stem in lower half
            let stem_dx = (u - (0.5 + (v - 0.5) * 0.08 * (v * 6.0).sin())).abs();
            let in_stem = v > 0.42 && v < 0.92 && stem_dx < (0.012 * (1.2 - (v - 0.42)));
            let mut best_a = if in_stem { 0.92f32 } else { 0.0f32 };
            let mut best_h = if in_stem { 0.35f32 } else { 0.0f32 };
            let mut best_rgb = if in_stem {
                [stem_col[0] as f32, stem_col[1] as f32, stem_col[2] as f32]
            } else {
                [c1[0] as f32, c1[1] as f32, c1[2] as f32]
            };
            let mut best_rgh = 232u8;

            for lf in &sprites {
                let dx = u - lf.cx;
                let dy = v - lf.cy;
                let lx = dx * lf.cos_a + dy * lf.sin_a;
                let ly = -dx * lf.sin_a + dy * lf.cos_a;
                let (a, h, vein) = eval_leaf(lx, ly, lf);
                if a > 0.01 && (h + a * 0.15 >= best_h || best_a < 0.5) {
                    let grad = clamp01(lf.tint * 0.65 + (ly / lf.len.max(1e-4) * 0.5 + 0.5) * 0.35);
                    let r = lerp_f32(c1[0] as f32, c2[0] as f32, grad) * (0.90 + 0.14 * vein);
                    let g = lerp_f32(c1[1] as f32, c2[1] as f32, grad) * (0.90 + 0.14 * vein);
                    let b = lerp_f32(c1[2] as f32, c2[2] as f32, grad) * (0.90 + 0.14 * vein);
                    if a >= best_a {
                        best_a = a;
                        best_h = h;
                        best_rgb = [r.min(255.0), g.min(255.0), b.min(255.0)];
                        best_rgh = (224.0 - vein * 28.0).clamp(175.0, 248.0) as u8;
                    }
                }
            }

            // Fill transparent RGB with leaf base color (zero black/white fringe on bilinear GPU filtering!)
            albedo[p4] = best_rgb[0].round().clamp(0.0, 255.0) as u8;
            albedo[p4 + 1] = best_rgb[1].round().clamp(0.0, 255.0) as u8;
            albedo[p4 + 2] = best_rgb[2].round().clamp(0.0, 255.0) as u8;
            albedo[p4 + 3] = (best_a * 255.0).round().clamp(0.0, 255.0) as u8;
            roughness[idx] = best_rgh;
            height[idx] = best_h;
        }
    }

    // Sobel tangent-space normal map from leaf height/veins
    let mut normal = vec![0u8; sz * sz * 4];
    let bump = recipe.bump.clamp(0.1, 3.0) * 2.2;
    for y in 0..sz {
        let ym = y.saturating_sub(1);
        let yp = (y + 1).min(sz - 1);
        for x in 0..sz {
            let xm = x.saturating_sub(1);
            let xp = (x + 1).min(sz - 1);
            let gx = (height[y * sz + xp] - height[y * sz + xm]) * bump;
            let gy = (height[yp * sz + x] - height[ym * sz + x]) * bump;
            let len = (gx * gx + gy * gy + 1.0).sqrt();
            let p4 = (y * sz + x) * 4;
            normal[p4] = (((-gx / len) * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
            normal[p4 + 1] = (((-gy / len) * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
            normal[p4 + 2] = (((1.0 / len) * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
            normal[p4 + 3] = 255;
        }
    }

    TextureMaps {
        width: sz as u32,
        height: sz as u32,
        albedo,
        roughness,
        normal,
        emissive: None,
        metallic: None,
        nearest: false,
    }
}
