use std::f32::consts::{PI, TAU};

use crate::math::{lerp_f32, Mat4, Vec3};
use crate::pool::{parallel_for_chunks_mut, pool_threads};
use crate::render::{apply_cinematic_post_fx, apply_impact_frame_rgba, eval_charlie_sheen, eval_iridescence_rgb, tonemap_rgb, TonemapMode};
use crate::scene::PostFxDef;
use super::bvh::{transform_dir, Tlas};
use super::denoise::{denoise_atrous_demod, pack_guide_alb, pack_guide_n};
use super::{
    bilinear_tap, make_basis, sample_cone, sample_cosine_hemisphere,
    sample_env, sample_nearest_idx, sample_tap_a, sample_tap_r, sample_tap_rgb, smoothstep, srgb_lut,
    srgb_to_lin, EnvParams, PtFog, PtLight, PtMat, Rng,
};

#[inline]
fn hash3_val(ix: i32, iy: i32, iz: i32) -> f32 {
    let mut n = ix.wrapping_mul(374761393)
        .wrapping_add(iy.wrapping_mul(668265263))
        .wrapping_add(iz.wrapping_mul(2147483647)) as u32;
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) & 0xFFFF) as f32 / 65535.0
}

#[inline]
fn fbm3_dissolve(p: Vec3) -> f32 {
    let sample = |q: Vec3| -> f32 {
        let fx = q.x.floor(); let fy = q.y.floor(); let fz = q.z.floor();
        let ix = fx as i32; let iy = fy as i32; let iz = fz as i32;
        let tx = q.x - fx; let ty = q.y - fy; let tz = q.z - fz;
        let ux = tx * tx * (3.0 - 2.0 * tx);
        let uy = ty * ty * (3.0 - 2.0 * ty);
        let uz = tz * tz * (3.0 - 2.0 * tz);
        let c00 = lerp_f32(hash3_val(ix, iy, iz), hash3_val(ix + 1, iy, iz), ux);
        let c10 = lerp_f32(hash3_val(ix, iy + 1, iz), hash3_val(ix + 1, iy + 1, iz), ux);
        let c01 = lerp_f32(hash3_val(ix, iy, iz + 1), hash3_val(ix + 1, iy, iz + 1), ux);
        let c11 = lerp_f32(hash3_val(ix, iy + 1, iz + 1), hash3_val(ix + 1, iy + 1, iz + 1), ux);
        lerp_f32(lerp_f32(c00, c10, uy), lerp_f32(c01, c11, uy), uz)
    };
    sample(p) * 0.65 + sample(p * 2.07 + Vec3::new(13.1, 7.3, 5.9)) * 0.35
}

#[inline]
fn pt_vnoise2(x: f32, y: f32) -> f32 {
    let fx = x.floor();
    let fy = y.floor();
    let ix = fx as i32;
    let iy = fy as i32;
    let tx = x - fx;
    let ty = y - fy;
    let ux = tx * tx * (3.0 - 2.0 * tx);
    let uy = ty * ty * (3.0 - 2.0 * ty);
    let c00 = hash3_val(ix, iy, 17);
    let c10 = hash3_val(ix + 1, iy, 17);
    let c01 = hash3_val(ix, iy + 1, 17);
    let c11 = hash3_val(ix + 1, iy + 1, 17);
    lerp_f32(lerp_f32(c00, c10, ux), lerp_f32(c01, c11, ux), uy)
}

#[inline]
fn smoothstep01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) struct TraceParams<'a> {
    pub w: usize,
    pub h: usize,
    pub spp: u32,
    pub cur_t: f32,
    pub eye: Vec3,
    pub fwd: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub aspect: f32,
    pub tan_hf: f32,
    pub ortho: bool,
    pub ortho_half_h: f32,
    pub dof_aperture: f32,
    pub focus_dist: f32,
    pub floor_y: f32,
    pub floor_max_r2: f32,
    pub scenter: Vec3,
    pub srad: f32,
    pub show_floor: bool,
    pub scene_has_emissive: bool,
    pub alpha: bool,
    pub tonemap: TonemapMode,
    pub tlas: &'a Tlas,
    pub mats: &'a [PtMat],
    pub mat_transparent: &'a [bool],
    pub lights: &'a [PtLight],
    pub fog: Option<PtFog>,
    pub env_params: &'a EnvParams,
    pub post_fx: &'a PostFxDef,
    pub impact_tint: Option<&'a str>,
}

/// Isotropic GGX Visible Normal Distribution Function (VNDF) importance sampling (Heitz 2018).
/// Returns `(sampled_reflect_dir, g1_weight)` with bounded variance and zero grazing fireflies.
#[inline(always)]
fn sample_ggx_vndf(n: Vec3, v: Vec3, rough: f32, u1: f32, u2: f32) -> (Vec3, f32) {
    let alpha = (rough * rough).clamp(0.012, 1.0);
    let (t, b) = make_basis(n);
    let ve = Vec3::new(v.dot(t), v.dot(b), v.dot(n).max(1e-4));
    let vh = Vec3::new(alpha * ve.x, alpha * ve.y, ve.z).norm();
    let lensq = vh.x * vh.x + vh.y * vh.y;
    let t1 = if lensq > 1e-7 {
        let inv = 1.0 / lensq.sqrt();
        Vec3::new(-vh.y * inv, vh.x * inv, 0.0)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let t2 = vh.cross(t1);
    let r = u1.clamp(0.0, 0.999999).sqrt();
    let (sp, cp) = (TAU * u2).sin_cos();
    let p1 = r * cp;
    let mut p2 = r * sp;
    let s = 0.5 * (1.0 + vh.z);
    p2 = (1.0 - s) * (1.0 - p1 * p1).max(0.0).sqrt() + s * p2;
    let nh = t1 * p1 + t2 * p2 + vh * (1.0 - p1 * p1 - p2 * p2).max(0.0).sqrt();
    let ne = Vec3::new(alpha * nh.x, alpha * nh.y, nh.z.max(0.0)).norm();
    let h = (t * ne.x + b * ne.y + n * ne.z).norm();
    let l = (h * (2.0 * v.dot(h)) - v).norm();
    let ndl = n.dot(l).max(0.0);
    if ndl <= 1e-4 {
        return (l, 0.0);
    }
    let a2 = alpha * alpha;
    let g1_l = 2.0 * ndl / (ndl + (a2 + (1.0 - a2) * ndl * ndl).sqrt());
    (l, g1_l.clamp(0.0, 1.0))
}

#[inline]
fn sample_pt_light(l: &PtLight, hp: Vec3, l_weight: f32, rng: &mut Rng) -> (Vec3, f32, f32) {
    match l.kind {
        0 => (sample_cone(l.pos, 0.085, rng), 1e5, l.intensity * l_weight),
        2 => {
            // Softbox disc jitter -> real soft shadows in path tracer!
            let (lt, lb) = make_basis(l.dir);
            let rad = rng.next_f32().sqrt() * l.size * 0.5;
            let (sa, ca) = (rng.next_f32() * TAU).sin_cos();
            let sample_pos = l.pos + lt * (rad * ca) + lb * (rad * sa);
            let dv = sample_pos - hp;
            let d = dv.len().max(0.1);
            let ldir = dv / d;
            let aim_k = ((-ldir).dot(l.dir)).clamp(0.18, 1.0);
            (ldir, d - 0.05, l.intensity * l_weight * aim_k * 1.15 / (1.0 + d * d * 0.14))
        }
        3 => {
            let dv = l.pos - hp;
            let d = dv.len().max(0.1);
            let ldir = dv / d;
            let cos_t = (-ldir).dot(l.dir);
            let cone = smoothstep(l.cos_outer, l.cos_inner, cos_t);
            (ldir, d - 0.05, l.intensity * l_weight * cone * 1.55 / (1.0 + d * d * 0.14))
        }
        _ => {
            let dv = l.pos - hp;
            let d = dv.len().max(0.1);
            (dv / d, d - 0.05, l.intensity * l_weight / (1.0 + d * d * 0.16))
        }
    }
}

#[inline(always)]
fn concentric_disk(u1: f32, u2: f32) -> (f32, f32) {
    let sx = 2.0 * u1 - 1.0;
    let sy = 2.0 * u2 - 1.0;
    if sx == 0.0 && sy == 0.0 {
        return (0.0, 0.0);
    }
    let (r, theta) = if sx.abs() > sy.abs() {
        (sx, (PI * 0.25) * (sy / sx))
    } else {
        (sy, (PI * 0.5) - (PI * 0.25) * (sx / sy))
    };
    let (st, ct) = theta.sin_cos();
    (r * ct, r * st)
}

pub(super) fn trace_and_resolve_rgba(p: &TraceParams<'_>) -> Vec<u8> {
    let w = p.w; let h = p.h; let spp = p.spp; let cur_t = p.cur_t;
    let eye = p.eye; let fwd = p.fwd; let right = p.right; let up = p.up;
    let aspect = p.aspect; let tan_hf = p.tan_hf;
    let ortho = p.ortho; let ortho_half_h = p.ortho_half_h;
    let dof_aperture = p.dof_aperture; let focus_dist = p.focus_dist;
    let floor_y = p.floor_y; let floor_max_r2 = p.floor_max_r2; let scenter = p.scenter; let srad = p.srad;
    let show_floor = p.show_floor; let scene_has_emissive = p.scene_has_emissive; let alpha_mode = p.alpha;
    let tonemap = p.tonemap;
    let tlas = p.tlas; let mats = p.mats; let mat_trans_ref = p.mat_transparent; let lights = p.lights; let fog_opt = p.fog; let env_params = p.env_params;

    let threads = pool_threads();
    let tile_rows = 4usize;
    let has_transparent = mat_trans_ref.iter().any(|&t| t);

    let mut hdr = vec![[0.0f32; 3]; w * h];
    let mut alpha_buf = if alpha_mode { vec![0.0f32; w * h] } else { Vec::new() };
    let mut em_buf = if scene_has_emissive { vec![[0.0f32; 3]; w * h] } else { Vec::new() };
    let mut guide_alb = vec![[255u8, 255, 255, 255]; w * h];
    let mut guide_n = vec![[0i8, 127, 0, 127]; w * h];
    let mut guide_z = vec![f32::INFINITY; w * h];
    let mut guide_sem = vec![0.0f32; w * h];
    let has_dof = dof_aperture > 0.0005;
    let mut coc_buf = if has_dof { vec![0.0f32; w * h] } else { Vec::new() };

    let tlas_ref = &tlas;
    let mats_ref = &mats;
    let lights_ref = &lights;
    let env_ref = &env_params;

    let mut tile_list: Vec<(usize, &mut [[f32; 3]], Option<&mut [f32]>, Option<&mut [[f32; 3]]>, &mut [[u8; 4]], &mut [[i8; 4]], &mut [f32], &mut [f32], Option<&mut [f32]>)> = Vec::new();
    let mut a_iter = if alpha_mode { Some(alpha_buf.chunks_mut(tile_rows * w)) } else { None };
    let mut em_iter = if scene_has_emissive { Some(em_buf.chunks_mut(tile_rows * w)) } else { None };
    let mut coc_iter = if has_dof { Some(coc_buf.chunks_mut(tile_rows * w)) } else { None };
    for (i, ((((hc, ga), gn), gz), gs)) in hdr
        .chunks_mut(tile_rows * w)
        .zip(guide_alb.chunks_mut(tile_rows * w))
        .zip(guide_n.chunks_mut(tile_rows * w))
        .zip(guide_z.chunks_mut(tile_rows * w))
        .zip(guide_sem.chunks_mut(tile_rows * w))
        .enumerate()
    {
        let ac = a_iter.as_mut().and_then(|it| it.next());
        let ec = em_iter.as_mut().and_then(|it| it.next());
        let cc = coc_iter.as_mut().and_then(|it| it.next());
        tile_list.push((i * tile_rows, hc, ac, ec, ga, gn, gz, gs, cc));
    }

    parallel_for_chunks_mut(&mut tile_list, 1, |_, slot| {
        let (start_y, hdr_c, a_c_opt, em_c_opt, ga_c, gn_c, gz_c, gs_c, coc_c_opt) = &mut slot[0];
        let start_y = *start_y;
        let band_h = hdr_c.len() / w;
        for ly in 0..band_h {
                        let py = start_y + ly;
                        for px in 0..w {
                            let mut rng = Rng(((py * 73856093) ^ (px * 19349663) ^ 0x9e3779b9) as u32);
                            let mut acc = [0.0f32; 3];
                            let mut em_acc = [0.0f32; 3];
                            let mut alb_acc = [0.0f32; 3];
                            let mut n_acc = Vec3::ZERO;
                            let mut z_acc = 0.0f32;
                            let mut rough_acc = 0.0f32;
                            let mut alb_hits = 0.0f32;
                            let mut first_n = Vec3::new(0.0, 1.0, 0.0);
                            let mut first_z = f32::INFINITY;
                            let mut coc_acc = 0.0f32;
                            let mut sky_misses = 0u32;
                            let mut geo_hits = 0u32;
                            let mut actual_spp = 0u32;
                            // Cranley-Patterson R2 low-discrepancy pixel + lens jitter + Welford adaptive variance tracking
                            let cp_x = rng.next_f32();
                            let cp_y = rng.next_f32();
                            let cp_lx = rng.next_f32();
                            let cp_ly = rng.next_f32();
                            let mut lum_mean = 0.0f32;
                            let mut lum_m2 = 0.0f32;
                            const R2_A1: f32 = 0.75487767;
                            const R2_A2: f32 = 0.56984029;
                            const LENS_A1: f32 = 0.61803399;
                            const LENS_A2: f32 = 0.32471796;

                            for s in 0..spp {
                                actual_spp += 1;
                                let sf = (s + 1) as f32;
                                let jx = (cp_x + R2_A1 * sf).fract();
                                let jy = (cp_y + R2_A2 * sf).fract();
                                let nx = 2.0 * (px as f32 + jx) / w as f32 - 1.0;
                                let ny = 1.0 - 2.0 * (py as f32 + jy) / h as f32;
                                let (mut ro, mut rd) = if ortho {
                                    (
                                        eye + right * (nx * aspect * ortho_half_h) + up * (ny * ortho_half_h),
                                        fwd,
                                    )
                                } else {
                                    let mut o = eye;
                                    let mut d = (fwd + right * (nx * aspect * tan_hf) + up * (ny * tan_hf)).norm();
                                    if has_dof {
                                        let lu = (cp_lx + LENS_A1 * sf).fract();
                                        let lv = (cp_ly + LENS_A2 * sf).fract();
                                        let (dx, dy) = concentric_disk(lu, lv);
                                        let focal_pt = eye + d * (focus_dist / d.dot(fwd).max(0.25));
                                        o = eye + right * (dx * dof_aperture) + up * (dy * dof_aperture);
                                        d = (focal_pt - o).norm();
                                    }
                                    (o, d)
                                };

                                let mut throughput = [1.0f32; 3];
                                let mut rad = [0.0f32; 3];

                                for bounce in 0..6u32 {
                                    let mesh_hit = tlas_ref.intersect(ro, rd, 1e6, bounce == 0);
                                    let mut floor_t = f32::INFINITY;
                                    let mut floor_d2 = 0.0f32;
                                    if show_floor && rd.y < -1e-4 && ro.y > floor_y {
                                        let tf = (floor_y - ro.y) / rd.y;
                                        if tf > 1e-4 && tf < mesh_hit.map(|h| h.t).unwrap_or(1e6) {
                                            let fx = ro.x + rd.x * tf - scenter.x;
                                            let fz = ro.z + rd.z * tf - scenter.z;
                                            let d2 = fx * fx + fz * fz;
                                            if d2 < floor_max_r2 {
                                                floor_t = tf;
                                                floor_d2 = d2;
                                            }
                                        }
                                    }

                                    if floor_t.is_finite() {
                                        let hp = ro + rd * floor_t;
                                        let n = Vec3::new(0.0, 1.0, 0.0);
                                        let dist_xz = floor_d2.sqrt();
                                        let fade = 1.0 - smoothstep(srad * 1.15, srad * 3.8 + 2.5, dist_xz);
                                        if bounce == 0 {
                                            let bg = sample_env(rd, env_ref, true);
                                            for c in 0..3 { rad[c] += throughput[c] * (1.0 - fade) * bg[c]; }
                                            if fade < 0.005 { sky_misses += 1; break; }
                                            for c in 0..3 { throughput[c] *= fade; }
                                            if s == 0 { first_n = n; first_z = floor_t; }
                                            n_acc = n_acc + n;
                                            z_acc += floor_t;
                                            for c in 0..3 { alb_acc[c] += env_ref.floor_col[c]; }
                                            rough_acc += 0.55;
                                            alb_hits += 1.0;
                                        } else if fade < 0.01 {
                                            let bg = sample_env(rd, env_ref, false);
                                            for c in 0..3 { rad[c] += throughput[c] * bg[c]; }
                                            break;
                                        }
                                        let floor_col = env_ref.floor_col;
                                        let n_lights = lights_ref.len();
                                        let (l_start, l_end, l_weight) = if bounce >= 1 && n_lights > 1 {
                                            let pick = ((rng.next_f32() * n_lights as f32) as usize).min(n_lights - 1);
                                            (pick, pick + 1, n_lights as f32)
                                        } else {
                                            (0, n_lights, 1.0)
                                        };
                                        for l in &lights_ref[l_start..l_end] {
                                            let (ldir, max_d, atten) = sample_pt_light(l, hp, l_weight, &mut rng);
                                            if atten <= 1e-4 { continue; }
                                            let ndl = n.dot(ldir).max(0.0);
                                            let occluded = if ndl > 0.0 {
                                                if has_transparent {
                                                    tlas_ref.occluded_alpha_aware(hp + n * 0.002, ldir, max_d, mat_trans_ref, mats_ref)
                                                } else {
                                                    tlas_ref.occluded_opaque(hp + n * 0.002, ldir, max_d)
                                                }
                                            } else {
                                                true
                                            };
                                            if ndl > 0.0 && !occluded {
                                                let k = atten * ndl / PI;
                                                for c in 0..3 { rad[c] += throughput[c] * floor_col[c] * l.col[c] * k; }
                                            }
                                        }
                                        let fres = (1.0 - (-rd.y).max(0.0)).powi(4) * 0.26;
                                        if rng.next_f32() < fres {
                                            rd = sample_cone(Vec3::new(rd.x, -rd.y, rd.z), 0.14, &mut rng);
                                            for c in 0..3 { throughput[c] *= 0.6; }
                                        } else {
                                            rd = sample_cosine_hemisphere(n, &mut rng);
                                            for c in 0..3 { throughput[c] *= floor_col[c]; }
                                        }
                                        ro = hp + n * 0.002;
                                        if bounce >= 2 {
                                            let p = throughput[0].max(throughput[1]).max(throughput[2]).clamp(0.15, 0.92);
                                            if rng.next_f32() > p { break; }
                                            for c in 0..3 { throughput[c] /= p; }
                                        }
                                        continue;
                                    }

                                    let Some(hit) = mesh_hit else {
                                        if bounce == 0 {
                                            sky_misses += 1;
                                            if has_dof { coc_acc += dof_aperture * 1.1; }
                                            if alpha_mode { break; }
                                        }
                                        let bg = sample_env(rd, env_ref, bounce == 0);
                                        for c in 0..3 { rad[c] += throughput[c] * bg[c]; }
                                        break;
                                    };
                                    if bounce == 0 { geo_hits += 1; }

                                let inst = &tlas_ref.instances[hit.inst_idx as usize];
                                let tr = &inst.blas.shades[hit.tri_idx as usize];
                                let (t_hit, u_b, v_b) = (hit.t, hit.u, hit.v);
                                let w_b = 1.0 - u_b - v_b;
                                let hp = ro + rd * t_hit;
                                let n_obj = tr.n0 * w_b + tr.n1 * u_b + tr.n2 * v_b;
                                let raw_gn = Mat4::transform_normal_with(&inst.normal_mat, n_obj);
                                let front_face = raw_gn.dot(rd) < 0.0;
                                let gn = if front_face { raw_gn } else { -raw_gn };
                                let mut n = gn;

                                let mat = &mats_ref[inst.mat_idx];
                                let uu = (tr.uv0[0] * w_b + tr.uv1[0] * u_b + tr.uv2[0] * v_b) * mat.uv_scale[0];
                                let vv = (tr.uv0[1] * w_b + tr.uv1[1] * u_b + tr.uv2[1] * v_b) * mat.uv_scale[1];

                                // Translucent / Additive AAA VFX pass-through emission (bilinear filtered + vertex-color tint!)
                                if let Some(ref vf) = mat.vfx {
                                    let fw = vf.width as usize;
                                    let fh = vf.height as usize;
                                    let fx = uu.clamp(0.0, 0.9999) * (fw - 1) as f32;
                                    let fy = vv.clamp(0.0, 0.9999) * (fh - 1) as f32;
                                    let x0 = (fx as usize).min(fw - 1);
                                    let y0 = (fy as usize).min(fh - 1);
                                    let x1 = (x0 + 1).min(fw - 1);
                                    let y1 = (y0 + 1).min(fh - 1);
                                    let tx = fx - x0 as f32;
                                    let ty = fy - y0 as f32;
                                    let p00 = y0 * fw + x0;
                                    let p10 = y0 * fw + x1;
                                    let p01 = y1 * fw + x0;
                                    let p11 = y1 * fw + x1;
                                    let w00 = (1.0 - tx) * (1.0 - ty);
                                    let w10 = tx * (1.0 - ty);
                                    let w01 = (1.0 - tx) * ty;
                                    let w11 = tx * ty;
                                    let a = (vf.rgba[p00 * 4 + 3] as f32 * w00
                                        + vf.rgba[p10 * 4 + 3] as f32 * w10
                                        + vf.rgba[p01 * 4 + 3] as f32 * w01
                                        + vf.rgba[p11 * 4 + 3] as f32 * w11) / 255.0;
                                    if a > 0.004 {
                                        let vc_f = [
                                            tr.vc0[0] * w_b + tr.vc1[0] * u_b + tr.vc2[0] * v_b,
                                            tr.vc0[1] * w_b + tr.vc1[1] * u_b + tr.vc2[1] * v_b,
                                            tr.vc0[2] * w_b + tr.vc1[2] * u_b + tr.vc2[2] * v_b,
                                        ];
                                        for c in 0..3 {
                                            let rgb_c = vf.hdr_emissive[p00][c] * w00
                                                + vf.hdr_emissive[p10][c] * w10
                                                + vf.hdr_emissive[p01][c] * w01
                                                + vf.hdr_emissive[p11][c] * w11;
                                            let contrib = throughput[c] * rgb_c * vc_f[c] * a;
                                            rad[c] += contrib;
                                            if bounce == 0 { em_acc[c] += contrib * 0.7; }
                                        }
                                        if !mat.vfx_add {
                                            for c in 0..3 { throughput[c] *= 1.0 - a; }
                                        }
                                    }
                                    ro = hp + rd * 0.0025;
                                    continue;
                                }

                                // Procedural Sakuga / Ribbon / Energy VFX Shader (full parity with rasterizer Pass-2!)
                                if mat.has_vfx_shader {
                                    let (u0, v0) = if mat.uv_swap { (vv, uu) } else { (uu, vv) };
                                    let su = u0 + mat.uv_scroll[0] * cur_t;
                                    let sv = v0 + mat.uv_scroll[1] * cur_t;
                                    let mut uv_mask = mat.opacity;
                                    let mut streak_boost = 1.0f32;
                                    let mut wisp_shift = 0.0f32;
                                    let c0 = mat.clip_u[0];
                                    let c1 = mat.clip_u[1];
                                    let u_local = if c0 > 1e-4 || c1 < 0.9999 {
                                        let span = (c1 - c0).max(1e-4);
                                        let soft = (span * 0.14).clamp(0.025, 0.08);
                                        if c0 > 1e-4 { uv_mask *= smoothstep01((u0 - c0) / soft); }
                                        if c1 < 0.9999 { uv_mask *= smoothstep01((c1 - u0) / soft); }
                                        ((u0 - c0) / span).clamp(0.0, 1.0)
                                    } else { u0 };
                                    if mat.fade_u[0] > 1e-4 { uv_mask *= smoothstep01(u_local / mat.fade_u[0]); }
                                    if mat.fade_u[1] > 1e-4 { uv_mask *= smoothstep01((1.0 - u_local) / mat.fade_u[1]); }
                                    if mat.fade_v[0] > 1e-4 { uv_mask *= smoothstep01(v0 / mat.fade_v[0]); }
                                    if mat.fade_v[1] > 1e-4 { uv_mask *= smoothstep01((1.0 - v0) / mat.fade_v[1]); }
                                    if mat.fade_r[0] > 1e-4 || mat.fade_r[1] > 1e-4 {
                                        let rad_r = ((u0 - 0.5).hypot(v0 - 0.5) * 2.0).clamp(0.0, 1.5);
                                        if mat.fade_r[0] > 1e-4 { uv_mask *= smoothstep01(rad_r / mat.fade_r[0]); }
                                        if mat.fade_r[1] > 1e-4 { uv_mask *= smoothstep01((1.0 - rad_r) / mat.fade_r[1]); }
                                    }
                                    if mat.streaks[1] > 1e-4 && uv_mask > 0.003 {
                                        let f = mat.streaks[0].max(1.0);
                                        let amt = mat.streaks[1].clamp(0.0, 1.0);
                                        let warp_v = (pt_vnoise2(su * 2.4 - cur_t * 1.3, sv * 3.1 + 1.7) - 0.5) * 0.34;
                                        let warp_u = (pt_vnoise2(su * 1.8 + 4.3, sv * 4.2 - cur_t * 1.1) - 0.5) * 0.16;
                                        let v_w = sv + warp_v;
                                        let u_w = su + warp_u;
                                        let n_fil1 = pt_vnoise2(u_w * 1.35 - cur_t * 1.9, v_w * f * 1.55);
                                        let n_fil2 = pt_vnoise2(u_w * 2.9 - cur_t * 2.6 + 5.1, v_w * f * 3.1 + 2.3);
                                        let ridge1 = (1.0 - (n_fil1 * 2.0 - 1.0).abs()).powf(2.1);
                                        let ridge2 = (1.0 - (n_fil2 * 2.0 - 1.0).abs()).powf(1.8);
                                        let spine = (1.0 - ((v0 - 0.50).abs() * 2.2).clamp(0.0, 1.0)).powf(1.6);
                                        let band = (ridge1 * 0.56 + ridge2 * 0.26 + spine * 0.30).clamp(0.0, 1.0);
                                        uv_mask *= lerp_f32(1.0, band, amt);
                                        streak_boost = 1.0 + (ridge1 * 0.72 + spine * 0.28) * amt * 0.68;
                                        wisp_shift += (1.0 - band) * amt * 0.38;
                                    }
                                    if mat.alpha_noise[1] > 1e-4 && uv_mask > 0.003 {
                                        let sc = mat.alpha_noise[0].max(0.5);
                                        let amt = mat.alpha_noise[1].clamp(0.0, 1.0);
                                        let n1 = pt_vnoise2(su * sc, sv * sc - cur_t * 1.1);
                                        let n2 = pt_vnoise2(su * sc * 2.1 + 3.7, sv * sc * 2.1 - cur_t * 1.9);
                                        let wisp = smoothstep01(((n1 * 0.65 + n2 * 0.35) - 0.18) / 0.68);
                                        uv_mask *= lerp_f32(1.0, wisp, amt);
                                        wisp_shift += (1.0 - wisp) * amt * 0.32;
                                    }
                                    if mat.erode[0] > 1e-4 && uv_mask > 0.003 {
                                        let amp = mat.erode[0].clamp(0.0, 1.0);
                                        let fq = mat.erode[1].max(1.0);
                                        let te = cur_t;
                                        let wu = (pt_vnoise2(su * fq * 0.42 - te * 1.5, sv * fq * 0.85 + 2.1) - 0.5) * 0.46;
                                        let wv = (pt_vnoise2(su * fq * 0.55 + 6.7 - te * 1.8, sv * fq * 0.92 - 3.3) - 0.5) * 0.58;
                                        let e1 = pt_vnoise2((su + wu) * fq * 0.58 - te * 2.4, (sv + wv) * fq * 1.55);
                                        let e2 = pt_vnoise2((su - wu * 0.6) * fq * 1.35 - te * 3.8 + 4.3, (sv - wv * 0.75) * fq * 3.0 + 1.9);
                                        let e3 = pt_vnoise2(su * fq * 2.95 - te * 5.2 + 9.7, (sv + wv * 0.4) * fq * 5.2 - 3.1);
                                        let ridge = (1.0 - (e2 * 2.0 - 1.0).abs()).powf(1.55);
                                        let fbm = (e1 * 0.46 + ridge * 0.36 + e3 * 0.18).clamp(0.0, 1.0);
                                        let edge_d = (1.0 - uv_mask).clamp(0.0, 1.0);
                                        let raw_m = (uv_mask - (1.0 - fbm) * amp * (0.30 + 1.05 * edge_d)).clamp(0.0, 1.0);
                                        let sharp_m = smoothstep01((raw_m - 0.05 * amp) / (1.0 - 0.28 * amp).max(0.25));
                                        uv_mask = lerp_f32(raw_m, sharp_m, amp * 0.72);
                                        wisp_shift += ((1.0 - fbm) * 0.72 + (1.0 - uv_mask) * 0.28) * amp * 0.82;
                                    }
                                    if mat.alpha_cut[0] > 1e-4 && uv_mask > 0.003 {
                                        uv_mask = smoothstep01((uv_mask - mat.alpha_cut[0].clamp(0.01, 0.95)) / mat.alpha_cut[1].clamp(0.005, 0.45));
                                    }
                                    let ndv_fx = n.dot(-rd).abs().clamp(0.0, 1.0);
                                    let fres_rim = (1.0 - ndv_fx).powf(2.4);
                                    if mat.fresnel_fade > 0.005 {
                                        uv_mask *= ndv_fx.powf(mat.fresnel_fade);
                                    }
                                    let mut dissolve_edge = 0.0f32;
                                    if mat.dissolve[0] > 0.005 && uv_mask > 0.004 {
                                        let d_amt = mat.dissolve[0].clamp(0.0, 1.0);
                                        let d_freq = mat.dissolve[1].max(0.5);
                                        let d_edge = mat.dissolve[2].clamp(0.01, 0.35);
                                        let nval = fbm3_dissolve(hp * d_freq);
                                        if nval < d_amt {
                                            uv_mask = 0.0;
                                        } else if nval < d_amt + d_edge {
                                            let band = 1.0 - ((nval - d_amt) / d_edge).clamp(0.0, 1.0);
                                            dissolve_edge = band * band;
                                        }
                                    }
                                    if uv_mask > 0.004 {
                                        let vc_f = [
                                            tr.vc0[0] * w_b + tr.vc1[0] * u_b + tr.vc2[0] * v_b,
                                            tr.vc0[1] * w_b + tr.vc1[1] * u_b + tr.vc2[1] * v_b,
                                            tr.vc0[2] * w_b + tr.vc1[2] * u_b + tr.vc2[2] * v_b,
                                        ];
                                        let (mut rgb, tex_a) = if let Some(ref tm) = mat.tex {
                                            let tap = bilinear_tap(tm.width, tm.height, su, sv);
                                            let a_lin = srgb_to_lin(sample_tap_rgb(&tm.albedo, tap));
                                            let e_lin = tm.emissive.as_ref().map(|eb| srgb_to_lin(sample_tap_rgb(eb, tap))).unwrap_or([0.0; 3]);
                                            let em_k = mat.em_int.max(0.65);
                                            let c = [
                                                a_lin[0] * mat.base[0] + (e_lin[0] + a_lin[0] * mat.emissive[0]) * em_k,
                                                a_lin[1] * mat.base[1] + (e_lin[1] + a_lin[1] * mat.emissive[1]) * em_k,
                                                a_lin[2] * mat.base[2] + (e_lin[2] + a_lin[2] * mat.emissive[2]) * em_k,
                                            ];
                                            let ma = if mat.tex_has_alpha {
                                                let raw_a = sample_tap_a(&tm.albedo, tap);
                                                if mat.alpha_cut[0] > 1e-4 {
                                                    smoothstep01((raw_a - mat.alpha_cut[0].clamp(0.05, 0.95)) / mat.alpha_cut[1].clamp(0.005, 0.25))
                                                } else {
                                                    raw_a
                                                }
                                            } else {
                                                a_lin[0].max(a_lin[1]).max(a_lin[2]).max(e_lin[0].max(e_lin[1]).max(e_lin[2])).sqrt().clamp(0.0, 1.0)
                                            };
                                            (c, ma)
                                        } else if mat.ramp_stops >= 2 {
                                            let base_rt = match mat.ramp_mode {
                                                1 => v0.clamp(0.0, 1.0),
                                                2 => u0.clamp(0.0, 1.0),
                                                3 => ((u0 - 0.5).hypot(v0 - 0.5) * 2.0).clamp(0.0, 1.0),
                                                4 => fres_rim.clamp(0.0, 1.0),
                                                _ => ((v0 - 0.5).abs() * 2.0).clamp(0.0, 1.0),
                                            };
                                            let rt = (base_rt + wisp_shift * 0.55).clamp(0.0, 1.0);
                                            let rc = if mat.ramp_stops == 2 {
                                                [
                                                    lerp_f32(mat.ramp_cols[0][0], mat.ramp_cols[1][0], rt),
                                                    lerp_f32(mat.ramp_cols[0][1], mat.ramp_cols[1][1], rt),
                                                    lerp_f32(mat.ramp_cols[0][2], mat.ramp_cols[1][2], rt),
                                                ]
                                            } else if rt < 0.45 {
                                                let k = rt / 0.45;
                                                [
                                                    lerp_f32(mat.ramp_cols[0][0], mat.ramp_cols[1][0], k),
                                                    lerp_f32(mat.ramp_cols[0][1], mat.ramp_cols[1][1], k),
                                                    lerp_f32(mat.ramp_cols[0][2], mat.ramp_cols[1][2], k),
                                                ]
                                            } else {
                                                let k = (rt - 0.45) / 0.55;
                                                [
                                                    lerp_f32(mat.ramp_cols[1][0], mat.ramp_cols[2][0], k),
                                                    lerp_f32(mat.ramp_cols[1][1], mat.ramp_cols[2][1], k),
                                                    lerp_f32(mat.ramp_cols[1][2], mat.ramp_cols[2][2], k),
                                                ]
                                            };
                                            let core_hot = (1.30 - 0.45 * rt) * (0.45 + mat.em_int * 1.65);
                                            ([rc[0] * core_hot, rc[1] * core_hot, rc[2] * core_hot], 1.0)
                                        } else if mat.volumetric > 0.01 && !mat.vfx_add {
                                            // Lit volumetric smoke/explosion/cloud scattering (matches rasterizer Pass-2 parity!)
                                            let vk = mat.volumetric.clamp(0.0, 1.0);
                                            let ndl_wrap = ((n.dot(env_ref.sun_dir) + 0.55) / 1.55).clamp(0.0, 1.0);
                                            let back_hg = (rd.dot(env_ref.sun_dir)).max(0.0).powf(3.6) * (0.35 + 0.65 * fres_rim);
                                            let lit = [
                                                0.18 + env_ref.sun_col[0] * (ndl_wrap * 0.65 + back_hg * 0.55),
                                                0.20 + env_ref.sun_col[1] * (ndl_wrap * 0.65 + back_hg * 0.55),
                                                0.24 + env_ref.sun_col[2] * (ndl_wrap * 0.65 + back_hg * 0.55),
                                            ];
                                            let core_heat = ((1.0 - fres_rim).powf(1.6) * (0.45 + 0.55 * vc_f[1])).clamp(0.0, 1.0);
                                            let em_k = core_heat * mat.em_int * 1.15;
                                            ([
                                                mat.base[0] * lerp_f32(1.0, lit[0], vk) + mat.emissive[0] * em_k,
                                                mat.base[1] * lerp_f32(1.0, lit[1], vk) + mat.emissive[1] * em_k,
                                                mat.base[2] * lerp_f32(1.0, lit[2], vk) + mat.emissive[2] * em_k,
                                            ], 1.0)
                                        } else {
                                            let em_k = mat.em_int.max(0.0);
                                            let f_boost = 1.0 + fres_rim * mat.fresnel;
                                            ([
                                                (mat.base[0] + mat.emissive[0] * em_k) * f_boost,
                                                (mat.base[1] + mat.emissive[1] * em_k) * f_boost,
                                                (mat.base[2] + mat.emissive[2] * em_k) * f_boost,
                                            ], 1.0)
                                        };
                                        if dissolve_edge > 0.005 {
                                            let dk = dissolve_edge * mat.dissolve_int;
                                            rgb[0] += mat.dissolve_lin[0] * dk;
                                            rgb[1] += mat.dissolve_lin[1] * dk;
                                            rgb[2] += mat.dissolve_lin[2] * dk;
                                        }
                                        let a = (uv_mask * tex_a).clamp(0.0, 1.0);
                                        for c in 0..3 {
                                            let vc_mul = if mat.volumetric > 0.01 && !mat.vfx_add { 1.0 } else { vc_f[c] };
                                            let contrib = throughput[c] * rgb[c] * vc_mul * a * streak_boost;
                                            rad[c] += contrib;
                                            if bounce == 0 && mat.bloom > 0.005 {
                                                em_acc[c] += contrib * mat.bloom * 0.65;
                                            }
                                        }
                                        if !mat.vfx_add {
                                            for c in 0..3 { throughput[c] *= 1.0 - a; }
                                        }
                                    }
                                    ro = hp + rd * 0.0025;
                                    continue;
                                }

                                // Crisp PBR alpha-tested botanical foliage card cutout (passes ray cleanly through transparent border!)
                                if mat.alpha_test > 0.005 {
                                    if let Some(ref tm) = mat.tex {
                                        let tap = bilinear_tap(tm.width, tm.height, uu, vv);
                                        if sample_tap_a(&tm.albedo, tap) < mat.alpha_test {
                                            ro = hp + rd * 0.0025;
                                            continue;
                                        }
                                    }
                                }

                                // Procedural 3D Burning Dissolve (cutout + glowing ember edge band)
                                if mat.dissolve[0] > 0.005 {
                                    let d_amt = mat.dissolve[0].clamp(0.0, 1.0);
                                    let d_freq = mat.dissolve[1].max(0.5);
                                    let d_edge = mat.dissolve[2].clamp(0.01, 0.35);
                                    let nval = fbm3_dissolve(hp * d_freq);
                                    if nval < d_amt {
                                        ro = hp + rd * 0.0025;
                                        continue;
                                    }
                                    if nval < d_amt + d_edge {
                                        let band = 1.0 - ((nval - d_amt) / d_edge).clamp(0.0, 1.0);
                                        let g = band * band * mat.dissolve_int;
                                        let er = mat.dissolve_lin[0] * g;
                                        let eg = mat.dissolve_lin[1] * g;
                                        let eb = mat.dissolve_lin[2] * g;
                                        rad[0] += throughput[0] * er;
                                        rad[1] += throughput[1] * eg;
                                        rad[2] += throughput[2] * eb;
                                        if bounce == 0 && mat.bloom > 0.005 {
                                            em_acc[0] += er * mat.bloom;
                                            em_acc[1] += eg * mat.bloom;
                                            em_acc[2] += eb * mat.bloom;
                                        }
                                    }
                                }

                                // Volumetric Smoke / Cloud Wrapped Backlit Silver-Lining Boost
                                if mat.volumetric > 0.01 {
                                    let vk = mat.volumetric;
                                    let view_d = -rd;
                                    let ndv_v = n.dot(view_d).abs().clamp(0.0, 1.0);
                                    let rim = (1.0 - ndv_v).powf(2.2) * vk * 0.45;
                                    let back = (rd.dot(env_ref.sun_dir)).max(0.0).powf(3.2) * vk * 0.55;
                                    for c in 0..3 {
                                        rad[c] += throughput[c] * mat.base[c] * env_ref.sun_col[c] * (rim + back);
                                    }
                                }

                                let mut rough = mat.rough;
                                let mut px_em = [0.0f32; 3];
                                let vc = [
                                    tr.vc0[0] * w_b + tr.vc1[0] * u_b + tr.vc2[0] * v_b,
                                    tr.vc0[1] * w_b + tr.vc1[1] * u_b + tr.vc2[1] * v_b,
                                    tr.vc0[2] * w_b + tr.vc1[2] * u_b + tr.vc2[2] * v_b,
                                ];
                                let mut albedo = if let Some(ref tm) = mat.tex {
                                    if mat.triplanar {
                                        let ax = gn.x.abs().powi(4);
                                        let ay = gn.y.abs().powi(4);
                                        let az = gn.z.abs().powi(4);
                                        let inv_s = 1.0 / (ax + ay + az).max(1e-5);
                                        let (wx, wy, wz) = (ax * inv_s, ay * inv_s, az * inv_s);
                                        let (su, sv) = (mat.uv_scale[0] * 0.5, mat.uv_scale[1] * 0.5);
                                        let tx = bilinear_tap(tm.width, tm.height, hp.z * su, hp.y * sv);
                                        let ty = bilinear_tap(tm.width, tm.height, hp.x * su, hp.z * sv);
                                        let tz = bilinear_tap(tm.width, tm.height, hp.x * su, hp.y * sv);
                                        let cx = sample_tap_rgb(&tm.albedo, tx);
                                        let cy = sample_tap_rgb(&tm.albedo, ty);
                                        let cz = sample_tap_rgb(&tm.albedo, tz);
                                        let alb = srgb_to_lin([
                                            cx[0] * wx + cy[0] * wy + cz[0] * wz,
                                            cx[1] * wx + cy[1] * wy + cz[1] * wz,
                                            cx[2] * wx + cy[2] * wy + cz[2] * wz,
                                        ]);
                                        let r_map = sample_tap_r(&tm.roughness, tx) * wx + sample_tap_r(&tm.roughness, ty) * wy + sample_tap_r(&tm.roughness, tz) * wz;
                                        rough = (mat.rough * 0.65 + r_map * 0.35).clamp(0.008, 1.0);
                                        if mat.bump_scale > 0.01 {
                                            let amp = (mat.bump_scale * 0.58).min(0.65);
                                            let nx_s = sample_tap_rgb(&tm.normal, tx);
                                            let ny_s = sample_tap_rgb(&tm.normal, ty);
                                            let nz_s = sample_tap_rgb(&tm.normal, tz);
                                            let bx = Vec3::new(0.0, (nx_s[1] * 2.0 - 1.0) * amp, (nx_s[0] * 2.0 - 1.0) * amp) * wx;
                                            let by = Vec3::new((ny_s[0] * 2.0 - 1.0) * amp, 0.0, (ny_s[1] * 2.0 - 1.0) * amp) * wy;
                                            let bz = Vec3::new((nz_s[0] * 2.0 - 1.0) * amp, (nz_s[1] * 2.0 - 1.0) * amp, 0.0) * wz;
                                            let perturbed = (gn + bx + by + bz).norm();
                                            if perturbed.dot(-rd) > 0.02 { n = perturbed; }
                                        }
                                        alb
                                    } else if tm.nearest {
                                        let i = sample_nearest_idx(tm.width, tm.height, uu, vv);
                                        const INV255: f32 = 1.0 / 255.0;
                                        let alb = srgb_to_lin([tm.albedo[i] as f32 * INV255, tm.albedo[i + 1] as f32 * INV255, tm.albedo[i + 2] as f32 * INV255]);
                                        if let Some(ref em_map) = tm.emissive {
                                            px_em = srgb_to_lin([em_map[i] as f32 * INV255, em_map[i + 1] as f32 * INV255, em_map[i + 2] as f32 * INV255]);
                                        }
                                        let r_map = tm.roughness_at(i >> 2);
                                        let r_blend = if mat.rough < 0.06 { r_map * (mat.rough / 0.06) } else { r_map };
                                        rough = (mat.rough * 0.65 + r_blend * 0.35).clamp(0.008, 1.0);
                                        if mat.bump_scale > 0.01 {
                                            let tap = bilinear_tap(tm.width, tm.height, uu, vv);
                                            let ns = sample_tap_rgb(&tm.normal, tap);
                                            let amp = (mat.bump_scale * 0.55).min(0.65);
                                            let tx = (ns[0] * 2.0 - 1.0) * amp;
                                            let ty = (ns[1] * 2.0 - 1.0) * amp;
                                            let wt = transform_dir(&inst.wm, tr.t_obj);
                                            let t_vec = (wt - gn * wt.dot(gn)).norm();
                                            let b_vec = gn.cross(t_vec);
                                            let perturbed = (gn + t_vec * tx + b_vec * ty).norm();
                                            if perturbed.dot(-rd) > 0.02 { n = perturbed; }
                                        }
                                        alb
                                    } else {
                                        let tap = bilinear_tap(tm.width, tm.height, uu, vv);
                                        let alb = srgb_to_lin(sample_tap_rgb(&tm.albedo, tap));
                                        if let Some(ref em_map) = tm.emissive {
                                            px_em = srgb_to_lin(sample_tap_rgb(em_map, tap));
                                        }
                                        let r_map = sample_tap_r(&tm.roughness, tap);
                                        let r_blend = if mat.rough < 0.06 { r_map * (mat.rough / 0.06) } else { r_map };
                                        rough = (mat.rough * 0.65 + r_blend * 0.35).clamp(0.008, 1.0);
                                        if mat.bump_scale > 0.01 {
                                            let ns = sample_tap_rgb(&tm.normal, tap);
                                            let amp = (mat.bump_scale * 0.55).min(0.65);
                                            let tx = (ns[0] * 2.0 - 1.0) * amp;
                                            let ty = (ns[1] * 2.0 - 1.0) * amp;
                                            let wt = transform_dir(&inst.wm, tr.t_obj);
                                            let t_vec = (wt - gn * wt.dot(gn)).norm();
                                            let b_vec = gn.cross(t_vec);
                                            let perturbed = (gn + t_vec * tx + b_vec * ty).norm();
                                            if perturbed.dot(-rd) > 0.02 { n = perturbed; }
                                        }
                                        alb
                                    }
                                } else {
                                    mat.base
                                };

                                // Procedural refractive water wave micro-normal perturbation (distance-damped to prevent aerial moire)
                                if mat.is_water {
                                    let dist_d = (1.0 / (1.0 + t_hit * 0.020)).clamp(0.14, 1.0);
                                    let t_w = cur_t * 1.2;
                                    let w1 = (hp.x * 3.8 + hp.z * 2.5 + t_w).sin() * 0.065 * dist_d;
                                    let w2 = (hp.z * 5.3 - hp.x * 2.9 - t_w * 1.25).cos() * 0.055 * dist_d;
                                    let w3 = (pt_vnoise2(hp.x * 3.2 + t_w * 0.4, hp.z * 3.2 - t_w * 0.3) - 0.5) * 0.10 * dist_d;
                                    let perturbed = (n + Vec3::new(w1 + w3, 0.0, w2 - w3)).norm();
                                    if perturbed.dot(-rd) > 0.02 { n = perturbed; }
                                }

                                // Vertex colors + layered geometric curvature, cavity & top masks (full Raster <-> PT parity!)
                                let curv = tr.curv[0] * w_b + tr.curv[1] * u_b + tr.curv[2] * v_b;
                                let vc_lum = vc[0] * 0.299 + vc[1] * 0.587 + vc[2] * 0.114;
                                albedo = [albedo[0] * vc[0], albedo[1] * vc[1], albedo[2] * vc[2]];
                                if mat.top_amt > 0.005 {
                                    let tm_w = (smoothstep(0.38, 0.80, n.y) * mat.top_amt).clamp(0.0, 1.0);
                                    if tm_w > 0.005 {
                                        albedo = [
                                            lerp_f32(albedo[0], mat.top_lin[0], tm_w),
                                            lerp_f32(albedo[1], mat.top_lin[1], tm_w),
                                            lerp_f32(albedo[2], mat.top_lin[2], tm_w),
                                        ];
                                        rough = lerp_f32(rough, 0.85, tm_w * 0.65);
                                    }
                                }
                                if mat.cav_amt > 0.005 {
                                    let geom_cav = smoothstep(0.05, 0.48, -curv);
                                    let cd = (1.0 - vc_lum).clamp(0.0, 1.0)
                                        .max(geom_cav)
                                        .max((0.28 - (albedo[0] + albedo[1] + albedo[2]) * 0.333).max(0.0) * 2.5);
                                    let cm = (cd * mat.cav_amt * 1.6).clamp(0.0, 0.9);
                                    if cm > 0.005 {
                                        albedo = [
                                            lerp_f32(albedo[0], mat.cav_lin[0], cm),
                                            lerp_f32(albedo[1], mat.cav_lin[1], cm),
                                            lerp_f32(albedo[2], mat.cav_lin[2], cm),
                                        ];
                                        rough = lerp_f32(rough, 0.92, cm * 0.6);
                                    }
                                }
                                if mat.edge_amt > 0.005 {
                                    let em = (smoothstep(0.07, 0.52, curv) * mat.edge_amt).clamp(0.0, 0.92);
                                    if em > 0.005 {
                                        albedo = [
                                            lerp_f32(albedo[0], mat.edge_lin[0], em),
                                            lerp_f32(albedo[1], mat.edge_lin[1], em),
                                            lerp_f32(albedo[2], mat.edge_lin[2], em),
                                        ];
                                        rough = lerp_f32(rough, (rough * 0.55).max(0.08), em * 0.55);
                                    }
                                }

                                if bounce == 0 {
                                    if s == 0 { first_n = n; first_z = t_hit; }
                                    n_acc = n_acc + n;
                                    z_acc += t_hit;
                                    if has_dof {
                                        let lin_z = (hp - eye).dot(fwd).max(0.15);
                                        coc_acc += ((lin_z - focus_dist).abs() / lin_z) * dof_aperture;
                                    }
                                    // Always feed true albedo (including vertex colors & material color!) into the
                                    // albedo-demodulated denoiser so brick seams, AO creases, and color edges stay razor sharp!
                                    let g_alb = if mat.em_int <= 0.01 && mat.transmission < 0.35 {
                                        albedo
                                    } else {
                                        [1.0, 1.0, 1.0]
                                    };
                                    for c in 0..3 { alb_acc[c] += g_alb[c]; }
                                    let eff_rough = rough
                                        .min(if mat.clearcoat > 0.35 { 0.14 } else { 1.0 })
                                        .min(if mat.transmission > 0.35 { 0.08 } else { 1.0 });
                                    rough_acc += eff_rough;
                                    alb_hits += 1.0;
                                }

                                let view_d = -rd;
                                let ndv = n.dot(view_d).max(0.001);
                                let em_factor = if mat.em_mask != 0 && mat.em_int > 0.01 {
                                    let alb_lum = (albedo[0] * 0.299 + albedo[1] * 0.587 + albedo[2] * 0.114).sqrt();
                                    match mat.em_mask {
                                        1 => smoothstep(mat.em_thresh - 0.12, mat.em_thresh + 0.12, alb_lum),
                                        2 => smoothstep(mat.em_thresh + 0.12, mat.em_thresh - 0.12, alb_lum),
                                        3 => smoothstep(mat.em_thresh, (mat.em_thresh + 0.25).min(0.99), (1.0 - ndv).powf(1.8)) * 0.55,
                                        _ => 1.0,
                                    }
                                } else { 1.0 };

                                if px_em[0] > 0.005 || px_em[1] > 0.005 || px_em[2] > 0.005 {
                                    let er = px_em[0] * 2.1;
                                    let eg = px_em[1] * 2.1;
                                    let eb = px_em[2] * 2.1;
                                    rad[0] += throughput[0] * er; rad[1] += throughput[1] * eg; rad[2] += throughput[2] * eb;
                                    if bounce == 0 && mat.bloom > 0.005 {
                                        em_acc[0] += er * mat.bloom; em_acc[1] += eg * mat.bloom; em_acc[2] += eb * mat.bloom;
                                    }
                                } else if mat.em_int > 0.01 && em_factor > 0.005 {
                                    let er = mat.emissive[0] * mat.em_int * 2.2 * em_factor;
                                    let eg = mat.emissive[1] * mat.em_int * 2.2 * em_factor;
                                    let eb = mat.emissive[2] * mat.em_int * 2.2 * em_factor;
                                    rad[0] += throughput[0] * er; rad[1] += throughput[1] * eg; rad[2] += throughput[2] * eb;
                                    if bounce == 0 && mat.bloom > 0.005 {
                                        em_acc[0] += er * mat.bloom; em_acc[1] += eg * mat.bloom; em_acc[2] += eb * mat.bloom;
                                    }
                                }

                                let n_lights = lights_ref.len();
                                let (l_start, l_end, l_weight) = if bounce >= 1 && n_lights > 1 {
                                    let pick = ((rng.next_f32() * n_lights as f32) as usize).min(n_lights - 1);
                                    (pick, pick + 1, n_lights as f32)
                                } else {
                                    (0, n_lights, 1.0)
                                };
                                for l in &lights_ref[l_start..l_end] {
                                    let (ldir, max_d, atten) = sample_pt_light(l, hp, l_weight, &mut rng);
                                    if atten <= 1e-4 { continue; }
                                    let lcol = l.col;
                                    let ndl_raw = n.dot(ldir);
                                    if ndl_raw > 0.0 {
                                        let occluded = if has_transparent {
                                            tlas_ref.occluded_alpha_aware(hp + gn * 0.0025, ldir, max_d, mat_trans_ref, mats_ref)
                                        } else {
                                            tlas_ref.occluded_opaque(hp + gn * 0.0025, ldir, max_d)
                                        };
                                        if !occluded {
                                            // True energy-conserving Cook-Torrance GGX Microfacet NEE + GGX Clearcoat!
                                            let half = (ldir + view_d).norm();
                                            let ndh = n.dot(half).max(0.0);
                                            let hdv = half.dot(view_d).max(0.0);
                                            let ndl = ndl_raw.max(1e-4);
                                            let a = (rough * rough).clamp(0.0025, 1.0);
                                            let a2 = a * a;
                                            let d_den = ndh * ndh * (a2 - 1.0) + 1.0;
                                            let d_ggx = a2 / (PI * d_den * d_den).max(1e-7);
                                            let k_g = ((rough + 1.0) * (rough + 1.0)) * 0.125;
                                            let g_v = ndv / (ndv * (1.0 - k_g) + k_g);
                                            let g_l = ndl / (ndl * (1.0 - k_g) + k_g);
                                            let g_smith = g_v * g_l;
                                            let spec_cap = if bounce >= 1 { 8.0 } else { 18.0 };
                                            let spec_geom = ((d_ggx * g_smith) / (4.0 * ndv * ndl).max(1e-4)).min(spec_cap);
                                            let f5 = (1.0 - hdv).powi(5);
                                            let f_die = (0.04 + 0.96 * f5 + mat.iridescence * (0.14 + 0.24 * f5)).min(1.0);
                                            // True GGX Clearcoat lobe (sharp molded ABS / automotive lacquer highlight, firefly-clamped)
                                            let cc_spec = if mat.clearcoat > 0.01 {
                                                let acc2 = 0.0025f32;
                                                let cd = ndh * ndh * (acc2 - 1.0) + 1.0;
                                                let d_cc = acc2 / (PI * cd * cd).max(1e-7);
                                                let f_cc = 0.04 + 0.96 * f5;
                                                let cc_cap = if bounce >= 1 { 6.0 } else { 12.0 };
                                                ((d_cc * f_cc) / (4.0 * ndv * ndl).max(0.025)).min(cc_cap) * mat.clearcoat * 0.85
                                            } else { 0.0 };
                                            let irid_h = if mat.iridescence > 0.001 {
                                                eval_iridescence_rgb(hdv, mat.iridescence)
                                            } else { [1.0, 1.0, 1.0] };
                                            let sheen_k = if mat.sheen > 0.001 {
                                                eval_charlie_sheen(ndh, ndv, ndl_raw, rough, mat.sheen)
                                            } else { 0.0 };
                                            let kd_energy = (1.0 - f_die * (1.0 - mat.metal)) * (1.0 - mat.metal) * (1.0 - mat.transmission);
                                            let diff_k = kd_energy / PI;
                                            for c in 0..3 {
                                                let f0_c = lerp_f32(0.04, albedo[c], mat.metal);
                                                let f_c = (f0_c + (1.0 - f0_c) * f5) * irid_h[c];
                                                let spec_c = f_c * spec_geom;
                                                let sh_add = if sheen_k > 0.0 {
                                                    lerp_f32(albedo[c], 1.0, 0.45) * sheen_k
                                                } else { 0.0 };
                                                let brdf = albedo[c] * diff_k + spec_c + cc_spec + sh_add;
                                                rad[c] += throughput[c] * brdf * lcol[c] * atten * ndl_raw;
                                            }
                                        }
                                    } else if mat.sss > 0.01 {
                                        // Attenuate backlit transmission when deep inside canopy shadow vs sunlit outer leaf
                                        let back_occ = if has_transparent {
                                            tlas_ref.occluded_alpha_aware(hp - gn * 0.003, ldir, max_d, mat_trans_ref, mats_ref)
                                        } else {
                                            tlas_ref.occluded_opaque(hp - gn * 0.003, ldir, max_d)
                                        };
                                        let trans_k = if back_occ { 0.24 } else { 1.0 };
                                        let wrap = ((-ndl_raw) * 0.55 + 0.25) * mat.sss * 0.55 * trans_k;
                                        for c in 0..3 { rad[c] += throughput[c] * albedo[c] * lcol[c] * atten * wrap; }
                                    }
                                }

                                // Physical Dielectric Refraction (Snell's Law + Schlick Fresnel + Tinted Absorption)
                                if mat.transmission > 0.01 && rng.next_f32() < mat.transmission {
                                    let eta = if front_face { 1.0 / mat.ior } else { mat.ior };
                                    let cos_t = (-rd.dot(n)).clamp(0.0, 1.0);
                                    let sin2_t = eta * eta * (1.0 - cos_t * cos_t);
                                    let r0 = ((1.0 - mat.ior) / (1.0 + mat.ior)).powi(2);
                                    let schlick = r0 + (1.0 - r0) * (1.0 - cos_t).powi(5);
                                    if sin2_t > 1.0 || rng.next_f32() < schlick {
                                        let refl = (rd - n * (2.0 * rd.dot(n))).norm();
                                        rd = sample_cone(refl, rough * rough * 0.35, &mut rng);
                                        if mat.iridescence > 0.001 {
                                            let ir_r = eval_iridescence_rgb(cos_t, mat.iridescence);
                                            for c in 0..3 { throughput[c] *= ir_r[c]; }
                                        }
                                        ro = hp + gn * 0.0025;
                                    } else {
                                        let refr = (rd * eta + n * (eta * cos_t - (1.0 - sin2_t).sqrt())).norm();
                                        rd = sample_cone(refr, rough * rough * 0.35, &mut rng);
                                        if mat.is_water {
                                            // Wavelength-selective Beer-Lambert water absorption (red attenuates fastest -> rich teal/blue depth)
                                            let depth_k = (0.35 + mat.opacity * 0.85).clamp(0.25, 1.4);
                                            let absorb = [
                                                (-depth_k * 0.52).exp(),
                                                (-depth_k * 0.22).exp(),
                                                (-depth_k * 0.12).exp(),
                                            ];
                                            for c in 0..3 {
                                                throughput[c] *= lerp_f32(absorb[c], albedo[c].max(0.06), 0.38);
                                            }
                                        } else {
                                            for c in 0..3 { throughput[c] *= lerp_f32(0.98, albedo[c].max(0.2), 0.32); }
                                        }
                                        ro = hp - gn * 0.0025;
                                    }
                                    continue;
                                }

                                let fres = (1.0 - ndv).powi(5);
                                let smooth_k = (1.0 - rough).max(0.0);
                                let cc_prob = mat.clearcoat * (0.06 + 0.84 * fres);
                                let die_spec = ((0.04 + 0.5 * fres) * smooth_k * smooth_k
                                    + mat.iridescence * (0.12 + 0.36 * fres) * smooth_k).min(0.92);
                                let spec_prob = lerp_f32(die_spec, 0.88, mat.metal).clamp(0.0, 0.94);

                                let r_choice = rng.next_f32();
                                if r_choice < cc_prob {
                                    let (l_dir, g1) = sample_ggx_vndf(n, view_d, 0.04, rng.next_f32(), rng.next_f32());
                                    if g1 <= 0.0 || l_dir.dot(gn) <= 0.0 {
                                        rd = sample_cosine_hemisphere(n, &mut rng);
                                    } else {
                                        rd = l_dir;
                                        let w_cc = 0.94 * g1;
                                        for c in 0..3 { throughput[c] *= w_cc; }
                                    }
                                } else if r_choice < cc_prob + spec_prob * (1.0 - cc_prob) {
                                    let (l_dir, g1) = sample_ggx_vndf(n, view_d, rough, rng.next_f32(), rng.next_f32());
                                    if g1 <= 0.0 || l_dir.dot(gn) <= 0.0 {
                                        rd = sample_cosine_hemisphere(n, &mut rng);
                                        for c in 0..3 { throughput[c] *= albedo[c] * (1.0 - mat.metal * 0.5); }
                                    } else {
                                        rd = l_dir;
                                        let irid_v = if mat.iridescence > 0.001 {
                                            eval_iridescence_rgb(ndv, mat.iridescence)
                                        } else { [1.0, 1.0, 1.0] };
                                        for c in 0..3 { throughput[c] *= lerp_f32(1.0, albedo[c], mat.metal) * irid_v[c] * g1; }
                                    }
                                } else {
                                    rd = sample_cosine_hemisphere(n, &mut rng);
                                    let sheen_lift = if mat.sheen > 0.001 {
                                        (1.0 - ndv).powf(2.4) * mat.sheen * 0.45
                                    } else { 0.0 };
                                    for c in 0..3 {
                                        let base_k = albedo[c] * (1.0 - mat.metal * 0.5);
                                        let sh_k = lerp_f32(albedo[c], 1.0, 0.45) * sheen_lift;
                                        throughput[c] *= (base_k + sh_k).min(1.0);
                                    }
                                }
                                ro = hp + gn * 0.0025;
                                for c in 0..3 { throughput[c] = throughput[c].min(1.5); }
                                if bounce >= 2 {
                                    let p = throughput[0].max(throughput[1]).max(throughput[2]);
                                    if p < 0.02 { break; }
                                    let surv = p.clamp(0.15, 0.92);
                                    if rng.next_f32() > surv { break; }
                                    for c in 0..3 { throughput[c] /= surv; }
                                }
                            }
                            let lum = rad[0] * 0.2126 + rad[1] * 0.7152 + rad[2] * 0.0722;
                            if lum.is_finite() {
                                let scale = if lum > 18.0 { 18.0 / lum } else { 1.0 };
                                let sr = rad[0] * scale;
                                let sg = rad[1] * scale;
                                let sb = rad[2] * scale;
                                acc[0] += sr;
                                acc[1] += sg;
                                acc[2] += sb;
                                let slum = lum * scale;
                                let delta = slum - lum_mean;
                                lum_mean += delta / actual_spp as f32;
                                lum_m2 += delta * (slum - lum_mean);
                            }
                            if s == 3 && sky_misses == 4 && !has_dof { break; }
                            let min_adapt = if has_dof { 24 } else { 8 };
                            if actual_spp >= min_adapt && (actual_spp & 3) == 0 && actual_spp < spp {
                                let var = lum_m2 / (actual_spp - 1) as f32;
                                let sem2 = var / actual_spp as f32;
                                let tol = (if has_dof { 0.010 } else { 0.014 }) * lum_mean.max(0.08);
                                if sem2 < tol * tol {
                                    break;
                                }
                            }
                        }

                        let inv_s = 1.0 / actual_spp.max(1) as f32;
                        let idx = ly * w + px;
                        let mut out_rgb = if alpha_mode && geo_hits > 0 {
                            let inv_g = 1.0 / geo_hits as f32;
                            [acc[0] * inv_g, acc[1] * inv_g, acc[2] * inv_g]
                        } else {
                            [acc[0] * inv_s, acc[1] * inv_s, acc[2] * inv_s]
                        };
                        if let Some(fg) = fog_opt {
                            if first_z.is_finite() {
                                let ndc_y = 1.0 - 2.0 * (py as f32 + 0.5) / h as f32;
                                let center_rd_y = (fwd + up * (ndc_y * tan_hf)).norm().y;
                                let wy = (eye.y + center_rd_y * first_z).max(0.0);
                                let h_att = (-wy / fg.height).exp();
                                let f = (1.0 - (-first_z * fg.density * (0.35 + 0.65 * h_att)).exp()).clamp(0.0, 0.92);
                                out_rgb = [
                                    lerp_f32(out_rgb[0], fg.col[0], f),
                                    lerp_f32(out_rgb[1], fg.col[1], f),
                                    lerp_f32(out_rgb[2], fg.col[2], f),
                                ];
                            }
                        }
                        hdr_c[idx] = out_rgb;
                        if let Some(a_c) = a_c_opt.as_deref_mut() {
                            a_c[idx] = geo_hits as f32 * inv_s;
                        }
                        if let Some(em_c) = em_c_opt.as_deref_mut() {
                            em_c[idx] = [em_acc[0] * inv_s, em_acc[1] * inv_s, em_acc[2] * inv_s];
                        }
                        let avg_alb = if alb_hits > 0.0 {
                            [alb_acc[0] / alb_hits, alb_acc[1] / alb_hits, alb_acc[2] / alb_hits]
                        } else { [1.0; 3] };
                        let avg_rough = if alb_hits > 0.0 { rough_acc / alb_hits } else { 1.0 };
                        let avg_n = if alb_hits > 0.0 && n_acc.len_sq() > 1e-6 { n_acc.norm() } else { first_n };
                        let avg_z = if alb_hits > 0.0 { z_acc / alb_hits } else { first_z };
                        ga_c[idx] = pack_guide_alb(avg_alb, avg_rough);
                        gn_c[idx] = pack_guide_n(avg_n, avg_rough);
                        gz_c[idx] = avg_z;
                        gs_c[idx] = if actual_spp > 1 {
                            let var = (lum_m2 / (actual_spp - 1) as f32).max(0.0);
                            (var / actual_spp as f32).sqrt()
                        } else {
                            0.0
                        };
                        if let Some(cc) = coc_c_opt.as_deref_mut() {
                            cc[idx] = coc_acc * inv_s;
                        }
                    }
                }
    });
    drop(tile_list);

    // SVGF Variance-Guided Albedo-Demodulated Edge-Preserving Denoiser + Firefly Clamp (CoC-aware for creamy DOF bokeh!)
    denoise_atrous_demod(&mut hdr, &guide_alb, &guide_n, &guide_z, &guide_sem, if has_dof { Some(&coc_buf) } else { None }, w, h);
    drop(coc_buf);
    drop(guide_alb);
    drop(guide_n);
    drop(guide_z);
    drop(guide_sem);

    // Parallel Smooth Emissive Bloom (skipped entirely when scene has zero emissive pixels!)
    let bw = (w / 4).max(16);
    let bh = (h / 4).max(16);
    let has_bloom = scene_has_emissive && em_buf.iter().any(|e| e[0] > 0.01 || e[1] > 0.01 || e[2] > 0.01);
    let mut bright = if has_bloom { vec![[0.0f32; 3]; bw * bh] } else { Vec::new() };
    if has_bloom {
        let em_ref = &em_buf;
        let b_rows_per = (bh + threads - 1) / threads;
        parallel_for_chunks_mut(&mut bright, b_rows_per * bw, |bi, chunk| {
            let start_y = bi * b_rows_per;
            let band_h = chunk.len() / bw;
            for ly in 0..band_h {
                let by = start_y + ly;
                let sy = (by * h / bh).min(h - 1);
                let lrow = ly * bw;
                for bx in 0..bw {
                    let sx = (bx * w / bw).min(w - 1);
                    let raw_e = em_ref[sy * w + sx];
                    let cap = p.post_fx.bloom_clamp.clamp(0.2, 8.0);
                    let pk = raw_e[0].max(raw_e[1]).max(raw_e[2]);
                    let knee = cap * 0.55;
                    chunk[lrow + bx] = if pk > knee && pk > 1e-5 {
                        let span = (cap - knee).max(0.05);
                        let ex = pk - knee;
                        let sc = (knee + (ex * span) / (ex + span)) / pk;
                        [raw_e[0] * sc, raw_e[1] * sc, raw_e[2] * sc]
                    } else {
                        raw_e
                    };
                }
            }
        });
        let mut tmp = vec![[0.0f32; 3]; bw * bh];
        let wts = [0.12f32, 0.22, 0.32, 0.22, 0.12];
        for _ in 0..2 {
            let bright_src: &[[f32; 3]] = &bright;
            parallel_for_chunks_mut(&mut tmp, b_rows_per * bw, |bi, t_chunk| {
                let start_y = bi * b_rows_per;
                let band_h = t_chunk.len() / bw;
                for ly in 0..band_h {
                    let y = start_y + ly;
                    let row = y * bw;
                    let lrow = ly * bw;
                    for x in 0..bw {
                        let mut a = [0.0f32; 3];
                        for (k, &wt) in wts.iter().enumerate() {
                            let c = bright_src[row + (x as i32 + k as i32 - 2).clamp(0, bw as i32 - 1) as usize];
                            a[0] += c[0] * wt; a[1] += c[1] * wt; a[2] += c[2] * wt;
                        }
                        t_chunk[lrow + x] = a;
                    }
                }
            });
            let tmp_src: &[[f32; 3]] = &tmp;
            parallel_for_chunks_mut(&mut bright, b_rows_per * bw, |bi, b_chunk| {
                let start_y = bi * b_rows_per;
                let band_h = b_chunk.len() / bw;
                for ly in 0..band_h {
                    let y = start_y + ly;
                    let lrow = ly * bw;
                    for x in 0..bw {
                        let mut a = [0.0f32; 3];
                        for (k, &wt) in wts.iter().enumerate() {
                            let c = tmp_src[(y as i32 + k as i32 - 2).clamp(0, bh as i32 - 1) as usize * bw + x];
                            a[0] += c[0] * wt; a[1] += c[1] * wt; a[2] += c[2] * wt;
                        }
                        b_chunk[lrow + x] = a;
                    }
                }
            });
        }
    }

    // Merge emissive bloom into HDR buffer, then apply Blender-grade Compositor Post-FX before tonemapping
    if has_bloom {
        let bright_ref = &bright;
        let b_rows = (h + threads - 1) / threads;
        parallel_for_chunks_mut(&mut hdr, b_rows * w, |bi, chunk| {
            let start_y = bi * b_rows;
            let band_h = chunk.len() / w;
            let inv_h = 1.0 / h as f32;
            let inv_w = 1.0 / w as f32;
            for ly in 0..band_h {
                let y = start_y + ly;
                let fy = (y as f32 * inv_h) * (bh - 1) as f32;
                let y0 = fy.floor() as usize;
                let y1 = (y0 + 1).min(bh - 1);
                let ty = fy - y0 as f32;
                let lrow = ly * w;
                for x in 0..w {
                    let fx = (x as f32 * inv_w) * (bw - 1) as f32;
                    let x0 = fx.floor() as usize;
                    let x1 = (x0 + 1).min(bw - 1);
                    let tx = fx - x0 as f32;
                    let c00 = bright_ref[y0 * bw + x0]; let c10 = bright_ref[y0 * bw + x1];
                    let c01 = bright_ref[y1 * bw + x0]; let c11 = bright_ref[y1 * bw + x1];
                    chunk[lrow + x][0] += lerp_f32(lerp_f32(c00[0], c10[0], tx), lerp_f32(c01[0], c11[0], tx), ty) * 0.75;
                    chunk[lrow + x][1] += lerp_f32(lerp_f32(c00[1], c10[1], tx), lerp_f32(c01[1], c11[1], tx), ty) * 0.75;
                    chunk[lrow + x][2] += lerp_f32(lerp_f32(c00[2], c10[2], tx), lerp_f32(c01[2], c11[2], tx), ty) * 0.75;
                }
            }
        });
    }
    if !alpha_mode {
        apply_cinematic_post_fx(&mut hdr, &em_buf, w, h, p.post_fx);
    }

    // Parallel ACES + sRGB LUT resolve
    let lut = srgb_lut();
    let hdr_ref = &hdr;
    let alpha_ref = &alpha_buf;
    let mut fb = vec![0u8; w * h * 4];
    let rows_per = (h + threads - 1) / threads;
    parallel_for_chunks_mut(&mut fb, rows_per * w * 4, |bi, chunk| {
        let start_y = bi * rows_per;
        let band_h = chunk.len() / (w * 4);
        let inv_h = 1.0 / h as f32;
        let inv_w = 1.0 / w as f32;
        for ly in 0..band_h {
            let y = start_y + ly;
            let ny = y as f32 * inv_h * 2.0 - 1.0;
            let ny2 = ny * ny;
            for x in 0..w {
                let nx = x as f32 * inv_w * 2.0 - 1.0;
                let vig = 1.0 - (nx * nx + ny2) * 0.05;
                let p = hdr_ref[y * w + x];
                let (r, g, b) = (p[0] * vig, p[1] * vig, p[2] * vig);
                let p4 = (ly * w + x) * 4;
                let tm = tonemap_rgb([r, g, b], tonemap);
                if alpha_mode {
                    let a = alpha_ref[y * w + x].clamp(0.0, 1.0);
                    if a <= 0.002 {
                        chunk[p4] = 0; chunk[p4 + 1] = 0; chunk[p4 + 2] = 0; chunk[p4 + 3] = 0;
                    } else {
                        chunk[p4] = lut[(tm[0] * 1024.0) as usize];
                        chunk[p4 + 1] = lut[(tm[1] * 1024.0) as usize];
                        chunk[p4 + 2] = lut[(tm[2] * 1024.0) as usize];
                        chunk[p4 + 3] = (a * 255.0).round() as u8;
                    }
                } else {
                    chunk[p4] = lut[(tm[0] * 1024.0) as usize];
                    chunk[p4 + 1] = lut[(tm[1] * 1024.0) as usize];
                    chunk[p4 + 2] = lut[(tm[2] * 1024.0) as usize];
                    chunk[p4 + 3] = 255;
                }
            }
        }
    });
    if !alpha_mode {
        if let Some(tint) = p.impact_tint {
            apply_impact_frame_rgba(&mut fb, w, h, tint);
        }
    }
    fb

}
