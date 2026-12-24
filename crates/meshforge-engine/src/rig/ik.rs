// Analytic 2-Bone Law-of-Cosines IK with Pole Vector + Timeline IK & Foot-Lock Solver

use crate::anim::AnimClip;
use crate::math::{
    mat4_from_tqs, mat4_to_quat_trans, quat_from_axis_angle, quat_from_two_vecs, quat_mul,
    quat_rotate_vec3, quat_slerp, quat_to_euler_deg, Mat4, Vec3,
};
use super::{mat4_extract_scale, BoneTrackCache, IkConstraint, RigDef, RigTopo};

#[derive(Clone, Copy, PartialEq, Eq)]
enum JointLimitKind {
    Knee,
    Elbow,
    SpineTailCone,
    Free,
}

fn contains_ci(haystack: &str, needle: &str) -> bool {
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    if nb.is_empty() || nb.len() > hb.len() {
        return false;
    }
    hb.windows(nb.len()).any(|w| w.eq_ignore_ascii_case(nb))
}

fn classify_joint_limit(mid_name: &str, end_name: &str) -> JointLimitKind {
    let is_knee = contains_ci(mid_name, "shin")
        || contains_ci(mid_name, "calf")
        || contains_ci(mid_name, "knee")
        || contains_ci(mid_name, "lower_leg")
        || contains_ci(mid_name, "lowerleg")
        || contains_ci(end_name, "foot")
        || contains_ci(end_name, "ankle");
    if is_knee {
        return JointLimitKind::Knee;
    }
    let is_elbow = contains_ci(mid_name, "forearm")
        || contains_ci(mid_name, "elbow")
        || contains_ci(mid_name, "lower_arm")
        || contains_ci(mid_name, "lowerarm")
        || contains_ci(end_name, "hand")
        || contains_ci(end_name, "wrist");
    if is_elbow {
        return JointLimitKind::Elbow;
    }
    if contains_ci(mid_name, "spine")
        || contains_ci(mid_name, "neck")
        || contains_ci(mid_name, "tail")
        || contains_ci(mid_name, "wing")
        || contains_ci(mid_name, "seg_")
    {
        return JointLimitKind::SpineTailCone;
    }
    JointLimitKind::Free
}

/// Compute default natural pole vector for a limb if none is supplied (knees bend +Z, elbows bend -Z).
fn default_pole_for(end_bone_name: &str, root_pos: Vec3, end_pos: Vec3) -> Vec3 {
    let low = end_bone_name.to_lowercase();
    let mid = (root_pos + end_pos) * 0.5;
    if low.contains("foot") || low.contains("shin") || low.contains("leg") || low.contains("lower_l") || low.contains("lower_r") {
        mid + Vec3::new(0.0, 0.0, 1.2)
    } else if low.contains("hand") || low.contains("arm") {
        mid + Vec3::new(0.0, 0.0, -1.2)
    } else {
        mid + Vec3::new(0.0, 0.6, 0.6)
    }
}

/// Pure analytic 2-bone IK solver operating directly on world-space joint positions & matrices.
/// Updates `world_pose[gp_idx]`, `world_pose[mid_idx]`, `world_pose[end_idx]`, and all descendant bones!
pub(crate) fn apply_world_two_bone_ik(
    rig: &RigDef,
    topo: &RigTopo,
    world_pose: &mut [Mat4],
    end_idx: usize,
    target_world: Vec3,
    pole_world: Option<Vec3>,
    weight: f32,
) {
    let w = weight.clamp(0.0, 1.0);
    if w <= 1e-4 {
        return;
    }
    let Some(mid_idx) = topo.parent_indices[end_idx] else { return; };
    let Some(gp_idx) = topo.parent_indices[mid_idx] else { return; };

    let a_pos = world_pose[gp_idx].transform_point(Vec3::ZERO);
    let b_pos = world_pose[mid_idx].transform_point(Vec3::ZERO);
    let c_pos = world_pose[end_idx].transform_point(Vec3::ZERO);

    let ab = b_pos - a_pos;
    let bc = c_pos - b_pos;
    let l1 = ab.len();
    let l2 = bc.len();
    if l1 < 1e-4 || l2 < 1e-4 {
        return;
    }

    // Soft-extension & anatomical hinge clamping (prevents knee/elbow backward hyper-extension & folding collapse)
    let joint_kind = classify_joint_limit(&rig.bones[mid_idx].name, &rig.bones[end_idx].name);
    let to_tgt = target_world - a_pos;
    let raw_d = to_tgt.len().max(1e-4);
    let (min_reach, max_reach) = match joint_kind {
        JointLimitKind::Knee | JointLimitKind::Elbow => {
            let min_bend = 3.0f32.to_radians();
            let max_bend = if joint_kind == JointLimitKind::Knee { 148.0f32 } else { 145.0f32 }.to_radians();
            let hinge_max = (l1 * l1 + l2 * l2 + 2.0 * l1 * l2 * min_bend.cos())
                .max(1e-4)
                .sqrt()
                .min((l1 + l2) * 0.996);
            let hinge_min = (l1 * l1 + l2 * l2 + 2.0 * l1 * l2 * max_bend.cos())
                .max(0.0004)
                .sqrt()
                .max((l1 - l2).abs().max(0.02));
            (hinge_min.min(hinge_max), hinge_max)
        }
        _ => ((l1 - l2).abs().max(0.02), (l1 + l2) * 0.996),
    };
    let d = raw_d.clamp(min_reach, max_reach);
    let dir = to_tgt / raw_d;

    // Law of cosines for upper-bone elevation angle from `dir`
    let cos_alpha = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let sin_alpha = (1.0 - cos_alpha * cos_alpha).max(0.0).sqrt();

    // Determine bend plane normal from pole vector (with anatomical hinge hemisphere guard)
    let default_pole = default_pole_for(&rig.bones[end_idx].name, a_pos, c_pos);
    let pole = pole_world.unwrap_or(default_pole);
    let to_pole = pole - a_pos;
    let proj = to_pole - dir * to_pole.dot(dir);
    let mut bend_dir = if proj.len_sq() > 1e-6 {
        proj.norm()
    } else {
        let cur_proj = ab - dir * ab.dot(dir);
        if cur_proj.len_sq() > 1e-6 {
            cur_proj.norm()
        } else {
            let ortho = if dir.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
            dir.cross(ortho).norm()
        }
    };
    // Guard against inverted knee/elbow bend when no explicit pole vector was supplied
    if pole_world.is_none() && matches!(joint_kind, JointLimitKind::Knee | JointLimitKind::Elbow) {
        let anat_to_pole = default_pole - a_pos;
        let anat_proj = anat_to_pole - dir * anat_to_pole.dot(dir);
        if anat_proj.len_sq() > 1e-6 && bend_dir.dot(anat_proj) < 0.0 {
            bend_dir = -bend_dir;
        }
    }

    // Desired world positions of knee/elbow (b_new) and end joint (c_new)
    let b_new = a_pos + dir * (l1 * cos_alpha) + bend_dir * (l1 * sin_alpha);
    let c_new = a_pos + dir * d;

    // Compute world delta rotations for grandparent (gp) and mid bone
    let (gp_q_orig, _) = mat4_to_quat_trans(world_pose[gp_idx]);
    let dq_gp_full = quat_from_two_vecs(ab, b_new - a_pos);
    let dq_gp = quat_slerp([0.0, 0.0, 0.0, 1.0], dq_gp_full, w);
    let gp_q_new = quat_mul(dq_gp, gp_q_orig);

    // Preserve local transform of mid relative to gp, then rotate mid so bc -> (c_new - b_pos_cur)
    let (mid_q_orig, _) = mat4_to_quat_trans(world_pose[mid_idx]);
    let mid_q_after_gp = quat_mul(dq_gp, mid_q_orig);
    let bc_after_gp = quat_rotate_vec3(dq_gp, bc);
    let b_pos_cur = a_pos + quat_rotate_vec3(dq_gp, ab);
    let dq_mid_full = quat_from_two_vecs(bc_after_gp, c_new - b_pos_cur);
    let dq_mid = quat_slerp([0.0, 0.0, 0.0, 1.0], dq_mid_full, w);
    let mid_q_new = quat_mul(dq_mid, mid_q_after_gp);

    // Apply updated matrices to gp and mid (preserving bone scale!), then propagate via O(1) descendant bitmasks
    let gp_scale = mat4_extract_scale(world_pose[gp_idx]);
    let mid_scale = mat4_extract_scale(world_pose[mid_idx]);
    let old_gp_inv = world_pose[gp_idx].inverse();
    let old_mid_inv = world_pose[mid_idx].inverse();
    world_pose[gp_idx] = mat4_from_tqs(a_pos.to_arr(), gp_q_new, gp_scale);
    world_pose[mid_idx] = mat4_from_tqs(b_pos_cur.to_arr(), mid_q_new, mid_scale);
    let gp_delta = world_pose[gp_idx].mul(old_gp_inv);
    let mid_delta = world_pose[mid_idx].mul(old_mid_inv);

    topo.propagate_two_bone_deltas(gp_idx, mid_idx, gp_delta, mid_delta, world_pose);
}

/// Multi-bone FABRIK IK solver (3..12 bones: dragon necks, tails, tentacles, spine+arm reach).
/// Preserves bone segment lengths & scales, converges in 8 passes, and propagates rotations cleanly to off-chain children.
pub(crate) fn apply_world_fabrik_ik(
    rig: &RigDef,
    topo: &RigTopo,
    world_pose: &mut [Mat4],
    end_idx: usize,
    chain_len: usize,
    target_world: Vec3,
    pole_world: Option<Vec3>,
    weight: f32,
) {
    let w = weight.clamp(0.0, 1.0);
    if w <= 1e-4 {
        return;
    }
    let count = chain_len.clamp(2, 12);
    // Collect chain from end upward: [end, ..., root], then reverse to [root, ..., end]
    let mut chain = vec![end_idx];
    let mut cur = end_idx;
    while chain.len() <= count {
        if let Some(pi) = topo.parent_indices[cur] {
            chain.push(pi);
            cur = pi;
        } else {
            break;
        }
    }
    if chain.len() < 3 {
        apply_world_two_bone_ik(rig, topo, world_pose, end_idx, target_world, pole_world, weight);
        return;
    }
    chain.reverse(); // [root_idx, ..., end_idx]
    let m = chain.len();
    let mut pts: Vec<Vec3> = chain.iter().map(|&bi| world_pose[bi].transform_point(Vec3::ZERO)).collect();
    let mut lens: Vec<f32> = Vec::with_capacity(m - 1);
    let mut total_len = 0.0f32;
    for i in 0..(m - 1) {
        let l = (pts[i + 1] - pts[i]).len().max(1e-4);
        lens.push(l);
        total_len += l;
    }
    let root_pos = pts[0];
    let to_tgt = target_world - root_pos;
    if to_tgt.len() >= total_len * 0.998 {
        let dir = to_tgt.norm();
        for i in 0..(m - 1) {
            pts[i + 1] = pts[i] + dir * lens[i];
        }
    } else {
        for _iter in 0..10 {
            // Optional gentle pole pull on mid-joints
            if let Some(pole) = pole_world {
                for i in 1..(m - 1) {
                    pts[i] = pts[i] + (pole - pts[i]).norm() * (lens[i - 1] * 0.04);
                }
            }
            // Forward reaching (end -> root)
            pts[m - 1] = target_world;
            for i in (0..(m - 1)).rev() {
                let d = (pts[i] - pts[i + 1]).norm();
                pts[i] = pts[i + 1] + d * lens[i];
            }
            // Backward reaching (root -> end) with anatomical hinge & cone joint clamping
            pts[0] = root_pos;
            for i in 0..(m - 1) {
                let mut d = (pts[i + 1] - pts[i]).norm();
                if i >= 1 {
                    let prev_dir = (pts[i] - pts[i - 1]).norm();
                    let kind = classify_joint_limit(&rig.bones[chain[i]].name, &rig.bones[chain[i + 1]].name);
                    match kind {
                        JointLimitKind::Knee | JointLimitKind::Elbow => {
                            let pole_p = pole_world.unwrap_or_else(|| {
                                default_pole_for(&rig.bones[chain[i + 1]].name, pts[i - 1], pts[i + 1])
                            });
                            let to_pole = pole_p - pts[i - 1];
                            let proj = to_pole - prev_dir * to_pole.dot(prev_dir);
                            if proj.len_sq() > 1e-6 {
                                let bend_pole = proj.norm();
                                // Anatomical flexion bends away from the knee/elbow pole vector (-bend_pole)
                                let cos_a = d.dot(prev_dir);
                                let sin_a = d.dot(-bend_pole);
                                let min_b = 3.0f32.to_radians();
                                let max_b = if kind == JointLimitKind::Knee { 148.0f32 } else { 145.0f32 }.to_radians();
                                let theta = sin_a.atan2(cos_a).clamp(min_b, max_b);
                                d = (prev_dir * theta.cos() - bend_pole * theta.sin()).norm();
                            }
                        }
                        JointLimitKind::SpineTailCone | JointLimitKind::Free => {
                            let max_cone = if kind == JointLimitKind::SpineTailCone {
                                72.0f32.to_radians()
                            } else {
                                95.0f32.to_radians()
                            };
                            let dot = prev_dir.dot(d).clamp(-1.0, 1.0);
                            let max_cos = max_cone.cos();
                            if dot < max_cos {
                                let perp = d - prev_dir * dot;
                                let perp_u = if perp.len_sq() > 1e-8 {
                                    perp.norm()
                                } else {
                                    let fb = if prev_dir.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
                                    prev_dir.cross(fb).norm()
                                };
                                d = (prev_dir * max_cos + perp_u * max_cone.sin()).norm();
                            }
                        }
                    }
                }
                pts[i + 1] = pts[i] + d * lens[i];
            }
            if (pts[m - 1] - target_world).len() < 1e-3 {
                break;
            }
        }
    }

    // Apply solved joint rotations down the chain (preserving bone scale!) and propagate via descendant bitmasks
    for k in 0..(m - 1) {
        let bi = chain[k];
        let next_bi = chain[k + 1];
        let cur_head = world_pose[bi].transform_point(Vec3::ZERO);
        let cur_next = world_pose[next_bi].transform_point(Vec3::ZERO);
        let cur_dir = cur_next - cur_head;
        let des_dir = pts[k + 1] - pts[k];
        if cur_dir.len_sq() < 1e-7 || des_dir.len_sq() < 1e-7 {
            continue;
        }
        let dq_full = quat_from_two_vecs(cur_dir, des_dir);
        let dq = quat_slerp([0.0, 0.0, 0.0, 1.0], dq_full, w);
        let (orig_q, _) = mat4_to_quat_trans(world_pose[bi]);
        let new_q = quat_mul(dq, orig_q);
        let bi_scale = mat4_extract_scale(world_pose[bi]);
        let old_inv = world_pose[bi].inverse();
        world_pose[bi] = mat4_from_tqs(cur_head.to_arr(), new_q, bi_scale);
        let delta = world_pose[bi].mul(old_inv);

        topo.propagate_delta(bi, delta, world_pose);
    }
}

/// Apply foot-locking / foot-pinning OR 2-bone / FABRIK IK constraint.
pub(crate) fn apply_ik_constraint(
    rig: &RigDef,
    topo: &RigTopo,
    fk_cache: &mut BoneTrackCache<'_>,
    world_pose: &mut [Mat4],
    ik: &IkConstraint,
    animated_target: Option<[f32; 3]>,
    weight_override: Option<f32>,
    clip: Option<&AnimClip>,
    t: f32,
) {
    let eff_w = weight_override.unwrap_or(ik.weight).clamp(0.0, 1.0);
    if eff_w <= 1e-4 { return; }
    let Some(end_idx) = rig.bone_index(&ik.end_bone) else { return; };
    if let Some(floor_y) = ik.foot_lock_y {
        let cur = world_pose[end_idx].transform_point(Vec3::ZERO);
        let min_y = floor_y + 0.04;
        let stance_ceil = floor_y + 0.11;
        let mut target = cur;
        let mut needs_ik = false;
        if cur.y < min_y {
            target.y = min_y;
            needs_ik = true;
        }
        // True Foot-Pin: pin X/Z to stance entry point while foot is in ground contact window!
        if ik.pin_xz && cur.y <= stance_ceil {
            if let Some(c) = clip {
                let dur = c.duration.max(0.15);
                let is_loop = c.is_looping_clip();
                let mut pin_pt = cur;
                let step_dt = 0.04f32;
                for back in 1..=6 {
                    let tb = if is_loop {
                        (t - step_dt * back as f32).rem_euclid(dur)
                    } else {
                        (t - step_dt * back as f32).max(0.0)
                    };
                    let prev_fk = fk_cache.get_or_eval_fk(rig, topo, Some(c), tb);
                    let prev_p = prev_fk[end_idx].transform_point(Vec3::ZERO);
                    if prev_p.y <= stance_ceil {
                        pin_pt = prev_p;
                    } else {
                        break;
                    }
                }
                let lift_u = ((cur.y - min_y) / (stance_ceil - min_y).max(1e-3)).clamp(0.0, 1.0);
                let pin_w = (1.0 - lift_u * lift_u) * eff_w;
                if pin_w > 0.02 {
                    target.x = cur.x + (pin_pt.x - cur.x) * pin_w;
                    target.z = cur.z + (pin_pt.z - cur.z) * pin_w;
                    needs_ik = true;
                }
            }
        }
        if needs_ik {
            apply_world_two_bone_ik(rig, topo, world_pose, end_idx, target, ik.pole.map(Vec3::from_arr), eff_w);
        }
        return;
    }
    let tgt = Vec3::from_arr(animated_target.unwrap_or(ik.target));
    let pole = ik.pole.map(Vec3::from_arr);
    if ik.chain_len >= 3 {
        apply_world_fabrik_ik(rig, topo, world_pose, end_idx, ik.chain_len, tgt, pole, eff_w);
    } else {
        apply_world_two_bone_ik(rig, topo, world_pose, end_idx, tgt, pole, eff_w);
    }
}

/// One-shot 2-bone IK command (`ik <rig> <endBone> @tx,ty,tz [pole=px,py,pz]`):
/// Solves analytic IK with pole vector and writes clean local Euler angles back into `rig.bones`.
pub fn solve_two_bone_ik_pole(
    rig: &mut RigDef,
    end_bone_name: &str,
    target: [f32; 3],
    pole: Option<[f32; 3]>,
) -> Result<(), String> {
    let end_idx = rig.bone_index(end_bone_name).ok_or_else(|| format!("bone '{}' not found", end_bone_name))?;
    let parent_name = rig.bones[end_idx].parent.clone().ok_or("end bone has no parent")?;
    let mid_idx = rig.bone_index(&parent_name).ok_or("parent bone not found")?;
    let gp_idx = rig.bones[mid_idx].parent.as_deref().and_then(|n| rig.bone_index(n));

    let (topo, _) = RigTopo::build(rig);

    // Compute current rest+pose world matrices (no clip)
    let (base_world_pose, _, _) = rig.compute_pose_matrices(None, 0.0);
    let mut world_pose = base_world_pose.clone();

    // Iteratively adjust target from end_bone tail to end_bone head as the end bone rotates with mid
    let end_tail_local = Vec3::from_arr(rig.bones[end_idx].tail) - Vec3::from_arr(rig.bones[end_idx].head);
    let target_v = Vec3::from_arr(target);
    let mut tip_offset = world_pose[end_idx].transform_point(end_tail_local) - world_pose[end_idx].transform_point(Vec3::ZERO);

    if let Some(gp) = gp_idx {
        for _ in 0..4 {
            world_pose = base_world_pose.clone();
            let head_target = target_v - tip_offset;
            apply_world_two_bone_ik(rig, &topo, &mut world_pose, end_idx, head_target, pole.map(Vec3::from_arr), 1.0);
            let new_tip_offset = world_pose[end_idx].transform_point(end_tail_local) - world_pose[end_idx].transform_point(Vec3::ZERO);
            if (new_tip_offset - tip_offset).len() < 1e-4 {
                break;
            }
            tip_offset = new_tip_offset;
        }
        // Extract updated local Euler rotations for gp and mid back into rig.bones
        let gp_parent_inv = topo.parent_indices[gp].map(|pi| world_pose[pi].inverse()).unwrap_or_else(Mat4::identity);
        let gp_local = gp_parent_inv.mul(world_pose[gp]);
        let (gq, _) = mat4_to_quat_trans(gp_local);
        rig.bones[gp].rot = quat_to_euler_deg(gq);

        let mid_local = world_pose[gp].inverse().mul(world_pose[mid_idx]);
        let (mq, _) = mat4_to_quat_trans(mid_local);
        rig.bones[mid_idx].rot = quat_to_euler_deg(mq);
    } else {
        // 1-bone aim fallback
        let end_tip_cur = world_pose[end_idx].transform_point(end_tail_local);
        let a_pos = world_pose[mid_idx].transform_point(Vec3::ZERO);
        let cur_dir = end_tip_cur - a_pos;
        let des_dir = target_v - a_pos;
        let dq = quat_from_two_vecs(cur_dir, des_dir);
        let (orig_q, _) = mat4_to_quat_trans(world_pose[mid_idx]);
        let new_q = quat_mul(dq, orig_q);
        rig.bones[mid_idx].rot = quat_to_euler_deg(new_q);
    }
    Ok(())
}

/// Backward-compatible 2-bone IK entrypoint without explicit pole vector.
#[allow(dead_code)]
pub fn solve_two_bone_ik(rig: &mut RigDef, end_bone_name: &str, target: [f32; 3]) -> Result<(), String> {
    solve_two_bone_ik_pole(rig, end_bone_name, target, None)
}

/// Aim a bone's forward axis (+Z or bone head->tail) smoothly toward `target_world`, clamped to `max_deg`.
pub(crate) fn apply_world_look_at(
    topo: &RigTopo,
    world_pose: &mut [Mat4],
    bone_idx: usize,
    target_world: Vec3,
    weight: f32,
    max_deg: f32,
) {
    let w = weight.clamp(0.0, 1.0);
    if w <= 1e-4 { return; }
    let origin = world_pose[bone_idx].transform_point(Vec3::ZERO);
    let to_tgt = target_world - origin;
    if to_tgt.len_sq() < 1e-6 { return; }
    let (cur_q, _) = mat4_to_quat_trans(world_pose[bone_idx]);
    // Forward direction: +Z in bone local space
    let cur_fwd = quat_rotate_vec3(cur_q, Vec3::new(0.0, 0.0, 1.0)).norm();
    let des_fwd = to_tgt.norm();
    let dot = cur_fwd.dot(des_fwd).clamp(-1.0, 1.0);
    let angle = dot.acos();
    if angle < 1e-4 { return; }
    let max_rad = max_deg.clamp(5.0, 160.0).to_radians();
    let clamped_ang = (angle * w).min(max_rad);
    let axis_raw = cur_fwd.cross(des_fwd);
    let axis = if axis_raw.len_sq() >= 1e-8 {
        axis_raw
    } else if dot < 0.0 {
        let up = if cur_fwd.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        cur_fwd.cross(up)
    } else {
        return;
    };
    let dq = quat_from_axis_angle(axis, clamped_ang);
    let new_q = quat_mul(dq, cur_q);

    let bi_scale = mat4_extract_scale(world_pose[bone_idx]);
    let old_inv = world_pose[bone_idx].inverse();
    world_pose[bone_idx] = mat4_from_tqs(origin.to_arr(), new_q, bi_scale);
    let delta = world_pose[bone_idx].mul(old_inv);

    topo.propagate_delta(bone_idx, delta, world_pose);
}
