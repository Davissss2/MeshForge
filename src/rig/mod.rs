// MeshForge Character Rigging, Dual-Quaternion Skinning (DQS), Timeline IK & Spring-Bone Engine

mod archetypes;
mod ik;

#[allow(unused_imports)]
pub use ik::{solve_two_bone_ik, solve_two_bone_ik_pole};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::anim::AnimClip;
use crate::math::{
    euler_deg_to_quat, mat4_from_tqs, mat4_to_quat_trans, quat_from_axis_angle, quat_mul,
    quat_norm, quat_rotate_vec3, DualQuat, Mat4, Vec3,
};
use crate::mesh::Mesh;
use ik::{apply_ik_constraint, apply_world_look_at};

fn default_skin_mode() -> String {
    "dqs".into()
}
fn default_weight_one() -> f32 {
    1.0
}
fn default_max_deg() -> f32 {
    45.0
}
fn default_scale_one() -> [f32; 3] {
    [1.0, 1.0, 1.0]
}
fn default_chain_two() -> usize {
    2
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoneDef {
    pub name: String,
    pub parent: Option<String>,
    pub head: [f32; 3],
    pub tail: [f32; 3],
    pub rot: [f32; 3],        // pose Euler deg (Rz * Ry * Rx)
    pub pos_offset: [f32; 3], // pose local translation offset
    #[serde(default = "default_scale_one")]
    pub scale: [f32; 3],      // pose local scale (squash & stretch)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IkConstraint {
    pub id: String,
    pub end_bone: String,
    pub target: [f32; 3],
    #[serde(default)]
    pub pole: Option<[f32; 3]>,
    #[serde(default)]
    pub foot_lock_y: Option<f32>, // Some(y) locks foot above floor Y without sinking
    #[serde(default = "default_weight_one")]
    pub weight: f32,
    #[serde(default = "default_chain_two")]
    pub chain_len: usize,         // 2 = analytic 2-bone IK, >=3 = multi-bone FABRIK
    #[serde(default)]
    pub pin_xz: bool,             // when foot_lock_y is active, pin X/Z during stance to stop skating
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpringBoneDef {
    pub bone: String,
    pub stiffness: f32, // 0.1..4.0 response amplitude
    pub damping: f32,   // 0.1..1.0 decay smoothness
    pub gravity: f32,   // downward sag factor
    #[serde(default = "default_max_deg")]
    pub max_deg: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LookAtConstraint {
    pub bone: String,
    pub target: String, // "@x,y,z" or object/socket/rig:bone reference
    #[serde(default = "default_weight_one")]
    pub weight: f32,
    #[serde(default = "default_max_deg")]
    pub max_deg: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RigDef {
    pub id: String,
    pub origin: [f32; 3],
    pub bones: Vec<BoneDef>,
    pub bindings: Vec<String>, // SceneObject IDs skinned to this rig
    pub smooth_power: f32,     // falloff sharpness for auto weight binding (default 2.8)
    #[serde(default = "default_skin_mode")]
    pub skin_mode: String, // "dqs" (volume-preserving Dual-Quaternion) | "lbs"
    #[serde(default)]
    pub ik_chains: Vec<IkConstraint>,
    #[serde(default)]
    pub springs: Vec<SpringBoneDef>,
    #[serde(default)]
    pub look_ats: Vec<LookAtConstraint>,
    #[serde(default)]
    pub weight_overrides: HashMap<String, String>, // obj_id -> forced bone_name (100% rigid skinning to bone)
}

#[derive(Clone, Debug)]
pub struct SkinWeights {
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
}

fn normalize_bone_key(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace() && *c != '_' && *c != '-')
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

impl RigDef {
    pub fn bone_index(&self, name: &str) -> Option<usize> {
        if let Some(i) = self.bones.iter().position(|b| b.name == name) {
            return Some(i);
        }
        let norm = normalize_bone_key(name);
        if norm.is_empty() { return None; }
        self.bones.iter().position(|b| normalize_bone_key(&b.name) == norm)
    }

    pub fn canonical_bone_name(&self, name: &str) -> Option<&str> {
        self.bone_index(name).map(|i| self.bones[i].name.as_str())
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
                scale: [1.0, 1.0, 1.0],
            },
        );
    }

    /// Scale & shift all rig bones to fit target world AABB `(bmin, bmax)` cleanly (feet at `bmin.y`, head at `bmax.y`).
    pub fn auto_fit_to_bounds(&mut self, bmin: Vec3, bmax: Vec3) {
        if self.bones.is_empty() { return; }
        let mut rmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut rmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for b in &self.bones {
            let h = Vec3::from_arr(b.head);
            let tl = Vec3::from_arr(b.tail);
            rmin = rmin.min(h).min(tl);
            rmax = rmax.max(h).max(tl);
        }
        let r_h = (rmax.y - rmin.y).max(0.1);
        let t_h = (bmax.y - bmin.y).max(0.1);
        let sy = t_h / r_h;
        let rc = (rmin + rmax) * 0.5;
        let tc = (bmin + bmax) * 0.5;
        let r_w = (rmax.x - rmin.x).max(0.1);
        let t_w = (bmax.x - bmin.x).max(0.1);
        let sx = (t_w / r_w).clamp(sy * 0.65, sy * 1.45);
        let r_d = (rmax.z - rmin.z).max(0.1);
        let t_d = (bmax.z - bmin.z).max(0.1);
        let sz = (t_d / r_d).clamp(sy * 0.65, sy * 1.45);
        let fit_pt = |pt: [f32; 3]| -> [f32; 3] {
            [
                tc.x + (pt[0] - rc.x) * sx,
                bmin.y + (pt[1] - rmin.y) * sy,
                tc.z + (pt[2] - rc.z) * sz,
            ]
        };
        for b in &mut self.bones {
            b.head = fit_pt(b.head);
            b.tail = fit_pt(b.tail);
        }
        self.origin = [tc.x, bmin.y, tc.z];
    }

    pub(crate) fn compute_fk_only(&self, clip: Option<&AnimClip>, t: f32, parent_indices: &[Option<usize>]) -> Vec<Mat4> {
        let n = self.bones.len();
        let mut world_pose = vec![Mat4::identity(); n];
        let mut computed = vec![false; n];
        let rt = clip.map(|c| c.remap_time(t)).unwrap_or(t);

        for _pass in 0..n.max(1) {
            let mut progress = false;
            for i in 0..n {
                if computed[i] { continue; }
                let parent_idx = parent_indices[i];
                if let Some(pi) = parent_idx {
                    if !computed[pi] { continue; }
                }
                let b = &self.bones[i];
                let base_q = euler_deg_to_quat(b.rot);
                let (rot_q, anim_pos, anim_scl) = if let Some(c) = clip {
                    let q = c
                        .find_bone_track(&self.id, &b.name, "rot")
                        .map(|tr| quat_mul(base_q, tr.sample_quat(rt)))
                        .unwrap_or(base_q);
                    let p = c
                        .find_bone_track(&self.id, &b.name, "pos")
                        .map(|tr| tr.sample(rt))
                        .unwrap_or([0.0; 3]);
                    let s = c
                        .find_bone_track(&self.id, &b.name, "scale")
                        .map(|tr| tr.sample(rt))
                        .unwrap_or([1.0, 1.0, 1.0]);
                    (q, p, s)
                } else {
                    (base_q, [0.0; 3], [1.0, 1.0, 1.0])
                };
                let poff = [
                    b.pos_offset[0] + anim_pos[0],
                    b.pos_offset[1] + anim_pos[1],
                    b.pos_offset[2] + anim_pos[2],
                ];
                let scl = [
                    (b.scale[0] * anim_scl[0]).clamp(0.05, 8.0),
                    (b.scale[1] * anim_scl[1]).clamp(0.05, 8.0),
                    (b.scale[2] * anim_scl[2]).clamp(0.05, 8.0),
                ];
                let local_base = if let Some(pi) = parent_idx {
                    let ph = self.bones[pi].head;
                    [b.head[0] - ph[0], b.head[1] - ph[1], b.head[2] - ph[2]]
                } else {
                    b.head
                };
                let local_mat = mat4_from_tqs(
                    [local_base[0] + poff[0], local_base[1] + poff[1], local_base[2] + poff[2]],
                    rot_q,
                    scl,
                );
                world_pose[i] = if let Some(pi) = parent_idx {
                    world_pose[pi].mul(local_mat)
                } else {
                    local_mat
                };
                computed[i] = true;
                progress = true;
            }
            if !progress { break; }
        }
        world_pose
    }

    // Compute (world_pose_mats, inv_bind_mats, skin_mats) with Quaternion SLERP, LookAt, Timeline IK/FootLock, and Spring Bones!
    pub fn compute_pose_matrices(&self, clip: Option<&AnimClip>, t: f32) -> (Vec<Mat4>, Vec<Mat4>, Vec<Mat4>) {
        self.compute_pose_matrices_with_targets(clip, t, &HashMap::new())
    }

    pub fn compute_pose_matrices_with_targets(
        &self,
        clip: Option<&AnimClip>,
        t: f32,
        resolved_look_targets: &HashMap<String, Vec3>,
    ) -> (Vec<Mat4>, Vec<Mat4>, Vec<Mat4>) {
        let n = self.bones.len();
        let idx_map: HashMap<&str, usize> = self.bones.iter().enumerate().map(|(i, b)| (b.name.as_str(), i)).collect();
        let parent_indices: Vec<Option<usize>> = self
            .bones
            .iter()
            .map(|b| b.parent.as_deref().and_then(|pn| idx_map.get(pn).copied()))
            .collect();

        let inv_bind: Vec<Mat4> = self
            .bones
            .iter()
            .map(|b| Mat4::from_translation([-b.head[0], -b.head[1], -b.head[2]]))
            .collect();

        let mut world_pose = self.compute_fk_only(clip, t, &parent_indices);

        // 1. Live Look-At Constraints
        for la in &self.look_ats {
            if let Some(bi) = idx_map.get(la.bone.as_str()).copied() {
                if let Some(&tgt) = resolved_look_targets.get(&la.target) {
                    apply_world_look_at(self, &parent_indices, &mut world_pose, bi, tgt, la.weight, la.max_deg);
                }
            }
        }

        // 2. Live Timeline 2-Bone IK, Multi-Bone FABRIK & Foot-Pin Constraints
        for ik in &self.ik_chains {
            let anim_tgt = clip.and_then(|c| {
                let key = format!("{}:ik:{}", self.id, ik.id);
                c.sample_target(&key, "pos", t)
            });
            apply_ik_constraint(self, &parent_indices, &mut world_pose, ik, anim_tgt, clip, t);
        }

        // 3. Cyclic Hierarchical Spring-Bone Secondary Physics (loop-seamless, chain-cascading follow-through!)
        if !self.springs.is_empty() {
            let dt = 0.055f32;
            let (is_loop, dur) = clip
                .map(|c| (c.is_looping_clip(), c.duration.max(0.15)))
                .unwrap_or((false, 1.0));
            let t1 = if is_loop { (t - dt).rem_euclid(dur) } else { (t - dt).max(0.0) };
            let t2 = if is_loop { (t - dt * 2.0).rem_euclid(dur) } else { (t - dt * 2.0).max(0.0) };
            let dt1 = if is_loop { dt } else { (t - t1).max(1e-3) };
            let dt2 = if is_loop { dt } else { (t1 - t2).max(1e-3) };
            let pose_prev1 = self.compute_fk_only(clip, t1, &parent_indices);
            let pose_prev2 = self.compute_fk_only(clip, t2, &parent_indices);

            // Sort springs by hierarchy depth (parent before child) so chains cascade naturally
            let bone_depth = |mut idx: usize| -> usize {
                let mut d = 0usize;
                while let Some(pi) = parent_indices[idx] {
                    d += 1;
                    idx = pi;
                    if d > n { break; }
                }
                d
            };
            let mut ordered: Vec<(usize, &SpringBoneDef)> = self
                .springs
                .iter()
                .filter_map(|sp| idx_map.get(sp.bone.as_str()).copied().map(|bi| (bi, sp)))
                .collect();
            ordered.sort_by_key(|&(bi, _)| bone_depth(bi));

            let mut inherited_drag = vec![Vec3::ZERO; n];
            for (bi, sp) in ordered {
                let p_now = world_pose[bi].transform_point(Vec3::ZERO);
                let p_1 = pose_prev1[bi].transform_point(Vec3::ZERO);
                let p_2 = pose_prev2[bi].transform_point(Vec3::ZERO);
                let has_vel = is_loop || t > 1e-4;
                let vel = if has_vel { (p_now - p_1) / dt1 } else { Vec3::ZERO };
                let prev_vel = if is_loop || t1 > 1e-4 { (p_1 - p_2) / dt2 } else { vel };
                let acc = if has_vel { (vel - prev_vel) / dt1 } else { Vec3::ZERO };
                let par_drag = parent_indices[bi].map(|pi| inherited_drag[pi] * 0.55).unwrap_or(Vec3::ZERO);
                let damp_scale = 1.0 - sp.damping.clamp(0.0, 0.92) * 0.45;
                let drag_world = -(vel * 0.34 + acc * 0.048) * sp.stiffness.clamp(0.05, 5.0) * damp_scale
                    + par_drag
                    + Vec3::new(0.0, -sp.gravity * 0.25, 0.0);
                inherited_drag[bi] = drag_world;
                let bone_rest_dir = (Vec3::from_arr(self.bones[bi].tail) - Vec3::from_arr(self.bones[bi].head)).norm();
                let (cur_q, _) = mat4_to_quat_trans(world_pose[bi]);
                let cur_dir = quat_rotate_vec3(cur_q, bone_rest_dir).norm();
                let axis = cur_dir.cross(drag_world);
                let mag = axis.len();
                if mag > 1e-4 {
                    let ang = (mag * 0.85).min(sp.max_deg.clamp(5.0, 120.0).to_radians());
                    let dq = quat_from_axis_angle(axis / mag, ang);
                    let new_q = quat_mul(dq, cur_q);
                    let old_inv = world_pose[bi].inverse();
                    world_pose[bi] = mat4_from_tqs(p_now.to_arr(), new_q, [1.0, 1.0, 1.0]);
                    let delta = world_pose[bi].mul(old_inv);
                    let mut is_desc = vec![false; n];
                    for _ in 0..n {
                        let mut changed = false;
                        for ci in 0..n {
                            if is_desc[ci] { continue; }
                            if let Some(pi) = parent_indices[ci] {
                                if pi == bi || is_desc[pi] {
                                    is_desc[ci] = true;
                                    changed = true;
                                }
                            }
                        }
                        if !changed { break; }
                    }
                    for ci in 0..n {
                        if is_desc[ci] {
                            world_pose[ci] = delta.mul(world_pose[ci]);
                        }
                    }
                }
            }
        }

        let mut skin_mats = vec![Mat4::identity(); n];
        for i in 0..n {
            skin_mats[i] = world_pose[i].mul(inv_bind[i]);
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

// Automatic smooth bone weight binding (respects explicit `weight_overrides` per object!)
#[allow(dead_code)]
pub fn compute_auto_skin_weights(mesh: &Mesh, obj_world: Mat4, rig: &RigDef) -> SkinWeights {
    compute_auto_skin_weights_for(None, mesh, obj_world, rig)
}

pub fn compute_auto_skin_weights_for(
    obj_id: Option<&str>,
    mesh: &Mesh,
    obj_world: Mat4,
    rig: &RigDef,
) -> SkinWeights {
    let vcount = mesh.positions.len();
    let mut joints = vec![[0u16; 4]; vcount];
    let mut weights = vec![[1.0f32, 0.0, 0.0, 0.0]; vcount];
    if rig.bones.is_empty() {
        return SkinWeights { joints, weights };
    }
    // Rigid single-bone override (`weight <objId> <boneName>`)
    if let Some(oid) = obj_id {
        if let Some(bname) = rig.weight_overrides.get(oid) {
            if let Some(bi) = rig.bone_index(bname) {
                for vi in 0..vcount {
                    joints[vi] = [bi as u16, 0, 0, 0];
                    weights[vi] = [1.0, 0.0, 0.0, 0.0];
                }
                return SkinWeights { joints, weights };
            }
        }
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

/// Linear Blend Skinning (LBS) on CPU: outputs deformed mesh in WORLD space.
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
            if w <= 1e-5 { continue; }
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
        colors: mesh.colors.clone(),
    }
}

/// Dual-Quaternion Skinning (DQS) with scale preservation: eliminates candy-wrapper joint collapse
/// while keeping bone squash & stretch (`BoneDef.scale` / `scale` tracks) fully intact!
pub fn apply_dqs_skinning_world(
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

    // Extract per-bone scale factors from upper-3x3 column norms and normalize rotation before building DualQuat
    let mut bone_dqs: Vec<DualQuat> = Vec::with_capacity(skin_mats.len());
    let mut bone_scales: Vec<[f32; 3]> = Vec::with_capacity(skin_mats.len());
    let mut has_non_unit_scale = false;
    for &sm in skin_mats {
        let sx = (sm.m[0] * sm.m[0] + sm.m[1] * sm.m[1] + sm.m[2] * sm.m[2]).sqrt().max(1e-5);
        let sy = (sm.m[4] * sm.m[4] + sm.m[5] * sm.m[5] + sm.m[6] * sm.m[6]).sqrt().max(1e-5);
        let sz = (sm.m[8] * sm.m[8] + sm.m[9] * sm.m[9] + sm.m[10] * sm.m[10]).sqrt().max(1e-5);
        if (sx - 1.0).abs() > 1e-3 || (sy - 1.0).abs() > 1e-3 || (sz - 1.0).abs() > 1e-3 {
            has_non_unit_scale = true;
            let mut rigid = sm;
            rigid.m[0] /= sx; rigid.m[1] /= sx; rigid.m[2] /= sx;
            rigid.m[4] /= sy; rigid.m[5] /= sy; rigid.m[6] /= sy;
            rigid.m[8] /= sz; rigid.m[9] /= sz; rigid.m[10] /= sz;
            bone_dqs.push(DualQuat::from_rigid_mat4(rigid));
        } else {
            bone_dqs.push(DualQuat::from_rigid_mat4(sm));
        }
        bone_scales.push([sx, sy, sz]);
    }
    let obj_nm = obj_world.normal_matrix();
    let max_bone = bone_dqs.len() - 1;
    let vcount = mesh.positions.len();
    let mut positions = Vec::with_capacity(vcount);
    let mut normals = Vec::with_capacity(vcount);

    for i in 0..vcount {
        let mut wp_rest = obj_world.transform_point(Vec3::from_arr(mesh.positions[i]));
        let mut wn_rest = Mat4::transform_normal_with(&obj_nm, Vec3::from_arr(mesh.normals[i]));
        let js = sw.joints[i];
        let ws = sw.weights[i];

        if has_non_unit_scale {
            let mut sc = [0.0f32; 3];
            let mut w_tot = 0.0f32;
            for k in 0..4 {
                let w = ws[k];
                if w <= 1e-5 { continue; }
                let bs = bone_scales[(js[k] as usize).min(max_bone)];
                sc[0] += bs[0] * w;
                sc[1] += bs[1] * w;
                sc[2] += bs[2] * w;
                w_tot += w;
            }
            if w_tot > 1e-5 {
                let sx = sc[0] / w_tot;
                let sy = sc[1] / w_tot;
                let sz = sc[2] / w_tot;
                wp_rest = Vec3::new(wp_rest.x * sx, wp_rest.y * sy, wp_rest.z * sz);
                wn_rest = Vec3::new(wn_rest.x / sx, wn_rest.y / sy, wn_rest.z / sz).norm();
            }
        }

        let mut r_acc = [0.0f32; 4];
        let mut d_acc = [0.0f32; 4];
        let mut ref_r: Option<[f32; 4]> = None;

        for k in 0..4 {
            let mut w = ws[k];
            if w <= 1e-5 { continue; }
            let dq = bone_dqs[(js[k] as usize).min(max_bone)];
            if let Some(rr) = ref_r {
                let dot = rr[0] * dq.real[0] + rr[1] * dq.real[1] + rr[2] * dq.real[2] + rr[3] * dq.real[3];
                if dot < 0.0 {
                    w = -w;
                }
            } else {
                ref_r = Some(dq.real);
            }
            for c in 0..4 {
                r_acc[c] += dq.real[c] * w;
                d_acc[c] += dq.dual[c] * w;
            }
        }
        let r_len = (r_acc[0] * r_acc[0] + r_acc[1] * r_acc[1] + r_acc[2] * r_acc[2] + r_acc[3] * r_acc[3]).sqrt();
        let blended = if r_len > 1e-6 {
            let inv = 1.0 / r_len;
            DualQuat {
                real: [r_acc[0] * inv, r_acc[1] * inv, r_acc[2] * inv, r_acc[3] * inv],
                dual: [d_acc[0] * inv, d_acc[1] * inv, d_acc[2] * inv, d_acc[3] * inv],
            }
        } else {
            DualQuat { real: quat_norm([0.0, 0.0, 0.0, 1.0]), dual: [0.0; 4] }
        };
        let (p, n) = blended.transform_point_normal(wp_rest, wn_rest);
        positions.push(p.to_arr());
        normals.push(n.to_arr());
    }

    Mesh {
        positions,
        normals,
        uvs: mesh.uvs.clone(),
        indices: mesh.indices.clone(),
        colors: mesh.colors.clone(),
    }
}

pub fn apply_skinning_world(
    skin_mode: &str,
    mesh: &Mesh,
    obj_world: Mat4,
    skin_mats: &[Mat4],
    sw: &SkinWeights,
) -> Mesh {
    if skin_mode.eq_ignore_ascii_case("lbs") {
        apply_lbs_skinning_world(mesh, obj_world, skin_mats, sw)
    } else {
        apply_dqs_skinning_world(mesh, obj_world, skin_mats, sw)
    }
}
