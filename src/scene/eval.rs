use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::anim::AnimClip;
use crate::math::{euler_deg_to_quat, mat4_from_tqs, quat_mul, Mat4, Vec3};
use crate::mesh::{apply_modifiers, create_primitive, Mesh};
use crate::particles::EmitterDef;
use crate::rig::{
    compute_auto_skin_weights_for, compute_voxel_heat_skin_weights, RigDef,
    SkinWeights,
};
use super::{LightDef, MaterialDef, MeshCacheKey, PostFxDef, SceneEngine, SceneObject};

fn sample_prefixed_target(clip: &AnimClip, prefix: &str, id: &str, prop: &str, t: f32) -> Option<[f32; 3]> {
    let tr = clip.tracks.iter().find(|tr| {
        tr.prop == prop
            && tr.target.strip_prefix(prefix).map(|rest| rest == id).unwrap_or(false)
    })?;
    Some(tr.sample(clip.remap_time(t)))
}

pub(super) fn sample_prefixed_prop(clip: &AnimClip, target: &str, prop_prefix: &str, name: &str, t: f32) -> Option<[f32; 3]> {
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

    /// Resolve compositor `PostFxDef` at time `t`, honoring keyframed `key post <prop> <t> <val>` tracks.
    pub fn resolved_post_at(&self, t: f32) -> PostFxDef {
        let mut p = self.state.post.clone();
        let nla_clip = self.synthesize_nla_clip_at(t, false);
        let Some(clip) = nla_clip.as_ref().or_else(|| self.active_clip()) else {
            return p;
        };
        if let Some(v) = clip.sample_target("post", "streaks", t) { p.glare_streaks = v[0].clamp(0.0, 3.0); }
        if let Some(v) = clip.sample_target("post", "star", t) { p.glare_star = v[0].clamp(0.0, 3.0); }
        if let Some(v) = clip.sample_target("post", "thresh", t) { p.glare_thresh = v[0].clamp(0.15, 4.0); }
        if let Some(v) = clip.sample_target("post", "chroma", t) { p.chroma = v[0].clamp(0.0, 2.0); }
        if let Some(v) = clip.sample_target("post", "radial_blur", t) { p.radial_blur = v[0].clamp(0.0, 1.0); }
        if let Some(v) = clip.sample_target("post", "vignette", t) { p.vignette = v[0].clamp(0.0, 1.0); }
        if let Some(v) = clip.sample_target("post", "sat", t) { p.saturation = v[0].clamp(0.0, 2.5); }
        if let Some(v) = clip.sample_target("post", "contrast", t) { p.contrast = v[0].clamp(0.4, 2.5); }
        if let Some(v) = clip.sample_target("post", "bloom_clamp", t) { p.bloom_clamp = v[0].clamp(0.2, 8.0); }
        if let Some(v) = clip.sample_target("post", "streaks_falloff", t) { p.streaks_falloff = v[0].clamp(0.25, 4.0); }
        if let Some(v) = clip.sample_target("post", "center", t) {
            p.blur_center = [v[0].clamp(0.0, 1.0), v[1].clamp(0.0, 1.0)];
        }
        p
    }

    /// Resolve an `EmitterDef` at time `t`, applying keyframed `rate`, `speed`, `size`, `turb`, and `intensity` tracks.
    pub fn resolved_emitter_at(&self, em: &EmitterDef, t: f32) -> EmitterDef {
        let mut out = em.clone();
        let nla_clip = self.synthesize_nla_clip_at(t, false);
        let Some(clip) = nla_clip.as_ref().or_else(|| self.active_clip()) else {
            return out;
        };
        let em_pref = format!("emitter:{}", em.id);
        let sample = |prop: &str| {
            clip.sample_target(&em_pref, prop, t)
                .or_else(|| clip.sample_target(&em.id, prop, t))
        };
        if let Some(v) = sample("rate") {
            let mult = v[0].max(0.0);
            out.count = ((em.count as f32) * mult).round().clamp(0.0, 2048.0) as u32;
        }
        if let Some(v) = sample("speed") { out.speed = v[0].max(0.0); }
        if let Some(v) = sample("size") {
            let s = v[0].max(0.001);
            let ratio = if em.size_start > 1e-4 { em.size_end / em.size_start } else { 0.25 };
            out.size_start = s;
            out.size_end = (s * ratio).max(0.001);
        }
        if let Some(v) = sample("turb") { out.turbulence = v[0].clamp(0.0, 5.0); }
        if let Some(v) = sample("intensity") { out.intensity = v[0].max(0.0); }
        out
    }

    /// Return the active `impact_frame` event arg (`#hex`, `bw`, `invert`) at time `t`, if any.
    pub fn active_impact_frame_at(&self, t: f32) -> Option<String> {
        let clip = self.active_clip()?;
        for ev in &clip.events {
            if ev.name.eq_ignore_ascii_case("impact_frame") {
                let mut parts = ev.arg.split(|c| c == ',' || c == ' ').filter(|s| !s.is_empty());
                let first = parts.next().unwrap_or("#ffffff");
                let dur = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.065).clamp(0.015, 0.5);
                if t >= ev.time && t <= ev.time + dur {
                    return Some(first.to_string());
                }
            }
        }
        None
    }

    /// Resolve camera `(pos, target, fov, roll_deg)` at time `t`, including keyframed tracks,
    /// `camera.shake`, AND live `cam_shake` AnimClip events!
    pub fn resolved_camera_full_at(&self, t: f32) -> (Vec3, Vec3, f32, f32) {
        let nla_clip = self.synthesize_nla_clip_at(t, false);
        let clip = nla_clip.as_ref().or_else(|| self.active_clip());
        let mut pos = clip
            .map(|c| c.sample_pos_with_base("cam", self.state.camera.pos, t))
            .unwrap_or(self.state.camera.pos);
        let mut tgt = clip.and_then(|c| c.sample_target("cam", "target", t)).unwrap_or(self.state.camera.target);
        let mut fov = clip
            .and_then(|c| c.sample_target("cam", "fov", t))
            .map(|v| v[0].clamp(15.0, 110.0))
            .unwrap_or(self.state.camera.fov);
        let mut roll = clip
            .and_then(|c| c.sample_target("cam", "roll", t))
            .map(|v| v[0].clamp(-180.0, 180.0))
            .unwrap_or(self.state.camera.roll);

        if let Some(seq) = crate::video::eval_camera_sequence(&self.state.cam_paths, &self.state.shots, t, tgt) {
            pos = seq.pos.to_arr();
            tgt = seq.target.to_arr();
            if let Some(f) = seq.fov { fov = f; }
            if let Some(r) = seq.roll { roll = r; }
        }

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
    pub(super) fn resolve_anchor_world_pos_cached<'a>(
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
                if let Some((rid, bname)) = par.split_once(':') {
                    if let Some((rig_key, rig)) = self.state.rigs.get_key_value(rid) {
                        if let Some(bi) = rig.bone_index(bname) {
                            let poses = pose_cache.entry((rig_key.as_str(), t_ms)).or_insert_with(|| {
                                rig.compute_pose_matrices(clip, t).0
                            });
                            if let Some(pm) = poses.get(bi) {
                                return Some(pm.transform_point(local));
                            }
                        }
                    }
                } else if obj_map.contains_key(par.as_str()) {
                    let mut single_rig: HashMap<&str, Vec<Mat4>> = HashMap::new();
                    let mut root_attach: Option<&str> = None;
                    let mut cur = Some(par.as_str());
                    let mut guard = 0;
                    while let Some(id) = cur {
                        if guard > 16 { break; }
                        guard += 1;
                        if let Some(o) = obj_map.get(id) {
                            if o.parent.is_none() { root_attach = o.rig_attach.as_deref(); }
                            cur = o.parent.as_deref();
                        } else { break; }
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
                        par,
                        t,
                        clip,
                        obj_map,
                        if single_rig.is_empty() { None } else { Some(&single_rig) },
                    );
                    return Some(wm.transform_point(local));
                }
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
                if let Some((rid, bname)) = par.split_once(':') {
                    if let Some(rig) = self.state.rigs.get(rid) {
                        if let Some(bi) = rig.bone_index(bname) {
                            let (world_pose, _, _) = rig.compute_pose_matrices(clip, t);
                            return Some(world_pose[bi].transform_point(local));
                        }
                    }
                } else if self.state.objects.iter().any(|o| o.id == *par) {
                    let obj_map: HashMap<&str, &SceneObject> = self.state.objects.iter().map(|o| (o.id.as_str(), o)).collect();
                    let (rig_poses, _) = if self.state.rigs.is_empty() {
                        (HashMap::new(), HashMap::new())
                    } else {
                        self.solve_all_rigs_at(t, clip, &obj_map)
                    };
                    let wm = self.world_matrix_with_map(
                        par,
                        t,
                        clip,
                        &obj_map,
                        if rig_poses.is_empty() { None } else { Some(&rig_poses) },
                    );
                    return Some(wm.transform_point(local));
                }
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

    pub(super) fn world_matrix_with_map(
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
                    clip.map(|c| c.sample_pos_with_base(&o.id, sw.offset_pos, t))
                        .unwrap_or(sw.offset_pos)
                } else {
                    sw.offset_pos
                };
                let rot_q = if has_post_rot {
                    clip.map(|c| c.sample_rot_quat_with_base(&o.id, sw.offset_rot, t))
                        .unwrap_or_else(|| euler_deg_to_quat(sw.offset_rot))
                } else {
                    euler_deg_to_quat(sw.offset_rot)
                };
                let scl = clip
                    .map(|c| c.sample_scale_with_base(&o.id, o.scale, t))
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
            } else if !root_obj.is_ref && !self.state.rig_previews.is_empty() {
                if let Some(pm) = self.resolve_rig_preview_for_root(&root_obj.id, t, clip, map, rig_world_poses) {
                    mat = pm;
                }
            }
        }
        for o in chain.into_iter().rev() {
            let track_id = if o.id.starts_with("__ref_tool_")
                && clip.map(|c| !c.tracks.iter().any(|tr| tr.target == o.id) && c.tracks.iter().any(|tr| tr.target == "ref_tool")).unwrap_or(false)
            {
                "ref_tool"
            } else {
                o.id.as_str()
            };
            let mut pos = clip
                .map(|c| c.sample_pos_with_base(track_id, o.pos, t))
                .unwrap_or(o.pos);
            let scl = clip
                .map(|c| c.sample_scale_with_base(track_id, o.scale, t))
                .unwrap_or(o.scale);
            let mut rot_q = clip
                .map(|c| c.sample_rot_quat_with_base(track_id, o.rot, t))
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

    pub(super) fn rest_world_matrix_with_map(&self, obj_id: &str, map: &HashMap<&str, &SceneObject>) -> Mat4 {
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

}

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

/// Strips a single pair of balanced outer parentheses `(...)` or brackets `[...]` wrapping the entire slice.
pub(super) fn strip_outer_parens(s: &str) -> &str {
    let t = s.trim();
    if t.len() >= 2 {
        let (open, close) = if t.starts_with('(') && t.ends_with(')') {
            ('(', ')')
        } else if t.starts_with('[') && t.ends_with(']') {
            ('[', ']')
        } else {
            return t;
        };
        let mut depth = 0usize;
        for (i, ch) in t.char_indices() {
            if ch == open {
                depth += 1;
            } else if ch == close {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    if i == t.len() - 1 {
                        return t[1..t.len() - 1].trim();
                    }
                    break;
                }
            }
        }
    }
    t
}

pub(super) fn parse_vec3(s: &str) -> [f32; 3] {
    let clean = strip_outer_parens(s);
    let p: Vec<f32> = clean.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    [p.first().copied().unwrap_or(0.0), p.get(1).copied().unwrap_or(0.0), p.get(2).copied().unwrap_or(0.0)]
}

pub(super) fn parse_scale3(s: &str) -> [f32; 3] {
    let clean = strip_outer_parens(s);
    let p: Vec<f32> = clean.split(',').filter_map(|x| x.trim().parse().ok()).collect();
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
