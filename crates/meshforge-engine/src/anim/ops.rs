// Procedural AAA Animation Polish & Manipulation Operators (0 external deps)
// Mirror, Retime/Reverse, Loop-Fix, Smooth, RDP Simplify, Exaggerate, Additive Layer,
// Follow-Through Overlap + Organic Breathing, Cross-Rig Retargeting, and Full Constraint Bake.

use std::collections::HashMap;

use crate::math::{
    euler_deg_to_quat, lerp_f32, mat4_to_quat_trans, quat_mul, quat_slerp, quat_to_euler_deg, Mat4, Vec3,
};
use crate::rig::RigDef;
use super::{bone_matches_mask, resolve_semantic_bone, AnimClip, AnimTrack, Keyframe};

pub use super::physics::apply_anim_physics;

/// Mirror a bone name across L <-> R across Humanoid, R6, R15, Mixamo, Quadruped, and Dragon rigs.
pub fn mirror_bone_name(bone: &str) -> String {
    if let Some(stem) = bone.strip_suffix("_l") {
        return format!("{}_r", stem);
    }
    if let Some(stem) = bone.strip_suffix("_r") {
        return format!("{}_l", stem);
    }
    if let Some(stem) = bone.strip_suffix("_L") {
        return format!("{}_R", stem);
    }
    if let Some(stem) = bone.strip_suffix("_R") {
        return format!("{}_L", stem);
    }
    if bone.contains("Left") {
        return bone.replace("Left", "Right");
    }
    if bone.contains("Right") {
        return bone.replace("Right", "Left");
    }
    bone.to_string()
}

/// Mirror an entire clip across X axis: swaps L<->R bone targets, negates pos.x and rot.y/rot.z.
pub fn mirror_clip(src: &AnimClip) -> AnimClip {
    let mut out = AnimClip::new(&src.name, src.duration);
    out.events = src.events.clone();
    out.hitstops = src.hitstops.clone();
    for tr in &src.tracks {
        let new_target = if let Some((rid, bone)) = tr.target.split_once(':') {
            if bone.starts_with("ik:") {
                format!("{}:{}", rid, mirror_bone_name(bone))
            } else {
                format!("{}:{}", rid, mirror_bone_name(bone))
            }
        } else {
            tr.target.clone()
        };
        let keys: Vec<Keyframe> = tr
            .keys
            .iter()
            .map(|k| {
                let v = match tr.prop.as_str() {
                    "pos" | "target" => [-k.value[0], k.value[1], k.value[2]],
                    "rot" => [k.value[0], -k.value[1], -k.value[2]],
                    _ => k.value,
                };
                Keyframe { time: k.time, value: v, ease: k.ease.clone(), tangents: k.tangents }
            })
            .collect();
        out.tracks.push(AnimTrack { target: new_target, prop: tr.prop.clone(), keys });
    }
    out
}

/// Retime a clip: scale duration by `scale`, shift by `shift`, and optionally `reverse` playback.
pub fn retime_clip(src: &AnimClip, scale: f32, shift: f32, reverse: bool) -> AnimClip {
    let sc = scale.clamp(0.1, 20.0);
    let old_dur = src.duration.max(0.05);
    let new_dur = (old_dur * sc + shift.max(0.0)).max(0.1);
    let mut out = AnimClip::new(&src.name, new_dur);
    let map_t = |t: f32| -> f32 {
        let base = if reverse { (old_dur - t).max(0.0) } else { t };
        (base * sc + shift).max(0.0)
    };
    for tr in &src.tracks {
        let mut keys: Vec<Keyframe> = tr
            .keys
            .iter()
            .map(|k| {
                let tangents = if reverse {
                    k.tangents.map(|[x1, y1, x2, y2]| [1.0 - x2, 1.0 - y2, 1.0 - x1, 1.0 - y1])
                } else {
                    k.tangents
                };
                Keyframe { time: map_t(k.time), value: k.value, ease: k.ease.clone(), tangents }
            })
            .collect();
        keys.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
        out.tracks.push(AnimTrack { target: tr.target.clone(), prop: tr.prop.clone(), keys });
    }
    for ev in &src.events {
        out.add_event(map_t(ev.time), &ev.name, &ev.arg);
    }
    for hs in &src.hitstops {
        out.add_hitstop(map_t(hs.time), hs.dur * sc, hs.scale);
    }
    out
}

/// Seamlessly close a looping clip: ensures `t=0` and `t=duration` match exactly and smoothly blends
/// the last `blend_frac` tail into the opening pose so cyclic tangents wrap with zero pop!
pub fn loop_fix_clip(src: &AnimClip, blend_frac: f32) -> AnimClip {
    let dur = src.duration.max(0.1);
    let frac = blend_frac.clamp(0.05, 0.4);
    let t_blend_start = dur * (1.0 - frac);
    let mut out = src.clone();
    for tr in &mut out.tracks {
        if tr.keys.is_empty() {
            continue;
        }
        let v_start = tr.sample(0.0);
        let q_start = if tr.prop == "rot" { tr.sample_quat(0.0) } else { [0.0, 0.0, 0.0, 1.0] };
        let v_end = tr.sample(dur);
        let q_end = if tr.prop == "rot" { tr.sample_quat(dur) } else { [0.0, 0.0, 0.0, 1.0] };
        // Blend keys inside the tail window toward start pose
        for k in &mut tr.keys {
            if k.time > t_blend_start && k.time < dur - 1e-4 {
                let u = ((k.time - t_blend_start) / (dur - t_blend_start).max(1e-4)).clamp(0.0, 1.0);
                let w = u * u * (3.0 - 2.0 * u);
                if tr.prop == "rot" {
                    let qk = euler_deg_to_quat(k.value);
                    let delta_q = quat_slerp([0.0, 0.0, 0.0, 1.0], quat_mul(q_start, [-q_end[0], -q_end[1], -q_end[2], q_end[3]]), w);
                    k.value = quat_to_euler_deg(quat_mul(delta_q, qk));
                } else {
                    for a in 0..3 {
                        k.value[a] += (v_start[a] - v_end[a]) * w;
                    }
                }
            }
        }
        // Pin start (t=0) and end (t=dur) to exact same value with spline ease for C1 cyclic wrap
        if tr.keys[0].time > 1e-3 {
            tr.keys.insert(0, Keyframe { time: 0.0, value: v_start, ease: "spline".into(), tangents: None });
        } else {
            tr.keys[0].time = 0.0;
            tr.keys[0].value = v_start;
        }
        if let Some(last) = tr.keys.last_mut() {
            if (last.time - dur).abs() < 1e-3 {
                last.time = dur;
                last.value = v_start;
            } else {
                tr.keys.push(Keyframe { time: dur, value: v_start, ease: "spline".into(), tangents: None });
            }
        }
    }
    out
}

/// 3-tap weighted smoothing filter over keyframes (uses quaternion SLERP on `rot` tracks).
pub fn smooth_clip(src: &AnimClip, passes: usize) -> AnimClip {
    let mut out = src.clone();
    let p_cnt = passes.clamp(1, 8);
    for tr in &mut out.tracks {
        let n = tr.keys.len();
        if n < 3 {
            continue;
        }
        let is_rot = tr.prop == "rot";
        for _ in 0..p_cnt {
            let prev_vals: Vec<[f32; 3]> = tr.keys.iter().map(|k| k.value).collect();
            for i in 1..(n - 1) {
                if is_rot {
                    let qa = euler_deg_to_quat(prev_vals[i - 1]);
                    let qb = euler_deg_to_quat(prev_vals[i]);
                    let qc = euler_deg_to_quat(prev_vals[i + 1]);
                    let mid = quat_slerp(qa, qc, 0.5);
                    tr.keys[i].value = quat_to_euler_deg(quat_slerp(qb, mid, 0.45));
                } else {
                    for a in 0..3 {
                        tr.keys[i].value[a] = prev_vals[i - 1][a] * 0.22 + prev_vals[i][a] * 0.56 + prev_vals[i + 1][a] * 0.22;
                    }
                }
            }
        }
    }
    out
}

/// Ramer-Douglas-Peucker keyframe reduction preserving exact shape within `tol_deg` (rot) / `tol_pos` (pos/scale).
pub fn simplify_clip(src: &AnimClip, tol_deg: f32, tol_pos: f32) -> AnimClip {
    let mut out = src.clone();
    let td = tol_deg.clamp(0.05, 25.0);
    let tp = tol_pos.clamp(0.0005, 0.5);
    for tr in &mut out.tracks {
        if tr.keys.len() <= 2 {
            continue;
        }
        let is_rot = tr.prop == "rot";
        let tol = if is_rot { td } else { tp };
        let keep = rdp_keep_indices(&tr.keys, tol, is_rot);
        tr.keys = keep.into_iter().map(|i| tr.keys[i].clone()).collect();
    }
    out
}

fn rdp_keep_indices(keys: &[Keyframe], tol: f32, is_rot: bool) -> Vec<usize> {
    let n = keys.len();
    if n <= 2 {
        return (0..n).collect();
    }
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut stack = vec![(0usize, n - 1)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let ka = &keys[a];
        let kb = &keys[b];
        let qa = if is_rot { euler_deg_to_quat(ka.value) } else { [0.0, 0.0, 0.0, 1.0] };
        let qb = if is_rot { euler_deg_to_quat(kb.value) } else { [0.0, 0.0, 0.0, 1.0] };
        let dt = (kb.time - ka.time).max(1e-6);
        let mut best_i = None;
        let mut best_err = tol;
        for i in (a + 1)..b {
            let u = (keys[i].time - ka.time) / dt;
            let err = if is_rot {
                let qi = euler_deg_to_quat(keys[i].value);
                let qm = quat_slerp(qa, qb, u);
                let dot = (qi[0] * qm[0] + qi[1] * qm[1] + qi[2] * qm[2] + qi[3] * qm[3]).abs().clamp(0.0, 1.0);
                2.0 * dot.acos().to_degrees()
            } else {
                let mut e = 0.0f32;
                for c in 0..3 {
                    let interp = lerp_f32(ka.value[c], kb.value[c], u);
                    e = e.max((keys[i].value[c] - interp).abs());
                }
                e
            };
            if err > best_err {
                best_err = err;
                best_i = Some(i);
            }
        }
        if let Some(mid) = best_i {
            keep[mid] = true;
            stack.push((a, mid));
            stack.push((mid, b));
        }
    }
    (0..n).filter(|&i| keep[i]).collect()
}

/// Scale a unit quaternion's rotation angle via axis-angle (avoids Euler gimbal flips).
#[inline]
fn scale_quat_angle(q: [f32; 4], factor: f32) -> [f32; 4] {
    let (qx, qy, qz, qw) = if q[3] < 0.0 {
        (-q[0], -q[1], -q[2], -q[3])
    } else {
        (q[0], q[1], q[2], q[3])
    };
    let sin_half = (qx * qx + qy * qy + qz * qz).sqrt();
    if sin_half < 1e-6 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let half_angle = sin_half.atan2(qw);
    let new_half = (half_angle * factor).min(std::f32::consts::FRAC_PI_2 * 0.995);
    let (s, c) = new_half.sin_cos();
    let inv = s / sin_half;
    [qx * inv, qy * inv, qz * inv, c]
}

/// Exaggerate or tone down animation intensity (`factor > 1` amplifies motion for anime/sakuga, `< 1` dampens).
pub fn exaggerate_clip(src: &AnimClip, factor: f32) -> AnimClip {
    let f = factor.clamp(0.1, 3.0);
    let mut out = src.clone();
    for tr in &mut out.tracks {
        if tr.keys.is_empty() || !matches!(tr.prop.as_str(), "pos" | "rot" | "scale") {
            continue;
        }
        if tr.prop == "rot" {
            for k in &mut tr.keys {
                let q = euler_deg_to_quat(k.value);
                k.value = quat_to_euler_deg(scale_quat_angle(q, f));
            }
        } else {
            let base = if tr.prop == "scale" { [1.0, 1.0, 1.0] } else { [0.0, 0.0, 0.0] };
            for k in &mut tr.keys {
                for a in 0..3 {
                    k.value[a] = base[a] + (k.value[a] - base[a]) * f;
                }
            }
        }
    }
    out
}

/// Compose `delta` clip ADDITIVELY on top of `base` (using quaternion multiplication for `rot`!).
pub fn additive_clip(name: &str, base: &AnimClip, delta: &AnimClip, mask: &str, weight: f32) -> AnimClip {
    let dur = base.duration.max(delta.duration).max(0.2);
    let w = weight.clamp(0.0, 2.0);
    let mut out = AnimClip::new(name, dur);

    let mut targets: Vec<(String, String)> = Vec::new();
    for tr in base.tracks.iter().chain(delta.tracks.iter()) {
        let key = (tr.target.clone(), tr.prop.clone());
        if !targets.contains(&key) {
            targets.push(key);
        }
    }

    let steps = ((dur * 24.0).ceil() as usize).clamp(8, 120);
    for (tgt, prop) in targets {
        let has_base = base.tracks.iter().any(|t| t.target == tgt && t.prop == prop);
        let has_delta = delta.tracks.iter().any(|t| t.target == tgt && t.prop == prop) && bone_matches_mask(&tgt, mask);
        if !has_base && !has_delta {
            continue;
        }
        for s in 0..=steps {
            let t = dur * (s as f32 / steps as f32);
            let tb = if base.duration > 0.05 && s < steps { t % base.duration } else { base.duration.min(t) };
            let td = if delta.duration > 0.05 && s < steps { t % delta.duration } else { delta.duration.min(t) };
            let val = if prop == "rot" {
                let qb = base.sample_target_quat(&tgt, &prop, tb).unwrap_or([0.0, 0.0, 0.0, 1.0]);
                if has_delta {
                    let qd = delta.sample_target_quat(&tgt, &prop, td).unwrap_or([0.0, 0.0, 0.0, 1.0]);
                    let qd_scaled = quat_slerp([0.0, 0.0, 0.0, 1.0], qd, w.clamp(0.0, 1.0));
                    quat_to_euler_deg(quat_mul(qb, qd_scaled))
                } else {
                    quat_to_euler_deg(qb)
                }
            } else if prop == "scale" {
                let vb = base.sample_target(&tgt, &prop, tb).unwrap_or([1.0, 1.0, 1.0]);
                if has_delta {
                    let vd = delta.sample_target(&tgt, &prop, td).unwrap_or([1.0, 1.0, 1.0]);
                    [vb[0] * (1.0 + (vd[0] - 1.0) * w), vb[1] * (1.0 + (vd[1] - 1.0) * w), vb[2] * (1.0 + (vd[2] - 1.0) * w)]
                } else {
                    vb
                }
            } else {
                let vb = base.sample_target(&tgt, &prop, tb).unwrap_or([0.0; 3]);
                if has_delta {
                    let vd = delta.sample_target(&tgt, &prop, td).unwrap_or([0.0; 3]);
                    [vb[0] + vd[0] * w, vb[1] + vd[1] * w, vb[2] + vd[2] * w]
                } else {
                    vb
                }
            };
            out.set_key(&tgt, &prop, t, val, "spline");
        }
    }
    for ev in &base.events { out.add_event(ev.time, &ev.name, &ev.arg); }
    for ev in &delta.events { out.add_event(ev.time, &ev.name, &ev.arg); }
    out
}

/// Apply automatic AAA Overlapping Action / Follow-Through (time-phase delay & progressive whip down bone chains)
/// plus optional organic Breathing / Idle Micro-Life so holds feel alive instead of robotic!
pub fn apply_overlap_and_life(
    src: &AnimClip,
    rig: &RigDef,
    chain_filter: &str,
    delay_per_depth: f32,
    drag_scale: f32,
    breathe_amp: f32,
) -> AnimClip {
    let dur = src.duration.max(0.2);
    let is_loop = src.is_looping_clip();
    let delay = delay_per_depth.clamp(0.0, 0.25);
    let drag = drag_scale.clamp(0.7, 1.8);
    let bnames: Vec<String> = rig.bones.iter().map(|b| b.name.clone()).collect();
    let cf = chain_filter.to_lowercase();

    // Compute chain depth for each bone matching `chain_filter`
    let mut bone_depth: HashMap<String, usize> = HashMap::new();
    let assign_chain = |roles: &[&str], map: &mut HashMap<String, usize>| {
        let mut depth = 0usize;
        for &r in roles {
            if let Some(real) = resolve_semantic_bone(r, &bnames) {
                if depth > 0 {
                    map.entry(real).or_insert(depth);
                }
                depth += 1;
            }
        }
    };
    if matches!(cf.as_str(), "all" | "spine" | "torso" | "head") {
        assign_chain(&["hips", "spine", "chest", "neck", "head", "jaw"], &mut bone_depth);
    }
    if matches!(cf.as_str(), "all" | "arms" | "left_arm") {
        assign_chain(&["shoulder_l", "upper_arm_l", "lower_arm_l", "hand_l"], &mut bone_depth);
    }
    if matches!(cf.as_str(), "all" | "arms" | "right_arm") {
        assign_chain(&["shoulder_r", "upper_arm_r", "lower_arm_r", "hand_r"], &mut bone_depth);
    }
    if matches!(cf.as_str(), "all" | "tail") {
        assign_chain(&["tail_1", "tail_2", "tail_3"], &mut bone_depth);
    }
    if matches!(cf.as_str(), "all" | "wings") {
        assign_chain(&["wing_base_l", "wing_mid_l", "wing_tip_l"], &mut bone_depth);
        assign_chain(&["wing_base_r", "wing_mid_r", "wing_tip_r"], &mut bone_depth);
    }
    // Also handle serpent chains `seg_1..seg_8`
    if cf == "all" || cf == "serpent" || cf == "seg" {
        for (i, bn) in bnames.iter().enumerate() {
            if bn.starts_with("seg_") && i > 0 {
                bone_depth.entry(bn.clone()).or_insert(i);
            }
        }
    }

    let mut out = src.clone();
    let steps = ((dur * 24.0).ceil() as usize).clamp(12, 120);
    if delay > 1e-4 {
        for tr in &mut out.tracks {
            if tr.prop != "rot" || tr.keys.len() < 2 {
                continue;
            }
            let Some((rid, bname)) = tr.target.split_once(':') else { continue; };
            if rid != rig.id {
                continue;
            }
            let Some(&depth) = bone_depth.get(bname) else { continue; };
            let lag = delay * depth as f32;
            let amp = 1.0 + (drag - 1.0) * (depth as f32).min(3.0) * 0.5;
            let orig = tr.clone();
            let mut new_keys = Vec::with_capacity(steps + 1);
            for s in 0..=steps {
                let t = dur * (s as f32 / steps as f32);
                let ts = if is_loop {
                    (t - lag).rem_euclid(dur)
                } else {
                    (t - lag).clamp(0.0, dur)
                };
                let q = orig.sample_quat(ts);
                let e = quat_to_euler_deg(scale_quat_angle(q, amp));
                new_keys.push(Keyframe { time: t, value: e, ease: "spline".into(), tangents: None });
            }
            tr.keys = new_keys;
        }
    }

    // Optional organic breathing / micro-life layer on chest, head, and arms
    if breathe_amp > 1e-4 {
        let amp = breathe_amp.clamp(0.1, 4.0);
        let cycle_n = ((dur / 1.8).round().max(1.0)) as f32;
        let omega = std::f32::consts::TAU * cycle_n / dur;
        let breathe_bones: [(&str, [f32; 3], f32); 4] = [
            ("chest", [-2.4 * amp, 0.0, 0.0], 0.0),
            ("head", [1.6 * amp, 0.9 * amp, 0.5 * amp], 0.45),
            ("upper_arm_l", [0.8 * amp, 0.0, -1.8 * amp], 0.25),
            ("upper_arm_r", [0.8 * amp, 0.0, 1.8 * amp], 0.25),
        ];
        for (role, mag, phase) in breathe_bones {
            let Some(real) = resolve_semantic_bone(role, &bnames) else { continue; };
            let tgt = format!("{}:{}", rig.id, real);
            let orig = out.tracks.iter().find(|t| t.target == tgt && t.prop == "rot").cloned();
            let mut keys = Vec::with_capacity(steps + 1);
            for s in 0..=steps {
                let t = dur * (s as f32 / steps as f32);
                let w = (t * omega - phase).sin();
                let delta_q = euler_deg_to_quat([mag[0] * w, mag[1] * w, mag[2] * w]);
                let base_q = orig.as_ref().map(|tr| tr.sample_quat(t)).unwrap_or([0.0, 0.0, 0.0, 1.0]);
                keys.push(Keyframe { time: t, value: quat_to_euler_deg(quat_mul(base_q, delta_q)), ease: "spline".into(), tangents: None });
            }
            if let Some(tr) = out.tracks.iter_mut().find(|t| t.target == tgt && t.prop == "rot") {
                tr.keys = keys;
            } else {
                out.tracks.push(AnimTrack { target: tgt, prop: "rot".into(), keys });
            }
        }
    }
    out
}

/// Retarget any clip from `src_rig` to `dst_rig` using semantic bone role matching + proportional hip translation scaling!
pub fn retarget_clip(name: &str, src_clip: &AnimClip, src_rig: &RigDef, dst_rig: &RigDef) -> AnimClip {
    let mut out = AnimClip::new(name, src_clip.duration);
    out.events = src_clip.events.clone();
    out.hitstops = src_clip.hitstops.clone();

    let src_names: Vec<String> = src_rig.bones.iter().map(|b| b.name.clone()).collect();
    let dst_names: Vec<String> = dst_rig.bones.iter().map(|b| b.name.clone()).collect();

    const ROLES: &[&str] = &[
        "root", "HumanoidRootPart", "hips", "spine", "chest", "neck", "head", "jaw",
        "shoulder_l", "upper_arm_l", "lower_arm_l", "hand_l",
        "shoulder_r", "upper_arm_r", "lower_arm_r", "hand_r",
        "thigh_l", "shin_l", "foot_l", "thigh_r", "shin_r", "foot_r",
        "front_upper_l", "front_lower_l", "front_upper_r", "front_lower_r",
        "back_upper_l", "back_lower_l", "back_upper_r", "back_lower_r",
        "wing_base_l", "wing_mid_l", "wing_tip_l", "wing_base_r", "wing_mid_r", "wing_tip_r",
        "tail_1", "tail_2", "tail_3",
    ];

    let mut src_to_dst: HashMap<String, String> = HashMap::new();
    for &role in ROLES {
        if let (Some(sb), Some(db)) = (resolve_semantic_bone(role, &src_names), resolve_semantic_bone(role, &dst_names)) {
            src_to_dst.entry(sb).or_insert(db);
        }
    }
    // Direct name fallback
    for sb in &src_names {
        if !src_to_dst.contains_key(sb) {
            if let Some(db) = dst_names.iter().find(|n| n.eq_ignore_ascii_case(sb)) {
                src_to_dst.insert(sb.clone(), db.clone());
            }
        }
    }

    // Proportional hip-height scale ratio for root/hip translations
    let rig_height = |r: &RigDef| -> f32 {
        let mut mn = f32::MAX;
        let mut mx = f32::MIN;
        for b in &r.bones {
            mn = mn.min(b.head[1]).min(b.tail[1]);
            mx = mx.max(b.head[1]).max(b.tail[1]);
        }
        (mx - mn).max(0.2)
    };
    let pos_scale = (rig_height(dst_rig) / rig_height(src_rig)).clamp(0.25, 4.0);

    for tr in &src_clip.tracks {
        let Some((rid, bname)) = tr.target.split_once(':') else {
            out.tracks.push(tr.clone());
            continue;
        };
        if rid != src_rig.id {
            continue;
        }
        let Some(dst_bone) = src_to_dst.get(bname) else { continue; };
        let new_tgt = format!("{}:{}", dst_rig.id, dst_bone);
        let keys: Vec<Keyframe> = tr
            .keys
            .iter()
            .map(|k| {
                let v = if tr.prop == "pos" {
                    [k.value[0] * pos_scale, k.value[1] * pos_scale, k.value[2] * pos_scale]
                } else {
                    k.value
                };
                Keyframe { time: k.time, value: v, ease: k.ease.clone(), tangents: k.tangents }
            })
            .collect();
        if let Some(existing) = out.tracks.iter_mut().find(|t| t.target == new_tgt && t.prop == tr.prop) {
            if existing.keys.len() < keys.len() {
                existing.keys = keys;
            }
        } else {
            out.tracks.push(AnimTrack { target: new_tgt, prop: tr.prop.clone(), keys });
        }
    }
    out
}

/// Bake a rig's full constraint stack (IK, FABRIK, Foot-Pin, Look-At, Cyclic Springs, Hitstops)
/// into clean local bone keyframes, optionally simplified via RDP!
pub fn bake_rig_clip(
    name: &str,
    rig: &RigDef,
    clip: &AnimClip,
    fps: f32,
    simplify_tol_deg: f32,
    resolved_look_targets: &HashMap<String, Vec3>,
) -> AnimClip {
    let dur = clip.duration.max(0.1);
    let rate = fps.clamp(12.0, 60.0);
    let steps = ((dur * rate).ceil() as usize).clamp(4, 240);
    let n = rig.bones.len();
    let idx_map: HashMap<&str, usize> = rig.bones.iter().enumerate().map(|(i, b)| (b.name.as_str(), i)).collect();
    let parent_indices: Vec<Option<usize>> = rig
        .bones
        .iter()
        .map(|b| b.parent.as_deref().and_then(|pn| idx_map.get(pn).copied()))
        .collect();
    let rest_local: Vec<[f32; 3]> = rig
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| {
            if let Some(pi) = parent_indices[i] {
                let ph = rig.bones[pi].head;
                [b.head[0] - ph[0], b.head[1] - ph[1], b.head[2] - ph[2]]
            } else {
                b.head
            }
        })
        .collect();

    let mut out = AnimClip::new(name, dur);
    out.events = clip.events.clone();
    // Hitstops are baked into frame samples -> omit raw hitstops to avoid double-freeze

    let mut rot_keys: Vec<Vec<Keyframe>> = vec![Vec::with_capacity(steps + 1); n];
    let mut pos_keys: Vec<Vec<Keyframe>> = vec![Vec::with_capacity(steps + 1); n];
    let mut scl_keys: Vec<Vec<Keyframe>> = vec![Vec::with_capacity(steps + 1); n];

    for s in 0..=steps {
        let t = dur * (s as f32 / steps as f32);
        let (world_pose, _, _) = rig.compute_pose_matrices_with_targets(Some(clip), t, resolved_look_targets);
        for i in 0..n {
            let local_m: Mat4 = if let Some(pi) = parent_indices[i] {
                world_pose[pi].inverse().mul(world_pose[i])
            } else {
                world_pose[i]
            };
            // Extract column scales before extracting rotation quaternion
            let sx = Vec3::new(local_m.m[0], local_m.m[1], local_m.m[2]).len().max(1e-4);
            let sy = Vec3::new(local_m.m[4], local_m.m[5], local_m.m[6]).len().max(1e-4);
            let sz = Vec3::new(local_m.m[8], local_m.m[9], local_m.m[10]).len().max(1e-4);
            let mut norm_m = local_m;
            for r in 0..3 {
                norm_m.m[r] /= sx;
                norm_m.m[4 + r] /= sy;
                norm_m.m[8 + r] /= sz;
            }
            let (q, trans) = mat4_to_quat_trans(norm_m);
            let base_q = euler_deg_to_quat(rig.bones[i].rot);
            let base_inv = [-base_q[0], -base_q[1], -base_q[2], base_q[3]];
            let delta_q = quat_mul(base_inv, q);
            rot_keys[i].push(Keyframe { time: t, value: quat_to_euler_deg(delta_q), ease: "linear".into(), tangents: None });
            let dp = [
                trans[0] - rest_local[i][0] - rig.bones[i].pos_offset[0],
                trans[1] - rest_local[i][1] - rig.bones[i].pos_offset[1],
                trans[2] - rest_local[i][2] - rig.bones[i].pos_offset[2],
            ];
            pos_keys[i].push(Keyframe { time: t, value: dp, ease: "linear".into(), tangents: None });
            scl_keys[i].push(Keyframe { time: t, value: [sx, sy, sz], ease: "linear".into(), tangents: None });
        }
    }

    for (i, b) in rig.bones.iter().enumerate() {
        let tgt = format!("{}:{}", rig.id, b.name);
        if rot_keys[i].iter().any(|k| k.value.iter().any(|&v| v.abs() > 0.15)) {
            out.tracks.push(AnimTrack { target: tgt.clone(), prop: "rot".into(), keys: std::mem::take(&mut rot_keys[i]) });
        }
        if pos_keys[i].iter().any(|k| k.value.iter().any(|&v| v.abs() > 0.002)) {
            out.tracks.push(AnimTrack { target: tgt.clone(), prop: "pos".into(), keys: std::mem::take(&mut pos_keys[i]) });
        }
        if scl_keys[i].iter().any(|k| k.value.iter().any(|&v| (v - 1.0).abs() > 0.005)) {
            out.tracks.push(AnimTrack { target: tgt, prop: "scale".into(), keys: std::mem::take(&mut scl_keys[i]) });
        }
    }
    // Preserve non-bone tracks (cam, mat, light, objects)
    for tr in &clip.tracks {
        if !tr.target.starts_with(&format!("{}:", rig.id)) {
            out.tracks.push(tr.clone());
        }
    }
    if simplify_tol_deg > 0.01 {
        simplify_clip(&out, simplify_tol_deg, (simplify_tol_deg * 0.004).max(0.002))
    } else {
        out
    }
}
