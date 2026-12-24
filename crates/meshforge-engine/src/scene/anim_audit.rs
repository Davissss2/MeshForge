// Full Geometric Animation Audit (R6, R15, Mixamo & Custom Skinned Rigs — fwjelaa CHECKS parity)
// Returns structured JSON with:
//   foot_floor_penetration, planted_foot_slide, limb_torso_clip, weapon_body_clip (via ref_tool),
//   single_frame_snap, loop_seam_delta, missing_hit_marker
// while preserving all legacy fields (`ground_penetration`, `foot_sliding`, `velocity_spikes`,
// `loop_seam_pops`, `joint_limit_violations`, `tool_tip_up_y`, `clipping_check`, `warnings`).

use serde_json::{json, Value};
use std::collections::HashSet;

use crate::math::{euler_deg_to_quat, Mat4, Vec3};
use crate::rig::RigDef;
use super::{SceneEngine, SceneObject};

fn r3(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

fn mat4_rot_to_quat(m: &Mat4) -> [f32; 4] {
    // Column-major upper-left 3x3 normalized to remove scale
    let c0 = Vec3::new(m.m[0], m.m[1], m.m[2]);
    let c1 = Vec3::new(m.m[4], m.m[5], m.m[6]);
    let c2 = Vec3::new(m.m[8], m.m[9], m.m[10]);
    let l0 = c0.len().max(1e-6);
    let l1 = c1.len().max(1e-6);
    let l2 = c2.len().max(1e-6);
    let (r00, r10, r20) = (c0.x / l0, c0.y / l0, c0.z / l0);
    let (r01, r11, r21) = (c1.x / l1, c1.y / l1, c1.z / l1);
    let (r02, r12, r22) = (c2.x / l2, c2.y / l2, c2.z / l2);
    let tr = r00 + r11 + r22;
    let (qx, qy, qz, qw) = if tr > 0.0 {
        let s = (tr + 1.0).max(1e-8).sqrt() * 2.0;
        ((r21 - r12) / s, (r02 - r20) / s, (r10 - r01) / s, 0.25 * s)
    } else if r00 > r11 && r00 > r22 {
        let s = (1.0 + r00 - r11 - r22).max(1e-8).sqrt() * 2.0;
        (0.25 * s, (r01 + r10) / s, (r02 + r20) / s, (r21 - r12) / s)
    } else if r11 > r22 {
        let s = (1.0 + r11 - r00 - r22).max(1e-8).sqrt() * 2.0;
        ((r01 + r10) / s, 0.25 * s, (r12 + r21) / s, (r02 - r20) / s)
    } else {
        let s = (1.0 + r22 - r00 - r11).max(1e-8).sqrt() * 2.0;
        ((r02 + r20) / s, (r12 + r21) / s, 0.25 * s, (r10 - r01) / s)
    };
    let len = (qx * qx + qy * qy + qz * qz + qw * qw).sqrt().max(1e-8);
    [qx / len, qy / len, qz / len, qw / len]
}

fn quat_angle_deg(a: [f32; 4], b: [f32; 4]) -> f32 {
    let dot = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]).abs().clamp(0.0, 1.0);
    2.0 * dot.acos().to_degrees()
}

fn mat4_from_tqs_local(pos: [f32; 3], q: [f32; 4], scl: [f32; 3]) -> Mat4 {
    let [qx, qy, qz, qw] = q;
    let xx = qx * qx;
    let yy = qy * qy;
    let zz = qz * qz;
    let xy = qx * qy;
    let xz = qx * qz;
    let yz = qy * qz;
    let wx = qw * qx;
    let wy = qw * qy;
    let wz = qw * qz;
    Mat4 {
        m: [
            (1.0 - 2.0 * (yy + zz)) * scl[0], (2.0 * (xy + wz)) * scl[0], (2.0 * (xz - wy)) * scl[0], 0.0,
            (2.0 * (xy - wz)) * scl[1], (1.0 - 2.0 * (xx + zz)) * scl[1], (2.0 * (yz + wx)) * scl[1], 0.0,
            (2.0 * (xz + wy)) * scl[2], (2.0 * (yz - wx)) * scl[2], (1.0 - 2.0 * (xx + yy)) * scl[2], 0.0,
            pos[0], pos[1], pos[2], 1.0,
        ],
    }
}

fn is_foot_like_bone(name_low: &str) -> bool {
    name_low == "left leg"
        || name_low == "right leg"
        || name_low == "leftleg"
        || name_low == "rightleg"
        || name_low.contains("foot")
        || name_low.contains("toe")
        || name_low.contains("paw")
        || name_low.contains("hoof")
        || name_low.contains("claw")
        || name_low.contains("ankle")
        || name_low.contains("talon")
        || name_low.contains("lower_l")
        || name_low.contains("lower_r")
}

fn is_torso_core_bone(name_low: &str) -> bool {
    name_low.contains("torso")
        || name_low.contains("chest")
        || name_low.contains("spine")
        || name_low.contains("pelvis")
        || name_low.contains("hips")
        || name_low.contains("rib")
        || name_low.contains("abdomen")
        || name_low.contains("belly")
        || name_low == "head"
        || name_low.ends_with(":head")
}

fn is_limb_bone(name_low: &str) -> bool {
    name_low.contains("arm")
        || name_low.contains("hand")
        || name_low.contains("wrist")
        || name_low.contains("forearm")
        || name_low.contains("leg")
        || name_low.contains("thigh")
        || name_low.contains("shin")
        || name_low.contains("calf")
        || name_low.contains("foot")
        || name_low.contains("paw")
        || name_low.contains("claw")
        || name_low.contains("wing")
        || name_low.contains("tail")
        || name_low.contains("tentacle")
}

fn bones_directly_related(rig: &RigDef, a: usize, b: usize) -> bool {
    if a == b {
        return true;
    }
    let pa = rig.bones[a].parent.as_deref().and_then(|n| rig.bone_index(n));
    let pb = rig.bones[b].parent.as_deref().and_then(|n| rig.bone_index(n));
    if pa == Some(b) || pb == Some(a) {
        return true;
    }
    let gpa = pa.and_then(|pi| rig.bones[pi].parent.as_deref().and_then(|n| rig.bone_index(n)));
    let gpb = pb.and_then(|pi| rig.bones[pi].parent.as_deref().and_then(|n| rig.bone_index(n)));
    if gpa == Some(b) || gpb == Some(a) {
        return true;
    }
    false
}

fn is_attack_clip_name(name_low: &str) -> bool {
    let non_attack = [
        "idle", "walk", "run", "sprint", "jog", "jump", "fall", "land", "dash", "dodge",
        "block", "guard", "parry_hold", "death", "die", "hurt", "hitreact", "hit_react",
        "stun", "equip", "unequip", "dance", "wave", "emote", "swim", "fly", "hover", "sit",
    ];
    if non_attack.iter().any(|k| name_low.contains(k)) {
        return false;
    }
    let attack_kw = [
        "m1", "slash", "attack", "atk", "punch", "kick", "cleave", "combo", "swing",
        "strike", "thrust", "heavy", "finisher", "ult", "slam", "smash", "bite",
        "claw", "stab", "uppercut", "barrage", "lunge", "chop", "jab", "hook", "whip",
    ];
    attack_kw.iter().any(|k| name_low.contains(k))
}

fn is_hit_marker_name(name_low: &str) -> bool {
    matches!(
        name_low,
        "hit" | "impact" | "damage" | "strike" | "impact_frame" | "contact"
            | "release" | "detonate" | "burst" | "hit1" | "hit2" | "hit3" | "hit4"
    ) || name_low.starts_with("hit")
        || name_low.starts_with("impact")
        || name_low.starts_with("damage")
}

impl SceneEngine {
    /// Full geometric & kinematic animation audit across R6, R15, Mixamo, and Skinned custom rigs.
    pub fn audit_animation(&self, samples: usize) -> Value {
        let n = samples.clamp(4, 32);
        let dur = self.state.timeline.duration.max(0.1);
        let dt = dur / (n - 1).max(1) as f32;
        let clip_opt = self.active_clip();
        let has_ref_tool_obj = self
            .state
            .objects
            .iter()
            .any(|o| o.id == "ref_tool" || o.id.starts_with("__ref_tool_"));

        let mut dead_tracks: Vec<String> = Vec::new();
        let mut ground_penetration: Vec<String> = Vec::new();
        let mut foot_sliding: Vec<String> = Vec::new();
        let mut velocity_spikes: Vec<String> = Vec::new();
        let mut loop_seam_pops: Vec<String> = Vec::new();
        let mut joint_limit_violations: Vec<String> = Vec::new();
        let mut limb_torso_clips: Vec<String> = Vec::new();
        let mut snap_details: Vec<String> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();

        let mut max_loop_rot_deg = 0.0f32;
        let mut max_loop_pos_delta = 0.0f32;
        let mut check_loop = false;

        if let Some(clip) = clip_opt {
            let clip_low = clip.name.to_lowercase();
            check_loop = self.state.timeline.looping
                && !clip_low.contains("death")
                && !clip_low.contains("knockback")
                && !clip_low.contains("fall");
            for tr in &clip.tracks {
                if tr.target == "cam" || tr.target.starts_with("mat:") || tr.target.starts_with("light:") {
                    continue;
                }
                if let Some((rid, rest)) = tr.target.split_once(':') {
                    if let Some(rig) = self.state.rigs.get(rid) {
                        if let Some(cid) = rest.strip_prefix("ik:") {
                            if !rig.ik_chains.iter().any(|c| c.id == cid) {
                                dead_tracks.push(tr.target.clone());
                            }
                        } else if rig.bone_index(rest).is_none() {
                            dead_tracks.push(tr.target.clone());
                        }
                    } else {
                        dead_tracks.push(tr.target.clone());
                    }
                    // Anatomical joint limits on humanoid/R15/Mixamo limbs & neck/head
                    if tr.prop == "rot" {
                        let bl = rest.to_lowercase();
                        let is_knee = bl.contains("shin_") || bl.contains("lowerleg")
                            || bl == "mixamorig:leftleg" || bl == "mixamorig:rightleg";
                        let is_elbow = bl.contains("lower_arm_") || bl.contains("lowerarm") || bl.contains("forearm");
                        let is_head = bl == "head" || bl == "neck" || bl == "mixamorig:head" || bl == "mixamorig:neck";
                        if is_knee || is_elbow || is_head {
                            for k in &tr.keys {
                                if is_knee && (k.value[0] < -12.0 || k.value[0] > 155.0) {
                                    joint_limit_violations.push(format!("{} knee rx={:.0}deg @ {:.2}s", tr.target, k.value[0], k.time));
                                    break;
                                }
                                if is_elbow && (k.value[0] > 18.0 || k.value[0] < -160.0) {
                                    joint_limit_violations.push(format!("{} elbow rx={:.0}deg @ {:.2}s", tr.target, k.value[0], k.time));
                                    break;
                                }
                                if is_head && k.value[1].abs() > 92.0 {
                                    joint_limit_violations.push(format!("{} neck/head yaw={:.0}deg @ {:.2}s", tr.target, k.value[1], k.time));
                                    break;
                                }
                            }
                        }
                    }
                } else if tr.target == "ref_tool" {
                    if !has_ref_tool_obj {
                        dead_tracks.push(tr.target.clone());
                    }
                } else if !self.state.objects.iter().any(|o| o.id == tr.target) {
                    dead_tracks.push(tr.target.clone());
                }
                // Measure loop-seam delta between t=0 and t=dur
                if tr.keys.len() >= 2 {
                    if tr.prop == "rot" {
                        let q0 = tr.sample_quat(0.0);
                        let q1 = tr.sample_quat(dur);
                        let ang_deg = quat_angle_deg(q0, q1);
                        max_loop_rot_deg = max_loop_rot_deg.max(ang_deg);
                        if check_loop && ang_deg > 10.0 {
                            loop_seam_pops.push(format!("{} rot gap {:.1}deg", tr.target, ang_deg));
                        }
                    } else if tr.prop == "pos" {
                        let p0 = tr.sample(0.0);
                        let p1 = tr.sample(dur);
                        let dist = ((p0[0] - p1[0]).powi(2) + (p0[1] - p1[1]).powi(2) + (p0[2] - p1[2]).powi(2)).sqrt();
                        max_loop_pos_delta = max_loop_pos_delta.max(dist);
                        if check_loop && dist > 0.06 {
                            loop_seam_pops.push(format!("{} pos gap {:.2}u", tr.target, dist));
                        }
                    }
                }
            }
        }

        // Sample all rigs (R6, R15, Mixamo & Custom Skinned) across timeline
        let mut worst_foot_y = f32::MAX;
        let mut max_foot_depth = 0.0f32;
        let mut max_slide_speed = 0.0f32;
        let mut min_limb_torso_clear = f32::MAX;
        let mut max_deg_per_frame = 0.0f32;
        let mut max_pos_jump = 0.0f32;

        for (rid, rig) in &self.state.rigs {
            let mut prev_pos: Option<Vec<Vec3>> = None;
            let mut prev_rot: Option<Vec<[f32; 4]>> = None;
            let mut pen_bones: HashSet<String> = HashSet::new();
            let mut slide_bones: HashSet<String> = HashSet::new();
            let mut spike_bones: HashSet<String> = HashSet::new();
            let mut snap_bones: HashSet<String> = HashSet::new();
            let mut torso_clip_set: HashSet<String> = HashSet::new();

            // Compute rest rig height for scale-invariant clearance on arbitrary Skinned creatures
            let mut rest_min_y = f32::MAX;
            let mut rest_max_y = f32::MIN;
            for b in &rig.bones {
                rest_min_y = rest_min_y.min(b.head[1]).min(b.tail[1]);
                rest_max_y = rest_max_y.max(b.head[1]).max(b.tail[1]);
            }
            let rig_h = (rest_max_y - rest_min_y).max(0.5);
            let body_scale = (rig_h / 1.8).clamp(0.25, 12.0);

            // Identify foot bones (named OR lowest-rest leaf bones on custom Skinned rigs)
            let mut foot_indices: Vec<usize> = rig
                .bones
                .iter()
                .enumerate()
                .filter(|(_, b)| is_foot_like_bone(&b.name.to_lowercase()))
                .map(|(i, _)| i)
                .collect();
            if foot_indices.is_empty() && !rig.bones.is_empty() {
                let floor_band = rig.origin[1] + rig_h * 0.22;
                for (i, b) in rig.bones.iter().enumerate() {
                    if b.head[1].min(b.tail[1]) <= floor_band {
                        foot_indices.push(i);
                    }
                }
            }
            let foot_set: HashSet<usize> = foot_indices.into_iter().collect();

            let torso_indices: Vec<(usize, f32)> = rig
                .bones
                .iter()
                .enumerate()
                .filter_map(|(i, b)| {
                    let bl = b.name.to_lowercase();
                    if is_torso_core_bone(&bl) {
                        let rad = if bl.contains("head") { 0.14 * body_scale } else { 0.19 * body_scale };
                        Some((i, rad))
                    } else {
                        None
                    }
                })
                .collect();
            let limb_indices: Vec<usize> = rig
                .bones
                .iter()
                .enumerate()
                .filter(|(_, b)| is_limb_bone(&b.name.to_lowercase()))
                .map(|(i, _)| i)
                .collect();

            for s in 0..n {
                let t = dur * (s as f32 / (n - 1).max(1) as f32);
                let (wpose, _, _) = rig.compute_pose_matrices(clip_opt, t);
                let mut cur_pos = Vec::with_capacity(rig.bones.len());
                let mut cur_rot = Vec::with_capacity(rig.bones.len());
                for (bi, b) in rig.bones.iter().enumerate() {
                    let p = wpose[bi].transform_point(Vec3::ZERO);
                    let q = mat4_rot_to_quat(&wpose[bi]);
                    cur_pos.push(p);
                    cur_rot.push(q);
                    let low = b.name.to_lowercase();
                    let is_r6_leg = low == "left leg" || low == "right leg";
                    let is_foot = foot_set.contains(&bi);
                    let tail_local = Vec3::new(b.tail[0] - b.head[0], b.tail[1] - b.head[1], b.tail[2] - b.head[2]);
                    let tail_w = wpose[bi].transform_point(tail_local);
                    let sole_y = if is_r6_leg {
                        let drop = (b.head[1] - rig.origin[1]).max(0.0);
                        let mut my = f32::MAX;
                        for &sx in &[-0.17f32, 0.17] {
                            for &sz in &[-0.17f32, 0.17] {
                                my = my.min(wpose[bi].transform_point(Vec3::new(sx, -drop, sz)).y);
                            }
                        }
                        my
                    } else {
                        p.y.min(tail_w.y)
                    };
                    if is_foot {
                        worst_foot_y = worst_foot_y.min(sole_y);
                        let depth = (rig.origin[1] - sole_y).max(0.0);
                        max_foot_depth = max_foot_depth.max(depth);
                        if sole_y < rig.origin[1] - 0.04 {
                            pen_bones.insert(format!("{}:{} (y={:.2} @ {:.2}s)", rid, b.name, sole_y, t));
                        }
                    }
                    if let (Some(ref pp), Some(ref pr)) = (&prev_pos, &prev_rot) {
                        let d = p - pp[bi];
                        let jump = d.len();
                        max_pos_jump = max_pos_jump.max(jump);
                        let speed = jump / dt.max(1e-3);
                        if speed > 18.0 {
                            spike_bones.insert(format!("{}:{} ({:.1}u/s @ {:.2}s)", rid, b.name, speed, t));
                            snap_bones.insert(format!("{}:{} pos jump {:.2}u ({:.1}u/s) @ {:.2}s", rid, b.name, jump, speed, t));
                        }
                        let ang_step = quat_angle_deg(pr[bi], q);
                        let deg_per_60f = ang_step / (dt * 60.0).max(1.0);
                        max_deg_per_frame = max_deg_per_frame.max(deg_per_60f);
                        if deg_per_60f > 45.0 || ang_step > 110.0 {
                            snap_bones.insert(format!(
                                "{}:{} rot snap {:.1}deg ({:.1}deg/f @ {:.2}s)",
                                rid, b.name, ang_step, deg_per_60f, t
                            ));
                        }
                        if is_foot && p.y < rig.origin[1] + 0.09 && pp[bi].y < rig.origin[1] + 0.09 {
                            let hspeed = d.x.hypot(d.z) / dt.max(1e-3);
                            max_slide_speed = max_slide_speed.max(hspeed);
                            if hspeed > 2.2 {
                                slide_bones.insert(format!("{}:{} ({:.1}u/s @ {:.2}s)", rid, b.name, hspeed, t));
                            }
                        }
                    }
                }

                // Geometric limb-vs-torso self-clipping check (works on R6, R15 & Skinned custom rigs)
                for &li in &limb_indices {
                    let lb = &rig.bones[li];
                    let tail_off = Vec3::new(lb.tail[0] - lb.head[0], lb.tail[1] - lb.head[1], lb.tail[2] - lb.head[2]);
                    let limb_len = tail_off.len();
                    if limb_len < 1e-4 {
                        continue;
                    }
                    let limb_rad = 0.055 * body_scale;
                    for &(ti, t_rad) in &torso_indices {
                        if bones_directly_related(rig, li, ti) {
                            continue;
                        }
                        let tb = &rig.bones[ti];
                        let tc = wpose[ti].transform_point(Vec3::new(
                            (tb.tail[0] - tb.head[0]) * 0.5,
                            (tb.tail[1] - tb.head[1]) * 0.5,
                            (tb.tail[2] - tb.head[2]) * 0.5,
                        ));
                        for &frac in &[0.55f32, 0.80, 1.0] {
                            let lp = wpose[li].transform_point(tail_off * frac);
                            let clear = (lp - tc).len() - (t_rad + limb_rad);
                            min_limb_torso_clear = min_limb_torso_clear.min(clear);
                            if clear < -0.02 {
                                torso_clip_set.insert(format!(
                                    "{}:{} clips {} (clear={:.2}u @ {:.2}s)",
                                    rid, lb.name, tb.name, clear, t
                                ));
                                break;
                            }
                        }
                    }
                }

                prev_pos = Some(cur_pos);
                prev_rot = Some(cur_rot);
            }
            ground_penetration.extend(pen_bones);
            foot_sliding.extend(slide_bones);
            velocity_spikes.extend(spike_bones);
            snap_details.extend(snap_bones);
            limb_torso_clips.extend(torso_clip_set);
        }

        // Audit attached tools/props (`ref_tool` or any non-body-part `rig_attach` object): `tool_tip_up_y`, `clipping_check`, `weapon_body_clip`
        let mut tool_reports: Vec<Value> = Vec::new();
        let attached_tools: Vec<&SceneObject> = self
            .state
            .objects
            .iter()
            .filter(|o| {
                if !o.visible {
                    return false;
                }
                let Some(ref att) = o.rig_attach else {
                    return false;
                };
                if o.id == "ref_tool" || o.id.starts_with("__ref_tool_") {
                    return true;
                }
                if o.is_ref {
                    return false;
                }
                let id_low = o.id.to_ascii_lowercase();
                if matches!(id_low.as_str(), "eye_l" | "eye_r" | "smile" | "mouth" | "nose" | "brow_l" | "brow_r") {
                    return false;
                }
                if let Some((rid, _)) = att.split_once(':') {
                    if let Some(rig) = self.state.rigs.get(rid) {
                        if rig.bone_index(&o.id).is_some() {
                            return false;
                        }
                    }
                }
                true
            })
            .collect();
        for tool in &attached_tools {
            let Some(ref att) = tool.rig_attach else { continue; };
            let Some((rid, bname)) = att.split_once(':') else { continue; };
            let Some(rig) = self.state.rigs.get(rid) else { continue; };
            let Some(hand_bi) = rig.bone_index(bname) else { continue; };
            let mesh = self.get_object_mesh(tool);
            if mesh.positions.is_empty() { continue; }
            let base_local_m = Mat4::from_trs(tool.pos, tool.rot, tool.scale);
            let mut grip_mesh = Vec3::ZERO;
            let mut tip_mesh = Vec3::new(0.0, 1.0, 0.0);
            let mut min_d2 = f32::MAX;
            let mut max_d2 = -1.0f32;
            for &vp in &mesh.positions {
                let p_v = Vec3::from_arr(vp);
                let lp = base_local_m.transform_point(p_v);
                let d2 = lp.len_sq();
                if d2 < min_d2 { min_d2 = d2; grip_mesh = p_v; }
                if d2 > max_d2 { max_d2 = d2; tip_mesh = p_v; }
            }
            let tool_len = (base_local_m.transform_point(tip_mesh) - base_local_m.transform_point(grip_mesh)).len();
            let hand_parent = rig.bones[hand_bi].parent.as_deref().and_then(|pn| rig.bone_index(pn));
            let hand_grandparent = hand_parent.and_then(|pi| rig.bones.get(pi).and_then(|b| b.parent.as_deref()).and_then(|pn| rig.bone_index(pn)));

            // Support animated `ref_tool` / fwjelaa `Handle` tracks on the attached tool!
            let tool_track_id = if tool.id.starts_with("__ref_tool_")
                && clip_opt.map(|c| !c.tracks.iter().any(|tr| tr.target == tool.id) && c.tracks.iter().any(|tr| tr.target == "ref_tool")).unwrap_or(false)
            {
                "ref_tool"
            } else {
                tool.id.as_str()
            };

            let mut tip_y_min = f32::MAX;
            let mut tip_y_max = f32::MIN;
            let mut tip_y_start = 0.0f32;
            let mut tip_y_end = 0.0f32;
            let mut peak_t = 0.0f32;
            let mut peak_above_hand = f32::MIN;
            let mut sum_above_hand = 0.0f32;
            let mut pitch_min = f32::MAX;
            let mut pitch_max = f32::MIN;
            let mut ground_clips = 0usize;
            let mut body_clips = 0usize;
            let mut min_ground_clear = f32::MAX;
            let mut min_body_clear = f32::MAX;
            let mut worst_frame_t = 0.0f32;
            let mut clip_details: Vec<String> = Vec::new();
            let mut frames_json: Vec<Value> = Vec::with_capacity(n);

            let ground_y = rig.origin[1];
            let unit_scale = 1.0 / self.studs_scale();
            for s in 0..n {
                let t = dur * (s as f32 / (n - 1).max(1) as f32);
                let (wpose, _, _) = rig.compute_pose_matrices(clip_opt, t);
                let bm = wpose[hand_bi];
                let anim_pos = clip_opt.map(|c| c.sample_pos_with_base(tool_track_id, tool.pos, t)).unwrap_or(tool.pos);
                let anim_rot = clip_opt.map(|c| c.sample_rot_quat_with_base(tool_track_id, tool.rot, t)).unwrap_or_else(|| euler_deg_to_quat(tool.rot));
                let anim_scl = clip_opt.map(|c| c.sample_scale_with_base(tool_track_id, tool.scale, t)).unwrap_or(tool.scale);
                let tool_world = bm.mul(mat4_from_tqs_local(anim_pos, anim_rot, anim_scl));

                let hand_w = bm.transform_point(Vec3::ZERO);
                let grip_w = tool_world.transform_point(grip_mesh);
                let tip_w = tool_world.transform_point(tip_mesh);
                let shaft = tip_w - grip_w;
                let horiz = shaft.x.hypot(shaft.z).max(1e-5);
                let pitch_deg = shaft.y.atan2(horiz).to_degrees();
                let up_y = tip_w.y - hand_w.y;

                if s == 0 { tip_y_start = tip_w.y; }
                if s + 1 == n { tip_y_end = tip_w.y; }
                if tip_w.y < tip_y_min { tip_y_min = tip_w.y; }
                if tip_w.y > tip_y_max { tip_y_max = tip_w.y; peak_t = t; }
                if up_y > peak_above_hand { peak_above_hand = up_y; }
                sum_above_hand += up_y;
                pitch_min = pitch_min.min(pitch_deg);
                pitch_max = pitch_max.max(pitch_deg);

                let mut frame_g_clip = false;
                let mut frame_b_clip = false;
                for si in 1..=5 {
                    let f = 0.25 + 0.75 * (si as f32 / 5.0);
                    let pt = grip_w + shaft * f;
                    let g_clear = pt.y - ground_y;
                    if g_clear < min_ground_clear {
                        min_ground_clear = g_clear;
                        if g_clear < 0.02 { worst_frame_t = t; }
                    }
                    if g_clear < 0.02 && !frame_g_clip {
                        frame_g_clip = true;
                        ground_clips += 1;
                        if clip_details.len() < 8 {
                            clip_details.push(format!("ground clip y={:.2} @ {:.2}s", pt.y, t));
                        }
                    }
                    for (bi, b) in rig.bones.iter().enumerate() {
                        let bl = b.name.to_ascii_lowercase();
                        let skip_parent = Some(bi) == hand_parent && !is_torso_core_bone(&bl);
                        let skip_grand = Some(bi) == hand_grandparent && !is_torso_core_bone(&bl);
                        if bi == hand_bi || skip_parent || skip_grand {
                            continue;
                        }
                        let b_rad = if bl.contains("head") {
                            0.42 * unit_scale
                        } else if bl.contains("torso") || bl.contains("chest") || bl.contains("spine") || bl.contains("pelvis") || bl.contains("hips") {
                            0.55 * unit_scale
                        } else if bl.contains("leg") || bl.contains("thigh") || bl.contains("shin") {
                            0.30 * unit_scale
                        } else {
                            continue;
                        };
                        let bp = wpose[bi].transform_point(Vec3::ZERO);
                        let clear = (pt - bp).len() - b_rad;
                        if clear < min_body_clear {
                            min_body_clear = clear;
                            if clear < 0.0 { worst_frame_t = t; }
                        }
                        if clear < 0.0 && !frame_b_clip {
                            frame_b_clip = true;
                            body_clips += 1;
                            if clip_details.len() < 8 {
                                clip_details.push(format!("body clip '{}' (clear={:.2}) @ {:.2}s", b.name, clear, t));
                            }
                        }
                    }
                }

                frames_json.push(json!({
                    "t": r3(t),
                    "tip_y": r3(tip_w.y),
                    "hand_y": r3(hand_w.y),
                    "tip_up_y": r3(up_y),
                    "tip_pitch_deg": r3(pitch_deg)
                }));
            }

            let clip_ok = ground_clips == 0 && body_clips == 0;
            if !clip_ok {
                warnings.push(format!(
                    "Attached tool '{}' clips during animation (ground_clips={}, body_clips={}, worst @ {:.2}s): {:?}",
                    tool.id, ground_clips, body_clips, worst_frame_t, clip_details
                ));
            }
            tool_reports.push(json!({
                "id": tool.id,
                "attach": att,
                "length": r3(tool_len),
                "tool_tip_up_y": {
                    "min": r3(tip_y_min),
                    "max": r3(tip_y_max),
                    "start": r3(tip_y_start),
                    "peak": r3(tip_y_max),
                    "peak_t": r3(peak_t),
                    "end": r3(tip_y_end),
                    "peak_above_hand_y": r3(peak_above_hand),
                    "avg_above_hand_y": r3(sum_above_hand / n as f32),
                    "tip_pitch_deg_min": r3(pitch_min),
                    "tip_pitch_deg_max": r3(pitch_max)
                },
                "clipping_check": {
                    "ok": clip_ok,
                    "ground_clips": ground_clips,
                    "body_clips": body_clips,
                    "min_ground_clearance": r3(min_ground_clear),
                    "min_body_clearance": if min_body_clear < 1e8 { r3(min_body_clear) } else { 999.0 },
                    "worst_frame_t": r3(worst_frame_t),
                    "details": clip_details
                },
                "frames": frames_json
            }));
        }

        // Check `missing_hit_marker` on combat/attack clips (parity with fwjelaa CHECKS)
        let markers_found: Vec<String> = clip_opt
            .map(|c| c.events.iter().map(|e| e.name.clone()).collect())
            .unwrap_or_default();
        let clip_name_low = clip_opt.map(|c| c.name.to_lowercase()).unwrap_or_default();
        let is_attack_clip = clip_opt.is_some() && is_attack_clip_name(&clip_name_low);
        let has_hit_marker = markers_found.iter().any(|m| is_hit_marker_name(&m.to_lowercase()));
        let missing_hit_ok = !is_attack_clip || has_hit_marker;
        let missing_hit_reason = if !missing_hit_ok {
            let cname = clip_opt.map(|c| c.name.as_str()).unwrap_or("clip");
            let msg = format!(
                "Attack clip '{}' is missing a 'Hit' marker -> fix: `event {} {:.2} Hit`",
                cname, cname, dur * 0.45
            );
            warnings.push(msg.clone());
            Some(msg)
        } else {
            None
        };

        if clip_opt.is_none() {
            warnings.push("No active animation clip -> fix: `act <rig> cleave` or `anim_preset <rig> walk`".into());
        }
        if !dead_tracks.is_empty() {
            warnings.push(format!("Dead tracks targeting missing objects/bones: {:?}", dead_tracks));
        }
        if !ground_penetration.is_empty() {
            warnings.push(format!("Foot/limb ground penetration: {:?} -> fix: `foot_lock <rig> y=0`", ground_penetration));
        }
        if !foot_sliding.is_empty() {
            warnings.push(format!("Foot sliding during stance: {:?} -> fix: `foot_lock <rig> y=0` or pin `ik_track`", foot_sliding));
        }
        if !limb_torso_clips.is_empty() {
            warnings.push(format!("Limb/torso self-clipping: {:?} -> fix: widen arm/leg arc away from torso", limb_torso_clips));
        }
        if !velocity_spikes.is_empty() {
            warnings.push(format!("Sudden velocity spikes detected: {:?} -> fix: `anim_edit smooth` or add intermediate breakdown key", velocity_spikes));
        }
        if !snap_details.is_empty() && velocity_spikes.is_empty() {
            warnings.push(format!("Single-frame rotational snap detected: {:?}", snap_details));
        }
        if !loop_seam_pops.is_empty() {
            warnings.push(format!("Loop seam pops at t=0 vs t=dur: {:?} -> fix: `anim_edit loop_fix`", loop_seam_pops));
        }
        if !joint_limit_violations.is_empty() {
            warnings.push(format!("Anatomical joint-limit violations: {:?} -> fix: `scene_anim_audit fix=true`", joint_limit_violations));
        }

        let primary_tool = tool_reports
            .iter()
            .find(|r| {
                r.get("id")
                    .and_then(|v| v.as_str())
                    .map(|id| id == "ref_tool" || id.starts_with("__ref_tool_"))
                    .unwrap_or(false)
            })
            .or_else(|| tool_reports.first());
        let primary_tip = primary_tool.and_then(|r| r.get("tool_tip_up_y")).cloned();
        let primary_clip = primary_tool.and_then(|r| r.get("clipping_check")).cloned();
        let weapon_body_clip = if let Some(ref pc) = primary_clip {
            json!({
                "ok": pc["ok"],
                "tool_attached": true,
                "tool_id": primary_tool.and_then(|r| r.get("id")).cloned().unwrap_or(Value::Null),
                "attach": primary_tool.and_then(|r| r.get("attach")).cloned().unwrap_or(Value::Null),
                "ground_clips": pc["ground_clips"],
                "body_clips": pc["body_clips"],
                "min_ground_clearance": pc["min_ground_clearance"],
                "min_body_clearance": pc["min_body_clearance"],
                "worst_frame_t": pc["worst_frame_t"],
                "details": pc["details"]
            })
        } else {
            json!({
                "ok": true,
                "tool_attached": false,
                "ground_clips": 0,
                "body_clips": 0,
                "min_ground_clearance": null,
                "min_body_clearance": null,
                "worst_frame_t": 0.0,
                "details": []
            })
        };

        let mut out = json!({
            "ok": warnings.is_empty(),
            "active_clip": self.state.timeline.active_clip,
            "duration": dur,
            "samples": n,
            "events": clip_opt.map(|c| c.events.len()).unwrap_or(0),
            "hitstops": clip_opt.map(|c| c.hitstops.len()).unwrap_or(0),
            "foot_floor_penetration": {
                "ok": ground_penetration.is_empty(),
                "count": ground_penetration.len(),
                "worst_y": if worst_foot_y < 1e8 { json!(r3(worst_foot_y)) } else { Value::Null },
                "max_depth": r3(max_foot_depth),
                "details": ground_penetration
            },
            "planted_foot_slide": {
                "ok": foot_sliding.is_empty(),
                "count": foot_sliding.len(),
                "max_slide_speed": r3(max_slide_speed),
                "details": foot_sliding
            },
            "limb_torso_clip": {
                "ok": limb_torso_clips.is_empty(),
                "count": limb_torso_clips.len(),
                "min_clearance": if min_limb_torso_clear < 1e8 { json!(r3(min_limb_torso_clear)) } else { Value::Null },
                "details": limb_torso_clips
            },
            "weapon_body_clip": weapon_body_clip,
            "single_frame_snap": {
                "ok": snap_details.is_empty(),
                "count": snap_details.len(),
                "max_deg_per_frame": r3(max_deg_per_frame),
                "max_pos_jump": r3(max_pos_jump),
                "details": snap_details
            },
            "loop_seam_delta": {
                "ok": loop_seam_pops.is_empty(),
                "looping": check_loop,
                "max_rot_deg": r3(max_loop_rot_deg),
                "max_pos_delta": r3(max_loop_pos_delta),
                "count": loop_seam_pops.len(),
                "details": loop_seam_pops
            },
            "missing_hit_marker": {
                "ok": missing_hit_ok,
                "is_attack_clip": is_attack_clip,
                "has_hit_marker": has_hit_marker,
                "markers_found": markers_found,
                "reason": missing_hit_reason
            },
            "dead_tracks": dead_tracks,
            "ground_penetration": ground_penetration,
            "foot_sliding": foot_sliding,
            "velocity_spikes": velocity_spikes,
            "loop_seam_pops": loop_seam_pops,
            "joint_limit_violations": joint_limit_violations,
            "warnings": warnings
        });
        if !tool_reports.is_empty() {
            if let Some(obj) = out.as_object_mut() {
                obj.insert("tools".into(), Value::Array(tool_reports));
                if let Some(pt) = primary_tip { obj.insert("tool_tip_up_y".into(), pt); }
                if let Some(pc) = primary_clip { obj.insert("clipping_check".into(), pc); }
            }
        }
        out
    }

    /// Audit AND auto-fix common animation issues: joint hyperextension clamp, foot_lock pin activation, and seamless loop closure!
    pub fn audit_animation_fix(&mut self, samples: usize) -> Value {
        let initial = self.audit_animation(samples);
        let mut applied_fixes: Vec<String> = Vec::new();
        let cname = self.state.timeline.active_clip.clone();

        // 1. Clamp anatomical joint-limit violations in active clip
        if initial.get("joint_limit_violations").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false) {
            if let Some(clip) = self.state.clips.get_mut(&cname) {
                let mut clamped = 0usize;
                for tr in &mut clip.tracks {
                    if tr.prop != "rot" { continue; }
                    let Some((_, rest)) = tr.target.split_once(':') else { continue; };
                    let bl = rest.to_lowercase();
                    let is_knee = bl.contains("shin_") || bl.contains("lowerleg")
                        || bl == "mixamorig:leftleg" || bl == "mixamorig:rightleg";
                    let is_elbow = bl.contains("lower_arm_") || bl.contains("lowerarm") || bl.contains("forearm");
                    let is_head = bl == "head" || bl == "neck" || bl == "mixamorig:head" || bl == "mixamorig:neck";
                    for k in &mut tr.keys {
                        if is_knee {
                            let c = k.value[0].clamp(-4.0, 148.0);
                            if (c - k.value[0]).abs() > 1e-3 { k.value[0] = c; clamped += 1; }
                        } else if is_elbow {
                            let c = k.value[0].clamp(-152.0, 10.0);
                            if (c - k.value[0]).abs() > 1e-3 { k.value[0] = c; clamped += 1; }
                        } else if is_head {
                            let c = k.value[1].clamp(-85.0, 85.0);
                            if (c - k.value[1]).abs() > 1e-3 { k.value[1] = c; clamped += 1; }
                        }
                    }
                }
                if clamped > 0 {
                    applied_fixes.push(format!("clamped {} anatomical joint-limit key(s)", clamped));
                }
            }
        }

        // 2. Enable foot_lock + X/Z foot-pin on rigs with ground penetration or foot sliding
        let has_pen = initial.get("ground_penetration").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false);
        let has_slide = initial.get("foot_sliding").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false);
        if has_pen || has_slide {
            let rig_ids: Vec<(String, f32)> = self.state.rigs.iter().map(|(id, r)| (id.clone(), r.origin[1])).collect();
            for (rid, oy) in rig_ids {
                let cmd = format!("foot_lock {} y={:.3} pin=1", rid, oy);
                if self.exec(&cmd).errors.is_empty() {
                    applied_fixes.push(cmd);
                }
            }
        }

        // 3. Auto-close loop seam pops if timeline is looping
        let has_seam = initial.get("loop_seam_pops").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false);
        if has_seam && self.state.timeline.looping {
            if let Some(clip) = self.state.clips.get(&cname).cloned() {
                let fixed = crate::anim::ops::loop_fix_clip(&clip, 0.16);
                self.state.clips.insert(cname.clone(), fixed);
                applied_fixes.push(format!("anim_edit loop_fix {} blend=0.16", cname));
            }
        }

        let mut report = self.audit_animation(samples);
        if let Some(obj) = report.as_object_mut() {
            obj.insert("applied_fixes".into(), json!(applied_fixes));
        }
        report
    }
}
