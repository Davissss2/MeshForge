use crate::math::{lerp_f32, Mat4, Vec3};
use super::env::{
    bilinear_tap, eval_charlie_sheen, eval_iridescence_rgb, eval_pbr_light, nearest_idx, pow_u32,
    sample_backdrop_with_em, sample_ibl, sample_tap_r, sample_tap_rgb, smoothstep, srgb_to_lin,
    RenderEnv,
};
use super::shadow::ShadowMap;
use super::tex_filter::{
    footprint_bump_and_rough, sample_trilinear_rgb_r, tri_uv_texel_footprint,
    triplanar_texel_footprint,
};
use super::{AovMode, PreparedMat, PreparedTri, RenderFog, RenderLight};

pub(super) struct StripShadeCtx<'a> {
    pub w: usize,
    pub y_start: usize,
    pub band_h: usize,
    pub inv_w_f: f32,
    pub inv_h_f: f32,
    pub aspect: f32,
    pub tan_half_fov: f32,
    pub ortho: bool,
    pub ortho_half_h: f32,
    pub aov: AovMode,
    pub depth_near: f32,
    pub depth_far: f32,
    pub eye: Vec3,
    pub cam_fwd: Vec3,
    pub cam_right: Vec3,
    pub cam_up: Vec3,
    pub vp: Mat4,
    pub key_dir: Vec3,
    pub show_studio_floor: bool,
    pub floor_y: f32,
    pub scenter: Vec3,
    pub srad: f32,
    pub floor_max_r: f32,
    pub floor_max_r2: f32,
    pub tris: &'a [PreparedTri],
    pub mats: &'a [PreparedMat],
    pub lights: &'a [RenderLight],
    pub fog: Option<RenderFog>,
    pub env: &'a RenderEnv,
    pub sm: &'a ShadowMap,
}

#[inline(always)]
fn apply_height_fog(col: [f32; 3], dist: f32, wy: f32, fog: RenderFog) -> [f32; 3] {
    let f = if fog.far > fog.near + 0.01 {
        let t = ((dist - fog.near) / (fog.far - fog.near)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    } else {
        let h_att = (-wy.max(0.0) / fog.height).exp();
        (1.0 - (-dist * fog.density * (0.35 + 0.65 * h_att)).exp()).clamp(0.0, 1.0)
    };
    [
        lerp_f32(col[0], fog.col[0], f),
        lerp_f32(col[1], fog.col[1], f),
        lerp_f32(col[2], fog.col[2], f),
    ]
}

#[inline(always)]
fn eval_light_vec(l: &RenderLight, wp: Vec3) -> (Vec3, f32) {
    match l.kind {
        0 => (l.pos, l.intensity),
        2 => {
            // Softbox area light: broader falloff & gentle directional bias toward aim target
            let dv = l.pos - wp;
            let ld2 = dv.len_sq().max(0.25);
            let ldir = dv * (1.0 / ld2.sqrt());
            let aim_k = ((-ldir).dot(l.dir)).clamp(0.15, 1.0);
            let soft = (l.size * 0.5).max(0.25);
            let att = l.intensity * aim_k * (1.0 + soft * 0.35) / (1.0 + ld2 * (0.11 / soft.min(2.5)));
            (ldir, att)
        }
        3 => {
            // Spotlight with smooth inner/outer cone falloff
            let dv = l.pos - wp;
            let ld2 = dv.len_sq().max(0.25);
            let ldir = dv * (1.0 / ld2.sqrt());
            let cos_t = (-ldir).dot(l.dir);
            let cone = smoothstep(l.cos_outer, l.cos_inner, cos_t);
            (ldir, l.intensity * cone * 1.45 / (1.0 + ld2 * 0.14))
        }
        _ => {
            let dv = l.pos - wp;
            let ld2 = dv.len_sq().max(0.25);
            (dv * (1.0 / ld2.sqrt()), l.intensity / (1.0 + ld2 * 0.16))
        }
    }
}

#[inline(always)]
fn overdraw_heatmap(cnt: u16) -> [f32; 3] {
    match cnt {
        0 => [0.0, 0.0, 0.0],
        1 => [0.06, 0.18, 0.58],
        2 => [0.05, 0.68, 0.78],
        3 => [0.14, 0.82, 0.28],
        4 => [0.95, 0.85, 0.12],
        5 => [0.98, 0.36, 0.08],
        _ => [0.96, 0.08, 0.52],
    }
}

pub(super) fn shade_opaque_strip(
    ctx: &StripShadeCtx<'_>,
    tri_ids: &[u32],
    bary0: &[f32],
    bary1: &[f32],
    overdraw: &[u16],
    hdr_chunk: &mut [[f32; 3]],
    em_chunk: &mut [[f32; 3]],
    z_chunk: &mut [f32],
    fl_chunk: &mut [u8],
) {
    let w = ctx.w;
    let y_start = ctx.y_start;
    let band_h = ctx.band_h;
    let inv_w_f = ctx.inv_w_f;
    let inv_h_f = ctx.inv_h_f;
    let aspect = ctx.aspect;
    let tan_half_fov = ctx.tan_half_fov;
    let ortho = ctx.ortho;
    let ortho_half_h = ctx.ortho_half_h;
    let aov = ctx.aov;
    let eye = ctx.eye;
    let cam_fwd = ctx.cam_fwd;
    let cam_right = ctx.cam_right;
    let cam_up = ctx.cam_up;
    let vp = ctx.vp;
    let key_dir = ctx.key_dir;
    let show_studio_floor = ctx.show_studio_floor && aov == AovMode::Beauty;
    let floor_y = ctx.floor_y;
    let scenter = ctx.scenter;
    let srad = ctx.srad;
    let floor_max_r = ctx.floor_max_r;
    let floor_max_r2 = ctx.floor_max_r2;
    let tris_ref = ctx.tris;
    let mats_ref = ctx.mats;
    let lights_ref = ctx.lights;
    let fog_opt = if aov == AovMode::Beauty { ctx.fog } else { None };
    let env_ref = ctx.env;
    let sm_ref = ctx.sm;

    for ly in 0..band_h {
        let py = y_start + ly;
        let ndc_y = 1.0 - 2.0 * (py as f32 + 0.5) * inv_h_f;
        let row_off = ly * w;
        for px in 0..w {
            let lidx = row_off + px;
            if aov == AovMode::Overdraw {
                let c = overdraw.get(lidx).copied().unwrap_or(0);
                hdr_chunk[lidx] = overdraw_heatmap(c);
                fl_chunk[lidx] = if c > 0 { 3 } else { 1 };
                continue;
            }
            let ti = tri_ids[lidx];
            if ti == u32::MAX {
                if aov != AovMode::Beauty {
                    hdr_chunk[lidx] = match aov {
                        AovMode::Normal => [0.5, 0.5, 1.0],
                        AovMode::Depth | AovMode::IdMask => [0.0, 0.0, 0.0],
                        AovMode::Clay | AovMode::Wireframe | AovMode::Skeleton => [0.08, 0.085, 0.10],
                        _ => [0.05, 0.055, 0.07],
                    };
                    fl_chunk[lidx] = if matches!(aov, AovMode::Clay | AovMode::Skeleton) { 0 } else { 1 };
                    continue;
                }
                // Backdrop + Reflective Shadow-Catcher Floor (never wasted under opaque geometry!)
                let ndc_x = 2.0 * (px as f32 + 0.5) * inv_w_f - 1.0;
                let (ray_orig, ray_dir) = if ortho {
                    (
                        eye + cam_right * (ndc_x * aspect * ortho_half_h) + cam_up * (ndc_y * ortho_half_h),
                        cam_fwd,
                    )
                } else {
                    (
                        eye,
                        (cam_fwd + cam_right * (ndc_x * aspect * tan_half_fov) + cam_up * (ndc_y * tan_half_fov)).norm(),
                    )
                };
                let (bg, sky_em) = sample_backdrop_with_em(ray_dir, env_ref);
                let mut col = bg;
                if sky_em[0] > 0.001 || sky_em[1] > 0.001 || sky_em[2] > 0.001 {
                    em_chunk[lidx] = sky_em;
                }

                if show_studio_floor && ray_dir.y < -0.002 && ray_orig.y > floor_y {
                    let t_hit = (floor_y - ray_orig.y) / ray_dir.y;
                    if t_hit > 0.05 && t_hit < 80.0 {
                        let hp = ray_orig + ray_dir * t_hit;
                        let dx = hp.x - scenter.x;
                        let dz = hp.z - scenter.z;
                        let d2 = dx * dx + dz * dz;
                        if d2 < floor_max_r2 {
                            let fade = 1.0 - smoothstep(srad * 1.1, floor_max_r, d2.sqrt());
                            if fade > 0.002 {
                                let sh = sm_ref.visibility(hp, 0.82);
                                if env_ref.is_white && env_ref.cyclorama {
                                    // Pure #FFFFFF studio backdrop + tight localized contact shadow only.
                                    // Do NOT write z_chunk (prevents SSAO greying the floor / horizon seam) and set fl=1!
                                    let dist = d2.sqrt();
                                    let contact_r = (srad * 0.50).max(0.35);
                                    let c_fade = 1.0 - smoothstep(contact_r * 0.35, contact_r * 0.98, dist);
                                    let ao_pool = lerp_f32(0.84, 1.0, smoothstep(0.0, contact_r * 0.85, dist));
                                    let sh_local = lerp_f32(1.0, lerp_f32(0.80, 1.0, sh), c_fade);
                                    let wc = (sh_local * ao_pool).clamp(0.76, 1.0);
                                    hdr_chunk[lidx] = [wc, wc, (wc * 0.996).min(1.0)];
                                    fl_chunk[lidx] = 1;
                                    continue;
                                }
                                let floor_base = if env_ref.cyclorama { bg } else { env_ref.floor_base };
                                let refl_dir = Vec3::new(ray_dir.x, -ray_dir.y, ray_dir.z);
                                let refl = sample_ibl(refl_dir, if env_ref.cyclorama { 0.72 } else { 0.42 }, env_ref);
                                let fres = if env_ref.cyclorama { 0.0 } else { (1.0 - (-ray_dir.y).max(0.0)).powi(4) * 0.24 };
                                // Soft under-subject contact AO pool right beneath object center on studio cyclorama
                                let ao_pool = if env_ref.cyclorama {
                                    let r_norm = d2.sqrt() / (srad * 0.72).max(0.25);
                                    lerp_f32(0.52, 1.0, smoothstep(0.0, 1.0, r_norm))
                                } else {
                                    1.0
                                };

                                let mut pt_r = 0.0f32;
                                let mut pt_g = 0.0f32;
                                let mut pt_b = 0.0f32;
                                for l in lights_ref {
                                    if l.kind != 0 {
                                        let (ldir, att) = eval_light_vec(l, hp);
                                        let ndl = ldir.y.max(0.0);
                                        let a = att * ndl * if env_ref.cyclorama { 0.14 } else { 0.32 };
                                        pt_r += l.col[0] * a;
                                        pt_g += l.col[1] * a;
                                        pt_b += l.col[2] * a;
                                    }
                                }
                                let sh_k = if env_ref.cyclorama {
                                    (0.46 + 0.54 * sh) * ao_pool
                                } else {
                                    0.38 + 0.85 * sh
                                };
                                let mut lit = [
                                    floor_base[0] * sh_k + refl[0] * fres * sh + pt_r,
                                    floor_base[1] * sh_k + refl[1] * fres * sh + pt_g,
                                    floor_base[2] * sh_k + refl[2] * fres * sh + pt_b,
                                ];
                                if env_ref.show_stud_grid {
                                    // Crisp 2-stud measurement grid on y=0 with 10-stud major lines (meters OR units studs)
                                    let two_studs = env_ref.stud_grid_step.max(0.1);
                                    let gx = (hp.x / two_studs).fract().abs();
                                    let gz = (hp.z / two_studs).fract().abs();
                                    let dx_g = gx.min(1.0 - gx);
                                    let dz_g = gz.min(1.0 - gz);
                                    let minor = (dx_g < 0.032 || dz_g < 0.032) as u8;
                                    let mx = (hp.x / (two_studs * 5.0)).fract().abs();
                                    let mz = (hp.z / (two_studs * 5.0)).fract().abs();
                                    let major = (mx.min(1.0 - mx) < 0.012 || mz.min(1.0 - mz) < 0.012) as u8;
                                    if major != 0 {
                                        lit[0] += 0.055; lit[1] += 0.075; lit[2] += 0.115;
                                    } else if minor != 0 {
                                        lit[0] += 0.020; lit[1] += 0.028; lit[2] += 0.046;
                                    }
                                }
                                col = [
                                    lerp_f32(bg[0], lit[0], fade),
                                    lerp_f32(bg[1], lit[1], fade),
                                    lerp_f32(bg[2], lit[2], fade),
                                ];
                                let clip = vp.transform_vec4(hp.x, hp.y, hp.z, 1.0);
                                if clip[3] > 0.05 { z_chunk[lidx] = clip[2] / clip[3]; }
                                if let Some(fg) = fog_opt {
                                    col = apply_height_fog(col, t_hit, hp.y, fg);
                                }
                            }
                        }
                    }
                } else if let Some(fg) = fog_opt {
                    let horizon = (1.0 - ray_dir.y.abs() * 2.2).clamp(0.0, 1.0);
                    let f = (fg.density * 6.5 * horizon * horizon).clamp(0.0, 0.72);
                    col = [lerp_f32(col[0], fg.col[0], f), lerp_f32(col[1], fg.col[1], f), lerp_f32(col[2], fg.col[2], f)];
                }
                hdr_chunk[lidx] = col;
                continue;
            }

            let tri = &tris_ref[ti as usize];
            if tri.is_outline {
                let mat = &mats_ref[tri.mat_idx];
                let mult = if mat.outline_ei > 0.01 { mat.outline_ei } else { 1.0 };
                let oc = [
                    mat.outline_lin[0] * mult,
                    mat.outline_lin[1] * mult,
                    mat.outline_lin[2] * mult,
                ];
                hdr_chunk[lidx] = oc;
                if mat.outline_ei > 0.01 && mat.bloom > 0.01 {
                    let bk = mat.bloom;
                    em_chunk[lidx] = [oc[0] * bk, oc[1] * bk, oc[2] * bk];
                }
                fl_chunk[lidx] = 3; // UNLIT | OBJECT
                continue;
            }

            let mat = &mats_ref[tri.mat_idx];
            let w0 = bary0[lidx];
            let w1 = bary1[lidx];
            let w2 = 1.0 - w0 - w1;
            let pc0 = w0 * tri.inv_w[0];
            let pc1 = w1 * tri.inv_w[1];
            let pc2 = w2 * tri.inv_w[2];
            let inv_pc = 1.0 / (pc0 + pc1 + pc2).max(1e-8);
            let (b0, b1, b2) = (pc0 * inv_pc, pc1 * inv_pc, pc2 * inv_pc);

            let wp = tri.wp[0] * b0 + tri.wp[1] * b1 + tri.wp[2] * b2;
            let mut n = (tri.wn[0] * b0 + tri.wn[1] * b1 + tri.wn[2] * b2).norm();
            let raw_u = tri.uv[0][0] * b0 + tri.uv[1][0] * b1 + tri.uv[2][0] * b2;
            let raw_v = tri.uv[0][1] * b0 + tri.uv[1][1] * b1 + tri.uv[2][1] * b2;
            let (u, v) = if mat.uv_swap {
                (raw_v * mat.uv_scale[0], raw_u * mat.uv_scale[1])
            } else {
                (raw_u * mat.uv_scale[0], raw_v * mat.uv_scale[1])
            };
            let vc = [
                tri.vc[0][0] * b0 + tri.vc[1][0] * b1 + tri.vc[2][0] * b2,
                tri.vc[0][1] * b0 + tri.vc[1][1] * b1 + tri.vc[2][1] * b2,
                tri.vc[0][2] * b0 + tri.vc[1][2] * b1 + tri.vc[2][2] * b2,
            ];
            let vc_a = tri.vc[0][3] * b0 + tri.vc[1][3] * b1 + tri.vc[2][3] * b2;
            let curv = tri.curv[0] * b0 + tri.curv[1] * b1 + tri.curv[2] * b2;

            let view_vec = eye - wp;
            let cam_dist = view_vec.len().max(0.05);
            let view_dir = if ortho { -cam_fwd } else { view_vec * (1.0 / cam_dist) };
            let ndv_pre = n.dot(view_dir).abs().clamp(0.05, 1.0);

            let mut rough = mat.rough;
            let mut metal = mat.metal;
            let mut px_em_lin = [0.0f32; 3];
            let mut has_px_em = false;
            let mut albedo = if let Some(ref tm) = mat.tex {
                let mips_ref = mat.tex_mips.as_deref();
                if mat.triplanar {
                    // World-space normal-blended triplanar projection with analytic mipmapping (0 aerial moire!)
                    let ax = n.x.abs().powi(4);
                    let ay = n.y.abs().powi(4);
                    let az = n.z.abs().powi(4);
                    let inv_s = 1.0 / (ax + ay + az).max(1e-5);
                    let (wx, wy, wz) = (ax * inv_s, ay * inv_s, az * inv_s);
                    let (su, sv) = (mat.uv_scale[0] * 0.5, mat.uv_scale[1] * 0.5);
                    let fp = triplanar_texel_footprint(
                        cam_dist, tan_half_fov, ortho, ortho_half_h, inv_h_f, ndv_pre,
                        mat.uv_scale, tm.width, tm.height,
                    );
                    let lod = fp.max(1.0).log2();
                    let (cx, rx) = sample_trilinear_rgb_r(tm, mips_ref, wp.z * su, wp.y * sv, lod);
                    let (cy, ry) = sample_trilinear_rgb_r(tm, mips_ref, wp.x * su, wp.z * sv, lod);
                    let (cz, rz) = sample_trilinear_rgb_r(tm, mips_ref, wp.x * su, wp.y * sv, lod);
                    let c = srgb_to_lin([
                        cx[0] * wx + cy[0] * wy + cz[0] * wz,
                        cx[1] * wx + cy[1] * wy + cz[1] * wz,
                        cx[2] * wx + cy[2] * wy + cz[2] * wz,
                    ]);
                    if let Some(ref em_map) = tm.emissive {
                        let tx = bilinear_tap(tm.width, tm.height, wp.z * su, wp.y * sv);
                        let ty = bilinear_tap(tm.width, tm.height, wp.x * su, wp.z * sv);
                        let tz = bilinear_tap(tm.width, tm.height, wp.x * su, wp.y * sv);
                        let ex = sample_tap_rgb(em_map, tx);
                        let ey = sample_tap_rgb(em_map, ty);
                        let ez = sample_tap_rgb(em_map, tz);
                        let raw_em = [
                            ex[0] * wx + ey[0] * wy + ez[0] * wz,
                            ex[1] * wx + ey[1] * wy + ez[1] * wz,
                            ex[2] * wx + ey[2] * wy + ez[2] * wz,
                        ];
                        if raw_em[0] > 0.008 || raw_em[1] > 0.008 || raw_em[2] > 0.008 {
                            px_em_lin = srgb_to_lin(raw_em);
                            has_px_em = true;
                        }
                    }
                    if mat.shade != 2 {
                        let r_map = rx * wx + ry * wy + rz * wz;
                        let (bump_atten, rough_add) = footprint_bump_and_rough(fp, mat.bump_scale);
                        rough = (mat.rough * 0.65 + r_map * 0.35 + rough_add).clamp(0.06, 1.0);
                        if let Some(ref met_map) = tm.metallic {
                            let tx = bilinear_tap(tm.width, tm.height, wp.z * su, wp.y * sv);
                            let ty = bilinear_tap(tm.width, tm.height, wp.x * su, wp.z * sv);
                            let tz = bilinear_tap(tm.width, tm.height, wp.x * su, wp.y * sv);
                            let mx = sample_tap_r(met_map, tx);
                            let my = sample_tap_r(met_map, ty);
                            let mz = sample_tap_r(met_map, tz);
                            metal = (mx * wx + my * wy + mz * wz).clamp(0.0, 1.0);
                        }
                        if mat.bump_scale > 0.01 && bump_atten > 0.06 {
                            let tx = bilinear_tap(tm.width, tm.height, wp.z * su, wp.y * sv);
                            let ty = bilinear_tap(tm.width, tm.height, wp.x * su, wp.z * sv);
                            let tz = bilinear_tap(tm.width, tm.height, wp.x * su, wp.y * sv);
                            let amp = (mat.bump_scale * 0.52).min(0.55) * bump_atten;
                            let nx_s = sample_tap_rgb(&tm.normal, tx);
                            let ny_s = sample_tap_rgb(&tm.normal, ty);
                            let nz_s = sample_tap_rgb(&tm.normal, tz);
                            let bx = Vec3::new(0.0, (nx_s[1] * 2.0 - 1.0) * amp, (nx_s[0] * 2.0 - 1.0) * amp) * wx;
                            let by = Vec3::new((ny_s[0] * 2.0 - 1.0) * amp, 0.0, (ny_s[1] * 2.0 - 1.0) * amp) * wy;
                            let bz = Vec3::new((nz_s[0] * 2.0 - 1.0) * amp, (nz_s[1] * 2.0 - 1.0) * amp, 0.0) * wz;
                            n = (n + bx + by + bz).norm();
                        }
                    }
                    c
                } else if tm.nearest {
                    let idx = nearest_idx(tm.width, tm.height, u, v);
                    const INV255: f32 = 1.0 / 255.0;
                    let c = srgb_to_lin([tm.albedo[idx] as f32 * INV255, tm.albedo[idx + 1] as f32 * INV255, tm.albedo[idx + 2] as f32 * INV255]);
                    if let Some(ref em_map) = tm.emissive {
                        let raw_em = [em_map[idx] as f32 * INV255, em_map[idx + 1] as f32 * INV255, em_map[idx + 2] as f32 * INV255];
                        if raw_em[0] > 0.01 || raw_em[1] > 0.01 || raw_em[2] > 0.01 {
                            px_em_lin = srgb_to_lin(raw_em);
                            has_px_em = true;
                        }
                    }
                    if mat.shade != 2 {
                        let r_map = tm.roughness_at(idx >> 2);
                        rough = (mat.rough * 0.65 + r_map * 0.35).clamp(0.06, 1.0);
                        if tm.metallic.is_some() {
                            metal = tm.metallic_at(idx >> 2, mat.metal);
                        }
                        if mat.bump_scale > 0.01 {
                            let tap = bilinear_tap(tm.width, tm.height, u, v);
                            let ns = sample_tap_rgb(&tm.normal, tap);
                            let amp = (mat.bump_scale * 0.42).min(0.45);
                            let tx = (ns[0] * 2.0 - 1.0) * amp;
                            let ty = (ns[1] * 2.0 - 1.0) * amp;
                            let t_vec = (tri.wt - n * tri.wt.dot(n)).norm();
                            let b_vec = n.cross(t_vec);
                            n = (n + t_vec * tx + b_vec * ty).norm();
                        }
                    }
                    c
                } else {
                    let fp = tri_uv_texel_footprint(
                        tri.sx, tri.sy, tri.inv_area, tri.uv, mat.uv_scale, tm.width, tm.height,
                    );
                    let lod = fp.max(1.0).log2();
                    let (c_srgb, r_map) = if lod > 0.15 && mat.alpha_test <= 0.005 {
                        sample_trilinear_rgb_r(tm, mips_ref, u, v, lod)
                    } else {
                        let tap = bilinear_tap(tm.width, tm.height, u, v);
                        (sample_tap_rgb(&tm.albedo, tap), sample_tap_r(&tm.roughness, tap))
                    };
                    let c = srgb_to_lin(c_srgb);
                    if let Some(ref em_map) = tm.emissive {
                        let tap = bilinear_tap(tm.width, tm.height, u, v);
                        let raw_em = sample_tap_rgb(em_map, tap);
                        if raw_em[0] > 0.01 || raw_em[1] > 0.01 || raw_em[2] > 0.01 {
                            px_em_lin = srgb_to_lin(raw_em);
                            has_px_em = true;
                        }
                    }
                    if mat.shade != 2 {
                        let (bump_atten, rough_add) = footprint_bump_and_rough(fp, mat.bump_scale);
                        rough = (mat.rough * 0.65 + r_map * 0.35 + rough_add).clamp(0.06, 1.0);
                        if let Some(ref met_buf) = tm.metallic {
                            let tap = bilinear_tap(tm.width, tm.height, u, v);
                            metal = sample_tap_r(met_buf, tap);
                        }
                        if mat.bump_scale > 0.01 && bump_atten > 0.06 {
                            let tap = bilinear_tap(tm.width, tm.height, u, v);
                            let ns = sample_tap_rgb(&tm.normal, tap);
                            let amp = (mat.bump_scale * 0.42).min(0.45) * bump_atten;
                            let tx = (ns[0] * 2.0 - 1.0) * amp;
                            let ty = (ns[1] * 2.0 - 1.0) * amp;
                            let t_vec = (tri.wt - n * tri.wt.dot(n)).norm();
                            let b_vec = n.cross(t_vec);
                            n = (n + t_vec * tx + b_vec * ty).norm();
                        }
                    }
                    c
                }
            } else {
                mat.base_lin
            };

            // Apply baked vertex colors (PBR/Toon mesh colors from vox_merge/grad/SDF are sRGB -> linearize for accurate dark charcoal & vivid hues!)
            let vc_lum = vc[0] * 0.299 + vc[1] * 0.587 + vc[2] * 0.114;
            let vc_lin = if mat.shade == 2 {
                vc
            } else {
                srgb_to_lin([vc[0].clamp(0.0, 1.0), vc[1].clamp(0.0, 1.0), vc[2].clamp(0.0, 1.0)])
            };
            albedo = [albedo[0] * vc_lin[0], albedo[1] * vc_lin[1], albedo[2] * vc_lin[2]];
            // Layered upward-facing normal mask (snow / moss / dust) with organic world-space clumping & crevice bias
            if mat.top_amt > 0.005 {
                let slope = smoothstep(0.38, 0.80, n.y);
                if slope > 0.005 {
                    let c1 = (wp.x * 2.7 + (wp.z * 1.9).sin() * 0.9).sin() * (wp.z * 2.3 + (wp.x * 2.1).cos() * 0.9).cos();
                    let c2 = (wp.x * 7.3 + wp.z * 5.9).sin() * (wp.z * 8.1 - wp.x * 4.7).cos();
                    let clump = 0.5 + c1 * 0.32 + c2 * 0.18;
                    let alb_luma = (albedo[0] * 0.2126 + albedo[1] * 0.7152 + albedo[2] * 0.0722).sqrt();
                    let crev_bias = (0.50 - alb_luma).clamp(0.0, 0.30) * 0.85;
                    let patch = smoothstep(0.30, 0.68, clump + crev_bias + (mat.top_amt - 0.5) * 0.22);
                    let top_m = (slope * mat.top_amt * patch).clamp(0.0, 1.0);
                    if top_m > 0.005 {
                        let tone = 0.74 + (0.5 + c2 * 0.5) * 0.48;
                        albedo = [
                            lerp_f32(albedo[0], (mat.top_lin[0] * tone).min(0.95), top_m),
                            lerp_f32(albedo[1], (mat.top_lin[1] * tone * 1.04).min(0.95), top_m),
                            lerp_f32(albedo[2], (mat.top_lin[2] * tone * 0.92).min(0.95), top_m),
                        ];
                        rough = lerp_f32(rough, 0.93, top_m * 0.85);
                        metal *= 1.0 - top_m * 0.90;
                    }
                }
            }
            // Layered cavity mask (auto geometric concavity + vertex AO + dark crevice darkening)
            if mat.cav_amt > 0.005 {
                let geom_cav = smoothstep(0.05, 0.48, -curv);
                let cav_driver = geom_cav
                    .max((1.0 - vc_lum).clamp(0.0, 1.0))
                    .max((0.28 - (albedo[0] + albedo[1] + albedo[2]) * 0.333).max(0.0) * 2.2);
                let cm = (cav_driver * mat.cav_amt * 1.45).clamp(0.0, 0.90);
                if cm > 0.005 {
                    albedo = [
                        lerp_f32(albedo[0], mat.cav_lin[0], cm),
                        lerp_f32(albedo[1], mat.cav_lin[1], cm),
                        lerp_f32(albedo[2], mat.cav_lin[2], cm),
                    ];
                    rough = lerp_f32(rough, 0.92, cm * 0.6);
                }
            }
            // Curvature-driven convex edge-wear highlight (brightens & subtly polishes bevels, armor edges, stone chips & feather spines)
            if mat.edge_amt > 0.005 {
                let em = (smoothstep(0.07, 0.52, curv) * mat.edge_amt).clamp(0.0, 0.92);
                if em > 0.005 {
                    albedo = [
                        lerp_f32(albedo[0], mat.edge_lin[0], em),
                        lerp_f32(albedo[1], mat.edge_lin[1], em),
                        lerp_f32(albedo[2], mat.edge_lin[2], em),
                    ];
                    rough = lerp_f32(rough, (rough * 0.62).max(0.10), em * 0.55);
                }
            }

            if aov != AovMode::Beauty {
                let mut nv = n;
                if nv.dot(view_dir) < 0.0 { nv = -nv; }
                match aov {
                    AovMode::Normal => {
                        hdr_chunk[lidx] = [nv.x * 0.5 + 0.5, nv.y * 0.5 + 0.5, nv.z * 0.5 + 0.5];
                        fl_chunk[lidx] = 3;
                        continue;
                    }
                    AovMode::Depth => {
                        let cam_z = (wp - eye).dot(cam_fwd);
                        let span = (ctx.depth_far - ctx.depth_near).max(0.2);
                        let d = 1.0 - ((cam_z - ctx.depth_near) / span).clamp(0.0, 1.0);
                        hdr_chunk[lidx] = [d, d, d];
                        fl_chunk[lidx] = 3;
                        continue;
                    }
                    AovMode::UvChecker => {
                        let u_raw = tri.uv[0][0] * b0 + tri.uv[1][0] * b1 + tri.uv[2][0] * b2;
                        let v_raw = tri.uv[0][1] * b0 + tri.uv[1][1] * b1 + tri.uv[2][1] * b2;
                        let cu = (u_raw * 16.0).floor() as i32;
                        let cv = (v_raw * 16.0).floor() as i32;
                        let chk = ((cu + cv) & 1) == 0;
                        let fu = (u_raw * 4.0).fract().abs();
                        let fv = (v_raw * 4.0).fract().abs();
                        let grid = fu.min(1.0 - fu) < 0.04 || fv.min(1.0 - fv) < 0.04;
                        let shade_k = 0.72 + 0.28 * nv.dot(key_dir).max(0.0);
                        let mut c = if chk {
                            [0.82 * u_raw.fract().abs().max(0.25), 0.78, 0.85 * (1.0 - v_raw.fract().abs()).max(0.25)]
                        } else {
                            [0.14, 0.16, 0.22]
                        };
                        if grid {
                            c = [0.98, 0.62, 0.12];
                        }
                        hdr_chunk[lidx] = [c[0] * shade_k, c[1] * shade_k, c[2] * shade_k];
                        fl_chunk[lidx] = 3;
                        continue;
                    }
                    AovMode::Albedo => {
                        hdr_chunk[lidx] = [albedo[0].clamp(0.0, 1.0), albedo[1].clamp(0.0, 1.0), albedo[2].clamp(0.0, 1.0)];
                        fl_chunk[lidx] = 3;
                        continue;
                    }
                    AovMode::Roughness => {
                        let rv = rough.clamp(0.0, 1.0);
                        hdr_chunk[lidx] = [rv, rv, rv];
                        fl_chunk[lidx] = 3;
                        continue;
                    }
                    AovMode::Winding => {
                        let f = 0.42 + 0.58 * nv.dot(view_dir).max(0.0);
                        hdr_chunk[lidx] = if tri.is_backface {
                            [0.95 * f, 0.12 * f, 0.16 * f]
                        } else {
                            [0.12 * f, 0.78 * f, 0.44 * f]
                        };
                        fl_chunk[lidx] = 3;
                        continue;
                    }
                    AovMode::IdMask => {
                        // Deterministic high-contrast Cryptomatte-style flat object ID color
                        let h = tri.obj_idx.wrapping_mul(2654435761) ^ 0x9E37_79B9;
                        let r = (((h >> 0) & 0xFF) as f32 / 255.0) * 0.78 + 0.18;
                        let g = (((h >> 8) & 0xFF) as f32 / 255.0) * 0.78 + 0.18;
                        let b = (((h >> 16) & 0xFF) as f32 / 255.0) * 0.78 + 0.18;
                        hdr_chunk[lidx] = [r, g, b];
                        fl_chunk[lidx] = 3;
                        continue;
                    }
                    AovMode::Clay | AovMode::Wireframe | AovMode::Skeleton => {
                        let ndl = nv.dot(key_dir).max(0.0);
                        let ndv_c = nv.dot(view_dir).max(0.0);
                        let hemi = 0.24 + 0.22 * (nv.y * 0.5 + 0.5);
                        let rim = (1.0 - ndv_c).powi(3) * 0.25;
                        let sh = sm_ref.visibility_n(wp, nv, ndl);
                        let lit = hemi + ndl * (0.45 + 0.55 * sh) * 0.85 + rim;
                        let mut c = [0.64 * lit, 0.60 * lit, 0.56 * lit];
                        if aov == AovMode::Wireframe {
                            let area_abs = (1.0 / tri.inv_area).abs();
                            let e0 = ((tri.sx[2] - tri.sx[1]).hypot(tri.sy[2] - tri.sy[1])).max(1e-4);
                            let e1 = ((tri.sx[0] - tri.sx[2]).hypot(tri.sy[0] - tri.sy[2])).max(1e-4);
                            let e2 = ((tri.sx[1] - tri.sx[0]).hypot(tri.sy[1] - tri.sy[0])).max(1e-4);
                            let d_px = (w0 * area_abs / e0).min(w1 * area_abs / e1).min(w2 * area_abs / e2);
                            let wire_k = 1.0 - smoothstep(0.55, 1.35, d_px);
                            let base_s = [c[0].clamp(0.0, 1.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0)];
                            c = [
                                lerp_f32(base_s[0], 0.04, wire_k),
                                lerp_f32(base_s[1], 0.06, wire_k),
                                lerp_f32(base_s[2], 0.10, wire_k),
                            ];
                            hdr_chunk[lidx] = c;
                            fl_chunk[lidx] = 3;
                            continue;
                        }
                        hdr_chunk[lidx] = c;
                        fl_chunk[lidx] = 2;
                        continue;
                    }
                    AovMode::Weights => {
                        let ndl = nv.dot(key_dir).max(0.0);
                        let lit = 0.42 + 0.58 * (0.35 + 0.65 * ndl);
                        let vc_r = (tri.vc[0][0] * w0 + tri.vc[1][0] * w1 + tri.vc[2][0] * w2).clamp(0.0, 1.0);
                        let vc_g = (tri.vc[0][1] * w0 + tri.vc[1][1] * w1 + tri.vc[2][1] * w2).clamp(0.0, 1.0);
                        let vc_b = (tri.vc[0][2] * w0 + tri.vc[1][2] * w1 + tri.vc[2][2] * w2).clamp(0.0, 1.0);
                        hdr_chunk[lidx] = [vc_r * lit, vc_g * lit, vc_b * lit];
                        fl_chunk[lidx] = 3;
                        continue;
                    }
                    AovMode::Beauty | AovMode::Overdraw => {}
                }
            }
            if n.dot(view_dir) < 0.0 { n = -n; }

            if mat.shade == 2 {
                let face_shade = if has_px_em || mat.em_int > 0.01 {
                    1.0
                } else {
                    let ndl = n.dot(key_dir);
                    if ndl > 0.35 { 1.0 } else if ndl > -0.15 { 0.88 } else { 0.72 }
                };
                let mut r = albedo[0] * face_shade;
                let mut g = albedo[1] * face_shade;
                let mut b = albedo[2] * face_shade;
                if has_px_em {
                    r = px_em_lin[0]; g = px_em_lin[1]; b = px_em_lin[2];
                    em_chunk[lidx] = [px_em_lin[0] * mat.bloom, px_em_lin[1] * mat.bloom, px_em_lin[2] * mat.bloom];
                } else if mat.em_int > 0.01 {
                    // Per-vertex HDR multi-color emission (enables blazing white voxel cores + saturated neon outer shells!)
                    let er = mat.em_lin[0] * vc[0] * mat.em_int;
                    let eg = mat.em_lin[1] * vc[1] * mat.em_int;
                    let eb = mat.em_lin[2] * vc[2] * mat.em_int;
                    r = er; g = eg; b = eb;
                    let min_c = er.min(eg).min(eb);
                    let bk = mat.bloom * 0.82;
                    em_chunk[lidx] = [
                        (er - min_c * 0.30).max(0.0) * bk,
                        (eg - min_c * 0.30).max(0.0) * bk,
                        (eb - min_c * 0.30).max(0.0) * bk,
                    ];
                }
                let mut out_u = [r, g, b];
                let is_hdr_em = has_px_em || mat.em_int > 0.01;
                if is_hdr_em {
                    if let Some(fg) = fog_opt {
                        out_u = apply_height_fog(out_u, (wp - eye).len() * 0.55, wp.y, fg);
                    }
                    hdr_chunk[lidx] = out_u;
                    // Route HDR emissive VFX through ACES tonemap for silky incandescent core roll-off!
                    fl_chunk[lidx] = 2;
                } else {
                    hdr_chunk[lidx] = out_u;
                    fl_chunk[lidx] = 3;
                }
                continue;
            }

            fl_chunk[lidx] = 2;

            if mat.shade == 1 {
                let ndl = n.dot(key_dir);
                let band = if ndl > 0.45 { 1.06 } else if ndl > 0.02 { 0.78 } else { 0.50 };
                let mut r = albedo[0] * band;
                let mut g = albedo[1] * band;
                let mut b = albedo[2] * band;
                if has_px_em {
                    r = px_em_lin[0] * 1.15; g = px_em_lin[1] * 1.15; b = px_em_lin[2] * 1.15;
                    em_chunk[lidx] = [px_em_lin[0] * mat.bloom, px_em_lin[1] * mat.bloom, px_em_lin[2] * mat.bloom];
                } else if mat.em_int > 0.01 {
                    let er = mat.em_lin[0] * mat.em_int * 1.4;
                    let eg = mat.em_lin[1] * mat.em_int * 1.4;
                    let eb = mat.em_lin[2] * mat.em_int * 1.4;
                    r += er; g += eg; b += eb;
                    em_chunk[lidx] = [er * mat.bloom, eg * mat.bloom, eb * mat.bloom];
                }
                hdr_chunk[lidx] = [r, g, b];
                fl_chunk[lidx] = 3;
                continue;
            }

            let ndv = n.dot(view_dir).max(0.001);
            let refl = (n * (2.0 * ndv) - view_dir).norm();
            let env_diff = sample_ibl(n, 0.95, env_ref);
            let env_spec = sample_ibl(refl, rough, env_ref);
            let fres = (1.0 - ndv).powi(5);
            let f0 = [
                lerp_f32(0.04, albedo[0], metal),
                lerp_f32(0.04, albedo[1], metal),
                lerp_f32(0.04, albedo[2], metal),
            ];
            let spec_ibl_k = lerp_f32(1.0, 0.25, rough);
            let irid_view = if mat.iridescence > 0.001 {
                eval_iridescence_rgb(ndv, mat.iridescence)
            } else {
                [1.0, 1.0, 1.0]
            };
            let mut r = 0.0f32;
            let mut g = 0.0f32;
            let mut b = 0.0f32;
            for c in 0..3 {
                let f_ibl = f0[c] + (lerp_f32(1.0, f0[c], rough) - f0[c]) * fres;
                let kd = (1.0 - f_ibl) * (1.0 - metal);
                let val = kd * albedo[c] * env_diff[c] * 0.68 + f_ibl * irid_view[c] * env_spec[c] * spec_ibl_k;
                if c == 0 { r = val; } else if c == 1 { g = val; } else { b = val; }
            }
            if mat.iridescence > 0.001 {
                // Thin-film dielectric Fresnel interference boost (soap bubbles, crystals, anodized armor)
                let film_f = (0.08 + 0.68 * fres) * mat.iridescence * (1.0 - rough * 0.65);
                r += env_spec[0] * irid_view[0] * film_f;
                g += env_spec[1] * irid_view[1] * film_f;
                b += env_spec[2] * irid_view[2] * film_f;
            }
            if mat.sheen > 0.001 {
                // Luminance-coupled grazing microfiber sheen (preserves deep crimson/navy velvet saturation without whiteout)
                let sheen_g = (1.0 - ndv).powf(3.2) * mat.sheen * 0.42;
                let sheen_env = sample_ibl(n, 0.72, env_ref);
                let alb_lum = albedo[0] * 0.299 + albedo[1] * 0.587 + albedo[2] * 0.114;
                let lift = alb_lum * 0.22 + 0.025;
                r += (albedo[0] * 1.25 + lift).min(1.0) * sheen_env[0] * sheen_g;
                g += (albedo[1] * 1.25 + lift).min(1.0) * sheen_env[1] * sheen_g;
                b += (albedo[2] * 1.25 + lift).min(1.0) * sheen_env[2] * sheen_g;
            }

            for (li, l) in lights_ref.iter().enumerate() {
                let (ldir, mut atten) = eval_light_vec(l, wp);
                if atten <= 1e-4 { continue; }
                let ndl_raw = n.dot(ldir);
                let ndl = ndl_raw.max(0.0);
                if li == 0 && l.kind == 0 {
                    atten *= sm_ref.visibility_n(wp, n, ndl.max(0.05));
                }
                if ndl <= 0.0 {
                    // Clean backlit foliage / skin subsurface translucency when light shines through from behind!
                    if mat.sss > 0.01 {
                        let back_view = ((-ldir).dot(view_dir).max(0.0)).powf(2.6);
                        let wrap = ((-ndl_raw) * 0.55 + 0.25) * mat.sss * (0.28 + 0.62 * back_view) * atten;
                        r += albedo[0] * l.col[0] * wrap;
                        g += albedo[1] * l.col[1] * wrap;
                        b += albedo[2] * l.col[2] * wrap;
                    }
                    continue;
                }
                let contrib = eval_pbr_light(n, view_dir, ldir, albedo, rough, metal, l.col, atten);
                r += contrib[0]; g += contrib[1]; b += contrib[2];
                if mat.sss > 0.01 {
                    let back_view = ((-ldir).dot(view_dir).max(0.0)).powf(3.0);
                    let wrap_f = ((ndl + 0.35) / 1.35 * 0.16 + back_view * 0.42) * mat.sss * atten;
                    r += albedo[0] * l.col[0] * wrap_f;
                    g += albedo[1] * l.col[1] * wrap_f;
                    b += albedo[2] * l.col[2] * wrap_f;
                }
                if mat.clearcoat > 0.01 || mat.sheen > 0.001 || mat.iridescence > 0.001 {
                    let hvec = (ldir + view_dir).norm();
                    let ndh = n.dot(hvec).max(0.0);
                    let hdv = hvec.dot(view_dir).max(0.0);
                    if mat.clearcoat > 0.01 {
                        let cc_s = pow_u32(ndh, 180) * mat.clearcoat * (0.14 + 0.86 * (1.0 - hdv).powi(5)) * atten * ndl * 2.4;
                        r += l.col[0] * cc_s; g += l.col[1] * cc_s; b += l.col[2] * cc_s;
                    }
                    if mat.sheen > 0.001 {
                        let sh_k = eval_charlie_sheen(ndh, ndv, ndl, rough, mat.sheen) * atten * ndl * 0.65;
                        let alb_lum = albedo[0] * 0.299 + albedo[1] * 0.587 + albedo[2] * 0.114;
                        let lift = alb_lum * 0.22 + 0.025;
                        r += (albedo[0] * 1.25 + lift).min(1.0) * l.col[0] * sh_k;
                        g += (albedo[1] * 1.25 + lift).min(1.0) * l.col[1] * sh_k;
                        b += (albedo[2] * 1.25 + lift).min(1.0) * l.col[2] * sh_k;
                    }
                    if mat.iridescence > 0.001 {
                        let irid_h = eval_iridescence_rgb(hdv, mat.iridescence);
                        let spec_exp = lerp_f32(140.0, 8.0, rough).round() as u32;
                        let ir_s = pow_u32(ndh, spec_exp) * mat.iridescence * (0.18 + 0.82 * (1.0 - hdv).powi(4)) * (1.0 - rough * 0.65) * atten * ndl * 1.45;
                        r += l.col[0] * irid_h[0] * ir_s;
                        g += l.col[1] * irid_h[1] * ir_s;
                        b += l.col[2] * irid_h[2] * ir_s;
                    }
                }
            }
            if mat.clearcoat > 0.01 {
                // Organic roughness-coupled, energy-conserving clearcoat (avoids artificial plastic/fiberglass glare on curved skin!)
                let cc_rough = lerp_f32(0.06, 0.24, rough);
                let cc_env = sample_ibl(refl, cc_rough, env_ref);
                let cc_f = (0.04 + 0.96 * fres) * mat.clearcoat * lerp_f32(0.55, 0.32, rough);
                let keep_under = 1.0 - cc_f * 0.42;
                r = r * keep_under + cc_env[0] * cc_f;
                g = g * keep_under + cc_env[1] * cc_f;
                b = b * keep_under + cc_env[2] * cc_f;
            }

            let em_factor = if mat.em_mask != 0 && mat.em_int > 0.01 {
                let alb_lum = (albedo[0] * 0.299 + albedo[1] * 0.587 + albedo[2] * 0.114).sqrt();
                match mat.em_mask {
                    1 => smoothstep(mat.em_thresh - 0.12, mat.em_thresh + 0.12, alb_lum),
                    2 => smoothstep(mat.em_thresh + 0.12, mat.em_thresh - 0.12, alb_lum),
                    3 => smoothstep(mat.em_thresh, (mat.em_thresh + 0.25).min(0.99), (1.0 - ndv).powf(1.8)) * 0.55,
                    _ => 1.0,
                }
            } else {
                1.0
            };

            if mat.fresnel > 0.01 {
                // Opaque PBR grazing-angle rim highlight — tinted by emissive color when `e=#hex ei>0` (bioluminescent / cosmic / hologram edges!)
                let rim_k = (1.0 - ndv).powf(2.4) * mat.fresnel * 0.46;
                let rim_env = sample_ibl(n, 0.25, env_ref);
                if mat.em_int > 0.01 && (mat.em_lin[0] + mat.em_lin[1] + mat.em_lin[2]) > 0.01 {
                    let e_gain = (0.35 + mat.em_int * 0.65).min(2.6);
                    let rr = (rim_env[0] * 0.35 + mat.em_lin[0] * e_gain) * rim_k;
                    let rg = (rim_env[1] * 0.35 + mat.em_lin[1] * e_gain) * rim_k;
                    let rb = (rim_env[2] * 0.35 + mat.em_lin[2] * e_gain) * rim_k;
                    r += rr;
                    g += rg;
                    b += rb;
                    if mat.bloom > 0.01 {
                        let bk = mat.bloom * 0.55;
                        em_chunk[lidx][0] += rr * bk;
                        em_chunk[lidx][1] += rg * bk;
                        em_chunk[lidx][2] += rb * bk;
                    }
                } else {
                    r += rim_env[0] * rim_k;
                    g += rim_env[1] * rim_k;
                    b += rim_env[2] * rim_k;
                }
            }

            let tex_has_em_map = mat.tex.as_ref().and_then(|t| t.emissive.as_ref()).is_some();
            if has_px_em {
                let mult = if mat.em_int > 0.01 { mat.em_int } else { 1.8 };
                let er = px_em_lin[0] * vc[0] * mult;
                let eg = px_em_lin[1] * vc[1] * mult;
                let eb = px_em_lin[2] * vc[2] * mult;
                r += er; g += eg; b += eb;
                em_chunk[lidx][0] += er * mat.bloom;
                em_chunk[lidx][1] += eg * mat.bloom;
                em_chunk[lidx][2] += eb * mat.bloom;
                if mat.em_mask == 3 && mat.em_int > 0.01 && em_factor > 0.005 {
                    let fr = mat.em_lin[0] * mat.em_int * 1.4 * em_factor;
                    let fg = mat.em_lin[1] * mat.em_int * 1.4 * em_factor;
                    let fb = mat.em_lin[2] * mat.em_int * 1.4 * em_factor;
                    r += fr; g += fg; b += fb;
                    em_chunk[lidx][0] += fr * mat.bloom * 0.7;
                    em_chunk[lidx][1] += fg * mat.bloom * 0.7;
                    em_chunk[lidx][2] += fb * mat.bloom * 0.7;
                }
            } else if vc_a > 1.05 {
                // Per-vertex PBR HDR emissive boost (e.g. glowing amber shoji windows inside a PBR voxel pagoda!)
                let ve = (vc_a - 1.0).min(12.0);
                let er = albedo[0] * ve;
                let eg = albedo[1] * ve;
                let eb = albedo[2] * ve;
                r += er; g += eg; b += eb;
                let bk = mat.bloom.max(0.65);
                em_chunk[lidx] = [er * bk, eg * bk, eb * bk];
            } else if !tex_has_em_map && mat.em_int > 0.01 && em_factor > 0.005 {
                let er = mat.em_lin[0] * vc[0] * mat.em_int * 2.0 * em_factor;
                let eg = mat.em_lin[1] * vc[1] * mat.em_int * 2.0 * em_factor;
                let eb = mat.em_lin[2] * vc[2] * mat.em_int * 2.0 * em_factor;
                r += er; g += eg; b += eb;
                em_chunk[lidx] = [er * mat.bloom, eg * mat.bloom, eb * mat.bloom];
            }

            let mut out_col = [r, g, b];
            if let Some(fg) = fog_opt {
                out_col = apply_height_fog(out_col, (wp - eye).len(), wp.y, fg);
            }
            hdr_chunk[lidx] = out_col;
        }
    }
}
