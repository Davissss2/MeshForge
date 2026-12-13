use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::anim::AnimClip;
use crate::math::{euler_deg_to_quat, mat4_from_tqs, quat_mul, quat_to_euler_deg, Mat4, Vec3};
use crate::mesh::{apply_modifiers, compute_morph_deltas, create_primitive, displace_vfx_mesh_at_time, make_vfx_ribbon, Mesh};
use crate::particles::EmitterDef;
use crate::rig::{
    apply_skinning_world, compute_auto_skin_weights_for, compute_voxel_heat_skin_weights, RigDef,
    SkinWeights,
};
use super::{LightDef, MaterialDef, MeshCacheKey, SceneEngine, SceneObject};

fn sample_prefixed_target(clip: &AnimClip, prefix: &str, id: &str, prop: &str, t: f32) -> Option<[f32; 3]> {
    let tr = clip.tracks.iter().find(|tr| {
        tr.prop == prop
            && tr.target.strip_prefix(prefix).map(|rest| rest == id).unwrap_or(false)
    })?;
    Some(tr.sample(clip.remap_time(t)))
}

fn sample_prefixed_prop(clip: &AnimClip, target: &str, prop_prefix: &str, name: &str, t: f32) -> Option<[f32; 3]> {
    let tr = clip.tracks.iter().find(|tr| {
        tr.target == target
            && tr.prop.strip_prefix(prop_prefix).map(|rest| rest == name).unwrap_or(false)
    })?;
    Some(tr.sample(clip.remap_time(t)))
}

impl SceneEngine {

    pub fn active_clip(&self) -> Option<&AnimClip> {
        self.state.clips.get(&self.state.timeline.active_clip)
    }

    /// Non-destructively evaluate active `nla_strips` at time `t` into an ephemeral `AnimClip`.
    /// Returns `None` when `nla_strips` is empty (zero overhead for non-NLA scenes).
    pub(crate) fn synthesize_nla_clip_at(&self, t: f32, need_spring_history: bool) -> Option<AnimClip> {
        if self.state.nla_strips.is_empty() {
            return None;
        }
        let mut clips: Vec<AnimClip> = Vec::new();
        let mut seen_clips: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for st in &self.state.nla_strips {
            if seen_clips.insert(st.clip.as_str()) {
                if let Some(c) = self.state.clips.get(&st.clip) {
                    clips.push(c.clone());
                }
            }
        }
        let mut channels: Vec<(String, String)> = Vec::new();
        let mut seen_ch: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
        for c in &clips {
            for tr in &c.tracks {
                let key = (tr.target.clone(), tr.prop.clone());
                if seen_ch.insert(key.clone()) {
                    channels.push(key);
                }
            }
        }
        let sample_times: Vec<f32> = if need_spring_history {
            let mut ts = vec![(t - 0.11).max(0.0), (t - 0.055).max(0.0), t.max(0.0)];
            ts.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
            ts
        } else {
            vec![t.max(0.0)]
        };
        let dur = self
            .state
            .nla_strips
            .iter()
            .map(|s| s.end)
            .fold(self.state.timeline.duration, f32::max)
            .max(t + 0.1);
        let mut out = AnimClip::new("__nla__", dur);
        for (target, prop) in channels {
            let default_val = if prop == "scale" {
                [1.0, 1.0, 1.0]
            } else if target == "cam" {
                match prop.as_str() {
                    "pos" => self.state.camera.pos,
                    "target" => self.state.camera.target,
                    "fov" => [self.state.camera.fov, 0.0, 0.0],
                    "roll" => [self.state.camera.roll, 0.0, 0.0],
                    _ => [0.0; 3],
                }
            } else if let Some(obj) = self.state.objects.iter().find(|o| o.id == target) {
                match prop.as_str() {
                    "pos" => obj.pos,
                    "rot" => obj.rot,
                    "scale" => obj.scale,
                    _ => [0.0; 3],
                }
            } else {
                [0.0; 3]
            };
            for &st in &sample_times {
                if let Some(v) = crate::anim::nla::sample_nla_channel(
                    &self.state.nla_strips,
                    &clips,
                    &target,
                    &prop,
                    st,
                    default_val,
                ) {
                    out.set_key(&target, &prop, st, v, "linear");
                }
            }
        }
        Some(out)
    }

    pub fn resolved_camera_at(&self, t: f32) -> (Vec3, Vec3, f32) {
        let (eye, tgt, fov, _) = self.resolved_camera_full_at(t);
        (eye, tgt, fov)
    }

    /// Resolve camera `(pos, target, fov, roll_deg)` at time `t`, including keyframed tracks,
    /// `camera.shake`, AND live `cam_shake` AnimClip events!
    pub fn resolved_camera_full_at(&self, t: f32) -> (Vec3, Vec3, f32, f32) {
        let nla_clip = self.synthesize_nla_clip_at(t, false);
        let clip = nla_clip.as_ref().or_else(|| self.active_clip());
        let mut pos = clip.and_then(|c| c.sample_target("cam", "pos", t)).unwrap_or(self.state.camera.pos);
        let mut tgt = clip.and_then(|c| c.sample_target("cam", "target", t)).unwrap_or(self.state.camera.target);
        let fov = clip
            .and_then(|c| c.sample_target("cam", "fov", t))
            .map(|v| v[0].clamp(15.0, 110.0))
            .unwrap_or(self.state.camera.fov);
        let roll = clip
            .and_then(|c| c.sample_target("cam", "roll", t))
            .map(|v| v[0].clamp(-180.0, 180.0))
            .unwrap_or(self.state.camera.roll);

        let mut apply_shake = |start: f32, dur: f32, amp: f32, freq: f32| {
            if t >= start && t <= start + dur && amp > 1e-4 {
                let u = ((t - start) / dur.max(0.01)).clamp(0.0, 1.0);
                let env = (1.0 - u) * (1.0 - u);
                let w = (t - start) * freq;
                let dx = (w * 1.13).sin() * 0.7 + (w * 2.31 + 1.2).cos() * 0.3;
                let dy = (w * 1.47 + 0.7).cos() * 0.7 + (w * 2.89).sin() * 0.3;
                let dz = (w * 0.91 + 2.1).sin() * 0.5;
                let off = [dx * amp * env, dy * amp * env, dz * amp * env * 0.5];
                for i in 0..3 {
                    pos[i] += off[i];
                    tgt[i] += off[i] * 0.72;
                }
            }
        };

        if let Some(ref sh) = self.state.camera.shake {
            apply_shake(sh.start, sh.dur, sh.amp, sh.freq);
        }
        if let Some(c) = clip {
            for ev in &c.events {
                if ev.name.eq_ignore_ascii_case("cam_shake") {
                    let nums: Vec<f32> = ev.arg.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                    let amp = nums.first().copied().unwrap_or(0.14).clamp(0.0, 1.5);
                    let dur = nums.get(1).copied().unwrap_or(0.35).clamp(0.05, 5.0);
                    let freq = nums.get(2).copied().unwrap_or(28.0).clamp(4.0, 90.0);
                    apply_shake(ev.time, dur, amp, freq);
                }
            }
        }
        (Vec3::from_arr(pos), Vec3::from_arr(tgt), fov, roll)
    }

    /// Resolve animated material properties (`key mat:<id> emissive|opacity|color`) + live `mat_pulse` events!
    pub fn resolved_material_at(&self, mat: &MaterialDef, t: f32) -> (Option<[f32; 3]>, f32, f32) {
        let mut color_override: Option<[f32; 3]> = None;
        let mut em_int = mat.emissive_intensity;
        let mut opacity = mat.opacity;
        let nla_clip = self.synthesize_nla_clip_at(t, false);
        if let Some(c) = nla_clip.as_ref().or_else(|| self.active_clip()) {
            if let Some(v) = sample_prefixed_target(c, "mat:", &mat.id, "emissive", t)
                .or_else(|| sample_prefixed_target(c, "mat:", &mat.id, "intensity", t))
            {
                em_int = v[0].max(0.0);
            }
            if let Some(v) = sample_prefixed_target(c, "mat:", &mat.id, "opacity", t) {
                opacity = v[0].clamp(0.0, 1.0);
            }
            if let Some(v) = sample_prefixed_target(c, "mat:", &mat.id, "color", t) {
                color_override = Some([v[0].clamp(0.0, 1.0), v[1].clamp(0.0, 1.0), v[2].clamp(0.0, 1.0)]);
            }
            for ev in &c.events {
                if ev.name.eq_ignore_ascii_case("mat_pulse") {
                    let parts: Vec<&str> = ev.arg.split(',').map(|s| s.trim()).collect();
                    if parts.first().copied().unwrap_or("") == mat.id {
                        let boost = parts.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(2.5);
                        let dur = parts.get(2).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.4).max(0.05);
                        if t >= ev.time && t <= ev.time + dur {
                            let u = (t - ev.time) / dur;
                            let env = (1.0 - u) * (1.0 - u);
                            em_int += boost * env;
                        }
                    }
                }
            }
        }
        (color_override, em_int, opacity)
    }

    /// Resolve animated `(color_override, emissive_intensity, opacity)` for a specific object at time `t`.
    /// Checks object-level tracks (`key <obj> opacity|emissive|color`) first, then falls back to `mat:<mat.id>`.
    pub fn resolved_object_mat_at(&self, obj: &SceneObject, mat: &MaterialDef, t: f32) -> (Option<[f32; 3]>, f32, f32) {
        let (mut col_ov, mut em_i, mut op) = self.resolved_material_at(mat, t);
        let nla_clip = self.synthesize_nla_clip_at(t, false);
        if let Some(clip) = nla_clip.as_ref().or_else(|| self.active_clip()) {
            if let Some(v) = clip.sample_target(&obj.id, "emissive", t).or_else(|| clip.sample_target(&obj.id, "intensity", t)) {
                em_i = v[0].max(0.0);
            }
            if let Some(v) = clip.sample_target(&obj.id, "opacity", t) {
                op = v[0].clamp(0.0, 1.0);
            }
            if let Some(v) = clip.sample_target(&obj.id, "color", t) {
                col_ov = Some([v[0].clamp(0.0, 1.0), v[1].clamp(0.0, 1.0), v[2].clamp(0.0, 1.0)]);
            }
        }
        (col_ov, em_i, op)
    }

    /// Resolve animated `clip_u` (`[u0, u1]`) for a material or object at time `t` (`key mat:<id> clip_u|reveal|wipe`).
    pub fn resolved_clip_u_at(&self, obj_id: Option<&str>, mat: &MaterialDef, t: f32) -> [f32; 2] {
        let mut cu = mat.clip_u;
        let nla_clip = self.synthesize_nla_clip_at(t, false);
        if let Some(clip) = nla_clip.as_ref().or_else(|| self.active_clip()) {
            if let Some(v) = sample_prefixed_target(clip, "mat:", &mat.id, "clip_u", t) {
                cu = [v[0].clamp(0.0, 1.0), v[1].clamp(0.0, 1.0)];
            }
            if let Some(oid) = obj_id {
                if let Some(v) = clip.sample_target(oid, "clip_u", t) {
                    cu = [v[0].clamp(0.0, 1.0), v[1].clamp(0.0, 1.0)];
                }
            }
        }
        cu
    }

    /// Returns true if an object's animated opacity (via `key <obj> opacity` or `key mat:<m> opacity`) is `<= 0.01` at `t`.
    pub fn is_object_hidden_by_opacity_at(&self, obj: &SceneObject, t: f32) -> bool {
        let nla_clip = self.synthesize_nla_clip_at(t, false);
        let Some(clip) = nla_clip.as_ref().or_else(|| self.active_clip()) else { return false; };
        if let Some(v) = clip.sample_target(&obj.id, "opacity", t) {
            return v[0] <= 0.01;
        }
        if let Some(v) = sample_prefixed_target(clip, "mat:", &obj.material, "opacity", t) {
            return v[0] <= 0.01;
        }
        false
    }

    /// Resolve animated light properties (`key light:<id> pos|intensity|color`).
    pub fn resolved_light_at(&self, l: &LightDef, t: f32) -> ([f32; 3], Option<[f32; 3]>, f32) {
        let mut pos = l.pos;
        let mut col_ov: Option<[f32; 3]> = None;
        let mut inten = l.intensity;
        let nla_clip = self.synthesize_nla_clip_at(t, false);
        if let Some(c) = nla_clip.as_ref().or_else(|| self.active_clip()) {
            if let Some(v) = sample_prefixed_target(c, "light:", &l.id, "pos", t) { pos = v; }
            if let Some(v) = sample_prefixed_target(c, "light:", &l.id, "intensity", t) { inten = v[0].max(0.0); }
            if let Some(v) = sample_prefixed_target(c, "light:", &l.id, "color", t) {
                col_ov = Some([v[0].clamp(0.0, 1.0), v[1].clamp(0.0, 1.0), v[2].clamp(0.0, 1.0)]);
            }
        }
        (pos, col_ov, inten)
    }

    /// Resolve emitter simulation time, honoring `key <emId> vis|opacity` gating and `spawn_vfx` clip events.
    pub fn resolved_emitter_time_at(&self, em: &EmitterDef, t: f32) -> Option<f32> {
        if let Some(c) = self.active_clip() {
            if let Some(op) = c.sample_target(&em.id, "opacity", t) {
                if op[0] <= 0.01 {
                    return None;
                }
            }
            let mut matched_any = false;
            let mut best_local: Option<f32> = None;
            for ev in &c.events {
                if ev.name.eq_ignore_ascii_case("spawn_vfx") && ev.arg == em.id {
                    matched_any = true;
                    if t >= ev.time {
                        let lt = t - ev.time;
                        if lt <= em.lifetime + 0.15 {
                            best_local = Some(lt);
                        }
                    }
                }
            }
            if matched_any {
                return best_local;
            }
        }
        Some(t)
    }

    /// Resolve world position of an object ID, socket ID, or `"rigId:boneName"` at time `t` using a per-frame rig pose cache.
    fn resolve_anchor_world_pos_cached<'a>(
        &'a self,
        target_ref: &str,
        t: f32,
        clip: Option<&AnimClip>,
        obj_map: &HashMap<&'a str, &'a SceneObject>,
        pose_cache: &mut HashMap<(&'a str, u32), Vec<Mat4>>,
    ) -> Option<Vec3> {
        let t_ms = (t.max(0.0) * 1000.0).round() as u32;
        if let Some((rid, bname)) = target_ref.split_once(':') {
            if let Some((rig_key, rig)) = self.state.rigs.get_key_value(rid) {
                if let Some(bi) = rig.bone_index(bname) {
                    let poses = pose_cache.entry((rig_key.as_str(), t_ms)).or_insert_with(|| {
                        rig.compute_pose_matrices(clip, t).0
                    });
                    return poses.get(bi).map(|m| m.transform_point(Vec3::ZERO));
                }
            }
        }
        if let Some(sk) = self.state.sockets.iter().find(|s| s.id == target_ref) {
            let local = Vec3::from_arr(sk.pos);
            if let Some(ref par) = sk.parent {
                if let Some(p) = self.resolve_anchor_world_pos_cached(par, t, clip, obj_map, pose_cache) {
                    return Some(p + local);
                }
            }
            return Some(local);
        }
        if obj_map.contains_key(target_ref) {
            // Check if the object chain attaches to a rig bone and reuse cached pose if available
            let mut single_rig: HashMap<&str, Vec<Mat4>> = HashMap::new();
            let mut root_attach: Option<&str> = None;
            let mut cur = Some(target_ref);
            let mut guard = 0;
            while let Some(id) = cur {
                if guard > 16 { break; }
                guard += 1;
                if let Some(o) = obj_map.get(id) {
                    if o.parent.is_none() {
                        root_attach = o.rig_attach.as_deref();
                    }
                    cur = o.parent.as_deref();
                } else {
                    break;
                }
            }
            if let Some(att) = root_attach {
                if let Some((rid, _)) = att.split_once(':') {
                    if let Some((rig_key, rig)) = self.state.rigs.get_key_value(rid) {
                        let poses = pose_cache.entry((rig_key.as_str(), t_ms)).or_insert_with(|| {
                            rig.compute_pose_matrices(clip, t).0
                        });
                        single_rig.insert(rig_key.as_str(), poses.clone());
                    }
                }
            }
            let wm = self.world_matrix_with_map(
                target_ref,
                t,
                clip,
                obj_map,
                if single_rig.is_empty() { None } else { Some(&single_rig) },
            );
            return Some(wm.transform_point(Vec3::ZERO));
        }
        None
    }

    /// Resolve world position of an object ID, socket ID, or `"rigId:boneName"` at time `t`.
    pub fn resolve_anchor_world_pos_at(&self, target_ref: &str, t: f32) -> Option<Vec3> {
        let has_springs = self.state.rigs.values().any(|r| !r.springs.is_empty());
        let nla_clip = self.synthesize_nla_clip_at(t, has_springs);
        let clip = nla_clip.as_ref().or_else(|| self.active_clip());
        if let Some((rid, bname)) = target_ref.split_once(':') {
            if let Some(rig) = self.state.rigs.get(rid) {
                if let Some(bi) = rig.bone_index(bname) {
                    let (world_pose, _, _) = rig.compute_pose_matrices(clip, t);
                    return Some(world_pose[bi].transform_point(Vec3::ZERO));
                }
            }
        }
        if let Some(sk) = self.state.sockets.iter().find(|s| s.id == target_ref) {
            let local = Vec3::from_arr(sk.pos);
            if let Some(ref par) = sk.parent {
                if let Some(p) = self.resolve_anchor_world_pos_at(par, t) {
                    return Some(p + local);
                }
            }
            return Some(local);
        }
        if self.state.objects.iter().any(|o| o.id == target_ref) {
            let obj_map: HashMap<&str, &SceneObject> = self.state.objects.iter().map(|o| (o.id.as_str(), o)).collect();
            let (rig_poses, _) = if self.state.rigs.is_empty() {
                (HashMap::new(), HashMap::new())
            } else {
                self.solve_all_rigs_at(t, clip, &obj_map)
            };
            let wm = self.world_matrix_with_map(
                target_ref,
                t,
                clip,
                &obj_map,
                if rig_poses.is_empty() { None } else { Some(&rig_poses) },
            );
            return Some(wm.transform_point(Vec3::ZERO));
        }
        None
    }

    pub fn find_rig_for_obj(&self, obj_id: &str) -> Option<&RigDef> {
        self.state.rigs.values().find(|r| r.bindings.iter().any(|b| b == obj_id))
    }

    pub fn world_matrix(&self, obj_id: &str) -> Mat4 {
        self.world_matrix_at(obj_id, self.state.timeline.time)
    }

    pub fn world_matrix_at(&self, obj_id: &str, t: f32) -> Mat4 {
        let nla_clip = self.synthesize_nla_clip_at(t, false);
        let clip = nla_clip.as_ref().or_else(|| self.active_clip());
        let map: HashMap<&str, &SceneObject> = self.state.objects.iter().map(|o| (o.id.as_str(), o)).collect();
        self.world_matrix_with_map(obj_id, t, clip, &map, None)
    }

    fn world_matrix_with_map(
        &self,
        obj_id: &str,
        t: f32,
        clip: Option<&AnimClip>,
        map: &HashMap<&str, &SceneObject>,
        rig_world_poses: Option<&HashMap<&str, Vec<Mat4>>>,
    ) -> Mat4 {
        let mut chain = Vec::with_capacity(4);
        let mut curr = Some(obj_id);
        let mut guard = 0;
        while let Some(id) = curr {
            if guard > 16 { break; }
            guard += 1;
            if let Some(o) = map.get(id) {
                chain.push(*o);
                curr = o.parent.as_deref();
            } else {
                break;
            }
        }
        let mut mat = Mat4::identity();
        if let Some(sw) = self
            .state
            .space_switches
            .iter()
            .filter(|s| s.obj_id == obj_id && s.time <= t + 1e-5)
            .max_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal))
        {
            if let Some(o) = map.get(obj_id) {
                let pmat = if sw.parent == "world" || sw.parent == "none" {
                    Mat4::identity()
                } else if let Some((rid, bname)) = sw.parent.split_once(':') {
                    self.state
                        .rigs
                        .get(rid)
                        .and_then(|rig| {
                            rig.bone_index(bname).map(|bi| {
                                rig_world_poses
                                    .and_then(|m| m.get(rid))
                                    .and_then(|poses| poses.get(bi).copied())
                                    .unwrap_or_else(|| rig.compute_pose_matrices(clip, t).0[bi])
                            })
                        })
                        .unwrap_or_else(Mat4::identity)
                } else if sw.parent != obj_id && map.contains_key(sw.parent.as_str()) {
                    self.world_matrix_with_map(&sw.parent, t, clip, map, rig_world_poses)
                } else {
                    Mat4::identity()
                };
                let has_post_pos = clip
                    .map(|c| {
                        c.tracks.iter().any(|tr| {
                            tr.target == o.id
                                && tr.prop == "pos"
                                && tr.keys.iter().any(|k| k.time >= sw.time - 1e-4)
                        })
                    })
                    .unwrap_or(false);
                let has_post_rot = clip
                    .map(|c| {
                        c.tracks.iter().any(|tr| {
                            tr.target == o.id
                                && tr.prop == "rot"
                                && tr.keys.iter().any(|k| k.time >= sw.time - 1e-4)
                        })
                    })
                    .unwrap_or(false);
                let pos = if has_post_pos {
                    clip.and_then(|c| c.sample_target(&o.id, "pos", t))
                        .unwrap_or(sw.offset_pos)
                } else {
                    sw.offset_pos
                };
                let rot_q = if has_post_rot {
                    clip.and_then(|c| c.sample_target_quat(&o.id, "rot", t))
                        .unwrap_or_else(|| euler_deg_to_quat(sw.offset_rot))
                } else {
                    euler_deg_to_quat(sw.offset_rot)
                };
                let scl = clip
                    .and_then(|c| c.sample_target(&o.id, "scale", t))
                    .unwrap_or(o.scale);
                return pmat.mul(mat4_from_tqs(pos, rot_q, scl));
            }
        }
        if let Some(root_obj) = chain.last() {
            if let Some(ref attach) = root_obj.rig_attach {
                if let Some((rid, bname)) = attach.split_once(':') {
                    if let Some(rig) = self.state.rigs.get(rid) {
                        if let Some(bi) = rig.bone_index(bname) {
                            if let Some(poses) = rig_world_poses.and_then(|m| m.get(rid)) {
                                if let Some(&bm) = poses.get(bi) {
                                    mat = bm;
                                }
                            } else {
                                let (world_pose, _, _) = rig.compute_pose_matrices(clip, t);
                                mat = world_pose[bi];
                            }
                        }
                    }
                }
            } else if let Some(ref pname) = root_obj.parent {
                // Support attaching objects to a SocketDef by socket ID (which itself may be attached to a rig bone!)
                if !map.contains_key(pname.as_str()) {
                    if let Some(sk) = self.state.sockets.iter().find(|s| s.id == *pname) {
                        let base_mat = if let Some(ref spar) = sk.parent {
                            if let Some((rid, bname)) = spar.split_once(':') {
                                self.state.rigs.get(rid).and_then(|rig| {
                                    rig.bone_index(bname).map(|bi| {
                                        rig_world_poses
                                            .and_then(|m| m.get(rid))
                                            .and_then(|poses| poses.get(bi).copied())
                                            .unwrap_or_else(|| rig.compute_pose_matrices(clip, t).0[bi])
                                    })
                                }).unwrap_or_else(Mat4::identity)
                            } else if map.contains_key(spar.as_str()) {
                                self.world_matrix_with_map(spar, t, clip, map, rig_world_poses)
                            } else {
                                Mat4::identity()
                            }
                        } else {
                            Mat4::identity()
                        };
                        mat = base_mat.mul(mat4_from_tqs(sk.pos, euler_deg_to_quat(sk.rot), [1.0, 1.0, 1.0]));
                    }
                }
            }
        }
        for o in chain.into_iter().rev() {
            let mut pos = clip.and_then(|c| c.sample_target(&o.id, "pos", t)).unwrap_or(o.pos);
            let scl = clip.and_then(|c| c.sample_target(&o.id, "scale", t)).unwrap_or(o.scale);
            let mut rot_q = clip
                .and_then(|c| c.sample_target_quat(&o.id, "rot", t))
                .unwrap_or_else(|| euler_deg_to_quat(o.rot));
            if let Some(ref a) = o.anim {
                let at = t * a.speed;
                pos[1] += (at * 2.5).sin() * a.bob;
                let spin_q = euler_deg_to_quat([a.rx * at, a.ry * at, a.rz * at]);
                rot_q = quat_mul(rot_q, spin_q);
            }
            mat = mat.mul(mat4_from_tqs(pos, rot_q, scl));
        }
        mat
    }

    pub fn rest_world_matrix(&self, obj_id: &str) -> Mat4 {
        let map: HashMap<&str, &SceneObject> = self.state.objects.iter().map(|o| (o.id.as_str(), o)).collect();
        self.rest_world_matrix_with_map(obj_id, &map)
    }

    fn rest_world_matrix_with_map(&self, obj_id: &str, map: &HashMap<&str, &SceneObject>) -> Mat4 {
        let mut chain = Vec::with_capacity(4);
        let mut curr = Some(obj_id);
        let mut guard = 0;
        while let Some(id) = curr {
            if guard > 16 { break; }
            guard += 1;
            if let Some(o) = map.get(id) {
                chain.push(*o);
                curr = o.parent.as_deref();
            } else {
                break;
            }
        }
        let mut mat = Mat4::identity();
        for o in chain.into_iter().rev() {
            mat = mat.mul(Mat4::from_trs(o.pos, o.rot, o.scale));
        }
        mat
    }

    // Cached mesh lookup: O(1) when moving/rotating/cloning/recoloring objects!
    pub fn get_object_mesh(&self, obj: &SceneObject) -> Arc<Mesh> {
        if obj.kind == "custom" && obj.mods.is_empty() {
            if let Some(am) = obj.params.first().and_then(|k| self.custom_meshes.get(k)) {
                return Arc::clone(am);
            }
            return Arc::new(Mesh::default());
        }
        let key = MeshCacheKey {
            kind: obj.kind.clone(),
            params: obj.params.clone(),
            mods: obj.mods.clone(),
        };
        if let Ok(mut cache) = self.mesh_cache.lock() {
            if let Some(hit) = cache.get(&key) {
                return hit;
            }
        }
        let mut m = if obj.kind == "custom" {
            obj.params
                .first()
                .and_then(|k| self.custom_meshes.get(k))
                .map(|am| (**am).clone())
                .unwrap_or_default()
        } else {
            create_primitive(&obj.kind, &obj.params)
        };
        apply_modifiers(&mut m, &obj.mods);
        let arc = Arc::new(m);
        if let Ok(mut cache) = self.mesh_cache.lock() {
            cache.insert(key, Arc::clone(&arc));
        }
        arc
    }

    /// Cached auto-skin weights keyed by (mesh_key, rest_world_matrix, rig bones/origin/smooth_power).
    /// Preserves exact imported `.glb` vertex weights (`JOINTS_0`/`WEIGHTS_0`) when present and matching vertex/bone counts.
    pub fn get_skin_weights(&self, obj: &SceneObject, mesh: &Mesh, rest_wm: Mat4, rig: &RigDef) -> Arc<SkinWeights> {
        if let Some(custom_sw) = self.custom_skin_weights.get(&obj.id) {
            if custom_sw.joints.len() == mesh.positions.len()
                && custom_sw.bone_heads.len() == rig.bones.len()
            {
                return Arc::clone(custom_sw);
            }
        }
        let mut h = DefaultHasher::new();
        obj.mesh_cache_key().hash(&mut h);
        mesh.positions.len().hash(&mut h);
        for f in rest_wm.m {
            f.to_bits().hash(&mut h);
        }
        rig.id.hash(&mut h);
        rig.smooth_power.to_bits().hash(&mut h);
        for f in rig.origin {
            f.to_bits().hash(&mut h);
        }
        for b in &rig.bones {
            b.name.hash(&mut h);
            for f in b.head { f.to_bits().hash(&mut h); }
            for f in b.tail { f.to_bits().hash(&mut h); }
        }
        if let Some(ov) = rig.weight_overrides.get(&obj.id) {
            ov.hash(&mut h);
        }
        let vox_res = self.state.voxel_heat_binds.get(&obj.id).copied();
        vox_res.hash(&mut h);
        let bone_mask = self.state.bind_bone_masks.get(&obj.id);
        bone_mask.hash(&mut h);
        let key = h.finish();
        if let Ok(c) = self.skin_cache.lock() {
            if let Some(hit) = c.get(&key) {
                return Arc::clone(hit);
            }
        }
        let mut sw_val = if let Some(grid_res) = vox_res {
            let mut world_m = mesh.clone();
            world_m.transform(rest_wm);
            compute_voxel_heat_skin_weights(&world_m, rig, grid_res)
        } else {
            compute_auto_skin_weights_for(Some(&obj.id), mesh, rest_wm, rig)
        };
        if let Some(pats) = bone_mask {
            let allowed: Vec<bool> = rig
                .bones
                .iter()
                .map(|b| pats.iter().any(|p| super::cmds_ai::matches_wildcard(&b.name, p)))
                .collect();
            let allowed_idx: Vec<usize> = allowed.iter().enumerate().filter(|(_, &ok)| ok).map(|(i, _)| i).collect();
            if !allowed_idx.is_empty() {
                for (vi, (bi, bw)) in sw_val.joints.iter_mut().zip(sw_val.weights.iter_mut()).enumerate() {
                    let mut sum = 0.0f32;
                    for slot in 0..4 {
                        let idx = bi[slot] as usize;
                        if idx < allowed.len() && allowed[idx] {
                            sum += bw[slot];
                        } else {
                            bw[slot] = 0.0;
                        }
                    }
                    if sum > 1e-5 {
                        for slot in 0..4 {
                            bw[slot] /= sum;
                        }
                    } else if let Some(&p_arr) = mesh.positions.get(vi) {
                        let wp = rest_wm.transform_point(Vec3::from_arr(p_arr));
                        let mut best_b = allowed_idx[0];
                        let mut best_d2 = f32::INFINITY;
                        for &cand in &allowed_idx {
                            let b = &rig.bones[cand];
                            let mid = (Vec3::from_arr(b.head) + Vec3::from_arr(b.tail)) * 0.5;
                            let d2 = (wp - mid).len_sq();
                            if d2 < best_d2 {
                                best_d2 = d2;
                                best_b = cand;
                            }
                        }
                        *bi = [best_b as u16, 0, 0, 0];
                        *bw = [1.0, 0.0, 0.0, 0.0];
                    }
                }
            }
        }
        let sw = Arc::new(sw_val);
        if let Ok(mut c) = self.skin_cache.lock() {
            if c.len() >= 128 {
                c.clear();
            }
            c.insert(key, Arc::clone(&sw));
        }
        sw
    }

    pub fn build_all_meshes(&self) -> Vec<(&SceneObject, Arc<Mesh>, Mat4)> {
        self.build_all_meshes_at(self.state.timeline.time)
    }

    /// Solve all rigs at time `t` with a 2-pass dynamic IK target solver:
    /// Pass 1 evaluates FK + look-at + static/keyframed IK.
    /// Pass 2 (only when any rig has an `IkConstraint` with `target_ref`) resolves live object/socket/bone
    /// target positions (e.g. off-hand `hand_l` tracking a weapon hilt attached to `hand_r`) and re-solves!
    pub(crate) fn solve_all_rigs_at<'a>(
        &'a self,
        t: f32,
        clip: Option<&AnimClip>,
        obj_map: &HashMap<&'a str, &'a SceneObject>,
    ) -> (HashMap<&'a str, Vec<Mat4>>, HashMap<&'a str, Vec<Mat4>>) {
        let mut rig_skins: HashMap<&'a str, Vec<Mat4>> = HashMap::with_capacity(self.state.rigs.len());
        let mut rig_world_poses: HashMap<&'a str, Vec<Mat4>> = HashMap::with_capacity(self.state.rigs.len());
        let mut look_targets_by_rig: HashMap<&'a str, HashMap<String, Vec3>> = HashMap::new();
        let mut has_dynamic_ik = false;

        for (rid, rig) in &self.state.rigs {
            let mut look_targets: HashMap<String, Vec3> = HashMap::new();
            for la in &rig.look_ats {
                if let Some(rest) = la.target.strip_prefix('@') {
                    look_targets.insert(la.target.clone(), Vec3::from_arr(parse_vec3(rest)));
                } else if let Some(wp) = self.resolve_anchor_world_pos_at(&la.target, t) {
                    look_targets.insert(la.target.clone(), wp);
                }
            }
            if rig.ik_chains.iter().any(|ik| ik.target_ref.is_some()) {
                has_dynamic_ik = true;
            }
            let (world_pose, _, skin_mats) = rig.compute_pose_matrices_with_targets(clip, t, &look_targets);
            rig_world_poses.insert(rid.as_str(), world_pose);
            rig_skins.insert(rid.as_str(), skin_mats);
            look_targets_by_rig.insert(rid.as_str(), look_targets);
        }

        if has_dynamic_ik {
            let pass1_poses = rig_world_poses.clone();
            for (rid, rig) in &self.state.rigs {
                if !rig.ik_chains.iter().any(|ik| ik.target_ref.is_some()) {
                    continue;
                }
                let mut ik_targets: HashMap<String, Vec3> = HashMap::new();
                for ik in &rig.ik_chains {
                    if let Some(ref tref) = ik.target_ref {
                        let off = Vec3::from_arr(ik.target_offset);
                        let resolved = if let Some((trid, tbname)) = tref.split_once(':') {
                            self.state.rigs.get(trid).and_then(|trig| {
                                trig.bone_index(tbname).and_then(|bi| {
                                    pass1_poses.get(trid).and_then(|ps| ps.get(bi)).map(|m| m.transform_point(off))
                                })
                            })
                        } else if let Some(sk) = self.state.sockets.iter().find(|s| s.id == *tref) {
                            let local = Vec3::from_arr(sk.pos) + off;
                            let base_m = if let Some(ref spar) = sk.parent {
                                if let Some((trid, tbname)) = spar.split_once(':') {
                                    self.state.rigs.get(trid).and_then(|trig| {
                                        trig.bone_index(tbname).and_then(|bi| {
                                            pass1_poses.get(trid).and_then(|ps| ps.get(bi)).copied()
                                        })
                                    }).unwrap_or_else(Mat4::identity)
                                } else if obj_map.contains_key(spar.as_str()) {
                                    self.world_matrix_with_map(spar, t, clip, obj_map, Some(&pass1_poses))
                                } else {
                                    Mat4::identity()
                                }
                            } else {
                                Mat4::identity()
                            };
                            Some(base_m.transform_point(local))
                        } else if obj_map.contains_key(tref.as_str()) {
                            let wm = self.world_matrix_with_map(tref, t, clip, obj_map, Some(&pass1_poses));
                            Some(wm.transform_point(off))
                        } else {
                            None
                        };
                        if let Some(wp) = resolved {
                            ik_targets.insert(ik.id.clone(), wp);
                        }
                    }
                }
                if !ik_targets.is_empty() {
                    let empty_lt = HashMap::new();
                    let lt = look_targets_by_rig.get(rid.as_str()).unwrap_or(&empty_lt);
                    let (world_pose, _, skin_mats) = rig.compute_pose_matrices_ex(clip, t, lt, &ik_targets);
                    rig_world_poses.insert(rid.as_str(), world_pose);
                    rig_skins.insert(rid.as_str(), skin_mats);
                }
            }
        }
        (rig_world_poses, rig_skins)
    }

    pub fn build_all_meshes_at(&self, t: f32) -> Vec<(&SceneObject, Arc<Mesh>, Mat4)> {
        let has_springs = self.state.rigs.values().any(|r| !r.springs.is_empty());
        let nla_clip = self.synthesize_nla_clip_at(t, has_springs);
        let clip = nla_clip.as_ref().or_else(|| self.active_clip());
        let obj_map: HashMap<&str, &SceneObject> =
            self.state.objects.iter().map(|o| (o.id.as_str(), o)).collect();
        let (rig_world_poses, rig_skins) = self.solve_all_rigs_at(t, clip, &obj_map);
        let mut obj_to_rig: HashMap<&str, &RigDef> = HashMap::new();
        for rig in self.state.rigs.values() {
            for b in &rig.bindings {
                obj_to_rig.insert(b.as_str(), rig);
            }
        }
        let cur_t_ms = (t.max(0.0) * 1000.0).round() as u32;
        let mut trail_pose_cache: HashMap<(&str, u32), Vec<Mat4>> = HashMap::new();
        for (&rid, poses) in &rig_world_poses {
            trail_pose_cache.insert((rid, cur_t_ms), poses.clone());
        }
        let mut out = Vec::with_capacity(self.state.objects.len());
        for obj in &self.state.objects {
            if !obj.visible || obj.is_local_helper() || self.is_object_hidden_by_opacity_at(obj, t) { continue; }
            // Time-evaluated Roblox anime VFX primitives (vfx_beam, vfx_trail, vfx_lightning, vfx_ring, vfx_burst, vfx_ribbon)
            if obj.kind == "vfx_beam" {
                let w_ov = clip.and_then(|c| c.sample_target(&obj.id, "width", t));
                let m = Arc::new(crate::mesh::make_vfx_beam_ex(&obj.params, t, w_ov));
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
                continue;
            }
            if obj.kind == "vfx_lightning" {
                let w_ov = clip.and_then(|c| c.sample_target(&obj.id, "width", t));
                let m = Arc::new(crate::mesh::make_vfx_lightning_ex(&obj.params, t, w_ov));
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
                continue;
            }
            if obj.kind == "vfx_burst" {
                let m = Arc::new(crate::mesh::make_vfx_burst(&obj.params, t));
                if !m.positions.is_empty() {
                    let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                    out.push((obj, m, wm));
                }
                continue;
            }
            if matches!(obj.kind.as_str(), "vfx_mesh_slash" | "vfx_vortex_cone" | "vfx_pillar" | "vfx_mesh")
                || (obj.kind == "vfx_dome" && obj.params.iter().any(|p| p.starts_with("uv_scroll=") || p.starts_with("r=")))
            {
                let m = Arc::new(match obj.kind.as_str() {
                    "vfx_mesh_slash" => crate::mesh::make_vfx_mesh_slash(&obj.params, t),
                    "vfx_vortex_cone" => crate::mesh::make_vfx_vortex_cone(&obj.params, t),
                    "vfx_pillar" => crate::mesh::make_vfx_pillar(&obj.params, t),
                    "vfx_dome" => crate::mesh::make_vfx_fractured_dome(&obj.params, t),
                    _ => crate::mesh::make_vfx_mesh(&obj.params, t),
                });
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
                continue;
            }
            if matches!(obj.kind.as_str(), "vfx_debris" | "vfx_ground_crack") {
                let t0 = clip.and_then(|c| {
                    c.tracks.iter().find(|tr| tr.target == obj.id && tr.prop == "opacity")
                        .and_then(|tr| tr.keys.iter().find(|k| k.value[0] > 0.01).map(|k| k.time))
                }).unwrap_or(0.0);
                let m = Arc::new(if obj.kind == "vfx_debris" {
                    crate::mesh::make_vfx_debris(&obj.params, t, t0)
                } else {
                    crate::mesh::make_vfx_ground_crack(&obj.params, t, t0)
                });
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
                continue;
            }
            if obj.kind == "vfx_ring" && obj.params.iter().any(|p| p.starts_with("expand_from=") || p.starts_with("expand_to=")) {
                let dur = self.state.timeline.duration.max(0.2);
                let (t0, t1) = clip.and_then(|c| {
                    c.tracks.iter().find(|tr| tr.target == obj.id && tr.prop == "opacity").map(|tr| {
                        let s = tr.keys.iter().find(|k| k.value[0] > 0.01).map(|k| k.time).unwrap_or(0.0);
                        let e = tr.keys.iter().rev().find(|k| k.time > s).map(|k| k.time).unwrap_or(dur);
                        (s, (e - s).max(0.05))
                    })
                }).unwrap_or((0.0, dur));
                let m = Arc::new(crate::mesh::make_vfx_ring_animated(&obj.params, (t - t0).max(0.0), t1));
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
                continue;
            }
            if matches!(obj.kind.as_str(), "vfx_ribbon" | "ribbon")
                && obj.params.iter().any(|p| {
                    p.starts_with("orbit_speed=")
                        || p.starts_with("orbit=")
                        || p.starts_with("taper=")
                        || p.starts_with("turns=")
                        || p.starts_with("speed=")
                        || p.starts_with("h=")
                        || p.starts_with("r_curve=")
                        || p.starts_with("phase=")
                        || p.starts_with("w0=")
                        || p.starts_with("w1=")
                })
            {
                let m = Arc::new(crate::mesh::make_vfx_trail_helix(&obj.params, t));
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
                continue;
            }
            // Universal Live Motion-Smear Trail (`motion_trail <id> target=<obj|rig:bone> [t0=0.3 t1=0.6] [window=0.22] [base=0,0,0] [tip=0,1,0] [steps=24] [mode=sweep|full]`)
            if obj.kind == "motion_trail" {
                if self.is_object_hidden_by_opacity_at(obj, t) {
                    continue;
                }
                let target_ref = obj.params.iter().find_map(|p| p.strip_prefix("target="))
                    .or(obj.rig_attach.as_deref())
                    .or(obj.parent.as_deref())
                    .or_else(|| obj.params.first().filter(|p| !p.contains('=')).map(|s| s.as_str()));
                if let Some(tref) = target_ref {
                    let base_pt = obj.params.iter().find_map(|p| p.strip_prefix("base=")).map(|v| Vec3::from_arr(parse_vec3(v))).unwrap_or(Vec3::ZERO);
                    let tip_pt = obj.params.iter().find_map(|p| p.strip_prefix("tip=")).map(|v| Vec3::from_arr(parse_vec3(v))).unwrap_or(Vec3::new(0.0, 1.0, 0.0));
                    let steps = obj.params.iter().find_map(|p| p.strip_prefix("steps=").and_then(|v| v.parse::<usize>().ok())).unwrap_or(20).clamp(4, 96);
                    let window_opt = obj.params.iter().find_map(|p| p.strip_prefix("window=").or_else(|| p.strip_prefix("win=")).and_then(|v| v.parse::<f32>().ok()));
                    let t0_opt = obj.params.iter().find_map(|p| p.strip_prefix("t0=").and_then(|v| v.parse::<f32>().ok()));
                    let t1_opt = obj.params.iter().find_map(|p| p.strip_prefix("t1=").and_then(|v| v.parse::<f32>().ok()));
                    let fade_out = obj.params.iter().find_map(|p| p.strip_prefix("fade_out=").or_else(|| p.strip_prefix("fo=")).and_then(|v| v.parse::<f32>().ok()));
                    let mode_full = obj.params.iter().any(|p| p.eq_ignore_ascii_case("mode=full"));
                    let mut trail_fade_alpha = 1.0f32;
                    let (s0, s1) = if mode_full {
                        let a = t0_opt.unwrap_or(0.0).max(0.0);
                        let b = t1_opt.unwrap_or(self.state.timeline.duration.max(a + 0.1)).max(a + 1e-4);
                        let fo = fade_out.unwrap_or(0.18).max(0.0);
                        if t < a - 1e-4 || t > b + fo {
                            (a, a)
                        } else {
                            if t > b && fo > 1e-4 {
                                trail_fade_alpha = (1.0 - (t - b) / fo).clamp(0.0, 1.0).powf(1.4);
                            }
                            (a, b)
                        }
                    } else if let Some(w) = window_opt {
                        let w_clamped = w.max(0.02);
                        let min_t = t0_opt.unwrap_or(0.0).max(0.0);
                        let max_t = t1_opt.unwrap_or(f32::INFINITY);
                        if t < min_t || t > max_t + w_clamped {
                            (min_t, min_t)
                        } else {
                            let start_s = (t - w_clamped).max(min_t);
                            let end_s = t.min(max_t);
                            if t > max_t {
                                trail_fade_alpha = (1.0 - (t - max_t) / w_clamped).clamp(0.0, 1.0).powf(1.3);
                            }
                            (start_s, end_s)
                        }
                    } else if let (Some(a), Some(b)) = (t0_opt, t1_opt) {
                        let fo = fade_out.unwrap_or(0.18).max(0.0);
                        if t < a || t > b + fo {
                            (a, a)
                        } else if t <= b {
                            (a.max(0.0), t.min(b))
                        } else if fo > 1e-4 {
                            // Smooth tail catch-up + alpha dissolve after `t1` (zero frozen ribbon, zero hard pop!)
                            let p = ((t - b) / fo).clamp(0.0, 1.0);
                            trail_fade_alpha = (1.0 - p).powf(1.4);
                            ((a + (b - a) * p * 0.85).max(0.0), b)
                        } else {
                            (a, a)
                        }
                    } else {
                        ((t - 0.22).max(0.0), t)
                    };
                    if s1 - s0 > 1e-4 && trail_fade_alpha > 0.004 {
                        let has_dyn_ik = self.state.rigs.values().any(|r| r.ik_chains.iter().any(|ik| ik.target_ref.is_some()));
                        let mut raw_base = Vec::with_capacity(steps);
                        let mut raw_tip = Vec::with_capacity(steps);
                        for si in 0..steps {
                            let st = s0 + (s1 - s0) * (si as f32 / (steps - 1) as f32);
                            let t_ms = (st.max(0.0) * 1000.0).round() as u32;
                            if has_dyn_ik {
                                let missing = self.state.rigs.keys().any(|rk| !trail_pose_cache.contains_key(&(rk.as_str(), t_ms)));
                                if missing {
                                    let (solved, _) = self.solve_all_rigs_at(st, clip, &obj_map);
                                    for (rk, ps) in solved {
                                        trail_pose_cache.insert((rk, t_ms), ps);
                                    }
                                }
                            }
                            let wm_s = if let Some((rid, bname)) = tref.split_once(':') {
                                self.state.rigs.get_key_value(rid).and_then(|(rk, rig)| {
                                    rig.bone_index(bname).and_then(|bi| {
                                        let poses = trail_pose_cache.entry((rk.as_str(), t_ms)).or_insert_with(|| {
                                            rig.compute_pose_matrices(clip, st).0
                                        });
                                        poses.get(bi).copied()
                                    })
                                }).unwrap_or_else(Mat4::identity)
                            } else {
                                let mut single_rig: HashMap<&str, Vec<Mat4>> = HashMap::new();
                                for (rk, rig) in &self.state.rigs {
                                    let poses = trail_pose_cache.entry((rk.as_str(), t_ms)).or_insert_with(|| {
                                        rig.compute_pose_matrices(clip, st).0
                                    });
                                    single_rig.insert(rk.as_str(), poses.clone());
                                }
                                self.world_matrix_with_map(tref, st, clip, &obj_map, Some(&single_rig))
                            };
                            raw_base.push(wm_s.transform_point(base_pt));
                            raw_tip.push(wm_s.transform_point(tip_pt));
                        }
                        if raw_tip.windows(2).any(|w| (w[1] - w[0]).len_sq() > 1e-5) {
                            let taper = obj.params.iter()
                                .find_map(|p| p.strip_prefix("taper=").and_then(|v| v.parse::<f32>().ok()))
                                .unwrap_or(0.35)
                                .clamp(0.0, 1.0);
                            let mut rib = build_dual_rail_ribbon(&raw_base, &raw_tip, taper);
                            if trail_fade_alpha < 0.999 {
                                for c in &mut rib.colors {
                                    c[3] *= trail_fade_alpha;
                                }
                            }
                            out.push((obj, Arc::new(rib), Mat4::identity()));
                        }
                    }
                }
                continue;
            }
            if obj.kind == "vfx_trail" {
                let has_orbit = obj.params.iter().any(|p| p.to_lowercase().starts_with("orbit="));
                if !has_orbit {
                    let anchor_ref = obj.rig_attach.as_deref()
                        .or(obj.parent.as_deref())
                        .or_else(|| obj.params.iter().find_map(|p| p.strip_prefix("target=")));
                    if let Some(aref) = anchor_ref {
                        let w0 = obj.params.iter().find_map(|p| p.strip_prefix("w0=").or_else(|| p.strip_prefix("w=")).and_then(|v| v.parse::<f32>().ok())).unwrap_or(0.28);
                        let w1 = obj.params.iter().find_map(|p| p.strip_prefix("w1=").and_then(|v| v.parse::<f32>().ok())).unwrap_or(0.02);
                        let life = obj.params.iter().find_map(|p| p.strip_prefix("life=").and_then(|v| v.parse::<f32>().ok())).unwrap_or(0.45).clamp(0.05, 3.0);
                        let tex_spd = obj.params.iter().find_map(|p| p.strip_prefix("tex_speed=").and_then(|v| v.parse::<f32>().ok())).unwrap_or(1.2);
                        let steps = 16usize;
                        let mut pts = Vec::with_capacity(steps);
                        for si in 0..steps {
                            let st = (t - life * (1.0 - si as f32 / (steps - 1) as f32)).max(0.0);
                            if let Some(wp) = self.resolve_anchor_world_pos_cached(aref, st, clip, &obj_map, &mut trail_pose_cache) {
                                pts.push(wp + Vec3::from_arr(obj.pos));
                            }
                        }
                        if pts.len() >= 2 && pts.windows(2).any(|w| (w[1] - w[0]).len_sq() > 1e-5) {
                            let rib = crate::mesh::make_vfx_trail_points(&pts, w0, w1, tex_spd, t);
                            out.push((obj, Arc::new(rib), Mat4::identity()));
                            continue;
                        }
                    }
                }
                let m = Arc::new(crate::mesh::make_vfx_trail_helix(&obj.params, t));
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
                continue;
            }
            // Dynamic bone/object motion ribbon (`vfx_ribbon <id> <objId|rig:bone> [width] [trail_sec]`)
            if matches!(obj.kind.as_str(), "vfx_ribbon" | "ribbon") {
                if let Some(target_ref) = obj.params.first() {
                    if !target_ref.contains(';') && !target_ref.contains(',') {
                        let width = obj.params.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.45);
                        let trail_dur = obj.params.get(2).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.45).clamp(0.05, 3.0);
                        let steps = 16usize;
                        let mut pts = Vec::with_capacity(steps);
                        for si in 0..steps {
                            let st = (t - trail_dur * (1.0 - si as f32 / (steps - 1) as f32)).max(0.0);
                            if let Some(wp) = self.resolve_anchor_world_pos_cached(target_ref, st, clip, &obj_map, &mut trail_pose_cache) {
                                pts.push(wp);
                            }
                        }
                        if pts.len() >= 2 {
                            let mut moved = false;
                            for w in pts.windows(2) {
                                if (w[1] - w[0]).len_sq() > 1e-5 { moved = true; break; }
                            }
                            if moved {
                                let rib = make_vfx_ribbon(&pts, width, 16.0);
                                out.push((obj, Arc::new(rib), Mat4::identity()));
                                continue;
                            }
                        }
                    }
                }
            }
            let mut m = self.get_object_mesh(obj);
            if let Some(mat) = self.state.materials.get(&obj.material) {
                if mat.vfx_disp.abs() > 1e-4 {
                    let mut deformed = (*m).clone();
                    displace_vfx_mesh_at_time(&mut deformed, t, mat.vfx_disp, 4.5);
                    m = Arc::new(deformed);
                }
            }
            if !obj.morphs.is_empty() {
                let mut active_w: Vec<(usize, f32)> = Vec::new();
                for (mi, mp) in obj.morphs.iter().enumerate() {
                    let mut w = clip
                        .and_then(|c| sample_prefixed_prop(c, &obj.id, "morph:", &mp.name, t))
                        .map(|val| val[0])
                        .unwrap_or(mp.weight);
                    for drv in &self.state.drivers {
                        if drv.obj_id == obj.id && drv.morph_name == mp.name {
                            if let Some(rig) = self.state.rigs.get(&drv.rig_id) {
                                if let Some(bi) = rig.bone_index(&drv.bone_name) {
                                    let bname = &rig.bones[bi].name;
                                    let rot = clip
                                        .and_then(|c| c.find_bone_track(&rig.id, bname, "rot"))
                                        .map(|tr| quat_to_euler_deg(tr.sample_quat(clip.map(|c| c.remap_time(t)).unwrap_or(t))))
                                        .unwrap_or(rig.bones[bi].rot);
                                    let ang = rot[(drv.axis as usize).min(2)];
                                    let span = drv.max_deg - drv.min_deg;
                                    let u = if span.abs() > 1e-4 {
                                        ((ang - drv.min_deg) / span).clamp(0.0, 1.0)
                                    } else {
                                        0.0
                                    };
                                    w = (w + drv.w0 + (drv.w1 - drv.w0) * u).clamp(0.0, 1.5);
                                }
                            }
                        }
                    }
                    if w.abs() > 1e-4 {
                        active_w.push((mi, w));
                    }
                }
                if !active_w.is_empty() {
                    let mut deformed = (*m).clone();
                    for (mi, w) in active_w {
                        let mp = &obj.morphs[mi];
                        if let Some(ref custom_deltas) = mp.deltas {
                            if custom_deltas.len() == deformed.positions.len() {
                                let eff = w * mp.amount;
                                for (p, d) in deformed.positions.iter_mut().zip(custom_deltas.iter()) {
                                    p[0] += d[0] * eff;
                                    p[1] += d[1] * eff;
                                    p[2] += d[2] * eff;
                                }
                                continue;
                            }
                        }
                        let deltas = compute_morph_deltas(&m, &mp.kind, mp.amount);
                        for (p, d) in deformed.positions.iter_mut().zip(deltas.iter()) {
                            p[0] += d[0] * w;
                            p[1] += d[1] * w;
                            p[2] += d[2] * w;
                        }
                    }
                    deformed.compute_smooth_normals();
                    m = Arc::new(deformed);
                }
            }
            if let Some(&rig) = obj_to_rig.get(obj.id.as_str()) {
                let rest_wm = self.rest_world_matrix_with_map(&obj.id, &obj_map);
                let sw = self.get_skin_weights(obj, &m, rest_wm, rig);
                let skins = &rig_skins[rig.id.as_str()];
                let deformed = apply_skinning_world(&rig.skin_mode, &m, rest_wm, skins, &sw);
                out.push((obj, Arc::new(deformed), Mat4::identity()));
            } else {
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
            }
        }
        out
    }

    pub fn to_dsl(&self) -> String {
        let mut lines = Vec::new();
        let mut env_line = format!("clear; env {}", self.state.env);
        let ed = &self.state.env_def;
        if !ed.tonemap.is_empty() { env_line.push_str(&format!(" tonemap={}", ed.tonemap)); }
        if !ed.hdri_path.is_empty() { env_line.push_str(&format!(" hdri=\"{}\"", ed.hdri_path)); }
        if let Some(ref v) = ed.zenith { env_line.push_str(&format!(" zenith={}", v)); }
        if let Some(ref v) = ed.horizon { env_line.push_str(&format!(" horizon={}", v)); }
        if let Some(ref v) = ed.ground { env_line.push_str(&format!(" ground={}", v)); }
        if let Some(v) = ed.sun_dir { env_line.push_str(&format!(" sun={}", fmt_v3(v))); }
        if let Some(ref v) = ed.sun_color { env_line.push_str(&format!(" sun_c={}", v)); }
        if let Some(v) = ed.sun_intensity { env_line.push_str(&format!(" sun_i={}", fmt_f(v))); }
        if let Some(v) = ed.stars { env_line.push_str(&format!(" stars={}", fmt_f(v))); }
        if let Some(v) = ed.nebula { env_line.push_str(&format!(" nebula={}", fmt_f(v))); }
        if let Some(ref v) = ed.nebula_c1 { env_line.push_str(&format!(" neb_c1={}", v)); }
        if let Some(ref v) = ed.nebula_c2 { env_line.push_str(&format!(" neb_c2={}", v)); }
        if let Some(v) = ed.clouds { env_line.push_str(&format!(" clouds={}", fmt_f(v))); }
        if let Some(v) = ed.cloud_height { env_line.push_str(&format!(" cloud_h={}", fmt_f(v))); }
        if let Some(ref v) = ed.cloud_rim { env_line.push_str(&format!(" cloud_rim={}", v)); }
        if let Some(v) = ed.moon { env_line.push_str(&format!(" moon={}", fmt_f(v))); }
        if let Some(v) = ed.moon_dir { env_line.push_str(&format!(" moon_dir={}", fmt_v3(v))); }
        if let Some(ref v) = ed.key_color { env_line.push_str(&format!(" key_c={}", v)); }
        if let Some(ref v) = ed.rim_color { env_line.push_str(&format!(" rim_c={}", v)); }
        if let Some(v) = ed.void_floor { env_line.push_str(&format!(" void={}", if v { 1 } else { 0 })); }
        lines.push(env_line);
        for (id, mat) in &self.state.materials {
            if id == "default" && mat.texture.is_none() && mat.color == "#b8c0cc" { continue; }
            let mut s = format!("mat {} {}", id, mat.color);
            if (mat.roughness - 0.55).abs() > 0.01 { s.push_str(&format!(" r={}", fmt_f(mat.roughness))); }
            if (mat.metallic - 0.1).abs() > 0.01 { s.push_str(&format!(" m={}", fmt_f(mat.metallic))); }
            if mat.emissive_intensity > 0.01 { s.push_str(&format!(" e={} ei={}", mat.emissive, fmt_f(mat.emissive_intensity))); }
            if mat.opacity < 0.99 { s.push_str(&format!(" o={}", fmt_f(mat.opacity))); }
            if mat.clearcoat > 0.01 { s.push_str(&format!(" cc={}", fmt_f(mat.clearcoat))); }
            if mat.sss > 0.01 { s.push_str(&format!(" sss={}", fmt_f(mat.sss))); }
            if mat.sheen > 0.01 { s.push_str(&format!(" sheen={}", fmt_f(mat.sheen))); }
            if mat.iridescence > 0.01 { s.push_str(&format!(" irid={}", fmt_f(mat.iridescence))); }
            if mat.transmission > 0.01 { s.push_str(&format!(" tr={} ior={}", fmt_f(mat.transmission), fmt_f(mat.ior))); }
            if mat.shade != "pbr" { s.push_str(&format!(" shade={}", mat.shade)); }
            if mat.outline > 0.0005 { s.push_str(&format!(" outline={}", fmt_f(mat.outline))); }
            if let Some(ref oc) = mat.outline_color { s.push_str(&format!(" outline_c={}", oc)); }
            if mat.outline_emissive > 0.01 { s.push_str(&format!(" outline_ei={}", fmt_f(mat.outline_emissive))); }
            if (mat.bloom - 1.0).abs() > 0.01 { s.push_str(&format!(" bloom={}", fmt_f(mat.bloom))); }
            if mat.triplanar { s.push_str(" tri=1"); }
            if let Some(ref tc) = mat.top_color { s.push_str(&format!(" top={}:{}", tc, fmt_f(mat.top_amount))); }
            if let Some(ref cc) = mat.cavity_color { s.push_str(&format!(" cavity={}:{}", cc, fmt_f(mat.cavity_amount))); }
            if let Some(ref em) = mat.em_mask { s.push_str(&format!(" em_mask={}:{}", em, fmt_f(mat.em_thresh))); }
            if let Some(ref tex) = mat.texture { s.push_str(&format!(" tex={}", tex.format_compact())); }
            if let Some(ref vfx) = mat.vfx { s.push_str(&format!(" vfx={} blend={}", vfx, mat.blend)); }
            else if mat.blend != "opaque" { s.push_str(&format!(" blend={}", mat.blend)); }
            if mat.fade_u[0] > 1e-4 || mat.fade_u[1] > 1e-4 { s.push_str(&format!(" fade_u={},{}", fmt_f(mat.fade_u[0]), fmt_f(mat.fade_u[1]))); }
            if mat.fade_v[0] > 1e-4 || mat.fade_v[1] > 1e-4 { s.push_str(&format!(" fade_v={},{}", fmt_f(mat.fade_v[0]), fmt_f(mat.fade_v[1]))); }
            if mat.streaks[1] > 1e-4 { s.push_str(&format!(" streaks={},{}", fmt_f(mat.streaks[0]), fmt_f(mat.streaks[1]))); }
            if mat.alpha_noise[1] > 1e-4 { s.push_str(&format!(" alpha_noise={},{}", fmt_f(mat.alpha_noise[0]), fmt_f(mat.alpha_noise[1]))); }
            if mat.erode[0] > 1e-4 { s.push_str(&format!(" erode={},{}", fmt_f(mat.erode[0]), fmt_f(mat.erode[1]))); }
            if mat.alpha_cut[0] > 1e-4 { s.push_str(&format!(" alpha_cut={},{}", fmt_f(mat.alpha_cut[0]), fmt_f(mat.alpha_cut[1]))); }
            if mat.uv_swap { s.push_str(" uv_swap=1"); }
            if mat.vfx_ramp.len() >= 2 { s.push_str(&format!(" ramp={}", mat.vfx_ramp.join(","))); }
            if !mat.ramp_mode.is_empty() { s.push_str(&format!(" ramp_mode={}", mat.ramp_mode)); }
            if mat.uv_scroll[0].abs() > 1e-4 || mat.uv_scroll[1].abs() > 1e-4 {
                s.push_str(&format!(" scroll={},{}", fmt_f(mat.uv_scroll[0]), fmt_f(mat.uv_scroll[1])));
            }
            if mat.fresnel_fade > 1e-4 { s.push_str(&format!(" fresnel_fade={}", fmt_f(mat.fresnel_fade))); }
            if mat.sort_layer != 0 { s.push_str(&format!(" layer={}", mat.sort_layer)); }
            if mat.cutout[1] > 1e-4 { s.push_str(&format!(" cutout={},{}", fmt_f(mat.cutout[0]), fmt_f(mat.cutout[1]))); }
            if mat.tear_u > 1e-4 { s.push_str(&format!(" tear={}", fmt_f(mat.tear_u))); }
            lines.push(s);
        }
        for (vid, stack) in &self.state.vfx_stacks {
            lines.push(format!("vfx {} new blend={} dur={}", vid, stack.blend, fmt_f(stack.duration)));
            for l in &stack.layers {
                lines.push(format!(
                    "vfx {} add {} {} blend={} c1={} c2={} scale={},{} pan={},{} rot={} polar={} warp={} start={} dur={} interval={} erode={} edge={} i={} o={} seed={}",
                    vid, l.id, l.pattern, l.blend, l.c1, l.c2, fmt_f(l.scale[0]), fmt_f(l.scale[1]),
                    fmt_f(l.pan[0]), fmt_f(l.pan[1]), fmt_f(l.rot), if l.polar { 1 } else { 0 }, fmt_f(l.warp),
                    fmt_f(l.start), fmt_f(l.dur), fmt_f(l.interval), fmt_f(l.erode), fmt_f(l.edge_glow),
                    fmt_f(l.intensity), fmt_f(l.opacity), l.seed
                ));
            }
        }
        for o in &self.state.objects {
            if o.kind == "custom" {
                lines.push(format!("# custom baked mesh '{}' @{} m={}", o.id, fmt_v3(o.pos), o.material));
                continue;
            }
            let mut s = format!("{} {}", o.kind, o.id);
            if !o.params.is_empty() {
                s.push(' ');
                if o.kind == "text" {
                    s.push_str(&format!("\"{}\"", o.params[0]));
                    for p in &o.params[1..] { s.push(' '); s.push_str(p); }
                } else if o.params.iter().any(|p| p.contains(';') || p.contains('|') || p.contains('=')) {
                    s.push_str(&o.params.join(" "));
                } else {
                    s.push_str(&o.params.join(","));
                }
            }
            if o.pos.iter().any(|&v| v.abs() > 1e-4) { s.push_str(&format!(" @{}", fmt_v3(o.pos))); }
            if o.rot.iter().any(|&v| v.abs() > 1e-4) { s.push_str(&format!(" r={}", fmt_v3(o.rot))); }
            if o.scale.iter().any(|&v| (v - 1.0).abs() > 1e-4) { s.push_str(&format!(" s={}", fmt_v3(o.scale))); }
            if o.material != "default" { s.push_str(&format!(" m={}", o.material)); }
            if let Some(ref par) = o.parent { s.push_str(&format!(" parent={}", par)); }
            for m in &o.mods { s.push_str(&format!(" mod={}", m)); }
            lines.push(s);
            if let Some(ref att) = o.rig_attach {
                lines.push(format!("attach {} {}", o.id, att));
            }
            if let Some(ref col) = o.collider {
                lines.push(format!("collider {} {}", o.id, col));
            }
            if o.morphs.iter().any(|mp| mp.kind == "arkit15") {
                lines.push(format!("morph_pack {} arkit15", o.id));
            }
            for mp in &o.morphs {
                if mp.kind == "arkit15" {
                    if mp.weight.abs() > 1e-4 {
                        lines.push(format!("morph {} {}={}", o.id, mp.name, fmt_f(mp.weight)));
                    }
                } else {
                    lines.push(format!("morph {} {} {} {}", o.id, mp.name, mp.kind, fmt_f(mp.amount)));
                    if mp.weight.abs() > 1e-4 {
                        lines.push(format!("morph {} {}={}", o.id, mp.name, fmt_f(mp.weight)));
                    }
                }
            }
        }
        for sk in &self.state.sockets {
            let par = sk.parent.as_deref().map(|p| format!(" parent={}", p)).unwrap_or_default();
            lines.push(format!("socket {} @{} r={}{}", sk.id, fmt_v3(sk.pos), fmt_v3(sk.rot), par));
        }
        for em in &self.state.emitters {
            let mut s = format!(
                "emitter {} @{} shape={} rad={} count={} interval={} life={} speed={} spread={} grav={} size={},{} c1={} c2={} i={} blend={}",
                em.id, fmt_v3(em.pos), em.shape, fmt_f(em.radius), em.count, fmt_f(em.interval),
                fmt_f(em.lifetime), fmt_f(em.speed), fmt_f(em.spread_deg), fmt_f(em.gravity),
                fmt_f(em.size_start), fmt_f(em.size_end), em.c1, em.c2, fmt_f(em.intensity), em.blend
            );
            if em.turbulence > 0.001 { s.push_str(&format!(" turb={}", fmt_f(em.turbulence))); }
            if em.vortex.abs() > 0.001 { s.push_str(&format!(" vortex={}", fmt_f(em.vortex))); }
            if em.bounce > 0.001 { s.push_str(&format!(" bounce={}", fmt_f(em.bounce))); }
            if let Some(ref p) = em.parent { s.push_str(&format!(" parent={}", p)); }
            if let Some(ref v) = em.vfx { s.push_str(&format!(" vfx={}", v)); }
            if let Some(ref mk) = em.mesh_kind { s.push_str(&format!(" mesh={}", mk)); }
            if em.light_intensity > 0.001 { s.push_str(&format!(" light={}", fmt_f(em.light_intensity))); }
            if em.start_time > 1e-4 { s.push_str(&format!(" t0={}", fmt_f(em.start_time))); }
            if let Some(et) = em.end_time { s.push_str(&format!(" t1={}", fmt_f(et))); }
            if em.oneshot { s.push_str(" oneshot=1"); }
            if !em.prewarm { s.push_str(" prewarm=0"); }
            lines.push(s);
        }
        for (rid, rig) in &self.state.rigs {
            for b in &rig.bones {
                let par = b.parent.as_deref().unwrap_or("none");
                lines.push(format!("rig {} bone {} {} {} {}", rid, b.name, par, fmt_v3(b.head), fmt_v3(b.tail)));
                let has_scl = b.scale.iter().any(|&v| (v - 1.0).abs() > 1e-3);
                if b.rot.iter().any(|&v| v.abs() > 1e-3) || b.pos_offset.iter().any(|&v| v.abs() > 1e-4) || has_scl {
                    let s_part = if has_scl { format!(" s={}", fmt_v3(b.scale)) } else { String::new() };
                    lines.push(format!("pose {} {} r={} p={}{}", rid, b.name, fmt_v3(b.rot), fmt_v3(b.pos_offset), s_part));
                }
            }
            if rig.skin_mode != "dqs" {
                lines.push(format!("rig {} skin {}", rid, rig.skin_mode));
            }
            for bid in &rig.bindings {
                lines.push(format!("bind {} {} smooth={}", bid, rid, fmt_f(rig.smooth_power)));
            }
            for (oid, bname) in &rig.weight_overrides {
                lines.push(format!("weight {} {}:{}", oid, rid, bname));
            }
            for ik in &rig.ik_chains {
                if let Some(fy) = ik.foot_lock_y {
                    lines.push(format!("foot_lock {} y={} pin={}", rid, fmt_f(fy), if ik.pin_xz { 1 } else { 0 }));
                } else {
                    let pole_s = ik.pole.map(|p| format!(" pole={}", fmt_v3(p))).unwrap_or_default();
                    let ch_s = if ik.chain_len > 2 { format!(" chain={}", ik.chain_len) } else { String::new() };
                    let off_s = if ik.target_offset.iter().any(|&v| v.abs() > 1e-4) { format!(" off={}", fmt_v3(ik.target_offset)) } else { String::new() };
                    let tgt_s = if let Some(ref tref) = ik.target_ref { tref.clone() } else { format!("@{}", fmt_v3(ik.target)) };
                    lines.push(format!("ik_track {} {} {} {}{}{}{} w={}", rid, ik.id, ik.end_bone, tgt_s, off_s, pole_s, ch_s, fmt_f(ik.weight)));
                }
            }
            for sp in &rig.springs {
                lines.push(format!("spring_bone {} {} stiff={} damp={} grav={} max={}", rid, sp.bone, fmt_f(sp.stiffness), fmt_f(sp.damping), fmt_f(sp.gravity), fmt_f(sp.max_deg)));
            }
            for la in &rig.look_ats {
                lines.push(format!("look_at {} {} {} w={} max={}", rid, la.bone, la.target, fmt_f(la.weight), fmt_f(la.max_deg)));
            }
        }
        for l in &self.state.lights {
            let mut s = format!("light {} {} @{} c={} i={}", l.id, l.kind, fmt_v3(l.pos), l.color, fmt_f(l.intensity));
            if l.kind == "area" || l.kind == "spot" {
                s.push_str(&format!(" -> {} size={} angle={}", fmt_v3(l.target), fmt_f(l.size), fmt_f(l.angle)));
            }
            lines.push(s);
        }
        for (cname, clip) in &self.state.clips {
            lines.push(format!("clip {} dur={}", cname, fmt_f(clip.duration)));
            for tr in &clip.tracks {
                for k in &tr.keys {
                    let tan_s = k.tangents.map(|[x1, y1, x2, y2]| {
                        format!(" tan={},{},{},{}", fmt_f(x1), fmt_f(y1), fmt_f(x2), fmt_f(y2))
                    }).unwrap_or_default();
                    lines.push(format!("key {} {} {} {} ease={}{}", tr.target, tr.prop, fmt_f(k.time), fmt_v3(k.value), k.ease, tan_s));
                }
            }
            for ev in &clip.events {
                lines.push(format!("event {} {} {} {}", cname, fmt_f(ev.time), ev.name, ev.arg));
            }
            for hs in &clip.hitstops {
                lines.push(format!("hitstop {} {} {} scale={}", cname, fmt_f(hs.time), fmt_f(hs.dur), fmt_f(hs.scale)));
            }
        }
        for st in &self.state.nla_strips {
            let mode = if st.additive { "add" } else { "override" };
            lines.push(format!(
                "nla add {} {} t={}..{} mask={} w={} fade_in={} fade_out={} scale={} mode={}",
                st.name, st.clip, fmt_f(st.start), fmt_f(st.end), st.mask, fmt_f(st.weight),
                fmt_f(st.fade_in), fmt_f(st.fade_out), fmt_f(st.scale), mode
            ));
        }
        for sw in &self.state.space_switches {
            lines.push(format!(
                "space_switch {} {} {} off={} rot={}",
                sw.obj_id, fmt_f(sw.time), sw.parent, fmt_v3(sw.offset_pos), fmt_v3(sw.offset_rot)
            ));
        }
        if !self.state.clips.is_empty() || !self.state.vfx_stacks.is_empty() || !self.state.nla_strips.is_empty() {
            lines.push(format!("timeline dur={} t={} clip={}", fmt_f(self.state.timeline.duration), fmt_f(self.state.timeline.time), self.state.timeline.active_clip));
        }
        if let Some(ref fg) = self.state.fog {
            if fg.far > fg.near + 0.01 {
                lines.push(format!("fog {} {} {}", fg.color, fmt_f(fg.near), fmt_f(fg.far)));
            } else {
                lines.push(format!("fog {} c={} h={}", fmt_f(fg.density), fg.color, fmt_f(fg.height)));
            }
        }
        let mut cam_line = format!(
            "cam @{} -> {} fov={}",
            fmt_v3(self.state.camera.pos),
            fmt_v3(self.state.camera.target),
            fmt_f(self.state.camera.fov)
        );
        if self.state.camera.dof > 0.001 { cam_line.push_str(&format!(" dof={}", fmt_f(self.state.camera.dof))); }
        if self.state.camera.roll.abs() > 0.01 { cam_line.push_str(&format!(" roll={}", fmt_f(self.state.camera.roll))); }
        if self.state.camera.ortho {
            cam_line.push_str(" ortho");
            if self.state.camera.ortho_height > 0.001 {
                cam_line.push_str(&format!(" height={}", fmt_f(self.state.camera.ortho_height)));
            }
        }
        lines.push(cam_line);
        if let Some(ref sh) = self.state.camera.shake {
            lines.push(format!("cam shake amp={} freq={} start={} dur={}", fmt_f(sh.amp), fmt_f(sh.freq), fmt_f(sh.start), fmt_f(sh.dur)));
        }
        lines.join("\n")
    }

    pub fn summarize(&self) -> String {
        self.summarize_with_dsl_len(None)
    }

    /// Compact summary capping `OBJS:` at 30 items (groups remaining objects by kind) for low-token MCP replies.
    pub fn summarize_compact(&self, dsl_len_opt: Option<usize>) -> String {
        self.summarize_mode(dsl_len_opt, Some(30))
    }

    pub fn summarize_with_dsl_len(&self, dsl_len_opt: Option<usize>) -> String {
        self.summarize_mode(dsl_len_opt, None)
    }

    fn summarize_mode(&self, dsl_len_opt: Option<usize>, max_objs: Option<usize>) -> String {
        let built = self.build_all_meshes();
        let mut verts = 0usize;
        let mut tris = 0usize;
        let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for (_, m, wm) in &built {
            verts += m.positions.len();
            tris += m.indices.len() / 3;
            if m.positions.is_empty() { continue; }
            let (lmin, lmax) = m.bounds();
            let xs = [lmin.x, lmax.x];
            let ys = [lmin.y, lmax.y];
            let zs = [lmin.z, lmax.z];
            for &x in &xs {
                for &y in &ys {
                    for &z in &zs {
                        let wp = wm.transform_point(Vec3::new(x, y, z));
                        bmin = bmin.min(wp);
                        bmax = bmax.max(wp);
                    }
                }
            }
        }
        let dsl_len = dsl_len_opt.unwrap_or_else(|| self.to_dsl().len());
        let dsl_tokens = (dsl_len / 4).max(1);
        let est_obj_tokens = (verts * 28 + tris * 16) / 4;

        let mut out = format!(
            "SCENE v={} env={} objs={} mats={} vfx={} rigs={} clips={} t={:.2}s verts={} tris={} dsl~{}tok (vs OBJ~{}tok)\n",
            self.state.version, self.state.env, self.state.objects.len(), self.state.materials.len(),
            self.state.vfx_stacks.len(), self.state.rigs.len(), self.state.clips.len(), self.state.timeline.time,
            verts, tris, dsl_tokens, est_obj_tokens
        );
        if !built.is_empty() {
            out.push_str(&format!("BOUNDS min=({}) max=({})\n", fmt_v3(bmin.to_arr()), fmt_v3(bmax.to_arr())));
        }
        out.push_str("OBJS:\n");
        let cap = max_objs.unwrap_or(usize::MAX);
        for o in self.state.objects.iter().take(cap) {
            let mods = if o.mods.is_empty() { String::new() } else { format!(" mods=[{}]", o.mods.join(",")) };
            let vis = if o.visible { "" } else { " [hidden]" };
            out.push_str(&format!(
                "- {}[{} {}] @({}) r({}) s({}) m={}{}{}\n",
                o.id, o.kind, o.params.join(","), fmt_v3(o.pos), fmt_v3(o.rot), fmt_v3(o.scale), o.material, mods, vis
            ));
        }
        if self.state.objects.len() > cap {
            let mut by_kind: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
            for o in self.state.objects.iter().skip(cap) {
                *by_kind.entry(o.kind.as_str()).or_insert(0) += 1;
            }
            let grouped: Vec<String> = by_kind.into_iter().map(|(k, n)| format!("{}x{}", n, k)).collect();
            out.push_str(&format!(
                "... +{} more objects ({})\n",
                self.state.objects.len() - cap,
                grouped.join(", ")
            ));
        }
        out.push_str("MATS: ");
        let mlist: Vec<String> = self
            .state
            .materials
            .values()
            .map(|m| {
                let t = m.texture.as_ref().map(|r| format!(" tex={}", r.kind)).unwrap_or_default();
                format!("{}({} r={} m={}{})", m.id, m.color, fmt_f(m.roughness), fmt_f(m.metallic), t)
            })
            .collect();
        out.push_str(&mlist.join(", "));
        out
    }
}

pub fn compact_spec_topic(topic: &str) -> &'static str {
    match topic.to_lowercase().as_str() {
        "core" => r#"# MeshForge Core DSL (~290 tok)
Commands separated by `;`/newline. Macros: `let x=expr`, `repeat N [i] { ... }` (`$i`,`$t`), `if <cond> { ... } [else { ... }]`, `macro name p1,p2 { ... }`, wildcards (`set arm_* m=gold`).
Anchors: `@x,y,z` | `@obj.top|bottom|left|right|front|back|center+dx,dy,dz` | `@obj.frac(fx,fy,fz)` | `@surf(obj,nx,ny,nz[,off])` | `@bone(rig:bone[,dx,dy,dz])`.
Syntax: `<prim> <id> [params] [@pos] [r=rx,ry,rz] [s=sx,sy,sz] [m=mat|#hex] [parent=id] [mod=spec]`.
Core Prims: box|rbox|sphere|cyl|rcyl|cone|torus|pipe|gear|capsule|loft|lathe|extrude2d|spline|sweep|plate|drape|membrane|hair_crown|hair_lock|anime_head|ribbon_curve|sdf|terrain|pivot.
Materials: `mat <id> #hex [r=0..1] [m=0..1] [cc=0..1] [sss=0..1] [sheen=0..1] [irid=0..1] [tr=0..1 ior=1.5] [tri=1] [edge=#hex:0.45] [cavity=#hex:0.5] [top=moss|#hex:0.6] [shade=pbr|toon|unlit] [outline=0.03] [e=#hex ei=2 bloom=0.5] [o=0..1] [tex=kind:#c1,#c2|graph:<l1>|<l2>|px:...|img:file.png]`.
Layout & Studio: `palette <name>`, `light <id> [dir|point|area|spot] @x,y,z [-> tx,ty,tz] [c=#hex i=1.5]`, `light_rig 3point|rembrandt|rim_hero|product_box|split_neon`, `snap <A> to <B> top|..`, `attach_surface <obj> on <tgt> dir=nx,ny,nz [off=0 parent=1]`, `ground <id|all>`, `stack <A> on <B>`, `align <A> <B> xz`, `mirror_obj/mirror_group`, `ring_array`, `scatter`, `cam auto|ortho [height=4]|persp`, `env studio|studio_dark|night|void [softbox=1.3 cyclorama=1 zenith=#.. horizon=#.. ground=#.. sun=x,y,z stars=.. nebula=.. clouds=.. moon=.. void=1 tonemap=agx|aces|neutral hdri=file.hdr]`.
Topics: `spec geo|mat|light|vfx|anim|ui|sfx|export|all`."#,
        "geo" => r#"# MeshForge Geo/Sculpt/Voxel/UV DSL
Syntax (ALWAYS `<prim> <id> [params] [@pos] [r=rx,ry,rz] [s=sx,sy,sz] [m=mat]`):
Prims: rbox <id> w,h,d,bev,seg | rcyl <id> [r=0.2 h=1 seg=16 | rt,rb,h,bev,seg] | torus <id> [R=0.6 r=0.2 seg=48 tube=12 | R,r,tube_seg,ring_seg] | pipe <id> ro,ri,h,seg | gear <id> [teeth=12 r=0.3 h=0.06 bore=0.1 spokes=5 bevel=0.008] | lathe <id> "r0,y0;r1,y1;..." seg | extrude2d <id> "x0,y0;..." depth | spline <id> "x,y,z,r|..." [rseg] | membrane <id> [span=1.6 h=0.85 arch=0.35 droop=0.12 camber=0.22 edge=scallop|feather|tatter|smooth ribs=4 tatter=0.32 side=l|r|both c1=#.. c2=#..] (3D curved cambered bat/demon/feathered wings, tattered cloaks, capes!) | hair_crown <id> [r=0.115 n=16 bangs=5 len=0.19 w=0.068 sweep=0.35 lift=0.55 split=0..1 c1=#.. c2=#..] (sculpted anime hair crown + bangs + optional two-tone split!) | anime_head <id> [r=0.11 h=0.14 jaw=0.5] (ortho front face UVs for `tex=anime_face:...`) | ribbon_curve <id> "x,y,z;..." [w=0.25 segs=36 up=0,0,1 crescent=0|1 twist=0 taper=1 double=1] | sweep <id> "x,y,z[,s,tw]|..." profile=ribbon|bevel|feather|crown|lens|rib|blade|diamond|hex|arch|star|c|circle [w=0.22 h=0.14 up=x,y,z roll=0 camber=0 twist=0 uv_repeat=1] (vertical +Y sweep defaults width `w` along +X, thickness `h` along +Z!) | plate <id> [w=0.34 h=0.30 thick=0.024 curve_x=70 curve_y=30 wt=1 wb=1 ridge=0 point=0 bev=0.008 rim_only=0|1 rim_w=0.022 rim_h=0.012 seg=14] (curved beveled armor/vehicle/shield shells; repeat with `rim_only=1` for flush contrasting border trim!) | drape <id> [wt=0.24 wb=0.28 h=0.42 thick=0.014 wrap=18 billow=16 pleats=4 fold=0.01 point=0 rim_only=0|1 rim_w=0.016 rim_h=0.005 seg=18] (draped/pleated cloth tabards, waist sashes `wrap=260..350`, banners, capes!) | loft <id> "z0:x,y;...|z1:..." subdivZ | sdf <id> "sym=x|sharp=1|sph:...|ell:...|box:x,y,z,hx,hy,hz,bev(half-extents!)|cap:...|s+0.2:..." res | arc_tube <id> rx,ry,a0,a1,r,aseg,rseg | foliage|armor_shell|cable.
Axes: cyl/rcyl/pipe/torus/lathe align along +Y (r=90,0,0 -> facing +Z); gear/extrude2d lie in XY with thickness along Z.
Mods: bevel:w,deg | bevel_round:w,seg | wnormals:deg | wrap_cyl:r[,y|x|z,scale] | chip:amt[,freq,seed] | subdiv:1,0.35 | solidify:t | remesh:res,iter | ffd:bulge|arch|pinch|wave,amt,y | shrinkwrap:target,off | curve_deform:... | panel_cut:... | symmetry_clip:x | coat:shape=strand|tuft|clump|spike|crystal|scale|leaf,n=500,len=0.14,w=0.04,droop=0.35,ny=-1,cluster=0,c1=#..,c2=#.. | uv:smart|box,s | decimate:ratio | cloth [pin=top|bot|left|right|corners collide=<tgt>] | wear:amt,#e,#c | rtao:amt,rays.
Sculpt/CSG/Voxel/UV: `brush <id> inflate|dent|smooth|grab @pos`, `bool union|sub|inter|remesh_sub A B [out] [res]`, `collider <obj> vhacd [max=8]`, `uv <obj> lscm [angle=66]` | `uv <obj> trim <i/n> [horiz=1]`, `decal <id> on <tgt> dir=nx,ny,nz [size=0.5 off=0.005 mat=..]`, `vox_merge`, `bake <low> [from <high>] maps=normal,ao,curv,thickness res=1024 samples=32`."#,
        "mat" | "material" | "materials" => r#"# MeshForge PBR Material & Procedural Texture DSL
Syntax: `mat <id> #hex [r=0..1] [m=0..1] [cc=0..1] [sss=0..1] [sheen=0..1] [irid=0..1] [tr=0..1 ior=1.5] [o=0..1] [tri=1] [edge=#hex:0.45] [cavity=#hex:0.55] [top=moss|snow|#hex:0.6] [cutout=scale,thresh] [tear=0..0.9] [e=#hex ei=2.0 bloom=0.5] [em_mask=high|low|edge:0.55] [fresnel=1.2] [fresnel_fade=1.6] [layer=-8..8] [shade=pbr|toon|unlit] [outline=0.03 outline_c=#hex outline_ei=2.5] [blend=opaque|alpha|add|refract|water] [ramp=#core,#mid,#edge] [ramp_mode=center_v|v|u|radial|fresnel] [scroll=du,dv] [clip_u=lo,hi | reveal=hi | wipe=lo] [fade_u=lo,hi] [fade_v=lo,hi] [fade_r=in,out] [streaks=freq,amt] [alpha_noise=scale,amt] [erode=amp,freq] [alpha_cut=thresh,soft] [uv_swap=1] [tex=...]`
Dual-Tone / Ink-Core Rim VFX: Either (a) `mat ink #030106 blend=alpha o=0.95 e=#a838ff ei=3.4 em_mask=edge layer=1 fade_v=0.32,0.32 alpha_noise=4.2,0.58` (pitch-black swirling shadow/ink core with glowing HDR neon-rim edges on ANY ribbon/sweep/flame!) OR (b) `mat bolt #030106 shade=unlit outline=0.016 outline_c=#a855f7 outline_ei=2.8 bloom=1.1` with `vfx_lightning ... solid=1`!
Volumetric Shafts & Tattered Cloth: `fresnel_fade=1.8` on any translucent `cone`/`cyl` fades silhouette edges to 0 for soft volumetric god-rays/mist beams! `cutout=7,0.32 tear=0.55` on any opaque PBR cloth/cape/flag/foliage carves real ragged torn edges & holes with full PBR lighting!
Translucent/VFX Optics: `blend=add|alpha` + `ramp=#ffffff,#00e0ff,#8833ff` (2-3 stop hot core -> mid -> outer glow on ANY ribbon/slash/ring/trail!) + `fade_u=0.65,0.08` (tail-to-head taper) + `fade_v=0.35,0.35` (ribbon edge feather) + `fade_r=0.25,0.35` (circular radial feather for planar `vfx_ring`/`vfx_quad` halos — zero square edges!) + `clip_u=0,1` (animate `key mat:<id> clip_u <t> 0,0 -> 0,1 -> 1,1` or `reveal`/`wipe` to progressively whip & dissolve sculpted slash arcs!) + `streaks=10,0.65` + `alpha_noise=4.5,0.65` + `scroll=-2.0,0`. Animate `key mat:<id> o|ei|e|c|clip_u|reveal|wipe <t> <val>` (`o=0` hides cleanly).
Auto Curvature Shading: `edge=#hex:amt` highlights & subtly polishes convex bevels/armor ridges/stone edges; `cavity=#hex:amt` darkens & roughens concave grooves/crevices automatically (0 manual bake needed).
Triplanar: Add `tri=1` on curved `lathe`/`sdf`/`sphere` meshes to prevent UV stretching or vertical stripes on `stone`/`brushed`/`wood`.
Textures: `tex=stone|brushed|metal|wood|bark|brick|marble|carbon|fabric|noise|checker|scales|nebula|water:#c1,#c2[,s=4,b=0.25]` | `tex=anime_face:skin=#..,iris=#..,iris_r=#..,sclera=#..,glow=0|1|r|l,pupil=round|slit,mouth=shout|grin|scowl|smile|neutral,brow=fierce|calm|shock,brow_c=#..,mark=none|cheek_r|cheek_l|scar_r|scar_l|under_eye|forehead,mark_c=#..,bang_sh=0..1` | `tex=graph:<gen>,c1=#..,c2=#..,s=..,warp=..,mask=fbm|ridged|mesh_curv|mesh_cav|mesh_ao|world_up|thickness,blend=mix|add|mul,ch=all|albedo|em|rough|...` | `tex=px:...` | `tex=img:file.png`."#,
        "light" | "lighting" | "env" => r#"# MeshForge Studio Lighting & Environment DSL
Studio Presets: `env studio` (bright studio cyclorama + softboxes) | `env studio_dark` (seamless dark charcoal-navy cyclorama + 4-panel studio softbox IBL + soft contact shadow — ideal for metallic hero renders!) | `env night|night_moon|cosmic_horizon|sunset|day|void`.
Parametric Env Overrides: `env [base] [softbox=0..2.5] [cyclorama=0|1] [void=0|1] [zenith=#..] [horizon=#..] [ground=#..] [key_c=#..] [rim_c=#..] [sun=x,y,z sun_c=#.. sun_i=..] [stars=..] [nebula=.. neb_c1=#.. neb_c2=#..] [clouds=..] [moon=..] [tonemap=aces|agx|neutral] [hdri=file.hdr]`.
Lights: `light <id> [dir|point|area|spot] @x,y,z [-> tx,ty,tz] [c=#hex] [i=1.5] [size=1.2] [angle=45]`, `light_rig 3point|rembrandt|rim_hero|product_box|split_neon`.
Atmospheric Fog & God-Rays: `fog #hex <near> <far>` (linear 0->100% distance fade into void/horizon, e.g. `fog #04060b 5.5 13.0` dissolves floor horizon seamlessly!) OR `fog <density=0.04> [#hex] [h=3.0]` (exponential distance + height mist; `fog off` clears). For soft volumetric overhead light shafts, pair a translucent `cone`/`cyl` with `mat shaft #9cb8ff blend=add o=0.14 fresnel_fade=2.0 fade_u=0.25,0.25 fade_v=0.25,0.25 layer=-1`!
Animated Lights: `key <lightId|light:id> i|pos|c <t> <val> [ease=..]` (e.g. flash a cyan impact point light only on beat 3!).
Note: First directional light (`dir`) casts the shadow map. Add `point` lights near emissive gems/eyes for colored local bounce!"#,
        "vfx" => r#"# MeshForge VFX & Particles DSL (100% Parametric Composable Primitives)
Live Motion Trails: `motion_trail <id> target=<obj|rig:bone> [t0=0.45 t1=0.95 fade_out=0.18] [window=0.22] [base=0,0.1,0] [tip=0,1.2,0] [taper=0.35] [steps=24] [mode=sweep|full] [m=mat]` (`t0`/`t1` + `fade_out` auto-retract & dissolve cleanly after `t1` with zero pop! Pair with `mat ... blend=add ramp=#fff,#22e0ff,#8833ff fade_u=0.65,0.08 fade_v=0.32,0.32 streaks=12,0.7 alpha_noise=4.5,0.5 scroll=-2,0`!).
3D VFX Primitives (all accept `@pos`, `r=rx,ry,rz`, `s=..`, `parent=..`, `m=mat` or inline `c=#hex ei=2 o=0.8 blend=add|alpha`):
- `ribbon_curve <id> "x,y,z;..." [w=0.35 segs=40 up=0,0,1 crescent=1 twist=0 taper=1 double=1 m=mat]` (arc-length Catmull-Rom smooth ribbon with `up=` normal lock & `crescent=1` asymmetric slash taper!)
- `sweep <id> "x,y,z[,scale,twist]|..." profile=ribbon w=0.45 h=0.06 up=0,0,1 m=mat` (custom 3D curved slash/energy ribbons with U=0..1 along arc, V=0..1 across width!)
- `vfx_mesh_slash <id> r=1.4 w=0.45 arc=190 thick=0.08 uv_scroll=1.8 seg=28`
- `vfx_lightning <id> [path="x0,y0,z0;x1,y1,z1;..." | a0=x,y,z a1=x,y,z] [w=0.04 jag=0.22 taper=0.55 branches=3 seg=16 flicker=16 seed=7 solid=0|1]` (`solid=1` watertight prism pairs with `outline=... outline_c=#hex outline_ei=2.8` for crisp black-core + glowing-rim anime lightning!)
- `vfx_ring <id> inner_r,outer_r,seg` (XZ planar disc/ring: pair with `ramp_mode=radial fade_r=0.25,0.35` for circular soft halos!) | `vfx_sigil <id> [r=1.5 points=8 rings=3 ticks=32 spikes=8 w=0.028 c1=#22e8ff c2=#ff3878 c3=#ffffff]` (vector-sharp parametric magic/sci-fi sigil with inscribed N-point star, concentric rings, radial rune ticks & compass spikes!) | `vfx_arc <id> [r=1.4 w=0.5 sweep=210 twist=20 seg=32 | r0,r1,sweep,twist,seg]`
- `vfx_tendril <id> [pts="x0,y0,z0|x1,y1,z1|..." | r=1.4] [bolts=16 w=0.025 jag=0.18 core=ink|bright|solid ink=0.65 sparks=64 c1=#.. c2=#.. c3=#..]` (full-RGB multi-branching energy/ink tendrils & sparks for ANY element!) | `vfx_ground_veins <id> [r=3.5 count=16 c1=#.. c2=#.. c3=#..]`
- `vfx_ribbon <id> "x0,y0,z0;x1,y1,z1;..." width twist_deg` OR `vfx_ribbon <id> <obj|rig:bone> [width] [trail_sec]`
- `vfx_beam <id> a0=x,y,z a1=x,y,z [curve0=0 curve1=0 w0=0.4 w1=0.06 tex_speed=1.6]`
- `vfx_trail <id> orbit=r,turns,speed,h [w0=0.2 w1=0.02]` | `vfx_orb <id> r=0.4 halo=1.35`
- `vfx_vortex_cone <id> r0=0.2 r1=1.1 h=2.0 uv_scroll=2` | `vfx_pillar <id> r=0.6 h=3.0` | `vfx_dome <id> r,h,seg,rings` | `vfx_cloud <id> r=1.2 lobes=14 detail=12 stretch=1.0 ring=0` (billowing 3D smoke/explosion mesh with core-heat vertex colors; pair with `blend=alpha vol=0.95 dissolve=..`) | `vfx_impact_lines <id> r_in=1.1 r_out=3.6 count=36 w=0.045 spread=0.72` (3D radiating sakuga speed/impact streaks!)
Compositor Post-FX: `post [clear] [streaks=0..3] [star=0..3] [thresh=0.85] [chroma=0..2] [radial_blur=0..1] [center=0.5,0.5] [vignette=0..1] [sat=1.0] [contrast=1.0]` (Blender-grade anamorphic lens flare streaks, star glare, radial impact zoom-blur & chromatic aberration!).
- `vfx_ground_crack <id> r=2.0 [inner_r=0.0] branches=8 w=0.04` (`inner_r=` starts cracks from an outer shockwave ring!) | `vfx_debris <id> count=12 r=0.6 speed=3 size=0.1` | `vfx_burst <id> count=24 speed=4 spread=60`
Particles: `emitter <id> [sparks|fire|smoke|charge|magic|vortex|burst|debris|snow] @pos [t0=0.45 t1=0.90 oneshot=1 prewarm=0] [count=48 shape=point|sphere|cone|ring rad=0.3 life=0.8 speed=2.4 radial=0 spread=65 grav=-2.0 floor_y=0.02 size=0.06,0.01 c1=#.. c2=#.. c3=#.. i=2.5 blend=add|alpha drag=1.4 pull=0 turb=0.4 vortex=2 bounce=0.5 stretch=2.2 orient=vel|star|smoke|shard|ground|cube|frame|orb curve=pop|bell|pulse parent=obj|rig:bone vfx=stk mesh=shard|rock|ember light=1.5]` (`orient=orb` = delicate glowing circular ember/mote; `vfx=` billboards auto-feather circular edges!).
Custom 2D/3D Shader Stack (zero templates needed): `vfx <id> new blend=add|alpha dur=1.4`; `vfx <id> add <layer> fbm|voronoi|cracks|slash|swirl|flames|smoke|bolt|ink|wisps|crescent|ring|rune|sparks|radial c1=#.. c2=#.. c3=#.. scale=2,2 pan=0,-1.5 rot=0 polar=0 warp=0.4 cel=0 curl=0.5 rim=0.8 i=1.5 o=1` -> attach via `mat <m> #ffffff vfx=<id> blend=add|alpha` on ANY `vfx_quad`, `vfx_ring`, `vfx_dome`, `ribbon_curve`, or `emitter`!"#,
        "anim" => r#"# MeshForge Rig & Anim DSL
Timeline: `clip <name> [dur=1.2]`, `timeline [t=0 dur=1.2 fps=30 clip=main]`.
Rigs & Custom Bones: `rig <id> humanoid|r6|r15|mixamo|quadruped|dragon|serpent|mech [h=1.8]` (or build custom skeletons via `rig <id> bone <name> <parent|none> hx,hy,hz tx,ty,tz` + `rig_mirror <id> [l2r|r2l]` for 1-line L/R bone & spring symmetry; note: `r15`/`humanoid` rest in A-pose; `-Y` limbs like `thigh`/`upper_arm`/`cape_*` pitch `-Z` on `+rx` while `+Y` `spine`/`chest` pitch `+Z` on `+rx`!), `limb <id> <rig:bone> w[,d] [shape=rbox|rcyl|capsule len=1.0 bevel=0.02 m=mat]`, `add_bone <rig> <name> <parent> <dx,dy,dz | hx,hy,hz tx,ty,tz>`, `bone_chain <rig> <prefix> <parent> <N> <dx,dy,dz> [start=@x,y,z spring=1]` (creates 1-indexed `<prefix>_1..<prefix>_N`!), `bind <obj|pat|all> <rig> [method=voxel_heat res=48] [bones=cape_*]`, `attach <obj|pat> <rig:bone> [keep]`, `parent <child|pat> <parent> [keep]`, `weight <obj> <rig:bone|auto>`.
IK/Physics: `ik <rig> <bone> @pos [pole=..]`, `kf <rig> <t> hand_r=@x,y,z|pole:px,py,pz|r:rx,ry,rz` (inline world-space 2-bone IK directly inside `kf` — solves shoulder+elbow automatically on top of torso pose!), `ik_track <rig> <id> <endBone> <@pos|objId|rig:bone|socketId> [off=dx,dy,dz pole=.. chain=2..12 w=1]`, `foot_lock <rig> [y=0 pin=1]`, `spring_bone <rig> <bone|pat> [stiff=1.2 damp=0.45 grav=0.3]`, `look_at`, `anim_phys <rig> [clip=..] [bal=1] [ballistic=1] [extract_root=1]`.
Keyframes: `kf <rig> <t> [ease=smooth] [tan=x1,y1,x2,y2] hips=p:0,-0.1,0|r:10,-40,0 chest=5,-20,0`, `key <obj|pat|@grp|rig:bone|rig:ik:id|mat:id|light:id|cam> <pos/p|rot/r|scale/s|opacity/o|vis|emissive/e|intensity/i|color/c|weight/wt|width/w|fov|roll|morph:name> <t> <val> [ease=smooth|linear|step|expo_out|back_out]`, `nla add <name> <clip> t=s..e [mask=all|upper|lower w=1 fade=0.15 mode=override|add]`, `morph_pack <obj> arkit15`, `lipsync <obj> <clip> "<text>" [t0=0 dur=2 blink=1]`.
Mocap & Constraints: `import_bvh <rig> <clip> <file.bvh> [scale=auto fps=30 new_rig=0 foot_lock=1 floor=0]`, `import_glb <prefix> <file.glb> [scale=1 rig=1 anim=1]`, `sim_rigid <pat> [clip=rigid dur=1.5 fps=30 g=-9.8 bounce=0.35 fric=0.6 floor=0 explode=0]`, `sim_cloth <obj> [clip=cloth dur=1.5 frames=12 pin=top|y>0.85 rig=<rig> wind=0,0,0 stiff=0.85 bend=0.35 floor=0]`, `space_switch <obj> <t> <world|obj|rig:bone> [keep=1]`, `driver <obj> morph:<name> from <rig:bone> rx|ry|rz [min=0 max=90 w0=0 w1=1]`.
Ops: `anim_edit mirror|retime|reverse|loop_fix|smooth|simplify|exaggerate|additive`, `anim_overlap`, `anim_retarget`, `bake_anim`, `seq`, `clip_blend`, `hitstop <clip> <t> <dur>`, `sfx_def <name> "<sfx dsl>"`, `sfx <t> <name> [vol=1 pan=0 pitch=1]`, `event <clip> <t> impact_frame|cam_shake|play_sfx <arg>`."#,
        "ui" => crate::ui_maker::UI_COMPACT_SPEC,
        "sfx" | "audio" => crate::sfx::SFX_COMPACT_SPEC,
        "export" => r#"# MeshForge Export & QA CLI
`meshforge exec "<dsl>" [-i in.mforge|-] [--var k=v] -o out.glb|fbx|obj|stl|vox|png|mforge [--res 768x768|--res 720 --height 720] [--time 0.5] [--aov wire|normal|depth|uv|clay|id|skeleton] [--pathtrace --samples 40] [--sheet]`
`meshforge render -i scene.mforge [--var k=v] -o out.png [--time 0.65] [--res 768x768] [--quality draft|high|ultra] [--aov ...]`
`meshforge query <ray|clearance|contacts|bones|rig_audit|vfx|obj|stats|invariants|section|craft|lint> [args...] [t=0.5|--time 0.5] [-i scene.mforge | --dsl "<dsl>"]` -> numeric JSON truth (<2ms; `query contacts [all|obj] [rig=hero] [penetrating=1] [limit=50]`; `query rig_audit`; `query vfx t=0.5`; `query obj <id|pat|all> t=0.6 [local=0,1.2,0]`).
`meshforge lint "<dsl>" [-i scene.mforge]` -> dry-run DSL validator JSON (errors + warnings!).
`meshforge qa-diff render.png ref.png [--heatmap diff.png]` -> JSON (SSIM, Delta-E, Silhouette IoU, Whiteout %, Palette Delta-E, fix_hints).
`meshforge filmstrip -i scene.mforge -o strip.png --cols 4 --rows 2 --cell 320 [--aspect 16:9 | --cell-h 180] [--times 0,0.33,0.66,1.0] [--no-labels] [--grid] [--ref ref.png]`
`meshforge gif -i scene.mforge -o loop.gif [--res W|WxH] [--aspect 16:9 | --h 360] [--frames 24] [--fps 16]`
`meshforge export-game <roblox|unity|godot|unreal> -i scene.mforge -o pack.zip`
`meshforge vfx-fluid <fire|smoke|explosion|plasma> -o prefix [--res 64 --cols 4 --rows 4 --cell 128]`
`meshforge ui-dsl <"dsl" | file.uidsl | -> [-i in.json|file.uidsl] [--var k=v] [--safe roblox|mobile|tv|all] [--autofix] -o ui.png --audit --strict --roblox ui.luau`
`meshforge sfx <"dsl" | file.sfx | preset> [--var k=v] -o out.wav [--variations N --autofix --audit --strict --spectrogram spec.png]` | `meshforge sfx-sync -i scene.mforge -o out_dir`
`meshforge init [dir] [--template scene|hud|vfx|sfx|game]` | `meshforge mcp-config [--client claude|cursor|vscode|generic] [--profile core|sfx|roblox|ui|all]` | `meshforge doctor`"#,
        _ => AI_COMPACT_SPEC,
    }
}

pub const AI_COMPACT_SPEC: &str = r#"# MeshForge Micro-DSL (~470 tokens)
Commands separated by `;` or newline. Supports `include "file.mforge"` (`include?` optional), `let x=expr` (`let?`/`param` default overridable via `--var`), `repeat N [i] { ... }` (`$i`, `$t`, `sin/cos/sqrt`), `macro name p1,p2 { ... }` + `call name ...`, wildcard IDs (`set wing_* m=gold`, `del tmp_*`), and relative anchors (`@body.top+0,0.2,0` for top|bottom|left|right|front|back|center).
Primitives: box|rbox|sphere|cyl|rcyl|cone|pyramid|torus|knot|plane|quad|pivot|capsule|ico|dodeca|ring|pipe|arc_tube|thread|lathe|extrude|extrude2d|tube|spline|sweep|spring|loft|sdf|terrain|gear|arch|stairs|text|text3d|hair_lock|ribbon_curve|anime_head|vox_hair|vox_pagoda|vfx_quad|vfx_arc|vfx_dome|vfx_cone|vfx_ring|vfx_sphere|vfx_ribbon|vfx_beam|vfx_trail|vfx_lightning|vfx_orb|vfx_burst|vfx_mesh|vfx_mesh_slash|vfx_vortex_cone|vfx_pillar|vfx_debris|vfx_ground_crack|vfx_vox_orb|vfx_vox_spiral|vfx_vox_plume|vfx_vox_debris|vfx_black_flash|vfx_crimson_pools
Anime Roblox VFX: `vfx_beam <id> a0=0,1,0 a1=0,1,3 curve0=0.8 curve1=-0.6 w0=0.4 w1=0.05 texture=rbxassetid://... texture_file=p.png tex_speed=2 blend=add|alpha c=#hex`, `vfx_ribbon <id> orbit_speed=4 r=0.7 taper=0.02 texture=...`, `vfx_ring <id> expand_from=0.3 expand_to=4.0 tilt=15,0,0`, `vfx_burst <id> count=32 speed=8 spread=65 velocity_parallel=true flipbook=4x4`, `vfx_mesh_slash|vfx_vortex_cone|vfx_pillar|vfx_dome <id> r=1.5 uv_scroll=2`, `vfx_debris <id> count=10 speed=4`, `vfx_ground_crack <id> r=2.2`, `fx_anime charge_orb|mach_beam|domain_horizon|spatial_tear|black_flash|slash_combo|hollow_purple|awakening_aura [prefix c1=#... c2=#... scale=1 t_fire=0.42 parent=@r6:RightHand]` (auto-wires procedural Sakuga VfxStacks!)
Timeline & Units: `units studs|meters`, `preset roblox_r6_studs` (auto sockets `@r6:RightHand|LeftHand|Chest|Head|Feet`), `scene_save|scene_load path.mf`, `import_poses <rig> <clip> '<poses_json>'`, `group @fx id1 id2...`, `key <id|pat|@group> <pos|rot|scale|width|opacity|color|intensity> <t> <v> [ease=quad_in|expo_out|back_out|step]`, `cam_fov <t> <fov> [dur]`, `hitstop <t> [dur=0.06] [scale=0.05]`, `sfx_def <name> "<sfx_dsl>"`, `sfx <t> <name> [vol=1 pan=0 pitch=1]`, `event <clip> <t> impact_frame #ffffff 0.065`
Orientation: +Y up, +Z front in MeshForge (auto-flipped to Roblox -Z front on export). torus/ring/vfx_ring spawn horizontal in XZ plane (r=90,0,0 for vertical).
Ref Guide: `ref_rig roblox_r6|roblox_r15|clear|fit` loads semi-transparent non-exportable R6/R15 body guide & reports exact Roblox `offsetCF` relative to Head/Torso/Arms.
Anime Hair/Ribbon: `hair_lock <id> "x0,y0,z0;x1,y1,z1;..." [w=0.14 t=0.07 sec=diamond|star|blade|tri tip=0.05 segs=16]`, `ribbon_curve <id> "pts..." [w=0.25 twist=0 taper=1]`
Cyl/Rcyl Params: `cyl <id> r h` (2 args = radius, height) OR `cyl <id> r_top,r_bot,h[,seg]` OR named `r=.. rt=.. rb=.. h=..`
SDF Extras: `"sym=x|sharp=1|shell:0.05|twist:30|bend:20|cyl:x,y,z,r,h,bev#hex|hex:x,y,z,r,h|ell:...#hex|s+0.2:cone:x,y,z,r,h@rx,ry,rz|s-0.1:plane:nx,ny,nz,d|noise:0.03,4"` (res up to 128 sparse-brick!)
Profile Sweep: `sweep <id> "x,y,z[,s[,twist]]|..." profile=bevel|feather|crown|lens|rib|rect|blade|diamond|hex|oct|arch|star|c|circle [w=0.22 h=0.14 up=x,y,z roll=0 camber=0 twist=0 closed=0]`
CAD Prims: `pipe <id> ro,ri,h[,seg]`, `gear <id> [teeth r h bore spokes | teeth=12 r=0.3 h=0.06 bore=0.1 spokes=5 bevel=0.008]`, `lathe <id> "r0,y0;..." seg`, `extrude2d <id> "x0,y0;..." depth`
Syntax: `<prim> <id> [params] [@x,y,z|@obj.top+dx,dy,dz] [r=rx,ry,rz] [s=sx,sy,sz] [m=mat|#hex] [parent=id] [mod=spec]`
AI Superpowers: `palette cyber|fantasy|scifi|gold_royal|dark_souls|pastel`, `mat_preset <id> gold_worn|steel_damascus|obsidian|skin_sss|velvet|leather|jade|neon_glass|bark_moss|ceramic|energy_core|rust_iron`, `kit <id> pauldron|helm|blade|shield|wheel|thruster|crystal|rock|pillar|panel|wing [@pos m=mat acc=mat glow=mat]`, `forge sword|katana|gun|shield|tower|tree|creature|character|building|vehicle|potion [seed=42 style=fantasy]`, `fx <id> fireball|slash_combo|portal|lightning_strike|ground_slam|laser_beam|holy_aura|blackhole|ice_nova [@x,y,z s=1 c1=#hex c2=#hex dur=2 shake=0.12]`, `snap <A> to <B> top|bottom|left|right|front|back|center [gap=0]`, `mirror_obj <src> <dst> [x]`, `mirror_group <pivot> <dst> [x]`, `along <spline> <src> <N> [align=1 scale_end=0.4]`, `ring_array <src> <N> [r=1.5]`, `cam auto [hero|front|side|top|icon]`
Modifiers (`mod <id|pat> <spec>`): `repair[:eps]|quad_smooth[:iters,crease]|retopo[:target=N,loops=1,crease=38]|bevel:0.04,32|wnormals:38|wrap_cyl:r[,y|x|z,scale]|chip:amt[,freq,seed]|rtao:0.8,24|ao:0.75|wear:0.6,#edge,#cav|grad:#bot,#top,y|coat:shape=strand|tuft|clump|spike|crystal|scale|leaf,n=500,len=0.14,w=0.04,droop=0.35,ny=-1,cluster=0,c1=#..,c2=#..|remesh:40,3|ffd:bulge|arch|pinch|wave,0.25,y|subdiv:1,0.35|solidify:0.08|wireframe:0.03|voxelize:0.14|decimate:0.5|cloth [pin=top|bot|left|right|corners collide=<tgt>]|uv:smart|uv:box,1|fix_winding|twist:deg,x|y|z|bend:deg,x|y|z|taper:f,x|y|z|noise:amp,freq,seed|inflate:amt|spherify:amt|flatten:y,0|mirror:x|array:n,dx,dy,dz,rx,ry,rz|flat|smooth|clear`
Sculpt Brush: `brush <id> inflate|dent|smooth|grab @x,y,z [r=0.35 s=0.08 sym=x]`
Game Ready: `collider <id|all> box|convex|vhacd [max=8]|trimesh|capsule|hitbox|hurtbox|navmesh`, `socket <id> @x,y,z [parent=obj|rig:bone]`, `morph <id> <name> inflate|squash|stretch|twist|damage|smile [amt]`, `morph_pack <id> arkit15`, `morph <id> smile=0.8`, `event <clip> <t> <name> [arg]`, `emitter <id> sparks|fire|smoke|charge|magic|vortex|burst|debris|snow @x,y,z [count=64 c1=#.. c2=#.. c3=#.. drag=1.2 pull=4 turb=0.4 vortex=2 bounce=0.5 stretch=2.4 orient=vel|star|smoke|shard|ground|cube|frame curve=pop|bell|pulse parent=obj|rig:bone vfx=stk mesh=shard|rock|ember light=2]`, `import <id> path.glb|path.obj`, `import_glb <prefix> path.glb [scale=1 rig=1 anim=1]`, `fracture <obj> [cells=8 seed=7 gap=0.015 explode=0]`, `sim_rigid <pat> [clip=rigid dur=1.5 g=-9.8 bounce=0.35 floor=0 explode=0]`, `sim_cloth <obj> [clip=cloth dur=1.5 frames=12 pin=top rig=<rig> wind=0,0,0 stiff=0.85 floor=0]`
CSG, Solid Modeling & Craftsmanship: `bool union|sub|inter <A> <B|b1,b2> [out] [at=x0,y0,z0|x1,y1,z1] [strict=1]` (f64 localized CSG; `_`-prefixed helpers excluded from render/export!), `bevel <id> vertical|top_rim|bottom_rim|outer_rim|sharp <w> [segs=3]`, `shell <id> <t> [open_top|front|none]`, `inset <id> <top|front|sides> <amt> [depth]`, `face_extrude <id> <top|front|sides> <dist>`, `bisect <id> <x|y|z|nx;ny;nz> <off> [keep_pos]`, `face_mat <id> <top|bottom|sides|front|back|bevel> <mat|#hex>`, `assert watertight|grounded|clearance|no_intersect|section_loops ...`, `ground <id|all|group|scene|each> [y]`, `stack <top> on <base> [gap]`, `align <id> <tgt> [x|y|z|xz]`, `fit <id> w,h,d`, `join <out> a,b`, `scatter <src> on <surf> N [seed]`
Materials: `mat <id> #hex [r=0..1] [m=0..1] [cc=0..1] [sss=0..1] [sheen=0..1] [irid=0..1] [tr=0..1 ior=1.5] [shade=pbr|toon|unlit] [outline=0.03] [bloom=0..3] [e=#hex ei=2] [o=0..1] [tri=1] [top=moss|snow|#hex:0.7] [edge=#hex:0.45] [cavity=#hex:0.5] [em_mask=high|low|edge:0.55] [tex=kind:#c1,#c2|graph:<gen>,c1=#..,c2=#..,s=..,warp=..,lo=..,hi=..,mask=fbm|mesh_curv|mesh_cav|mesh_ao|world_up|thickness,blend=mix|add|mul|screen,ch=all|albedo|em|rough|height|...|nebula|water|px:...|img:file.png] [vfx=stk blend=add|alpha|refract|water vol=0..1 dissolve=amt,freq,edge_w dissolve_c=#hex dissolve_i=3.5 soft=0.4 fresnel=1.8 refract=0.5 disp=0.05]`
Voxel & LEGO Forge: `vox_merge <out> <pat|*> [cell=0.05 ao=0.52 jitter=0.03 solid=1 greedy=1 bevel=0.08 split=1]`, `lego_merge <out> <pat|*> [cell=0.12 plate_y=0.72 studs=top|snot|front|sides|all|none seam=0.032 ao=0.48 jitter=0.032 solid=1 r=0.22 cc=0.55]`, `lego_leaf <id> [scale=1 fronds=4 droop=0.28 stalk=0.36 c=#hex]`, `lego_floor <id> [w=7 d=6 cell=0.16 moss=0.09 crumbs=0.35]`, `vox_grid <id> [cell=0.06]`, `vox_add|vox_carve|vox_paint`, `vox_mirror`, `vox_bevel`, `vox_stamp`, `.vox` I/O!
VFX & Rig: `vfx <id> template fireball|slash|portal|shockwave|lightning|aura|poison|blackhole|beam|holy_aura|ice_shatter|ground_slam|anime_tendrils|spatial_tear|black_flash|anime_ribbon|anime_ring|anime_bolt|anime_slash|anime_dome|anime_smoke` (layer props: `pat=ink|wisps|crescent|... cel=3 curl=0.6 con=1.4 rim=0.9 c3=#.. bb=1 tile=1`), `rig <id> humanoid|r15|mixamo|quadruped|dragon|winged|serpent|mech|auto_fit|skin dqs|lbs [h=1.8]`, `bind <obj|all> <rig>`, `weight <obj|pat> <rig:bone|auto>`, `attach <obj> <rig:bone> [keep]`, `pose <rig> <bone|mirror|reset> [r=rx,ry,rz p=dx,dy,dz s=sx,sy,sz]`, `ik <rig> <bone> @x,y,z [pole=px,py,pz]`, `ik_track <rig> <id> <bone> @x,y,z [pole=.. chain=2..12]`, `foot_lock <rig> [y=0 pin=1]`, `spring_bone <rig> <bone|pat> [stiff=1.2 damp=0.45 grav=0.3]`, `look_at <rig> <bone> <@pos|obj> [w=0.85]`, `follow_path <obj|cam> <spline> [t0=0 t1=2.4 bank=20]`
AAA Anim & Choreo: `kf <rig> <t> [ease=smooth] [tan=x1,y1,x2,y2] hips=p:0,-0.1,0|r:10,-40,0 chest=5,-20,0 arm_r=-120,10,30 head.s=1.1,0.9,1.1` (compact multi-bone pose block, semantic aliases), `import_bvh <rig> <clip> <file.bvh> [scale=auto fps=30 new_rig=0 foot_lock=1]`, `lipsync <obj> <clip> "<text>" [t0=0 dur=2 blink=1]`, `space_switch <obj> <t> <world|obj|rig:bone> [keep=1]`, `driver <obj> morph:<name> from <rig:bone> rx|ry|rz [min=0 max=90 w0=0 w1=1]`, `nla add <name> <clip> t=s..e [mask=all|upper|lower w=1 fade=0.15 mode=override|add] | nla clear`, `anim_edit mirror|retime|reverse|loop_fix|smooth|simplify|exaggerate|additive [clip] [args]`, `anim_overlap <rig> [chain=all|spine|arms|tail|wings delay=0.045 drag=1.15 breathe=0.6]`, `anim_retarget <out> <srcClip> <srcRig> <dstRig>`, `bake_anim <rig> [outClip fps=30 simplify=0.8]`, `act <rig> cleave|combo|cast|leap|roar|breath|fly|hover|stomp|tail_whip|patrol|duel|finisher [dur=1.6 hitstop=0.06]`, `pose_key <rig> ready|guard|crouch|coil|strike|follow_through|roar|victory|hover|dive|tpose <t> [ease=smooth]`, `anim_preset <rig> idle|walk|run|slash|combo|cast|jump|wave|fly|roar`, `seq <out> <c1->c2->c3> [blend=0.25]`, `clip_blend <out> <base> <over> [mask=upper_body|lower_body|wings|tail|all]`, `hitstop <clip> <t> <dur> [scale=0.05]`, `event <clip> <t> cam_shake|mat_pulse|spawn_vfx|footstep <arg>`, `key <obj|rig:bone|rig:ik:id|cam|mat:id|light:id> <pos|rot|scale|target|fov|roll|emissive|opacity|color|intensity|morph:name> <t> <v> [tan=x1,y1,x2,y2]`
Scene: `move|rot|scale <id|pat> x,y,z`, `origin <id|pat> center|bottom|top|left|right|front|back`, `clone <src> <new> [@pos]`, `del|hide|show <id|pat>`, `parent <c|pat> <p>`, `attach_surface <obj> on <tgt> dir=nx,ny,nz`, `uv <obj> lscm|trim`, `decal <id> on <tgt> dir=nx,ny,nz`, `anim_phys <rig> [bal=1 ballistic=1 extract_root=1]`, `budget roblox|mobile|unity|ue5`, `checkpoint|rollback <name>`, `light`, `light_rig 3point|rembrandt|rim_hero|product_box|split_neon`, `fog`, `cam @x,y,z -> tx,ty,tz [fov=45|ortho height=4|persp]`, `env studio|studio_dark|night|night_moon|cosmic_horizon|void [softbox=1.3 cyclorama=1 zenith=#.. horizon=#.. ground=#.. sun=x,y,z sun_c=#.. sun_i=.. stars=.. nebula=.. neb_c1=#.. neb_c2=#.. clouds=.. cloud_h=.. moon=.. void=1 tonemap=agx|aces|neutral hdri=file.hdr]`, `preset <name>`, `clear`, `undo`, `redo`."#;


pub(super) fn split_statements(script: &str) -> Vec<String> {
    super::dsl_macro::split_top_level(script)
}

pub(super) fn tokenize(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote_char: Option<char> = None;
    let mut paren_depth = 0usize;
    for ch in line.chars() {
        if let Some(q) = quote_char {
            if ch == q {
                quote_char = None;
            } else {
                cur.push(ch);
            }
        } else if ch == '"' || ch == '\'' {
            quote_char = Some(ch);
        } else if ch == '(' {
            paren_depth += 1;
            cur.push(ch);
        } else if ch == ')' && paren_depth > 0 {
            paren_depth -= 1;
            cur.push(ch);
        } else if ch.is_whitespace() && paren_depth == 0 {
            if !cur.is_empty() { out.push(std::mem::take(&mut cur)); }
        } else if ch.is_whitespace() && paren_depth > 0 {
            // Strip cosmetic whitespace inside parenthesized math expressions like `@($x + 0.5),1,0`
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() { out.push(cur); }
    out
}

pub(super) fn parse_vec3(s: &str) -> [f32; 3] {
    let p: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    [p.first().copied().unwrap_or(0.0), p.get(1).copied().unwrap_or(0.0), p.get(2).copied().unwrap_or(0.0)]
}

pub(super) fn parse_scale3(s: &str) -> [f32; 3] {
    let p: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    if p.len() == 1 { [p[0], p[0], p[0]] }
    else { [p.first().copied().unwrap_or(1.0), p.get(1).copied().unwrap_or(1.0), p.get(2).copied().unwrap_or(1.0)] }
}

pub(super) fn fmt_f(v: f32) -> String {
    let s = format!("{:.2}", v);
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() { "0".into() } else { trimmed.into() }
}

pub(super) fn fmt_v3(v: [f32; 3]) -> String {
    format!("{},{},{}", fmt_f(v[0]), fmt_f(v[1]), fmt_f(v[2]))
}

/// Catmull-Rom 2x-subdivided dual-rail motion-smear ribbon mesh (`u=0..1` tail->head, `v=0..1` base->tip).
fn catmull_rom_subdiv(pts: &[Vec3], sub: usize) -> Vec<Vec3> {
    let n = pts.len();
    if n < 2 || sub <= 1 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity((n - 1) * sub + 1);
    for i in 0..(n - 1) {
        let p0 = pts[i.saturating_sub(1)];
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = pts[(i + 2).min(n - 1)];
        for s in 0..sub {
            let t = s as f32 / sub as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let v = (p1 * 2.0
                + (p2 - p0) * t
                + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2
                + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * t3)
                * 0.5;
            out.push(v);
        }
    }
    out.push(*pts.last().unwrap());
    out
}

fn build_dual_rail_ribbon(base_pts: &[Vec3], tip_pts: &[Vec3], taper: f32) -> Mesh {
    let sb = catmull_rom_subdiv(base_pts, 2);
    let st = catmull_rom_subdiv(tip_pts, 2);
    let n = sb.len().min(st.len());
    let mut m = Mesh::default();
    if n < 2 {
        return m;
    }
    // Arc-length parameterization along the swept curve so fade_u always tapers smoothly
    // from the true visible trailing edge even under expo_out / back_out easing!
    let mut cum_len = vec![0.0f32; n];
    for i in 1..n {
        let d_tip = (st[i] - st[i - 1]).len();
        let d_base = (sb[i] - sb[i - 1]).len();
        cum_len[i] = cum_len[i - 1] + d_tip.max(d_base * 0.5);
    }
    let total_len = cum_len[n - 1].max(1e-5);
    let rows = 7usize; // cross-blade subdivisions for crisp color ramp, streak & fade interpolation
    for i in 0..n {
        let u_arc = (cum_len[i] / total_len).clamp(0.0, 1.0);
        let u_time = i as f32 / (n - 1) as f32;
        let u = u_arc * 0.85 + u_time * 0.15;
        // Organic curved crescent width taper at BOTH tail (u -> 0) and leading tip (u -> 1)
        let tail_k = (1.0 - (u / 0.55).clamp(0.0, 1.0)).powf(1.5) * taper.max(0.45);
        let head_k = ((u - 0.84) / 0.16).clamp(0.0, 1.0).powf(1.8) * 0.55;
        let b = sb[i] + (st[i] - sb[i]) * (tail_k * 0.90 + head_k * 0.62).clamp(0.0, 0.96);
        let t = st[i];
        let tang_u = if i + 1 < n { (st[i + 1] - st[i]).norm() } else { (st[i] - st[i - 1]).norm() };
        let tang_v = (t - b).norm();
        let mut nrm = tang_u.cross(tang_v);
        if nrm.len_sq() < 1e-6 {
            nrm = Vec3::new(0.0, 0.0, 1.0);
        } else {
            nrm = nrm.norm();
        }
        // Soft vertex-alpha feather at tail (u < 0.14) and leading edge (u > 0.94) eliminates hard rectangular cutoffs
        let tail_a = if u < 0.14 {
            let k = (u / 0.14).clamp(0.0, 1.0);
            k * k * (3.0 - 2.0 * k)
        } else {
            1.0
        };
        let head_a = if u > 0.94 {
            let k = ((1.0 - u) / 0.06).clamp(0.0, 1.0);
            k * k * (3.0 - 2.0 * k)
        } else {
            1.0
        };
        let end_a = tail_a * head_a;
        for r in 0..rows {
            let v = r as f32 / (rows - 1) as f32;
            let pos = b + (t - b) * v;
            m.positions.push(pos.to_arr());
            m.normals.push(nrm.to_arr());
            m.uvs.push([u, v]);
            m.colors.push([1.0, 1.0, 1.0, end_a]);
        }
    }
    for i in 0..(n - 1) {
        let row0 = (i * rows) as u32;
        let row1 = ((i + 1) * rows) as u32;
        for r in 0..(rows - 1) as u32 {
            let a = row0 + r;
            let b = row0 + r + 1;
            let c = row1 + r;
            let d = row1 + r + 1;
            m.indices.extend_from_slice(&[a, c, d, a, d, b]);
        }
    }
    m
}
