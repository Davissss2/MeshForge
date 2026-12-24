use crate::math::{clamp01, lerp_f32, Vec3};
use super::env::{
    bilinear_tap, eval_pbr_light, pow_u32, sample_backdrop_with_em, sample_ibl, sample_tap_r,
    sample_tap_rgb, smoothstep, RenderEnv,
};
use super::{PreparedMat, RenderFog, RenderLight};

#[inline]
fn hash_w(ix: i32, iz: i32) -> f32 {
    let mut h = (ix.wrapping_mul(374761393) ^ iz.wrapping_mul(668265263)) as u32;
    h ^= h >> 13;
    h = h.wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0x00ff_ffff) as f32 / 16_777_215.0
}

#[inline]
fn water_noise2(x: f32, z: f32) -> f32 {
    let ix = x.floor() as i32;
    let iz = z.floor() as i32;
    let fx = x - ix as f32;
    let fz = z - iz as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uz = fz * fz * (3.0 - 2.0 * fz);
    let a = hash_w(ix, iz);
    let b = hash_w(ix + 1, iz);
    let c = hash_w(ix, iz + 1);
    let d = hash_w(ix + 1, iz + 1);
    lerp_f32(lerp_f32(a, b, ux), lerp_f32(c, d, ux), uz)
}

/// PBR Translucent Water Shader (`blend=water`, `blend == 4`):
/// - Perturbs surface normal from procedural/image wave normal map (`mat.tex`, UV or triplanar)
/// - Refracts submerged opaque geometry (`hdr_bg_ref`) with depth-safe clamping
/// - Applies Beer-Lambert underwater optical absorption so shallow parts gleam vividly and deep parts fade smoothly into deep ocean tint (`mat.base_lin`)
/// - Evaluates Schlick Fresnel IBL reflections (`sample_ibl`) + GGX specular glints from all scene lights
/// - Synthesizes automatic organic contact foam / bioluminescent wake where submerged geometry breaks the surface (`water_depth < mat.soft_fade`)
#[allow(clippy::too_many_arguments)]
pub(super) fn shade_water_pixel(
    px: usize,
    py: usize,
    w: usize,
    h: usize,
    wp: Vec3,
    mut wn: Vec3,
    wt: Vec3,
    u: f32,
    v: f32,
    eye: Vec3,
    cam_right: Vec3,
    cam_up: Vec3,
    water_depth: f32,
    has_submerged_geo: bool,
    mat: &PreparedMat,
    lights: &[RenderLight],
    env: &RenderEnv,
    fog: Option<RenderFog>,
    hdr_bg_ref: &[[f32; 3]],
    cur_t: f32,
) -> ([f32; 3], [f32; 3]) {
    let view_vec = eye - wp;
    let cam_dist = view_vec.len().max(0.05);
    let view_dir = view_vec * (1.0 / cam_dist);
    if wn.dot(view_dir) < 0.0 {
        wn = -wn;
    }

    // Distance-damped animated micro-wave normal perturbation (crisp capillary waves up close, zero horizon moire!)
    let dist_damp = (1.0 / (1.0 + cam_dist * 0.020)).clamp(0.14, 1.0);
    let mut rough = mat.rough.clamp(0.025, 0.42);
    let tw = cur_t * 1.15;
    let cap_n1 = water_noise2(wp.x * 1.65 + tw * 0.45, wp.z * 2.45 - tw * 0.35) - 0.5;
    let cap_n2 = water_noise2(wp.x * 4.30 - tw * 0.65 + 7.3, wp.z * 5.20 + tw * 0.52 - 4.1) - 0.5;
    let cap_amp = 0.16 * dist_damp;
    let cap_vec = Vec3::new((cap_n1 * 0.65 + cap_n2 * 0.35) * cap_amp, 0.0, (cap_n1 * 0.45 - cap_n2 * 0.55) * cap_amp);
    if let Some(ref tm) = mat.tex {
        let (_tap, r_map, ns) = if mat.triplanar {
            let (su, sv) = (mat.uv_scale[0] * 0.25, mat.uv_scale[1] * 0.25);
            let t = bilinear_tap(tm.width, tm.height, wp.x * su + tw * 0.04, wp.z * sv - tw * 0.03);
            (t, sample_tap_r(&tm.roughness, t), sample_tap_rgb(&tm.normal, t))
        } else {
            let t = bilinear_tap(tm.width, tm.height, u + tw * 0.04, v - tw * 0.03);
            (t, sample_tap_r(&tm.roughness, t), sample_tap_rgb(&tm.normal, t))
        };
        rough = (rough * 0.72 + r_map * 0.18).clamp(0.025, 0.38);
        if mat.bump_scale > 0.005 {
            let amp = (mat.bump_scale * 0.58).min(0.55) * dist_damp;
            let tx = (ns[0] * 2.0 - 1.0) * amp;
            let ty = (ns[1] * 2.0 - 1.0) * amp;
            if mat.triplanar {
                wn = (wn + Vec3::new(tx, 0.0, ty) + cap_vec * 0.55).norm();
            } else {
                let t_vec = (wt - wn * wt.dot(wn)).norm();
                let b_vec = wn.cross(t_vec);
                wn = (wn + t_vec * tx + b_vec * ty + cap_vec * 0.55).norm();
            }
        } else {
            wn = (wn + cap_vec).norm();
        }
    } else {
        wn = (wn + cap_vec * 1.35).norm();
    }

    let ndv = wn.dot(view_dir).clamp(0.02, 1.0);
    let refl = (wn * (2.0 * ndv) - view_dir).norm();

    // 1. Depth-safe screen-space refraction + Beer-Lambert underwater absorption
    let bg_here = hdr_bg_ref[py * w + px];
    let refr_col = if !hdr_bg_ref.is_empty() && has_submerged_geo {
        let refract_amp = mat.refract.max(0.08) * (w as f32 * 0.012) * smoothstep(0.02, 0.65, water_depth);
        let nx_s = wn.dot(cam_right);
        let ny_s = -wn.dot(cam_up);
        let sx = (px as i32 + (nx_s * refract_amp) as i32).clamp(0, w as i32 - 1) as usize;
        let sy = (py as i32 + (ny_s * refract_amp) as i32).clamp(0, h as i32 - 1) as usize;
        hdr_bg_ref[sy * w + sx]
    } else {
        bg_here
    };

    // Deep water scatter / abyssal tint driven by `mat.base_lin` and absorption rate driven by `mat.opacity`
    // Lower opacity (o=0.35) = clear shallow tropical water; higher opacity (o=0.8..1.0) guarantees visible canal/pond tint even over shallow concrete beds.
    let op = mat.opacity.clamp(0.05, 1.0);
    let absorb_k = 0.14 + op * 1.45;
    let shallow_cap = (1.0 - (op - 0.55).max(0.0) * 1.55).clamp(0.18, 1.0);
    let trans = if has_submerged_geo {
        ((-water_depth * absorb_k).exp() * shallow_cap).clamp(0.0, 1.0)
    } else {
        0.0
    };
    // Subtle wavelength-dependent Beer-Lambert shift (red absorbs faster than blue-cyan in real water!)
    let tr_r = trans.powf(1.45);
    let tr_g = trans.powf(1.10);
    let tr_b = trans.powf(0.88);

    // Subtle deep subsurface ocean scatter (faint teal-navy lift when facing sky/lights)
    let deep_r = mat.base_lin[0] * (0.65 + 0.35 * wn.y.max(0.0));
    let deep_g = mat.base_lin[1] * (0.65 + 0.35 * wn.y.max(0.0));
    let deep_b = mat.base_lin[2] * (0.65 + 0.35 * wn.y.max(0.0));

    let under_r = lerp_f32(deep_r, refr_col[0], tr_r);
    let under_g = lerp_f32(deep_g, refr_col[1], tr_g);
    let under_b = lerp_f32(deep_b, refr_col[2], tr_b);

    // 2. Physical water Schlick Fresnel + crisp sky/backdrop reflection blended with rough IBL
    let fres_raw = 0.02 + 0.98 * (1.0 - ndv).powi(5);
    let fres_boost = if mat.fresnel > 0.01 { (0.65 + 0.35 * mat.fresnel).min(1.65) } else { 1.0 };
    let fres = clamp01((fres_raw * fres_boost).max(0.04));
    let (sky_sharp, _) = sample_backdrop_with_em(Vec3::new(refl.x, refl.y.max(0.015), refl.z).norm(), env);
    let ibl_refl = sample_ibl(refl, rough, env);
    let sharp_k = (1.0 - rough * 2.2).clamp(0.0, 0.82);
    let env_refl = [
        lerp_f32(ibl_refl[0], sky_sharp[0], sharp_k),
        lerp_f32(ibl_refl[1], sky_sharp[1], sharp_k),
        lerp_f32(ibl_refl[2], sky_sharp[2], sharp_k),
    ];

    // Subtle grazing horizon wave sparkle even at low angles
    let mut r = lerp_f32(under_r, env_refl[0], fres);
    let mut g = lerp_f32(under_g, env_refl[1], fres);
    let mut b = lerp_f32(under_b, env_refl[2], fres);

    // 3. Direct GGX + crisp clearcoat specular from scene lights (golden horizon sun flare + bioluminescent bounce!)
    for l in lights {
        let (ldir, atten) = match l.kind {
            0 => (l.pos, l.intensity),
            2 => {
                let dv = l.pos - wp;
                let ld2 = dv.len_sq().max(0.25);
                let ld = dv * (1.0 / ld2.sqrt());
                let aim_k = ((-ld).dot(l.dir)).clamp(0.15, 1.0);
                let soft = (l.size * 0.5).max(0.25);
                (ld, l.intensity * aim_k * (1.0 + soft * 0.35) / (1.0 + ld2 * (0.11 / soft.min(2.5))))
            }
            3 => {
                let dv = l.pos - wp;
                let ld2 = dv.len_sq().max(0.25);
                let ld = dv * (1.0 / ld2.sqrt());
                let cos_t = (-ld).dot(l.dir);
                let cone = smoothstep(l.cos_outer, l.cos_inner, cos_t);
                (ld, l.intensity * cone * 1.45 / (1.0 + ld2 * 0.14))
            }
            _ => {
                let dv = l.pos - wp;
                let ld2 = dv.len_sq().max(0.25);
                (dv * (1.0 / ld2.sqrt()), l.intensity / (1.0 + ld2 * 0.16))
            }
        };
        if atten <= 1e-4 {
            continue;
        }
        let ndl = wn.dot(ldir).max(0.0);
        if ndl <= 0.0 {
            continue;
        }
        let contrib = eval_pbr_light(wn, view_dir, ldir, mat.base_lin, rough, 0.0, l.col, atten);
        r += contrib[0];
        g += contrib[1];
        b += contrib[2];
        if mat.clearcoat > 0.01 {
            let hvec = (ldir + view_dir).norm();
            let ndh = wn.dot(hvec).max(0.0);
            let hdv = hvec.dot(view_dir).max(0.0);
            let cc_s = pow_u32(ndh, 220) * mat.clearcoat * (0.08 + 0.92 * (1.0 - hdv).powi(5)) * atten * ndl * 2.2;
            r += l.col[0] * cc_s;
            g += l.col[1] * cc_s;
            b += l.col[2] * cc_s;
        }
    }

    // 4. Automatic organic shoreline / body-intersection foam & bioluminescent wake!
    let mut em = [0.0f32; 3];
    if has_submerged_geo && mat.soft_fade > 0.01 && water_depth < mat.soft_fade {
        let proximity = 1.0 - smoothstep(0.0, mat.soft_fade, water_depth);
        let n_foam = water_noise2(wp.x * 2.4 + wp.z * 0.9, wp.z * 2.4 - wp.x * 0.7) * 0.65
            + water_noise2(wp.x * 6.2, wp.z * 6.2) * 0.35;
        let ripple_ring = ((water_depth * 9.0 + n_foam * 3.2).sin() * 0.5 + 0.5).powf(2.0);
        let foam = clamp01(proximity * (0.45 + 0.55 * smoothstep(0.32, 0.78, n_foam)) * (0.55 + 0.45 * ripple_ring));
        if foam > 0.01 {
            let f_gain = mat.em_int.max(0.35);
            let fr = mat.em_lin[0] * f_gain * foam;
            let fg = mat.em_lin[1] * f_gain * foam;
            let fb = mat.em_lin[2] * f_gain * foam;
            r += fr;
            g += fg;
            b += fb;
            if mat.bloom > 0.01 {
                let bk = mat.bloom * 0.55;
                em = [fr * bk, fg * bk, fb * bk];
            }
        }
    }

    // 5. Optional atmospheric height fog melting far horizon smoothly into sky
    let mut out = [r, g, b];
    if let Some(fg) = fog {
        let h_att = (-wp.y.max(0.0) / fg.height).exp();
        let f = (1.0 - (-cam_dist * fg.density * (0.35 + 0.65 * h_att)).exp()).clamp(0.0, 0.92);
        out = [
            lerp_f32(out[0], fg.col[0], f),
            lerp_f32(out[1], fg.col[1], f),
            lerp_f32(out[2], fg.col[2], f),
        ];
    }

    (out, em)
}
