//! Fast VFX Additive Occlusion & HDR `#FFFFFF` Whiteout Burn Analyzer (`query vfx`).
//! Detects when a hero character is >25% occluded by additive VFX or >12% burned to `#FFFFFF`.

use std::collections::HashSet;

use crate::math::{Mat4, Vec3};
use crate::scene::SceneEngine;

#[derive(Clone, Debug, Default)]
pub struct VfxBurnOcclusionReport {
    pub char_occlusion_pct: f32,
    pub frame_whiteout_pct: f32,
    pub char_whiteout_pct: f32,
    pub occlusion_alert: bool,
    pub whiteout_alert: bool,
    pub culprits: Vec<String>,
}

fn project_aabb_screen(mn: Vec3, mx: Vec3, vp: &Mat4) -> Option<(f32, f32, f32, f32, f32)> {
    let corners = [
        Vec3::new(mn.x, mn.y, mn.z), Vec3::new(mx.x, mn.y, mn.z),
        Vec3::new(mn.x, mx.y, mn.z), Vec3::new(mx.x, mx.y, mn.z),
        Vec3::new(mn.x, mn.y, mx.z), Vec3::new(mx.x, mn.y, mx.z),
        Vec3::new(mn.x, mx.y, mx.z), Vec3::new(mx.x, mx.y, mx.z),
    ];
    let (mut x0, mut y0) = (f32::MAX, f32::MAX);
    let (mut x1, mut y1) = (f32::MIN, f32::MIN);
    let mut z_sum = 0.0f32;
    let mut cnt = 0usize;
    for c in corners {
        let v = vp.transform_vec4(c.x, c.y, c.z, 1.0);
        if v[3] > 0.05 {
            let nx = (v[0] / v[3]).clamp(-1.5, 1.5);
            let ny = (v[1] / v[3]).clamp(-1.5, 1.5);
            x0 = x0.min(nx); x1 = x1.max(nx);
            y0 = y0.min(ny); y1 = y1.max(ny);
            z_sum += v[3];
            cnt += 1;
        }
    }
    if cnt == 0 { None } else { Some((x0, y0, x1, y1, z_sum / cnt as f32)) }
}

/// Evaluate additive VFX occlusion (>25% warning) and `#FFFFFF` whiteout burn (>12% warning) at time `t`.
pub fn compute_vfx_burn_and_occlusion(engine: &SceneEngine, t: f32) -> VfxBurnOcclusionReport {
    let mut rep = VfxBurnOcclusionReport::default();
    let built = engine.build_all_meshes_at(t);
    if built.is_empty() {
        return rep;
    }

    let bound_ids: HashSet<&str> = engine
        .state
        .rigs
        .values()
        .flat_map(|r| r.bindings.iter().map(|s| s.as_str()))
        .collect();

    let mut char_min = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut char_max = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    let mut has_char = false;
    let mut has_vfx_or_em = !engine.state.emitters.is_empty();
    let mut add_vfx: Vec<(String, Vec3, Vec3, f32, f32)> = Vec::new();

    for (o, m, wm) in &built {
        if o.is_ref || m.positions.is_empty() {
            continue;
        }
        let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for &p in &m.positions {
            let wp = wm.transform_point(Vec3::from_arr(p));
            mn = mn.min(wp);
            mx = mx.max(wp);
        }
        let mat = engine.state.materials.get(&o.material);
        let is_add_vfx = mat.map(|mt| mt.blend == "add" || (mt.blend != "alpha" && mt.vfx.is_some())).unwrap_or(false)
            || o.kind.starts_with("vfx_");
        let is_high_em = mat.map(|mt| mt.emissive_intensity >= 1.2).unwrap_or(false);
        if is_add_vfx || is_high_em {
            has_vfx_or_em = true;
        }
        if is_add_vfx {
            let (ei, op) = mat
                .map(|mt| {
                    let (_, e, a) = engine.resolved_object_mat_at(o, mt, t);
                    (e, a)
                })
                .unwrap_or((1.0, 1.0));
            if op > 0.04 {
                add_vfx.push((o.id.clone(), mn, mx, op, ei));
            }
        } else {
            let is_ground = matches!(o.kind.as_str(), "plane" | "floor" | "terrain");
            let is_hero = o.rig_attach.is_some() || bound_ids.contains(o.id.as_str()) || !is_ground;
            if is_hero {
                char_min = char_min.min(mn);
                char_max = char_max.max(mx);
                has_char = true;
            }
        }
    }

    let (eye, tgt, fov, roll) = engine.resolved_camera_full_at(t);
    let view = Mat4::look_at(eye, tgt, Vec3::new(0.0, 1.0, 0.0));
    let proj = Mat4::perspective(fov, 4.0 / 3.0, 0.05, 250.0);
    let vp = proj.mul(view);

    // 1. Estimate additive VFX occlusion over hero character silhouette (16x16 grid)
    let mut char_ndc: Option<(f32, f32, f32, f32)> = None;
    if has_char {
        if let Some((cx0, cy0, cx1, cy1, cz)) = project_aabb_screen(char_min, char_max, &vp) {
            char_ndc = Some((cx0, cy0, cx1, cy1));
            const G: usize = 16;
            let cw = (cx1 - cx0).max(0.01);
            let ch = (cy1 - cy0).max(0.01);
            let mut trans = [1.0f32; G * G];
            for (vid, mn, mx, op, ei) in &add_vfx {
                let Some((vx0, vy0, vx1, vy1, vz)) = project_aabb_screen(*mn, *mx, &vp) else { continue; };
                if vz > cz + 0.35 {
                    continue;
                }
                let ux0 = (((vx0 - cx0) / cw) * G as f32).floor().clamp(0.0, (G - 1) as f32) as usize;
                let ux1 = (((vx1 - cx0) / cw) * G as f32).ceil().clamp(0.0, (G - 1) as f32) as usize;
                let uy0 = (((vy0 - cy0) / ch) * G as f32).floor().clamp(0.0, (G - 1) as f32) as usize;
                let uy1 = (((vy1 - cy0) / ch) * G as f32).ceil().clamp(0.0, (G - 1) as f32) as usize;
                if vx1 < cx0 || vx0 > cx1 || vy1 < cy0 || vy0 > cy1 {
                    continue;
                }
                let block = (op.min(1.0) * (ei / 3.5).clamp(0.18, 0.72)).clamp(0.0, 0.78);
                let mut hits = 0usize;
                for py in uy0..=uy1 {
                    for px in ux0..=ux1 {
                        trans[py * G + px] *= 1.0 - block;
                        hits += 1;
                    }
                }
                if (hits as f32 / (G * G) as f32) * block > 0.08 && !rep.culprits.contains(vid) {
                    rep.culprits.push(vid.clone());
                }
            }
            let occ_mean: f32 = trans.iter().map(|&tr| 1.0 - tr).sum::<f32>() / (G * G) as f32;
            rep.char_occlusion_pct = (occ_mean.clamp(0.0, 1.0) * 1000.0).round() / 10.0;
        }
    }

    // 2. Fast 128x96 no-SSAA beauty pass to measure exact `#FFFFFF` whiteout burn percentage
    if has_vfx_or_em {
        let mut snap = engine.snapshot_for_read();
        snap.state.timeline.time = t;
        snap.state.camera.roll = roll;
        let (rw, rh) = (128u32, 96u32);
        let rgba = super::render_rgba_with_cam_ex(&snap, rw, rh, eye, tgt, fov, false, 64, 128);
        let total_px = (rw * rh) as usize;
        let mut frame_burn = 0usize;
        let mut char_px = 0usize;
        let mut char_burn = 0usize;

        let char_px_box = char_ndc.map(|(x0, y0, x1, y1)| {
            let px0 = ((x0 * 0.5 + 0.5) * rw as f32).floor().clamp(0.0, (rw - 1) as f32) as usize;
            let px1 = ((x1 * 0.5 + 0.5) * rw as f32).ceil().clamp(0.0, (rw - 1) as f32) as usize;
            let py0 = ((0.5 - y1 * 0.5) * rh as f32).floor().clamp(0.0, (rh - 1) as f32) as usize;
            let py1 = ((0.5 - y0 * 0.5) * rh as f32).ceil().clamp(0.0, (rh - 1) as f32) as usize;
            (px0, py0, px1, py1)
        });

        for y in 0..rh as usize {
            for x in 0..rw as usize {
                let p = (y * rw as usize + x) * 4;
                let burned = rgba[p] >= 250 && rgba[p + 1] >= 250 && rgba[p + 2] >= 250;
                if burned {
                    frame_burn += 1;
                }
                if let Some((bx0, by0, bx1, by1)) = char_px_box {
                    if x >= bx0 && x <= bx1 && y >= by0 && y <= by1 {
                        char_px += 1;
                        if burned {
                            char_burn += 1;
                        }
                    }
                }
            }
        }
        rep.frame_whiteout_pct = ((frame_burn as f32 / total_px.max(1) as f32) * 1000.0).round() / 10.0;
        rep.char_whiteout_pct = if char_px > 0 {
            ((char_burn as f32 / char_px as f32) * 1000.0).round() / 10.0
        } else {
            rep.frame_whiteout_pct
        };
    }

    rep.occlusion_alert = rep.char_occlusion_pct > 25.0;
    rep.whiteout_alert = rep.char_whiteout_pct > 12.0 || rep.frame_whiteout_pct > 12.0;
    rep
}
