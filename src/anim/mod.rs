// MeshForge Keyframe Animation, Quaternion SLERP, Hitstop & Choreography Engine (0 external deps)

pub mod bvh;
mod game_presets;
pub mod lipsync;
pub mod nla;
pub mod ops;
mod physics;
mod presets;

#[allow(unused_imports)]
pub use game_presets::ALL_GAME_ANIM_PRESETS;
pub use presets::{apply_semantic_pose_key, build_choreo_action, build_rig_anim_preset_for, resolve_semantic_bone};

use serde::{Deserialize, Serialize};

use crate::math::{euler_deg_to_quat, lerp_f32, quat_norm, quat_slerp, quat_to_euler_deg};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Keyframe {
    pub time: f32,
    pub value: [f32; 3],
    pub ease: String, // linear | smooth | spline | ease_in | ease_out | snap | overshoot | step | bounce
    #[serde(default)]
    pub tangents: Option<[f32; 4]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimTrack {
    pub target: String, // "obj_id" | "rig_id:bone_name" | "rig_id:ik:chain_id" | "cam" | "mat:id" | "light:id"
    pub prop: String,   // "pos" | "rot" | "scale" | "target" | "fov" | "roll" | "morph:name" | "emissive" | "opacity" | "color" | "intensity"
    pub keys: Vec<Keyframe>,
}

/// Time-scaled, monotonicity-safe (PCHIP-clamped) cubic Hermite interpolation on a scalar segment.
/// Eliminates Catmull-Rom overshoot/ringing on uneven key timings and flat contact holds!
#[inline]
fn hermite_nonuniform(
    p0: f32,
    p1: f32,
    p2: f32,
    p3: f32,
    dt_prev: f32,
    dt: f32,
    dt_next: f32,
    u: f32,
    clamp_monotonic: bool,
) -> f32 {
    let s1 = (p2 - p1) / dt.max(1e-5);
    let m1 = if dt_prev > 1e-5 {
        let s0 = (p1 - p0) / dt_prev;
        if clamp_monotonic && s0 * s1 <= 0.0 {
            0.0
        } else {
            let w0 = dt / (dt_prev + dt);
            let mut m = (s0 * w0 + s1 * (1.0 - w0)) * dt;
            if clamp_monotonic {
                let lim = 2.5 * (s0.abs().min(s1.abs())) * dt;
                m = m.clamp(-lim, lim);
            }
            m
        }
    } else {
        s1 * dt
    };
    let m2 = if dt_next > 1e-5 {
        let s2 = (p3 - p2) / dt_next;
        if clamp_monotonic && s1 * s2 <= 0.0 {
            0.0
        } else {
            let w1 = dt / (dt + dt_next);
            let mut m = (s2 * w1 + s1 * (1.0 - w1)) * dt;
            if clamp_monotonic {
                let lim = 2.5 * (s1.abs().min(s2.abs())) * dt;
                m = m.clamp(-lim, lim);
            }
            m
        }
    } else {
        s1 * dt
    };
    let u2 = u * u;
    let u3 = u2 * u;
    let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
    let h10 = u3 - 2.0 * u2 + u;
    let h01 = -2.0 * u3 + 3.0 * u2;
    let h11 = u3 - u2;
    h00 * p1 + h10 * m1 + h01 * p2 + h11 * m2
}

impl AnimTrack {
    #[inline]
    fn find_segment(&self, t: f32) -> usize {
        // Binary search: largest index i with keys[i].time <= t, clamped to [0, n-2]
        let idx = self.keys.partition_point(|k| k.time <= t);
        idx.saturating_sub(1).min(self.keys.len() - 2)
    }

    #[inline]
    fn is_spline_ease(ease: &str) -> bool {
        ease.eq_ignore_ascii_case("smooth")
            || ease.eq_ignore_ascii_case("spline")
            || ease.eq_ignore_ascii_case("cubic")
    }

    #[inline]
    fn effective_ease<'a>(k0: &'a Keyframe, k1: &'a Keyframe) -> &'a str {
        if k0.ease.eq_ignore_ascii_case("smooth") && !k1.ease.eq_ignore_ascii_case("smooth") {
            k1.ease.as_str()
        } else {
            k0.ease.as_str()
        }
    }

    pub fn sample(&self, t: f32) -> [f32; 3] {
        let n = self.keys.len();
        if n == 0 {
            return [0.0, 0.0, 0.0];
        }
        if n == 1 || t <= self.keys[0].time {
            return self.keys[0].value;
        }
        let last = &self.keys[n - 1];
        if t >= last.time {
            return last.value;
        }
        let is_loop = (self.keys[0].value[0] - last.value[0]).abs() < 1e-2
            && (self.keys[0].value[1] - last.value[1]).abs() < 1e-2
            && (self.keys[0].value[2] - last.value[2]).abs() < 1e-2;
        let i = self.find_segment(t);
        let (k0, k1) = (&self.keys[i], &self.keys[i + 1]);
        let dt = (k1.time - k0.time).max(1e-6);
        let u = ((t - k0.time) / dt).clamp(0.0, 1.0);
        if let Some([x1, y1, x2, y2]) = k0.tangents.or(k1.tangents) {
            let e = crate::curve::eval_bezier_ease(u, x1, y1, x2, y2);
            return [
                lerp_f32(k0.value[0], k1.value[0], e),
                lerp_f32(k0.value[1], k1.value[1], e),
                lerp_f32(k0.value[2], k1.value[2], e),
            ];
        }
        let eff_ease = Self::effective_ease(k0, k1);
        // Time-scaled C1 PCHIP-clamped Hermite spline for natural motion without overshoot
        if n >= 3 && Self::is_spline_ease(eff_ease) {
            let (p0, dt_prev) = if i > 0 {
                (self.keys[i - 1].value, (k0.time - self.keys[i - 1].time).max(1e-4))
            } else if is_loop && n >= 3 {
                (self.keys[n - 2].value, (last.time - self.keys[n - 2].time).max(1e-4))
            } else {
                (k0.value, 0.0)
            };
            let (p3, dt_next) = if i + 2 < n {
                (self.keys[i + 2].value, (self.keys[i + 2].time - k1.time).max(1e-4))
            } else if is_loop && n >= 3 {
                (self.keys[1].value, (self.keys[1].time - self.keys[0].time).max(1e-4))
            } else {
                (k1.value, 0.0)
            };
            return [
                hermite_nonuniform(p0[0], k0.value[0], k1.value[0], p3[0], dt_prev, dt, dt_next, u, true),
                hermite_nonuniform(p0[1], k0.value[1], k1.value[1], p3[1], dt_prev, dt, dt_next, u, true),
                hermite_nonuniform(p0[2], k0.value[2], k1.value[2], p3[2], dt_prev, dt, dt_next, u, true),
            ];
        }
        let e = eval_ease(eff_ease, u);
        [
            lerp_f32(k0.value[0], k1.value[0], e),
            lerp_f32(k0.value[1], k1.value[1], e),
            lerp_f32(k0.value[2], k1.value[2], e),
        ]
    }

    /// Gimbal-lock-free Quaternion SLERP / time-scaled spherical Hermite sampling for `rot` tracks.
    pub fn sample_quat(&self, t: f32) -> [f32; 4] {
        let n = self.keys.len();
        if n == 0 {
            return [0.0, 0.0, 0.0, 1.0];
        }
        if n == 1 || t <= self.keys[0].time {
            return euler_deg_to_quat(self.keys[0].value);
        }
        let last = &self.keys[n - 1];
        if t >= last.time {
            return euler_deg_to_quat(last.value);
        }
        let is_loop = (self.keys[0].value[0] - last.value[0]).abs() < 1e-2
            && (self.keys[0].value[1] - last.value[1]).abs() < 1e-2
            && (self.keys[0].value[2] - last.value[2]).abs() < 1e-2;
        let i = self.find_segment(t);
        let (k0, k1) = (&self.keys[i], &self.keys[i + 1]);
        let dt = (k1.time - k0.time).max(1e-6);
        let u = ((t - k0.time) / dt).clamp(0.0, 1.0);
        let eff_ease = Self::effective_ease(k0, k1);
        let q1 = euler_deg_to_quat(k0.value);
        let mut q2 = euler_deg_to_quat(k1.value);
        let dot12 = q1[0] * q2[0] + q1[1] * q2[1] + q1[2] * q2[2] + q1[3] * q2[3];
        if dot12 < 0.0 {
            q2 = [-q2[0], -q2[1], -q2[2], -q2[3]];
        }
        if let Some([x1, y1, x2, y2]) = k0.tangents.or(k1.tangents) {
            let e = crate::curve::eval_bezier_ease(u, x1, y1, x2, y2);
            if !(0.0..=1.0).contains(&e) {
                return quat_norm([
                    q1[0] + (q2[0] - q1[0]) * e,
                    q1[1] + (q2[1] - q1[1]) * e,
                    q1[2] + (q2[2] - q1[2]) * e,
                    q1[3] + (q2[3] - q1[3]) * e,
                ]);
            }
            return quat_slerp(q1, q2, e);
        }
        if n >= 3 && Self::is_spline_ease(eff_ease) {
            let (mut q0, dt_prev) = if i > 0 {
                (euler_deg_to_quat(self.keys[i - 1].value), (k0.time - self.keys[i - 1].time).max(1e-4))
            } else if is_loop {
                (euler_deg_to_quat(self.keys[n - 2].value), (last.time - self.keys[n - 2].time).max(1e-4))
            } else {
                (q1, 0.0)
            };
            if q0[0] * q1[0] + q0[1] * q1[1] + q0[2] * q1[2] + q0[3] * q1[3] < 0.0 {
                q0 = [-q0[0], -q0[1], -q0[2], -q0[3]];
            }
            let (mut q3, dt_next) = if i + 2 < n {
                (euler_deg_to_quat(self.keys[i + 2].value), (self.keys[i + 2].time - k1.time).max(1e-4))
            } else if is_loop {
                (euler_deg_to_quat(self.keys[1].value), (self.keys[1].time - self.keys[0].time).max(1e-4))
            } else {
                (q2, 0.0)
            };
            if q3[0] * q2[0] + q3[1] * q2[1] + q3[2] * q2[2] + q3[3] * q2[3] < 0.0 {
                q3 = [-q3[0], -q3[1], -q3[2], -q3[3]];
            }
            return quat_norm([
                hermite_nonuniform(q0[0], q1[0], q2[0], q3[0], dt_prev, dt, dt_next, u, true),
                hermite_nonuniform(q0[1], q1[1], q2[1], q3[1], dt_prev, dt, dt_next, u, true),
                hermite_nonuniform(q0[2], q1[2], q2[2], q3[2], dt_prev, dt, dt_next, u, true),
                hermite_nonuniform(q0[3], q1[3], q2[3], q3[3], dt_prev, dt, dt_next, u, true),
            ]);
        }
        let e = eval_ease(eff_ease, u);
        if e < 0.0 || e > 1.0 {
            return quat_norm([
                q1[0] + (q2[0] - q1[0]) * e,
                q1[1] + (q2[1] - q1[1]) * e,
                q1[2] + (q2[2] - q1[2]) * e,
                q1[3] + (q2[3] - q1[3]) * e,
            ]);
        }
        quat_slerp(q1, q2, e)
    }
}

pub fn eval_ease(ease: &str, u: f32) -> f32 {
    let x = u.clamp(0.0, 1.0);
    let eq = |s: &str| ease.eq_ignore_ascii_case(s);
    if eq("linear") {
        x
    } else if eq("smooth") || eq("ease") || eq("cubic") || eq("spline") {
        x * x * (3.0 - 2.0 * x)
    } else if eq("step") || eq("constant") || eq("impact") {
        if x < 1.0 { 0.0 } else { 1.0 }
    } else if eq("quad_in") || eq("quadin") {
        x * x
    } else if eq("quad_out") || eq("quadout") {
        1.0 - (1.0 - x) * (1.0 - x)
    } else if eq("quad_in_out") || eq("quadinout") {
        if x < 0.5 { 2.0 * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(2) * 0.5 }
    } else if eq("expo_in") || eq("expoin") {
        if x <= 0.0 { 0.0 } else { 2.0f32.powf(10.0 * x - 10.0) }
    } else if eq("expo_out") || eq("expoout") {
        if x >= 1.0 { 1.0 } else { 1.0 - 2.0f32.powf(-10.0 * x) }
    } else if eq("expo_in_out") || eq("expoinout") {
        if x <= 0.0 { 0.0 } else if x >= 1.0 { 1.0 }
        else if x < 0.5 { 2.0f32.powf(20.0 * x - 10.0) * 0.5 }
        else { (2.0 - 2.0f32.powf(-20.0 * x + 10.0)) * 0.5 }
    } else if eq("ease_in") || eq("in") || eq("cubicin") || eq("cubic_in") {
        x * x * x
    } else if eq("ease_out") || eq("out") || eq("cubicout") || eq("cubic_out") {
        1.0 - (1.0 - x).powi(3)
    } else if eq("cubic_in_out") || eq("cubicinout") {
        if x < 0.5 { 4.0 * x * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(3) * 0.5 }
    } else if eq("snap") {
        1.0 - (1.0 - x).powi(5)
    } else if eq("elastic") || eq("elastic_out") {
        if x <= 0.0 { 0.0 } else if x >= 1.0 { 1.0 } else {
            let c4 = (2.0 * std::f32::consts::PI) / 3.0;
            2.0f32.powf(-10.0 * x) * ((x * 10.0 - 0.75) * c4).sin() + 1.0
        }
    } else if eq("overshoot") || eq("back") || eq("back_out") {
        let c1 = 1.70158;
        let c3 = c1 + 1.0;
        1.0 + c3 * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)
    } else if eq("back_in") {
        let c1 = 1.70158;
        let c3 = c1 + 1.0;
        c3 * x * x * x - c1 * x * x
    } else if eq("back_in_out") {
        let c2 = 1.70158 * 1.525;
        if x < 0.5 {
            ((2.0 * x).powi(2) * ((c2 + 1.0) * 2.0 * x - c2)) * 0.5
        } else {
            ((2.0 * x - 2.0).powi(2) * ((c2 + 1.0) * (x * 2.0 - 2.0) + c2) + 2.0) * 0.5
        }
    } else if eq("bounce") {
        if x < 0.7 {
            (x / 0.7).powi(2)
        } else {
            let b = (x - 0.85) / 0.15;
            1.0 - 0.12 * (1.0 - b * b).max(0.0)
        }
    } else {
        x
    }
}

/// Import timestamped bone pose keyframes from reference/video pose JSON:
/// `[{"time": 0.0, "ease": "cubic_in_out", "bones": {"Right Arm": [rx, ry, rz]}, "pos": {"Torso": [x,y,z]}}]`
#[allow(dead_code)]
pub fn import_poses_from_json(clip_name: &str, rig_name: &str, raw_json: &str) -> Result<AnimClip, String> {
    let val: serde_json::Value = serde_json::from_str(raw_json)
        .map_err(|e| format!("Invalid poses_json: {}", e))?;
    let frames = val.as_array()
        .or_else(|| val.get("frames").and_then(|v| v.as_array()))
        .ok_or_else(|| "poses_json must be a JSON array or {\"frames\": [...]}".to_string())?;
    let mut max_t = 0.5f32;
    let mut clip = AnimClip::new(clip_name, 1.0);
    for fr in frames {
        let t = fr
            .get("time")
            .or_else(|| fr.get("t"))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0) as f32;
        max_t = max_t.max(t);
        let ease = fr.get("ease").and_then(|v| v.as_str()).unwrap_or("cubic_in_out");
        if let Some(bones) = fr.get("bones").or_else(|| fr.get("poses")).and_then(|v| v.as_object()) {
            for (bname, arr) in bones {
                if let Some(a) = arr.as_array() {
                    if a.len() >= 3 {
                        let v3 = [
                            a[0].as_f64().unwrap_or(0.0) as f32,
                            a[1].as_f64().unwrap_or(0.0) as f32,
                            a[2].as_f64().unwrap_or(0.0) as f32,
                        ];
                        let canon = normalize_r6_alias(bname);
                        let target = format!("{}:{}", rig_name, canon);
                        clip.set_key(&target, "rot", t, v3, ease);
                    }
                }
            }
        }
        if let Some(pos_map) = fr.get("pos").and_then(|v| v.as_object()) {
            for (bname, arr) in pos_map {
                if let Some(a) = arr.as_array() {
                    if a.len() >= 3 {
                        let v3 = [
                            a[0].as_f64().unwrap_or(0.0) as f32,
                            a[1].as_f64().unwrap_or(0.0) as f32,
                            a[2].as_f64().unwrap_or(0.0) as f32,
                        ];
                        let canon = normalize_r6_alias(bname);
                        let target = format!("{}:{}", rig_name, canon);
                        clip.set_key(&target, "pos", t, v3, ease);
                    }
                }
            }
        }
        let frame_arg = fr
            .get("marker_value")
            .or_else(|| fr.get("value"))
            .or_else(|| fr.get("arg"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let push_marker_val = |mv: &serde_json::Value, clip: &mut AnimClip| {
            if let Some(name) = mv.as_str() {
                if !name.trim().is_empty() {
                    clip.add_event(t, name.trim(), frame_arg);
                }
            } else if let Some(obj) = mv.as_object() {
                if let Some(name) = obj.get("name").or_else(|| obj.get("marker")).and_then(|v| v.as_str()) {
                    let arg = obj
                        .get("value")
                        .or_else(|| obj.get("arg"))
                        .and_then(|v| v.as_str())
                        .unwrap_or(frame_arg);
                    if !name.trim().is_empty() {
                        clip.add_event(t, name.trim(), arg);
                    }
                }
            }
        };
        if let Some(m) = fr.get("marker").or_else(|| fr.get("event")) {
            push_marker_val(m, &mut clip);
        }
        if let Some(arr) = fr.get("markers").or_else(|| fr.get("events")).and_then(|v| v.as_array()) {
            for m in arr {
                push_marker_val(m, &mut clip);
            }
        }
    }
    if let Some(top_evs) = val.get("events").or_else(|| val.get("markers")).and_then(|v| v.as_array()) {
        for ev in top_evs {
            let et = ev.get("time").or_else(|| ev.get("t")).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            max_t = max_t.max(et);
            if let Some(name) = ev.get("name").or_else(|| ev.get("marker")).and_then(|v| v.as_str()) {
                let arg = ev.get("value").or_else(|| ev.get("arg")).and_then(|v| v.as_str()).unwrap_or("");
                if !name.trim().is_empty() {
                    clip.add_event(et, name.trim(), arg);
                }
            }
        }
    }
    if clip.tracks.is_empty() {
        return Err(
            "poses_json produced 0 animated bone tracks. Expected format: \
             [{\"t\":0.0,\"bones\":{\"Torso\":[0,15,0],\"Right Arm\":[-90,0,0]},\"events\":[\"Hit\"]}] \
             (accepts 'bones' or 'poses' with [rx,ry,rz] degree arrays)".to_string()
        );
    }
    clip.duration = max_t.max(0.1);
    Ok(clip)
}

pub fn normalize_r6_alias(name: &str) -> &str {
    match name {
        "RightArm" | "right_arm" => "Right Arm",
        "LeftArm" | "left_arm" => "Left Arm",
        "RightLeg" | "right_leg" => "Right Leg",
        "LeftLeg" | "left_leg" => "Left Leg",
        _ => name,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimEvent {
    pub time: f32,
    pub name: String,
    pub arg: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HitstopDef {
    pub time: f32,  // start time in seconds
    pub dur: f32,   // duration of freeze/slowmo window
    pub scale: f32, // 0.0 = full impact freeze-frame, 0.15 = dramatic slow-motion
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimClip {
    pub name: String,
    pub duration: f32,
    pub tracks: Vec<AnimTrack>,
    #[serde(default)]
    pub events: Vec<AnimEvent>,
    #[serde(default)]
    pub hitstops: Vec<HitstopDef>,
}

impl AnimClip {
    pub fn new(name: &str, duration: f32) -> Self {
        Self {
            name: name.to_string(),
            duration: duration.max(0.1),
            tracks: Vec::new(),
            events: Vec::new(),
            hitstops: Vec::new(),
        }
    }

    pub fn add_event(&mut self, time: f32, name: &str, arg: &str) {
        self.events.push(AnimEvent {
            time: time.max(0.0),
            name: name.to_string(),
            arg: arg.to_string(),
        });
        self.events.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
    }

    pub fn add_hitstop(&mut self, time: f32, dur: f32, scale: f32) {
        self.hitstops.push(HitstopDef {
            time: time.max(0.0),
            dur: dur.clamp(0.02, 2.0),
            scale: scale.clamp(0.0, 2.5),
        });
        self.hitstops.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
    }

    /// Total wall-clock playback duration including hitstop freezes so players/exporters never truncate clip tails.
    #[allow(dead_code)]
    pub fn effective_duration(&self) -> f32 {
        let extra: f32 = self.hitstops.iter().map(|h| h.dur * (1.0 - h.scale).max(0.0)).sum();
        self.duration + extra
    }

    /// Remap wall-clock time `t` through any active hitstop/slow-mo windows.
    pub fn remap_time(&self, t: f32) -> f32 {
        if self.hitstops.is_empty() || t <= 0.0 {
            return t.max(0.0);
        }
        let mut warped = t;
        for h in &self.hitstops {
            if t > h.time {
                let inside = (t - h.time).min(h.dur);
                warped -= inside * (1.0 - h.scale);
            }
        }
        warped.clamp(0.0, self.duration)
    }

    pub fn set_key(&mut self, target: &str, prop: &str, time: f32, value: [f32; 3], ease: &str) {
        self.set_key_with_tangents(target, prop, time, value, ease, None);
    }

    pub fn set_key_with_tangents(
        &mut self,
        target: &str,
        prop: &str,
        time: f32,
        value: [f32; 3],
        ease: &str,
        tangents: Option<[f32; 4]>,
    ) {
        let p = prop.to_lowercase();
        let tr = if let Some(existing) = self.tracks.iter_mut().find(|tr| tr.target == target && tr.prop == p) {
            existing
        } else {
            self.tracks.push(AnimTrack {
                target: target.to_string(),
                prop: p,
                keys: Vec::new(),
            });
            self.tracks.last_mut().unwrap()
        };
        if let Some(k) = tr.keys.iter_mut().find(|k| (k.time - time).abs() < 1e-4) {
            k.value = value;
            k.ease = ease.to_string();
            if tangents.is_some() {
                k.tangents = tangents;
            }
        } else {
            tr.keys.push(Keyframe {
                time: time.max(0.0),
                value,
                ease: ease.to_string(),
                tangents,
            });
            tr.keys.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
        }
        if time > self.duration {
            self.duration = time;
        }
    }

    pub fn remove_key(&mut self, target: &str, prop: &str, time: f32) -> bool {
        let p = prop.to_lowercase();
        let mut removed = false;
        for tr in &mut self.tracks {
            if tr.target == target && (p == "all" || tr.prop == p) {
                let before = tr.keys.len();
                tr.keys.retain(|k| (k.time - time).abs() >= 0.015);
                if tr.keys.len() != before { removed = true; }
            }
        }
        self.tracks.retain(|tr| !tr.keys.is_empty());
        removed
    }

    pub fn remove_event(&mut self, time: f32, name: &str) -> bool {
        let before = self.events.len();
        self.events.retain(|ev| !((ev.time - time).abs() < 0.02 && (name == "*" || ev.name == name)));
        self.events.len() != before
    }

    pub fn is_looping_clip(&self) -> bool {
        if self.tracks.is_empty() {
            return false;
        }
        let mut checked = 0usize;
        for tr in &self.tracks {
            if tr.keys.len() >= 2 {
                let a = tr.keys[0].value;
                let b = tr.keys[tr.keys.len() - 1].value;
                if (a[0] - b[0]).abs() > 0.25 || (a[1] - b[1]).abs() > 0.25 || (a[2] - b[2]).abs() > 0.25 {
                    return false;
                }
                checked += 1;
            }
        }
        checked > 0
    }

    pub fn sample_target(&self, target: &str, prop: &str, t: f32) -> Option<[f32; 3]> {
        let tr = self.tracks.iter().find(|tr| tr.target == target && tr.prop == prop)?;
        Some(tr.sample(self.remap_time(t)))
    }

    pub fn sample_target_quat(&self, target: &str, prop: &str, t: f32) -> Option<[f32; 4]> {
        let tr = self.tracks.iter().find(|tr| tr.target == target && tr.prop == prop)?;
        Some(tr.sample_quat(self.remap_time(t)))
    }

    /// Returns true if any track in this clip uses per-axis scalar (`*.x|y|z`) or relative delta (`dpos|drot|dscale`) channels.
    pub fn has_scalar_or_delta_tracks(&self) -> bool {
        self.tracks.iter().any(|tr| {
            tr.prop.contains('.')
                || tr.prop.starts_with("dpos")
                || tr.prop.starts_with("drot")
                || tr.prop.starts_with("dscale")
        })
    }

    /// Sample position combining base rest value, `pos` track, scalar `pos.x|y|z` overrides, and relative `dpos` / `dpos.x|y|z` deltas.
    pub fn sample_pos_with_base(&self, target: &str, base: [f32; 3], t: f32) -> [f32; 3] {
        let rt = self.remap_time(t);
        let mut v = self
            .tracks
            .iter()
            .find(|tr| tr.target == target && tr.prop == "pos")
            .map(|tr| tr.sample(rt))
            .unwrap_or(base);
        for tr in &self.tracks {
            if tr.target != target {
                continue;
            }
            match tr.prop.as_str() {
                "pos.x" => v[0] = tr.sample(rt)[0],
                "pos.y" => v[1] = tr.sample(rt)[0],
                "pos.z" => v[2] = tr.sample(rt)[0],
                "dpos" => {
                    let d = tr.sample(rt);
                    v[0] += d[0];
                    v[1] += d[1];
                    v[2] += d[2];
                }
                "dpos.x" => v[0] += tr.sample(rt)[0],
                "dpos.y" => v[1] += tr.sample(rt)[0],
                "dpos.z" => v[2] += tr.sample(rt)[0],
                _ => {}
            }
        }
        v
    }

    /// Sample scale combining base rest value, `scale` track, scalar `scale.x|y|z` overrides, and relative `dscale` deltas.
    pub fn sample_scale_with_base(&self, target: &str, base: [f32; 3], t: f32) -> [f32; 3] {
        let rt = self.remap_time(t);
        let mut v = self
            .tracks
            .iter()
            .find(|tr| tr.target == target && tr.prop == "scale")
            .map(|tr| tr.sample(rt))
            .unwrap_or(base);
        for tr in &self.tracks {
            if tr.target != target {
                continue;
            }
            match tr.prop.as_str() {
                "scale.x" => v[0] = tr.sample(rt)[0],
                "scale.y" => v[1] = tr.sample(rt)[0],
                "scale.z" => v[2] = tr.sample(rt)[0],
                "dscale" => {
                    let d = tr.sample(rt);
                    v[0] += d[0];
                    v[1] += d[1];
                    v[2] += d[2];
                }
                "dscale.x" => v[0] += tr.sample(rt)[0],
                "dscale.y" => v[1] += tr.sample(rt)[0],
                "dscale.z" => v[2] += tr.sample(rt)[0],
                _ => {}
            }
        }
        v
    }

    /// Sample rotation quaternion combining `rot` (SLERP), scalar `rot.x|y|z` overrides, and relative `drot` / `drot.x|y|z` deltas.
    pub fn sample_rot_quat_with_base(&self, target: &str, base_deg: [f32; 3], t: f32) -> [f32; 4] {
        let rt = self.remap_time(t);
        let mut has_extra = false;
        let mut rot_tr: Option<&AnimTrack> = None;
        for tr in &self.tracks {
            if tr.target != target {
                continue;
            }
            if tr.prop == "rot" {
                rot_tr = Some(tr);
            } else if matches!(
                tr.prop.as_str(),
                "rot.x" | "rot.y" | "rot.z" | "drot" | "drot.x" | "drot.y" | "drot.z"
            ) {
                has_extra = true;
            }
        }
        if !has_extra {
            return rot_tr
                .map(|tr| tr.sample_quat(rt))
                .unwrap_or_else(|| euler_deg_to_quat(base_deg));
        }
        let mut euler = rot_tr
            .map(|tr| quat_to_euler_deg(tr.sample_quat(rt)))
            .unwrap_or(base_deg);
        for tr in &self.tracks {
            if tr.target != target {
                continue;
            }
            match tr.prop.as_str() {
                "rot.x" => euler[0] = tr.sample(rt)[0],
                "rot.y" => euler[1] = tr.sample(rt)[0],
                "rot.z" => euler[2] = tr.sample(rt)[0],
                "drot" => {
                    let d = tr.sample(rt);
                    euler[0] += d[0];
                    euler[1] += d[1];
                    euler[2] += d[2];
                }
                "drot.x" => euler[0] += tr.sample(rt)[0],
                "drot.y" => euler[1] += tr.sample(rt)[0],
                "drot.z" => euler[2] += tr.sample(rt)[0],
                _ => {}
            }
        }
        euler_deg_to_quat(euler)
    }

    /// Sample bone pos/rot/scale offsets including scalar axis (`*.x|y|z`) and delta (`dpos|drot|dscale`) tracks.
    pub fn sample_bone_channels(&self, rig_id: &str, bone_name: &str, t: f32) -> ([f32; 4], [f32; 3], [f32; 3]) {
        let rt = self.remap_time(t);
        let mut pos = self.find_bone_track(rig_id, bone_name, "pos").map(|tr| tr.sample(rt)).unwrap_or([0.0; 3]);
        if let Some(tr) = self.find_bone_track(rig_id, bone_name, "pos.x") { pos[0] = tr.sample(rt)[0]; }
        if let Some(tr) = self.find_bone_track(rig_id, bone_name, "pos.y") { pos[1] = tr.sample(rt)[0]; }
        if let Some(tr) = self.find_bone_track(rig_id, bone_name, "pos.z") { pos[2] = tr.sample(rt)[0]; }
        if let Some(tr) = self.find_bone_track(rig_id, bone_name, "dpos") {
            let d = tr.sample(rt);
            pos[0] += d[0]; pos[1] += d[1]; pos[2] += d[2];
        }
        if let Some(tr) = self.find_bone_track(rig_id, bone_name, "dpos.x") { pos[0] += tr.sample(rt)[0]; }
        if let Some(tr) = self.find_bone_track(rig_id, bone_name, "dpos.y") { pos[1] += tr.sample(rt)[0]; }
        if let Some(tr) = self.find_bone_track(rig_id, bone_name, "dpos.z") { pos[2] += tr.sample(rt)[0]; }

        let mut scl = self.find_bone_track(rig_id, bone_name, "scale").map(|tr| tr.sample(rt)).unwrap_or([1.0, 1.0, 1.0]);
        if let Some(tr) = self.find_bone_track(rig_id, bone_name, "scale.x") { scl[0] = tr.sample(rt)[0]; }
        if let Some(tr) = self.find_bone_track(rig_id, bone_name, "scale.y") { scl[1] = tr.sample(rt)[0]; }
        if let Some(tr) = self.find_bone_track(rig_id, bone_name, "scale.z") { scl[2] = tr.sample(rt)[0]; }
        if let Some(tr) = self.find_bone_track(rig_id, bone_name, "dscale") {
            let d = tr.sample(rt);
            scl[0] += d[0]; scl[1] += d[1]; scl[2] += d[2];
        }
        if let Some(tr) = self.find_bone_track(rig_id, bone_name, "dscale.x") { scl[0] += tr.sample(rt)[0]; }
        if let Some(tr) = self.find_bone_track(rig_id, bone_name, "dscale.y") { scl[1] += tr.sample(rt)[0]; }
        if let Some(tr) = self.find_bone_track(rig_id, bone_name, "dscale.z") { scl[2] += tr.sample(rt)[0]; }

        let rot_tr = self.find_bone_track(rig_id, bone_name, "rot");
        let rx_tr = self.find_bone_track(rig_id, bone_name, "rot.x");
        let ry_tr = self.find_bone_track(rig_id, bone_name, "rot.y");
        let rz_tr = self.find_bone_track(rig_id, bone_name, "rot.z");
        let dr_tr = self.find_bone_track(rig_id, bone_name, "drot");
        let drx_tr = self.find_bone_track(rig_id, bone_name, "drot.x");
        let dry_tr = self.find_bone_track(rig_id, bone_name, "drot.y");
        let drz_tr = self.find_bone_track(rig_id, bone_name, "drot.z");
        let rot_q = if rx_tr.is_none() && ry_tr.is_none() && rz_tr.is_none()
            && dr_tr.is_none() && drx_tr.is_none() && dry_tr.is_none() && drz_tr.is_none()
        {
            rot_tr.map(|tr| tr.sample_quat(rt)).unwrap_or([0.0, 0.0, 0.0, 1.0])
        } else {
            let mut euler = rot_tr.map(|tr| quat_to_euler_deg(tr.sample_quat(rt))).unwrap_or([0.0; 3]);
            if let Some(tr) = rx_tr { euler[0] = tr.sample(rt)[0]; }
            if let Some(tr) = ry_tr { euler[1] = tr.sample(rt)[0]; }
            if let Some(tr) = rz_tr { euler[2] = tr.sample(rt)[0]; }
            if let Some(tr) = dr_tr {
                let d = tr.sample(rt);
                euler[0] += d[0]; euler[1] += d[1]; euler[2] += d[2];
            }
            if let Some(tr) = drx_tr { euler[0] += tr.sample(rt)[0]; }
            if let Some(tr) = dry_tr { euler[1] += tr.sample(rt)[0]; }
            if let Some(tr) = drz_tr { euler[2] += tr.sample(rt)[0]; }
            euler_deg_to_quat(euler)
        };
        (rot_q, pos, scl)
    }

    /// Zero-alloc lookup matching `"{rig_id}:{bone_name}"` or space-stripped alias `"{rig_id}:{bone_nospace}"`.
    pub fn find_bone_track(&self, rig_id: &str, bone_name: &str, prop: &str) -> Option<&AnimTrack> {
        let rlen = rig_id.len();
        self.tracks.iter().find(|tr| {
            if tr.prop != prop || tr.target.len() <= rlen + 1 {
                return false;
            }
            let bytes = tr.target.as_bytes();
            if bytes[rlen] != b':' || !tr.target.starts_with(rig_id) {
                return false;
            }
            let rest = &tr.target[rlen + 1..];
            if rest == bone_name {
                return true;
            }
            if bone_name.contains(' ') {
                let mut bi = bone_name.bytes().filter(|&c| c != b' ');
                let mut ri = rest.bytes();
                loop {
                    match (bi.next(), ri.next()) {
                        (Some(a), Some(b)) if a.eq_ignore_ascii_case(&b) => {}
                        (None, None) => return true,
                        _ => return false,
                    }
                }
            } else {
                false
            }
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TimelineState {
    pub time: f32,
    pub duration: f32,
    pub fps: f32,
    pub looping: bool,
    pub active_clip: String,
}

impl Default for TimelineState {
    fn default() -> Self {
        Self {
            time: 0.0,
            duration: 2.4,
            fps: 30.0,
            looping: true,
            active_clip: "main".to_string(),
        }
    }
}

pub(crate) fn bone_matches_mask(target: &str, mask: &str) -> bool {
    let m = mask.to_lowercase();
    if m == "all" || m.is_empty() { return true; }
    let bone = target.split_once(':').map(|(_, b)| b).unwrap_or(target).to_lowercase();
    match m.as_str() {
        "upper" | "upper_body" => {
            bone.contains("spine") || bone.contains("chest") || bone.contains("neck") || bone.contains("head")
                || bone.contains("shoulder") || bone.contains("arm") || bone.contains("hand")
                || bone.contains("uppertorso") || bone.contains("front_") || bone.contains("wing") || bone.contains("jaw")
        }
        "lower" | "lower_body" => {
            bone.contains("hip") || bone.contains("thigh") || bone.contains("shin") || bone.contains("foot")
                || bone.contains("leg") || bone.contains("lowertorso") || bone.contains("back_") || bone.contains("tail")
        }
        "left_arm" => (bone.contains("arm") || bone.contains("hand") || bone.contains("shoulder")) && (bone.ends_with("_l") || bone.contains("left")),
        "right_arm" => (bone.contains("arm") || bone.contains("hand") || bone.contains("shoulder")) && (bone.ends_with("_r") || bone.contains("right")),
        "wings" => bone.contains("wing"),
        "tail" => bone.contains("tail"),
        _ => bone.contains(&m),
    }
}

pub fn blend_clips(name: &str, base: &AnimClip, overlay: &AnimClip, mask: &str, weight: f32) -> AnimClip {
    let dur = base.duration.max(overlay.duration).max(0.2);
    let w = weight.clamp(0.0, 1.0);
    let mut out = AnimClip::new(name, dur);

    let mut targets: Vec<(String, String)> = Vec::new();
    for tr in base.tracks.iter().chain(overlay.tracks.iter()) {
        let key = (tr.target.clone(), tr.prop.clone());
        if !targets.contains(&key) {
            targets.push(key);
        }
    }

    let steps = ((dur * 24.0).ceil() as usize).clamp(8, 96);
    for (tgt, prop) in targets {
        let has_base = base.tracks.iter().any(|t| t.target == tgt && t.prop == prop);
        let has_over = overlay.tracks.iter().any(|t| t.target == tgt && t.prop == prop);
        let use_over = has_over && bone_matches_mask(&tgt, mask);
        if !has_base && !use_over { continue; }
        for s in 0..=steps {
            let t = dur * (s as f32 / steps as f32);
            let sample_time = |clip_dur: f32| {
                if clip_dur <= 0.05 { 0.0 }
                else if s == steps && (t - clip_dur).abs() < 1e-3 { clip_dur }
                else if t >= clip_dur && (t % clip_dur).abs() < 1e-4 && s == steps { clip_dur }
                else { t % clip_dur }
            };
            let tb = sample_time(base.duration);
            let to = sample_time(overlay.duration);
            let val = if prop == "rot" && use_over {
                let qb = base.sample_target_quat(&tgt, &prop, tb).unwrap_or([0.0, 0.0, 0.0, 1.0]);
                let qo = overlay.sample_target_quat(&tgt, &prop, to).unwrap_or([0.0, 0.0, 0.0, 1.0]);
                quat_to_euler_deg(quat_slerp(qb, qo, w))
            } else if prop == "rot" {
                let qb = base.sample_target_quat(&tgt, &prop, tb).unwrap_or([0.0, 0.0, 0.0, 1.0]);
                quat_to_euler_deg(qb)
            } else {
                let vb = base.sample_target(&tgt, &prop, tb).unwrap_or([0.0; 3]);
                if use_over {
                    let vo = overlay.sample_target(&tgt, &prop, to).unwrap_or([0.0; 3]);
                    [lerp_f32(vb[0], vo[0], w), lerp_f32(vb[1], vo[1], w), lerp_f32(vb[2], vo[2], w)]
                } else {
                    vb
                }
            };
            out.set_key(&tgt, &prop, t, val, "linear");
        }
    }
    for ev in &base.events { out.add_event(ev.time, &ev.name, &ev.arg); }
    for ev in &overlay.events { out.add_event(ev.time, &ev.name, &ev.arg); }
    // Hitstops are already baked into sampled keyframes via sample_target/sample_target_quat -> do not double-apply!
    out
}

/// Cross-fade sequence multiple clips in order: `clip1 -> clip2 -> clip3` with `blend_sec` overlap.
pub fn sequence_clips(name: &str, clips: &[&AnimClip], blend_sec: f32) -> AnimClip {
    if clips.is_empty() {
        return AnimClip::new(name, 1.0);
    }
    if clips.len() == 1 {
        let mut c = clips[0].clone();
        c.name = name.to_string();
        return c;
    }
    let b_dur = blend_sec.clamp(0.0, 1.0);
    let mut starts: Vec<f32> = Vec::with_capacity(clips.len());
    let mut cur_t = 0.0f32;
    for (idx, c) in clips.iter().enumerate() {
        if idx > 0 {
            let ov = b_dur.min(c.duration * 0.4).min(clips[idx - 1].duration * 0.4);
            cur_t = (cur_t - ov).max(0.0);
        }
        starts.push(cur_t);
        cur_t += c.duration;
    }
    let total_dur = cur_t.max(0.2);
    let mut out = AnimClip::new(name, total_dur);

    let mut targets: Vec<(String, String)> = Vec::new();
    for c in clips {
        for tr in &c.tracks {
            let key = (tr.target.clone(), tr.prop.clone());
            if !targets.contains(&key) {
                targets.push(key);
            }
        }
    }

    let steps = ((total_dur * 24.0).ceil() as usize).clamp(12, 160);
    for (tgt, prop) in targets {
        for s in 0..=steps {
            let t = total_dur * (s as f32 / steps as f32);
            // Collect active segments covering time `t`
            let mut active: Vec<(usize, f32, f32)> = Vec::new();
            for (ci, c) in clips.iter().enumerate() {
                let st = starts[ci];
                let en = st + c.duration;
                if t >= st - 1e-4 && t <= en + 1e-4 {
                    active.push((ci, (t - st).clamp(0.0, c.duration), en - t));
                }
            }
            if active.is_empty() {
                continue;
            }
            let val = if active.len() == 1 {
                let (ci, lt, _) = active[0];
                if prop == "rot" {
                    let q0 = clips[ci].sample_target_quat(&tgt, &prop, lt).unwrap_or([0.0, 0.0, 0.0, 1.0]);
                    quat_to_euler_deg(q0)
                } else {
                    clips[ci].sample_target(&tgt, &prop, lt).unwrap_or([0.0; 3])
                }
            } else {
                let (ci0, lt0, _) = active[0];
                let (ci1, lt1, _) = active[1];
                let ov = (starts[ci0] + clips[ci0].duration - starts[ci1]).max(1e-4);
                let w = ((t - starts[ci1]) / ov).clamp(0.0, 1.0);
                let sm = w * w * (3.0 - 2.0 * w);
                if prop == "rot" {
                    let q0 = clips[ci0].sample_target_quat(&tgt, &prop, lt0).unwrap_or([0.0, 0.0, 0.0, 1.0]);
                    let q1 = clips[ci1].sample_target_quat(&tgt, &prop, lt1).unwrap_or([0.0, 0.0, 0.0, 1.0]);
                    quat_to_euler_deg(quat_slerp(q0, q1, sm))
                } else {
                    let v0 = clips[ci0].sample_target(&tgt, &prop, lt0).unwrap_or([0.0; 3]);
                    let v1 = clips[ci1].sample_target(&tgt, &prop, lt1).unwrap_or([0.0; 3]);
                    [lerp_f32(v0[0], v1[0], sm), lerp_f32(v0[1], v1[1], sm), lerp_f32(v0[2], v1[2], sm)]
                }
            };
            out.set_key(&tgt, &prop, t, val, "linear");
        }
    }

    for (ci, c) in clips.iter().enumerate() {
        let st = starts[ci];
        for ev in &c.events {
            out.add_event(st + ev.time, &ev.name, &ev.arg);
        }
        // Hitstops are already baked into sampled tracks above -> omit raw hitstops to prevent double-freeze
    }
    out
}
