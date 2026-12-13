use crate::math::clamp01;
use super::noise::{fbm, hash2, smoothstep, tile_noise, tile_voronoi};

/// Multi-directional crossed swells + wind-driven capillary wave heightfield for `tex=water` / `ocean`.
/// Produces crisp, tileable, organic ocean normals and subtle specular roughness breakup.
#[inline]
pub(super) fn eval_water_pattern(u: f32, v: f32, scale: f32, seed: i32) -> (f32, f32, f32) {
    let tau = std::f32::consts::TAU;
    let s = scale.max(1.0).round();
    let warp_u = (fbm(u, v, s * 1.5, 3, seed + 17) - 0.5) * 0.08;
    let warp_v = (fbm(u + 0.37, v + 0.19, s * 1.5, 3, seed + 43) - 0.5) * 0.08;
    let wu = u + warp_u;
    let wv = v + warp_v;

    // 4 directional tileable swells (integer multiples of 1/tile so edges wrap seamlessly!)
    let ph1 = (wu * s * 1.0 + wv * s * 3.0) * tau;
    let ph2 = (wu * s * -2.0 + wv * s * 4.0) * tau + 1.1;
    let ph3 = (wu * s * 3.0 + wv * s * 6.0) * tau + 2.4;
    let ph4 = (wu * s * -5.0 + wv * s * 9.0) * tau + 0.7;

    // Sharpened trochoidal/Gerstner-like wave crests
    let g1 = (ph1.sin() * 0.5 + 0.5).powf(1.35);
    let g2 = (ph2.sin() * 0.5 + 0.5).powf(1.45);
    let g3 = (ph3.sin() * 0.5 + 0.5).powf(1.30);
    let g4 = (ph4.sin() * 0.5 + 0.5).powf(1.25);

    let chop = fbm(wu, wv, s * 5.0, 4, seed + 71);
    let micro = tile_noise(u, v, (s * 18.0).min(72.0), seed + 113);

    let h = clamp01(g1 * 0.34 + g2 * 0.26 + g3 * 0.16 + g4 * 0.10 + chop * 0.10 + micro * 0.04);
    let crest = smoothstep(0.58, 0.90, h);
    let rough = clamp01(0.055 + (1.0 - crest) * 0.095 + micro * 0.04);
    (crest, h, rough)
}

/// Evaluates a tileable multi-scale circular star + subtle 4-point cross sparkle at `(u, v)`.
#[inline]
pub(super) fn eval_star_layer(u: f32, v: f32, cells: f32, thresh: f32, radius: f32, sparkle: f32, seed: i32) -> (f32, f32) {
    let n = cells.max(4.0).round();
    let ni = n as i32;
    let fx = u.rem_euclid(1.0) * n;
    let fy = v.rem_euclid(1.0) * n;
    let cx = fx.floor() as i32;
    let cy = fy.floor() as i32;
    let lx = fx - cx as f32;
    let ly = fy - cy as f32;

    let mut best = 0.0f32;
    let mut hue_id = 0.5f32;
    for oy in -1..=1 {
        let ny = (cy + oy).rem_euclid(ni);
        for ox in -1..=1 {
            let nx = (cx + ox).rem_euclid(ni);
            let r0 = hash2(nx, ny, seed);
            if r0 < thresh {
                continue;
            }
            let jx = 0.18 + hash2(nx + 13, ny + 7, seed + 19) * 0.64;
            let jy = 0.18 + hash2(nx + 29, ny + 17, seed + 37) * 0.64;
            let dx = (ox as f32 + jx) - lx;
            let dy = (oy as f32 + jy) - ly;
            let d = (dx * dx + dy * dy).sqrt();
            let mag = ((r0 - thresh) / (1.0 - thresh).max(1e-4)).powf(0.55);
            let core = (1.0 - smoothstep(0.0, radius, d)).powf(2.1);
            let halo = (1.0 - smoothstep(0.0, radius * 2.8, d)).powf(2.6) * 0.34;
            let mut v_star = (core + halo) * (0.45 + 0.55 * mag);
            if sparkle > 0.01 && mag > 0.55 {
                let ax = dx.abs();
                let ay = dy.abs();
                let spike_h = (1.0 - (ax / (radius * 4.4) + ay / (radius * 0.72))).max(0.0);
                let spike_v = (1.0 - (ay / (radius * 4.4) + ax / (radius * 0.72))).max(0.0);
                v_star += (spike_h.max(spike_v)).powf(1.6) * sparkle * mag;
            }
            if v_star > best {
                best = v_star;
                hue_id = hash2(nx + 53, ny + 41, seed + 89);
            }
        }
    }
    (best.min(1.6), hue_id)
}

/// Evaluates painterly Hubble-style cosmic nebula + warm gold-peach dust knots + 3-scale starfield.
/// Returns `(albedo_rgb, emissive_rgb, height, rough)` where colors are `[0..255]` sRGB floats.
#[inline]
pub(super) fn eval_nebula_pixel(
    u: f32,
    v: f32,
    scale: f32,
    seed: i32,
    c1: [u8; 3], // primary violet-magenta nebula cloud
    c2: [u8; 3], // secondary electric cyan-blue nebula cloud
    c3: [u8; 3], // warm rose-peach/gold dust filament core
) -> ([f32; 3], [f32; 3], f32, f32) {
    let s = scale.max(1.0);

    // 2-stage domain-warped FBM for billowing, organic galactic clouds (zero harsh marble lines!)
    let qx = fbm(u, v, s * 1.5, 4, seed + 11) - 0.5;
    let qy = fbm(u + 0.43, v + 0.29, s * 1.5, 4, seed + 37) - 0.5;
    let wu = u + qx * 0.24;
    let wv = v + qy * 0.24;

    let rx = fbm(wu + 0.17, wv + 0.61, s * 2.2, 4, seed + 73) - 0.5;
    let ry = fbm(wu + 0.79, wv + 0.13, s * 2.2, 4, seed + 109) - 0.5;
    let uu = wu + rx * 0.14;
    let vv = wv + ry * 0.14;

    // Large dark cosmic rifts separate luminous nebula clusters for strong photographic contrast
    let macro_cloud = fbm(uu, vv, s * 1.4, 5, seed + 5);
    let detail_cloud = fbm(uu * 1.0 + 0.31, vv * 1.0 + 0.53, s * 3.4, 4, seed + 149);
    let wisps = fbm(wu - ry * 0.22, wv + rx * 0.22, s * 4.5, 4, seed + 193);
    let (_, edge_v, _) = tile_voronoi(uu, vv, s * 2.2, seed + 227);
    let filament = (1.0 - smoothstep(0.02, 0.34, edge_v)) * smoothstep(0.32, 0.72, macro_cloud);

    // Primary violet cloud mass + secondary cyan swirl + selective warm peach-gold core knots
    let violet_m = smoothstep(0.34, 0.78, macro_cloud * 0.68 + detail_cloud * 0.32);
    let cyan_m = smoothstep(0.36, 0.80, wisps * 0.62 + (1.0 - macro_cloud) * 0.22 + filament * 0.48)
        * smoothstep(0.24, 0.68, detail_cloud);
    let warm_m = smoothstep(0.56, 0.86, detail_cloud * 0.55 + macro_cloud * 0.45)
        * smoothstep(0.40, 0.78, qx + 0.55)
        * (0.55 + 0.45 * filament);

    // Subtle dark indigo cosmic skin base (preserves deep nocturnal ocean contrast!)
    let base_r = 7.0f32;
    let base_g = 16.0f32;
    let base_b = 42.0f32;

    let neb_r = c1[0] as f32 * violet_m * 0.82 + c2[0] as f32 * cyan_m * 0.74 + c3[0] as f32 * warm_m * 0.88;
    let neb_g = c1[1] as f32 * violet_m * 0.82 + c2[1] as f32 * cyan_m * 0.74 + c3[1] as f32 * warm_m * 0.88;
    let neb_b = c1[2] as f32 * violet_m * 0.82 + c2[2] as f32 * cyan_m * 0.74 + c3[2] as f32 * warm_m * 0.88;

    let alb = [
        clamp01((base_r + neb_r * 0.52) / 255.0) * 255.0,
        clamp01((base_g + neb_g * 0.52) / 255.0) * 255.0,
        clamp01((base_b + neb_b * 0.52) / 255.0) * 255.0,
    ];

    // 3-scale crisp starfield (dense micro dust stars, medium cyan/white stars, rare hero 4-point sparkles)
    let (s_fine, h_f) = eval_star_layer(u, v, s * 18.0, 0.84, 0.14, 0.0, seed + 307);
    let (s_mid, h_m) = eval_star_layer(u, v, s * 9.0, 0.88, 0.17, 0.25, seed + 419);
    let (s_hero, h_h) = eval_star_layer(u, v, s * 4.0, 0.91, 0.20, 0.85, seed + 563);

    // Stars cluster slightly denser inside nebula clouds while still sparkling across dark indigo skin
    let cluster_k = 0.45 + 0.85 * clamp01(violet_m + cyan_m * 0.8 + warm_m);
    let star_tint = |h: f32| -> [f32; 3] {
        if h < 0.35 {
            [175.0, 232.0, 255.0] // electric cyan-white
        } else if h < 0.70 {
            [236.0, 224.0, 255.0] // lavender-white
        } else if h < 0.88 {
            [255.0, 248.0, 242.0] // crisp star white
        } else {
            [255.0, 212.0, 172.0] // warm golden-peach star
        }
    };
    let tf = star_tint(h_f);
    let tm = star_tint(h_m);
    let th = star_tint(h_h);

    let st_r = (tf[0] * s_fine * 0.55 + tm[0] * s_mid * 0.88) * cluster_k + th[0] * s_hero * 1.15;
    let st_g = (tf[1] * s_fine * 0.55 + tm[1] * s_mid * 0.88) * cluster_k + th[1] * s_hero * 1.15;
    let st_b = (tf[2] * s_fine * 0.55 + tm[2] * s_mid * 0.88) * cluster_k + th[2] * s_hero * 1.15;

    let em = [
        (neb_r * 0.76 + st_r).clamp(0.0, 255.0),
        (neb_g * 0.76 + st_g).clamp(0.0, 255.0),
        (neb_b * 0.76 + st_b).clamp(0.0, 255.0),
    ];

    // Wet organic skin micro-relief + glossy roughness variation
    let h = clamp01(0.45 + macro_cloud * 0.25 + detail_cloud * 0.20 + filament * 0.10);
    let rough = clamp01(0.11 + (1.0 - violet_m) * 0.08 + (1.0 - detail_cloud) * 0.05);
    (alb, em, h, rough)
}
