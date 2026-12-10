// MeshForge Character Rigging, Auto-Skinning (LBS), & 2-Bone CCD IK Engine (0 external deps)
// Generates game-standard humanoid/quadruped skeletons, computes smooth heat/distance bone weights,
// evaluates animated bone matrices, deforms skinned meshes, and exports glTF 2.0 skins + joints.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::anim::AnimClip;
use crate::math::{Mat4, Vec3};
use crate::mesh::Mesh;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoneDef {
    pub name: String,
    pub parent: Option<String>,
    pub head: [f32; 3],
    pub tail: [f32; 3],
    pub rot: [f32; 3],        // pose Euler deg (Rz * Ry * Rx)
    pub pos_offset: [f32; 3], // pose local translation offset
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RigDef {
    pub id: String,
    pub origin: [f32; 3],
    pub bones: Vec<BoneDef>,
    pub bindings: Vec<String>, // SceneObject IDs skinned to this rig
    pub smooth_power: f32,     // falloff sharpness for auto weight binding (default 2.8)
}

#[derive(Clone, Debug)]
pub struct SkinWeights {
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
}

impl RigDef {
    pub fn empty(id: &str, origin: [f32; 3]) -> Self {
        Self {
            id: id.to_string(),
            origin,
            bones: Vec::new(),
            bindings: Vec::new(),
            smooth_power: 2.8,
        }
    }

    // Standard 19-bone game humanoid rig (scaled cleanly to target `height`, feet at origin.y)
    pub fn humanoid(id: &str, height: f32, origin: [f32; 3]) -> Self {
        let s = (height / 1.8).max(0.2);
        let p = |x: f32, y: f32, z: f32| [origin[0] + x * s, origin[1] + y * s, origin[2] + z * s];
        let b = |name: &str, parent: Option<&str>, head: [f32; 3], tail: [f32; 3]| BoneDef {
            name: name.to_string(),
            parent: parent.map(|s| s.to_string()),
            head,
            tail,
            rot: [0.0; 3],
            pos_offset: [0.0; 3],
        };
        let bones = vec![
            b("hips", None, p(0.0, 0.94, 0.0), p(0.0, 1.06, 0.0)),
            b("spine", Some("hips"), p(0.0, 1.06, 0.0), p(0.0, 1.24, 0.0)),
            b("chest", Some("spine"), p(0.0, 1.24, 0.0), p(0.0, 1.44, 0.0)),
            b("neck", Some("chest"), p(0.0, 1.44, 0.0), p(0.0, 1.54, 0.0)),
            b("head", Some("neck"), p(0.0, 1.54, 0.0), p(0.0, 1.78, 0.0)),
            // Left arm (+X)
            b("shoulder_l", Some("chest"), p(0.06, 1.41, 0.0), p(0.20, 1.40, 0.0)),
            b("upper_arm_l", Some("shoulder_l"), p(0.20, 1.40, 0.0), p(0.42, 1.18, 0.0)),
            b("lower_arm_l", Some("upper_arm_l"), p(0.42, 1.18, 0.0), p(0.56, 0.96, 0.04)),
            b("hand_l", Some("lower_arm_l"), p(0.56, 0.96, 0.04), p(0.64, 0.86, 0.06)),
            // Right arm (-X)
            b("shoulder_r", Some("chest"), p(-0.06, 1.41, 0.0), p(-0.20, 1.40, 0.0)),
            b("upper_arm_r", Some("shoulder_r"), p(-0.20, 1.40, 0.0), p(-0.42, 1.18, 0.0)),
            b("lower_arm_r", Some("upper_arm_r"), p(-0.42, 1.18, 0.0), p(-0.56, 0.96, 0.04)),
            b("hand_r", Some("lower_arm_r"), p(-0.56, 0.96, 0.04), p(-0.64, 0.86, 0.06)),
            // Left leg (+X)
            b("thigh_l", Some("hips"), p(0.11, 0.92, 0.0), p(0.12, 0.49, 0.02)),
            b("shin_l", Some("thigh_l"), p(0.12, 0.49, 0.02), p(0.12, 0.08, -0.02)),
            b("foot_l", Some("shin_l"), p(0.12, 0.08, -0.02), p(0.12, 0.02, 0.16)),
            // Right leg (-X)
            b("thigh_r", Some("hips"), p(-0.11, 0.92, 0.0), p(-0.12, 0.49, 0.02)),
            b("shin_r", Some("thigh_r"), p(-0.12, 0.49, 0.02), p(-0.12, 0.08, -0.02)),
            b("foot_r", Some("shin_r"), p(-0.12, 0.08, -0.02), p(-0.12, 0.02, 0.16)),
        ];
        Self {
            id: id.to_string(),
            origin,
            bones,
            bindings: Vec::new(),
            smooth_power: 2.8,
        }
    }

    // Exact 15-bone Roblox R15 Avatar Skeleton (zero remapping in Roblox Studio 3D Importer!)
    pub fn r15(id: &str, height: f32, origin: [f32; 3]) -> Self {
        let s = (height / 1.8).max(0.2);
        let p = |x: f32, y: f32, z: f32| [origin[0] + x * s, origin[1] + y * s, origin[2] + z * s];
        let b = |name: &str, parent: Option<&str>, head: [f32; 3], tail: [f32; 3]| BoneDef {
            name: name.to_string(),
            parent: parent.map(|s| s.to_string()),
            head,
            tail,
            rot: [0.0; 3],
            pos_offset: [0.0; 3],
        };
        let bones = vec![
            b("LowerTorso", None, p(0.0, 0.94, 0.0), p(0.0, 1.10, 0.0)),
            b("UpperTorso", Some("LowerTorso"), p(0.0, 1.10, 0.0), p(0.0, 1.46, 0.0)),
            b("Head", Some("UpperTorso"), p(0.0, 1.46, 0.0), p(0.0, 1.78, 0.0)),
            b("LeftUpperArm", Some("UpperTorso"), p(0.22, 1.40, 0.0), p(0.42, 1.16, 0.0)),
            b("LeftLowerArm", Some("LeftUpperArm"), p(0.42, 1.16, 0.0), p(0.54, 0.94, 0.04)),
            b("LeftHand", Some("LeftLowerArm"), p(0.54, 0.94, 0.04), p(0.62, 0.84, 0.06)),
            b("RightUpperArm", Some("UpperTorso"), p(-0.22, 1.40, 0.0), p(-0.42, 1.16, 0.0)),
            b("RightLowerArm", Some("RightUpperArm"), p(-0.42, 1.16, 0.0), p(-0.54, 0.94, 0.04)),
            b("RightHand", Some("RightLowerArm"), p(-0.54, 0.94, 0.04), p(-0.62, 0.84, 0.06)),
            b("LeftUpperLeg", Some("LowerTorso"), p(0.12, 0.92, 0.0), p(0.12, 0.48, 0.02)),
            b("LeftLowerLeg", Some("LeftUpperLeg"), p(0.12, 0.48, 0.02), p(0.12, 0.08, -0.02)),
            b("LeftFoot", Some("LeftLowerLeg"), p(0.12, 0.08, -0.02), p(0.12, 0.02, 0.16)),
            b("RightUpperLeg", Some("LowerTorso"), p(-0.12, 0.92, 0.0), p(-0.12, 0.48, 0.02)),
            b("RightLowerLeg", Some("RightUpperLeg"), p(-0.12, 0.48, 0.02), p(-0.12, 0.08, -0.02)),
            b("RightFoot", Some("RightLowerLeg"), p(-0.12, 0.08, -0.02), p(-0.12, 0.02, 0.16)),
        ];
        Self { id: id.to_string(), origin, bones, bindings: Vec::new(), smooth_power: 3.6 }
    }

    // Exact 19-bone Mixamo / UE5-Retarget Skeleton (`mixamorig:*`)
    pub fn mixamo(id: &str, height: f32, origin: [f32; 3]) -> Self {
        let mut r = Self::humanoid(id, height, origin);
        let map = |n: &str| -> &'static str {
            match n {
                "hips" => "mixamorig:Hips",
                "spine" => "mixamorig:Spine",
                "chest" => "mixamorig:Spine2",
                "neck" => "mixamorig:Neck",
                "head" => "mixamorig:Head",
                "shoulder_l" => "mixamorig:LeftShoulder",
                "upper_arm_l" => "mixamorig:LeftArm",
                "lower_arm_l" => "mixamorig:LeftForeArm",
                "hand_l" => "mixamorig:LeftHand",
                "shoulder_r" => "mixamorig:RightShoulder",
                "upper_arm_r" => "mixamorig:RightArm",
                "lower_arm_r" => "mixamorig:RightForeArm",
                "hand_r" => "mixamorig:RightHand",
                "thigh_l" => "mixamorig:LeftUpLeg",
                "shin_l" => "mixamorig:LeftLeg",
                "foot_l" => "mixamorig:LeftFoot",
                "thigh_r" => "mixamorig:RightUpLeg",
                "shin_r" => "mixamorig:RightLeg",
                "foot_r" => "mixamorig:RightFoot",
                _ => "mixamorig:Hips",
            }
        };
        for b in &mut r.bones {
            b.name = map(&b.name).to_string();
            b.parent = b.parent.as_deref().map(|p| map(p).to_string());
        }
        r
    }

    // 15-bone quadruped creature rig
    pub fn quadruped(id: &str, height: f32, origin: [f32; 3]) -> Self {
        let s = (height / 1.1).max(0.2);
        let p = |x: f32, y: f32, z: f32| [origin[0] + x * s, origin[1] + y * s, origin[2] + z * s];
        let b = |name: &str, parent: Option<&str>, head: [f32; 3], tail: [f32; 3]| BoneDef {
            name: name.to_string(),
            parent: parent.map(|s| s.to_string()),
            head,
            tail,
            rot: [0.0; 3],
            pos_offset: [0.0; 3],
        };
        let bones = vec![
            b("hips", None, p(0.0, 0.68, -0.35), p(0.0, 0.70, 0.0)),
            b("spine", Some("hips"), p(0.0, 0.70, 0.0), p(0.0, 0.74, 0.42)),
            b("neck", Some("spine"), p(0.0, 0.74, 0.42), p(0.0, 0.92, 0.62)),
            b("head", Some("neck"), p(0.0, 0.92, 0.62), p(0.0, 0.90, 0.88)),
            b("tail_1", Some("hips"), p(0.0, 0.68, -0.35), p(0.0, 0.62, -0.66)),
            b("tail_2", Some("tail_1"), p(0.0, 0.62, -0.66), p(0.0, 0.48, -0.94)),
            b("front_upper_l", Some("spine"), p(0.18, 0.66, 0.36), p(0.18, 0.36, 0.34)),
            b("front_lower_l", Some("front_upper_l"), p(0.18, 0.36, 0.34), p(0.18, 0.04, 0.38)),
            b("front_upper_r", Some("spine"), p(-0.18, 0.66, 0.36), p(-0.18, 0.36, 0.34)),
            b("front_lower_r", Some("front_upper_r"), p(-0.18, 0.36, 0.34), p(-0.18, 0.04, 0.38)),
            b("back_upper_l", Some("hips"), p(0.18, 0.64, -0.32), p(0.18, 0.34, -0.38)),
            b("back_lower_l", Some("back_upper_l"), p(0.18, 0.34, -0.38), p(0.18, 0.04, -0.32)),
            b("back_upper_r", Some("hips"), p(-0.18, 0.64, -0.32), p(-0.18, 0.34, -0.38)),
            b("back_lower_r", Some("back_upper_r"), p(-0.18, 0.34, -0.38), p(-0.18, 0.04, -0.32)),
        ];
        Self {
            id: id.to_string(),
            origin,
            bones,
            bindings: Vec::new(),
            smooth_power: 2.8,
        }
    }

    pub fn bone_index(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }

    // Add ground-level `root` bone above `hips` for Unreal Engine 5 & Godot 4 Root Motion
    pub fn enable_root_motion(&mut self) {
        if self.bones.iter().any(|b| b.name == "root") {
            return;
        }
        for b in &mut self.bones {
            if b.parent.is_none() {
                b.parent = Some("root".to_string());
            }
        }
        let o = self.origin;
        self.bones.insert(
            0,
            BoneDef {
                name: "root".to_string(),
                parent: None,
                head: o,
                tail: [o[0], o[1] + 0.15, o[2] + 0.2],
                rot: [0.0; 3],
                pos_offset: [0.0; 3],
            },
        );
    }

    // Compute (world_pose_mats, inv_bind_mats, skin_mats) for all bones at time `t`
    pub fn compute_pose_matrices(&self, clip: Option<&AnimClip>, t: f32) -> (Vec<Mat4>, Vec<Mat4>, Vec<Mat4>) {
        let n = self.bones.len();
        let idx_map: HashMap<&str, usize> = self
            .bones
            .iter()
            .enumerate()
            .map(|(i, b)| (b.name.as_str(), i))
            .collect();
        let parent_indices: Vec<Option<usize>> = self
            .bones
            .iter()
            .map(|b| b.parent.as_deref().and_then(|pn| idx_map.get(pn).copied()))
            .collect();

        let mut world_pose = vec![Mat4::identity(); n];
        let mut computed = vec![false; n];
        let mut inv_bind = Vec::with_capacity(n);
        let mut skin_mats = vec![Mat4::identity(); n];

        for b in &self.bones {
            let h = b.head;
            inv_bind.push(Mat4::from_translation([-h[0], -h[1], -h[2]]));
        }

        // Resolve parent before child (handles any bone ordering safely)
        for _pass in 0..n.max(1) {
            let mut progress = false;
            for i in 0..n {
                if computed[i] {
                    continue;
                }
                let parent_idx = parent_indices[i];
                if let Some(pi) = parent_idx {
                    if !computed[pi] {
                        continue;
                    }
                }
                let b = &self.bones[i];
                let (anim_rot, anim_pos) = if let Some(c) = clip {
                    let target_key = format!("{}:{}", self.id, b.name);
                    (
                        c.sample_target(&target_key, "rot", t).unwrap_or([0.0; 3]),
                        c.sample_target(&target_key, "pos", t).unwrap_or([0.0; 3]),
                    )
                } else {
                    ([0.0; 3], [0.0; 3])
                };
                let rot = [b.rot[0] + anim_rot[0], b.rot[1] + anim_rot[1], b.rot[2] + anim_rot[2]];
                let poff = [
                    b.pos_offset[0] + anim_pos[0],
                    b.pos_offset[1] + anim_pos[1],
                    b.pos_offset[2] + anim_pos[2],
                ];

                let local_base = if let Some(pi) = parent_idx {
                    let ph = self.bones[pi].head;
                    [b.head[0] - ph[0], b.head[1] - ph[1], b.head[2] - ph[2]]
                } else {
                    b.head
                };
                let local_mat = Mat4::from_trs(
                    [local_base[0] + poff[0], local_base[1] + poff[1], local_base[2] + poff[2]],
                    rot,
                    [1.0, 1.0, 1.0],
                );
                world_pose[i] = if let Some(pi) = parent_idx {
                    world_pose[pi].mul(local_mat)
                } else {
                    local_mat
                };
                skin_mats[i] = world_pose[i].mul(inv_bind[i]);
                computed[i] = true;
                progress = true;
            }
            if !progress {
                break;
            }
        }

        (world_pose, inv_bind, skin_mats)
    }
}

#[inline]
fn dist_point_to_segment_precomp(p: Vec3, a: Vec3, ab: Vec3, inv_len2: f32) -> f32 {
    if inv_len2 == 0.0 {
        return (p - a).len();
    }
    let t = ((p - a).dot(ab) * inv_len2).clamp(0.0, 1.0);
    (p - (a + ab * t)).len()
}

// Automatic smooth bone weight binding (top-4 closest bone capsules with inverse-distance power falloff)
pub fn compute_auto_skin_weights(mesh: &Mesh, obj_world: Mat4, rig: &RigDef) -> SkinWeights {
    let vcount = mesh.positions.len();
    let mut joints = vec![[0u16; 4]; vcount];
    let mut weights = vec![[1.0f32, 0.0, 0.0, 0.0]; vcount];
    if rig.bones.is_empty() {
        return SkinWeights { joints, weights };
    }

    let power = rig.smooth_power.clamp(1.2, 8.0);
    let origin_x = rig.origin[0];
    let segs: Vec<(Vec3, Vec3, f32, i8)> = rig
        .bones
        .iter()
        .map(|b| {
            let side = if b.name.ends_with("_l") || b.name.contains("Left") {
                1
            } else if b.name.ends_with("_r") || b.name.contains("Right") {
                -1
            } else {
                0
            };
            let a = Vec3::from_arr(b.head);
            let ab = Vec3::from_arr(b.tail) - a;
            let len2 = ab.len_sq();
            let inv_len2 = if len2 < 1e-8 { 0.0 } else { 1.0 / len2 };
            (a, ab, inv_len2, side)
        })
        .collect();

    for (vi, &lp) in mesh.positions.iter().enumerate() {
        let wp = obj_world.transform_point(Vec3::from_arr(lp));
        let rel_x = wp.x - origin_x;
        let mut best = [(0u16, f32::MAX); 4];
        for (bi, &(a, ab, inv_len2, side)) in segs.iter().enumerate() {
            let mut d = dist_point_to_segment_precomp(wp, a, ab, inv_len2);
            // Left/Right limb isolation relative to rig origin
            if (side == 1 && rel_x < -0.025) || (side == -1 && rel_x > 0.025) {
                d = d * 4.5 + 0.5;
            }
            if d < best[3].1 {
                best[3] = (bi as u16, d);
                let mut k = 3;
                while k > 0 && best[k].1 < best[k - 1].1 {
                    best.swap(k, k - 1);
                    k -= 1;
                }
            }
        }
        let mut w_raw = [0.0f32; 4];
        let mut sum = 0.0f32;
        for k in 0..4 {
            if best[k].1 < 1e8 {
                let w = 1.0 / (best[k].1.powf(power) + 0.0025);
                w_raw[k] = w;
                sum += w;
            }
        }
        if sum > 1e-8 {
            let inv_sum = 1.0 / sum;
            for k in 0..4 {
                joints[vi][k] = best[k].0;
                weights[vi][k] = w_raw[k] * inv_sum;
            }
        }
    }

    SkinWeights { joints, weights }
}

// Linear Blend Skinning (LBS) on CPU: outputs deformed mesh in WORLD space!
pub fn apply_lbs_skinning_world(
    mesh: &Mesh,
    obj_world: Mat4,
    skin_mats: &[Mat4],
    sw: &SkinWeights,
) -> Mesh {
    if skin_mats.is_empty() || sw.joints.len() != mesh.positions.len() {
        let mut out = mesh.clone();
        out.transform(obj_world);
        return out;
    }

    let bone_mats: Vec<(Mat4, [f32; 9])> = skin_mats
        .iter()
        .map(|sm| {
            let composed = sm.mul(obj_world);
            (composed, composed.normal_matrix())
        })
        .collect();
    let max_bone = bone_mats.len() - 1;
    let vcount = mesh.positions.len();
    let mut positions = Vec::with_capacity(vcount);
    let mut normals = Vec::with_capacity(vcount);

    for i in 0..vcount {
        let lp = Vec3::from_arr(mesh.positions[i]);
        let ln = Vec3::from_arr(mesh.normals[i]);
        let js = sw.joints[i];
        let ws = sw.weights[i];

        let mut p_acc = Vec3::ZERO;
        let mut n_acc = Vec3::ZERO;
        for k in 0..4 {
            let w = ws[k];
            if w <= 1e-5 {
                continue;
            }
            let ji = (js[k] as usize).min(max_bone);
            let (m, nm) = &bone_mats[ji];
            p_acc = p_acc + m.transform_point(lp) * w;
            n_acc = n_acc + Mat4::transform_normal_unnorm(nm, ln) * w;
        }
        positions.push(p_acc.to_arr());
        normals.push(n_acc.norm().to_arr());
    }

    Mesh {
        positions,
        normals,
        uvs: mesh.uvs.clone(),
        indices: mesh.indices.clone(),
    }
}

// 2-Bone CCD Inverse Kinematics solver: solves parent + grandparent bone Euler rotations so end_bone tail reaches target!
pub fn solve_two_bone_ik(rig: &mut RigDef, end_bone_name: &str, target: [f32; 3]) -> Result<(), String> {
    let end_idx = rig.bone_index(end_bone_name).ok_or_else(|| format!("bone '{}' not found", end_bone_name))?;
    let parent_name = rig.bones[end_idx].parent.clone().ok_or("end bone has no parent")?;
    let mid_idx = rig.bone_index(&parent_name).ok_or("parent bone not found")?;
    let gp_idx = rig.bones[mid_idx]
        .parent
        .as_deref()
        .and_then(|n| rig.bone_index(n));

    let chain: Vec<usize> = match gp_idx {
        Some(gp) => vec![mid_idx, gp],
        None => vec![mid_idx],
    };

    // Precompute ancestor chain root -> ... -> end_idx + local bases so eval_err does zero allocations
    let mut ancestors: Vec<(usize, [f32; 3])> = Vec::with_capacity(8);
    let mut cur = Some(end_idx);
    let mut guard = 0;
    while let Some(idx) = cur {
        if guard > 32 { break; }
        guard += 1;
        let p_idx = rig.bones[idx].parent.as_deref().and_then(|n| rig.bone_index(n));
        let local_base = if let Some(pi) = p_idx {
            let bh = rig.bones[idx].head;
            let ph = rig.bones[pi].head;
            [bh[0] - ph[0], bh[1] - ph[1], bh[2] - ph[2]]
        } else {
            rig.bones[idx].head
        };
        ancestors.push((idx, local_base));
        cur = p_idx;
    }
    ancestors.reverse();

    let tgt = Vec3::from_arr(target);
    let end_tail_local = Vec3::from_arr(rig.bones[end_idx].tail) - Vec3::from_arr(rig.bones[end_idx].head);

    let eval_err = |r: &RigDef| -> f32 {
        let mut mat = Mat4::identity();
        for &(bi, base) in &ancestors {
            let b = &r.bones[bi];
            let lm = Mat4::from_trs(
                [base[0] + b.pos_offset[0], base[1] + b.pos_offset[1], base[2] + b.pos_offset[2]],
                b.rot,
                [1.0, 1.0, 1.0],
            );
            mat = mat.mul(lm);
        }
        let tip = mat.transform_point(end_tail_local);
        (tip - tgt).len_sq()
    };

    // Coordinate-descent Euler optimization (zero-alloc chain FK)
    let steps = [18.0f32, 10.0, 5.0, 2.5, 1.0, 0.4];
    for &step in &steps {
        for _ in 0..3 {
            for &bi in &chain {
                for axis in 0..3 {
                    let base_err = eval_err(rig);
                    let orig = rig.bones[bi].rot[axis];
                    let plus = (orig + step).clamp(-155.0, 155.0);
                    rig.bones[bi].rot[axis] = plus;
                    let err_plus = eval_err(rig);
                    let minus = (orig - step).clamp(-155.0, 155.0);
                    rig.bones[bi].rot[axis] = minus;
                    let err_minus = eval_err(rig);
                    if err_plus < base_err && err_plus <= err_minus {
                        rig.bones[bi].rot[axis] = plus;
                    } else if err_minus < base_err {
                        rig.bones[bi].rot[axis] = minus;
                    } else {
                        rig.bones[bi].rot[axis] = orig;
                    }
                }
            }
        }
    }
    Ok(())
}
