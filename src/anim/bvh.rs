// Clean-room BVH (Biovision Hierarchy) Motion Capture Parser & Auto-Retargeter (0 external deps)
// Supports CMU, Mixamo, Rokoko, Move.ai, SFU & custom skeletons in any Euler channel order.

use crate::math::{quat_from_axis_angle, quat_mul, quat_to_euler_deg, Vec3};
use crate::rig::{BoneDef, RigDef};
use super::{ops::simplify_clip, resolve_semantic_bone, AnimClip};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BvhChannel {
    XPos,
    YPos,
    ZPos,
    XRot,
    YRot,
    ZRot,
}

#[derive(Clone, Debug)]
pub struct BvhJoint {
    pub name: String,
    pub parent: Option<usize>,
    pub offset: [f32; 3],
    pub end_offset: Option<[f32; 3]>,
    pub channels: Vec<BvhChannel>,
    pub channel_offset: usize,
}

#[derive(Clone, Debug)]
pub struct BvhFile {
    pub joints: Vec<BvhJoint>,
    pub frame_time: f32,
    pub frames: Vec<Vec<f32>>,
    #[allow(dead_code)]
    pub total_channels: usize,
}

fn parse_channel(tok: &str) -> Option<BvhChannel> {
    match tok.to_ascii_lowercase().as_str() {
        "xposition" => Some(BvhChannel::XPos),
        "yposition" => Some(BvhChannel::YPos),
        "zposition" => Some(BvhChannel::ZPos),
        "xrotation" => Some(BvhChannel::XRot),
        "yrotation" => Some(BvhChannel::YRot),
        "zrotation" => Some(BvhChannel::ZRot),
        _ => None,
    }
}

pub fn parse_bvh(src: &str) -> Result<BvhFile, String> {
    let mut lines = src.lines().map(|l| l.trim()).filter(|l| !l.is_empty());
    let mut joints: Vec<BvhJoint> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut in_end_site = false;
    let mut total_channels = 0usize;
    let mut in_motion = false;
    let mut frame_time = 1.0 / 30.0f32;
    let mut frames: Vec<Vec<f32>> = Vec::new();

    while let Some(line) = lines.next() {
        if !in_motion {
            if line.eq_ignore_ascii_case("HIERARCHY") {
                continue;
            }
            if line.eq_ignore_ascii_case("MOTION") {
                in_motion = true;
                continue;
            }
            let mut it = line.split_whitespace();
            let kw = it.next().unwrap_or("");
            if kw.eq_ignore_ascii_case("ROOT") || kw.eq_ignore_ascii_case("JOINT") {
                let name = it.collect::<Vec<_>>().join("_");
                let name = if name.is_empty() {
                    format!("joint_{}", joints.len())
                } else {
                    name
                };
                let parent = stack.last().copied();
                let idx = joints.len();
                joints.push(BvhJoint {
                    name,
                    parent,
                    offset: [0.0, 0.0, 0.0],
                    end_offset: None,
                    channels: Vec::new(),
                    channel_offset: total_channels,
                });
                stack.push(idx);
                in_end_site = false;
            } else if kw.eq_ignore_ascii_case("End") {
                in_end_site = true;
            } else if kw == "{" {
                continue;
            } else if kw == "}" {
                if in_end_site {
                    in_end_site = false;
                } else {
                    stack.pop();
                }
            } else if kw.eq_ignore_ascii_case("OFFSET") {
                let x = it.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let y = it.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let z = it.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                if let Some(&cur) = stack.last() {
                    if in_end_site {
                        joints[cur].end_offset = Some([x, y, z]);
                    } else {
                        joints[cur].offset = [x, y, z];
                    }
                }
            } else if kw.eq_ignore_ascii_case("CHANNELS") {
                let count = it.next().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
                if let Some(&cur) = stack.last() {
                    joints[cur].channel_offset = total_channels;
                    let mut chs = Vec::with_capacity(count);
                    for tok in it.take(count) {
                        if let Some(ch) = parse_channel(tok) {
                            chs.push(ch);
                        }
                    }
                    total_channels += chs.len();
                    joints[cur].channels = chs;
                }
            }
        } else {
            let low = line.to_ascii_lowercase();
            if low.starts_with("frames:") {
                continue;
            }
            if low.starts_with("frame time:") {
                if let Some(val) = line.split(':').nth(1).and_then(|s| s.trim().parse::<f32>().ok()) {
                    if val > 1e-5 {
                        frame_time = val;
                    }
                }
                continue;
            }
            let vals: Vec<f32> = line
                .split_whitespace()
                .filter_map(|s| s.parse::<f32>().ok())
                .collect();
            if vals.len() >= total_channels && total_channels > 0 {
                frames.push(vals);
            }
        }
    }

    if joints.is_empty() {
        return Err("BVH parse error: no joints found in HIERARCHY".into());
    }
    if frames.is_empty() {
        return Err("BVH parse error: no MOTION frames found".into());
    }
    Ok(BvhFile {
        joints,
        frame_time,
        frames,
        total_channels,
    })
}

/// Build a MeshForge `RigDef` directly from a parsed BVH skeleton hierarchy.
pub fn rig_from_bvh(rig_id: &str, bvh: &BvhFile, scale: f32) -> RigDef {
    let sc = if scale.is_finite() && scale > 1e-5 { scale } else { 1.0 };
    let mut world_heads: Vec<[f32; 3]> = vec![[0.0; 3]; bvh.joints.len()];
    for (i, j) in bvh.joints.iter().enumerate() {
        let p = j.parent.map(|pi| world_heads[pi]).unwrap_or([0.0, 0.0, 0.0]);
        world_heads[i] = [
            p[0] + j.offset[0] * sc,
            p[1] + j.offset[1] * sc,
            p[2] + j.offset[2] * sc,
        ];
    }
    let mut child_first: Vec<Option<usize>> = vec![None; bvh.joints.len()];
    for (i, j) in bvh.joints.iter().enumerate() {
        if let Some(pi) = j.parent {
            if child_first[pi].is_none() {
                child_first[pi] = Some(i);
            }
        }
    }
    let bones: Vec<BoneDef> = bvh
        .joints
        .iter()
        .enumerate()
        .map(|(i, j)| {
            let head = world_heads[i];
            let tail = if let Some(ci) = child_first[i] {
                world_heads[ci]
            } else if let Some(eo) = j.end_offset {
                [head[0] + eo[0] * sc, head[1] + eo[1] * sc, head[2] + eo[2] * sc]
            } else {
                [head[0], head[1] + 0.12, head[2]]
            };
            BoneDef {
                name: j.name.clone(),
                parent: j.parent.map(|pi| bvh.joints[pi].name.clone()),
                head,
                tail,
                rot: [0.0, 0.0, 0.0],
                pos_offset: [0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
            }
        })
        .collect();
    let mut rig = RigDef::empty(rig_id, [0.0, 0.0, 0.0]);
    rig.bones = bones;
    rig
}

fn bvh_joint_to_semantic(raw: &str) -> &'static str {
    let k: String = raw
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let k = k.strip_prefix("mixamorig").unwrap_or(&k);
    if k.contains("hips") || k == "pelvis" || k == "root" || k == "lowerback" {
        return "hips";
    }
    if k == "spine2" || k == "spine3" || k.contains("chest") || k == "upperback" || k == "thorax" {
        return "chest";
    }
    if k.contains("spine") || k == "torso" {
        return "spine";
    }
    if k.contains("neck") {
        return "neck";
    }
    if k.contains("head") {
        return "head";
    }
    let is_l = k.starts_with("left") || k.starts_with('l') && !k.starts_with("low") || k.ends_with('l') || k.contains("left");
    let is_r = k.starts_with("right") || k.starts_with('r') && !k.starts_with("root") || k.ends_with('r') || k.contains("right");
    if k.contains("shoulder") || k.contains("clavicle") {
        return if is_l { "shoulder_l" } else if is_r { "shoulder_r" } else { "" };
    }
    if k.contains("forearm") || k.contains("lowerarm") || k.contains("elbow") {
        return if is_l { "forearm_l" } else if is_r { "forearm_r" } else { "" };
    }
    if k.contains("hand") || k.contains("wrist") {
        return if is_l { "hand_l" } else if is_r { "hand_r" } else { "" };
    }
    if k.contains("arm") || k.contains("humerus") {
        return if is_l { "upper_arm_l" } else if is_r { "upper_arm_r" } else { "" };
    }
    if k.contains("upleg") || k.contains("thigh") || k.contains("femur") || k.contains("hipjoint") {
        return if is_l { "thigh_l" } else if is_r { "thigh_r" } else { "" };
    }
    if k.contains("leg") || k.contains("shin") || k.contains("calf") || k.contains("tibia") || k.contains("knee") {
        return if is_l { "shin_l" } else if is_r { "shin_r" } else { "" };
    }
    if k.contains("foot") || k.contains("ankle") || k.contains("toe") {
        return if is_l { "foot_l" } else if is_r { "foot_r" } else { "" };
    }
    ""
}

fn map_bvh_joint_to_rig(bvh_name: &str, rig: &RigDef, bone_names: &[String]) -> Option<String> {
    if let Some(canon) = rig.canonical_bone_name(bvh_name) {
        return Some(canon.to_string());
    }
    let stripped = bvh_name
        .split_once(':')
        .map(|(_, r)| r)
        .unwrap_or(bvh_name);
    if let Some(canon) = rig.canonical_bone_name(stripped) {
        return Some(canon.to_string());
    }
    let sem = bvh_joint_to_semantic(stripped);
    if !sem.is_empty() {
        if let Some(mapped) = resolve_semantic_bone(sem, bone_names) {
            return Some(mapped);
        }
    }
    None
}

fn eval_bvh_rot_euler_xyz(joint: &BvhJoint, frame: &[f32]) -> [f32; 3] {
    let mut q = [0.0f32, 0.0, 0.0, 1.0];
    for (ci, &ch) in joint.channels.iter().enumerate() {
        let v = frame.get(joint.channel_offset + ci).copied().unwrap_or(0.0);
        let rad = v.to_radians();
        let dq = match ch {
            BvhChannel::XRot => quat_from_axis_angle(Vec3::new(1.0, 0.0, 0.0), rad),
            BvhChannel::YRot => quat_from_axis_angle(Vec3::new(0.0, 1.0, 0.0), rad),
            BvhChannel::ZRot => quat_from_axis_angle(Vec3::new(0.0, 0.0, 1.0), rad),
            _ => continue,
        };
        q = quat_mul(q, dq);
    }
    quat_to_euler_deg(q)
}

fn eval_bvh_pos(joint: &BvhJoint, frame: &[f32]) -> Option<[f32; 3]> {
    let mut pos = [0.0f32; 3];
    let mut has_pos = false;
    for (ci, &ch) in joint.channels.iter().enumerate() {
        let v = frame.get(joint.channel_offset + ci).copied().unwrap_or(0.0);
        match ch {
            BvhChannel::XPos => { pos[0] = v; has_pos = true; }
            BvhChannel::YPos => { pos[1] = v; has_pos = true; }
            BvhChannel::ZPos => { pos[2] = v; has_pos = true; }
            _ => {}
        }
    }
    if has_pos { Some(pos) } else { None }
}

/// Convert a parsed BVH file into a retargeted `AnimClip` for `rig`.
/// `pos_scale`: `None` auto-scales root translation to match target rig hip height.
pub fn import_bvh_to_clip(
    bvh: &BvhFile,
    rig: &RigDef,
    clip_name: &str,
    pos_scale: Option<f32>,
    target_fps: f32,
    simplify_deg: f32,
) -> (AnimClip, usize) {
    let bone_names: Vec<String> = rig.bones.iter().map(|b| b.name.clone()).collect();
    let total_dur = ((bvh.frames.len().saturating_sub(1)) as f32 * bvh.frame_time).max(0.1);
    let mut clip = AnimClip::new(clip_name, total_dur);

    // Compute auto root translation scale from frame 0 hip height vs target rig root bone Y
    let root_scale = if let Some(s) = pos_scale {
        s
    } else {
        let bvh_hip_y = eval_bvh_pos(&bvh.joints[0], &bvh.frames[0])
            .map(|p| p[1].abs())
            .filter(|&y| y > 1e-3)
            .unwrap_or(bvh.joints[0].offset[1].abs().max(1.0));
        let rig_hip_y = rig
            .bones
            .first()
            .map(|b| b.head[1].abs())
            .filter(|&y| y > 0.05)
            .unwrap_or(0.95);
        (rig_hip_y / bvh_hip_y).clamp(0.001, 10.0)
    };

    let root_pos0 = eval_bvh_pos(&bvh.joints[0], &bvh.frames[0]).unwrap_or([0.0; 3]);

    // Map each BVH joint -> target rig bone (first mapping wins to prevent duplicate track fights)
    let mut mappings: Vec<(usize, String)> = Vec::new();
    let mut used_targets: Vec<String> = Vec::new();
    for (ji, j) in bvh.joints.iter().enumerate() {
        if let Some(target_bone) = map_bvh_joint_to_rig(&j.name, rig, &bone_names) {
            if !used_targets.iter().any(|u| u == &target_bone) {
                used_targets.push(target_bone.clone());
                mappings.push((ji, target_bone));
            }
        }
    }

    let step = if target_fps > 1.0 {
        ((1.0 / target_fps) / bvh.frame_time).round().max(1.0) as usize
    } else {
        1usize
    };

    let last_fi = bvh.frames.len() - 1;
    let mut fi = 0usize;
    loop {
        let frame = &bvh.frames[fi];
        let t = fi as f32 * bvh.frame_time;
        for (ji, target_bone) in &mappings {
            let j = &bvh.joints[*ji];
            let track_target = format!("{}:{}", rig.id, target_bone);
            if j.channels.iter().any(|c| matches!(c, BvhChannel::XRot | BvhChannel::YRot | BvhChannel::ZRot)) {
                let euler = eval_bvh_rot_euler_xyz(j, frame);
                clip.set_key(&track_target, "rot", t, euler, "linear");
            }
            if *ji == 0 {
                if let Some(p) = eval_bvh_pos(j, frame) {
                    let dp = [
                        (p[0] - root_pos0[0]) * root_scale,
                        (p[1] - root_pos0[1]) * root_scale,
                        (p[2] - root_pos0[2]) * root_scale,
                    ];
                    clip.set_key(&track_target, "pos", t, dp, "linear");
                }
            }
        }
        if fi >= last_fi {
            break;
        }
        fi = (fi + step).min(last_fi);
    }

    let mapped_count = mappings.len();
    if simplify_deg > 0.01 {
        clip = simplify_clip(&clip, simplify_deg, 0.005);
    }
    (clip, mapped_count)
}
