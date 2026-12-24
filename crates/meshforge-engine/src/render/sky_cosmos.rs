use crate::math::{lerp_f32, Vec3};
use super::env::{fbm_clouds, hash2d_sky, smoothstep, RenderEnv};

/// Universal parametric procedural sky & atmosphere evaluator.
/// Combines zenith/horizon/ground gradient, optional galactic/aurora nebula band (`nebula`, `neb_c1`, `neb_c2`),
/// multi-scale pinpoint starfield (`stars`), backlit procedural clouds (`clouds`, `cloud_h`, `cloud_rim`),
/// and blazing horizon/sky sun flare (`sun`, `sun_c`, `sun_i`).
/// `env cosmic_horizon` is simply a Layer-2 preset on top of this Layer-1 primitive!
pub(super) fn sample_cosmic_sky_with_em(d: Vec3, env: &RenderEnv) -> ([f32; 3], [f32; 3]) {
    let sky = &env.sky;
    let sd = env.sun_dir;
    let y = d.y;

    // 1. Parametric zenith-to-horizon-to-ground gradient
    let t_zen = smoothstep(-0.01, 0.34, y);
    let horiz_band = (-((y - 0.008) * 22.0).powi(2)).exp();
    let mid_band = (-((y - 0.045) * 9.0).powi(2)).exp();
    let t_gnd = smoothstep(-0.35, -0.005, y);

    let mut col = [
        lerp_f32(env.low[0], lerp_f32(env.mid[0] * 0.35, env.high[0] * 0.55, t_zen), t_gnd)
            + mid_band * env.mid[0] * 0.26
            + horiz_band * env.mid[0] * 0.58,
        lerp_f32(env.low[1], lerp_f32(env.mid[1] * 0.35, env.high[1] * 0.55, t_zen), t_gnd)
            + mid_band * env.mid[1] * 0.26
            + horiz_band * env.mid[1] * 0.58,
        lerp_f32(env.low[2], lerp_f32(env.mid[2] * 0.35, env.high[2] * 0.55, t_zen), t_gnd)
            + mid_band * env.mid[2] * 0.26
            + horiz_band * env.mid[2] * 0.58,
    ];
    let mut em = [0.0f32; 3];

    let cos_s = d.dot(sd).clamp(-1.0, 1.0);
    let ang_s = cos_s.acos();
    let d_az = (Vec3::new(d.x, 0.0, d.z).norm().dot(Vec3::new(sd.x, 0.0, sd.z).norm()))
        .clamp(-1.0, 1.0)
        .acos();

    if y > -0.015 {
        let az = d.x.atan2(-d.z);
        let sky_fade = smoothstep(0.018, 0.11, y);
        let arch_y = 0.14 + 0.06 * (az * 2.4 + 0.9).sin();
        let band_dist = ((y - arch_y) * 7.2).abs();
        let gal_band = (-(band_dist * band_dist) * 0.80).exp();

        // 2. Parametric galactic / aurora nebula band (colorable with `neb_c1` & `neb_c2`)
        if sky.nebula > 0.001 {
            let proj_u = az * 3.1;
            let proj_v = y * 8.5;
            let qx = fbm_clouds(proj_u, proj_v) - 0.5;
            let qy = fbm_clouds(proj_u + 3.7, proj_v + 1.9) - 0.5;
            let neb1 = fbm_clouds(proj_u * 1.55 + qx * 1.35, proj_v * 1.45 + qy * 1.25);
            let neb2 = fbm_clouds(proj_u * 3.1 - qy * 0.95, proj_v * 2.8 + qx * 0.95);
            let rift = smoothstep(0.45, 0.76, fbm_clouds(proj_u * 2.2 + 7.1, proj_v * 2.6 - 2.3));

            let neb_m = smoothstep(0.40, 0.80, neb1 * 0.65 + neb2 * 0.35)
                * (0.28 + 0.92 * gal_band)
                * sky_fade
                * sky.nebula;
            let c1_k = neb_m * (1.0 - rift * 0.62) * 0.115;
            let c2_k = smoothstep(0.36, 0.78, neb2)
                * (0.22 + 0.78 * gal_band)
                * sky_fade
                * sky.nebula
                * 0.075;
            col[0] += c1_k * sky.nebula_c1[0] + c2_k * sky.nebula_c2[0];
            col[1] += c1_k * sky.nebula_c1[1] + c2_k * sky.nebula_c2[1];
            col[2] += c1_k * sky.nebula_c1[2] + c2_k * sky.nebula_c2[2];
        }

        // 3. Multi-scale anti-aliased pinpoint starfield (`stars=0..2.5`)
        if sky.stars > 0.001 {
            let sun_suppress = if sky.sun_intensity > 0.01 { 0.85 } else { 0.0 };
            let star_fade = smoothstep(0.022, 0.085, y)
                * (1.0 - (-ang_s * 9.5).exp() * sun_suppress)
                * sky.stars;
            if star_fade > 0.01 {
                let s1u = az * 165.0;
                let s1v = y * 310.0;
                let i1u = s1u.floor() as i32;
                let i1v = s1v.floor() as i32;
                let h1 = hash2d_sky(i1u, i1v);
                if h1 > 0.968 {
                    let fx = s1u - i1u as f32 - (0.25 + hash2d_sky(i1u + 17, i1v + 9) * 0.50);
                    let fy = s1v - i1v as f32 - (0.25 + hash2d_sky(i1u + 31, i1v + 23) * 0.50);
                    let d2 = fx * fx + fy * fy;
                    let pin = (1.0 - d2.sqrt() * 4.6).clamp(0.0, 1.0);
                    let br = pin * pin * (0.20 + 0.55 * ((h1 - 0.968) / 0.032))
                        * star_fade
                        * (0.60 + 0.70 * gal_band);
                    let tint = hash2d_sky(i1u + 53, i1v + 41);
                    let tr = if tint > 0.75 { 1.12 } else if tint < 0.30 { 0.78 } else { 0.94 };
                    let tg = if tint > 0.75 { 0.92 } else { 0.94 };
                    let tb = if tint > 0.75 { 0.85 } else { 1.18 };
                    col[0] += br * tr;
                    col[1] += br * tg;
                    col[2] += br * tb;
                }
                let s2u = az * 82.0 + 19.3;
                let s2v = y * 155.0 + 7.1;
                let i2u = s2u.floor() as i32;
                let i2v = s2v.floor() as i32;
                let h2 = hash2d_sky(i2u + 701, i2v + 313);
                if h2 > 0.985 {
                    let fx = s2u - i2u as f32 - (0.25 + hash2d_sky(i2u + 11, i2v + 19) * 0.50);
                    let fy = s2v - i2v as f32 - (0.25 + hash2d_sky(i2u + 43, i2v + 29) * 0.50);
                    let dist = (fx * fx + fy * fy).sqrt();
                    let pin = (1.0 - dist * 4.8).clamp(0.0, 1.0);
                    let mag = ((h2 - 0.985) / 0.015).powf(0.6);
                    let br = (pin * pin * 1.10 + (1.0 - dist * 2.0).clamp(0.0, 1.0).powi(3) * 0.14)
                        * (0.45 + 0.65 * mag)
                        * star_fade;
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
                    if br > 0.42 {
                        em[0] += br * tr * 0.18;
                        em[1] += br * tg * 0.18;
                        em[2] += br * tb * 0.18;
                    }
                }
            }
        }

        // 4. Horizon sun-scatter ribbon tinted by `sun_color` & `sun_intensity`
        let az_wide = (-d_az * 3.4).exp();
        let az_mid = (-d_az * 7.8).exp();
        if sky.sun_intensity > 0.001 {
            let h_low = (-((y - 0.004).max(0.0) * 42.0).powi(2)).exp();
            let h_mid = (-((y - 0.012).max(0.0) * 20.0).powi(2)).exp();
            let warm_stretch = (h_low * (0.06 + 0.94 * az_wide) * 0.58 + h_mid * az_mid * 0.24)
                * sky.sun_intensity;
            col[0] += warm_stretch * sky.sun_color[0] * 0.72;
            col[1] += warm_stretch * sky.sun_color[1] * 0.45;
            col[2] += warm_stretch * sky.sun_color[2] * 0.48;
        }

        // 5. Parametric backlit clouds (`clouds`, `cloud_height`, `cloud_rim`)
        let ch = sky.cloud_height.clamp(0.015, 0.75);
        if sky.clouds > 0.001 && y < ch * 1.65 {
            let cu = az * 7.5 + 1.7;
            let cv = (y / ch) * 2.0;
            let cn1 = fbm_clouds(cu, cv);
            let cn2 = fbm_clouds(cu * 2.4 + cn1 * 0.85, cv * 2.2 - cn1 * 0.55);
            let cloud_top = ch * 0.22 + (cn1 * 0.62 + cn2 * 0.38) * (ch * 0.80);
            let edge_band = ch * 0.22;
            let cloud_mask = (1.0 - smoothstep(cloud_top - edge_band, cloud_top + edge_band * 0.6, y))
                * smoothstep(-0.003, 0.006, y)
                * smoothstep(0.30, 0.62, cn1 * 0.6 + cn2 * 0.4)
                * sky.clouds.min(1.2);
            if cloud_mask > 0.005 {
                let rim_edge = smoothstep(cloud_top - edge_band * 1.1, cloud_top, y) * (0.12 + 0.88 * az_wide);
                let rim_s = (-ang_s * 7.5).exp() * sky.sun_intensity.max(0.25);
                let c_dark = [env.low[0] * 1.2 + 0.004, env.low[1] * 1.2 + 0.006, env.low[2] * 1.2 + 0.016];
                let c_rim = [
                    sky.cloud_rim[0] * (0.30 + rim_s),
                    sky.cloud_rim[1] * (0.30 + rim_s),
                    sky.cloud_rim[2] * (0.30 + rim_s),
                ];
                let cr = lerp_f32(c_dark[0], c_rim[0], rim_edge);
                let cg = lerp_f32(c_dark[1], c_rim[1], rim_edge);
                let cb = lerp_f32(c_dark[2], c_rim[2], rim_edge);
                let mix_k = (cloud_mask * 0.84).clamp(0.0, 0.96);
                col[0] = lerp_f32(col[0], cr, mix_k);
                col[1] = lerp_f32(col[1], cg, mix_k);
                col[2] = lerp_f32(col[2], cb, mix_k);
            }
        }
    }

    // 6. Pinpoint HDR sun/star flare (`sun_intensity`, `sun_color`, `sun_dir`)
    if sky.sun_intensity > 0.001 {
        let si = sky.sun_intensity;
        let flare_core = (-ang_s * 95.0).exp() * 4.5 * si;
        let flare_inner = (-ang_s * 34.0).exp() * 0.92 * si;
        let flare_outer = (-ang_s * 12.0).exp() * 0.14 * si;
        let streak_h = (-((y - sd.y) * 78.0).powi(2)).exp() * (-d_az * 8.5).exp() * 0.72 * si;

        let sc = sky.sun_color;
        let fr = flare_core * sc[0] + flare_inner * sc[0] * 0.95 + flare_outer * sc[0] * 0.78 + streak_h * sc[0] * 0.94;
        let fg = flare_core * (sc[1] * 0.8 + 0.25) + flare_inner * sc[1] * 0.88 + flare_outer * sc[1] * 0.58 + streak_h * sc[1] * 0.78;
        let fb = flare_core * (sc[2] * 0.7 + 0.35) + flare_inner * sc[2] * 0.84 + flare_outer * sc[2] * 0.60 + streak_h * sc[2] * 0.76;
        col[0] += fr;
        col[1] += fg;
        col[2] += fb;

        em[0] += (flare_core * 0.48 + flare_inner * 0.32 + streak_h * 0.18) * sc[0].min(1.2);
        em[1] += (flare_core * 0.40 + flare_inner * 0.22 + streak_h * 0.12) * sc[1].min(1.2);
        em[2] += (flare_core * 0.30 + flare_inner * 0.14 + streak_h * 0.08) * sc[2].min(1.2);
    }

    (col, em)
}

/// Parametric IBL environment lookup matching `sample_cosmic_sky_with_em` so reflective water, glass,
/// chrome, and wet skin physically reflect ANY custom sky palette, nebula tint, and sun flare!
#[inline]
pub(super) fn sample_cosmic_ibl(d: Vec3, rough: f32, env: &RenderEnv) -> [f32; 3] {
    let sky = &env.sky;
    let sd = env.sun_dir;
    let y = d.y;
    let t_zen = smoothstep(-0.12, 0.55, y);
    let h_glow = (-((y - 0.01) * lerp_f32(14.0, 4.0, rough)).powi(2)).exp();

    let mut r = lerp_f32(env.bounce_col[0] * 1.2, env.high[0] * 1.2, t_zen) + h_glow * env.mid[0] * 0.75;
    let mut g = lerp_f32(env.bounce_col[1] * 1.2, env.high[1] * 1.2, t_zen) + h_glow * env.mid[1] * 0.75;
    let mut b = lerp_f32(env.bounce_col[2] * 1.2, env.high[2] * 1.2, t_zen) + h_glow * env.mid[2] * 0.75;

    if sky.nebula > 0.001 {
        let zen_neb = smoothstep(0.12, 0.72, y) * 0.075 * sky.nebula;
        r += zen_neb * (sky.nebula_c1[0] * 0.55 + sky.nebula_c2[0] * 0.35);
        g += zen_neb * (sky.nebula_c1[1] * 0.55 + sky.nebula_c2[1] * 0.35);
        b += zen_neb * (sky.nebula_c1[2] * 0.55 + sky.nebula_c2[2] * 0.35);
    }

    if sky.sun_intensity > 0.001 {
        let cos_s = d.dot(sd).max(0.0);
        let sharp_exp = lerp_f32(140.0, 8.0, rough).clamp(4.0, 140.0);
        let wide_exp = lerp_f32(22.0, 3.0, rough).clamp(3.0, 22.0);
        let sun_sharp = cos_s.powf(sharp_exp) * lerp_f32(1.85, 0.22, rough) * sky.sun_intensity;
        let sun_wide = cos_s.powf(wide_exp) * h_glow * lerp_f32(0.42, 0.18, rough) * sky.sun_intensity;

        let sc = sky.sun_color;
        r += sun_sharp * sc[0] + sun_wide * sc[0] * 0.78;
        g += sun_sharp * sc[1] + sun_wide * sc[1] * 0.60;
        b += sun_sharp * sc[2] + sun_wide * sc[2] * 0.68;
    }

    let opp = Vec3::new(-sd.x, 0.35, -sd.z).norm();
    let cool_k = d.dot(opp).max(0.0).powf(lerp_f32(10.0, 2.5, rough)) * 0.14;
    r += cool_k * (sky.nebula_c2[0] * 0.6 + 0.08);
    g += cool_k * (sky.nebula_c2[1] * 0.6 + 0.12);
    b += cool_k * (sky.nebula_c2[2] * 0.6 + 0.18);

    [r, g, b]
}
