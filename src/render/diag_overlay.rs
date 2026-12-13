// Diagnostic X-Ray Skeleton, IK Targets & Center-of-Mass Overlay for AI Visual QA (0 external deps)

use crate::math::{Mat4, Vec3};
use crate::scene::SceneEngine;

fn project_pt(vp: Mat4, p: Vec3, wf: f32, hf: f32) -> Option<(f32, f32)> {
    let c = vp.transform_vec4(p.x, p.y, p.z, 1.0);
    if c[3] < 0.05 {
        return None;
    }
    let iw = 1.0 / c[3];
    Some(((c[0] * iw * 0.5 + 0.5) * wf, (0.5 - c[1] * iw * 0.5) * hf))
}

#[inline]
fn put_px(rgba: &mut [u8], w: usize, h: usize, x: i32, y: i32, col: [u8; 3]) {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
        return;
    }
    let idx = (y as usize * w + x as usize) * 4;
    if idx + 3 < rgba.len() {
        rgba[idx] = col[0];
        rgba[idx + 1] = col[1];
        rgba[idx + 2] = col[2];
        rgba[idx + 3] = 255;
    }
}

fn draw_disc(rgba: &mut [u8], w: usize, h: usize, cx: f32, cy: f32, r: i32, col: [u8; 3]) {
    let ix = cx.round() as i32;
    let iy = cy.round() as i32;
    let r2 = r * r;
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r2 {
                put_px(rgba, w, h, ix + dx, iy + dy, col);
            }
        }
    }
}

fn draw_line(rgba: &mut [u8], w: usize, h: usize, x0: f32, y0: f32, x1: f32, y1: f32, thick: i32, col: [u8; 3]) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    for s in 0..=steps {
        let u = s as f32 / steps as f32;
        let px = (x0 + dx * u).round() as i32;
        let py = (y0 + dy * u).round() as i32;
        for oy in -thick..=thick {
            for ox in -thick..=thick {
                if ox * ox + oy * oy <= thick * thick + 1 {
                    put_px(rgba, w, h, px + ox, py + oy, col);
                }
            }
        }
    }
}

fn draw_cross(rgba: &mut [u8], w: usize, h: usize, cx: f32, cy: f32, arm: i32, col: [u8; 3]) {
    let ix = cx.round() as i32;
    let iy = cy.round() as i32;
    for d in -arm..=arm {
        put_px(rgba, w, h, ix + d, iy, col);
        put_px(rgba, w, h, ix + d, iy + 1, col);
        put_px(rgba, w, h, ix, iy + d, col);
        put_px(rgba, w, h, ix + 1, iy + d, col);
    }
}

fn bone_color(name: &str) -> [u8; 3] {
    let low = name.to_ascii_lowercase();
    if low.ends_with("_l") || low.starts_with("left") || low.contains("left") {
        [60, 235, 255] // Cyan = Left
    } else if low.ends_with("_r") || low.starts_with("right") || low.contains("right") {
        [255, 160, 50] // Orange = Right
    } else {
        [255, 240, 75] // Yellow = Spine / Center
    }
}

/// Overlay X-ray skeleton bones, joint markers, IK targets, and Center-of-Mass plumb-line onto `rgba`.
pub(super) fn draw_skeleton_overlay_rgba(
    engine: &SceneEngine,
    rgba: &mut [u8],
    w: usize,
    h: usize,
    eye: Vec3,
    target: Vec3,
    fov: f32,
) {
    if engine.state.rigs.is_empty() {
        return;
    }
    let wf = w as f32;
    let hf = h as f32;
    let aspect = wf / hf.max(1.0);
    let cam_fwd = (target - eye).norm();
    let base_right = cam_fwd.cross(Vec3::new(0.0, 1.0, 0.0)).norm();
    let base_up = base_right.cross(cam_fwd).norm();
    let (rs, rc) = engine.state.camera.roll.to_radians().sin_cos();
    let cam_up = (base_up * rc - base_right * rs).norm();
    let view = Mat4::look_at(eye, target, cam_up);
    let proj = if engine.state.camera.ortho {
        let oh = engine.state.camera.ortho_height.max(0.5);
        let half_h = oh * 0.5;
        let half_w = half_h * aspect;
        let near = 0.1f32;
        let far = 200.0f32;
        Mat4 {
            m: [
                1.0 / half_w, 0.0, 0.0, 0.0,
                0.0, 1.0 / half_h, 0.0, 0.0,
                0.0, 0.0, -2.0 / (far - near), 0.0,
                0.0, 0.0, -(far + near) / (far - near), 1.0,
            ],
        }
    } else {
        Mat4::perspective(fov, aspect, 0.1, 200.0)
    };
    let vp = proj.mul(view);
    let t = engine.state.timeline.time;
    let has_springs = engine.state.rigs.values().any(|r| !r.springs.is_empty());
    let nla_clip = engine.synthesize_nla_clip_at(t, has_springs);
    let clip = nla_clip.as_ref().or_else(|| engine.active_clip());
    let obj_map: std::collections::HashMap<&str, &crate::scene::SceneObject> =
        engine.state.objects.iter().map(|o| (o.id.as_str(), o)).collect();
    let (rig_world_poses, _) = engine.solve_all_rigs_at(t, clip, &obj_map);

    for (rid, rig) in &engine.state.rigs {
        let Some(world_pose) = rig_world_poses.get(rid.as_str()) else { continue; };
        let mut com_sum = Vec3::ZERO;
        let mut com_w = 0.0f32;
        for (bi, b) in rig.bones.iter().enumerate() {
            let wm = world_pose[bi];
            let head = wm.transform_point(Vec3::ZERO);
            let local_tail = Vec3::from_arr(b.tail) - Vec3::from_arr(b.head);
            let tail = wm.transform_point(local_tail);
            let col = bone_color(&b.name);

            if let (Some((x0, y0)), Some((x1, y1))) = (project_pt(vp, head, wf, hf), project_pt(vp, tail, wf, hf)) {
                draw_line(rgba, w, h, x0, y0, x1, y1, 2, [10, 12, 16]);
                draw_line(rgba, w, h, x0, y0, x1, y1, 1, col);
                draw_disc(rgba, w, h, x0, y0, 4, [12, 14, 18]);
                draw_disc(rgba, w, h, x0, y0, 2, [255, 255, 255]);
            }

            let low = b.name.to_ascii_lowercase();
            let mw = if low.contains("hip") || low.contains("pelvis") || low.contains("torso") {
                4.0
            } else if low.contains("chest") || low.contains("spine") {
                3.0
            } else {
                1.0
            };
            com_sum = com_sum + ((head + tail) * 0.5) * mw;
            com_w += mw;
        }

        // IK targets (red crosshairs — supports both static/keyed IK and live dynamic `ik_track` targets!)
        for ik in &rig.ik_chains {
            let pos = if let Some(ref tref) = ik.target_ref {
                engine
                    .resolve_anchor_world_pos_at(tref, t)
                    .map(|p| (p + Vec3::from_arr(ik.target_offset)).to_arr())
                    .unwrap_or(ik.target)
            } else {
                let ik_key = format!("{}:ik:{}", rig.id, ik.id);
                clip.and_then(|c| c.sample_target(&ik_key, "pos", t))
                    .unwrap_or(ik.target)
            };
            if let Some((ix, iy)) = project_pt(vp, Vec3::from_arr(pos), wf, hf) {
                draw_cross(rgba, w, h, ix, iy, 7, [255, 50, 80]);
            }
        }

        // Center of Mass + ground plumb line (magenta)
        if com_w > 1e-4 {
            let com = com_sum / com_w;
            let ground_com = Vec3::new(com.x, 0.0, com.z);
            if let (Some((cx, cy)), Some((gx, gy))) = (project_pt(vp, com, wf, hf), project_pt(vp, ground_com, wf, hf)) {
                draw_line(rgba, w, h, cx, cy, gx, gy, 1, [240, 70, 255]);
                draw_disc(rgba, w, h, cx, cy, 5, [240, 70, 255]);
                draw_disc(rgba, w, h, gx, gy, 4, [255, 180, 255]);
            }
        }
    }
}
