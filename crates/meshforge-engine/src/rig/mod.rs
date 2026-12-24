// MeshForge Character Rigging, Dual-Quaternion Skinning (DQS), Timeline IK & Spring-Bone Engine

mod archetypes;
mod ik;
mod voxel_skin;

#[allow(unused_imports)]
pub use ik::{solve_two_bone_ik, solve_two_bone_ik_pole};
#[allow(unused_imports)]
pub use voxel_skin::{compute_voxel_heat_skin_weights, compute_voxel_heat_skin_weights_world};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::anim::{AnimClip, AnimTrack};
use crate::math::{
    euler_deg_to_quat, mat4_from_tqs, mat4_to_quat_trans, quat_from_axis_angle, quat_mul,
    quat_norm, quat_rotate_vec3, DualQuat, Mat4, Vec3,
};
use crate::mesh::Mesh;
use ik::{apply_ik_constraint, apply_world_look_at};

#[inline]
pub(crate) fn mat4_extract_scale(m: Mat4) -> [f32; 3] {
    [
        (m.m[0] * m.m[0] + m.m[1] * m.m[1] + m.m[2] * m.m[2]).sqrt().max(1e-5),
        (m.m[4] * m.m[4] + m.m[5] * m.m[5] + m.m[6] * m.m[6]).sqrt().max(1e-5),
        (m.m[8] * m.m[8] + m.m[9] * m.m[9] + m.m[10] * m.m[10]).sqrt().max(1e-5),
    ]
}

struct SyncMutPtr<T>(*mut T);
unsafe impl<T: Send> Send for SyncMutPtr<T> {}
unsafe impl<T: Send> Sync for SyncMutPtr<T> {}
impl<T> SyncMutPtr<T> {
    #[inline]
    unsafe fn slice_mut(&self, start: usize, len: usize) -> &mut [T] {
        std::slice::from_raw_parts_mut(self.0.add(start), len)
    }
}

pub(crate) struct RigTopo {
    pub(crate) parent_indices: Vec<Option<usize>>,
    pub(crate) topo_order: Vec<usize>,
    pub(crate) depth: Vec<usize>,
    pub(crate) desc_masks: Vec<u128>,
    pub(crate) desc_overflow: Option<Vec<Vec<usize>>>,
}

impl RigTopo {
    pub(crate) fn build<'a>(rig: &'a RigDef) -> (Self, HashMap<&'a str, usize>) {
        let n = rig.bones.len();
        let idx_map: HashMap<&'a str, usize> =
            rig.bones.iter().enumerate().map(|(i, b)| (b.name.as_str(), i)).collect();
        let parent_indices: Vec<Option<usize>> = rig
            .bones
            .iter()
            .map(|b| b.parent.as_deref().and_then(|pn| idx_map.get(pn).copied()))
            .collect();

        let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut topo_order = Vec::with_capacity(n);
        let mut depth = vec![0usize; n];
        for i in 0..n {
            if let Some(pi) = parent_indices[i] {
                children[pi].push(i);
            } else {
                topo_order.push(i);
            }
        }
        let mut head = 0usize;
        while head < topo_order.len() {
            let u = topo_order[head];
            head += 1;
            let next_d = depth[u] + 1;
            for &c in &children[u] {
                depth[c] = next_d;
                topo_order.push(c);
            }
        }
        if topo_order.len() < n {
            let mut seen = vec![false; n];
            for &u in &topo_order {
                seen[u] = true;
            }
            for i in 0..n {
                if !seen[i] {
                    topo_order.push(i);
                }
            }
        }

        let mut desc_masks = vec![0u128; n];
        let desc_overflow = if n <= 128 {
            for &u in topo_order.iter().rev() {
                if let Some(pi) = parent_indices[u] {
                    desc_masks[pi] |= (1u128 << u) | desc_masks[u];
                }
            }
            None
        } else {
            let mut lists: Vec<Vec<usize>> = vec![Vec::new(); n];
            for &u in topo_order.iter().rev() {
                if let Some(pi) = parent_indices[u] {
                    lists[pi].push(u);
                    let child_desc = lists[u].clone();
                    lists[pi].extend(child_desc);
                }
            }
            Some(lists)
        };

        (
            Self {
                parent_indices,
                topo_order,
                depth,
                desc_masks,
                desc_overflow,
            },
            idx_map,
        )
    }

    #[inline]
    pub(crate) fn propagate_delta(&self, bone: usize, delta: Mat4, world_pose: &mut [Mat4]) {
        if let Some(ref lists) = self.desc_overflow {
            for &ci in &lists[bone] {
                world_pose[ci] = delta.mul(world_pose[ci]);
            }
        } else {
            let mut mask = self.desc_masks[bone];
            while mask != 0 {
                let ci = mask.trailing_zeros() as usize;
                world_pose[ci] = delta.mul(world_pose[ci]);
                mask &= mask - 1;
            }
        }
    }

    #[inline]
    pub(crate) fn propagate_two_bone_deltas(
        &self,
        gp_idx: usize,
        mid_idx: usize,
        gp_delta: Mat4,
        mid_delta: Mat4,
        world_pose: &mut [Mat4],
    ) {
        if let Some(ref lists) = self.desc_overflow {
            let n = world_pose.len();
            let mut is_mid_desc = vec![false; n];
            for &ci in &lists[mid_idx] {
                is_mid_desc[ci] = true;
                world_pose[ci] = mid_delta.mul(world_pose[ci]);
            }
            for &ci in &lists[gp_idx] {
                if ci != mid_idx && !is_mid_desc[ci] {
                    world_pose[ci] = gp_delta.mul(world_pose[ci]);
                }
            }
        } else {
            let mid_mask = self.desc_masks[mid_idx];
            let gp_only_mask = self.desc_masks[gp_idx] & !mid_mask & !(1u128 << mid_idx);
            let mut m = mid_mask;
            while m != 0 {
                let ci = m.trailing_zeros() as usize;
                world_pose[ci] = mid_delta.mul(world_pose[ci]);
                m &= m - 1;
            }
            let mut g = gp_only_mask;
            while g != 0 {
                let ci = g.trailing_zeros() as usize;
                world_pose[ci] = gp_delta.mul(world_pose[ci]);
                g &= g - 1;
            }
        }
    }
}

pub(crate) struct BoneTrackCache<'a> {
    tracks: Vec<(Option<&'a AnimTrack>, Option<&'a AnimTrack>, Option<&'a AnimTrack>)>,
    fk_frames: Vec<(i32, Vec<Mat4>)>,
}

impl<'a> BoneTrackCache<'a> {
    pub(crate) fn new(rig: &RigDef, clip: Option<&'a AnimClip>) -> Self {
        let tracks = if let Some(c) = clip {
            rig.bones
                .iter()
                .map(|b| {
                    (
                        c.find_bone_track(&rig.id, &b.name, "rot"),
                        c.find_bone_track(&rig.id, &b.name, "pos"),
                        c.find_bone_track(&rig.id, &b.name, "scale"),
                    )
                })
                .collect()
        } else {
            Vec::new()
        };
        Self {
            tracks,
            fk_frames: Vec::with_capacity(8),
        }
    }

    pub(crate) fn get_or_eval_fk(&mut self, rig: &RigDef, topo: &RigTopo, clip: Option<&AnimClip>, t: f32) -> &[Mat4] {
        let key = (t * 10000.0).round() as i32;
        if let Some(pos) = self.fk_frames.iter().position(|(k, _)| *k == key) {
            return &self.fk_frames[pos].1;
        }
        let pose = rig.compute_fk_topo(topo, &self.tracks, clip, t);
        self.fk_frames.push((key, pose));
        &self.fk_frames.last().unwrap().1
    }
}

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_ref: Option<String>, // optional dynamic target: objId | socketId | rig:bone
    #[serde(default)]
    pub target_offset: [f32; 3],  // local offset applied on top of target_ref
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
    pub bone_heads: Vec<[f32; 3]>,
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

    pub(crate) fn compute_fk_topo(
        &self,
        topo: &RigTopo,
        track_refs: &[(Option<&AnimTrack>, Option<&AnimTrack>, Option<&AnimTrack>)],
        clip: Option<&AnimClip>,
        t: f32,
    ) -> Vec<Mat4> {
        let n = self.bones.len();
        let mut world_pose = vec![Mat4::identity(); n];
        let rt = clip.map(|c| c.remap_time(t)).unwrap_or(t);
        let has_tracks = !track_refs.is_empty();
        let has_ext = clip.map(|c| c.has_scalar_or_delta_tracks()).unwrap_or(false);

        for &i in &topo.topo_order {
            let parent_idx = topo.parent_indices[i];
            let b = &self.bones[i];
            let base_q = euler_deg_to_quat(b.rot);
            let (rot_q, anim_pos, anim_scl) = if has_ext {
                let (aq, p, s) = clip.unwrap().sample_bone_channels(&self.id, &b.name, t);
                (quat_mul(base_q, aq), p, s)
            } else if has_tracks {
                let (tr_rot, tr_pos, tr_scl) = track_refs[i];
                let q = tr_rot.map(|tr| quat_mul(base_q, tr.sample_quat(rt))).unwrap_or(base_q);
                let p = tr_pos.map(|tr| tr.sample(rt)).unwrap_or([0.0; 3]);
                let s = tr_scl.map(|tr| tr.sample(rt)).unwrap_or([1.0, 1.0, 1.0]);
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
        self.compute_pose_matrices_ex(clip, t, resolved_look_targets, &HashMap::new())
    }

    pub fn compute_pose_matrices_ex(
        &self,
        clip: Option<&AnimClip>,
        t: f32,
        resolved_look_targets: &HashMap<String, Vec3>,
        resolved_ik_targets: &HashMap<String, Vec3>,
    ) -> (Vec<Mat4>, Vec<Mat4>, Vec<Mat4>) {
        let n = self.bones.len();
        let (topo, idx_map) = RigTopo::build(self);

        let inv_bind: Vec<Mat4> = self
            .bones
            .iter()
            .map(|b| Mat4::from_translation([-b.head[0], -b.head[1], -b.head[2]]))
            .collect();

        let mut fk_cache = BoneTrackCache::new(self, clip);
        let mut world_pose = fk_cache.get_or_eval_fk(self, &topo, clip, t).to_vec();

        // 1. Live Look-At Constraints
        for la in &self.look_ats {
            if let Some(bi) = idx_map.get(la.bone.as_str()).copied() {
                if let Some(&tgt) = resolved_look_targets.get(&la.target) {
                    apply_world_look_at(&topo, &mut world_pose, bi, tgt, la.weight, la.max_deg);
                }
            }
        }

        // 2. Live Timeline 2-Bone IK, Multi-Bone FABRIK & Foot-Pin Constraints (supports live object/socket tracking + animated weight!)
        for ik in &self.ik_chains {
            let ik_key = format!("{}:ik:{}", self.id, ik.id);
            let anim_tgt = resolved_ik_targets
                .get(&ik.id)
                .map(|v| v.to_arr())
                .or_else(|| clip.and_then(|c| c.sample_target(&ik_key, "pos", t)));
            let anim_w = clip.and_then(|c| c.sample_target(&ik_key, "weight", t)).map(|v| v[0].clamp(0.0, 1.0));
            apply_ik_constraint(self, &topo, &mut fk_cache, &mut world_pose, ik, anim_tgt, anim_w, clip, t);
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
            let pose_prev1 = fk_cache.get_or_eval_fk(self, &topo, clip, t1).to_vec();
            let pose_prev2 = fk_cache.get_or_eval_fk(self, &topo, clip, t2).to_vec();

            // Sort springs by precomputed hierarchy depth (parent before child) so chains cascade naturally
            let mut ordered: Vec<(usize, &SpringBoneDef)> = self
                .springs
                .iter()
                .filter_map(|sp| idx_map.get(sp.bone.as_str()).copied().map(|bi| (bi, sp)))
                .collect();
            ordered.sort_by_key(|&(bi, _)| topo.depth[bi]);

            let mut inherited_drag = vec![Vec3::ZERO; n];
            for (bi, sp) in ordered {
                let p_now = world_pose[bi].transform_point(Vec3::ZERO);
                let p_1 = pose_prev1[bi].transform_point(Vec3::ZERO);
                let p_2 = pose_prev2[bi].transform_point(Vec3::ZERO);
                let has_vel = is_loop || t > 1e-4;
                let vel = if has_vel { (p_now - p_1) / dt1 } else { Vec3::ZERO };
                let prev_vel = if is_loop || t1 > 1e-4 { (p_1 - p_2) / dt2 } else { vel };
                let acc = if has_vel { (vel - prev_vel) / dt1 } else { Vec3::ZERO };
                let par_drag = topo.parent_indices[bi].map(|pi| inherited_drag[pi] * 0.55).unwrap_or(Vec3::ZERO);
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
                    let bi_scale = mat4_extract_scale(world_pose[bi]);
                    let old_inv = world_pose[bi].inverse();
                    world_pose[bi] = mat4_from_tqs(p_now.to_arr(), new_q, bi_scale);
                    let delta = world_pose[bi].mul(old_inv);
                    topo.propagate_delta(bi, delta, &mut world_pose);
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
    let bone_heads: Vec<[f32; 3]> = rig.bones.iter().map(|b| b.head).collect();
    if rig.bones.is_empty() {
        return SkinWeights { joints, weights, bone_heads };
    }
    // Rigid single-bone override (`weight <objId> <boneName>`)
    if let Some(oid) = obj_id {
        if let Some(bname) = rig.weight_overrides.get(oid) {
            if let Some(bi) = rig.bone_index(bname) {
                for vi in 0..vcount {
                    joints[vi] = [bi as u16, 0, 0, 0];
                    weights[vi] = [1.0, 0.0, 0.0, 0.0];
                }
                return SkinWeights { joints, weights, bone_heads };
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

    SkinWeights { joints, weights, bone_heads }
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
    let mut positions = vec![[0.0f32; 3]; vcount];
    let mut normals = vec![[0.0f32; 3]; vcount];

    let skin_range = |start: usize, end: usize, pos_out: &mut [[f32; 3]], nrm_out: &mut [[f32; 3]]| {
        for (li, i) in (start..end).enumerate() {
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
            pos_out[li] = p_acc.to_arr();
            nrm_out[li] = n_acc.norm().to_arr();
        }
    };

    if vcount > 2048 {
        let pos_ptr = SyncMutPtr(positions.as_mut_ptr());
        let nrm_ptr = SyncMutPtr(normals.as_mut_ptr());
        crate::pool::parallel_chunks(vcount, 1024, |start, end| {
            let (ps, ns) = unsafe {
                (pos_ptr.slice_mut(start, end - start), nrm_ptr.slice_mut(start, end - start))
            };
            skin_range(start, end, ps, ns);
        });
    } else {
        skin_range(0, vcount, &mut positions, &mut normals);
    }

    Mesh {
        positions,
        normals,
        uvs: mesh.uvs.clone(),
        indices: mesh.indices.clone(),
        colors: mesh.colors.clone(),
    }
}

/// Dual-Quaternion Skinning (DQS) with pivot-centered scale preservation: eliminates candy-wrapper joint collapse
/// while keeping bone squash & stretch (`BoneDef.scale` / `scale` tracks) scaled accurately around `b.head`!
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

    // Extract per-bone scale factors and reconstruct true rigid skinning transforms around each bone's rest pivot `b.head`
    let mut bone_dqs: Vec<DualQuat> = Vec::with_capacity(skin_mats.len());
    let mut bone_scales: Vec<[f32; 3]> = Vec::with_capacity(skin_mats.len());
    let mut bone_pivots: Vec<Vec3> = Vec::with_capacity(skin_mats.len());
    let mut has_non_unit_scale = false;
    for (bi, &sm) in skin_mats.iter().enumerate() {
        let piv = sw.bone_heads.get(bi).map(|&h| Vec3::from_arr(h)).unwrap_or(Vec3::ZERO);
        bone_pivots.push(piv);
        let [sx, sy, sz] = mat4_extract_scale(sm);
        if (sx - 1.0).abs() > 1e-3 || (sy - 1.0).abs() > 1e-3 || (sz - 1.0).abs() > 1e-3 {
            has_non_unit_scale = true;
            let mut rigid = sm;
            rigid.m[0] /= sx; rigid.m[1] /= sx; rigid.m[2] /= sx;
            rigid.m[4] /= sy; rigid.m[5] /= sy; rigid.m[6] /= sy;
            rigid.m[8] /= sz; rigid.m[9] /= sz; rigid.m[10] /= sz;
            // True unscaled rigid skinning matrix: T(p_world) * R * T(-piv)
            let p_world = sm.transform_point(piv);
            let r_piv_x = rigid.m[0] * piv.x + rigid.m[4] * piv.y + rigid.m[8] * piv.z;
            let r_piv_y = rigid.m[1] * piv.x + rigid.m[5] * piv.y + rigid.m[9] * piv.z;
            let r_piv_z = rigid.m[2] * piv.x + rigid.m[6] * piv.y + rigid.m[10] * piv.z;
            rigid.m[12] = p_world.x - r_piv_x;
            rigid.m[13] = p_world.y - r_piv_y;
            rigid.m[14] = p_world.z - r_piv_z;
            bone_dqs.push(DualQuat::from_rigid_mat4(rigid));
        } else {
            bone_dqs.push(DualQuat::from_rigid_mat4(sm));
        }
        bone_scales.push([sx, sy, sz]);
    }
    let obj_nm = obj_world.normal_matrix();
    let max_bone = bone_dqs.len() - 1;
    let vcount = mesh.positions.len();
    let mut positions = vec![[0.0f32; 3]; vcount];
    let mut normals = vec![[0.0f32; 3]; vcount];

    let skin_range = |start: usize, end: usize, pos_out: &mut [[f32; 3]], nrm_out: &mut [[f32; 3]]| {
        for (li, i) in (start..end).enumerate() {
            let mut wp_rest = obj_world.transform_point(Vec3::from_arr(mesh.positions[i]));
            let mut wn_rest = Mat4::transform_normal_with(&obj_nm, Vec3::from_arr(mesh.normals[i]));
            let js = sw.joints[i];
            let ws = sw.weights[i];

            if has_non_unit_scale {
                let mut p_scaled = Vec3::ZERO;
                let mut n_scaled = Vec3::ZERO;
                let mut w_tot = 0.0f32;
                for k in 0..4 {
                    let w = ws[k];
                    if w <= 1e-5 { continue; }
                    let bi = (js[k] as usize).min(max_bone);
                    let bs = bone_scales[bi];
                    let piv = bone_pivots[bi];
                    let rel = wp_rest - piv;
                    p_scaled = p_scaled
                        + Vec3::new(
                            piv.x + rel.x * bs[0],
                            piv.y + rel.y * bs[1],
                            piv.z + rel.z * bs[2],
                        ) * w;
                    n_scaled = n_scaled
                        + Vec3::new(wn_rest.x / bs[0], wn_rest.y / bs[1], wn_rest.z / bs[2]) * w;
                    w_tot += w;
                }
                if w_tot > 1e-5 {
                    wp_rest = p_scaled / w_tot;
                    wn_rest = n_scaled.norm();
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
            pos_out[li] = p.to_arr();
            nrm_out[li] = n.to_arr();
        }
    };

    if vcount > 2048 {
        let pos_ptr = SyncMutPtr(positions.as_mut_ptr());
        let nrm_ptr = SyncMutPtr(normals.as_mut_ptr());
        crate::pool::parallel_chunks(vcount, 1024, |start, end| {
            let (ps, ns) = unsafe {
                (pos_ptr.slice_mut(start, end - start), nrm_ptr.slice_mut(start, end - start))
            };
            skin_range(start, end, ps, ns);
        });
    } else {
        skin_range(0, vcount, &mut positions, &mut normals);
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
