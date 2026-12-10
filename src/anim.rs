// MeshForge Keyframe Animation & Timeline Engine (0 external deps)
// Supports object TRS tracks, bone pose tracks, easing curves, and AAA character animation presets.

use serde::{Deserialize, Serialize};

use crate::math::lerp_f32;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Keyframe {
    pub time: f32,
    pub value: [f32; 3],
    pub ease: String, // linear | smooth | ease_in | ease_out | step | bounce
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimTrack {
    pub target: String, // "obj_id" OR "rig_id:bone_name"
    pub prop: String,   // "pos" | "rot" | "scale"
    pub keys: Vec<Keyframe>,
}

impl AnimTrack {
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
        for i in 0..(n - 1) {
            let (k0, k1) = (&self.keys[i], &self.keys[i + 1]);
            if t >= k0.time && t <= k1.time {
                let dt = (k1.time - k0.time).max(1e-6);
                let u = ((t - k0.time) / dt).clamp(0.0, 1.0);
                // Continuous C1 Catmull-Rom spline for fluid natural motion (zero robotic stop-start!)
                if n >= 3 && matches!(k0.ease.to_lowercase().as_str(), "smooth" | "spline" | "cubic") {
                    let p0 = if i > 0 {
                        self.keys[i - 1].value
                    } else if is_loop && n >= 3 {
                        self.keys[n - 2].value
                    } else {
                        k0.value
                    };
                    let p1 = k0.value;
                    let p2 = k1.value;
                    let p3 = if i + 2 < n {
                        self.keys[i + 2].value
                    } else if is_loop && n >= 3 {
                        self.keys[1].value
                    } else {
                        k1.value
                    };
                    let u2 = u * u;
                    let u3 = u2 * u;
                    let cr = |a: f32, b: f32, c: f32, d: f32| {
                        0.5 * ((2.0 * b)
                            + (-a + c) * u
                            + (2.0 * a - 5.0 * b + 4.0 * c - d) * u2
                            + (-a + 3.0 * b - 3.0 * c + d) * u3)
                    };
                    return [cr(p0[0], p1[0], p2[0], p3[0]), cr(p0[1], p1[1], p2[1], p3[1]), cr(p0[2], p1[2], p2[2], p3[2])];
                }
                let e = eval_ease(&k0.ease, u);
                return [
                    lerp_f32(k0.value[0], k1.value[0], e),
                    lerp_f32(k0.value[1], k1.value[1], e),
                    lerp_f32(k0.value[2], k1.value[2], e),
                ];
            }
        }
        last.value
    }
}

pub fn eval_ease(ease: &str, u: f32) -> f32 {
    let x = u.clamp(0.0, 1.0);
    match ease.to_lowercase().as_str() {
        "step" => if x < 1.0 { 0.0 } else { 1.0 },
        "ease_in" | "in" => x * x * x,
        "ease_out" | "out" => 1.0 - (1.0 - x).powi(3),
        "snap" => 1.0 - (1.0 - x).powi(5),
        "overshoot" | "elastic" => {
            let c1 = 1.70158;
            let c3 = c1 + 1.0;
            1.0 + c3 * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)
        }
        "smooth" | "ease" | "cubic" | "spline" => x * x * (3.0 - 2.0 * x),
        "bounce" => {
            if x < 0.7 {
                (x / 0.7).powi(2)
            } else {
                let b = (x - 0.85) / 0.15;
                1.0 - 0.12 * (1.0 - b * b).max(0.0)
            }
        }
        _ => x,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimEvent {
    pub time: f32,
    pub name: String,
    pub arg: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimClip {
    pub name: String,
    pub duration: f32,
    pub tracks: Vec<AnimTrack>,
    #[serde(default)]
    pub events: Vec<AnimEvent>,
}

impl AnimClip {
    pub fn new(name: &str, duration: f32) -> Self {
        Self {
            name: name.to_string(),
            duration: duration.max(0.1),
            tracks: Vec::new(),
            events: Vec::new(),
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

    pub fn set_key(&mut self, target: &str, prop: &str, time: f32, value: [f32; 3], ease: &str) {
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
        } else {
            tr.keys.push(Keyframe {
                time: time.max(0.0),
                value,
                ease: ease.to_string(),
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

    pub fn sample_target(&self, target: &str, prop: &str, t: f32) -> Option<[f32; 3]> {
        let tr = self.tracks.iter().find(|tr| tr.target == target && tr.prop == prop)?;
        Some(tr.sample(t))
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

// Generate rich multi-bone AAA character animation clips (humanoid, Roblox R15, Mixamo, AND Quadruped!)
fn build_quadruped_anim_preset(rig_id: &str, preset: &str) -> AnimClip {
    let p = preset.to_lowercase();
    let mut clip = AnimClip::new(&p, 1.4);
    let b = |name: &str| format!("{}:{}", rig_id, name);
    let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3])]| {
        for &(t, v) in pts { clip.set_key(&b(bone), prop, t, v, "spline"); }
    };
    match p.as_str() {
        "walk" => {
            clip.duration = 1.2;
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, -0.02, 0.0]), (0.3, [0.015, 0.025, 0.0]), (0.6, [0.0, -0.02, 0.0]), (0.9, [-0.015, 0.025, 0.0]), (1.2, [0.0, -0.02, 0.0])]);
            k(&mut clip, "spine", "rot", &[(0.0, [2.0, -4.0, 0.0]), (0.6, [2.0, 4.0, 0.0]), (1.2, [2.0, -4.0, 0.0])]);
            k(&mut clip, "neck", "rot", &[(0.0, [-4.0, 3.0, 0.0]), (0.6, [2.0, -3.0, 0.0]), (1.2, [-4.0, 3.0, 0.0])]);
            k(&mut clip, "tail_1", "rot", &[(0.0, [8.0, -14.0, 0.0]), (0.6, [12.0, 14.0, 0.0]), (1.2, [8.0, -14.0, 0.0])]);
            k(&mut clip, "tail_2", "rot", &[(0.0, [6.0, -18.0, 0.0]), (0.6, [6.0, 18.0, 0.0]), (1.2, [6.0, -18.0, 0.0])]);
            k(&mut clip, "front_upper_l", "rot", &[(0.0, [-26.0, 0.0, 0.0]), (0.6, [24.0, 0.0, 0.0]), (1.2, [-26.0, 0.0, 0.0])]);
            k(&mut clip, "front_lower_l", "rot", &[(0.0, [10.0, 0.0, 0.0]), (0.3, [38.0, 0.0, 0.0]), (0.6, [8.0, 0.0, 0.0]), (1.2, [10.0, 0.0, 0.0])]);
            k(&mut clip, "front_upper_r", "rot", &[(0.0, [24.0, 0.0, 0.0]), (0.6, [-26.0, 0.0, 0.0]), (1.2, [24.0, 0.0, 0.0])]);
            k(&mut clip, "front_lower_r", "rot", &[(0.0, [8.0, 0.0, 0.0]), (0.9, [38.0, 0.0, 0.0]), (1.2, [8.0, 0.0, 0.0])]);
            k(&mut clip, "back_upper_l", "rot", &[(0.0, [22.0, 0.0, 0.0]), (0.6, [-24.0, 0.0, 0.0]), (1.2, [22.0, 0.0, 0.0])]);
            k(&mut clip, "back_lower_l", "rot", &[(0.0, [-12.0, 0.0, 0.0]), (0.9, [-42.0, 0.0, 0.0]), (1.2, [-12.0, 0.0, 0.0])]);
            k(&mut clip, "back_upper_r", "rot", &[(0.0, [-24.0, 0.0, 0.0]), (0.6, [22.0, 0.0, 0.0]), (1.2, [-24.0, 0.0, 0.0])]);
            k(&mut clip, "back_lower_r", "rot", &[(0.0, [-12.0, 0.0, 0.0]), (0.3, [-42.0, 0.0, 0.0]), (1.2, [-12.0, 0.0, 0.0])]);
            clip.add_event(0.1, "footstep", "front_l");
            clip.add_event(0.7, "footstep", "front_r");
        }
        "run" => {
            clip.duration = 0.72;
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, -0.06, 0.0]), (0.36, [0.0, 0.10, 0.0]), (0.72, [0.0, -0.06, 0.0])]);
            k(&mut clip, "hips", "rot", &[(0.0, [14.0, 0.0, 0.0]), (0.36, [-14.0, 0.0, 0.0]), (0.72, [14.0, 0.0, 0.0])]);
            k(&mut clip, "spine", "rot", &[(0.0, [-16.0, 0.0, 0.0]), (0.36, [18.0, 0.0, 0.0]), (0.72, [-16.0, 0.0, 0.0])]);
            k(&mut clip, "neck", "rot", &[(0.0, [-10.0, 0.0, 0.0]), (0.36, [8.0, 0.0, 0.0]), (0.72, [-10.0, 0.0, 0.0])]);
            k(&mut clip, "tail_1", "rot", &[(0.0, [20.0, 0.0, 0.0]), (0.36, [-12.0, 0.0, 0.0]), (0.72, [20.0, 0.0, 0.0])]);
            k(&mut clip, "front_upper_l", "rot", &[(0.0, [-48.0, 0.0, 0.0]), (0.36, [44.0, 0.0, 0.0]), (0.72, [-48.0, 0.0, 0.0])]);
            k(&mut clip, "front_upper_r", "rot", &[(0.0, [-40.0, 0.0, 0.0]), (0.36, [50.0, 0.0, 0.0]), (0.72, [-40.0, 0.0, 0.0])]);
            k(&mut clip, "back_upper_l", "rot", &[(0.0, [46.0, 0.0, 0.0]), (0.36, [-44.0, 0.0, 0.0]), (0.72, [46.0, 0.0, 0.0])]);
            k(&mut clip, "back_upper_r", "rot", &[(0.0, [40.0, 0.0, 0.0]), (0.36, [-50.0, 0.0, 0.0]), (0.72, [40.0, 0.0, 0.0])]);
            clip.add_event(0.05, "footstep", "gallop_front");
            clip.add_event(0.42, "footstep", "gallop_back");
        }
        "slash" | "attack" => {
            clip.duration = 1.2;
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, 0.0, 0.0]), (0.35, [0.0, -0.10, -0.10]), (0.62, [0.0, 0.14, 0.24]), (1.2, [0.0, 0.0, 0.0])]);
            k(&mut clip, "spine", "rot", &[(0.0, [0.0, 0.0, 0.0]), (0.35, [-18.0, 0.0, 0.0]), (0.62, [24.0, 0.0, 0.0]), (1.2, [0.0, 0.0, 0.0])]);
            k(&mut clip, "neck", "rot", &[(0.0, [0.0, 0.0, 0.0]), (0.35, [-26.0, 0.0, 0.0]), (0.62, [30.0, 0.0, 0.0]), (1.2, [0.0, 0.0, 0.0])]);
            k(&mut clip, "head", "rot", &[(0.0, [0.0, 0.0, 0.0]), (0.35, [-18.0, 0.0, 0.0]), (0.62, [22.0, 0.0, 0.0]), (1.2, [0.0, 0.0, 0.0])]);
            k(&mut clip, "front_upper_r", "rot", &[(0.0, [0.0, 0.0, 0.0]), (0.35, [-65.0, 0.0, 12.0]), (0.62, [42.0, 0.0, -10.0]), (1.2, [0.0, 0.0, 0.0])]);
            clip.add_event(0.50, "hitbox_on", "bite_claw");
            clip.add_event(0.78, "hitbox_off", "bite_claw");
        }
        "jump" => {
            clip.duration = 1.3;
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, 0.0, 0.0]), (0.28, [0.0, -0.18, 0.0]), (0.65, [0.0, 0.56, 0.08]), (1.02, [0.0, -0.14, 0.0]), (1.3, [0.0, 0.0, 0.0])]);
            k(&mut clip, "spine", "rot", &[(0.0, [0.0, 0.0, 0.0]), (0.28, [-14.0, 0.0, 0.0]), (0.65, [16.0, 0.0, 0.0]), (1.3, [0.0, 0.0, 0.0])]);
            k(&mut clip, "front_upper_l", "rot", &[(0.0, [0.0, 0.0, 0.0]), (0.65, [-52.0, 0.0, 0.0]), (1.3, [0.0, 0.0, 0.0])]);
            k(&mut clip, "front_upper_r", "rot", &[(0.0, [0.0, 0.0, 0.0]), (0.65, [-52.0, 0.0, 0.0]), (1.3, [0.0, 0.0, 0.0])]);
            k(&mut clip, "back_upper_l", "rot", &[(0.0, [0.0, 0.0, 0.0]), (0.65, [54.0, 0.0, 0.0]), (1.3, [0.0, 0.0, 0.0])]);
            k(&mut clip, "back_upper_r", "rot", &[(0.0, [0.0, 0.0, 0.0]), (0.65, [54.0, 0.0, 0.0]), (1.3, [0.0, 0.0, 0.0])]);
        }
        _ => {
            clip.duration = 2.4;
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, 0.0, 0.0]), (1.2, [0.0, -0.025, 0.0]), (2.4, [0.0, 0.0, 0.0])]);
            k(&mut clip, "spine", "rot", &[(0.0, [2.0, 0.0, 0.0]), (1.2, [-3.0, 0.0, 0.0]), (2.4, [2.0, 0.0, 0.0])]);
            k(&mut clip, "neck", "rot", &[(0.0, [-3.0, -6.0, 0.0]), (1.2, [3.0, 6.0, 0.0]), (2.4, [-3.0, -6.0, 0.0])]);
            k(&mut clip, "head", "rot", &[(0.0, [2.0, -8.0, 0.0]), (1.2, [-2.0, 8.0, 0.0]), (2.4, [2.0, -8.0, 0.0])]);
            k(&mut clip, "tail_1", "rot", &[(0.0, [8.0, -16.0, 0.0]), (1.2, [12.0, 16.0, 0.0]), (2.4, [8.0, -16.0, 0.0])]);
            k(&mut clip, "tail_2", "rot", &[(0.0, [10.0, -24.0, 0.0]), (1.2, [6.0, 24.0, 0.0]), (2.4, [10.0, -24.0, 0.0])]);
        }
    }
    clip
}

pub fn build_rig_anim_preset_for(rig_id: &str, preset: &str, bone_names: &[String]) -> AnimClip {
    if bone_names.iter().any(|n| n == "front_upper_l") {
        return build_quadruped_anim_preset(rig_id, preset);
    }
    let is_r15 = bone_names.iter().any(|n| n == "LowerTorso");
    let is_mixamo = bone_names.iter().any(|n| n.starts_with("mixamorig:"));
    let map_bone = |logical: &str| -> String {
        let mapped = if is_r15 {
            match logical {
                "hips" => "LowerTorso",
                "spine" | "chest" => "UpperTorso",
                "head" => "Head",
                "upper_arm_l" => "LeftUpperArm",
                "lower_arm_l" => "LeftLowerArm",
                "hand_l" => "LeftHand",
                "upper_arm_r" => "RightUpperArm",
                "lower_arm_r" => "RightLowerArm",
                "hand_r" => "RightHand",
                "thigh_l" => "LeftUpperLeg",
                "shin_l" => "LeftLowerLeg",
                "foot_l" => "LeftFoot",
                "thigh_r" => "RightUpperLeg",
                "shin_r" => "RightLowerLeg",
                "foot_r" => "RightFoot",
                other => other,
            }
        } else if is_mixamo {
            match logical {
                "hips" => "mixamorig:Hips",
                "spine" => "mixamorig:Spine",
                "chest" => "mixamorig:Spine2",
                "head" => "mixamorig:Head",
                "upper_arm_l" => "mixamorig:LeftArm",
                "lower_arm_l" => "mixamorig:LeftForeArm",
                "hand_l" => "mixamorig:LeftHand",
                "upper_arm_r" => "mixamorig:RightArm",
                "lower_arm_r" => "mixamorig:RightForeArm",
                "hand_r" => "mixamorig:RightHand",
                "thigh_l" => "mixamorig:LeftUpLeg",
                "shin_l" => "mixamorig:LeftLeg",
                "foot_l" => "mixamorig:LeftFoot",
                "thigh_r" => "mixamorig:RightUpLeg",
                "shin_r" => "mixamorig:RightLeg",
                "foot_r" => "mixamorig:RightFoot",
                other => other,
            }
        } else {
            logical
        };
        format!("{}:{}", rig_id, mapped)
    };
    let p = preset.to_lowercase();
    let mut clip = AnimClip::new(&p, 2.0);
    let b = |name: &str| map_bone(name);

    match p.as_str() {
        "walk" => {
            // 12-Principle Biomechanical Walk: figure-8 pelvis sway + roll, counter-twist spine/chest,
            // stabilized head, delayed forearm/wrist pendulum, heel-strike & toe-off ankle roll!
            clip.duration = 1.12;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3])]| {
                for &(t, v) in pts { clip.set_key(&b(bone), prop, t, v, "spline"); }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.025, -0.025, 0.0]), (0.14, [0.032, -0.042, 0.0]), (0.28, [0.018, 0.038, 0.0]), (0.42, [-0.010, 0.018, 0.0]), (0.56, [-0.025, -0.025, 0.0]), (0.70, [-0.032, -0.042, 0.0]), (0.84, [-0.018, 0.038, 0.0]), (0.98, [0.010, 0.018, 0.0]), (1.12, [0.025, -0.025, 0.0])]);
            k(&mut clip, "hips", "rot", &[(0.0, [2.0, 9.0, 3.5]), (0.28, [0.0, 2.0, 5.5]), (0.56, [2.0, -9.0, -3.5]), (0.84, [0.0, -2.0, -5.5]), (1.12, [2.0, 9.0, 3.5])]);
            k(&mut clip, "spine", "rot", &[(0.0, [4.0, -5.0, -2.5]), (0.28, [2.0, -1.0, -4.0]), (0.56, [4.0, 5.0, 2.5]), (0.84, [2.0, 1.0, 4.0]), (1.12, [4.0, -5.0, -2.5])]);
            k(&mut clip, "chest", "rot", &[(0.0, [3.0, -12.0, -2.0]), (0.28, [1.0, -3.0, -3.0]), (0.56, [3.0, 12.0, 2.0]), (0.84, [1.0, 3.0, 3.0]), (1.12, [3.0, -12.0, -2.0])]);
            k(&mut clip, "head", "rot", &[(0.0, [-3.0, 7.0, 1.5]), (0.28, [-1.0, 2.0, 2.0]), (0.56, [-3.0, -7.0, -1.5]), (0.84, [-1.0, -2.0, -2.0]), (1.12, [-3.0, 7.0, 1.5])]);
            k(&mut clip, "thigh_l", "rot", &[(0.0, [-30.0, 0.0, 1.5]), (0.28, [-4.0, 0.0, 0.0]), (0.56, [26.0, 0.0, -1.5]), (0.84, [-16.0, 0.0, 0.5]), (1.12, [-30.0, 0.0, 1.5])]);
            k(&mut clip, "shin_l", "rot", &[(0.0, [6.0, 0.0, 0.0]), (0.14, [16.0, 0.0, 0.0]), (0.28, [6.0, 0.0, 0.0]), (0.56, [18.0, 0.0, 0.0]), (0.76, [54.0, 0.0, 0.0]), (0.98, [22.0, 0.0, 0.0]), (1.12, [6.0, 0.0, 0.0])]);
            k(&mut clip, "foot_l", "rot", &[(0.0, [-14.0, 0.0, 0.0]), (0.14, [4.0, 0.0, 0.0]), (0.56, [24.0, 0.0, 0.0]), (0.84, [-6.0, 0.0, 0.0]), (1.12, [-14.0, 0.0, 0.0])]);
            k(&mut clip, "thigh_r", "rot", &[(0.0, [26.0, 0.0, 1.5]), (0.28, [-16.0, 0.0, -0.5]), (0.56, [-30.0, 0.0, -1.5]), (0.84, [-4.0, 0.0, 0.0]), (1.12, [26.0, 0.0, 1.5])]);
            k(&mut clip, "shin_r", "rot", &[(0.0, [18.0, 0.0, 0.0]), (0.20, [54.0, 0.0, 0.0]), (0.42, [22.0, 0.0, 0.0]), (0.56, [6.0, 0.0, 0.0]), (0.70, [16.0, 0.0, 0.0]), (0.84, [6.0, 0.0, 0.0]), (1.12, [18.0, 0.0, 0.0])]);
            k(&mut clip, "foot_r", "rot", &[(0.0, [24.0, 0.0, 0.0]), (0.28, [-6.0, 0.0, 0.0]), (0.56, [-14.0, 0.0, 0.0]), (0.70, [4.0, 0.0, 0.0]), (1.12, [24.0, 0.0, 0.0])]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [24.0, 0.0, -10.0]), (0.28, [2.0, 0.0, -13.0]), (0.56, [-26.0, 0.0, -8.0]), (0.84, [4.0, 0.0, -12.0]), (1.12, [24.0, 0.0, -10.0])]);
            k(&mut clip, "lower_arm_l", "rot", &[(0.0, [-14.0, 0.0, 0.0]), (0.14, [-10.0, 0.0, 0.0]), (0.56, [-36.0, 0.0, 0.0]), (0.70, [-42.0, 0.0, 0.0]), (1.12, [-14.0, 0.0, 0.0])]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-26.0, 0.0, 8.0]), (0.28, [4.0, 0.0, 12.0]), (0.56, [24.0, 0.0, 10.0]), (0.84, [2.0, 0.0, 13.0]), (1.12, [-26.0, 0.0, 8.0])]);
            k(&mut clip, "lower_arm_r", "rot", &[(0.0, [-36.0, 0.0, 0.0]), (0.14, [-42.0, 0.0, 0.0]), (0.56, [-14.0, 0.0, 0.0]), (0.70, [-10.0, 0.0, 0.0]), (1.12, [-36.0, 0.0, 0.0])]);
            clip.add_event(0.06, "footstep", "left");
            clip.add_event(0.62, "footstep", "right");
        }
        "run" => {
            // Dynamic Athletic Sprint: forward lean, flight phase, high knee drive, pumping elbows & torso twist!
            clip.duration = 0.72;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3])]| {
                for &(t, v) in pts { clip.set_key(&b(bone), prop, t, v, "spline"); }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.02, -0.055, 0.0]), (0.18, [0.0, 0.095, 0.0]), (0.36, [-0.02, -0.055, 0.0]), (0.54, [0.0, 0.095, 0.0]), (0.72, [0.02, -0.055, 0.0])]);
            k(&mut clip, "hips", "rot", &[(0.0, [8.0, 14.0, 4.0]), (0.36, [8.0, -14.0, -4.0]), (0.72, [8.0, 14.0, 4.0])]);
            k(&mut clip, "spine", "rot", &[(0.0, [14.0, -8.0, -3.0]), (0.36, [14.0, 8.0, 3.0]), (0.72, [14.0, -8.0, -3.0])]);
            k(&mut clip, "chest", "rot", &[(0.0, [10.0, -20.0, -4.0]), (0.36, [10.0, 20.0, 4.0]), (0.72, [10.0, -20.0, -4.0])]);
            k(&mut clip, "head", "rot", &[(0.0, [-16.0, 12.0, 2.0]), (0.36, [-16.0, -12.0, -2.0]), (0.72, [-16.0, 12.0, 2.0])]);
            k(&mut clip, "thigh_l", "rot", &[(0.0, [-56.0, 0.0, 0.0]), (0.18, [-14.0, 0.0, 0.0]), (0.36, [48.0, 0.0, 0.0]), (0.54, [-32.0, 0.0, 0.0]), (0.72, [-56.0, 0.0, 0.0])]);
            k(&mut clip, "shin_l", "rot", &[(0.0, [24.0, 0.0, 0.0]), (0.18, [14.0, 0.0, 0.0]), (0.36, [44.0, 0.0, 0.0]), (0.54, [92.0, 0.0, 0.0]), (0.72, [24.0, 0.0, 0.0])]);
            k(&mut clip, "foot_l", "rot", &[(0.0, [-12.0, 0.0, 0.0]), (0.36, [34.0, 0.0, 0.0]), (0.72, [-12.0, 0.0, 0.0])]);
            k(&mut clip, "thigh_r", "rot", &[(0.0, [48.0, 0.0, 0.0]), (0.18, [-32.0, 0.0, 0.0]), (0.36, [-56.0, 0.0, 0.0]), (0.54, [-14.0, 0.0, 0.0]), (0.72, [48.0, 0.0, 0.0])]);
            k(&mut clip, "shin_r", "rot", &[(0.0, [44.0, 0.0, 0.0]), (0.18, [92.0, 0.0, 0.0]), (0.36, [24.0, 0.0, 0.0]), (0.54, [14.0, 0.0, 0.0]), (0.72, [44.0, 0.0, 0.0])]);
            k(&mut clip, "foot_r", "rot", &[(0.0, [34.0, 0.0, 0.0]), (0.36, [-12.0, 0.0, 0.0]), (0.72, [34.0, 0.0, 0.0])]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [52.0, 0.0, -14.0]), (0.36, [-58.0, 0.0, -12.0]), (0.72, [52.0, 0.0, -14.0])]);
            k(&mut clip, "lower_arm_l", "rot", &[(0.0, [-68.0, 0.0, 0.0]), (0.36, [-96.0, 0.0, 0.0]), (0.72, [-68.0, 0.0, 0.0])]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-58.0, 0.0, 12.0]), (0.36, [52.0, 0.0, 14.0]), (0.72, [-58.0, 0.0, 12.0])]);
            k(&mut clip, "lower_arm_r", "rot", &[(0.0, [-96.0, 0.0, 0.0]), (0.36, [-68.0, 0.0, 0.0]), (0.72, [-96.0, 0.0, 0.0])]);
            clip.add_event(0.04, "footstep", "left");
            clip.add_event(0.40, "footstep", "right");
        }
        "slash" | "attack" => {
            // AAA Action-RPG Cleave: deep coiled anticipation -> whip-snap torso/arm/wrist cascade -> overshoot & settle!
            clip.duration = 1.5;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3], &str)]| {
                for &(t, v, e) in pts { clip.set_key(&b(bone), prop, t, v, e); }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, -0.02, 0.0], "smooth"), (0.36, [-0.05, -0.14, -0.12], "ease_in"), (0.56, [0.06, -0.12, 0.24], "snap"), (0.88, [0.04, -0.07, 0.16], "overshoot"), (1.5, [0.0, -0.02, 0.0], "smooth")]);
            k(&mut clip, "hips", "rot", &[(0.0, [4.0, -22.0, 0.0], "smooth"), (0.36, [12.0, -58.0, -6.0], "ease_in"), (0.56, [16.0, 52.0, 8.0], "snap"), (0.88, [10.0, 40.0, 4.0], "overshoot"), (1.5, [4.0, -22.0, 0.0], "smooth")]);
            k(&mut clip, "spine", "rot", &[(0.0, [6.0, -10.0, 0.0], "smooth"), (0.36, [-8.0, -26.0, -10.0], "ease_in"), (0.58, [18.0, 32.0, 10.0], "snap"), (1.5, [6.0, -10.0, 0.0], "smooth")]);
            k(&mut clip, "chest", "rot", &[(0.0, [6.0, -14.0, 0.0], "smooth"), (0.38, [-14.0, -42.0, -14.0], "ease_in"), (0.59, [22.0, 58.0, 16.0], "snap"), (0.92, [14.0, 42.0, 8.0], "overshoot"), (1.5, [6.0, -14.0, 0.0], "smooth")]);
            k(&mut clip, "head", "rot", &[(0.0, [-4.0, 34.0, 0.0], "smooth"), (0.38, [8.0, 62.0, 10.0], "ease_in"), (0.59, [-14.0, -48.0, -10.0], "snap"), (1.5, [-4.0, 34.0, 0.0], "smooth")]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-26.0, 12.0, 22.0], "smooth"), (0.38, [-146.0, -44.0, 52.0], "ease_in"), (0.60, [46.0, 74.0, -44.0], "snap"), (0.94, [28.0, 54.0, -24.0], "overshoot"), (1.5, [-26.0, 12.0, 22.0], "smooth")]);
            k(&mut clip, "lower_arm_r", "rot", &[(0.0, [-44.0, 0.0, 0.0], "smooth"), (0.40, [-84.0, 0.0, 0.0], "ease_in"), (0.62, [-8.0, 0.0, 0.0], "snap"), (0.95, [-28.0, 0.0, 0.0], "smooth"), (1.5, [-44.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "hand_r", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.42, [-35.0, 0.0, 20.0], "ease_in"), (0.64, [42.0, 0.0, -18.0], "snap"), (1.5, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [-20.0, -12.0, -18.0], "smooth"), (0.38, [-55.0, 26.0, -26.0], "ease_in"), (0.60, [42.0, -32.0, -52.0], "snap"), (1.5, [-20.0, -12.0, -18.0], "smooth")]);
            k(&mut clip, "lower_arm_l", "rot", &[(0.0, [-32.0, 0.0, 0.0], "smooth"), (0.38, [-72.0, 0.0, 0.0], "ease_in"), (0.60, [-24.0, 0.0, 0.0], "snap"), (1.5, [-32.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "thigh_l", "rot", &[(0.0, [-14.0, 0.0, 0.0], "smooth"), (0.36, [-34.0, 0.0, -6.0], "ease_in"), (0.56, [-50.0, 0.0, -8.0], "snap"), (1.5, [-14.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "shin_l", "rot", &[(0.0, [18.0, 0.0, 0.0], "smooth"), (0.36, [44.0, 0.0, 0.0], "ease_in"), (0.56, [54.0, 0.0, 0.0], "snap"), (1.5, [18.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "thigh_r", "rot", &[(0.0, [14.0, 0.0, 0.0], "smooth"), (0.36, [-10.0, 0.0, 6.0], "ease_in"), (0.56, [36.0, 0.0, 10.0], "snap"), (1.5, [14.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "shin_r", "rot", &[(0.0, [16.0, 0.0, 0.0], "smooth"), (0.36, [38.0, 0.0, 0.0], "ease_in"), (0.56, [22.0, 0.0, 0.0], "snap"), (1.5, [16.0, 0.0, 0.0], "smooth")]);
            clip.add_event(0.38, "play_sfx", "sword_whoosh");
            clip.add_event(0.46, "hitbox_on", "sword_blade");
            clip.add_event(0.50, "spawn_vfx", "slash_fx");
            clip.add_event(0.76, "hitbox_off", "sword_blade");
        }
        "combo" => {
            // 3-Hit Action-RPG Combo: Right-to-Left Cleave -> Backhand Spin -> Overhead Finisher!
            clip.duration = 2.4;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3], &str)]| {
                for &(t, v, e) in pts { clip.set_key(&b(bone), prop, t, v, e); }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, -0.02, 0.0], "smooth"), (0.35, [0.0, -0.10, 0.14], "snap"), (0.95, [0.0, -0.08, 0.24], "snap"), (1.45, [0.0, 0.18, 0.10], "ease_out"), (1.75, [0.0, -0.18, 0.34], "snap"), (2.4, [0.0, -0.02, 0.0], "smooth")]);
            k(&mut clip, "hips", "rot", &[(0.0, [4.0, -25.0, 0.0], "smooth"), (0.40, [10.0, 48.0, 0.0], "snap"), (0.98, [12.0, -52.0, 0.0], "snap"), (1.45, [-10.0, 0.0, 0.0], "ease_out"), (1.78, [22.0, 12.0, 0.0], "snap"), (2.4, [4.0, -25.0, 0.0], "smooth")]);
            k(&mut clip, "chest", "rot", &[(0.0, [6.0, -18.0, 0.0], "smooth"), (0.42, [16.0, 56.0, 14.0], "snap"), (1.00, [16.0, -58.0, -14.0], "snap"), (1.45, [-22.0, 0.0, 0.0], "ease_out"), (1.78, [34.0, 16.0, 0.0], "snap"), (2.4, [6.0, -18.0, 0.0], "smooth")]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-30.0, 10.0, 24.0], "smooth"), (0.20, [-130.0, -40.0, 48.0], "ease_in"), (0.42, [42.0, 72.0, -42.0], "snap"), (1.00, [-50.0, -68.0, 58.0], "snap"), (1.46, [-165.0, 0.0, 12.0], "ease_out"), (1.78, [58.0, 14.0, -16.0], "snap"), (2.4, [-30.0, 10.0, 24.0], "smooth")]);
            k(&mut clip, "lower_arm_r", "rot", &[(0.0, [-42.0, 0.0, 0.0], "smooth"), (0.42, [-10.0, 0.0, 0.0], "snap"), (1.00, [-20.0, 0.0, 0.0], "snap"), (1.46, [-55.0, 0.0, 0.0], "ease_out"), (1.78, [-8.0, 0.0, 0.0], "snap"), (2.4, [-42.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [-20.0, -10.0, -18.0], "smooth"), (0.42, [38.0, -28.0, -48.0], "snap"), (1.00, [-40.0, 32.0, -28.0], "snap"), (1.46, [-145.0, 0.0, -20.0], "ease_out"), (1.78, [44.0, 0.0, -32.0], "snap"), (2.4, [-20.0, -10.0, -18.0], "smooth")]);
            clip.add_event(0.36, "spawn_vfx", "slash_1");
            clip.add_event(0.94, "spawn_vfx", "slash_2");
            clip.add_event(1.72, "spawn_vfx", "impact_finisher");
        }
        "cast" | "cast_spell" => {
            // Arcane Spell Cast: gather levitation coil -> arms wide channeling -> double-hand blast + recoil!
            clip.duration = 2.0;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3], &str)]| {
                for &(t, v, e) in pts { clip.set_key(&b(bone), prop, t, v, e); }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.55, [0.0, -0.10, -0.06], "ease_in"), (1.05, [0.0, 0.16, -0.04], "smooth"), (1.32, [0.0, 0.06, -0.14], "snap"), (2.0, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "chest", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.85, [-18.0, 0.0, 0.0], "smooth"), (1.32, [22.0, 0.0, 0.0], "snap"), (2.0, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "head", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.85, [-22.0, 0.0, 0.0], "smooth"), (1.32, [10.0, 0.0, 0.0], "snap"), (2.0, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [-12.0, 0.0, -16.0], "smooth"), (0.85, [-118.0, -28.0, -56.0], "smooth"), (1.32, [-88.0, 18.0, -8.0], "snap"), (2.0, [-12.0, 0.0, -16.0], "smooth")]);
            k(&mut clip, "lower_arm_l", "rot", &[(0.0, [-24.0, 0.0, 0.0], "smooth"), (0.85, [-52.0, 0.0, 0.0], "smooth"), (1.32, [-8.0, 0.0, 0.0], "snap"), (2.0, [-24.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-12.0, 0.0, 16.0], "smooth"), (0.85, [-118.0, 28.0, 56.0], "smooth"), (1.32, [-88.0, -18.0, 8.0], "snap"), (2.0, [-12.0, 0.0, 16.0], "smooth")]);
            k(&mut clip, "lower_arm_r", "rot", &[(0.0, [-24.0, 0.0, 0.0], "smooth"), (0.85, [-52.0, 0.0, 0.0], "smooth"), (1.32, [-8.0, 0.0, 0.0], "snap"), (2.0, [-24.0, 0.0, 0.0], "smooth")]);
            clip.add_event(0.50, "spawn_vfx", "charge_aura");
            clip.add_event(1.28, "spawn_vfx", "spell_blast");
        }
        "jump" => {
            // Heroic Athletic Jump: deep anticipation crouch -> explosive launch -> asymmetric apex -> cushioned landing!
            clip.duration = 1.44;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3], &str)]| {
                for &(t, v, e) in pts { clip.set_key(&b(bone), prop, t, v, e); }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.28, [0.0, -0.26, -0.04], "ease_in"), (0.72, [0.0, 0.72, 0.06], "ease_out"), (1.10, [0.0, -0.22, 0.02], "ease_in"), (1.44, [0.0, 0.0, 0.0], "overshoot")]);
            k(&mut clip, "chest", "rot", &[(0.0, [2.0, 0.0, 0.0], "smooth"), (0.28, [26.0, 0.0, 0.0], "ease_in"), (0.72, [-14.0, 8.0, 0.0], "ease_out"), (1.10, [24.0, 0.0, 0.0], "ease_in"), (1.44, [2.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "thigh_l", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.28, [-56.0, 0.0, 0.0], "ease_in"), (0.72, [-62.0, 0.0, 0.0], "ease_out"), (1.10, [-52.0, 0.0, 0.0], "ease_in"), (1.44, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "shin_l", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.28, [86.0, 0.0, 0.0], "ease_in"), (0.72, [96.0, 0.0, 0.0], "ease_out"), (1.10, [78.0, 0.0, 0.0], "ease_in"), (1.44, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "thigh_r", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.28, [-56.0, 0.0, 0.0], "ease_in"), (0.72, [16.0, 0.0, 0.0], "ease_out"), (1.10, [-52.0, 0.0, 0.0], "ease_in"), (1.44, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "shin_r", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.28, [86.0, 0.0, 0.0], "ease_in"), (0.72, [34.0, 0.0, 0.0], "ease_out"), (1.10, [78.0, 0.0, 0.0], "ease_in"), (1.44, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [0.0, 0.0, -12.0], "smooth"), (0.28, [54.0, 0.0, -22.0], "ease_in"), (0.72, [-142.0, 0.0, -34.0], "ease_out"), (1.10, [36.0, 0.0, -22.0], "ease_in"), (1.44, [0.0, 0.0, -12.0], "smooth")]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [0.0, 0.0, 12.0], "smooth"), (0.28, [54.0, 0.0, 22.0], "ease_in"), (0.72, [-142.0, 0.0, 34.0], "ease_out"), (1.10, [36.0, 0.0, 22.0], "ease_in"), (1.44, [0.0, 0.0, 12.0], "smooth")]);
            clip.add_event(0.32, "play_sfx", "jump_launch");
            clip.add_event(1.08, "play_sfx", "land_impact");
        }
        "wave" => {
            clip.duration = 1.6;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3])]| {
                for &(t, v) in pts { clip.set_key(&b(bone), prop, t, v, "spline"); }
            };
            k(&mut clip, "hips", "rot", &[(0.0, [0.0, -6.0, -3.0]), (0.8, [0.0, 4.0, 3.0]), (1.6, [0.0, -6.0, -3.0])]);
            k(&mut clip, "chest", "rot", &[(0.0, [-3.0, -8.0, -4.0]), (0.8, [-5.0, 6.0, 4.0]), (1.6, [-3.0, -8.0, -4.0])]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-142.0, 0.0, 24.0]), (0.4, [-148.0, 0.0, 34.0]), (0.8, [-142.0, 0.0, 22.0]), (1.2, [-148.0, 0.0, 34.0]), (1.6, [-142.0, 0.0, 24.0])]);
            k(&mut clip, "lower_arm_r", "rot", &[(0.0, [0.0, 0.0, -26.0]), (0.4, [0.0, 0.0, 32.0]), (0.8, [0.0, 0.0, -26.0]), (1.2, [0.0, 0.0, 32.0]), (1.6, [0.0, 0.0, -26.0])]);
            k(&mut clip, "hand_r", "rot", &[(0.0, [0.0, 0.0, -18.0]), (0.45, [0.0, 0.0, 22.0]), (0.85, [0.0, 0.0, -18.0]), (1.25, [0.0, 0.0, 22.0]), (1.6, [0.0, 0.0, -18.0])]);
            k(&mut clip, "head", "rot", &[(0.0, [-4.0, -10.0, 8.0]), (0.8, [-2.0, 8.0, -7.0]), (1.6, [-4.0, -10.0, 8.0])]);
        }
        _ => {
            // Living Breathing Combat Idle: hip weight shift, chest breath wave, delayed arm sway & attentive head!
            clip.duration = 2.6;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3])]| {
                for &(t, v) in pts { clip.set_key(&b(bone), prop, t, v, "spline"); }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.015, 0.0, 0.0]), (0.65, [0.0, -0.022, 0.0]), (1.30, [-0.015, -0.032, 0.0]), (1.95, [0.0, -0.012, 0.0]), (2.6, [0.015, 0.0, 0.0])]);
            k(&mut clip, "hips", "rot", &[(0.0, [2.0, -12.0, 2.0]), (1.30, [4.0, -6.0, -2.5]), (2.6, [2.0, -12.0, 2.0])]);
            k(&mut clip, "spine", "rot", &[(0.0, [3.0, 4.0, -1.5]), (1.30, [-2.0, 8.0, 1.5]), (2.6, [3.0, 4.0, -1.5])]);
            k(&mut clip, "chest", "rot", &[(0.0, [3.0, -8.0, -1.0]), (1.30, [-5.0, 6.0, 2.0]), (2.6, [3.0, -8.0, -1.0])]);
            k(&mut clip, "head", "rot", &[(0.0, [-3.0, 12.0, 1.5]), (0.85, [-1.0, 6.0, -2.0]), (1.75, [2.0, 16.0, 1.0]), (2.6, [-3.0, 12.0, 1.5])]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [-14.0, 0.0, -16.0]), (1.30, [-6.0, 0.0, -22.0]), (2.6, [-14.0, 0.0, -16.0])]);
            k(&mut clip, "lower_arm_l", "rot", &[(0.0, [-32.0, 0.0, 0.0]), (1.45, [-22.0, 0.0, 0.0]), (2.6, [-32.0, 0.0, 0.0])]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-22.0, 6.0, 18.0]), (1.30, [-12.0, 2.0, 24.0]), (2.6, [-22.0, 6.0, 18.0])]);
            k(&mut clip, "lower_arm_r", "rot", &[(0.0, [-42.0, 0.0, 0.0]), (1.45, [-30.0, 0.0, 0.0]), (2.6, [-42.0, 0.0, 0.0])]);
            k(&mut clip, "thigh_l", "rot", &[(0.0, [-10.0, 0.0, -4.0]), (1.30, [-14.0, 0.0, -4.0]), (2.6, [-10.0, 0.0, -4.0])]);
            k(&mut clip, "shin_l", "rot", &[(0.0, [14.0, 0.0, 0.0]), (1.30, [20.0, 0.0, 0.0]), (2.6, [14.0, 0.0, 0.0])]);
            k(&mut clip, "thigh_r", "rot", &[(0.0, [8.0, 0.0, 4.0]), (1.30, [10.0, 0.0, 4.0]), (2.6, [8.0, 0.0, 4.0])]);
            k(&mut clip, "shin_r", "rot", &[(0.0, [10.0, 0.0, 0.0]), (1.30, [16.0, 0.0, 0.0]), (2.6, [10.0, 0.0, 0.0])]);
        }
    }
    clip
}

fn bone_matches_mask(target: &str, mask: &str) -> bool {
    let m = mask.to_lowercase();
    if m == "all" || m.is_empty() { return true; }
    let bone = target.split_once(':').map(|(_, b)| b).unwrap_or(target).to_lowercase();
    match m.as_str() {
        "upper" | "upper_body" => {
            bone.contains("spine") || bone.contains("chest") || bone.contains("neck") || bone.contains("head")
                || bone.contains("shoulder") || bone.contains("arm") || bone.contains("hand")
                || bone.contains("uppertorso") || bone.contains("front_")
        }
        "lower" | "lower_body" => {
            bone.contains("hip") || bone.contains("thigh") || bone.contains("shin") || bone.contains("foot")
                || bone.contains("leg") || bone.contains("lowertorso") || bone.contains("back_")
        }
        "left_arm" => (bone.contains("arm") || bone.contains("hand") || bone.contains("shoulder")) && (bone.ends_with("_l") || bone.contains("left")),
        "right_arm" => (bone.contains("arm") || bone.contains("hand") || bone.contains("shoulder")) && (bone.ends_with("_r") || bone.contains("right")),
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
            let tb = if base.duration > 0.05 { t % base.duration } else { 0.0 };
            let to = if overlay.duration > 0.05 { t % overlay.duration } else { 0.0 };
            let vb = base.sample_target(&tgt, &prop, tb).unwrap_or([0.0; 3]);
            let val = if use_over {
                let vo = overlay.sample_target(&tgt, &prop, to).unwrap_or([0.0; 3]);
                [lerp_f32(vb[0], vo[0], w), lerp_f32(vb[1], vo[1], w), lerp_f32(vb[2], vo[2], w)]
            } else {
                vb
            };
            out.set_key(&tgt, &prop, t, val, "linear");
        }
    }
    for ev in &base.events {
        out.add_event(ev.time, &ev.name, &ev.arg);
    }
    for ev in &overlay.events {
        out.add_event(ev.time, &ev.name, &ev.arg);
    }
    out
}
