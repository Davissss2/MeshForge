//! Universal Layer-1 Parametric Alpha-Cutout Foliage Card Texture Generator (`tex=leaf_card:...`).
//! Generates crisp RGBA leaf/blossom/needle/twig spray textures with true transparent background (alpha = 0),
//! branching woody petioles, overlapping leaflet micro-AO depth, leaf-vein bump normal maps, and matte
//! organic roughness maps — zero external PNGs or hardcoded species!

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
    depth: f32, // 0=back layer (darker), 1=front/sunlit layer (brighter)
    lobes: f32,
    serrate: f32,
}

struct TwigSeg {
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
    ra: f32,
    rb: f32,
}

#[inline]
fn eval_twig_seg(u: f32, v: f32, s: &TwigSeg) -> f32 {
    let abx = s.bx - s.ax;
    let aby = s.by - s.ay;
    let len2 = (abx * abx + aby * aby).max(1e-8);
    let t = (((u - s.ax) * abx + (v - s.ay) * aby) / len2).clamp(0.0, 1.0);
    let px = s.ax + abx * t;
    let py = s.ay + aby * t;
    let d = ((u - px) * (u - px) + (v - py) * (v - py)).sqrt();
    let r = lerp_f32(s.ra, s.rb, t);
    clamp01((r - d) / (r * 0.35).max(0.002) + 0.5)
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
        let ang = ny.atan2(nx);
        let r = r2.sqrt();
        let petal_mod = 0.72 + 0.28 * (ang * lf.lobes).cos().abs().powf(0.65);
        r / petal_mod
    } else {
        // Pointed organic leaf blade (tapers smoothly at base & sharp tip)
        let t = (ny * 0.5 + 0.5).clamp(0.0, 1.0); // 0=base, 1=tip
        let half_w = (t.powf(0.66) * (1.0 - t).powf(0.88) * 2.58).max(1e-4);
        let serr = if lf.serrate > 0.01 {
            1.0 + lf.serrate * 0.14 * (t * std::f32::consts::TAU * 6.5).sin()
        } else {
            1.0
        };
        let d_side = nx.abs() / (half_w * serr);
        let d_end = (ny.abs() - 0.96).max(0.0) * 14.0;
        d_side.max(d_end)
    };

    let edge = 1.0 - dist;
    if edge <= -0.05 {
        return (0.0, 0.0, 0.0);
    }
    let alpha = clamp01((edge + 0.05) / 0.10);
    let dome = clamp01(1.0 - dist * dist * 0.62);
    let midrib = (-((nx * 9.5).abs())).exp();
    let rib_diag = (-(((ny * 5.2 - nx.abs() * 3.2).sin().abs()) * 4.5)).exp() * 0.48;
    let vein = clamp01(midrib * 0.72 + rib_diag);
    (alpha, dome * (0.74 + 0.26 * vein), vein)
}

#[allow(clippy::too_many_arguments)]
fn push_leaf_along_branch(
    sprites: &mut Vec<LeafSprite>,
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
    pairs: usize,
    leaf_len: f32,
    aspect: f32,
    lobes: f32,
    serrate: f32,
    depth_base: f32,
    rng: &mut u64,
) {
    let dx = bx - ax;
    let dy = by - ay;
    let blen = (dx * dx + dy * dy).sqrt().max(1e-4);
    let b_ang = dy.atan2(dx); // angle of branch direction
    let nx = -dy / blen;
    let ny = dx / blen;

    for pi in 0..pairs {
        let frac = (pi as f32 + 0.35) / (pairs as f32 + 0.25);
        let px = ax + dx * frac;
        let py = ay + dy * frac;
        let size_env = (0.78 + 0.36 * (frac * std::f32::consts::PI).sin()) * (1.08 - 0.22 * frac);
        for &side in &[-1.0f32, 1.0f32] {
            let jitter_t = (lcg(rng) - 0.5) * 0.03;
            let splay = side * (0.72 + lcg(rng) * 0.34);
            // Local +Y of eval_leaf points in (-sin_a, cos_a); align tip along (b_ang + splay)
            let dir_ang = b_ang + splay;
            let lf_len = leaf_len * size_env * (0.82 + lcg(rng) * 0.34);
            let lf_wid = lf_len * aspect * (0.85 + lcg(rng) * 0.28);
            let cx = (px + dx * jitter_t + dir_ang.cos() * (lf_len * 0.72) + nx * side * 0.004).clamp(0.06, 0.94);
            let cy = (py + dy * jitter_t + dir_ang.sin() * (lf_len * 0.72) + ny * side * 0.004).clamp(0.06, 0.94);
            // In eval_leaf: lx = dx*cos_a + dy*sin_a, ly = -dx*sin_a + dy*cos_a -> +ly is (-sin_a, cos_a)
            // We want (-sin_a, cos_a) = (cos(dir_ang), sin(dir_ang)) => ang = dir_ang - PI/2
            let ang = dir_ang - std::f32::consts::FRAC_PI_2;
            let (sa, ca) = ang.sin_cos();
            let depth = clamp01(depth_base + frac * 0.25 + (lcg(rng) - 0.5) * 0.18);
            sprites.push(LeafSprite {
                cx,
                cy,
                len: lf_len,
                wid: lf_wid,
                cos_a: ca,
                sin_a: sa,
                tint: clamp01(0.18 + frac * 0.55 + (lcg(rng) - 0.45) * 0.45),
                depth,
                lobes,
                serrate,
            });
        }
    }
    // Terminal tip leaflet extending cleanly past the twig end
    let lf_len = leaf_len * (0.88 + lcg(rng) * 0.22);
    let lf_wid = lf_len * aspect * (0.88 + lcg(rng) * 0.22);
    let dir_ang = b_ang + (lcg(rng) - 0.5) * 0.18;
    let cx = (bx + dir_ang.cos() * (lf_len * 0.65)).clamp(0.07, 0.93);
    let cy = (by + dir_ang.sin() * (lf_len * 0.65)).clamp(0.07, 0.93);
    let ang = dir_ang - std::f32::consts::FRAC_PI_2;
    let (sa, ca) = ang.sin_cos();
    sprites.push(LeafSprite {
        cx,
        cy,
        len: lf_len,
        wid: lf_wid,
        cos_a: ca,
        sin_a: sa,
        tint: clamp01(0.68 + lcg(rng) * 0.32),
        depth: clamp01(depth_base + 0.30),
        lobes,
        serrate,
    });
}

/// Generates a parametric RGBA alpha-cutout foliage/blossom/twig cluster card texture (`albedo`, `normal`, `roughness`).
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
    let mut c3_opt: Option<[u8; 3]> = None;
    let mut stem_col = [68u8, 49u8, 34u8];
    let mut leaves_cnt: usize = if is_blossom { 22 } else if is_pine { 28 } else { 13 };
    let mut aspect: f32 = if is_blossom { 0.96 } else if is_pine { 0.16 } else { 0.58 };
    let mut lobes: f32 = if is_blossom { 5.0 } else { 1.0 };
    let mut serrate: f32 = if is_pine { 0.0 } else { 0.15 };
    let mut layout = "spiral".to_string();
    let mut sub_twigs: usize = 4;
    let mut depth_ao: f32 = 0.24;
    let mut twig_w: f32 = 0.009;

    for tok in recipe.data.split(',').filter(|s| !s.trim().is_empty()) {
        if let Some((k, v)) = tok.split_once('=') {
            match k.trim().to_lowercase().as_str() {
                "leaves" | "n" | "count" => leaves_cnt = v.trim().parse::<usize>().unwrap_or(13).clamp(3, 120),
                "aspect" | "w" => aspect = v.trim().parse::<f32>().unwrap_or(0.58).clamp(0.14, 1.15),
                "lobes" | "petals" => lobes = v.trim().parse::<f32>().unwrap_or(1.0).clamp(1.0, 7.0),
                "serrate" | "edge" => serrate = v.trim().parse::<f32>().unwrap_or(0.15).clamp(0.0, 1.0),
                "stem" => stem_col = hex_to_rgb(v.trim()),
                "c3" | "tip" | "hi" => c3_opt = Some(hex_to_rgb(v.trim())),
                "layout" | "mode" | "phyllotaxis" => layout = v.trim().to_lowercase(),
                "sub_twigs" | "twigs" | "sprigs" => sub_twigs = v.trim().parse::<usize>().unwrap_or(4).clamp(1, 6),
                "depth_ao" | "ao" => depth_ao = v.trim().parse::<f32>().unwrap_or(0.24).clamp(0.0, 0.65),
                "twig_w" | "stem_w" => twig_w = v.trim().parse::<f32>().unwrap_or(0.009).clamp(0.003, 0.025),
                _ => {}
            }
        }
    }

    let c3 = c3_opt.unwrap_or([
        ((c2[0] as f32 * 1.16).min(255.0)) as u8,
        ((c2[1] as f32 * 1.14).min(255.0)) as u8,
        ((c2[2] as f32 * 1.06).min(255.0)) as u8,
    ]);

    let mut rng = (recipe.seed as u64).wrapping_mul(2654435761) ^ 0x517C_C1B7_2722_0A95;
    let mut sprites: Vec<LeafSprite> = Vec::with_capacity(leaves_cnt + 16);
    let mut twigs: Vec<TwigSeg> = Vec::new();

    match layout.as_str() {
        "twig" | "compound" | "spray" => {
            // Note: in texture pixel coords v=0 is TOP of card (+Y in world) and v=1 is BOTTOM (stem base)!
            let x0 = 0.50 + (lcg(&mut rng) - 0.5) * 0.04;
            let y0 = 0.93;
            let x1 = 0.50 + (lcg(&mut rng) - 0.5) * 0.06;
            let y1 = 0.56;
            let x2 = 0.50 + (lcg(&mut rng) - 0.5) * 0.08;
            let y2 = 0.18;
            twigs.push(TwigSeg { ax: x0, ay: y0, bx: x1, by: y1, ra: twig_w * 1.35, rb: twig_w * 0.95 });
            twigs.push(TwigSeg { ax: x1, ay: y1, bx: x2, by: y2, ra: twig_w * 0.95, rb: twig_w * 0.45 });

            let total_branches = sub_twigs + 1;
            let pairs_per_branch = ((leaves_cnt / (total_branches * 2)).max(2)).min(7);
            let leaf_len = (0.068 + (0.042 / (pairs_per_branch as f32 * 0.55).max(1.0))).clamp(0.052, 0.125);

            // Lateral alternating/sub-opposite sub-twigs fanning naturally upward & outward
            for bi in 0..sub_twigs {
                let frac = 0.18 + (bi as f32 / sub_twigs.max(1) as f32) * 0.58;
                let side = if bi % 2 == 0 { -1.0f32 } else { 1.0f32 };
                let sx = lerp_f32(x0, x2, frac);
                let sy = lerp_f32(y0, y2, frac);
                let reach = (0.28 + (1.0 - (frac - 0.45).abs()) * 0.15) * (0.86 + lcg(&mut rng) * 0.24);
                let elev = 0.42 + frac * 0.45 + (lcg(&mut rng) - 0.5) * 0.16; // angle above horizontal
                let ex = (sx + side * reach * elev.cos()).clamp(0.11, 0.89);
                let ey = (sy - reach * elev.sin()).clamp(0.10, 0.86);
                let mx = lerp_f32(sx, ex, 0.5) + (lcg(&mut rng) - 0.5) * 0.03;
                let my = lerp_f32(sy, ey, 0.5) - 0.02;
                twigs.push(TwigSeg { ax: sx, ay: sy, bx: mx, by: my, ra: twig_w * 0.82, rb: twig_w * 0.56 });
                twigs.push(TwigSeg { ax: mx, ay: my, bx: ex, by: ey, ra: twig_w * 0.56, rb: twig_w * 0.30 });
                let depth_b = 0.28 + (bi as f32 / sub_twigs.max(1) as f32) * 0.42;
                push_leaf_along_branch(
                    &mut sprites, sx, sy, ex, ey, pairs_per_branch, leaf_len, aspect, lobes, serrate, depth_b, &mut rng,
                );
            }
            // Central apical leader shoot (brightest sunlit upper-center layer)
            push_leaf_along_branch(
                &mut sprites, x1, y1 + 0.08, x2, y2, pairs_per_branch, leaf_len * 1.04, aspect, lobes, serrate, 0.58, &mut rng,
            );
        }
        "pinnate" | "fern" | "frond" => {
            let x0 = 0.50;
            let y0 = 0.93;
            let bend_x = (lcg(&mut rng) - 0.5) * 0.12;
            let x1 = 0.50 + bend_x;
            let y1 = 0.12;
            twigs.push(TwigSeg { ax: x0, ay: y0, bx: x1, by: y1, ra: twig_w * 1.2, rb: twig_w * 0.35 });
            let pairs = (leaves_cnt / 2).clamp(3, 14);
            let leaf_len = (0.16 - pairs as f32 * 0.005).clamp(0.065, 0.16);
            push_leaf_along_branch(
                &mut sprites, x0, y0 - 0.06, x1, y1 + 0.03, pairs, leaf_len, aspect, lobes, serrate, 0.45, &mut rng,
            );
        }
        "fan" => {
            let cx0 = 0.50;
            let cy0 = 0.82;
            twigs.push(TwigSeg { ax: cx0, ay: 0.94, bx: cx0, by: cy0, ra: twig_w * 1.25, rb: twig_w * 0.85 });
            for i in 0..leaves_cnt {
                let frac = if leaves_cnt <= 1 { 0.5 } else { i as f32 / (leaves_cnt - 1) as f32 };
                let fan_ang = -std::f32::consts::FRAC_PI_2 + (frac - 0.5) * 2.15 + (lcg(&mut rng) - 0.5) * 0.18;
                let rad = 0.16 + lcg(&mut rng) * 0.24;
                let len = (0.11 + lcg(&mut rng) * 0.08) * (1.0 - (frac - 0.5).abs() * 0.35);
                let wid = len * aspect * (0.85 + lcg(&mut rng) * 0.30);
                let cx = (cx0 + fan_ang.cos() * rad).clamp(0.08, 0.92);
                let cy = (cy0 + fan_ang.sin() * rad).clamp(0.08, 0.90);
                let ang = fan_ang - std::f32::consts::FRAC_PI_2;
                let (sa, ca) = ang.sin_cos();
                sprites.push(LeafSprite {
                    cx,
                    cy,
                    len,
                    wid,
                    cos_a: ca,
                    sin_a: sa,
                    tint: clamp01(0.25 + (1.0 - cy) * 0.55 + (lcg(&mut rng) - 0.5) * 0.25),
                    depth: clamp01(0.30 + (i as f32 / leaves_cnt.max(1) as f32) * 0.60),
                    lobes,
                    serrate,
                });
            }
        }
        _ => {
            // Classic golden-spiral cluster (100% backward compatible!)
            twigs.push(TwigSeg { ax: 0.50, ay: 0.92, bx: 0.50, by: 0.44, ra: twig_w * 1.2, rb: twig_w * 0.65 });
            for i in 0..leaves_cnt {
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
                    depth: clamp01(0.25 + frac * 0.70),
                    lobes,
                    serrate,
                });
            }
        }
    }

    // Sort back-to-front by depth so foreground leaflets naturally layer over & shadow background leaflets
    sprites.sort_by(|a, b| a.depth.partial_cmp(&b.depth).unwrap_or(std::cmp::Ordering::Equal));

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

            // Evaluate branching woody twigs first
            let mut twig_a = 0.0f32;
            for tw in &twigs {
                let ta = eval_twig_seg(u, v, tw);
                if ta > twig_a {
                    twig_a = ta;
                }
            }
            let mut best_a = twig_a * 0.96;
            let mut best_h = if twig_a > 0.2 { 0.30 * twig_a } else { 0.0 };
            let mut best_rgb = if twig_a > 0.2 {
                [stem_col[0] as f32, stem_col[1] as f32, stem_col[2] as f32]
            } else {
                // Fill transparent background with rich mid-dark leaf color (zero white/black bilinear fringe!)
                [
                    lerp_f32(c1[0] as f32, c2[0] as f32, 0.40),
                    lerp_f32(c1[1] as f32, c2[1] as f32, 0.40),
                    lerp_f32(c1[2] as f32, c2[2] as f32, 0.40),
                ]
            };
            let mut best_rgh = 232u8;
            let mut hit_count = 0u32;

            // Back-to-front layering with subtle overlap contact shadow for authentic 3D leaf micro-depth
            for lf in &sprites {
                let dx = u - lf.cx;
                let dy = v - lf.cy;
                if dx.abs() > lf.len * 1.35 || dy.abs() > lf.len * 1.35 {
                    continue;
                }
                let lx = dx * lf.cos_a + dy * lf.sin_a;
                let ly = -dx * lf.sin_a + dy * lf.cos_a;
                let (a, h, vein) = eval_leaf(lx, ly, lf);
                if a > 0.01 {
                    let blade_t = (ly / lf.len.max(1e-4) * 0.5 + 0.5).clamp(0.0, 1.0);
                    let grad = clamp01(lf.tint * 0.62 + blade_t * 0.38);
                    let (cr, cg, cb) = if grad < 0.65 {
                        let g2 = grad / 0.65;
                        (
                            lerp_f32(c1[0] as f32, c2[0] as f32, g2),
                            lerp_f32(c1[1] as f32, c2[1] as f32, g2),
                            lerp_f32(c1[2] as f32, c2[2] as f32, g2),
                        )
                    } else {
                        let g2 = (grad - 0.65) / 0.35;
                        (
                            lerp_f32(c2[0] as f32, c3[0] as f32, g2),
                            lerp_f32(c2[1] as f32, c3[1] as f32, g2),
                            lerp_f32(c2[2] as f32, c3[2] as f32, g2),
                        )
                    };
                    // Layer depth AO + crisp vein & leaf-base shading
                    let layer_shade = (1.0 - depth_ao * (1.0 - lf.depth)) * (0.86 + 0.16 * blade_t) * (0.91 + 0.13 * vein);
                    let nr = (cr * layer_shade).min(255.0);
                    let ng = (cg * layer_shade).min(255.0);
                    let nb = (cb * layer_shade).min(255.0);

                    if hit_count > 0 && a < 0.92 {
                        // Subtle shadow rim where a foreground leaflet edge overlaps a background leaf
                        let sh = 1.0 - a * 0.22;
                        best_rgb[0] = lerp_f32(best_rgb[0] * sh, nr, a);
                        best_rgb[1] = lerp_f32(best_rgb[1] * sh, ng, a);
                        best_rgb[2] = lerp_f32(best_rgb[2] * sh, nb, a);
                    } else if best_a > 0.35 && a < 0.98 {
                        best_rgb[0] = lerp_f32(best_rgb[0], nr, a);
                        best_rgb[1] = lerp_f32(best_rgb[1], ng, a);
                        best_rgb[2] = lerp_f32(best_rgb[2], nb, a);
                    } else {
                        best_rgb = [nr, ng, nb];
                    }
                    best_a = best_a.max(a);
                    best_h = best_h.max(h * (0.65 + 0.35 * lf.depth));
                    best_rgh = (224.0 - vein * 30.0).clamp(172.0, 248.0) as u8;
                    hit_count += 1;
                }
            }

            albedo[p4] = best_rgb[0].round().clamp(0.0, 255.0) as u8;
            albedo[p4 + 1] = best_rgb[1].round().clamp(0.0, 255.0) as u8;
            albedo[p4 + 2] = best_rgb[2].round().clamp(0.0, 255.0) as u8;
            albedo[p4 + 3] = (best_a * 255.0).round().clamp(0.0, 255.0) as u8;
            roughness[idx] = best_rgh;
            height[idx] = best_h;
        }
    }

    // Sobel tangent-space normal map from leaf height & veins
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
        uid: super::next_texture_uid(),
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
