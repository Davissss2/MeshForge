use crate::math::{clamp01, lerp_f32};
use super::noise::*;

#[derive(Clone, Copy)]
pub(super) enum TexPattern {
    Checker, Brick, Bark, Fur, Foliage, Wood, Marble, Voronoi, Grid, Circuit, Rust,
    Fabric, Stripes, Brushed, Carbon, Tiles, Plaster, Rock, Scales, Lava, Ice, Cobble,
    HexArmor, VoxCube, Nebula, Water, Gradient, Solid, Noise,
    RoofTiles, LatticeScreen, WovenMat, AshlarStone, BarkStriated, ForgedSteel, DiamondWrap,
    Window, Corrugated,
}

impl TexPattern {
    pub(super) fn try_from_str(kind: &str) -> Option<Self> {
        match kind {
            "checker" => Some(Self::Checker),
            "brick" => Some(Self::Brick),
            "bark" => Some(Self::Bark),
            "fur" | "hair" | "pelt" => Some(Self::Fur),
            "foliage" | "leaves" | "moss" | "grass" => Some(Self::Foliage),
            "wood" => Some(Self::Wood),
            "marble" => Some(Self::Marble),
            "voronoi" => Some(Self::Voronoi),
            "grid" => Some(Self::Grid),
            "circuit" => Some(Self::Circuit),
            "rust" => Some(Self::Rust),
            "fabric" => Some(Self::Fabric),
            "stripes" => Some(Self::Stripes),
            "brushed" | "metal" | "steel" | "iron" | "gold" | "brass" | "copper" | "chrome" => Some(Self::Brushed),
            "carbon" => Some(Self::Carbon),
            "tiles" => Some(Self::Tiles),
            "plaster" | "concrete" | "snow" => Some(Self::Plaster),
            "stone" | "rock" | "basalt" | "cliff" => Some(Self::Rock),
            "scales" => Some(Self::Scales),
            "lava" | "magma" => Some(Self::Lava),
            "ice" | "crystal" => Some(Self::Ice),
            "cobble" | "cobblestone" => Some(Self::Cobble),
            "hex_armor" | "scifi_panel" => Some(Self::HexArmor),
            "voxcube" | "voxel_crystal" | "voxel" => Some(Self::VoxCube),
            "nebula" | "galaxy" | "cosmos" => Some(Self::Nebula),
            "water" | "ocean" | "waves" | "sea" => Some(Self::Water),
            "roof_tiles" | "roof_tiles_jp" | "kawara" => Some(Self::RoofTiles),
            "lattice_screen" | "shoji_screen" | "shoji" => Some(Self::LatticeScreen),
            "woven_mat" | "tatami" => Some(Self::WovenMat),
            "ashlar_stone" | "stone_ashlar" => Some(Self::AshlarStone),
            "bark_striated" | "bark_cherry" => Some(Self::BarkStriated),
            "forged_steel" | "damascus_steel" | "damascus" | "hamon" => Some(Self::ForgedSteel),
            "diamond_wrap" | "tsuka_ito" | "hilt_wrap" => Some(Self::DiamondWrap),
            "window" | "win_glass" | "facade_glass" => Some(Self::Window),
            "corrugated" | "sheet_metal" | "ribbed_metal" => Some(Self::Corrugated),
            "gradient" => Some(Self::Gradient),
            "solid" => Some(Self::Solid),
            "noise" | "fbm" | "perlin" | "simplex" | "dirt" | "mud" | "grime" | "sand" => Some(Self::Noise),
            _ => None,
        }
    }

    pub(super) fn from_str(kind: &str) -> Self {
        Self::try_from_str(kind).unwrap_or(Self::Noise)
    }
}

#[inline]
pub(super) fn eval_pattern(kind: TexPattern, u: f32, v: f32, scale: f32, seed: i32) -> (f32, f32, f32) {
    match kind {
        TexPattern::Checker => {
            let cx = (u * scale * 2.0).floor() as i32 & 1;
            let cy = (v * scale * 2.0).floor() as i32 & 1;
            let tv = if (cx ^ cy) != 0 { 1.0 } else { 0.0 };
            (tv, if tv > 0.5 { 0.65 } else { 0.35 }, if tv > 0.5 { 0.3 } else { 0.6 })
        }
        TexPattern::Brick => {
            // AAA fired-clay masonry: chipped mortar borders, rich per-brick kiln tone, fine clay pitting & matte roughness
            let rows = scale * 2.0;
            let cols = scale;
            let edge_chip = (fbm(u, v, scale * 6.0, 3, seed + 9) - 0.5) * 0.016
                + (tile_noise(u, v, scale * 22.0, seed + 27) - 0.5) * 0.008;
            let w_u = u + edge_chip;
            let w_v = v + edge_chip * 0.85;
            let ry = w_v * rows;
            let row = ry.floor() as i32;
            let rx = w_u * cols + (row & 1) as f32 * 0.5;
            let fx = rx.fract();
            let fy = ry.fract();
            let bx = smoothstep(0.028, 0.075, fx) * smoothstep(0.028, 0.075, 1.0 - fx);
            let by = smoothstep(0.050, 0.125, fy) * smoothstep(0.050, 0.125, 1.0 - fy);
            let mask = bx * by;
            let b_col = (rx.floor() as i32).rem_euclid(cols.max(1.0) as i32);
            let b_row = row.rem_euclid(rows.max(1.0) as i32);
            let tone = hash2(b_col, b_row, seed);
            let kiln_grad = hash2(b_col + 13, b_row + 7, seed + 41);
            let fine = fbm(u, v, scale * 10.0, 4, seed + 3);
            let pit = smoothstep(0.62, 0.86, tile_noise(u, v, scale * 34.0, seed + 51));
            let grit = tile_noise(u, v, scale * 48.0, seed + 83);
            // Brick albedo stays mostly in [0.0..0.42] (c1=brick), mortar in [0.82..0.98] (c2=warm lime mortar)
            let brick_t = clamp01(tone * 0.28 + kiln_grad * fx * 0.10 + fine * 0.14 + pit * 0.08);
            let mortar_t = clamp01(0.86 + (grit - 0.5) * 0.14 + (fine - 0.5) * 0.08);
            let tv = lerp_f32(mortar_t, brick_t, mask);
            let brick_h = clamp01(0.68 + (tone - 0.5) * 0.12 + (fine - 0.5) * 0.22 - pit * 0.16 + (grit - 0.5) * 0.08);
            let mortar_h = clamp01(0.10 + grit * 0.10 + fine * 0.08);
            let h = lerp_f32(mortar_h, brick_h, mask);
            let brick_rough = clamp01(0.76 + (1.0 - tone) * 0.08 + fine * 0.08 + pit * 0.08);
            let rough = lerp_f32(0.96, brick_rough, mask);
            (tv, h, rough)
        }
        TexPattern::Bark => {
            let warp = (fbm_xy(u, v, scale * 3.0, scale * 1.5, 3, seed) - 0.5) * 0.045;
            let ridge = ridged_fbm_xy(u + warp, v, scale * 20.0, (scale * 3.0).max(2.0), 5, seed + 11);
            let fine = ridged_fbm_xy(u + warp * 0.5, v, scale * 44.0, (scale * 8.0).max(4.0), 4, seed + 29);
            let crack = smoothstep(0.34, 0.62, ridge);
            let micro = smoothstep(0.30, 0.72, fine);
            let tv = clamp01((1.0 - crack) * 0.72 + (1.0 - micro) * 0.28);
            let h = clamp01(crack * 0.75 + micro * 0.25);
            let rough = clamp01(0.86 + (1.0 - crack) * 0.12);
            (tv, h, rough)
        }
        TexPattern::Fur => {
            // Anisotropic directional coarse animal fur strands + clumped hair tufts
            let clump_u = (fbm_xy(u, v, scale * 5.0, scale * 2.5, 3, seed + 7) - 0.5) * 0.055;
            let clump_v = (fbm_xy(u + 0.31, v + 0.17, scale * 4.0, scale * 2.0, 2, seed + 19) - 0.5) * 0.03;
            let strands = ridged_fbm_xy(u + clump_u, v + clump_v, scale * 32.0, (scale * 4.0).max(2.0), 4, seed + 13);
            let fine_hair = ridged_fbm_xy(u + clump_u * 0.6, v, scale * 64.0, (scale * 8.0).max(4.0), 3, seed + 41);
            let tuft_shade = fbm_xy(u, v, scale * 6.0, scale * 4.0, 3, seed + 73);
            let s1 = smoothstep(0.28, 0.76, strands);
            let s2 = smoothstep(0.25, 0.78, fine_hair);
            let tv = clamp01(s1 * 0.45 + s2 * 0.30 + tuft_shade * 0.25);
            let h = clamp01(s1 * 0.58 + s2 * 0.42);
            let rough = clamp01(0.84 + (1.0 - s1) * 0.13);
            (tv, h, rough)
        }
        TexPattern::Foliage => {
            let wx = (fbm(u, v, scale * 4.0, 3, seed + 5) - 0.5) * 0.07;
            let wy = (fbm(u + 0.37, v + 0.19, scale * 4.0, 3, seed + 19) - 0.5) * 0.07;
            let macro_dapple = smoothstep(0.28, 0.72, fbm(u + wx, v + wy, scale * 6.0, 4, seed));
            let leaf_tufts = smoothstep(0.30, 0.70, fbm(u + wx * 0.5, v + wy * 0.5, scale * 18.0, 4, seed + 31));
            let micro_stipple = smoothstep(0.25, 0.75, tile_noise(u, v, scale * 40.0, seed + 67));
            let t = clamp01(macro_dapple * 0.35 + leaf_tufts * 0.45 + micro_stipple * 0.20);
            let h = clamp01(macro_dapple * 0.25 + leaf_tufts * 0.50 + micro_stipple * 0.25);
            let rough = clamp01(0.88 + (1.0 - leaf_tufts) * 0.10);
            (t, h, rough)
        }
        TexPattern::Wood => {
            // Realistic seamless planked wood: staggered plank seams, per-plank tone shift, deflected knots, cathedral grain & fine high-frequency wood fibers
            let planks_x = scale.max(2.0).round();
            let planks_y = (scale * 0.5).max(2.0).round();
            let px_f = u * planks_x;
            let col = px_f.floor() as i32;
            let col_mod = col.rem_euclid(planks_x as i32);
            let fx = px_f.fract();

            // Stagger horizontal butt joints per plank column
            let stagger = hash2(col_mod, 7, seed + 17);
            let py_f = v * planks_y + stagger;
            let row = py_f.floor() as i32;
            let row_mod = row.rem_euclid(planks_y as i32);
            let fy = py_f.fract();

            // Plank beveled V-grooves (vertical seams + staggered end joints): deep recessed dark crevices
            let gx_edge = smoothstep(0.015, 0.044, fx) * smoothstep(0.015, 0.044, 1.0 - fx);
            let gy_edge = smoothstep(0.010, 0.030, fy) * smoothstep(0.010, 0.030, 1.0 - fy);
            let plank_mask = gx_edge * gy_edge;

            // Strong per-plank unique tone, grain offset & frequency so adjacent boards clearly vary
            let plank_tone = hash2(col_mod, row_mod, seed + 31);
            let plank_off_u = hash2(col_mod + 19, row_mod + 3, seed + 47) * 3.7;
            let plank_off_v = hash2(col_mod + 5, row_mod + 23, seed + 59) * 2.9;

            // Organic elliptical knots (~78% of planks) with C-infinity Gaussian grain deflection (zero NormalMap pinch!)
            let has_knot = hash2(col_mod + 11, row_mod + 41, seed + 73) > 0.22;
            let kx = 0.24 + hash2(col_mod + 29, row_mod + 13, seed + 83) * 0.52;
            let ky = 0.20 + hash2(col_mod + 37, row_mod + 17, seed + 97) * 0.60;
            let dx_k = fx - kx;
            let dy_k = (fy - ky) * 0.36;
            let kd2 = dx_k * dx_k + dy_k * dy_k;
            let kd = (kd2 + 0.0005).sqrt(); // softened core radius eliminates C0 derivative cusp at knot center
            // Smooth Gaussian outward grain deflection so fibers flow gently AROUND the knot without folding/pinching
            let knot_wrap = if has_knot { dx_k * (-kd2 * 38.0).exp() * 2.2 } else { 0.0 };
            let knot_core = if has_knot { 1.0 - smoothstep(0.032, 0.115, kd) } else { 0.0 };
            let knot_halo = if has_knot { smoothstep(0.035, 0.095, kd) * (1.0 - smoothstep(0.095, 0.24, kd)) } else { 0.0 };
            let knot_rings = if has_knot { ((kd * 46.0).sin() * 0.5 + 0.5) * knot_halo } else { 0.0 };

            // High-contrast cathedral growth rings + multi-frequency anisotropic wood fibers & fine pores
            let lu = (u + plank_off_u).rem_euclid(1.0);
            let lv = (v + plank_off_v).rem_euclid(1.0);
            let warp = fbm_xy(lu, lv, scale * 2.0, scale * 0.6, 3, seed + 3) - 0.5;
            let ring_phase = ((fx - knot_wrap) * 3.1 + warp * 1.65) * std::f32::consts::TAU;
            let raw_ring = ring_phase.sin() * 0.5 + 0.5;
            let ring = raw_ring.powf(0.55) * 0.68 + (ring_phase * 2.0).sin().abs() * 0.32;

            // Crisp anisotropic wood fibers along V + micro pores
            let fiber_hi = fbm_xy(lu, lv, (scale * 24.0).max(18.0), (scale * 2.5).max(2.0), 4, seed + 19);
            let pores = smoothstep(0.58, 0.82, tile_noise(lu, lv, (scale * 42.0).max(24.0), seed + 61));

            // tv = 0.0 (darkest seam/knot/groove) .. 1.0 (brightest sapwood) with bold per-plank tone spread
            let board_tv = clamp01(
                0.56 + (plank_tone - 0.5) * 0.68 + (ring - 0.5) * 0.44 + (fiber_hi - 0.5) * 0.30
                - pores * 0.16 - knot_core * 0.72 - knot_rings * 0.34 - knot_halo * 0.18
            );
            let tv = lerp_f32(0.02, board_tv, plank_mask);
            // Smooth height around knots (damp high-freq ring relief inside knot core so NormalMap never pinches!)
            let smooth_ring = lerp_f32(ring, 0.5, knot_core * 0.85);
            let board_h = clamp01(0.68 + (smooth_ring - 0.5) * 0.22 + (fiber_hi - 0.5) * 0.20 - pores * 0.13 - knot_core * 0.14 + knot_rings * 0.025);
            let h = lerp_f32(0.03, board_h, plank_mask);
            let board_rough = clamp01(0.44 + (1.0 - ring) * 0.28 + pores * 0.18 + knot_core * 0.22);
            let rough = lerp_f32(0.95, board_rough, plank_mask);
            (tv, h, rough)
        }
        TexPattern::Marble => {
            let w1 = fbm(u, v, scale, 5, seed);
            let w2 = fbm(u + w1 * 0.35, v + w1 * 0.25, scale * 2.0, 4, seed + 17);
            let vein1 = ((u * scale + v * scale * 0.55 + w1 * 2.6 + w2 * 1.2) * std::f32::consts::PI).sin().abs();
            let vein2 = ((u * scale * 2.1 - v * scale * 1.3 + w2 * 3.4) * std::f32::consts::PI).sin().abs();
            let v_sharp = clamp01((1.0 - vein1).powi(5)) * 0.72 + clamp01((1.0 - vein2).powi(7)) * 0.35;
            let cloud = fbm(u, v, scale * 2.0, 4, seed + 41) * 0.18;
            let tv = clamp01(v_sharp + cloud);
            let h = clamp01(0.62 - v_sharp * 0.24 + cloud * 0.1);
            let rough = clamp01(0.14 + v_sharp * 0.26 + cloud * 0.1);
            (tv, h, rough)
        }
        TexPattern::Voronoi => {
            let (_, edge, cid) = tile_voronoi(u, v, scale * 2.0, seed);
            let grain = fbm(u, v, scale * 6.0, 4, seed + 11);
            let gap = smoothstep(0.04, 0.18, edge);
            let tv = clamp01(lerp_f32(0.92, cid * 0.45 + grain * 0.35, gap));
            let h = clamp01(lerp_f32(0.1, 0.68 + grain * 0.3, gap));
            let rough = clamp01(lerp_f32(0.95, 0.58 + grain * 0.28, gap));
            (tv, h, rough)
        }
        TexPattern::Grid => {
            let gx = (u * scale).fract();
            let gy = (v * scale).fract();
            let line = gx < 0.04 || gy < 0.04 || gx > 0.96 || gy > 0.96;
            let sub = (u * scale * 4.0).fract() < 0.025 || (v * scale * 4.0).fract() < 0.025;
            let grain = fbm(u, v, scale * 4.0, 3, seed) * 0.12;
            let tv = if line { 1.0 } else if sub { 0.32 + grain } else { grain };
            let hv = if line { 0.18 } else if sub { 0.48 } else { 0.78 + grain * 0.5 };
            (clamp01(tv), clamp01(hv), if line { 0.8 } else { 0.32 + grain })
        }
        TexPattern::Circuit => {
            let cells = scale * 4.0;
            let cx = (u * cells).floor() as i32;
            let cy = (v * cells).floor() as i32;
            let fx = (u * cells).fract();
            let fy = (v * cells).fract();
            let r = hash2(cx, cy, seed);
            let trace_h = r > 0.45 && (fy - 0.5).abs() < 0.1;
            let trace_v = r < 0.55 && (fx - 0.5).abs() < 0.1;
            let dfx = fx - 0.5;
            let dfy = fy - 0.5;
            let pad = r > 0.75 && (dfx * dfx + dfy * dfy) < 0.26 * 0.26;
            if pad { (1.0, 0.95, 0.22) }
            else if trace_h || trace_v { (0.82, 0.74, 0.26) }
            else { (0.05, 0.22, 0.68) }
        }
        TexPattern::Rust => {
            let n1 = fbm(u, v, scale, 6, seed);
            let n2 = fbm(u + n1 * 0.2, v + n1 * 0.2, scale * 4.0, 4, seed + 41);
            let tv = clamp01((n1 - 0.32) * 2.2 + n2 * 0.3);
            let h = clamp01(0.76 - tv * 0.48 + n2 * 0.18);
            let rough = clamp01(0.28 + tv * 0.68);
            (tv, h, rough)
        }
        TexPattern::Fabric => {
            let cs = scale * 14.0;
            let wx = (u * cs * std::f32::consts::PI).sin() * 0.5 + 0.5;
            let wy = (v * cs * std::f32::consts::PI).sin() * 0.5 + 0.5;
            let alt = (((u * cs).floor() as i32 + (v * cs).floor() as i32) & 1) != 0;
            let weave = if alt { wx } else { wy };
            let n = fbm(u, v, scale * 3.0, 3, seed) * 0.16;
            (clamp01(weave * 0.68 + n), clamp01(0.3 + weave * 0.55), 0.88)
        }
        TexPattern::Stripes => {
            let tv = if ((u + v) * scale).fract() < 0.5 { 0.0 } else { 1.0 };
            (tv, 0.5, if tv > 0.5 { 0.35 } else { 0.55 })
        }
        TexPattern::Brushed => {
            let streak = fbm(u * 0.25, v * 3.5, scale * 2.0, 4, seed);
            let fine = tile_noise(u * 0.5, v * 8.0, scale * 4.0, seed + 7) * 0.16;
            let tv = clamp01(streak * 0.65 + fine);
            (tv, clamp01(0.48 + tv * 0.14), clamp01(0.2 + tv * 0.18))
        }
        TexPattern::Carbon => {
            let cs = (scale * 12.0).clamp(12.0, 96.0);
            let ix = (u * cs).floor() as i32;
            let iy = (v * cs).floor() as i32;
            let fx = (u * cs).fract();
            let fy = (v * cs).fract();
            let diag = ((ix + iy) & 1) != 0;
            let w = if diag { (fx * std::f32::consts::PI).sin() } else { (fy * std::f32::consts::PI).sin() };
            let tv = clamp01(0.2 + w * 0.55 + if diag { 0.12 } else { 0.0 });
            (tv, clamp01(0.45 + w * 0.14), clamp01(0.26 + (1.0 - w) * 0.24))
        }
        TexPattern::Tiles => {
            let fx = (u * scale).fract();
            let fy = (v * scale).fract();
            let groove = fx < 0.035 || fx > 0.965 || fy < 0.035 || fy > 0.965;
            let bevel = fx < 0.085 || fx > 0.915 || fy < 0.085 || fy > 0.915;
            let n = fbm(u, v, scale * 3.0, 4, seed) * 0.16;
            if groove { (1.0, 0.12, 0.9) }
            else if bevel { (0.35 + n, 0.55, 0.45) }
            else { (clamp01(n), 0.85 + n * 0.1, 0.22 + n) }
        }
        TexPattern::Plaster => {
            let w = fbm(u, v, scale * 2.0, 4, seed) * 0.06;
            let n1 = smoothstep(0.24, 0.76, fbm(u + w, v + w, scale * 3.0, 5, seed + 5));
            let n2 = smoothstep(0.22, 0.78, fbm(u, v, scale * 12.0, 4, seed + 23));
            let speck = tile_noise(u, v, scale * 34.0, seed + 53);
            let tv = clamp01(n1 * 0.42 + n2 * 0.36 + speck * 0.22);
            (tv, clamp01(0.25 + n1 * 0.32 + n2 * 0.28 + speck * 0.15), clamp01(0.76 + n2 * 0.2))
        }
        TexPattern::Rock => {
            // Layered fractured cliff/boulder rock: multi-scale macro boulders + varied fissures + strata + mineral micro-grit
            let wu = (fbm(u, v, scale * 1.8, 4, seed + 7) - 0.5) * 0.11;
            let wv = (fbm(u + 0.37, v + 0.19, scale * 1.8, 4, seed + 29) - 0.5) * 0.11;
            let (_, edge_macro, cid_m) = tile_voronoi(u + wu, v + wv, (scale * 0.75).max(1.0), seed + 3);
            let (_, edge1, cid1) = tile_voronoi(u + wu * 0.85, v + wv * 0.85, scale * 1.5, seed);
            let (_, edge2, _) = tile_voronoi(u + wu * 0.45, v + wv * 0.45, scale * 3.4, seed + 53);
            // Weight secondary cracks by macro boulder variation so spacing never reads as uniform spiderweb
            let break_mask = smoothstep(0.28, 0.74, fbm(u + wu * 0.5, v - wv * 0.5, scale * 1.6, 3, seed + 89));
            let macro_fissure = smoothstep(0.012, 0.16, edge_macro);
            let crack1 = lerp_f32(1.0, smoothstep(0.014, 0.12, edge1), 0.35 + 0.65 * break_mask);
            let crack2 = lerp_f32(1.0, smoothstep(0.012, 0.10, edge2), 0.25 + 0.55 * (1.0 - break_mask));
            let strata = ridged_fbm_xy(u + wu * 0.6, v + wv * 0.4, scale * 2.0, scale * 5.0, 4, seed + 71);
            let grit = fbm(u, v, scale * 14.0, 4, seed + 97);
            let mineral = tile_noise(u, v, scale * 40.0, seed + 131);
            let crevice = macro_fissure * (0.38 + 0.62 * crack1) * (0.68 + 0.32 * crack2);
            let block_tone = cid_m * 0.65 + cid1 * 0.35;
            let h = clamp01(crevice * (0.44 + strata * 0.34 + grit * 0.15 + mineral * 0.07));
            let tv = clamp01((1.0 - crevice) * 0.88 + (1.0 - strata) * 0.20 + (block_tone - 0.5) * 0.24 + (grit - 0.5) * 0.14);
            let rough = clamp01(0.75 + (1.0 - crevice) * 0.22 + (1.0 - strata) * 0.07 - mineral * 0.06);
            (tv, h, rough)
        }
        TexPattern::Scales => {
            let cols = scale * 2.0;
            let rows = scale * 2.0;
            let ry = v * rows;
            let row = ry.floor() as i32;
            let rx = u * cols + (row & 1) as f32 * 0.5;
            let fx = rx.fract() - 0.5;
            let fy = ry.fract();
            let d = (fx * fx + fy * fy).sqrt();
            let edge = clamp01(1.0 - d * 1.45);
            let grain = fbm(u, v, scale * 4.0, 3, seed) * 0.12;
            (clamp01(edge + grain), clamp01(0.2 + edge * 0.78), clamp01(0.35 + (1.0 - edge) * 0.42))
        }
        TexPattern::Lava => {
            let w = fbm(u, v, scale * 1.5, 4, seed + 13) * 0.09;
            let (_, edge, _) = tile_voronoi(u + w, v - w, scale * 1.4, seed);
            let crack = 1.0 - smoothstep(0.015, 0.16, edge);
            let rock = fbm(u, v, scale * 5.0, 4, seed + 31);
            let t = clamp01(crack * 0.92 + rock * 0.16 * (1.0 - crack));
            let h = clamp01((1.0 - crack) * (0.55 + rock * 0.42));
            let r = clamp01(0.88 - crack * 0.65);
            (t, h, r)
        }
        TexPattern::Ice => {
            let w = fbm(u, v, scale * 2.0, 3, seed + 11) * 0.04;
            let (d1, edge, cid) = tile_voronoi(u + w, v + w, scale * 1.8, seed);
            let facet = 1.0 - smoothstep(0.01, 0.08, edge);
            let frost = fbm(u, v, scale * 8.0, 4, seed + 29) * 0.25;
            let t = clamp01(facet * 0.75 + cid * 0.22 + frost * 0.65);
            let h = clamp01(0.75 - facet * 0.35 + (1.0 - d1) * 0.22);
            let r = clamp01(0.08 + facet * 0.32 + frost * 0.18);
            (t, h, r)
        }
        TexPattern::Cobble => {
            let (d1, edge, cid) = tile_voronoi(u, v, scale * 1.6, seed);
            let mortar = 1.0 - smoothstep(0.03, 0.14, edge);
            let dome = (1.0 - d1 * 1.15).clamp(0.0, 1.0).powf(0.65);
            let speck = fbm(u, v, scale * 8.0, 4, seed + 19) * 0.22;
            let t = clamp01(mortar * 0.95 + (1.0 - mortar) * (cid * 0.28 + speck));
            let h = clamp01((1.0 - mortar) * (0.35 + dome * 0.62) + speck * 0.08);
            let r = clamp01(0.68 + mortar * 0.28);
            (t, h, r)
        }
        TexPattern::HexArmor => {
            // Mathematically exact seamless 6-sided hexagonal armor plating (nx:ny ≈ sqrt(3))
            // Exact perpendicular-bisector edge distance -> flat beveled 6-sided plateaus, crisp uniform seams, zero corner pinches!
            let nx_f = (scale * 2.0).max(4.0).round();
            let ny_f = (nx_f / 1.7320508).round().max(2.0);
            let aspect = nx_f / ny_f; // ≈ sqrt(3) so every cell is an isotropic regular 6-sided hexagon
            let px = u * nx_f;
            let py = v * ny_f;
            let ix0 = px.floor() as i32;
            let iy0 = py.floor() as i32;
            let nx_i = nx_f as i32;
            let ny_i = ny_f as i32;

            // Find closest hex center (c1) among the 2 sub-lattices (i, j) and (i+0.5, j+0.5)
            let mut best_d2 = f32::MAX;
            let mut best_dx = 0.0f32;
            let mut best_dy = 0.0f32;
            let mut best_cid = (0i32, 0i32);
            let mut centers: [(f32, f32, i32, i32); 18] = [(0.0, 0.0, 0, 0); 18];
            let mut c_len = 0usize;
            for oy in -1..=1 {
                for ox in -1..=1 {
                    let cx0 = (ix0 + ox) as f32;
                    let cy0 = (iy0 + oy) as f32;
                    for sub in 0..2 {
                        let (cx, cy, id_x, id_y) = if sub == 0 {
                            (cx0, cy0, (ix0 + ox).rem_euclid(nx_i), (iy0 + oy).rem_euclid(ny_i))
                        } else {
                            (
                                cx0 + 0.5,
                                cy0 + 0.5,
                                (ix0 + ox).rem_euclid(nx_i) + 1024,
                                (iy0 + oy).rem_euclid(ny_i) + 1024,
                            )
                        };
                        let dx = cx - px;
                        let dy = (cy - py) * aspect;
                        let d2 = dx * dx + dy * dy;
                        centers[c_len] = (dx, dy, id_x, id_y);
                        c_len += 1;
                        if d2 < best_d2 {
                            best_d2 = d2;
                            best_dx = dx;
                            best_dy = dy;
                            best_cid = (id_x, id_y);
                        }
                    }
                }
            }
            // Exact perpendicular distance to nearest Voronoi hex edge (uniform across all 6 straight sides!)
            let mut edge_dist = f32::MAX;
            for &(dx, dy, id_x, id_y) in &centers[..c_len] {
                if id_x == best_cid.0 && id_y == best_cid.1 {
                    continue;
                }
                let vx = dx - best_dx;
                let vy = dy - best_dy;
                let vlen = (vx * vx + vy * vy).sqrt();
                if vlen > 1e-4 {
                    // Midpoint relative to p is 0.5*(best + c); distance from p to bisector along unit (c - best)
                    let mx = 0.5 * (best_dx + dx);
                    let my = 0.5 * (best_dy + dy);
                    let dist = (mx * vx + my * vy) / vlen;
                    if dist < edge_dist {
                        edge_dist = dist;
                    }
                }
            }
            // For a regular hex with inradius = 0.5, edge_dist = 0 at seam, 0.5 at hex center
            let seam = 1.0 - smoothstep(0.024, 0.052, edge_dist);
            let bevel = smoothstep(0.024, 0.052, edge_dist) * (1.0 - smoothstep(0.052, 0.105, edge_dist));
            let plateau = smoothstep(0.052, 0.105, edge_dist);
            let plate_id = hash2(best_cid.0, best_cid.1, seed + 17);
            let brushed = fbm_xy(u, v, scale * 20.0, scale * 3.0, 4, seed + 41);
            let hammer = fbm(u, v, scale * 9.0, 3, seed + 67);
            let micro = tile_noise(u, v, scale * 36.0, seed + 93);
            // Low t = forged gunmetal plate (c1), high t = dark recessed seam (c2); bright machined bevel rim
            let plate_t = clamp01(0.16 + plate_id * 0.22 + (brushed - 0.5) * 0.14 + (hammer - 0.5) * 0.08 - bevel * 0.16);
            let t = clamp01(lerp_f32(plate_t, 0.96, seam));
            // Crisp flat raised plateau (0.88), clean sloped chamfer bevel (0.45..0.88), deep uniform dark groove (0.08)
            let h = clamp01(0.08 + (1.0 - seam) * (0.42 + plateau * 0.38 + (brushed - 0.5) * 0.04 + (micro - 0.5) * 0.02));
            let r = clamp01(lerp_f32(0.24 + plate_id * 0.12 + brushed * 0.10 - bevel * 0.10, 0.88, seam));
            (t, h, r)
        }
        TexPattern::VoxCube => {
            // 4x4 faceted sapphire crystal atlas: crisp chamfer seam + luminous cyan inner rim + smooth sapphire depth!
            let gx = (u * 4.0).floor() as i32;
            let gy = (v * 4.0).floor() as i32;
            let tile_id = ((gx.wrapping_mul(7) ^ gy.wrapping_mul(13) ^ seed) & 15) as f32 / 15.0;
            let su = (u * 4.0).fract();
            let sv = (v * 4.0).fract();
            let edge_d = su.min(1.0 - su).min(sv).min(1.0 - sv);
            let outer_seam = 1.0 - smoothstep(0.008, 0.022, edge_d);
            let rim = smoothstep(0.010, 0.024, edge_d) * (1.0 - smoothstep(0.024, 0.082, edge_d));
            let hi_bevel = smoothstep(0.010, 0.024, su.min(1.0 - sv)) * (1.0 - smoothstep(0.024, 0.11, su.min(1.0 - sv))) * 0.90;
            let lo_bevel = (1.0 - smoothstep(0.015, 0.095, (1.0 - su).min(sv))) * 0.50;
            let glass_grad = (1.0 - sv) * 0.16 + su * 0.10;
            let core_var = 0.36 + tile_id * 0.56;
            let t = clamp01(core_var + glass_grad + lo_bevel * 0.35 + outer_seam * 0.25 - hi_bevel * 0.92 - rim * 0.55);
            let h = clamp01(0.76 + hi_bevel * 0.22 - lo_bevel * 0.45 - outer_seam * 0.50);
            let r = clamp01(0.025 + tile_id * 0.07 + rim * 0.04);
            (t, h, r)
        }
        TexPattern::Nebula => {
            let (_, _, h, r) = super::nebula::eval_nebula_pixel(u, v, scale, seed, [154, 77, 255], [54, 210, 255], [255, 170, 108]);
            (h, h, r)
        }
        TexPattern::Water => super::nebula::eval_water_pattern(u, v, scale, seed),
        TexPattern::RoofTiles => super::patterns_stylized::eval_roof_tiles(u, v, scale, seed),
        TexPattern::LatticeScreen => super::patterns_stylized::eval_lattice_screen(u, v, scale, seed),
        TexPattern::WovenMat => super::patterns_stylized::eval_woven_mat(u, v, scale, seed),
        TexPattern::AshlarStone => super::patterns_stylized::eval_ashlar_stone(u, v, scale, seed),
        TexPattern::BarkStriated => super::patterns_stylized::eval_bark_striated(u, v, scale, seed),
        TexPattern::ForgedSteel => super::patterns_stylized::eval_forged_steel(u, v, scale, seed),
        TexPattern::DiamondWrap => super::patterns_stylized::eval_diamond_wrap(u, v, scale, seed),
        TexPattern::Gradient => (clamp01(v), 0.5, 0.5),
        TexPattern::Solid => (0.0, 0.5, 0.5),
        TexPattern::Window => {
            // Architectural glass facade: t=0 -> c1 (bright sky reflection), t=1 -> c2 (dark interior/frame)
            let cols = scale.max(1.0);
            let rows = (scale * 1.25).max(1.0);
            let gx = u * cols;
            let gy = v * rows;
            let ix = gx.floor() as i32;
            let iy = gy.floor() as i32;
            let fx = gx.fract();
            let fy = gy.fract();
            let pane_h = ((ix.wrapping_mul(374761393) ^ iy.wrapping_mul(668265263) ^ seed.wrapping_mul(1442695041)) as u32)
                .wrapping_mul(2654435761);
            let pane_f = (pane_h & 0xFFFF) as f32 / 65535.0;
            let frame_x = fx < 0.055 || fx > 0.945;
            let frame_y = fy < 0.055 || fy > 0.945;
            if frame_x || frame_y {
                (0.96, 0.88, 0.42)
            } else {
                // Sky reflection bright near top (fy small), deep dark interior + venetian blinds below
                let sky_grad = clamp01(1.0 - fy * 1.30);
                let diag_streak = (1.0 - ((fx * 0.72 + fy * 0.68 - 0.48).abs() * 5.6)).clamp(0.0, 1.0) * 0.36;
                let blind_wave = (((fy * 14.0) * std::f32::consts::TAU).sin() * 0.5 + 0.5) * 0.22;
                let has_blinds = pane_f > 0.42 && fy > 0.34;
                let dark_int = if has_blinds {
                    0.66 + blind_wave
                } else if pane_f > 0.64 {
                    0.56 + (fx - 0.5).abs() * 0.28
                } else {
                    0.82 + tile_noise(u, v, scale * 6.0, seed + 17) * 0.10
                };
                let sky_t = clamp01(0.24 - diag_streak);
                let tv = clamp01(lerp_f32(dark_int, sky_t, sky_grad));
                let rough = if has_blinds { 0.16 } else { 0.05 + (1.0 - sky_grad) * 0.06 };
                (tv, 0.46 + if has_blinds { blind_wave * 0.22 } else { 0.0 }, rough)
            }
        }
        TexPattern::Corrugated => {
            // Weathered galvanized sheet metal: t=0 -> c1 (bright ridge crest), t=1 -> c2 (shadowed flute trough)
            let ribs = scale.max(1.0) * 2.0;
            let wave = (u * ribs * std::f32::consts::TAU).sin();
            let rib_h = clamp01(0.5 + (wave * 1.45).clamp(-1.0, 1.0) * 0.48);
            let lap_v = (v * (scale * 0.50).max(1.0)).fract();
            let seam = if lap_v < 0.04 { 0.32 } else { 0.0 };
            let spangle = tile_noise(u, v, scale * 12.0, seed + 19) * 0.12;
            let grime = fbm(u, v, scale * 1.4, 4, seed + 31);
            let drip = fbm_xy(u, v, scale * 3.5, scale * 0.9, 3, seed + 73);
            let tv = clamp01((1.0 - rib_h) * 0.78 + (1.0 - grime) * 0.14 + (1.0 - drip) * 0.08 + seam - spangle * 0.4);
            let rough = clamp01(0.28 + (1.0 - rib_h) * 0.22 + (1.0 - grime) * 0.20 + seam * 0.35);
            (tv, clamp01(rib_h - seam * 0.7), rough)
        }
        TexPattern::Noise => {
            let w = fbm(u, v, scale, 3, seed + 7) * 0.1;
            let n1 = fbm(u + w, v - w, scale * 2.0, 6, seed);
            let micro = tile_noise(u, v, scale * 16.0, seed + 37) * 0.14;
            let tv = clamp01(n1 * 0.86 + micro);
            (tv, tv, clamp01(0.5 + tv * 0.45))
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum LayerMaskKind {
    Noise,
    Top,
    Curv,
    Cavity,
    Edge,
    Grad,
}

impl LayerMaskKind {
    pub(super) fn try_from_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "top" | "up" => Some(Self::Top),
            "cavity" | "crevice" | "groove" => Some(Self::Cavity),
            "curv" | "curvature" | "peak" => Some(Self::Curv),
            "edge" | "wear" | "rim" => Some(Self::Edge),
            "grad" | "gradient" | "bottom" => Some(Self::Grad),
            "noise" | "fbm" | "perlin" => Some(Self::Noise),
            _ => None,
        }
    }

    pub(super) fn from_str(s: &str) -> Self {
        Self::try_from_str(s).unwrap_or(Self::Noise)
    }
}

/// Evaluate procedural blending mask in `[0, 1]` for 1-line layered smart materials (`base+overlay@mask:lo..hi`).
#[inline]
pub(super) fn eval_layer_mask(
    mask: LayerMaskKind,
    u: f32,
    v: f32,
    base_h: f32,
    scale: f32,
    seed: i32,
    lo: f32,
    hi: f32,
) -> f32 {
    let raw = match mask {
        LayerMaskKind::Noise => {
            let n1 = fbm(u, v, scale * 1.4, 5, seed + 137);
            let n2 = tile_noise(u, v, scale * 9.0, seed + 211) * 0.14;
            clamp01(n1 * 0.90 + n2)
        }
        LayerMaskKind::Top => {
            // Top-facing accumulation (v=0 top -> 1.0) with organic drip breakup
            let drip = (fbm_xy(u, v, scale * 3.0, scale * 1.4, 4, seed + 173) - 0.5) * 0.34;
            let fine = (tile_noise(u, v, scale * 10.0, seed + 191) - 0.5) * 0.10;
            clamp01((1.0 - v) + drip + fine)
        }
        LayerMaskKind::Curv => {
            // Height-driven convexity/peak mask modulated by surface micro-detail
            let low_freq = fbm(u, v, scale * 1.6, 3, seed + 157);
            let rel = (base_h - 0.5) * 0.85 + (low_freq - 0.5) * 0.35 + 0.5;
            clamp01(rel)
        }
        LayerMaskKind::Cavity => {
            // Recessed crevice/crack/groove mask (1.0 in deep low-height cracks, 0.0 on raised peaks)
            let patch = fbm(u, v, scale * 1.8, 4, seed + 163);
            let edge_break = tile_noise(u, v, scale * 12.0, seed + 223) * 0.12;
            clamp01((1.0 - base_h) * 0.92 + (patch - 0.5) * 0.38 + edge_break)
        }
        LayerMaskKind::Edge => {
            // Edge-wear / chipping mask along panel ridges & tile borders
            let ex = (u * scale).fract();
            let ey = (v * scale).fract();
            let border = 1.0 - (ex.min(1.0 - ex).min(ey).min(1.0 - ey) * 4.5).clamp(0.0, 1.0);
            let chip = fbm(u, v, scale * 4.0, 4, seed + 223);
            let ridge = (base_h - 0.5).abs() * 1.5;
            clamp01(border * 0.55 + ridge * 0.40 + chip * 0.35)
        }
        LayerMaskKind::Grad => {
            let breakup = (fbm(u, v, scale * 2.0, 3, seed + 241) - 0.5) * 0.16;
            clamp01(v + breakup)
        }
    };
    let a = lo.clamp(0.0, 0.99);
    let b = hi.clamp(a + 0.01, 1.0);
    smoothstep(a, b, raw)
}

/// Sensible PBR default (c1, c2) RGB palettes for named smart-material base/overlay layers.
pub(super) fn default_pattern_palette(name: &str) -> ([u8; 3], [u8; 3]) {
    match name.trim().to_lowercase().as_str() {
        "rust" => ([138, 62, 26], [78, 34, 16]),
        "moss" | "grass" | "foliage" | "leaves" => ([78, 128, 48], [36, 68, 24]),
        "snow" => ([242, 246, 252], [204, 218, 232]),
        "dirt" | "mud" | "grime" => ([92, 68, 46], [48, 36, 24]),
        "metal" | "steel" | "iron" | "brushed" | "chrome" => ([178, 186, 196], [104, 112, 124]),
        "gold" | "brass" => ([224, 182, 74], [148, 110, 36]),
        "copper" => ([198, 112, 74], [122, 64, 42]),
        "stone" | "rock" | "concrete" | "basalt" | "plaster" | "cobble" => ([142, 140, 134], [82, 80, 76]),
        "wood" | "bark" => ([152, 104, 62], [86, 54, 30]),
        "brick" => ([168, 76, 58], [108, 96, 86]),
        "ice" | "crystal" => ([192, 234, 250], [92, 162, 208]),
        "lava" | "magma" => ([255, 112, 24], [38, 32, 34]),
        "carbon" => ([44, 46, 52], [22, 24, 28]),
        "nebula" | "galaxy" | "cosmos" => ([154, 77, 255], [54, 210, 255]),
        "water" | "ocean" | "waves" | "sea" => ([18, 56, 118], [5, 18, 44]),
        "roof_tiles" | "roof_tiles_jp" | "kawara" => ([68, 76, 88], [30, 34, 42]),
        "lattice_screen" | "shoji_screen" | "shoji" => ([246, 238, 222], [82, 54, 34]),
        "woven_mat" | "tatami" => ([196, 186, 134], [52, 68, 48]),
        "ashlar_stone" | "stone_ashlar" => ([142, 146, 152], [82, 86, 92]),
        "bark_striated" | "bark_cherry" => ([86, 56, 48], [46, 28, 24]),
        "forged_steel" | "damascus_steel" | "damascus" | "hamon" => ([224, 234, 246], [96, 108, 124]),
        "diamond_wrap" | "tsuka_ito" | "hilt_wrap" => ([32, 34, 42], [228, 224, 212]),
        "window" | "win_glass" | "facade_glass" => ([120, 168, 216], [42, 33, 24]),
        "corrugated" | "sheet_metal" | "ribbed_metal" => ([192, 202, 212], [116, 128, 140]),
        _ => ([180, 180, 180], [90, 90, 90]),
    }
}
