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
    fn synthesize_nla_clip_at(&self, t: f32, need_spring_history: bool) -> Option<AnimClip> {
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
            if let Some(v) = sample_prefixed_target(c, "mat:", &mat.id, "emissive", t) {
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

    /// Resolve emitter simulation time, syncing burst offset to matching `spawn_vfx` clip events if present.
    pub fn resolved_emitter_time_at(&self, em: &EmitterDef, t: f32) -> Option<f32> {
        if let Some(c) = self.active_clip() {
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
            let wm = self.world_matrix_at(target_ref, t);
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
    pub fn get_skin_weights(&self, obj: &SceneObject, mesh: &Mesh, rest_wm: Mat4, rig: &RigDef) -> Arc<SkinWeights> {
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
        let key = h.finish();
        if let Ok(c) = self.skin_cache.lock() {
            if let Some(hit) = c.get(&key) {
                return Arc::clone(hit);
            }
        }
        let sw = if let Some(grid_res) = vox_res {
            let mut world_m = mesh.clone();
            world_m.transform(rest_wm);
            Arc::new(compute_voxel_heat_skin_weights(&world_m, rig, grid_res))
        } else {
            Arc::new(compute_auto_skin_weights_for(Some(&obj.id), mesh, rest_wm, rig))
        };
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

    pub fn build_all_meshes_at(&self, t: f32) -> Vec<(&SceneObject, Arc<Mesh>, Mat4)> {
        let has_springs = self.state.rigs.values().any(|r| !r.springs.is_empty());
        let nla_clip = self.synthesize_nla_clip_at(t, has_springs);
        let clip = nla_clip.as_ref().or_else(|| self.active_clip());
        let obj_map: HashMap<&str, &SceneObject> =
            self.state.objects.iter().map(|o| (o.id.as_str(), o)).collect();
        let mut rig_skins: HashMap<&str, Vec<Mat4>> = HashMap::with_capacity(self.state.rigs.len());
        let mut rig_world_poses: HashMap<&str, Vec<Mat4>> = HashMap::with_capacity(self.state.rigs.len());
        let mut obj_to_rig: HashMap<&str, &RigDef> = HashMap::new();
        for (rid, rig) in &self.state.rigs {
            let mut look_targets: HashMap<String, Vec3> = HashMap::new();
            for la in &rig.look_ats {
                if let Some(rest) = la.target.strip_prefix('@') {
                    look_targets.insert(la.target.clone(), Vec3::from_arr(parse_vec3(rest)));
                } else if let Some(wp) = self.resolve_anchor_world_pos_at(&la.target, t) {
                    look_targets.insert(la.target.clone(), wp);
                }
            }
            let (world_pose, _, skin_mats) = rig.compute_pose_matrices_with_targets(clip, t, &look_targets);
            rig_world_poses.insert(rid.as_str(), world_pose);
            rig_skins.insert(rid.as_str(), skin_mats);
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
                && obj.params.iter().any(|p| p.starts_with("orbit_speed=") || p.starts_with("orbit=") || p.starts_with("taper="))
            {
                let m = Arc::new(crate::mesh::make_vfx_trail_helix(&obj.params, t));
                let wm = self.world_matrix_with_map(&obj.id, t, clip, &obj_map, Some(&rig_world_poses));
                out.push((obj, m, wm));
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
        if !self.state.env_def.tonemap.is_empty() {
            env_line.push_str(&format!(" tonemap={}", self.state.env_def.tonemap));
        }
        if !self.state.env_def.hdri_path.is_empty() {
            env_line.push_str(&format!(" hdri=\"{}\"", self.state.env_def.hdri_path));
        }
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
            if (mat.bloom - 1.0).abs() > 0.01 { s.push_str(&format!(" bloom={}", fmt_f(mat.bloom))); }
            if mat.triplanar { s.push_str(" tri=1"); }
            if let Some(ref tc) = mat.top_color { s.push_str(&format!(" top={}:{}", tc, fmt_f(mat.top_amount))); }
            if let Some(ref cc) = mat.cavity_color { s.push_str(&format!(" cavity={}:{}", cc, fmt_f(mat.cavity_amount))); }
            if let Some(ref em) = mat.em_mask { s.push_str(&format!(" em_mask={}:{}", em, fmt_f(mat.em_thresh))); }
            if let Some(ref tex) = mat.texture { s.push_str(&format!(" tex={}", tex.format_compact())); }
            if let Some(ref vfx) = mat.vfx { s.push_str(&format!(" vfx={} blend={}", vfx, mat.blend)); }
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
                } else if o.params.iter().any(|p| p.contains(';')) {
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
                    lines.push(format!("ik_track {} {} {} @{}{}{} w={}", rid, ik.id, ik.end_bone, fmt_v3(ik.target), pole_s, ch_s, fmt_f(ik.weight)));
                }
            }
            for sp in &rig.springs {
                lines.push(format!("spring_bone {} {} stiff={} damp={} grav={} max={}", rid, sp.bone, fmt_f(sp.stiffness), fmt_f(sp.damping), fmt_f(sp.gravity), fmt_f(sp.max_deg)));
            }
            for la in &rig.look_ats {
                lines.push(format!("look_at {} {} {} w={} max={}", rid, la.bone, la.target, fmt_f(la.weight), fmt_f(la.max_deg)));
            }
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
        if !self.state.clips.is_empty() || !self.state.vfx_stacks.is_empty() || !self.state.nla_strips.is_empty() {
            lines.push(format!("timeline dur={} t={} clip={}", fmt_f(self.state.timeline.duration), fmt_f(self.state.timeline.time), self.state.timeline.active_clip));
        }
        for l in &self.state.lights {
            let mut s = format!("light {} {} @{} c={} i={}", l.id, l.kind, fmt_v3(l.pos), l.color, fmt_f(l.intensity));
            if l.kind == "area" || l.kind == "spot" {
                s.push_str(&format!(" -> {} size={} angle={}", fmt_v3(l.target), fmt_f(l.size), fmt_f(l.angle)));
            }
            lines.push(s);
        }
        if let Some(ref fg) = self.state.fog {
            lines.push(format!("fog {} c={} h={}", fmt_f(fg.density), fg.color, fmt_f(fg.height)));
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
        "core" => r#"# MeshForge Core DSL (~260 tok)
Commands separated by `;`/newline. Macros: `let x=expr`, `repeat N [i] { ... }` (`$i`,`$t`), `macro name p1,p2 { ... }`, wildcards (`set arm_* m=gold`).
Anchors: `@x,y,z` | `@obj.top|bottom|left|right|front|back|center+dx,dy,dz` | `@obj.frac(fx,fy,fz)` | `@surf(obj,nx,ny,nz[,off])` | `@bone(rig:bone[,dx,dy,dz])`.
Syntax: `<prim> <id> [params] [@pos] [r=rx,ry,rz] [s=sx,sy,sz] [m=mat|#hex] [parent=id] [mod=spec]`.
Core Prims: box|rbox|sphere|cyl|rcyl|cone|torus|capsule|loft|spline|sweep|sdf|terrain|pivot|hair_lock|ribbon_curve.
Materials: `mat <id> #hex [r=0..1] [m=0..1] [cc=0..1] [sss=0..1] [sheen=0..1] [irid=0..1] [tr=0..1 ior=1.5] [shade=pbr|toon|unlit] [outline=0.03] [e=#hex ei=2] [o=0..1] [tex=kind:#c1,#c2|px:...|img:file.png]`.
Layout: `palette <name>`, `light_rig 3point|rembrandt|rim_hero|product_box|split_neon`, `snap <A> to <B> top|..`, `attach_surface <obj> on <tgt> dir=nx,ny,nz [off=0 parent=1]`, `ground <id|all>`, `stack <A> on <B>`, `align <A> <B> xz`, `mirror_obj/mirror_group`, `ring_array`, `scatter`, `checkpoint/rollback <name>`, `budget roblox|mobile|unity|ue5`, `cam auto|ortho [height=4]|persp`, `env studio|night|void [tonemap=agx|aces|neutral] [hdri=file.hdr]`.
Topics: `spec geo|vfx|anim|ui|export|all`."#,
        "geo" => r#"# MeshForge Geo/Sculpt/Voxel/UV DSL
Prims: rbox w,h,d,bev,seg | rcyl rt,rb,h,bev,seg | spline "x,y,z,r|..." | sweep "x,y,z[,s,tw]|..." profile=bevel|blade|diamond|hex|arch|star|c|circle | loft "z0:x,y;...|z1:..." subdivZ | sdf "sym=x|sharp=1|sph:...|ell:...|cap:...|s+0.2:..." res | foliage|armor_shell|cable.
Mods: bevel:w,deg | bevel_round:w,seg | wnormals:deg | subdiv:1,0.35 | solidify:t | remesh:res,iter | ffd:bulge|arch|pinch|wave,amt,y | shrinkwrap:target,off | curve_deform:... | panel_cut:... | symmetry_clip:x | uv:smart|box,s | decimate:ratio | cloth [pin=top|bot|left|right|corners collide=<tgt>] | wear:amt,#e,#c | rtao:amt,rays.
Sculpt/CSG/Voxel/UV: `brush <id> inflate|dent|smooth|grab @pos`, `bool union|sub|inter|remesh_sub A B [out] [res]`, `collider <obj> vhacd [max=8]`, `uv <obj> lscm [angle=66]` | `uv <obj> trim <i/n> [horiz=1]`, `decal <id> on <tgt> dir=nx,ny,nz [size=0.5 off=0.005 mat=..]`, `vox_merge`, `bake <low> [from <high>] maps=normal,ao,curv,thickness res=1024 samples=32`."#,
        "vfx" => r#"# MeshForge VFX & Particles DSL
Blueprints: `fx <id> fireball|slash_combo|portal|lightning_strike|ground_slam|laser_beam|holy_aura|blackhole|ice_nova`, `fx_anime charge_orb|mach_beam|domain_horizon|spatial_tear|black_flash|slash_combo|hollow_purple|awakening_aura [prefix c1=#.. c2=#.. scale=1]`.
Meshes: vfx_beam, vfx_trail, vfx_ribbon, vfx_ring, vfx_burst, vfx_lightning, vfx_orb, vfx_mesh_slash, vfx_vortex_cone, vfx_pillar, vfx_debris, vfx_ground_crack, vfx_vox_orb|spiral|plume|debris, vfx_black_flash, vfx_crimson_pools.
Particles: `emitter <id> sparks|fire|smoke|charge|magic|vortex|burst|debris|snow @pos [count=64 c1=#.. c2=#.. c3=#.. drag=1.2 pull=4 turb=0.4 vortex=2 bounce=0.5 orient=vel|star|smoke|shard|ground|cube|frame|ribbon curve=pop|bell|pulse parent=obj|rig:bone vfx=stk mesh=shard|rock|ember]`.
VFX Stack: `vfx <id> template <name>` + layer `pat=fbm|voronoi|slash|swirl|flames|bolt|ink|wisps|crescent cel=3 curl=0.6 rim=0.9 tile=1`."#,
        "anim" => r#"# MeshForge Rig & Anim DSL
Rigs: `rig <id> humanoid|r6|r15|mixamo|quadruped|dragon|serpent|mech [h=1.8]`, `bind <obj|all> <rig> [method=voxel_heat res=48]`, `attach <obj> <rig:bone> [keep]`, `weight <obj> <rig:bone|auto>`.
IK/Physics: `ik <rig> <bone> @pos [pole=..]`, `ik_track`, `foot_lock`, `spring_bone`, `look_at`, `anim_phys <rig> [clip=..] [bal=1] [ballistic=1] [extract_root=1]`.
Keyframes: `kf <rig> <t> [ease=smooth] [tan=x1,y1,x2,y2] hips=p:0,-0.1,0|r:10,-40,0 chest=5,-20,0`, `pose_key <rig> ready|guard|crouch|strike|roar|victory <t>`, `anim_preset <rig> idle|walk|run|slash|combo|cast|jump|wave|dance`, `act <rig> cleave|combo|cast|leap|roar`, `nla add <name> <clip> t=s..e [mask=all|upper|lower w=1 fade=0.15 mode=override|add] | nla clear`, `morph_pack <obj> arkit15; morph <obj> smile=0.8`, `lipsync <obj> <clip> "<text>" [t0=0 dur=2 blink=1]`.
Mocap & Constraints: `import_bvh <rig> <clip> <file.bvh> [scale=auto fps=30 new_rig=0]`, `space_switch <obj> <t> <world|obj|rig:bone> [keep=1]`, `driver <obj> morph:<name> from <rig:bone> rx|ry|rz [min=0 max=90 w0=0 w1=1]`.
Ops: `anim_edit mirror|retime|reverse|loop_fix|smooth|simplify|exaggerate|additive`, `anim_overlap`, `anim_retarget`, `bake_anim`, `seq`, `clip_blend`, `hitstop <clip> <t> <dur>`, `event <clip> <t> impact_frame|cam_shake|sfx <arg>`."#,
        "ui" => crate::ui_maker::UI_COMPACT_SPEC,
        "export" => r#"# MeshForge Export & QA CLI
`meshforge exec "<dsl>" -o out.glb|fbx|obj|stl|vox|png|mforge [--res 720] [--aov wire|normal|depth|uv|clay|id|skeleton] [--pathtrace --samples 40] [--sheet]`
`meshforge query <ray|clearance|contacts|bones|stats|lint> [args...] [-i scene.mforge | --dsl "<dsl>"]` -> numeric JSON truth (<2ms).
`meshforge lint "<dsl>" [-i scene.mforge]` -> dry-run DSL validator JSON.
`meshforge qa-diff render.png ref.png [--heatmap diff.png]` -> JSON (SSIM, Delta-E, Silhouette IoU, Whiteout %, Palette Delta-E, fix_hints).
`meshforge filmstrip -i scene.mforge -o strip.png --cols 4 --rows 2 --ref ref.png`
`meshforge export-game <roblox|unity|godot|unreal> -i scene.mforge -o pack.zip`
`meshforge vfx-fluid <fire|smoke|explosion|plasma> -o prefix [--res 64 --cols 4 --rows 4 --cell 128]`
`meshforge ui-dsl "<dsl>" -o ui.png --audit --roblox ui.luau`"#,
        _ => AI_COMPACT_SPEC,
    }
}

pub const AI_COMPACT_SPEC: &str = r#"# MeshForge Micro-DSL (~470 tokens)
Commands separated by `;` or newline. Supports `let x=expr`, `repeat N [i] { ... }` (`$i`, `$t`, `sin/cos/sqrt`), `macro name p1,p2 { ... }` + `call name ...`, wildcard IDs (`set wing_* m=gold`, `del tmp_*`), and relative anchors (`@body.top+0,0.2,0` for top|bottom|left|right|front|back|center).
Primitives: box|rbox|sphere|cyl|rcyl|cone|pyramid|torus|knot|plane|quad|pivot|capsule|ico|dodeca|ring|pipe|arc_tube|thread|lathe|extrude|extrude2d|tube|spline|sweep|spring|loft|sdf|terrain|gear|arch|stairs|text|text3d|hair_lock|ribbon_curve|anime_head|vox_hair|vox_pagoda|vfx_quad|vfx_arc|vfx_dome|vfx_cone|vfx_ring|vfx_sphere|vfx_ribbon|vfx_beam|vfx_trail|vfx_lightning|vfx_orb|vfx_burst|vfx_mesh|vfx_mesh_slash|vfx_vortex_cone|vfx_pillar|vfx_debris|vfx_ground_crack|vfx_vox_orb|vfx_vox_spiral|vfx_vox_plume|vfx_vox_debris|vfx_black_flash|vfx_crimson_pools
Anime Roblox VFX: `vfx_beam <id> a0=0,1,0 a1=0,1,3 curve0=0.8 curve1=-0.6 w0=0.4 w1=0.05 texture=rbxassetid://... texture_file=p.png tex_speed=2 blend=add|alpha c=#hex`, `vfx_ribbon <id> orbit_speed=4 r=0.7 taper=0.02 texture=...`, `vfx_ring <id> expand_from=0.3 expand_to=4.0 tilt=15,0,0`, `vfx_burst <id> count=32 speed=8 spread=65 velocity_parallel=true flipbook=4x4`, `vfx_mesh_slash|vfx_vortex_cone|vfx_pillar|vfx_dome <id> r=1.5 uv_scroll=2`, `vfx_debris <id> count=10 speed=4`, `vfx_ground_crack <id> r=2.2`, `fx_anime charge_orb|mach_beam|domain_horizon|spatial_tear|black_flash|slash_combo|hollow_purple|awakening_aura [prefix c1=#... c2=#... scale=1 t_fire=0.42 parent=@r6:RightHand]` (auto-wires procedural Sakuga VfxStacks!)
Timeline & Units: `units studs|meters`, `preset roblox_r6_studs` (auto sockets `@r6:RightHand|LeftHand|Chest|Head|Feet`), `scene_save|scene_load path.mf`, `import_poses <rig> <clip> '<poses_json>'`, `group @fx id1 id2...`, `key <id|pat|@group> <pos|rot|scale|width|opacity|color|intensity> <t> <v> [ease=quad_in|expo_out|back_out|step]`, `cam_fov <t> <fov> [dur]`, `hitstop <t> [dur=0.06] [scale=0.05]`, `sfx <t> <name>`, `event <clip> <t> impact_frame #ffffff 0.065`
Orientation: +Y up, +Z front in MeshForge (auto-flipped to Roblox -Z front on export). torus/ring/vfx_ring spawn horizontal in XZ plane (r=90,0,0 for vertical).
Ref Guide: `ref_rig roblox_r6|roblox_r15|clear|fit` loads semi-transparent non-exportable R6/R15 body guide & reports exact Roblox `offsetCF` relative to Head/Torso/Arms.
Anime Hair/Ribbon: `hair_lock <id> "x0,y0,z0;x1,y1,z1;..." [w=0.14 t=0.07 sec=diamond|star|blade|tri tip=0.05 segs=16]`, `ribbon_curve <id> "pts..." [w=0.25 twist=0 taper=1]`
Cyl/Rcyl Params: `cyl <id> r h` (2 args = radius, height) OR `cyl <id> r_top,r_bot,h[,seg]` OR named `r=.. rt=.. rb=.. h=..`
SDF Extras: `"sym=x|sharp=1|shell:0.05|twist:30|bend:20|cyl:x,y,z,r,h,bev#hex|hex:x,y,z,r,h|ell:...#hex|s+0.2:cone:x,y,z,r,h@rx,ry,rz|s-0.1:plane:nx,ny,nz,d|noise:0.03,4"` (res up to 128 sparse-brick!)
Profile Sweep: `sweep <id> "x,y,z[,s[,twist]]|..." profile=bevel|rect|blade|diamond|hex|oct|arch|star|c|circle [w=0.22 h=0.14 twist=0 closed=0]`
Syntax: `<prim> <id> [params] [@x,y,z|@obj.top+dx,dy,dz] [r=rx,ry,rz] [s=sx,sy,sz] [m=mat|#hex] [parent=id] [mod=spec]`
AI Superpowers: `palette cyber|fantasy|scifi|gold_royal|dark_souls|pastel`, `mat_preset <id> gold_worn|steel_damascus|obsidian|skin_sss|velvet|leather|jade|neon_glass|bark_moss|ceramic|energy_core|rust_iron`, `kit <id> pauldron|helm|blade|shield|wheel|thruster|crystal|rock|pillar|panel|wing [@pos m=mat acc=mat glow=mat]`, `forge sword|katana|gun|shield|tower|tree|creature|character|building|vehicle|potion [seed=42 style=fantasy]`, `fx <id> fireball|slash_combo|portal|lightning_strike|ground_slam|laser_beam|holy_aura|blackhole|ice_nova [@x,y,z s=1 c1=#hex c2=#hex dur=2 shake=0.12]`, `snap <A> to <B> top|bottom|left|right|front|back|center [gap=0]`, `mirror_obj <src> <dst> [x]`, `mirror_group <pivot> <dst> [x]`, `along <spline> <src> <N> [align=1 scale_end=0.4]`, `ring_array <src> <N> [r=1.5]`, `cam auto [hero|front|side|top|icon]`
Modifiers (`mod <id|pat> <spec>`): `bevel:0.04,32|wnormals:38|rtao:0.8,24|ao:0.75|wear:0.6,#edge,#cav|grad:#bot,#top,y|remesh:40,3|ffd:bulge|arch|pinch|wave,0.25,y|subdiv:1,0.35|solidify:0.08|wireframe:0.03|voxelize:0.14|decimate:0.5|cloth [pin=top|bot|left|right|corners collide=<tgt>]|uv:smart|uv:box,1|fix_winding|twist:deg,x|y|z|bend:deg,x|y|z|taper:f,x|y|z|noise:amp,freq,seed|inflate:amt|spherify:amt|flatten:y,0|mirror:x|array:n,dx,dy,dz,rx,ry,rz|flat|smooth|clear`
Sculpt Brush: `brush <id> inflate|dent|smooth|grab @x,y,z [r=0.35 s=0.08 sym=x]`
Game Ready: `collider <id|all> box|convex|vhacd [max=8]|trimesh|capsule|hitbox|hurtbox|navmesh`, `socket <id> @x,y,z [parent=obj|rig:bone]`, `morph <id> <name> inflate|squash|stretch|twist|damage|smile [amt]`, `morph_pack <id> arkit15`, `morph <id> smile=0.8`, `event <clip> <t> <name> [arg]`, `emitter <id> sparks|fire|smoke|charge|magic|vortex|burst|debris|snow @x,y,z [count=64 c1=#.. c2=#.. c3=#.. drag=1.2 pull=4 turb=0.4 vortex=2 bounce=0.5 stretch=2.4 orient=vel|star|smoke|shard|ground|cube|frame curve=pop|bell|pulse parent=obj|rig:bone vfx=stk mesh=shard|rock|ember light=2]`, `import <id> path.glb|path.obj`
CSG, Solid Modeling & Craftsmanship: `bool union|sub|inter <A> <B|b1,b2> [out] [at=x0,y0,z0|x1,y1,z1] [strict=1]` (f64 localized CSG; `_`-prefixed helpers excluded from render/export!), `bevel <id> vertical|top_rim|bottom_rim|outer_rim|sharp <w> [segs=3]`, `shell <id> <t> [open_top|front|none]`, `inset <id> <top|front|sides> <amt> [depth]`, `face_extrude <id> <top|front|sides> <dist>`, `bisect <id> <x|y|z|nx;ny;nz> <off> [keep_pos]`, `face_mat <id> <top|bottom|sides|front|back|bevel> <mat|#hex>`, `assert watertight|grounded|clearance|no_intersect|section_loops ...`, `ground <id|all|group|scene|each> [y]`, `stack <top> on <base> [gap]`, `align <id> <tgt> [x|y|z|xz]`, `fit <id> w,h,d`, `join <out> a,b`, `scatter <src> on <surf> N [seed]`
Materials: `mat <id> #hex [r=0..1] [m=0..1] [cc=0..1] [sss=0..1] [sheen=0..1] [irid=0..1] [tr=0..1 ior=1.5] [shade=pbr|toon|unlit] [outline=0.03] [bloom=0..3] [e=#hex ei=2] [o=0..1] [tri=1] [top=moss|snow|#hex:0.7] [cavity=#hex:0.5] [em_mask=high|low|edge:0.55] [tex=kind:#c1,#c2[,c3=#hex]|nebula|water|px:...|anime_face:style|img:file.png] [vfx=stk blend=add|alpha|refract|water soft=0.4 fresnel=1.8 refract=0.5 disp=0.05]`
Voxel & LEGO Forge: `vox_merge <out> <pat|*> [cell=0.05 ao=0.52 jitter=0.03 solid=1 greedy=1 bevel=0.08 split=1]`, `lego_merge <out> <pat|*> [cell=0.12 plate_y=0.72 studs=top|snot|front|sides|all|none seam=0.032 ao=0.48 jitter=0.032 solid=1 r=0.22 cc=0.55]`, `lego_leaf <id> [scale=1 fronds=4 droop=0.28 stalk=0.36 c=#hex]`, `lego_floor <id> [w=7 d=6 cell=0.16 moss=0.09 crumbs=0.35]`, `vox_grid <id> [cell=0.06]`, `vox_add|vox_carve|vox_paint`, `vox_mirror`, `vox_bevel`, `vox_stamp`, `.vox` I/O!
VFX & Rig: `vfx <id> template fireball|slash|portal|shockwave|lightning|aura|poison|blackhole|beam|holy_aura|ice_shatter|ground_slam|anime_tendrils|spatial_tear|black_flash|anime_ribbon|anime_ring|anime_bolt|anime_slash|anime_dome|anime_smoke` (layer props: `pat=ink|wisps|crescent|... cel=3 curl=0.6 con=1.4 rim=0.9 c3=#.. bb=1 tile=1`), `rig <id> humanoid|r15|mixamo|quadruped|dragon|winged|serpent|mech|auto_fit|skin dqs|lbs [h=1.8]`, `bind <obj|all> <rig>`, `weight <obj|pat> <rig:bone|auto>`, `attach <obj> <rig:bone> [keep]`, `pose <rig> <bone|mirror|reset> [r=rx,ry,rz p=dx,dy,dz s=sx,sy,sz]`, `ik <rig> <bone> @x,y,z [pole=px,py,pz]`, `ik_track <rig> <id> <bone> @x,y,z [pole=.. chain=2..12]`, `foot_lock <rig> [y=0 pin=1]`, `spring_bone <rig> <bone|pat> [stiff=1.2 damp=0.45 grav=0.3]`, `look_at <rig> <bone> <@pos|obj> [w=0.85]`, `follow_path <obj|cam> <spline> [t0=0 t1=2.4 bank=20]`
AAA Anim & Choreo: `kf <rig> <t> [ease=smooth] [tan=x1,y1,x2,y2] hips=p:0,-0.1,0|r:10,-40,0 chest=5,-20,0 arm_r=-120,10,30 head.s=1.1,0.9,1.1` (compact multi-bone pose block, semantic aliases), `import_bvh <rig> <clip> <file.bvh> [scale=auto fps=30 new_rig=0]`, `lipsync <obj> <clip> "<text>" [t0=0 dur=2 blink=1]`, `space_switch <obj> <t> <world|obj|rig:bone> [keep=1]`, `driver <obj> morph:<name> from <rig:bone> rx|ry|rz [min=0 max=90 w0=0 w1=1]`, `nla add <name> <clip> t=s..e [mask=all|upper|lower w=1 fade=0.15 mode=override|add] | nla clear`, `anim_edit mirror|retime|reverse|loop_fix|smooth|simplify|exaggerate|additive [clip] [args]`, `anim_overlap <rig> [chain=all|spine|arms|tail|wings delay=0.045 drag=1.15 breathe=0.6]`, `anim_retarget <out> <srcClip> <srcRig> <dstRig>`, `bake_anim <rig> [outClip fps=30 simplify=0.8]`, `act <rig> cleave|combo|cast|leap|roar|breath|fly|hover|stomp|tail_whip|patrol|duel|finisher [dur=1.6 hitstop=0.06]`, `pose_key <rig> ready|guard|crouch|coil|strike|follow_through|roar|victory|hover|dive|tpose <t> [ease=smooth]`, `anim_preset <rig> idle|walk|run|slash|combo|cast|jump|wave|fly|roar`, `seq <out> <c1->c2->c3> [blend=0.25]`, `clip_blend <out> <base> <over> [mask=upper_body|lower_body|wings|tail|all]`, `hitstop <clip> <t> <dur> [scale=0.05]`, `event <clip> <t> cam_shake|mat_pulse|spawn_vfx|footstep <arg>`, `key <obj|rig:bone|rig:ik:id|cam|mat:id|light:id> <pos|rot|scale|target|fov|roll|emissive|opacity|color|intensity|morph:name> <t> <v> [tan=x1,y1,x2,y2]`
Scene: `move|rot|scale <id|pat> x,y,z`, `clone <src> <new> [@pos]`, `del|hide|show <id|pat>`, `parent <c|pat> <p>`, `attach_surface <obj> on <tgt> dir=nx,ny,nz`, `uv <obj> lscm|trim`, `decal <id> on <tgt> dir=nx,ny,nz`, `anim_phys <rig> [bal=1 ballistic=1 extract_root=1]`, `budget roblox|mobile|unity|ue5`, `checkpoint|rollback <name>`, `light`, `light_rig 3point|rembrandt|rim_hero|product_box|split_neon`, `fog`, `cam @x,y,z -> tx,ty,tz [fov=45|ortho height=4|persp]`, `env studio|night|night_moon|cosmic_horizon|void [tonemap=agx|aces|neutral] [hdri=file.hdr]`, `preset <name>`, `clear`, `undo`, `redo`."#;


pub(super) fn split_statements(script: &str) -> Vec<String> {
    super::dsl_macro::split_top_level(script)
}

pub(super) fn tokenize(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote_char: Option<char> = None;
    for ch in line.chars() {
        if let Some(q) = quote_char {
            if ch == q {
                quote_char = None;
            } else {
                cur.push(ch);
            }
        } else if ch == '"' || ch == '\'' {
            quote_char = Some(ch);
        } else if ch.is_whitespace() {
            if !cur.is_empty() { out.push(std::mem::take(&mut cur)); }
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
