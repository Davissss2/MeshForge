use crate::math::{lerp_f32, Mat4, Vec3};
use super::env::{
    bilinear_tap, eval_pbr_light, nearest_idx, pow_u32, sample_backdrop, sample_ibl,
    sample_tap_r, sample_tap_rgb, smoothstep, srgb_to_lin, RenderEnv,
};
use super::shadow::ShadowMap;
use super::{PreparedMat, PreparedTri};

pub(super) struct StripShadeCtx<'a> {
    pub w: usize,
    pub y_start: usize,
    pub band_h: usize,
    pub inv_w_f: f32,
    pub inv_h_f: f32,
    pub aspect: f32,
    pub tan_half_fov: f32,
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
    pub lights: &'a [(bool, Vec3, [f32; 3], f32)],
    pub env: &'a RenderEnv,
    pub sm: &'a ShadowMap,
}

pub(super) fn shade_opaque_strip(
    ctx: &StripShadeCtx<'_>,
    tri_ids: &[u32],
    bary0: &[f32],
    bary1: &[f32],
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
    let eye = ctx.eye;
    let cam_fwd = ctx.cam_fwd;
    let cam_right = ctx.cam_right;
    let cam_up = ctx.cam_up;
    let vp = ctx.vp;
    let key_dir = ctx.key_dir;
    let show_studio_floor = ctx.show_studio_floor;
    let floor_y = ctx.floor_y;
    let scenter = ctx.scenter;
    let srad = ctx.srad;
    let floor_max_r = ctx.floor_max_r;
    let floor_max_r2 = ctx.floor_max_r2;
    let tris_ref = ctx.tris;
    let mats_ref = ctx.mats;
    let lights_ref = ctx.lights;
    let env_ref = ctx.env;
    let sm_ref = ctx.sm;

    for ly in 0..band_h {
        let py = y_start + ly;
        let ndc_y = 1.0 - 2.0 * (py as f32 + 0.5) * inv_h_f;
        let row_off = ly * w;
        for px in 0..w {
            let lidx = row_off + px;
            let ti = tri_ids[lidx];
            if ti == u32::MAX {
                // Backdrop + Reflective Shadow-Catcher Floor (never wasted under opaque geometry!)
                let ndc_x = 2.0 * (px as f32 + 0.5) * inv_w_f - 1.0;
                let ray_dir = (cam_fwd + cam_right * (ndc_x * aspect * tan_half_fov) + cam_up * (ndc_y * tan_half_fov)).norm();
                let bg = sample_backdrop(ray_dir, env_ref);
                let mut col = bg;

                if show_studio_floor && ray_dir.y < -0.002 && eye.y > floor_y {
                    let t_hit = (floor_y - eye.y) / ray_dir.y;
                    if t_hit > 0.05 && t_hit < 80.0 {
                        let hp = eye + ray_dir * t_hit;
                        let dx = hp.x - scenter.x;
                        let dz = hp.z - scenter.z;
                        let d2 = dx * dx + dz * dz;
                        if d2 < floor_max_r2 {
                            let fade = 1.0 - smoothstep(srad * 1.1, floor_max_r, d2.sqrt());
                            if fade > 0.002 {
                                let sh = sm_ref.visibility(hp, 0.82);
                                let floor_base = env_ref.floor_base;
                                let refl_dir = Vec3::new(ray_dir.x, -ray_dir.y, ray_dir.z);
                                let refl = sample_ibl(refl_dir, 0.42, env_ref);
                                let fres = (1.0 - (-ray_dir.y).max(0.0)).powi(4) * 0.24;

                                let mut pt_r = 0.0f32;
                                let mut pt_g = 0.0f32;
                                let mut pt_b = 0.0f32;
                                for &(is_dir, lpos, lcol, lint) in lights_ref {
                                    if !is_dir {
                                        let dv = lpos - hp;
                                        let ld2 = dv.len_sq().max(0.35);
                                        let ndl = (dv.y / ld2.sqrt()).max(0.0);
                                        let a = (lint * ndl) / (1.0 + ld2 * 0.22);
                                        pt_r += lcol[0] * a * 0.35;
                                        pt_g += lcol[1] * a * 0.35;
                                        pt_b += lcol[2] * a * 0.35;
                                    }
                                }
                                let lit = [
                                    floor_base[0] * (0.38 + 0.85 * sh) + refl[0] * fres * sh + pt_r,
                                    floor_base[1] * (0.38 + 0.85 * sh) + refl[1] * fres * sh + pt_g,
                                    floor_base[2] * (0.38 + 0.85 * sh) + refl[2] * fres * sh + pt_b,
                                ];
                                col = [
                                    lerp_f32(bg[0], lit[0], fade),
                                    lerp_f32(bg[1], lit[1], fade),
                                    lerp_f32(bg[2], lit[2], fade),
                                ];
                                let clip = vp.transform_vec4(hp.x, hp.y, hp.z, 1.0);
                                if clip[3] > 0.05 { z_chunk[lidx] = clip[2] / clip[3]; }
                            }
                        }
                    }
                }
                hdr_chunk[lidx] = col;
                continue;
            }

            let tri = &tris_ref[ti as usize];
            if tri.is_outline {
                hdr_chunk[lidx] = [0.0006, 0.0005, 0.0014];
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
            let u = (tri.uv[0][0] * b0 + tri.uv[1][0] * b1 + tri.uv[2][0] * b2) * mat.uv_scale[0];
            let v = (tri.uv[0][1] * b0 + tri.uv[1][1] * b1 + tri.uv[2][1] * b2) * mat.uv_scale[1];

            let mut rough = mat.rough;
            let mut px_em_lin = [0.0f32; 3];
            let mut has_px_em = false;
            let albedo = if let Some(ref tm) = mat.tex {
                if tm.nearest {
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
                        let r_map = tm.roughness[idx] as f32 * INV255;
                        rough = (mat.rough * 0.65 + r_map * 0.35).clamp(0.06, 1.0);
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
                    let tap = bilinear_tap(tm.width, tm.height, u, v);
                    let c = srgb_to_lin(sample_tap_rgb(&tm.albedo, tap));
                    if let Some(ref em_map) = tm.emissive {
                        let raw_em = sample_tap_rgb(em_map, tap);
                        if raw_em[0] > 0.01 || raw_em[1] > 0.01 || raw_em[2] > 0.01 {
                            px_em_lin = srgb_to_lin(raw_em);
                            has_px_em = true;
                        }
                    }
                    if mat.shade != 2 {
                        let r_map = sample_tap_r(&tm.roughness, tap);
                        rough = (mat.rough * 0.65 + r_map * 0.35).clamp(0.06, 1.0);
                        if mat.bump_scale > 0.01 {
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
                }
            } else {
                mat.base_lin
            };

            let view_dir = (eye - wp).norm();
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
                    let er = mat.em_lin[0] * mat.em_int;
                    let eg = mat.em_lin[1] * mat.em_int;
                    let eb = mat.em_lin[2] * mat.em_int;
                    r = (r + er).min(1.0); g = (g + eg).min(1.0); b = (b + eb).min(1.0);
                    em_chunk[lidx] = [er * mat.bloom, eg * mat.bloom, eb * mat.bloom];
                }
                hdr_chunk[lidx] = [r, g, b];
                fl_chunk[lidx] = 3;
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
                lerp_f32(0.04, albedo[0], mat.metal),
                lerp_f32(0.04, albedo[1], mat.metal),
                lerp_f32(0.04, albedo[2], mat.metal),
            ];
            let spec_ibl_k = lerp_f32(1.0, 0.25, rough);
            let mut r = 0.0f32;
            let mut g = 0.0f32;
            let mut b = 0.0f32;
            for c in 0..3 {
                let f_ibl = f0[c] + (lerp_f32(1.0, f0[c], rough) - f0[c]) * fres;
                let kd = (1.0 - f_ibl) * (1.0 - mat.metal);
                let val = kd * albedo[c] * env_diff[c] * 0.68 + f_ibl * env_spec[c] * spec_ibl_k;
                if c == 0 { r = val; } else if c == 1 { g = val; } else { b = val; }
            }

            for (li, &(is_dir, lpos, lcol, lint)) in lights_ref.iter().enumerate() {
                let (ldir, mut atten) = if is_dir {
                    (lpos, lint)
                } else {
                    let dvec = lpos - wp;
                    let ld2 = dvec.len_sq().max(0.25);
                    (dvec * (1.0 / ld2.sqrt()), lint / (1.0 + ld2 * 0.16))
                };
                let ndl = n.dot(ldir).max(0.0);
                if ndl <= 0.0 { continue; }
                if li == 0 && is_dir {
                    atten *= sm_ref.visibility(wp, ndl);
                }
                let contrib = eval_pbr_light(n, view_dir, ldir, albedo, rough, mat.metal, lcol, atten);
                r += contrib[0]; g += contrib[1]; b += contrib[2];
                if mat.clearcoat > 0.01 {
                    let hvec = (ldir + view_dir).norm();
                    let ndh = n.dot(hvec).max(0.0);
                    let cc_s = pow_u32(ndh, 180) * mat.clearcoat * (0.14 + 0.86 * (1.0 - hvec.dot(view_dir).max(0.0)).powi(5)) * atten * ndl * 2.4;
                    r += lcol[0] * cc_s; g += lcol[1] * cc_s; b += lcol[2] * cc_s;
                }
            }
            if mat.clearcoat > 0.01 {
                let cc_env = sample_ibl(refl, 0.06, env_ref);
                let cc_f = (0.04 + 0.96 * fres) * mat.clearcoat * 0.55;
                r += cc_env[0] * cc_f; g += cc_env[1] * cc_f; b += cc_env[2] * cc_f;
            }

            if has_px_em {
                let er = px_em_lin[0] * 1.8;
                let eg = px_em_lin[1] * 1.8;
                let eb = px_em_lin[2] * 1.8;
                r += er; g += eg; b += eb;
                em_chunk[lidx] = [er * mat.bloom, eg * mat.bloom, eb * mat.bloom];
            } else if mat.em_int > 0.01 {
                let er = mat.em_lin[0] * mat.em_int * 2.0;
                let eg = mat.em_lin[1] * mat.em_int * 2.0;
                let eb = mat.em_lin[2] * mat.em_int * 2.0;
                r += er; g += eg; b += eb;
                em_chunk[lidx] = [er * mat.bloom, eg * mat.bloom, eb * mat.bloom];
            }

            hdr_chunk[lidx] = [r, g, b];
        }
    }
}
