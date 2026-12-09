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
        if self.keys.is_empty() {
            return [0.0, 0.0, 0.0];
        }
        if self.keys.len() == 1 || t <= self.keys[0].time {
            return self.keys[0].value;
        }
        let last = &self.keys[self.keys.len() - 1];
        if t >= last.time {
            return last.value;
        }
        for w in self.keys.windows(2) {
            let (k0, k1) = (&w[0], &w[1]);
            if t >= k0.time && t <= k1.time {
                let dt = (k1.time - k0.time).max(1e-6);
                let u = ((t - k0.time) / dt).clamp(0.0, 1.0);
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
        "smooth" | "ease" | "cubic" => x * x * (3.0 - 2.0 * x),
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

// Generate rich multi-bone AAA character animation clips (auto-adapts to humanoid, Roblox R15, and Mixamo bone names!)
pub fn build_rig_anim_preset_for(rig_id: &str, preset: &str, bone_names: &[String]) -> AnimClip {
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
            clip.duration = 1.2;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3])]| {
                for &(t, v) in pts {
                    clip.set_key(&b(bone), prop, t, v, "smooth");
                }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, 0.0, 0.0]), (0.3, [0.0, 0.05, 0.0]), (0.6, [0.0, 0.0, 0.0]), (0.9, [0.0, 0.05, 0.0]), (1.2, [0.0, 0.0, 0.0])]);
            k(&mut clip, "hips", "rot", &[(0.0, [0.0, 8.0, 0.0]), (0.6, [0.0, -8.0, 0.0]), (1.2, [0.0, 8.0, 0.0])]);
            k(&mut clip, "chest", "rot", &[(0.0, [4.0, -10.0, 0.0]), (0.6, [4.0, 10.0, 0.0]), (1.2, [4.0, -10.0, 0.0])]);
            k(&mut clip, "thigh_l", "rot", &[(0.0, [-32.0, 0.0, 0.0]), (0.6, [28.0, 0.0, 0.0]), (1.2, [-32.0, 0.0, 0.0])]);
            k(&mut clip, "shin_l", "rot", &[(0.0, [8.0, 0.0, 0.0]), (0.3, [42.0, 0.0, 0.0]), (0.6, [12.0, 0.0, 0.0]), (0.9, [4.0, 0.0, 0.0]), (1.2, [8.0, 0.0, 0.0])]);
            k(&mut clip, "thigh_r", "rot", &[(0.0, [28.0, 0.0, 0.0]), (0.6, [-32.0, 0.0, 0.0]), (1.2, [28.0, 0.0, 0.0])]);
            k(&mut clip, "shin_r", "rot", &[(0.0, [12.0, 0.0, 0.0]), (0.3, [4.0, 0.0, 0.0]), (0.6, [8.0, 0.0, 0.0]), (0.9, [42.0, 0.0, 0.0]), (1.2, [12.0, 0.0, 0.0])]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [24.0, 0.0, -8.0]), (0.6, [-26.0, 0.0, -8.0]), (1.2, [24.0, 0.0, -8.0])]);
            k(&mut clip, "lower_arm_l", "rot", &[(0.0, [-18.0, 0.0, 0.0]), (0.6, [-35.0, 0.0, 0.0]), (1.2, [-18.0, 0.0, 0.0])]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-26.0, 0.0, 8.0]), (0.6, [24.0, 0.0, 8.0]), (1.2, [-26.0, 0.0, 8.0])]);
            k(&mut clip, "lower_arm_r", "rot", &[(0.0, [-35.0, 0.0, 0.0]), (0.6, [-18.0, 0.0, 0.0]), (1.2, [-35.0, 0.0, 0.0])]);
            clip.add_event(0.28, "footstep", "left");
            clip.add_event(0.88, "footstep", "right");
        }
        "run" => {
            clip.duration = 0.75;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3])]| {
                for &(t, v) in pts {
                    clip.set_key(&b(bone), prop, t, v, "smooth");
                }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, -0.04, 0.0]), (0.19, [0.0, 0.09, 0.0]), (0.375, [0.0, -0.04, 0.0]), (0.56, [0.0, 0.09, 0.0]), (0.75, [0.0, -0.04, 0.0])]);
            k(&mut clip, "spine", "rot", &[(0.0, [14.0, 0.0, 0.0]), (0.75, [14.0, 0.0, 0.0])]);
            k(&mut clip, "chest", "rot", &[(0.0, [8.0, -16.0, 0.0]), (0.375, [8.0, 16.0, 0.0]), (0.75, [8.0, -16.0, 0.0])]);
            k(&mut clip, "thigh_l", "rot", &[(0.0, [-52.0, 0.0, 0.0]), (0.375, [44.0, 0.0, 0.0]), (0.75, [-52.0, 0.0, 0.0])]);
            k(&mut clip, "shin_l", "rot", &[(0.0, [20.0, 0.0, 0.0]), (0.19, [78.0, 0.0, 0.0]), (0.375, [32.0, 0.0, 0.0]), (0.56, [12.0, 0.0, 0.0]), (0.75, [20.0, 0.0, 0.0])]);
            k(&mut clip, "thigh_r", "rot", &[(0.0, [44.0, 0.0, 0.0]), (0.375, [-52.0, 0.0, 0.0]), (0.75, [44.0, 0.0, 0.0])]);
            k(&mut clip, "shin_r", "rot", &[(0.0, [32.0, 0.0, 0.0]), (0.19, [12.0, 0.0, 0.0]), (0.375, [20.0, 0.0, 0.0]), (0.56, [78.0, 0.0, 0.0]), (0.75, [32.0, 0.0, 0.0])]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [48.0, 0.0, -10.0]), (0.375, [-54.0, 0.0, -10.0]), (0.75, [48.0, 0.0, -10.0])]);
            k(&mut clip, "lower_arm_l", "rot", &[(0.0, [-75.0, 0.0, 0.0]), (0.75, [-75.0, 0.0, 0.0])]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-54.0, 0.0, 10.0]), (0.375, [48.0, 0.0, 10.0]), (0.75, [-54.0, 0.0, 10.0])]);
            k(&mut clip, "lower_arm_r", "rot", &[(0.0, [-75.0, 0.0, 0.0]), (0.75, [-75.0, 0.0, 0.0])]);
        }
        "slash" | "attack" => {
            // AAA Hero Combat Slash: anticipation wind-up -> explosive diagonal cleave -> follow-through recovery
            clip.duration = 1.6;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3], &str)]| {
                for &(t, v, e) in pts {
                    clip.set_key(&b(bone), prop, t, v, e);
                }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.35, [0.0, -0.08, -0.06], "ease_in"), (0.65, [0.0, -0.1, 0.18], "ease_out"), (1.6, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "hips", "rot", &[(0.0, [0.0, -18.0, 0.0], "smooth"), (0.35, [6.0, -48.0, 0.0], "ease_in"), (0.65, [12.0, 42.0, 0.0], "ease_out"), (1.15, [8.0, 32.0, 0.0], "smooth"), (1.6, [0.0, -18.0, 0.0], "smooth")]);
            k(&mut clip, "chest", "rot", &[(0.0, [4.0, -15.0, 0.0], "smooth"), (0.35, [-10.0, -40.0, -12.0], "ease_in"), (0.65, [18.0, 52.0, 14.0], "ease_out"), (1.15, [12.0, 38.0, 8.0], "smooth"), (1.6, [4.0, -15.0, 0.0], "smooth")]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-28.0, 10.0, 22.0], "smooth"), (0.35, [-128.0, -35.0, 45.0], "ease_in"), (0.65, [38.0, 68.0, -38.0], "ease_out"), (1.15, [24.0, 48.0, -20.0], "smooth"), (1.6, [-28.0, 10.0, 22.0], "smooth")]);
            k(&mut clip, "lower_arm_r", "rot", &[(0.0, [-42.0, 0.0, 0.0], "smooth"), (0.35, [-65.0, 0.0, 0.0], "ease_in"), (0.65, [-12.0, 0.0, 0.0], "ease_out"), (1.6, [-42.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [-18.0, -10.0, -18.0], "smooth"), (0.35, [-45.0, 20.0, -28.0], "ease_in"), (0.65, [35.0, -25.0, -45.0], "ease_out"), (1.6, [-18.0, -10.0, -18.0], "smooth")]);
            k(&mut clip, "thigh_l", "rot", &[(0.0, [-12.0, 0.0, 0.0], "smooth"), (0.35, [-22.0, 0.0, 0.0], "smooth"), (0.65, [-42.0, 0.0, 0.0], "ease_out"), (1.6, [-12.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "shin_l", "rot", &[(0.0, [14.0, 0.0, 0.0], "smooth"), (0.65, [44.0, 0.0, 0.0], "ease_out"), (1.6, [14.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "thigh_r", "rot", &[(0.0, [12.0, 0.0, 0.0], "smooth"), (0.65, [28.0, 0.0, 0.0], "ease_out"), (1.6, [12.0, 0.0, 0.0], "smooth")]);
            clip.add_event(0.36, "play_sfx", "sword_whoosh");
            clip.add_event(0.46, "hitbox_on", "sword_blade");
            clip.add_event(0.50, "spawn_vfx", "slash_fx");
            clip.add_event(0.78, "hitbox_off", "sword_blade");
        }
        "jump" => {
            clip.duration = 1.4;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3])]| {
                for &(t, v) in pts {
                    clip.set_key(&b(bone), prop, t, v, "smooth");
                }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, 0.0, 0.0]), (0.28, [0.0, -0.22, 0.0]), (0.7, [0.0, 0.65, 0.0]), (1.12, [0.0, -0.18, 0.0]), (1.4, [0.0, 0.0, 0.0])]);
            k(&mut clip, "thigh_l", "rot", &[(0.0, [0.0, 0.0, 0.0]), (0.28, [-48.0, 0.0, 0.0]), (0.7, [-32.0, 0.0, 0.0]), (1.12, [-42.0, 0.0, 0.0]), (1.4, [0.0, 0.0, 0.0])]);
            k(&mut clip, "shin_l", "rot", &[(0.0, [0.0, 0.0, 0.0]), (0.28, [74.0, 0.0, 0.0]), (0.7, [52.0, 0.0, 0.0]), (1.12, [65.0, 0.0, 0.0]), (1.4, [0.0, 0.0, 0.0])]);
            k(&mut clip, "thigh_r", "rot", &[(0.0, [0.0, 0.0, 0.0]), (0.28, [-48.0, 0.0, 0.0]), (0.7, [-12.0, 0.0, 0.0]), (1.12, [-42.0, 0.0, 0.0]), (1.4, [0.0, 0.0, 0.0])]);
            k(&mut clip, "shin_r", "rot", &[(0.0, [0.0, 0.0, 0.0]), (0.28, [74.0, 0.0, 0.0]), (0.7, [24.0, 0.0, 0.0]), (1.12, [65.0, 0.0, 0.0]), (1.4, [0.0, 0.0, 0.0])]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [0.0, 0.0, -12.0]), (0.28, [42.0, 0.0, -18.0]), (0.7, [-135.0, 0.0, -28.0]), (1.4, [0.0, 0.0, -12.0])]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [0.0, 0.0, 12.0]), (0.28, [42.0, 0.0, 18.0]), (0.7, [-135.0, 0.0, 28.0]), (1.4, [0.0, 0.0, 12.0])]);
        }
        "wave" => {
            clip.duration = 1.6;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3])]| {
                for &(t, v) in pts {
                    clip.set_key(&b(bone), prop, t, v, "smooth");
                }
            };
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-140.0, 0.0, 25.0]), (0.8, [-145.0, 0.0, 32.0]), (1.6, [-140.0, 0.0, 25.0])]);
            k(&mut clip, "lower_arm_r", "rot", &[(0.0, [0.0, 0.0, -22.0]), (0.4, [0.0, 0.0, 28.0]), (0.8, [0.0, 0.0, -22.0]), (1.2, [0.0, 0.0, 28.0]), (1.6, [0.0, 0.0, -22.0])]);
            k(&mut clip, "head", "rot", &[(0.0, [0.0, -8.0, 6.0]), (0.8, [0.0, 8.0, -6.0]), (1.6, [0.0, -8.0, 6.0])]);
        }
        _ => {
            // "idle" (breathing combat stance)
            clip.duration = 2.4;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3])]| {
                for &(t, v) in pts {
                    clip.set_key(&b(bone), prop, t, v, "smooth");
                }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, 0.0, 0.0]), (1.2, [0.0, -0.025, 0.0]), (2.4, [0.0, 0.0, 0.0])]);
            k(&mut clip, "chest", "rot", &[(0.0, [2.0, -6.0, 0.0]), (1.2, [-3.0, 6.0, 0.0]), (2.4, [2.0, -6.0, 0.0])]);
            k(&mut clip, "head", "rot", &[(0.0, [-2.0, 5.0, 0.0]), (1.2, [3.0, -5.0, 0.0]), (2.4, [-2.0, 5.0, 0.0])]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [-10.0, 0.0, -14.0]), (1.2, [-4.0, 0.0, -18.0]), (2.4, [-10.0, 0.0, -14.0])]);
            k(&mut clip, "lower_arm_l", "rot", &[(0.0, [-24.0, 0.0, 0.0]), (1.2, [-18.0, 0.0, 0.0]), (2.4, [-24.0, 0.0, 0.0])]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-16.0, 0.0, 16.0]), (1.2, [-10.0, 0.0, 20.0]), (2.4, [-16.0, 0.0, 16.0])]);
            k(&mut clip, "lower_arm_r", "rot", &[(0.0, [-32.0, 0.0, 0.0]), (1.2, [-24.0, 0.0, 0.0]), (2.4, [-32.0, 0.0, 0.0])]);
        }
    }
    clip
}
