use std::cell::RefCell;
use std::collections::HashMap;

use crate::math::{clamp01, lerp_f32, Mat4, Vec3};
use crate::particles::evaluate_emitter_at;
use crate::pool::parallel_for_chunks_mut;
use crate::scene::SceneEngine;
use crate::vfx::VfxFrame;
use super::env::sample_vfx_bilinear;
use super::shade::{shade_opaque_strip, StripShadeCtx};
use super::{AovMode, PreparedRenderScene, PreparedTri};

thread_local! {
    static STRIP_SCRATCH: RefCell<(Vec<u32>, Vec<f32>, Vec<f32>, Vec<u16>)> =
        RefCell::new((Vec::new(), Vec::new(), Vec::new(), Vec::new()));
}

#[derive(Clone, Copy)]
struct ClipVert {
    clip: [f32; 4],
    wp: Vec3,
    wn: Vec3,
    uv: [f32; 2],
    vc: [f32; 4],
    curv: f32,
}

#[inline]
fn lerp_clip_vert(a: ClipVert, b: ClipVert, t: f32) -> ClipVert {
    let wn = (a.wn * (1.0 - t) + b.wn * t).norm();
    ClipVert {
        clip: [
            lerp_f32(a.clip[0], b.clip[0], t),
            lerp_f32(a.clip[1], b.clip[1], t),
            lerp_f32(a.clip[2], b.clip[2], t),
            lerp_f32(a.clip[3], b.clip[3], t),
        ],
        wp: a.wp * (1.0 - t) + b.wp * t,
        wn,
        uv: [lerp_f32(a.uv[0], b.uv[0], t), lerp_f32(a.uv[1], b.uv[1], t)],
        vc: [
            lerp_f32(a.vc[0], b.vc[0], t),
            lerp_f32(a.vc[1], b.vc[1], t),
            lerp_f32(a.vc[2], b.vc[2], t),
            lerp_f32(a.vc[3], b.vc[3], t),
        ],
        curv: lerp_f32(a.curv, b.curv, t),
    }
}

/// Sutherland-Hodgman single-plane clipping against near plane `clip.w >= near_w`.
/// Returns 0, 3 (1 tri), or 4 (2 tris) output vertices on the stack (zero heap allocs).
#[inline]
fn clip_tri_near(v0: ClipVert, v1: ClipVert, v2: ClipVert, near_w: f32) -> ([ClipVert; 4], usize) {
    let inp = [v0, v1, v2];
    let mut out = [v0; 4];
    let mut n = 0usize;
    for i in 0..3 {
        let a = inp[i];
        let b = inp[(i + 1) % 3];
        let in_a = a.clip[3] >= near_w;
        let in_b = b.clip[3] >= near_w;
        if in_a && n < 4 {
            out[n] = a;
            n += 1;
        }
        if in_a != in_b && n < 4 {
            let denom = b.clip[3] - a.clip[3];
            let t = if denom.abs() > 1e-7 {
                ((near_w - a.clip[3]) / denom).clamp(0.0, 1.0)
            } else {
                0.5
            };
            out[n] = lerp_clip_vert(a, b, t);
            n += 1;
        }
    }
    (out, n)
}

#[inline]
fn ndc_z_to_view_z(z: f32) -> f32 {
    // Matches Mat4::perspective(near=0.1, far=200.0): z_ndc = (f+n)/(n-f) + 2fn/((n-f)*z_view)
    // OpenGL clip z in [-1, 1] -> positive linear distance from camera
    if !z.is_finite() { return 200.0; }
    let denom = 200.1 - z * 199.9;
    if denom.abs() < 1e-5 { 200.0 } else { (40.0 / denom).clamp(0.1, 200.0) }
}

#[inline]
fn smoothstep01(t: f32) -> f32 {
    let x = clamp01(t);
    x * x * (3.0 - 2.0 * x)
}

pub(super) fn render_hdr_from_scene(
    engine: &SceneEngine,
    scene: &PreparedRenderScene,
    w: usize,
    h: usize,
    eye: Vec3,
    target: Vec3,
    fov: f32,
) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<f32>, Vec<u8>) {
    render_hdr_from_scene_aov(engine, scene, w, h, eye, target, fov, AovMode::Beauty)
}

pub(super) fn render_hdr_from_scene_aov(
    engine: &SceneEngine,
    scene: &PreparedRenderScene,
    w: usize,
    h: usize,
    eye: Vec3,
    target: Vec3,
    fov: f32,
    aov: AovMode,
) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<f32>, Vec<u8>) {
    let cam_fwd = (target - eye).norm();
    let base_right = cam_fwd.cross(Vec3::new(0.0, 1.0, 0.0)).norm();
    let base_up = base_right.cross(cam_fwd).norm();
    let (rs, rc) = engine.state.camera.roll.to_radians().sin_cos();
    let cam_right = (base_right * rc + base_up * rs).norm();
    let cam_up = (base_up * rc - base_right * rs).norm();

    let aspect = w as f32 / h as f32;
    let tan_half_fov = (fov.to_radians() * 0.5).tan();
    let ortho = engine.state.camera.ortho;
    let ortho_half_h = if engine.state.camera.ortho_height > 0.01 {
        engine.state.camera.ortho_height * 0.5
    } else {
        (target - eye).len().max(0.2) * tan_half_fov
    };

    let view = Mat4::look_at(eye, target, cam_up);
    let proj = if ortho {
        let half_w = ortho_half_h * aspect;
        super::shadow::ortho(-half_w, half_w, -ortho_half_h, ortho_half_h, 0.1, 200.0)
    } else {
        Mat4::perspective(fov, aspect, 0.1, 200.0)
    };
    let vp = proj.mul(view);
    let center_z = (scene.scenter - eye).dot(cam_fwd);
    let depth_near = (center_z - scene.srad * 1.15).max(0.1);
    let depth_far = (center_z + scene.srad * 1.35).max(depth_near + 0.5);

    let est_tris: usize = scene.objs.iter().map(|o| o.mesh.indices.len() / 3).sum();
    let mut tris: Vec<PreparedTri> = Vec::with_capacity(est_tris);
    let mut fx_tris: Vec<PreparedTri> = Vec::new();
    let wf = w as f32;
    let hf = h as f32;
    const NEAR_W: f32 = 0.1001;

    for (oi, obj) in scene.objs.iter().enumerate() {
        let obj_idx = oi as u32;
        let mat_idx = obj.mat_idx;
        if obj.is_fx && aov == AovMode::Skeleton {
            continue;
        }
        let is_fx = obj.is_fx && aov == AovMode::Beauty;
        let orig_cull = obj.cull_mode;
        let cull_mode = if matches!(aov, AovMode::Winding | AovMode::Overdraw) {
            0i8
        } else {
            orig_cull
        };
        let indices = &obj.mesh.indices;
        let uvs = &obj.mesh.uvs;
        let vcols = &obj.mesh.colors;
        let has_vcols = vcols.len() == obj.wpos.len();
        let has_curv = obj.vcurv.len() == obj.wpos.len();
        // Project each unique vertex ONCE instead of per triangle corner (~6x fewer mat-vec4!)
        let clips: Vec<[f32; 4]> = obj.wpos.iter().map(|p| vp.transform_vec4(p.x, p.y, p.z, 1.0)).collect();
        let proj_xyzw: Vec<(f32, f32, f32, f32, bool)> = clips
            .iter()
            .map(|c| {
                if c[3] < NEAR_W {
                    (0.0, 0.0, 0.0, 0.0, false)
                } else {
                    let iw = 1.0 / c[3];
                    ((c[0] * iw * 0.5 + 0.5) * wf, (0.5 - c[1] * iw * 0.5) * hf, c[2] * iw, iw, true)
                }
            })
            .collect();

        let mut push_tri = |sx: [f32; 3],
                            sy: [f32; 3],
                            sz: [f32; 3],
                            inv_w: [f32; 3],
                            wp: [Vec3; 3],
                            wn: [Vec3; 3],
                            wt: Vec3,
                            uv: [[f32; 2]; 3],
                            vc: [[f32; 4]; 3],
                            curv: [f32; 3],
                            tri_mat_idx: usize| {
            if sx[0].max(sx[1]).max(sx[2]) < 0.0 || sx[0].min(sx[1]).min(sx[2]) >= wf { return; }
            if sy[0].max(sy[1]).max(sy[2]) < 0.0 || sy[0].min(sy[1]).min(sy[2]) >= hf { return; }

            let area = (sx[1] - sx[0]) * (sy[2] - sy[0]) - (sx[2] - sx[0]) * (sy[1] - sy[0]);
            if cull_mode > 0 {
                if area >= -1e-4 { return; }
            } else if cull_mode < 0 {
                if area <= 1e-4 { return; }
            } else if area.abs() < 1e-4 {
                return;
            }

            let min_x = sx[0].min(sx[1]).min(sx[2]).floor().max(0.0) as usize;
            let max_x = sx[0].max(sx[1]).max(sx[2]).ceil().min((w - 1) as f32) as usize;
            let min_y = sy[0].min(sy[1]).min(sy[2]).floor().max(0.0) as usize;
            let max_y = sy[0].max(sy[1]).max(sy[2]).ceil().min((h - 1) as f32) as usize;
            if min_x > max_x || min_y > max_y { return; }

            let is_backface = if orig_cull < 0 { area < 0.0 } else { area > 0.0 };
            let prepared = PreparedTri {
                sx, sy, sz, inv_w, inv_area: 1.0 / area,
                min_x, max_x, min_y, max_y,
                wp, wn, wt, uv, vc, curv, mat_idx: tri_mat_idx, obj_idx,
                is_outline: false,
                is_backface,
            };
            if is_fx { fx_tris.push(prepared); } else { tris.push(prepared); }
        };

        for (tri_i, t) in indices.chunks_exact(3).enumerate() {
            let tri_mat_idx = obj.tri_mats.get(tri_i).copied().unwrap_or(mat_idx);
            let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
            let (sx0, sy0, sz0, iw0, ok0) = proj_xyzw[i0];
            let (sx1, sy1, sz1, iw1, ok1) = proj_xyzw[i1];
            let (sx2, sy2, sz2, iw2, ok2) = proj_xyzw[i2];
            if !ok0 && !ok1 && !ok2 { continue; }

            let (p0, p1, p2) = (obj.wpos[i0], obj.wpos[i1], obj.wpos[i2]);
            let (uv0, uv1, uv2) = (uvs[i0], uvs[i1], uvs[i2]);
            let vc = if has_vcols {
                [vcols[i0], vcols[i1], vcols[i2]]
            } else {
                [[1.0; 4]; 3]
            };
            let curv = if has_curv {
                [obj.vcurv[i0], obj.vcurv[i1], obj.vcurv[i2]]
            } else {
                [0.0; 3]
            };

            if ok0 && ok1 && ok2 {
                // Fast unclipped path: cull & screen-bounds reject before tangent math
                if sx0.max(sx1).max(sx2) < 0.0 || sx0.min(sx1).min(sx2) >= wf { continue; }
                if sy0.max(sy1).max(sy2) < 0.0 || sy0.min(sy1).min(sy2) >= hf { continue; }
                let area = (sx1 - sx0) * (sy2 - sy0) - (sx2 - sx0) * (sy1 - sy0);
                if cull_mode > 0 {
                    if area >= -1e-4 { continue; }
                } else if cull_mode < 0 {
                    if area <= 1e-4 { continue; }
                } else if area.abs() < 1e-4 {
                    continue;
                }
                let e1 = p1 - p0;
                let e2 = p2 - p0;
                let (du1, dv1) = (uv1[0] - uv0[0], uv1[1] - uv0[1]);
                let (du2, dv2) = (uv2[0] - uv0[0], uv2[1] - uv0[1]);
                let det = du1 * dv2 - du2 * dv1;
                let wt = if det.abs() > 1e-6 {
                    ((e1 * dv2 - e2 * dv1) * (1.0 / det)).norm()
                } else {
                    let fn_v = obj.wnrm[i0];
                    let up = if fn_v.y.abs() < 0.95 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
                    up.cross(fn_v).norm()
                };
                push_tri(
                    [sx0, sx1, sx2], [sy0, sy1, sy2], [sz0, sz1, sz2], [iw0, iw1, iw2],
                    [p0, p1, p2], [obj.wnrm[i0], obj.wnrm[i1], obj.wnrm[i2]], wt, [uv0, uv1, uv2], vc, curv, tri_mat_idx,
                );
            } else {
                // Straddling near plane: Sutherland-Hodgman clip against w >= NEAR_W -> 1 or 2 triangles
                let e1 = p1 - p0;
                let e2 = p2 - p0;
                let (du1, dv1) = (uv1[0] - uv0[0], uv1[1] - uv0[1]);
                let (du2, dv2) = (uv2[0] - uv0[0], uv2[1] - uv0[1]);
                let det = du1 * dv2 - du2 * dv1;
                let wt = if det.abs() > 1e-6 {
                    ((e1 * dv2 - e2 * dv1) * (1.0 / det)).norm()
                } else {
                    let fn_v = obj.wnrm[i0];
                    let up = if fn_v.y.abs() < 0.95 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
                    up.cross(fn_v).norm()
                };
                let cv0 = ClipVert { clip: clips[i0], wp: p0, wn: obj.wnrm[i0], uv: uv0, vc: vc[0], curv: curv[0] };
                let cv1 = ClipVert { clip: clips[i1], wp: p1, wn: obj.wnrm[i1], uv: uv1, vc: vc[1], curv: curv[1] };
                let cv2 = ClipVert { clip: clips[i2], wp: p2, wn: obj.wnrm[i2], uv: uv2, vc: vc[2], curv: curv[2] };
                let (poly, pn) = clip_tri_near(cv0, cv1, cv2, NEAR_W);
                let mut emit_clipped = |a: ClipVert, b: ClipVert, c: ClipVert| {
                    let iwa = 1.0 / a.clip[3];
                    let iwb = 1.0 / b.clip[3];
                    let iwc = 1.0 / c.clip[3];
                    push_tri(
                        [
                            (a.clip[0] * iwa * 0.5 + 0.5) * wf,
                            (b.clip[0] * iwb * 0.5 + 0.5) * wf,
                            (c.clip[0] * iwc * 0.5 + 0.5) * wf,
                        ],
                        [
                            (0.5 - a.clip[1] * iwa * 0.5) * hf,
                            (0.5 - b.clip[1] * iwb * 0.5) * hf,
                            (0.5 - c.clip[1] * iwc * 0.5) * hf,
                        ],
                        [a.clip[2] * iwa, b.clip[2] * iwb, c.clip[2] * iwc],
                        [iwa, iwb, iwc],
                        [a.wp, b.wp, c.wp],
                        [a.wn, b.wn, c.wn],
                        wt,
                        [a.uv, b.uv, c.uv],
                        [a.vc, b.vc, c.vc],
                        [a.curv, b.curv, c.curv],
                        tri_mat_idx,
                    );
                };
                if pn >= 3 {
                    emit_clipped(poly[0], poly[1], poly[2]);
                }
                if pn == 4 {
                    emit_clipped(poly[0], poly[2], poly[3]);
                }
            }
        }

        // Watertight Inverted-Hull Ink Outline (weld once per unique vertex!)
        let outline_w = scene.mats[mat_idx].outline;
        if aov == AovMode::Beauty && outline_w > 0.0005 && !is_fx && !obj.wpos.is_empty() {
            let mut weld_n: HashMap<(i32, i32, i32), Vec3> = HashMap::with_capacity(obj.wpos.len());
            let qkey = |v: Vec3| ((v.x * 500.0).round() as i32, (v.y * 500.0).round() as i32, (v.z * 500.0).round() as i32);
            for t in indices.chunks_exact(3) {
                let (p0, p1, p2) = (obj.wpos[t[0] as usize], obj.wpos[t[1] as usize], obj.wpos[t[2] as usize]);
                let fn_raw = (p1 - p0).cross(p2 - p0);
                // Area-weighted normal accumulation so tiny cap triangles at sharp tips cannot hijack outline direction
                if fn_raw.len_sq() > 1e-12 {
                    for p in [p0, p1, p2] {
                        let e = weld_n.entry(qkey(p)).or_insert(Vec3::ZERO);
                        *e = *e + fn_raw;
                    }
                }
            }
            let out_verts: Vec<(Vec3, Vec3, f32, f32, f32, f32, bool)> = obj.wpos.iter().enumerate().map(|(vi, &p)| {
                let n = weld_n.get(&qkey(p)).copied().unwrap_or(obj.wnrm[vi]).norm();
                let op = p + n * outline_w;
                let c = vp.transform_vec4(op.x, op.y, op.z, 1.0);
                if c[3] <= 0.05 { (op, n, 0.0, 0.0, 0.0, 0.0, false) }
                else {
                    let iw = 1.0 / c[3];
                    (op, n, (c[0] * iw * 0.5 + 0.5) * wf, (0.5 - c[1] * iw * 0.5) * hf, c[2] * iw, iw, true)
                }
            }).collect();

            for t in indices.chunks_exact(3) {
                let (op0, n0, sx0, sy0, sz0, iw0, ok0) = out_verts[t[0] as usize];
                let (op1, n1, sx1, sy1, sz1, iw1, ok1) = out_verts[t[1] as usize];
                let (op2, n2, sx2, sy2, sz2, iw2, ok2) = out_verts[t[2] as usize];
                if !ok0 || !ok1 || !ok2 { continue; }
                let area = (sx1 - sx0) * (sy2 - sy0) - (sx2 - sx0) * (sy1 - sy0);
                if cull_mode < 0 {
                    if area >= -1e-4 { continue; }
                } else if area <= 1e-4 {
                    continue;
                }
                if sx0.max(sx1).max(sx2) < 0.0 || sx0.min(sx1).min(sx2) >= wf { continue; }
                if sy0.max(sy1).max(sy2) < 0.0 || sy0.min(sy1).min(sy2) >= hf { continue; }
                let min_x = sx0.min(sx1).min(sx2).floor().max(0.0) as usize;
                let max_x = sx0.max(sx1).max(sx2).ceil().min((w - 1) as f32) as usize;
                let min_y = sy0.min(sy1).min(sy2).floor().max(0.0) as usize;
                let max_y = sy0.max(sy1).max(sy2).ceil().min((h - 1) as f32) as usize;
                if min_x > max_x || min_y > max_y { continue; }
                tris.push(PreparedTri {
                    sx: [sx0, sx1, sx2], sy: [sy0, sy1, sy2], sz: [sz0, sz1, sz2],
                    inv_w: [iw0, iw1, iw2], inv_area: 1.0 / area,
                    min_x, max_x, min_y, max_y,
                    wp: [op0, op1, op2], wn: [n0, n1, n2], wt: Vec3::new(1.0, 0.0, 0.0),
                    uv: [[0.0; 2]; 3], vc: [[1.0; 4]; 3], curv: [0.0; 3], mat_idx, obj_idx, is_outline: true, is_backface: true,
                });
            }
        }
    }

    // Bin triangles into 16-row horizontal strips for dynamic load balancing & O(strip) culling
    const STRIP_H: usize = 16;
    let num_strips = (h + STRIP_H - 1) / STRIP_H;
    let mut opaque_bins: Vec<Vec<u32>> = vec![Vec::new(); num_strips];
    for (ti, tri) in tris.iter().enumerate() {
        let s0 = tri.min_y / STRIP_H;
        let s1 = (tri.max_y / STRIP_H).min(num_strips - 1);
        for s in s0..=s1 {
            opaque_bins[s].push(ti as u32);
        }
    }
    // Back-to-front depth sort for VFX triangles (clean overlapping alpha, ink, smoke & refract ordering!)
    if fx_tris.len() > 1 {
        let mats_sort = &scene.mats;
        fx_tris.sort_unstable_by(|a, b| {
            // Draw refract shells slightly after alpha/additive? Keep true back-to-front by avg NDC Z (larger Z = farther)
            let za = a.sz[0] + a.sz[1] + a.sz[2];
            let zb = b.sz[0] + b.sz[1] + b.sz[2];
            // Draw water (4) first, then alpha/add (1,2) back-to-front, then refract distortion shells (3)
            let order_of = |b: u8| match b {
                4 => 0u8,
                3 => 2u8,
                _ => 1u8,
            };
            let ba = order_of(mats_sort[a.mat_idx].blend);
            let bb = order_of(mats_sort[b.mat_idx].blend);
            ba.cmp(&bb)
                .then_with(|| mats_sort[a.mat_idx].sort_layer.cmp(&mats_sort[b.mat_idx].sort_layer))
                .then_with(|| zb.partial_cmp(&za).unwrap_or(std::cmp::Ordering::Equal))
        });
    }

    let mut fx_bins: Vec<Vec<u32>> = vec![Vec::new(); num_strips];
    for (ti, tri) in fx_tris.iter().enumerate() {
        let s0 = tri.min_y / STRIP_H;
        let s1 = (tri.max_y / STRIP_H).min(num_strips - 1);
        for s in s0..=s1 {
            fx_bins[s].push(ti as u32);
        }
    }

    let mut hdr = vec![[0.0f32; 3]; w * h];
    let mut em_buf = vec![[0.0f32; 3]; w * h];
    let mut depth = vec![f32::INFINITY; w * h];
    let mut flags = vec![0u8; w * h];

    let tris_ref = &tris;
    let fx_tris_ref = &fx_tris;
    let opaque_bins_ref = &opaque_bins;
    let fx_bins_ref = &fx_bins;
    let mats_ref = &scene.mats;
    let lights_ref = &scene.lights;
    let fog_opt = scene.fog;
    let sm_ref = &scene.shadow_map;
    let env_ref = &scene.env;
    let key_dir = scene.key_dir;
    let scenter = scene.scenter;
    let srad = scene.srad;
    let floor_y = scene.floor_y;
    let show_studio_floor = scene.show_studio_floor;
    let floor_max_r = srad * 4.2 + 3.0;
    let floor_max_r2 = floor_max_r * floor_max_r;

    // Pre-project 3D physics particles with screen-space velocity vectors & per-particle lifetime VFX frame
    struct ScreenParticle<'a> {
        sx: f32,
        sy: f32,
        sz: f32,
        rad: f32,
        dir_x: f32,
        dir_y: f32,
        rgb: [f32; 3],
        alpha: f32,
        additive: bool,
        style: u8,
        rot: f32,
        stretch: f32,
        vfx: Option<&'a VfxFrame>,
    }
    let mut screen_particles: Vec<ScreenParticle<'_>> = Vec::new();
    if aov == AovMode::Beauty {
    for em in &engine.state.emitters {
        if em.mesh_kind.is_some() { continue; }
        let origin = em
            .parent
            .as_deref()
            .and_then(|p| engine.resolve_anchor_world_pos_at(p, scene.cur_t))
            .map(|v| [v.x + em.pos[0], v.y + em.pos[1], v.z + em.pos[2]])
            .unwrap_or(em.pos);
        let Some(em_t) = engine.resolved_emitter_time_at(em, scene.cur_t) else { continue; };
        let em_vfx_seq = em.vfx.as_deref().and_then(|vid| scene.emitter_vfx.get(vid));
        for p in evaluate_emitter_at(em, em_t, origin) {
            let clip = vp.transform_vec4(p.pos[0], p.pos[1], p.pos[2], 1.0);
            if clip[3] <= 0.1 { continue; }
            let iw = 1.0 / clip[3];
            let sx = (clip[0] * iw * 0.5 + 0.5) * wf;
            let sy = (0.5 - clip[1] * iw * 0.5) * hf;
            let sz = clip[2] * iw;
            let clip2 = vp.transform_vec4(p.pos[0] + p.vel[0] * 0.05, p.pos[1] + p.vel[1] * 0.05, p.pos[2] + p.vel[2] * 0.05, 1.0);
            let (mut dir_x, mut dir_y) = if clip2[3] > 0.1 {
                let iw2 = 1.0 / clip2[3];
                ((clip2[0] * iw2 * 0.5 + 0.5) * wf - sx, (0.5 - clip2[1] * iw2 * 0.5) * hf - sy)
            } else { (0.0, -1.0) };
            let dl = (dir_x * dir_x + dir_y * dir_y).sqrt();
            if dl > 1e-3 { dir_x /= dl; dir_y /= dl; } else { dir_x = 0.0; dir_y = -1.0; }
            let rad_px = if ortho {
                ((p.size * hf) / (2.0 * ortho_half_h)).clamp(1.0, wf * 0.18)
            } else {
                ((p.size * hf) / (2.0 * clip[3] * tan_half_fov)).clamp(1.0, wf * 0.18)
            };
            let em_vfx = em_vfx_seq.and_then(|seq| {
                if seq.is_empty() { None } else {
                    let idx = ((p.age_u * seq.len() as f32).floor() as usize).min(seq.len() - 1);
                    Some(seq[idx].as_ref())
                }
            });
            let bound = if em_vfx.is_some() { rad_px * 1.45 } else if p.style == 0 { rad_px * (p.stretch + 0.3) } else { rad_px * 1.5 };
            if sx + bound < 0.0 || sx - bound >= wf || sy + bound < 0.0 || sy - bound >= hf { continue; }
            screen_particles.push(ScreenParticle {
                sx, sy, sz, rad: rad_px, dir_x, dir_y,
                rgb: p.rgb_lin, alpha: p.alpha, additive: p.additive, style: p.style, rot: p.rot,
                stretch: p.stretch,
                vfx: em_vfx,
            });
        }
    }
    }
    // Sort alpha particles back-to-front
    if screen_particles.len() > 1 {
        screen_particles.sort_unstable_by(|a, b| b.sz.partial_cmp(&a.sz).unwrap_or(std::cmp::Ordering::Equal));
    }
    let particles_ref = &screen_particles;

    // Pass 1 (Opaque Z+TriID + PBR Shading) in 16-row dynamic strips via persistent thread pool
    {
        let mut strips: Vec<(&mut [[f32; 3]], &mut [[f32; 3]], &mut [f32], &mut [u8])> = hdr
            .chunks_mut(STRIP_H * w)
            .zip(em_buf.chunks_mut(STRIP_H * w))
            .zip(depth.chunks_mut(STRIP_H * w))
            .zip(flags.chunks_mut(STRIP_H * w))
            .map(|(((hc, ec), zc), fc)| (hc, ec, zc, fc))
            .collect();
        let inv_w_f = 1.0 / wf;
        let inv_h_f = 1.0 / hf;
        parallel_for_chunks_mut(&mut strips, 1, |strip_idx, slot| {
            let (hdr_chunk, em_chunk, z_chunk, fl_chunk) = &mut slot[0];
            let y_start = strip_idx * STRIP_H;
            let band_h = hdr_chunk.len() / w;
            let y_end = y_start + band_h;
            let px_cnt = band_h * w;

            let track_overdraw = aov == AovMode::Overdraw;
            STRIP_SCRATCH.with(|cell| {
                let mut scratch = cell.borrow_mut();
                if scratch.0.len() < px_cnt {
                    scratch.0.resize(px_cnt, u32::MAX);
                    scratch.1.resize(px_cnt, 0.0);
                    scratch.2.resize(px_cnt, 0.0);
                }
                if track_overdraw && scratch.3.len() < px_cnt {
                    scratch.3.resize(px_cnt, 0);
                }
                let (tri_ids, bary0, bary1, overdraw) = &mut *scratch;
                tri_ids[..px_cnt].fill(u32::MAX);
                if track_overdraw {
                    overdraw[..px_cnt].fill(0);
                }

                for &ti in &opaque_bins_ref[strip_idx] {
                    let tri = &tris_ref[ti as usize];
                    let tri_mat = &mats_ref[tri.mat_idx];
                    let has_alpha_test = tri_mat.alpha_test > 0.005 && tri_mat.tex.is_some();
                    let has_cutout = tri_mat.cutout[1] > 1e-4 || tri_mat.tear_u > 1e-4 || has_alpha_test;
                    let y0 = tri.min_y.max(y_start);
                    let y1 = tri.max_y.min(y_end - 1);
                    let dw0_dx = (tri.sy[1] - tri.sy[2]) * tri.inv_area;
                    let dw1_dx = (tri.sy[2] - tri.sy[0]) * tri.inv_area;
                    let fx0 = tri.min_x as f32 + 0.5;
                    for py in y0..=y1 {
                        let ly = py - y_start;
                        let fy = py as f32 + 0.5;
                        let mut w0 = ((tri.sx[1] - fx0) * (tri.sy[2] - fy) - (tri.sx[2] - fx0) * (tri.sy[1] - fy)) * tri.inv_area;
                        let mut w1 = ((tri.sx[2] - fx0) * (tri.sy[0] - fy) - (tri.sx[0] - fx0) * (tri.sy[2] - fy)) * tri.inv_area;
                        let row_off = ly * w;
                        for px in tri.min_x..=tri.max_x {
                            let w2 = 1.0 - w0 - w1;
                            if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                                let z = w0 * tri.sz[0] + w1 * tri.sz[1] + w2 * tri.sz[2];
                                let lidx = row_off + px;
                                if z >= -1.0 && z < z_chunk[lidx] {
                                    let mut pass_cutout = true;
                                    if has_cutout {
                                        let pc0 = w0 * tri.inv_w[0];
                                        let pc1 = w1 * tri.inv_w[1];
                                        let pc2 = w2 * tri.inv_w[2];
                                        let inv_pc = 1.0 / (pc0 + pc1 + pc2).max(1e-8);
                                        let (b0, b1, b2) = (pc0 * inv_pc, pc1 * inv_pc, pc2 * inv_pc);
                                        let ru = (tri.uv[0][0] * b0 + tri.uv[1][0] * b1 + tri.uv[2][0] * b2) * tri_mat.uv_scale[0];
                                        let rv = (tri.uv[0][1] * b0 + tri.uv[1][1] * b1 + tri.uv[2][1] * b2) * tri_mat.uv_scale[1];
                                        let (cu, cv) = if tri_mat.uv_swap { (rv, ru) } else { (ru, rv) };
                                        if has_alpha_test {
                                            if let Some(ref tm) = tri_mat.tex {
                                                let tap = super::env::bilinear_tap(tm.width, tm.height, cu, cv);
                                                let tex_a = super::env::sample_tap_a(&tm.albedo, tap);
                                                if tex_a < tri_mat.alpha_test {
                                                    pass_cutout = false;
                                                }
                                            }
                                        }
                                        if pass_cutout && (tri_mat.cutout[1] > 1e-4 || tri_mat.tear_u > 1e-4) {
                                            let sc = tri_mat.cutout[0].max(1.0);
                                            let n1 = vfx_vnoise2(cu * sc, cv * sc);
                                            let n2 = vfx_vnoise2(cu * sc * 2.3 + 5.1, cv * sc * 2.3 + 2.7);
                                            let fbm = n1 * 0.65 + n2 * 0.35;
                                            let tear_edge = if tri_mat.tear_u > 1e-4 {
                                                let ue = cu.clamp(0.0, 1.0);
                                                let edge_v = ((cv - 0.5).abs() * 2.0).clamp(0.0, 1.0);
                                                tri_mat.tear_u * (ue * ue * 1.15 + edge_v * edge_v * ue * 0.55)
                                            } else {
                                                0.0
                                            };
                                            let thr = tri_mat.cutout[1] + tear_edge;
                                            if fbm < thr {
                                                pass_cutout = false;
                                            }
                                        }
                                    }
                                    if pass_cutout {
                                        if track_overdraw {
                                            overdraw[lidx] = overdraw[lidx].saturating_add(1);
                                        }
                                        z_chunk[lidx] = z;
                                        tri_ids[lidx] = ti;
                                        bary0[lidx] = w0;
                                        bary1[lidx] = w1;
                                    }
                                }
                            }
                            w0 += dw0_dx;
                            w1 += dw1_dx;
                        }
                    }
                }

                let od_slice: &[u16] = if track_overdraw { &overdraw[..px_cnt] } else { &[] };
                shade_opaque_strip(
                    &StripShadeCtx {
                        w, y_start, band_h, inv_w_f, inv_h_f, aspect, tan_half_fov,
                        ortho, ortho_half_h, aov, depth_near, depth_far,
                        eye, cam_fwd, cam_right, cam_up, vp, key_dir,
                        show_studio_floor, floor_y, scenter, srad, floor_max_r, floor_max_r2,
                        tris: tris_ref, mats: mats_ref, lights: lights_ref, fog: fog_opt, env: env_ref, sm: sm_ref,
                    },
                    &tri_ids[..px_cnt],
                    &bary0[..px_cnt],
                    &bary1[..px_cnt],
                    od_slice,
                    hdr_chunk,
                    em_chunk,
                    z_chunk,
                    fl_chunk,
                );
                // Release oversized scratch buffers back to allocator after high-res frames
                if scratch.0.capacity() > 131_072 {
                    scratch.0.clear(); scratch.0.shrink_to(65_536);
                    scratch.1.clear(); scratch.1.shrink_to(65_536);
                    scratch.2.clear(); scratch.2.shrink_to(65_536);
                }
                if scratch.3.capacity() > 131_072 {
                    scratch.3.clear(); scratch.3.shrink_to(0);
                }
            });
        });
    }

    if fx_tris.is_empty() && screen_particles.is_empty() {
        return (hdr, em_buf, depth, flags);
    }

    // Full-frame background snapshot ONLY when scene has refractive VFX, PBR water, or physical glass/crystal transmission
    let has_any_refract = fx_tris.iter().any(|t| matches!(mats_ref[t.mat_idx].blend, 3 | 4 | 5));
    let hdr_bg_full: Vec<[f32; 3]> = if has_any_refract { hdr.clone() } else { Vec::new() };
    let hdr_bg_ref = &hdr_bg_full;

    // Pass 2 (AAA Layered VFX + Physical GGX Dielectric Glass/Crystal + Seamless Refraction + Age-Animated Particles)
    {
        let mut strips: Vec<(&mut [[f32; 3]], &mut [[f32; 3]], &[f32], &mut [u8])> = hdr
            .chunks_mut(STRIP_H * w)
            .zip(em_buf.chunks_mut(STRIP_H * w))
            .zip(depth.chunks(STRIP_H * w))
            .zip(flags.chunks_mut(STRIP_H * w))
            .map(|(((hc, ec), zc), fc)| (hc, ec, zc, fc))
            .collect();
        parallel_for_chunks_mut(&mut strips, 1, |strip_idx, slot| {
            let (hdr_chunk, em_chunk, z_chunk, fl_chunk) = &mut slot[0];
            let y_start = strip_idx * STRIP_H;
            let band_h = hdr_chunk.len() / w;
            let y_end = y_start + band_h;

                        for &ti in &fx_bins_ref[strip_idx] {
                            let tri = &fx_tris_ref[ti as usize];
                            let mat = &mats_ref[tri.mat_idx];
                            let y0 = tri.min_y.max(y_start);
                            let y1 = tri.max_y.min(y_end - 1);
                            let dw0_dx = (tri.sy[1] - tri.sy[2]) * tri.inv_area;
                            let dw1_dx = (tri.sy[2] - tri.sy[0]) * tri.inv_area;
                            let fx0 = tri.min_x as f32 + 0.5;

                            for py in y0..=y1 {
                                let ly = py - y_start;
                                let fy = py as f32 + 0.5;
                                let mut w0 = ((tri.sx[1] - fx0) * (tri.sy[2] - fy) - (tri.sx[2] - fx0) * (tri.sy[1] - fy)) * tri.inv_area;
                                let mut w1 = ((tri.sx[2] - fx0) * (tri.sy[0] - fy) - (tri.sx[0] - fx0) * (tri.sy[2] - fy)) * tri.inv_area;
                                let row_off = ly * w;
                                for px in tri.min_x..=tri.max_x {
                                    let w2 = 1.0 - w0 - w1;
                                    if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                                        let z = w0 * tri.sz[0] + w1 * tri.sz[1] + w2 * tri.sz[2];
                                        let lidx = row_off + px;
                                        let z_bg = z_chunk[lidx];
                                        if z < z_bg && z >= -1.0 {
                                            let pc0 = w0 * tri.inv_w[0];
                                            let pc1 = w1 * tri.inv_w[1];
                                            let pc2 = w2 * tri.inv_w[2];
                                            let inv_pc = 1.0 / (pc0 + pc1 + pc2).max(1e-8);
                                            let (b0, b1, b2) = (pc0 * inv_pc, pc1 * inv_pc, pc2 * inv_pc);

                                            // PBR Translucent Water Surface (`blend=water`): Beer-Lambert absorption + refraction + wave specular + contact foam!
                                            if mat.blend == 4 {
                                                let wp = tri.wp[0] * b0 + tri.wp[1] * b1 + tri.wp[2] * b2;
                                                let wn = (tri.wn[0] * b0 + tri.wn[1] * b1 + tri.wn[2] * b2).norm();
                                                let u = (tri.uv[0][0] * b0 + tri.uv[1][0] * b1 + tri.uv[2][0] * b2) * mat.uv_scale[0];
                                                let v = (tri.uv[0][1] * b0 + tri.uv[1][1] * b1 + tri.uv[2][1] * b2) * mat.uv_scale[1];
                                                let has_sub = z_bg.is_finite();
                                                let water_depth = if has_sub {
                                                    (ndc_z_to_view_z(z_bg) - ndc_z_to_view_z(z)).max(0.0)
                                                } else {
                                                    50.0
                                                };
                                                let (w_col, w_em) = super::water::shade_water_pixel(
                                                    px, py, w, h, wp, wn, tri.wt, u, v,
                                                    eye, cam_right, cam_up, water_depth, has_sub,
                                                    mat, lights_ref, env_ref, fog_opt, hdr_bg_ref,
                                                    scene.cur_t,
                                                );
                                                hdr_chunk[lidx] = w_col;
                                                fl_chunk[lidx] |= 2;
                                                if w_em[0] > 0.001 || w_em[1] > 0.001 || w_em[2] > 0.001 {
                                                    em_chunk[lidx][0] += w_em[0];
                                                    em_chunk[lidx][1] += w_em[1];
                                                    em_chunk[lidx][2] += w_em[2];
                                                } else {
                                                    // Attenuate submerged bloom cleanly by water depth
                                                    let keep_em = if has_sub { (-water_depth * (0.20 + mat.opacity * 0.9)).exp() } else { 0.0 };
                                                    em_chunk[lidx][0] *= keep_em;
                                                    em_chunk[lidx][1] *= keep_em;
                                                    em_chunk[lidx][2] *= keep_em;
                                                }
                                                w0 += dw0_dx; w1 += dw1_dx; continue;
                                            }

                                            // Physical GGX Dielectric Glass / Crystal Transmission (`tr=0.05..1.0 ior=1.31..2.4`):
                                            // Screen-space Snell refraction + chromatic dispersion + Beer-Lambert volume tint + GGX specular + Schlick Fresnel + edge glint!
                                            if mat.blend == 5 {
                                                if tri.is_backface {
                                                    w0 += dw0_dx; w1 += dw1_dx; continue;
                                                }
                                                let wp = tri.wp[0] * b0 + tri.wp[1] * b1 + tri.wp[2] * b2;
                                                let mut wn = (tri.wn[0] * b0 + tri.wn[1] * b1 + tri.wn[2] * b2).norm();
                                                let vdir = (eye - wp).norm();
                                                if wn.dot(vdir) < 0.0 { wn = wn * -1.0; }
                                                let ndv = wn.dot(vdir).clamp(0.001, 1.0);
                                                let vc_r = tri.vc[0][0] * b0 + tri.vc[1][0] * b1 + tri.vc[2][0] * b2;
                                                let vc_g = tri.vc[0][1] * b0 + tri.vc[1][1] * b1 + tri.vc[2][1] * b2;
                                                let vc_b = tri.vc[0][2] * b0 + tri.vc[1][2] * b1 + tri.vc[2][2] * b2;
                                                let base_c = [
                                                    (mat.base_lin[0] * vc_r).clamp(0.02, 1.5),
                                                    (mat.base_lin[1] * vc_g).clamp(0.02, 1.5),
                                                    (mat.base_lin[2] * vc_b).clamp(0.02, 1.5),
                                                ];
                                                let ior = mat.ior.clamp(1.05, 2.4);
                                                let f0_s = ((ior - 1.0) / (ior + 1.0)).powi(2);
                                                let fres = (f0_s + (1.0 - f0_s) * (1.0 - ndv).powf(4.2)).clamp(0.02, 0.96);
                                                let tr = (mat.transmission * mat.opacity).clamp(0.05, 0.98);
                                                // Screen-space Snell refraction with subtle chromatic dispersion
                                                let refr_bg = if !hdr_bg_ref.is_empty() {
                                                    let nx_s = wn.dot(cam_right);
                                                    let ny_s = -wn.dot(cam_up);
                                                    let amp = (ior - 1.0).clamp(0.05, 1.0) * (w as f32 * 0.028) * (0.45 + 0.55 * (1.0 - ndv));
                                                    let sx_r = (px as i32 + (nx_s * amp * 1.04) as i32).clamp(0, w as i32 - 1) as usize;
                                                    let sy_r = (py as i32 + (ny_s * amp * 1.04) as i32).clamp(0, h as i32 - 1) as usize;
                                                    let sx_g = (px as i32 + (nx_s * amp) as i32).clamp(0, w as i32 - 1) as usize;
                                                    let sy_g = (py as i32 + (ny_s * amp) as i32).clamp(0, h as i32 - 1) as usize;
                                                    let sx_b = (px as i32 + (nx_s * amp * 0.95) as i32).clamp(0, w as i32 - 1) as usize;
                                                    let sy_b = (py as i32 + (ny_s * amp * 0.95) as i32).clamp(0, h as i32 - 1) as usize;
                                                    [hdr_bg_ref[sy_r * w + sx_r][0], hdr_bg_ref[sy_g * w + sx_g][1], hdr_bg_ref[sy_b * w + sx_b][2]]
                                                } else {
                                                    hdr_chunk[lidx]
                                                };
                                                // Beer-Lambert crystal/glass volume tint: thicker at grazing angles, glowing crystal core!
                                                let thick = (0.35 + (1.0 - ndv) * 1.15).clamp(0.25, 1.8);
                                                let tint = [
                                                    lerp_f32(1.0, base_c[0].powf(0.45), (0.35 + (1.0 - tr) * 0.55).min(0.92)),
                                                    lerp_f32(1.0, base_c[1].powf(0.45), (0.35 + (1.0 - tr) * 0.55).min(0.92)),
                                                    lerp_f32(1.0, base_c[2].powf(0.45), (0.35 + (1.0 - tr) * 0.55).min(0.92)),
                                                ];
                                                let absorb = (-thick * (0.28 + (1.0 - tr) * 0.85)).exp();
                                                let mut col = [
                                                    refr_bg[0] * tint[0] * tr * (0.45 + 0.55 * absorb),
                                                    refr_bg[1] * tint[1] * tr * (0.45 + 0.55 * absorb),
                                                    refr_bg[2] * tint[2] * tr * (0.45 + 0.55 * absorb),
                                                ];
                                                // Internal scatter body color + sky/IBL reflection
                                                let refl_dir = (wn * (2.0 * ndv) - vdir).norm();
                                                let env_refl = super::env::sample_ibl(refl_dir, mat.rough, env_ref);
                                                let body_k = (1.0 - tr * 0.65).clamp(0.15, 0.85);
                                                let amb_sky = super::env::sample_ibl(wn, 0.85, env_ref);
                                                col[0] += base_c[0] * (amb_sky[0] * 0.45 + 0.14) * body_k + env_refl[0] * fres * (1.0 - mat.rough * 0.65);
                                                col[1] += base_c[1] * (amb_sky[1] * 0.45 + 0.14) * body_k + env_refl[1] * fres * (1.0 - mat.rough * 0.65);
                                                col[2] += base_c[2] * (amb_sky[2] * 0.45 + 0.14) * body_k + env_refl[2] * fres * (1.0 - mat.rough * 0.65);
                                                // Full direct GGX specular + subsurface wrap diffuse from all scene lights!
                                                let alpha_g = (mat.rough * mat.rough).max(0.018);
                                                let a2 = alpha_g * alpha_g;
                                                for lt in lights_ref {
                                                    let (ldir, atten) = match lt.kind {
                                                        0 => (lt.pos, lt.intensity),
                                                        _ => {
                                                            let d = lt.pos - wp;
                                                            let dist2 = d.len_sq().max(0.04);
                                                            (d * (1.0 / dist2.sqrt()), lt.intensity / (1.0 + dist2 * 0.16))
                                                        }
                                                    };
                                                    let ndl = wn.dot(ldir).max(0.0);
                                                    let wrap = ((wn.dot(ldir) + 0.55) / 1.55).clamp(0.0, 1.0);
                                                    // Internal crystal back-scatter light transmission
                                                    let back_t = ((-ldir).dot(vdir).max(0.0)).powf(2.5) * tr * 0.45;
                                                    let hvec = (ldir + vdir).norm();
                                                    let ndh = wn.dot(hvec).max(0.0);
                                                    let denom = ndh * ndh * (a2 - 1.0) + 1.0;
                                                    let d_ggx = a2 / (std::f32::consts::PI * denom * denom).max(1e-5);
                                                    let spec = (d_ggx * (fres + 0.12) * 0.28 * ndl).min(6.0);
                                                    let diff = (wrap * 0.32 * body_k + back_t) * atten;
                                                    col[0] += lt.col[0] * (base_c[0] * diff + spec * atten);
                                                    col[1] += lt.col[1] * (base_c[1] * diff + spec * atten);
                                                    col[2] += lt.col[2] * (base_c[2] * diff + spec * atten);
                                                }
                                                // Convex crystal facet edge highlight (Fresnel-modulated so `mod flat` crystals never blow out to milk-white!)
                                                let curv_v = (tri.curv[0] * b0 + tri.curv[1] * b1 + tri.curv[2] * b2).clamp(-1.0, 1.0);
                                                let fres_rim = (1.0 - ndv).powf(2.6);
                                                if mat.edge_amt > 0.005 && curv_v > 0.25 {
                                                    let c_k = smoothstep01((curv_v - 0.25) / 0.65);
                                                    let ek = (c_k * mat.edge_amt * (0.24 + fres_rim * 0.55)).min(0.85);
                                                    col[0] += mat.edge_lin[0] * ek;
                                                    col[1] += mat.edge_lin[1] * ek;
                                                    col[2] += mat.edge_lin[2] * ek;
                                                }
                                                if mat.fresnel > 0.005 {
                                                    let fk = fres_rim * mat.fresnel * 0.85;
                                                    col[0] += base_c[0] * fk;
                                                    col[1] += base_c[1] * fk;
                                                    col[2] += base_c[2] * fk;
                                                }
                                                if mat.em_int > 0.01 {
                                                    let ek = mat.em_int * (0.55 + fres_rim * 0.9);
                                                    col[0] += mat.em_lin[0] * ek;
                                                    col[1] += mat.em_lin[1] * ek;
                                                    col[2] += mat.em_lin[2] * ek;
                                                    let bk = (mat.bloom * 0.55).clamp(0.0, 1.5);
                                                    em_chunk[lidx][0] += mat.em_lin[0] * ek * bk;
                                                    em_chunk[lidx][1] += mat.em_lin[1] * ek * bk;
                                                    em_chunk[lidx][2] += mat.em_lin[2] * ek * bk;
                                                }
                                                hdr_chunk[lidx] = col;
                                                fl_chunk[lidx] |= 2;
                                                w0 += dw0_dx; w1 += dw1_dx; continue;
                                            }

                                            if mat.opacity <= 0.003 { w0 += dw0_dx; w1 += dw1_dx; continue; }
                                            let soft_k = if mat.soft_fade > 0.005 && z_bg.is_finite() {
                                                let dz = (ndc_z_to_view_z(z_bg) - ndc_z_to_view_z(z)).max(0.0);
                                                smoothstep01(dz / mat.soft_fade)
                                            } else {
                                                1.0
                                            };
                                            if soft_k <= 0.003 { w0 += dw0_dx; w1 += dw1_dx; continue; }

                                            let raw_u = (tri.uv[0][0] * b0 + tri.uv[1][0] * b1 + tri.uv[2][0] * b2) * mat.uv_scale[0];
                                            let raw_v = (tri.uv[0][1] * b0 + tri.uv[1][1] * b1 + tri.uv[2][1] * b2) * mat.uv_scale[1];
                                            let (u, v) = if mat.uv_swap { (raw_v, raw_u) } else { (raw_u, raw_v) };
                                            let su = u + mat.uv_scroll[0] * scene.cur_t;
                                            let sv = v + mat.uv_scroll[1] * scene.cur_t;
                                            // Per-vertex heat/tint RGB + smooth tip/edge alpha fade!
                                            let vc_r = tri.vc[0][0] * b0 + tri.vc[1][0] * b1 + tri.vc[2][0] * b2;
                                            let vc_g = tri.vc[0][1] * b0 + tri.vc[1][1] * b1 + tri.vc[2][1] * b2;
                                            let vc_b = tri.vc[0][2] * b0 + tri.vc[1][2] * b1 + tri.vc[2][2] * b2;
                                            let vc_a = (tri.vc[0][3] * b0 + tri.vc[1][3] * b1 + tri.vc[2][3] * b2).clamp(0.0, 1.0);
                                            if vc_a <= 0.003 { w0 += dw0_dx; w1 += dw1_dx; continue; }

                                            // Universal procedural UV reveal/wipe (`clip_u`), alpha feathering (`fade_u`/`fade_v`/`fade_r`), motion streaks & wispy noise
                                            let mut uv_mask = 1.0f32;
                                            let mut streak_boost = 1.0f32;
                                            let mut wisp_shift = 0.0f32;
                                            let c0 = mat.clip_u[0];
                                            let c1 = mat.clip_u[1];
                                            let u_local = if c0 > 1e-4 || c1 < 0.9999 {
                                                let span = c1 - c0;
                                                if span <= 1e-4 { w0 += dw0_dx; w1 += dw1_dx; continue; }
                                                let soft = (span * 0.14).clamp(0.025, 0.08);
                                                if c0 > 1e-4 {
                                                    uv_mask *= smoothstep01((u - c0) / soft);
                                                }
                                                if c1 < 0.9999 {
                                                    uv_mask *= smoothstep01((c1 - u) / soft);
                                                }
                                                if uv_mask <= 0.003 { w0 += dw0_dx; w1 += dw1_dx; continue; }
                                                ((u - c0) / span).clamp(0.0, 1.0)
                                            } else {
                                                u
                                            };
                                            if mat.fade_u[0] > 1e-4 {
                                                uv_mask *= smoothstep01(u_local / mat.fade_u[0]);
                                            }
                                            if mat.fade_u[1] > 1e-4 {
                                                uv_mask *= smoothstep01((1.0 - u_local) / mat.fade_u[1]);
                                            }
                                            if mat.fade_v[0] > 1e-4 {
                                                uv_mask *= smoothstep01(v / mat.fade_v[0]);
                                            }
                                            if mat.fade_v[1] > 1e-4 {
                                                uv_mask *= smoothstep01((1.0 - v) / mat.fade_v[1]);
                                            }
                                            if mat.fade_r[0] > 1e-4 || mat.fade_r[1] > 1e-4 {
                                                let rad = ((u - 0.5).hypot(v - 0.5) * 2.0).clamp(0.0, 1.5);
                                                if mat.fade_r[0] > 1e-4 {
                                                    uv_mask *= smoothstep01(rad / mat.fade_r[0]);
                                                }
                                                if mat.fade_r[1] > 1e-4 {
                                                    uv_mask *= smoothstep01((1.0 - rad) / mat.fade_r[1]);
                                                }
                                            }
                                            if mat.streaks[1] > 1e-4 && uv_mask > 0.003 {
                                                let f = mat.streaks[0].max(1.0);
                                                let amt = mat.streaks[1].clamp(0.0, 1.0);
                                                // Organic domain-warped anime energy filaments stretched along flow U
                                                let warp_v = (vfx_vnoise2(su * 2.4 - scene.cur_t * 1.3, sv * 3.1 + 1.7) - 0.5) * 0.34;
                                                let warp_u = (vfx_vnoise2(su * 1.8 + 4.3, sv * 4.2 - scene.cur_t * 1.1) - 0.5) * 0.16;
                                                let v_w = sv + warp_v;
                                                let u_w = su + warp_u;
                                                let n_fil1 = vfx_vnoise2(u_w * 1.35 - scene.cur_t * 1.9, v_w * f * 1.55);
                                                let n_fil2 = vfx_vnoise2(u_w * 2.9 - scene.cur_t * 2.6 + 5.1, v_w * f * 3.1 + 2.3);
                                                let ridge1 = (1.0 - (n_fil1 * 2.0 - 1.0).abs()).powf(2.1);
                                                let ridge2 = (1.0 - (n_fil2 * 2.0 - 1.0).abs()).powf(1.8);
                                                let spine = (1.0 - ((v - 0.50).abs() * 2.2).clamp(0.0, 1.0)).powf(1.6);
                                                let band = (ridge1 * 0.56 + ridge2 * 0.26 + spine * 0.30).clamp(0.0, 1.0);
                                                uv_mask *= lerp_f32(1.0, band, amt);
                                                streak_boost = 1.0 + (ridge1 * 0.72 + spine * 0.28) * amt * 0.68;
                                                wisp_shift += (1.0 - band) * amt * 0.38;
                                            }
                                            if mat.alpha_noise[1] > 1e-4 && uv_mask > 0.003 {
                                                let sc = mat.alpha_noise[0].max(0.5);
                                                let amt = mat.alpha_noise[1].clamp(0.0, 1.0);
                                                let n1 = vfx_vnoise2(su * sc, sv * sc - scene.cur_t * 1.1);
                                                let n2 = vfx_vnoise2(su * sc * 2.1 + 3.7, sv * sc * 2.1 - scene.cur_t * 1.9);
                                                let fbm = n1 * 0.65 + n2 * 0.35;
                                                let wisp = smoothstep01((fbm - 0.18) / 0.68);
                                                uv_mask *= lerp_f32(1.0, wisp, amt);
                                                wisp_shift += (1.0 - wisp) * amt * 0.32;
                                            }
                                            if mat.erode[0] > 1e-4 && uv_mask > 0.003 {
                                                // Painterly directional 2D domain-warped fBm + ridged anime flame-tongue edge erosion
                                                let amp = mat.erode[0].clamp(0.0, 1.0);
                                                let fq = mat.erode[1].max(1.0);
                                                let t_e = scene.cur_t;
                                                let wu = (vfx_vnoise2(su * fq * 0.42 - t_e * 1.5, sv * fq * 0.85 + 2.1) - 0.5) * 0.46;
                                                let wv = (vfx_vnoise2(su * fq * 0.55 + 6.7 - t_e * 1.8, sv * fq * 0.92 - 3.3) - 0.5) * 0.58;
                                                let e1 = vfx_vnoise2((su + wu) * fq * 0.58 - t_e * 2.4, (sv + wv) * fq * 1.55);
                                                let e2 = vfx_vnoise2((su - wu * 0.6) * fq * 1.35 - t_e * 3.8 + 4.3, (sv - wv * 0.75) * fq * 3.0 + 1.9);
                                                let e3 = vfx_vnoise2(su * fq * 2.95 - t_e * 5.2 + 9.7, (sv + wv * 0.4) * fq * 5.2 - 3.1);
                                                let ridge = (1.0 - (e2 * 2.0 - 1.0).abs()).powf(1.55);
                                                let fbm = (e1 * 0.46 + ridge * 0.36 + e3 * 0.18).clamp(0.0, 1.0);
                                                let edge_d = (1.0 - uv_mask).clamp(0.0, 1.0);
                                                let cut_v = (1.0 - fbm) * amp * (0.30 + 1.05 * edge_d);
                                                let raw_m = (uv_mask - cut_v).clamp(0.0, 1.0);
                                                // Painterly feathery edge contrast (crisp curling flame tongues, zero muddy linear fog)
                                                let sharp_m = smoothstep01((raw_m - 0.05 * amp) / (1.0 - 0.28 * amp).max(0.25));
                                                uv_mask = lerp_f32(raw_m, sharp_m, amp * 0.72);
                                                wisp_shift += ((1.0 - fbm) * 0.72 + (1.0 - uv_mask) * 0.28) * amp * 0.82;
                                            }
                                            let uv_mask_pre_cut = uv_mask;
                                            if mat.alpha_cut[0] > 1e-4 && uv_mask > 0.003 {
                                                // Crisp stylized cel / sakuga alpha cutoff (eliminates blurry/hazy edges!)
                                                let thresh = mat.alpha_cut[0].clamp(0.01, 0.95);
                                                let soft = mat.alpha_cut[1].clamp(0.005, 0.45);
                                                uv_mask = smoothstep01((uv_mask - thresh) / soft);
                                            }
                                            let mut dissolve_edge = 0.0f32;
                                            if mat.dissolve[0] > 1e-4 && uv_mask > 0.003 {
                                                // Animated multi-octave domain-warped fBm dissolve with blazing burning-edge band!
                                                let amt = mat.dissolve[0].clamp(0.0, 1.0);
                                                let fq = mat.dissolve[1].max(0.5);
                                                let edge_w = mat.dissolve[2].clamp(0.015, 0.35);
                                                let td = scene.cur_t;
                                                let dw = (vfx_vnoise2(su * fq * 0.55 - td * 0.7, sv * fq * 0.55 + 1.3) - 0.5) * 0.48;
                                                let d1 = vfx_vnoise2((su + dw) * fq, (sv - dw * 0.6) * fq - td * 0.9);
                                                let d2 = vfx_vnoise2(su * fq * 2.15 + 3.1, sv * fq * 2.15 - td * 1.4);
                                                let d3 = vfx_vnoise2(su * fq * 4.30 - 5.2, sv * fq * 4.30 + 2.7);
                                                let nval = (d1 * 0.56 + d2 * 0.30 + d3 * 0.14).clamp(0.0, 1.0);
                                                let delta = nval - amt;
                                                if delta < -0.015 {
                                                    w0 += dw0_dx; w1 += dw1_dx; continue;
                                                }
                                                uv_mask *= smoothstep01((delta + 0.015) / 0.035);
                                                if delta < edge_w {
                                                    let t_band = (1.0 - (delta.max(0.0) / edge_w)).clamp(0.0, 1.0);
                                                    dissolve_edge = t_band * t_band;
                                                }
                                            }
                                            if uv_mask <= 0.003 { w0 += dw0_dx; w1 += dw1_dx; continue; }

                                            let mut fres_rim = 0.0f32;
                                            let mut ndv_val = 1.0f32;
                                            let mut wp_cached = Vec3::ZERO;
                                            let mut wn_cached = Vec3::new(0.0, 1.0, 0.0);
                                            let mut vdir_cached = Vec3::new(0.0, 0.0, 1.0);
                                            let is_alpha_edge_rim = mat.blend == 1 && mat.em_mask == 3;
                                            let need_surf_geo = mat.fresnel > 0.005
                                                || mat.fresnel_fade > 0.005
                                                || mat.volumetric > 0.01
                                                || mat.blend == 3
                                                || is_alpha_edge_rim
                                                || (mat.ramp_stops >= 2 && mat.ramp_mode == 4);
                                            if need_surf_geo {
                                                wp_cached = tri.wp[0] * b0 + tri.wp[1] * b1 + tri.wp[2] * b2;
                                                wn_cached = (tri.wn[0] * b0 + tri.wn[1] * b1 + tri.wn[2] * b2).norm();
                                                vdir_cached = (eye - wp_cached).norm();
                                                ndv_val = wn_cached.dot(vdir_cached).abs().clamp(0.0, 1.0);
                                                fres_rim = (1.0 - ndv_val).powf(2.4);
                                            }
                                            if mat.fresnel_fade > 0.005 {
                                                uv_mask *= ndv_val.powf(mat.fresnel_fade);
                                                if uv_mask <= 0.003 { w0 += dw0_dx; w1 += dw1_dx; continue; }
                                            }

                                            let (mut rgb, alpha) = if let Some(ref vf) = mat.vfx {
                                                sample_vfx_bilinear(vf, su, sv)
                                            } else if let Some(ref tex) = mat.tex {
                                                // Sample procedural `tex=graph:...` or `tex=...` natively on Pass-2 translucent/additive VFX!
                                                let tap = super::env::bilinear_tap(tex.width, tex.height, su, sv);
                                                let a_lin = super::env::srgb_to_lin(super::env::sample_tap_rgb(&tex.albedo, tap));
                                                let e_lin = if let Some(ref em_buf) = tex.emissive {
                                                    super::env::srgb_to_lin(super::env::sample_tap_rgb(em_buf, tap))
                                                } else {
                                                    [0.0, 0.0, 0.0]
                                                };
                                                let em_k = mat.em_int.max(0.65);
                                                let col = [
                                                    a_lin[0] * mat.base_lin[0] + (e_lin[0] + a_lin[0] * mat.em_lin[0]) * em_k,
                                                    a_lin[1] * mat.base_lin[1] + (e_lin[1] + a_lin[1] * mat.em_lin[1]) * em_k,
                                                    a_lin[2] * mat.base_lin[2] + (e_lin[2] + a_lin[2] * mat.em_lin[2]) * em_k,
                                                ];
                                                let mask_a = if mat.tex_has_alpha {
                                                    let raw_a = super::env::sample_tap_a(&tex.albedo, tap);
                                                    if mat.alpha_cut[0] > 1e-4 {
                                                        let thr = mat.alpha_cut[0].clamp(0.05, 0.95);
                                                        let soft = mat.alpha_cut[1].clamp(0.005, 0.25);
                                                        smoothstep01((raw_a - thr) / soft)
                                                    } else {
                                                        raw_a
                                                    }
                                                } else {
                                                    a_lin[0].max(a_lin[1]).max(a_lin[2]).max(e_lin[0].max(e_lin[1]).max(e_lin[2])).sqrt().clamp(0.0, 1.0)
                                                };
                                                (col, mask_a)
                                            } else if mat.ramp_stops >= 2 {
                                                // Universal 2- or 3-stop energy color ramp (#core -> #mid -> #edge)
                                                let base_rt = match mat.ramp_mode {
                                                    1 => v.clamp(0.0, 1.0),
                                                    2 => u.clamp(0.0, 1.0),
                                                    3 => ((u - 0.5).hypot(v - 0.5) * 2.0).clamp(0.0, 1.0),
                                                    4 => fres_rim.clamp(0.0, 1.0),
                                                    _ => ((v - 0.5).abs() * 2.0).clamp(0.0, 1.0),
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
                                            } else if is_alpha_edge_rim {
                                                // Universal dark-core + glowing-rim alpha material (`blend=alpha em_mask=edge`):
                                                // Pure matte dark core with crisp glowing rim band right inside the eroded alpha contour!
                                                // Only adds normal Fresnel rim when `fresnel > 0.01` so curved ribbons stay 100% free of faceted polygon shimmer.
                                                let edge_band = if mat.alpha_cut[0] > 1e-4 {
                                                    let thr = mat.alpha_cut[0].clamp(0.01, 0.95);
                                                    let rim_w = (mat.alpha_cut[1].max(0.03) + 0.14).clamp(0.06, 0.35);
                                                    (1.0 - smoothstep01((uv_mask_pre_cut - thr) / rim_w)).powf(1.25)
                                                } else {
                                                    (4.0 * uv_mask * (1.0 - uv_mask)).clamp(0.0, 1.0).powf(1.15)
                                                };
                                                let fres_k = if mat.fresnel > 0.01 { fres_rim * mat.fresnel.clamp(0.0, 2.0) * 0.65 } else { 0.0 };
                                                let edge_k = (edge_band * 0.95 + fres_k).clamp(0.0, 1.0);
                                                let ek = edge_k * mat.em_int * 2.1;
                                                (
                                                    [
                                                        mat.base_lin[0] + mat.em_lin[0] * ek,
                                                        mat.base_lin[1] + mat.em_lin[1] * ek,
                                                        mat.base_lin[2] + mat.em_lin[2] * ek,
                                                    ],
                                                    1.0,
                                                )
                                            } else if mat.volumetric > 0.01 && mat.blend == 1 {
                                                // Lit volumetric smoke/explosion/cloud scattering:
                                                // wrapped key-light + Henyey-Greenstein backlit silver lining + point-light bounce + internal core glow!
                                                let vk = mat.volumetric.clamp(0.0, 1.0);
                                                let ndl_wrap = ((wn_cached.dot(scene.key_dir) + 0.55) / 1.55).clamp(0.0, 1.0);
                                                let back_hg = ((-vdir_cached).dot(scene.key_dir)).max(0.0).powf(3.8) * (0.35 + 0.65 * fres_rim);
                                                let mut lit = [
                                                    scene.env.low[0] * 0.28 + scene.env.mid[0] * 0.34 + scene.env.key_col[0] * (ndl_wrap * 0.72 + back_hg * 0.65),
                                                    scene.env.low[1] * 0.28 + scene.env.mid[1] * 0.34 + scene.env.key_col[1] * (ndl_wrap * 0.72 + back_hg * 0.65),
                                                    scene.env.low[2] * 0.28 + scene.env.mid[2] * 0.34 + scene.env.key_col[2] * (ndl_wrap * 0.72 + back_hg * 0.65),
                                                ];
                                                for l in lights_ref.iter().take(6) {
                                                    if l.kind != 0 {
                                                        let to_l = l.pos - wp_cached;
                                                        let d2 = to_l.len_sq().max(0.15);
                                                        let ldir = to_l * (1.0 / d2.sqrt());
                                                        let att = l.intensity / (1.0 + d2 * 0.45);
                                                        let wndl = ((wn_cached.dot(ldir) + 0.65) / 1.65).clamp(0.0, 1.0);
                                                        let pt_hg = ((-vdir_cached).dot(ldir)).max(0.0).powf(3.0) * 0.45;
                                                        let k = att * (wndl * 0.75 + pt_hg);
                                                        lit[0] += l.col[0] * k;
                                                        lit[1] += l.col[1] * k;
                                                        lit[2] += l.col[2] * k;
                                                    }
                                                }
                                                // Internal thermal core glow shining out of cloud crevices (`vc_g` = cavity/heat from vfx_cloud, or inverted Fresnel)
                                                let core_heat = ((1.0 - fres_rim).powf(1.6) * (0.45 + 0.55 * vc_g)).clamp(0.0, 1.0);
                                                let em_k = core_heat * mat.em_int * 1.95;
                                                let base_lit = [
                                                    mat.base_lin[0] * lerp_f32(1.0, lit[0], vk) + mat.em_lin[0] * em_k,
                                                    mat.base_lin[1] * lerp_f32(1.0, lit[1], vk) + mat.em_lin[1] * em_k,
                                                    mat.base_lin[2] * lerp_f32(1.0, lit[2], vk) + mat.em_lin[2] * em_k,
                                                ];
                                                (base_lit, 1.0)
                                            } else {
                                                let e_rgb = [
                                                    mat.base_lin[0] + mat.em_lin[0] * mat.em_int * 2.0,
                                                    mat.base_lin[1] + mat.em_lin[1] * mat.em_int * 2.0,
                                                    mat.base_lin[2] + mat.em_lin[2] * mat.em_int * 2.0,
                                                ];
                                                (e_rgb, 1.0)
                                            };
                                            if mat.volumetric <= 0.01 {
                                                rgb[0] *= vc_r * streak_boost;
                                                rgb[1] *= vc_g * streak_boost;
                                                rgb[2] *= vc_b * streak_boost;
                                            } else {
                                                rgb[0] *= streak_boost;
                                                rgb[1] *= streak_boost;
                                                rgb[2] *= streak_boost;
                                            }
                                            if dissolve_edge > 0.005 {
                                                let dk = dissolve_edge * mat.dissolve_int;
                                                rgb[0] += mat.dissolve_lin[0] * dk;
                                                rgb[1] += mat.dissolve_lin[1] * dk;
                                                rgb[2] += mat.dissolve_lin[2] * dk;
                                            }

                                            if mat.fresnel > 0.005 && !is_alpha_edge_rim {
                                                let boost = 1.0 + fres_rim * mat.fresnel * 2.2;
                                                rgb[0] *= boost; rgb[1] *= boost; rgb[2] *= boost;
                                            }

                                            // Seamless full-frame bilinear chromatic-dispersion heat-haze / shockwave refraction!
                                            if mat.blend == 3 {
                                                let mask = clamp01((alpha.max(fres_rim * 0.85)) * mat.opacity * soft_k * vc_a * uv_mask);
                                                if mask > 0.01 && !hdr_bg_ref.is_empty() {
                                                    let nx_s = wn_cached.dot(cam_right);
                                                    let ny_s = -wn_cached.dot(cam_up);
                                                    // Organic 2-octave curl-noise distortion instead of repetitive sine ripples
                                                    let t_r = scene.cur_t;
                                                    let cx_n = (vfx_vnoise2(su * 6.5 + t_r * 2.4, sv * 6.5 - t_r * 1.9) - 0.5) * 0.9
                                                        + (vfx_vnoise2(su * 13.5 - t_r * 3.8, sv * 13.5 + t_r * 3.1) - 0.5) * 0.45;
                                                    let cy_n = (vfx_vnoise2(su * 6.5 - t_r * 2.1 + 7.3, sv * 6.5 + t_r * 2.6) - 0.5) * 0.9
                                                        + (vfx_vnoise2(su * 13.5 + t_r * 3.4 + 3.1, sv * 13.5 - t_r * 2.9) - 0.5) * 0.45;
                                                    let amp = mat.refract * (w as f32 * 0.036) * mask;
                                                    let dx_base = (nx_s + cx_n * 0.65) * amp;
                                                    let dy_base = (ny_s + cy_n * 0.65) * amp;
                                                    let sample_bg = |fx: f32, fy: f32| -> [f32; 3] {
                                                        let bx = fx.clamp(0.0, (w - 1) as f32);
                                                        let by = fy.clamp(0.0, (h - 1) as f32);
                                                        let x0 = bx.floor() as usize;
                                                        let y0 = by.floor() as usize;
                                                        let x1 = (x0 + 1).min(w - 1);
                                                        let y1 = (y0 + 1).min(h - 1);
                                                        let tx = bx - x0 as f32;
                                                        let ty = by - y0 as f32;
                                                        let c00 = hdr_bg_ref[y0 * w + x0];
                                                        let c10 = hdr_bg_ref[y0 * w + x1];
                                                        let c01 = hdr_bg_ref[y1 * w + x0];
                                                        let c11 = hdr_bg_ref[y1 * w + x1];
                                                        [
                                                            lerp_f32(lerp_f32(c00[0], c10[0], tx), lerp_f32(c01[0], c11[0], tx), ty),
                                                            lerp_f32(lerp_f32(c00[1], c10[1], tx), lerp_f32(c01[1], c11[1], tx), ty),
                                                            lerp_f32(lerp_f32(c00[2], c10[2], tx), lerp_f32(c01[2], c11[2], tx), ty),
                                                        ]
                                                    };
                                                    // RGB chromatic shockwave dispersion
                                                    let refr_r = sample_bg(px as f32 + dx_base * 1.18, py as f32 + dy_base * 1.18)[0];
                                                    let refr_g = sample_bg(px as f32 + dx_base, py as f32 + dy_base)[1];
                                                    let refr_b = sample_bg(px as f32 + dx_base * 0.82, py as f32 + dy_base * 0.82)[2];
                                                    let rim_tint = (fres_rim * 0.42 + dissolve_edge * 0.85) * mask;
                                                    hdr_chunk[lidx][0] = lerp_f32(hdr_chunk[lidx][0], refr_r, mask) + rgb[0] * rim_tint;
                                                    hdr_chunk[lidx][1] = lerp_f32(hdr_chunk[lidx][1], refr_g, mask) + rgb[1] * rim_tint;
                                                    hdr_chunk[lidx][2] = lerp_f32(hdr_chunk[lidx][2], refr_b, mask) + rgb[2] * rim_tint;
                                                    if rim_tint > 0.02 {
                                                        em_chunk[lidx][0] += rgb[0] * rim_tint * 0.72;
                                                        em_chunk[lidx][1] += rgb[1] * rim_tint * 0.72;
                                                        em_chunk[lidx][2] += rgb[2] * rim_tint * 0.72;
                                                    }
                                                }
                                                w0 += dw0_dx; w1 += dw1_dx; continue;
                                            }

                                            // Perceptual quadratic opacity attenuation for additive HDR VFX so o=0.5..0.0 visibly fades smoothly!
                                            let op_eff = if mat.blend == 2 { mat.opacity * mat.opacity } else { mat.opacity };
                                            let a = clamp01((alpha + fres_rim * mat.fresnel * 0.25) * op_eff * soft_k * vc_a * uv_mask);
                                            if a > 0.004 && rgb[0].is_finite() && rgb[1].is_finite() && rgb[2].is_finite() {
                                                let rgb = [rgb[0].clamp(0.0, 10.0), rgb[1].clamp(0.0, 10.0), rgb[2].clamp(0.0, 10.0)];
                                                if mat.blend == 2 {
                                                    // Soft HDR compression on additive overdraw so layered VFX retain saturated outer hues instead of whiteout soup!
                                                    let cur = hdr_chunk[lidx];
                                                    let add_r = rgb[0] * a;
                                                    let add_g = rgb[1] * a;
                                                    let add_b = rgb[2] * a;
                                                    let damp = 1.0 / (1.0 + (cur[0] + cur[1] + cur[2]) * 0.18);
                                                    hdr_chunk[lidx][0] += add_r * damp;
                                                    hdr_chunk[lidx][1] += add_g * damp;
                                                    hdr_chunk[lidx][2] += add_b * damp;
                                                    // Chroma-boosted emissive bloom: keep halo deeply tinted instead of milky white!
                                                    let min_c = add_r.min(add_g).min(add_b);
                                                    let bloom_k = (mat.bloom * 0.68).clamp(0.0, 1.45);
                                                    em_chunk[lidx][0] += (add_r - min_c * 0.42).max(0.0) * bloom_k;
                                                    em_chunk[lidx][1] += (add_g - min_c * 0.42).max(0.0) * bloom_k;
                                                    em_chunk[lidx][2] += (add_b - min_c * 0.42).max(0.0) * bloom_k;
                                                } else {
                                                    hdr_chunk[lidx][0] = lerp_f32(hdr_chunk[lidx][0], rgb[0], a);
                                                    hdr_chunk[lidx][1] = lerp_f32(hdr_chunk[lidx][1], rgb[1], a);
                                                    hdr_chunk[lidx][2] = lerp_f32(hdr_chunk[lidx][2], rgb[2], a);
                                                    if a > 0.12 {
                                                        fl_chunk[lidx] |= 2;
                                                    }
                                                    let lum = rgb[0] * 0.299 + rgb[1] * 0.587 + rgb[2] * 0.114;
                                                    let keep = 1.0 - a;
                                                    if lum < 0.25 {
                                                        em_chunk[lidx][0] *= keep;
                                                        em_chunk[lidx][1] *= keep;
                                                        em_chunk[lidx][2] *= keep;
                                                    } else if (mat.em_int > 0.05 || dissolve_edge > 0.01) && mat.bloom > 0.01 {
                                                        let min_c = rgb[0].min(rgb[1]).min(rgb[2]);
                                                        let eff_em = mat.em_int.max(dissolve_edge * mat.dissolve_int);
                                                        let ek = ((eff_em * 0.42).min(1.25) * mat.bloom).min(1.35) * a;
                                                        em_chunk[lidx][0] = em_chunk[lidx][0] * keep + (rgb[0] - min_c * 0.30).max(0.0) * ek;
                                                        em_chunk[lidx][1] = em_chunk[lidx][1] * keep + (rgb[1] - min_c * 0.30).max(0.0) * ek;
                                                        em_chunk[lidx][2] = em_chunk[lidx][2] * keep + (rgb[2] - min_c * 0.30).max(0.0) * ek;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    w0 += dw0_dx;
                                    w1 += dw1_dx;
                                }
                            }
                        }

                        // Pass 1D: AAA Stylized & Age-Flipbook 3D Physics Particles (with Soft Depth-Fade!)
                        for sp in particles_ref {
                            let bound = if sp.vfx.is_some() { sp.rad * 1.45 } else if sp.style == 0 { sp.rad * (sp.stretch + 0.3) } else { sp.rad * 1.45 };
                            if (sp.sy + bound) < y_start as f32 || (sp.sy - bound) >= y_end as f32 { continue; }
                            let min_y = (sp.sy - bound).floor().max(y_start as f32) as usize;
                            let max_y = (sp.sy + bound).ceil().min((y_end - 1) as f32) as usize;
                            if min_y > max_y { continue; }
                            let min_x = (sp.sx - bound).floor().max(0.0) as usize;
                            let max_x = (sp.sx + bound).ceil().min((w - 1) as f32) as usize;
                            let inv_r = 1.0 / sp.rad.max(1.0);
                            let (sr, cr) = sp.rot.sin_cos();
                            let p_vz = ndc_z_to_view_z(sp.sz);
                            for py in min_y..=max_y {
                                let ly = py - y_start;
                                let dy = py as f32 + 0.5 - sp.sy;
                                for px in min_x..=max_x {
                                    let dx = px as f32 + 0.5 - sp.sx;
                                    let lidx = ly * w + px;
                                    let z_bg = z_chunk[lidx];
                                    if sp.sz >= z_bg { continue; }
                                    let soft_k = if z_bg.is_finite() {
                                        smoothstep01(((ndc_z_to_view_z(z_bg) - p_vz).max(0.0)) / 0.32)
                                    } else {
                                        1.0
                                    };
                                    if soft_k <= 0.005 { continue; }

                                    if let Some(vf) = sp.vfx {
                                        let rx = (dx * cr - dy * sr) * inv_r;
                                        let ry = (dx * sr + dy * cr) * inv_r;
                                        let r_dist = (rx * rx + ry * ry).sqrt();
                                        if r_dist >= 1.0 { continue; }
                                        let radial_feather = smoothstep01((1.0 - r_dist) / 0.28);
                                        let (vrgb, va) = sample_vfx_bilinear(vf, rx * 0.5 + 0.5, ry * 0.5 + 0.5);
                                        let a = clamp01(va * sp.alpha * soft_k * radial_feather);
                                        if a <= 0.004 { continue; }
                                        if sp.additive {
                                            hdr_chunk[lidx][0] += vrgb[0] * a;
                                            hdr_chunk[lidx][1] += vrgb[1] * a;
                                            hdr_chunk[lidx][2] += vrgb[2] * a;
                                            em_chunk[lidx][0] += vrgb[0] * a * 0.75;
                                            em_chunk[lidx][1] += vrgb[1] * a * 0.75;
                                            em_chunk[lidx][2] += vrgb[2] * a * 0.75;
                                        } else {
                                            hdr_chunk[lidx][0] = lerp_f32(hdr_chunk[lidx][0], vrgb[0], a);
                                            hdr_chunk[lidx][1] = lerp_f32(hdr_chunk[lidx][1], vrgb[1], a);
                                            hdr_chunk[lidx][2] = lerp_f32(hdr_chunk[lidx][2], vrgb[2], a);
                                        }
                                        continue;
                                    }

                                    let shape_v = match sp.style {
                                        0 => {
                                            let along = (dx * sp.dir_x + dy * sp.dir_y) * inv_r;
                                            let across = (-dx * sp.dir_y + dy * sp.dir_x) * inv_r;
                                            let len_t = (along / sp.stretch.max(0.5)).abs();
                                            let wid_t = (across / (0.28 * (1.0 - len_t * 0.75).max(0.1))).abs();
                                            let d = len_t + wid_t;
                                            if d >= 1.0 { 0.0 } else { (1.0 - d).powf(1.5) }
                                        }
                                        1 => {
                                            let rx = (dx * cr - dy * sr) * inv_r;
                                            let ry = (dx * sr + dy * cr) * inv_r;
                                            let ax = rx.abs();
                                            let ay = ry.abs();
                                            let star_h = (1.0 - (ax * 0.72 + ay * 4.4)).max(0.0);
                                            let star_v = (1.0 - (ay * 0.72 + ax * 4.4)).max(0.0);
                                            let core = (1.0 - (ax + ay) * 2.1).max(0.0);
                                            clamp01(star_h.max(star_v).powf(1.35) + core * 0.9)
                                        }
                                        2 => {
                                            // Silky fluffy volumetric smoke puff: smooth radial Gaussian core + gentle outer cloud lobes (ZERO central pinwheel pinch!)
                                            let rx = (dx * cr - dy * sr) * inv_r;
                                            let ry = (dx * sr + dy * cr) * inv_r;
                                            let r = (rx * rx + ry * ry).sqrt();
                                            if r >= 1.22 { 0.0 } else {
                                                let ang = ry.atan2(rx);
                                                let edge_w = (r * 1.45).min(1.0);
                                                let lobe = 0.94 + edge_w * (0.14 * (ang * 3.0 + sp.rot).sin() + 0.08 * (ang * 5.0 - sp.rot * 1.3).cos());
                                                let u = (r / lobe).clamp(0.0, 1.0);
                                                (1.0 - u * u).powf(1.85) * 0.72
                                            }
                                        }
                                        4 => {
                                            // Ground-oriented foreshortened shock ring disc
                                            let rx = dx * inv_r;
                                            let ry = (dy * inv_r) * 2.4;
                                            let r = (rx * rx + ry * ry).sqrt();
                                            let ring = 1.0 - ((r - 0.72).abs() / 0.22).clamp(0.0, 1.0);
                                            ring * ring
                                        }
                                        5 => {
                                            // Crisp glowing voxel square cube
                                            let ax = (dx * inv_r).abs();
                                            let ay = (dy * inv_r).abs();
                                            let m = ax.max(ay);
                                            if m >= 1.0 { 0.0 } else { (1.0 - ((m - 0.65) / 0.35).clamp(0.0, 1.0)).powf(0.8) }
                                        }
                                        6 => {
                                            // Crisp hollow neon square frame (`□`)
                                            let ax = (dx * inv_r).abs();
                                            let ay = (dy * inv_r).abs();
                                            let m = ax.max(ay);
                                            if m >= 1.05 || m <= 0.45 { 0.0 } else {
                                                let edge = 1.0 - ((m - 0.78).abs() / 0.24).clamp(0.0, 1.0);
                                                edge * edge
                                            }
                                        }
                                        7 => {
                                            // Soft glowing circular ember / magic mote / bokeh orb
                                            let r = (dx * inv_r).hypot(dy * inv_r);
                                            if r >= 1.0 { 0.0 } else { (1.0 - r * r).powf(2.2) }
                                        }
                                        8 => {
                                            // Silky filled tumbling notched petal / leaf / feather billboard (soft center-weighted gradient, zero hollow ring!)
                                            let rx = (dx * cr - dy * sr) * inv_r;
                                            let ry = (dx * sr + dy * cr) * inv_r;
                                            let sx = rx * 0.88;
                                            let sy = ry * (1.42 - 0.24 * sx.clamp(-1.0, 1.0));
                                            let d = sx.hypot(sy);
                                            let notch = if sx > 0.32 {
                                                let nt = ((sx - 0.32) / 0.68).clamp(0.0, 1.0);
                                                let nc = (1.0 - (sy.abs() / 0.28).min(1.0)).max(0.0);
                                                nt * nc * 0.28
                                            } else { 0.0 };
                                            let eff = d + notch;
                                            if eff >= 1.0 { 0.0 } else {
                                                let edge = ((1.0 - eff) / 0.28).clamp(0.0, 1.0);
                                                let body = (1.0 - eff * 0.45).clamp(0.0, 1.0);
                                                let tip_glow = ((sx * 0.5 + 0.5).clamp(0.0, 1.0)) * 0.22;
                                                (edge * (0.52 + 0.38 * body + tip_glow)).clamp(0.0, 0.92)
                                            }
                                        }
                                        9 => {
                                            // Crisp filled 5-petal notched rosette / flower billboard with soft luminous core
                                            let rx = (dx * cr - dy * sr) * inv_r;
                                            let ry = (dx * sr + dy * cr) * inv_r;
                                            let r = rx.hypot(ry);
                                            if r >= 1.05 { 0.0 } else {
                                                let ang = ry.atan2(rx);
                                                let c5 = (ang * 5.0).cos();
                                                let cleft = c5.max(0.0).powi(4) * 0.14;
                                                let r_lim = 0.76 + 0.24 * c5 - cleft;
                                                if r >= r_lim { 0.0 } else {
                                                    let u = r / r_lim.max(0.1);
                                                    let aa = ((1.0 - u) / 0.18).clamp(0.0, 1.0);
                                                    let core = (1.0 - (r / 0.26).min(1.0)).powf(1.8) * 0.45;
                                                    (aa * (0.58 + 0.25 * (1.0 - u * 0.5) + core)).clamp(0.0, 0.95)
                                                }
                                            }
                                        }
                                        _ => {
                                            let rx = (dx * cr - dy * sr) * inv_r;
                                            let ry = (dx * sr + dy * cr) * inv_r;
                                            let d = rx.abs() * 1.15 + ry.abs() * 0.85;
                                            if d >= 1.0 { 0.0 } else { (1.0 - d).powf(1.2) }
                                        }
                                    };
                                    if shape_v <= 0.004 { continue; }
                                    let a = clamp01(sp.alpha * shape_v * soft_k);
                                    let hot = if sp.additive && shape_v > 0.62 { (shape_v - 0.62) * 1.6 } else { 0.0 };
                                    if sp.additive {
                                        hdr_chunk[lidx][0] += (sp.rgb[0] + hot) * a;
                                        hdr_chunk[lidx][1] += (sp.rgb[1] + hot) * a;
                                        hdr_chunk[lidx][2] += (sp.rgb[2] + hot * 0.9) * a;
                                        em_chunk[lidx][0] += sp.rgb[0] * a * 0.75;
                                        em_chunk[lidx][1] += sp.rgb[1] * a * 0.75;
                                        em_chunk[lidx][2] += sp.rgb[2] * a * 0.75;
                                    } else {
                                        hdr_chunk[lidx][0] = lerp_f32(hdr_chunk[lidx][0], sp.rgb[0], a);
                                        hdr_chunk[lidx][1] = lerp_f32(hdr_chunk[lidx][1], sp.rgb[1], a);
                                        hdr_chunk[lidx][2] = lerp_f32(hdr_chunk[lidx][2], sp.rgb[2], a);
                                    }
                                }
                            }
                        }
        });
    }

    (hdr, em_buf, depth, flags)
}

#[inline(always)]
fn vfx_hash2(ix: i32, iy: i32) -> f32 {
    let mut h = (ix as u32).wrapping_mul(374761393).wrapping_add((iy as u32).wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0x00ff_ffff) as f32 * (1.0 / 16777216.0)
}

#[inline(always)]
fn vfx_vnoise2(x: f32, y: f32) -> f32 {
    let fx = x.floor();
    let fy = y.floor();
    let ix = fx as i32;
    let iy = fy as i32;
    let ux = x - fx;
    let uy = y - fy;
    let sx = ux * ux * (3.0 - 2.0 * ux);
    let sy = uy * uy * (3.0 - 2.0 * uy);
    let a = vfx_hash2(ix, iy);
    let b = vfx_hash2(ix + 1, iy);
    let c = vfx_hash2(ix, iy + 1);
    let d = vfx_hash2(ix + 1, iy + 1);
    lerp_f32(lerp_f32(a, b, sx), lerp_f32(c, d, sx), sy)
}


