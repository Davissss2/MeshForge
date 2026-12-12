use crate::math::{lerp_f32, Vec3};
use super::env::{fbm_clouds, hash2d_sky, smoothstep, RenderEnv};

/// Procedural Milky Way cosmos + silhouetted backlit horizon clouds + blazing horizon sun/star flare.
/// Powers `env cosmic_horizon` (aliases: `cosmos`, `cosmic`, `starlight`, `ocean_cosmos`).
pub(super) fn sample_cosmic_sky_with_em(d: Vec3, env: &RenderEnv) -> ([f32; 3], [f32; 3]) {
    let sd = env.sun_dir;
    let y = d.y;

    // 1. Deep midnight-indigo zenith grading down into misty cosmic blue-slate at the horizon
    let t_zen = smoothstep(-0.02, 0.42, y);
    let horiz_band = (-((y - 0.012) * 14.0).powi(2)).exp();
    let mid_band = (-((y - 0.055) * 6.5).powi(2)).exp();

    let mut col = [
        lerp_f32(0.016, 0.0035, t_zen) + mid_band * 0.018 + horiz_band * 0.026,
        lerp_f32(0.028, 0.0055, t_zen) + mid_band * 0.028 + horiz_band * 0.044,
        lerp_f32(0.072, 0.0180, t_zen) + mid_band * 0.068 + horiz_band * 0.095,
    ];
    let mut em = [0.0f32; 3];

    // Angular distance to the horizon sun/star flare (in radians) & horizontal azimuth offset
    let cos_s = d.dot(sd).clamp(-1.0, 1.0);
    let ang_s = cos_s.acos();
    let d_az = (Vec3::new(d.x, 0.0, d.z).norm().dot(Vec3::new(sd.x, 0.0, sd.z).norm())).clamp(-1.0, 1.0).acos();

    if y > -0.02 {
        // 2. Continuous Milky Way & purple-violet cosmic nebula arching smoothly across the upper sky
        let az = d.x.atan2(-d.z);
        let sky_fade = smoothstep(0.015, 0.14, y);
        // Arching galactic band sweeping from upper-center-left toward upper-right
        let arch_y = 0.22 + 0.10 * (az * 2.1 + 0.8).sin();
        let band_dist = ((y - arch_y) * 5.2).abs();
        let gal_band = (-(band_dist * band_dist) * 0.75).exp();

        let proj_u = az * 2.35;
        let proj_v = y * 5.6;
        let qx = fbm_clouds(proj_u, proj_v) - 0.5;
        let qy = fbm_clouds(proj_u + 3.7, proj_v + 1.9) - 0.5;
        let neb1 = fbm_clouds(proj_u * 1.45 + qx * 1.35, proj_v * 1.35 + qy * 1.25);
        let neb2 = fbm_clouds(proj_u * 2.8 - qy * 0.95, proj_v * 2.6 + qx * 0.95);
        let rift = smoothstep(0.46, 0.76, fbm_clouds(proj_u * 2.1 + 7.1, proj_v * 2.4 - 2.3));

        let neb_m = smoothstep(0.36, 0.78, neb1 * 0.65 + neb2 * 0.35) * (0.35 + 0.85 * gal_band) * sky_fade;
        let violet_k = neb_m * (1.0 - rift * 0.58) * 0.22;
        let blue_k = smoothstep(0.32, 0.76, neb2) * (0.30 + 0.70 * gal_band) * sky_fade * 0.14;
        col[0] += violet_k * 0.78 + blue_k * 0.22;
        col[1] += violet_k * 0.34 + blue_k * 0.46;
        col[2] += violet_k * 1.25 + blue_k * 1.15;

        // 3. Multi-scale anti-aliased pinpoint starfield (zero squares, clean circular sub-cell falloff)
        let star_fade = smoothstep(0.025, 0.11, y) * (1.0 - (-ang_s * 5.5).exp() * 0.85);
        if star_fade > 0.01 {
            // Layer A: dense faint cosmic dust stars
            let s1u = az * 135.0;
            let s1v = y * 240.0;
            let i1u = s1u.floor() as i32;
            let i1v = s1v.floor() as i32;
            let h1 = hash2d_sky(i1u, i1v);
            if h1 > 0.972 {
                let fx = s1u - i1u as f32 - (0.25 + hash2d_sky(i1u + 17, i1v + 9) * 0.50);
                let fy = s1v - i1v as f32 - (0.25 + hash2d_sky(i1u + 31, i1v + 23) * 0.50);
                let d2 = fx * fx + fy * fy;
                let pin = (1.0 - d2.sqrt() * 4.2).clamp(0.0, 1.0);
                let br = pin * pin * (0.22 + 0.55 * ((h1 - 0.972) / 0.028)) * star_fade * (0.65 + 0.65 * gal_band);
                let tint = hash2d_sky(i1u + 53, i1v + 41);
                let tr = if tint > 0.75 { 1.12 } else if tint < 0.30 { 0.78 } else { 0.94 };
                let tg = if tint > 0.75 { 0.92 } else { 0.94 };
                let tb = if tint > 0.75 { 0.85 } else { 1.18 };
                col[0] += br * tr;
                col[1] += br * tg;
                col[2] += br * tb;
            }
            // Layer B: crisp medium/hero stars
            let s2u = az * 68.0 + 19.3;
            let s2v = y * 125.0 + 7.1;
            let i2u = s2u.floor() as i32;
            let i2v = s2v.floor() as i32;
            let h2 = hash2d_sky(i2u + 701, i2v + 313);
            if h2 > 0.986 {
                let fx = s2u - i2u as f32 - (0.25 + hash2d_sky(i2u + 11, i2v + 19) * 0.50);
                let fy = s2v - i2v as f32 - (0.25 + hash2d_sky(i2u + 43, i2v + 29) * 0.50);
                let dist = (fx * fx + fy * fy).sqrt();
                let pin = (1.0 - dist * 4.4).clamp(0.0, 1.0);
                let mag = ((h2 - 0.986) / 0.014).powf(0.6);
                let br = (pin * pin * 1.15 + (1.0 - dist * 1.8).clamp(0.0, 1.0).powi(3) * 0.18) * (0.45 + 0.65 * mag) * star_fade;
                let tint = hash2d_sky(i2u + 97, i2v + 61);
                let (tr, tg, tb) = if tint < 0.35 {
                    (0.76, 0.96, 1.25)
                } else if tint < 0.72 {
                    (0.98, 0.88, 1.20)
                } else {
                    (1.18, 1.02, 0.90)
                };
                col[0] += br * tr;
                col[1] += br * tg;
                col[2] += br * tb;
                if br > 0.35 {
                    em[0] += br * tr * 0.25;
                    em[1] += br * tg * 0.25;
                    em[2] += br * tb * 0.25;
                }
            }
        }

        // 4. Warm rosy-peach/amber sunset-dawn atmospheric horizon glow radiating from the sun azimuth
        let az_wide = (-d_az * 2.1).exp();
        let az_mid = (-d_az * 5.2).exp();
        let h_low = (-((y - 0.008).max(0.0) * 18.0).powi(2)).exp();
        let h_mid = (-((y - 0.025).max(0.0) * 9.5).powi(2)).exp();

        // Warm peach-rose horizon stretch + subtle lavender-blue transition on far left
        let warm_stretch = h_low * (0.14 + 0.86 * az_wide) + h_mid * az_mid * 0.55;
        col[0] += warm_stretch * 0.62;
        col[1] += warm_stretch * 0.30;
        col[2] += warm_stretch * 0.24;

        // 5. Silhouetted low horizon cloud bank with golden-peach sunlit edges near the flare
        if y < 0.14 {
            let cu = az * 5.2 + 1.7;
            let cv = y * 24.0;
            let cn1 = fbm_clouds(cu, cv);
            let cn2 = fbm_clouds(cu * 2.3 + cn1 * 0.85, cv * 2.1 - cn1 * 0.55);
            let cloud_top = 0.022 + (cn1 * 0.62 + cn2 * 0.38) * 0.068;
            let cloud_mask = (1.0 - smoothstep(cloud_top - 0.018, cloud_top + 0.012, y))
                * smoothstep(-0.005, 0.012, y)
                * smoothstep(0.32, 0.64, cn1 * 0.6 + cn2 * 0.4);
            if cloud_mask > 0.005 {
                let rim_edge = smoothstep(cloud_top - 0.022, cloud_top, y) * (0.20 + 0.80 * az_wide);
                let rim_s = (-ang_s * 4.5).exp();
                let c_dark = [0.012, 0.018, 0.044];
                let c_rim = [
                    0.42 + 1.35 * rim_s,
                    0.26 + 0.78 * rim_s,
                    0.24 + 0.42 * rim_s,
                ];
                let cr = lerp_f32(c_dark[0], c_rim[0], rim_edge);
                let cg = lerp_f32(c_dark[1], c_rim[1], rim_edge);
                let cb = lerp_f32(c_dark[2], c_rim[2], rim_edge);
                col[0] = lerp_f32(col[0], cr, cloud_mask * 0.78);
                col[1] = lerp_f32(col[1], cg, cloud_mask * 0.78);
                col[2] = lerp_f32(col[2], cb, cloud_mask * 0.78);
            }
        }
    }

    // 6. Blazing golden-white / peach-amber horizon sun-star flare (tight luminous core + silky bloom halo)
    let flare_core = (-ang_s * 68.0).exp() * 4.8;
    let flare_inner = (-ang_s * 22.0).exp() * 1.45;
    let flare_outer = (-ang_s * 7.2).exp() * 0.32;
    let streak_h = (-((y - sd.y) * 42.0).powi(2)).exp() * (-d_az * 5.8).exp() * 0.78;

    let fr = flare_core * 1.15 + flare_inner * 1.12 + flare_outer * 0.95 + streak_h * 1.05;
    let fg = flare_core * 1.02 + flare_inner * 0.74 + flare_outer * 0.50 + streak_h * 0.64;
    let fb = flare_core * 0.82 + flare_inner * 0.46 + flare_outer * 0.34 + streak_h * 0.44;
    col[0] += fr;
    col[1] += fg;
    col[2] += fb;

    // Controlled HDR bloom emission for the horizon flare
    em[0] += (flare_core * 0.55 + flare_inner * 0.42 + streak_h * 0.24) * 1.05;
    em[1] += (flare_core * 0.48 + flare_inner * 0.28 + streak_h * 0.16) * 0.90;
    em[2] += (flare_core * 0.36 + flare_inner * 0.18 + streak_h * 0.12) * 0.72;

    (col, em)
}

/// Smooth IBL environment lookup for `env cosmic_horizon` so wet whale skin & ocean waves
/// physically reflect the golden-peach horizon flare, rosy horizon band, and violet cosmic sky!
#[inline]
pub(super) fn sample_cosmic_ibl(d: Vec3, rough: f32, env: &RenderEnv) -> [f32; 3] {
    let sd = env.sun_dir;
    let y = d.y;
    let t_zen = smoothstep(-0.15, 0.55, y);
    let h_glow = (-((y - 0.02) * lerp_f32(8.0, 2.5, rough)).powi(2)).exp();

    let mut r = lerp_f32(0.018, 0.014, t_zen) + h_glow * 0.055;
    let mut g = lerp_f32(0.036, 0.022, t_zen) + h_glow * 0.075;
    let mut b = lerp_f32(0.095, 0.068, t_zen) + h_glow * 0.145;

    // Violet-blue cosmic zenith reflection
    let zen_neb = smoothstep(0.15, 0.75, y) * 0.14;
    r += zen_neb * 0.58;
    g += zen_neb * 0.32;
    b += zen_neb * 1.05;

    // Warm golden-peach horizon flare specular reflection lobe (creates realistic shimmering glitter path on ocean waves!)
    let cos_s = d.dot(sd).max(0.0);
    let sharp_exp = lerp_f32(96.0, 4.0, rough).clamp(3.0, 96.0);
    let wide_exp = lerp_f32(14.0, 2.0, rough).clamp(2.0, 14.0);
    let sun_sharp = cos_s.powf(sharp_exp) * lerp_f32(4.2, 0.45, rough);
    let sun_wide = cos_s.powf(wide_exp) * h_glow * lerp_f32(0.95, 0.38, rough);

    r += sun_sharp * 1.15 + sun_wide * 0.92;
    g += sun_sharp * 0.86 + sun_wide * 0.52;
    b += sun_sharp * 0.58 + sun_wide * 0.42;

    // Subtle cool cyan rim reflection from opposite sky side
    let opp = Vec3::new(-sd.x, 0.35, -sd.z).norm();
    let cool_k = d.dot(opp).max(0.0).powf(lerp_f32(10.0, 2.5, rough)) * 0.24;
    r += cool_k * 0.18;
    g += cool_k * 0.58;
    b += cool_k * 1.05;

    [r, g, b]
}
