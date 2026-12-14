// AAA Character & Creature Animation Presets, Semantic Pose Library & High-Level Choreography

use super::AnimClip;

/// Map logical bone role (`hips`, `chest`, `arm_r`, `forearm_r`, `leg_l`, `shin_l`, `wing_base_l`, `tail_1`, etc.) to any rig's naming convention.
pub fn resolve_semantic_bone(logical: &str, bone_names: &[String]) -> Option<String> {
    if let Some(exact) = bone_names.iter().find(|n| n.eq_ignore_ascii_case(logical)) {
        return Some(exact.clone());
    }
    let low = logical.to_lowercase();
    let norm_logical = match low.as_str() {
        "pelvis" | "hip" | "root_hips" | "waist" => "hips",
        "upper_torso" | "torso" | "ribcage" => "chest",
        "clavicle_l" | "clav_l" | "l_shoulder" => "shoulder_l",
        "clavicle_r" | "clav_r" | "r_shoulder" => "shoulder_r",
        "arm_l" | "l_arm" | "uarm_l" | "left_arm" => "upper_arm_l",
        "arm_r" | "r_arm" | "uarm_r" | "right_arm" => "upper_arm_r",
        "forearm_l" | "elbow_l" | "l_forearm" | "larm_l" => "lower_arm_l",
        "forearm_r" | "elbow_r" | "r_forearm" | "larm_r" => "lower_arm_r",
        "l_hand" | "wrist_l" => "hand_l",
        "r_hand" | "wrist_r" => "hand_r",
        "leg_l" | "l_leg" | "uleg_l" | "left_leg" => "thigh_l",
        "leg_r" | "r_leg" | "uleg_r" | "right_leg" => "thigh_r",
        "knee_l" | "calf_l" | "l_shin" | "lleg_l" => "shin_l",
        "knee_r" | "calf_r" | "r_shin" | "lleg_r" => "shin_r",
        "l_foot" | "ankle_l" => "foot_l",
        "r_foot" | "ankle_r" => "foot_r",
        "wing_l" => "wing_base_l",
        "wing_r" => "wing_base_r",
        "tail" => "tail_1",
        "hrp" | "humanoidrootpart" => "HumanoidRootPart",
        _ => logical,
    };
    if let Some(exact) = bone_names.iter().find(|n| n.eq_ignore_ascii_case(norm_logical)) {
        return Some(exact.clone());
    }
    let is_r6 = bone_names.iter().any(|n| n == "Torso") && bone_names.iter().any(|n| n == "Left Arm");
    let is_r15 = bone_names.iter().any(|n| n == "LowerTorso");
    let is_mixamo = bone_names.iter().any(|n| n.starts_with("mixamorig:"));
    let candidate = if is_r6 {
        match norm_logical {
            "hips" | "spine" | "chest" => "Torso",
            "head" => "Head",
            "upper_arm_l" => "Left Arm",
            "upper_arm_r" => "Right Arm",
            "thigh_l" => "Left Leg",
            "thigh_r" => "Right Leg",
            "HumanoidRootPart" | "root" => "HumanoidRootPart",
            _ => return None,
        }
    } else if is_r15 {
        match norm_logical {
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
        match norm_logical {
            "hips" => "mixamorig:Hips",
            "spine" => "mixamorig:Spine",
            "chest" => "mixamorig:Spine2",
            "neck" => "mixamorig:Neck",
            "head" => "mixamorig:Head",
            "shoulder_l" => "mixamorig:LeftShoulder",
            "shoulder_r" => "mixamorig:RightShoulder",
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
        match norm_logical {
            "chest" if bone_names.iter().any(|n| n == "torso") => "torso",
            "neck" if bone_names.iter().any(|n| n == "neck_1") => "neck_1",
            "upper_arm_l" if bone_names.iter().any(|n| n == "front_upper_l") => "front_upper_l",
            "upper_arm_r" if bone_names.iter().any(|n| n == "front_upper_r") => "front_upper_r",
            "thigh_l" if bone_names.iter().any(|n| n == "back_upper_l") => "back_upper_l",
            "thigh_r" if bone_names.iter().any(|n| n == "back_upper_r") => "back_upper_r",
            other => other,
        }
    };
    bone_names.iter().find(|n| n.eq_ignore_ascii_case(candidate)).cloned()
}

fn build_dragon_anim_preset(rig_id: &str, preset: &str) -> AnimClip {
    let p = preset.to_lowercase();
    let mut clip = AnimClip::new(&p, 2.0);
    let b = |name: &str| format!("{}:{}", rig_id, name);
    let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3], &str)]| {
        for &(t, v, e) in pts { clip.set_key(&b(bone), prop, t, v, e); }
    };
    match p.as_str() {
        "fly" | "hover" => {
            // Sweeping AAA Winged Flight: figure-8 body lift, delayed 3-segment wing wave (base->mid->tip), undulating tail
            clip.duration = 1.6;
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, -0.14, 0.0], "spline"), (0.42, [0.0, 0.24, 0.08], "spline"), (0.85, [0.0, 0.10, 0.02], "spline"), (1.22, [0.0, -0.18, -0.04], "spline"), (1.6, [0.0, -0.14, 0.0], "spline")]);
            k(&mut clip, "hips", "rot", &[(0.0, [-14.0, 0.0, 0.0], "spline"), (0.45, [-22.0, 0.0, 0.0], "spline"), (1.05, [-8.0, 0.0, 0.0], "spline"), (1.6, [-14.0, 0.0, 0.0], "spline")]);
            k(&mut clip, "chest", "rot", &[(0.0, [8.0, 0.0, 0.0], "spline"), (0.45, [-6.0, 0.0, 0.0], "spline"), (1.05, [10.0, 0.0, 0.0], "spline"), (1.6, [8.0, 0.0, 0.0], "spline")]);
            k(&mut clip, "wing_base_l", "rot", &[(0.0, [10.0, -14.0, 46.0], "ease_in"), (0.45, [-18.0, 22.0, -48.0], "snap"), (0.95, [6.0, 6.0, -18.0], "smooth"), (1.6, [10.0, -14.0, 46.0], "smooth")]);
            k(&mut clip, "wing_mid_l", "rot", &[(0.0, [0.0, 0.0, 28.0], "smooth"), (0.58, [0.0, 0.0, -34.0], "snap"), (1.12, [0.0, 0.0, 42.0], "smooth"), (1.6, [0.0, 0.0, 28.0], "smooth")]);
            k(&mut clip, "wing_tip_l", "rot", &[(0.0, [0.0, 0.0, 22.0], "smooth"), (0.68, [0.0, 0.0, -38.0], "smooth"), (1.22, [0.0, 0.0, 48.0], "smooth"), (1.6, [0.0, 0.0, 22.0], "smooth")]);
            k(&mut clip, "wing_base_r", "rot", &[(0.0, [10.0, 14.0, -46.0], "ease_in"), (0.45, [-18.0, -22.0, 48.0], "snap"), (0.95, [6.0, -6.0, 18.0], "smooth"), (1.6, [10.0, 14.0, -46.0], "smooth")]);
            k(&mut clip, "wing_mid_r", "rot", &[(0.0, [0.0, 0.0, -28.0], "smooth"), (0.58, [0.0, 0.0, 34.0], "snap"), (1.12, [0.0, 0.0, -42.0], "smooth"), (1.6, [0.0, 0.0, -28.0], "smooth")]);
            k(&mut clip, "wing_tip_r", "rot", &[(0.0, [0.0, 0.0, -22.0], "smooth"), (0.68, [0.0, 0.0, 38.0], "smooth"), (1.22, [0.0, 0.0, -48.0], "smooth"), (1.6, [0.0, 0.0, -22.0], "smooth")]);
            k(&mut clip, "neck_1", "rot", &[(0.0, [12.0, 0.0, 0.0], "spline"), (0.45, [4.0, 0.0, 0.0], "spline"), (1.1, [16.0, 0.0, 0.0], "spline"), (1.6, [12.0, 0.0, 0.0], "spline")]);
            k(&mut clip, "head", "rot", &[(0.0, [8.0, 0.0, 0.0], "spline"), (0.5, [14.0, 0.0, 0.0], "spline"), (1.6, [8.0, 0.0, 0.0], "spline")]);
            k(&mut clip, "tail_1", "rot", &[(0.0, [-10.0, -12.0, 0.0], "spline"), (0.8, [12.0, 12.0, 0.0], "spline"), (1.6, [-10.0, -12.0, 0.0], "spline")]);
            k(&mut clip, "tail_2", "rot", &[(0.0, [10.0, -18.0, 0.0], "spline"), (0.8, [-14.0, 18.0, 0.0], "spline"), (1.6, [10.0, -18.0, 0.0], "spline")]);
            k(&mut clip, "tail_3", "rot", &[(0.0, [14.0, -22.0, 0.0], "spline"), (0.8, [-16.0, 22.0, 0.0], "spline"), (1.6, [14.0, -22.0, 0.0], "spline")]);
            clip.add_event(0.42, "play_sfx", "wing_beat");
        }
        "roar" | "breath" => {
            // Dramatic Boss Roar / Fire Breath: coil back -> explosive chest flare + wings wide + jaw open + cam shake!
            clip.duration = 2.4;
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.55, [0.0, -0.14, -0.18], "ease_in"), (0.88, [0.0, 0.16, 0.22], "snap"), (1.75, [0.0, 0.12, 0.16], "smooth"), (2.4, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "chest", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.55, [16.0, 0.0, 0.0], "ease_in"), (0.88, [-28.0, 0.0, 0.0], "snap"), (1.75, [-20.0, 0.0, 0.0], "smooth"), (2.4, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "neck_1", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.55, [24.0, 0.0, 0.0], "ease_in"), (0.90, [-32.0, -14.0, 0.0], "snap"), (1.45, [-26.0, 16.0, 0.0], "smooth"), (2.4, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "neck_2", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.55, [18.0, 0.0, 0.0], "ease_in"), (0.92, [-24.0, -18.0, 0.0], "snap"), (1.50, [-18.0, 18.0, 0.0], "smooth"), (2.4, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "jaw", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.55, [8.0, 0.0, 0.0], "ease_in"), (0.86, [52.0, 0.0, 0.0], "snap"), (1.72, [44.0, 0.0, 0.0], "smooth"), (2.4, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "wing_base_l", "rot", &[(0.0, [0.0, 0.0, 10.0], "smooth"), (0.55, [12.0, -28.0, -18.0], "ease_in"), (0.88, [-14.0, 18.0, 56.0], "snap"), (1.75, [-8.0, 10.0, 44.0], "smooth"), (2.4, [0.0, 0.0, 10.0], "smooth")]);
            k(&mut clip, "wing_base_r", "rot", &[(0.0, [0.0, 0.0, -10.0], "smooth"), (0.55, [12.0, 28.0, 18.0], "ease_in"), (0.88, [-14.0, -18.0, -56.0], "snap"), (1.75, [-8.0, -10.0, -44.0], "smooth"), (2.4, [0.0, 0.0, -10.0], "smooth")]);
            k(&mut clip, "tail_1", "rot", &[(0.0, [0.0, -10.0, 0.0], "spline"), (0.9, [16.0, 24.0, 0.0], "snap"), (1.6, [8.0, -22.0, 0.0], "spline"), (2.4, [0.0, -10.0, 0.0], "spline")]);
            clip.add_event(0.84, "cam_shake", "0.16,0.75");
            clip.add_event(0.86, "spawn_vfx", if p == "breath" { "dragon_breath" } else { "roar_wave" });
            clip.add_event(0.86, "mat_pulse", "p_glow,3.5,0.65");
            clip.add_hitstop(0.86, 0.07, 0.12);
        }
        "slash" | "attack" | "tail_whip" => {
            clip.duration = 1.6;
            k(&mut clip, "hips", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.42, [8.0, -42.0, 0.0], "ease_in"), (0.68, [12.0, 46.0, 0.0], "snap"), (1.6, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "neck_1", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.42, [-24.0, -24.0, 0.0], "ease_in"), (0.66, [34.0, 26.0, 0.0], "snap"), (1.6, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "jaw", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.45, [42.0, 0.0, 0.0], "ease_in"), (0.68, [4.0, 0.0, 0.0], "snap"), (1.6, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "tail_1", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.42, [0.0, -52.0, 0.0], "ease_in"), (0.68, [0.0, 68.0, 0.0], "snap"), (1.6, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "tail_2", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.46, [0.0, -48.0, 0.0], "ease_in"), (0.72, [0.0, 74.0, 0.0], "snap"), (1.6, [0.0, 0.0, 0.0], "smooth")]);
            clip.add_event(0.66, "cam_shake", "0.14,0.35");
            clip.add_event(0.66, "hitbox_on", "fangs_tail");
            clip.add_hitstop(0.66, 0.06, 0.05);
        }
        _ => {
            // Menacing Breathing Dragon Idle
            clip.duration = 2.8;
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "spline"), (1.4, [0.0, -0.04, 0.0], "spline"), (2.8, [0.0, 0.0, 0.0], "spline")]);
            k(&mut clip, "chest", "rot", &[(0.0, [3.0, 0.0, 0.0], "spline"), (1.4, [-5.0, 0.0, 0.0], "spline"), (2.8, [3.0, 0.0, 0.0], "spline")]);
            k(&mut clip, "neck_1", "rot", &[(0.0, [-4.0, -8.0, 0.0], "spline"), (1.4, [4.0, 8.0, 0.0], "spline"), (2.8, [-4.0, -8.0, 0.0], "spline")]);
            k(&mut clip, "head", "rot", &[(0.0, [4.0, -10.0, 0.0], "spline"), (1.4, [-3.0, 10.0, 0.0], "spline"), (2.8, [4.0, -10.0, 0.0], "spline")]);
            k(&mut clip, "jaw", "rot", &[(0.0, [4.0, 0.0, 0.0], "spline"), (1.4, [12.0, 0.0, 0.0], "spline"), (2.8, [4.0, 0.0, 0.0], "spline")]);
            k(&mut clip, "wing_base_l", "rot", &[(0.0, [0.0, -8.0, 12.0], "spline"), (1.4, [4.0, -2.0, 22.0], "spline"), (2.8, [0.0, -8.0, 12.0], "spline")]);
            k(&mut clip, "wing_base_r", "rot", &[(0.0, [0.0, 8.0, -12.0], "spline"), (1.4, [4.0, 2.0, -22.0], "spline"), (2.8, [0.0, 8.0, -12.0], "spline")]);
            k(&mut clip, "tail_1", "rot", &[(0.0, [6.0, -18.0, 0.0], "spline"), (1.4, [10.0, 18.0, 0.0], "spline"), (2.8, [6.0, -18.0, 0.0], "spline")]);
            k(&mut clip, "tail_2", "rot", &[(0.0, [8.0, -26.0, 0.0], "spline"), (1.4, [4.0, 26.0, 0.0], "spline"), (2.8, [8.0, -26.0, 0.0], "spline")]);
        }
    }
    clip
}

fn build_serpent_anim_preset(rig_id: &str, preset: &str, bone_names: &[String]) -> AnimClip {
    let p = preset.to_lowercase();
    let mut clip = AnimClip::new(&p, 1.8);
    let segs: Vec<&String> = bone_names.iter().filter(|n| n.starts_with("seg_")).collect();
    let is_strike = p == "strike" || p == "attack" || p == "slash";
    if is_strike {
        clip.duration = 1.2;
        for (i, bn) in segs.iter().enumerate() {
            let tgt = format!("{}:{}", rig_id, bn);
            let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
            let phase = (i as f32 / segs.len().max(1) as f32) * 0.14;
            clip.set_key(&tgt, "rot", 0.0, [0.0, sign * 18.0, 0.0], "smooth");
            clip.set_key(&tgt, "rot", 0.35 + phase * 0.5, [-18.0, sign * 36.0, 0.0], "ease_in");
            clip.set_key(&tgt, "rot", 0.56 + phase * 0.4, [24.0, -sign * 10.0, 0.0], "snap");
            clip.set_key(&tgt, "rot", 1.2, [0.0, sign * 18.0, 0.0], "smooth");
        }
        clip.add_event(0.56, "cam_shake", "0.12,0.3");
        clip.add_hitstop(0.56, 0.05, 0.06);
    } else {
        // Traveling S-wave slither
        let n = 8usize;
        for (bi, bn) in segs.iter().enumerate() {
            let tgt = format!("{}:{}", rig_id, bn);
            for s in 0..=n {
                let u = s as f32 / n as f32;
                let ang = u * std::f32::consts::TAU - bi as f32 * 0.85;
                let amp = 22.0 + bi as f32 * 3.0;
                clip.set_key(&tgt, "rot", u * clip.duration, [ang.cos() * 4.0, ang.sin() * amp, 0.0], "spline");
            }
        }
    }
    clip
}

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
            clip.add_event(0.60, "cam_shake", "0.10,0.28");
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
    if bone_names.iter().any(|n| n == "wing_base_l") {
        return build_dragon_anim_preset(rig_id, preset);
    }
    if bone_names.iter().any(|n| n == "seg_1") {
        return build_serpent_anim_preset(rig_id, preset, bone_names);
    }
    if bone_names.iter().any(|n| n == "front_upper_l") {
        return build_quadruped_anim_preset(rig_id, preset);
    }
    let map_bone = |logical: &str| -> Option<String> {
        resolve_semantic_bone(logical, bone_names).map(|mapped| format!("{}:{}", rig_id, mapped))
    };
    let p = preset.to_lowercase();
    let b = |name: &str| map_bone(name).unwrap_or_default();
    if let Some(mut ext) = super::game_presets::try_build_extended_preset(&p, &b) {
        ext.tracks.retain(|tr| !tr.target.is_empty());
        return ext;
    }
    let mut clip = AnimClip::new(&p, 2.0);

    match p.as_str() {
        "walk" | "stomp" => {
            let heavy = p == "stomp";
            clip.duration = if heavy { 1.44 } else { 1.12 };
            let d = clip.duration;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3])]| {
                for &(u, v) in pts { clip.set_key(&b(bone), prop, u * d, v, "spline"); }
            };
            let drop = if heavy { -0.08 } else { -0.042 };
            k(&mut clip, "hips", "pos", &[(0.0, [0.025, drop * 0.6, 0.0]), (0.125, [0.032, drop, 0.0]), (0.25, [0.018, 0.038, 0.0]), (0.375, [-0.010, 0.018, 0.0]), (0.5, [-0.025, drop * 0.6, 0.0]), (0.625, [-0.032, drop, 0.0]), (0.75, [-0.018, 0.038, 0.0]), (0.875, [0.010, 0.018, 0.0]), (1.0, [0.025, drop * 0.6, 0.0])]);
            k(&mut clip, "hips", "rot", &[(0.0, [2.0, 9.0, 3.5]), (0.25, [0.0, 2.0, 5.5]), (0.5, [2.0, -9.0, -3.5]), (0.75, [0.0, -2.0, -5.5]), (1.0, [2.0, 9.0, 3.5])]);
            k(&mut clip, "spine", "rot", &[(0.0, [4.0, -5.0, -2.5]), (0.25, [2.0, -1.0, -4.0]), (0.5, [4.0, 5.0, 2.5]), (0.75, [2.0, 1.0, 4.0]), (1.0, [4.0, -5.0, -2.5])]);
            k(&mut clip, "chest", "rot", &[(0.0, [3.0, -12.0, -2.0]), (0.25, [1.0, -3.0, -3.0]), (0.5, [3.0, 12.0, 2.0]), (0.75, [1.0, 3.0, 3.0]), (1.0, [3.0, -12.0, -2.0])]);
            k(&mut clip, "head", "rot", &[(0.0, [-3.0, 7.0, 1.5]), (0.25, [-1.0, 2.0, 2.0]), (0.5, [-3.0, -7.0, -1.5]), (0.75, [-1.0, -2.0, -2.0]), (1.0, [-3.0, 7.0, 1.5])]);
            k(&mut clip, "thigh_l", "rot", &[(0.0, [-30.0, 0.0, 1.5]), (0.25, [-4.0, 0.0, 0.0]), (0.5, [26.0, 0.0, -1.5]), (0.75, [-16.0, 0.0, 0.5]), (1.0, [-30.0, 0.0, 1.5])]);
            k(&mut clip, "shin_l", "rot", &[(0.0, [6.0, 0.0, 0.0]), (0.125, [16.0, 0.0, 0.0]), (0.25, [6.0, 0.0, 0.0]), (0.5, [18.0, 0.0, 0.0]), (0.68, [54.0, 0.0, 0.0]), (0.875, [22.0, 0.0, 0.0]), (1.0, [6.0, 0.0, 0.0])]);
            k(&mut clip, "foot_l", "rot", &[(0.0, [-14.0, 0.0, 0.0]), (0.125, [4.0, 0.0, 0.0]), (0.5, [24.0, 0.0, 0.0]), (0.75, [-6.0, 0.0, 0.0]), (1.0, [-14.0, 0.0, 0.0])]);
            k(&mut clip, "thigh_r", "rot", &[(0.0, [26.0, 0.0, 1.5]), (0.25, [-16.0, 0.0, -0.5]), (0.5, [-30.0, 0.0, -1.5]), (0.75, [-4.0, 0.0, 0.0]), (1.0, [26.0, 0.0, 1.5])]);
            k(&mut clip, "shin_r", "rot", &[(0.0, [18.0, 0.0, 0.0]), (0.18, [54.0, 0.0, 0.0]), (0.375, [22.0, 0.0, 0.0]), (0.5, [6.0, 0.0, 0.0]), (0.625, [16.0, 0.0, 0.0]), (0.75, [6.0, 0.0, 0.0]), (1.0, [18.0, 0.0, 0.0])]);
            k(&mut clip, "foot_r", "rot", &[(0.0, [24.0, 0.0, 0.0]), (0.25, [-6.0, 0.0, 0.0]), (0.5, [-14.0, 0.0, 0.0]), (0.625, [4.0, 0.0, 0.0]), (1.0, [24.0, 0.0, 0.0])]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [24.0, 0.0, -10.0]), (0.25, [2.0, 0.0, -13.0]), (0.5, [-26.0, 0.0, -8.0]), (0.75, [4.0, 0.0, -12.0]), (1.0, [24.0, 0.0, -10.0])]);
            k(&mut clip, "lower_arm_l", "rot", &[(0.0, [-14.0, 0.0, 0.0]), (0.125, [-10.0, 0.0, 0.0]), (0.5, [-36.0, 0.0, 0.0]), (0.625, [-42.0, 0.0, 0.0]), (1.0, [-14.0, 0.0, 0.0])]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-26.0, 0.0, 8.0]), (0.25, [4.0, 0.0, 12.0]), (0.5, [24.0, 0.0, 10.0]), (0.75, [2.0, 0.0, 13.0]), (1.0, [-26.0, 0.0, 8.0])]);
            k(&mut clip, "lower_arm_r", "rot", &[(0.0, [-36.0, 0.0, 0.0]), (0.125, [-42.0, 0.0, 0.0]), (0.5, [-14.0, 0.0, 0.0]), (0.625, [-10.0, 0.0, 0.0]), (1.0, [-36.0, 0.0, 0.0])]);
            clip.add_event(0.06, "footstep", "left");
            clip.add_event(d * 0.5 + 0.06, "footstep", "right");
            if heavy {
                clip.add_event(0.08, "cam_shake", "0.09,0.22");
                clip.add_event(d * 0.5 + 0.08, "cam_shake", "0.09,0.22");
            }
        }
        "run" => {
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
        "slash" | "attack" | "cleave" => {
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
            clip.add_event(0.54, "cam_shake", "0.12,0.30");
            clip.add_event(0.76, "hitbox_off", "sword_blade");
            if p == "cleave" {
                clip.add_hitstop(0.54, 0.06, 0.05);
            }
        }
        "combo" => {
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
            k(&mut clip, "head", "rot", &[(0.0, [-4.0, 20.0, 0.0], "smooth"), (0.42, [-8.0, -34.0, 0.0], "snap"), (1.00, [-6.0, 36.0, 0.0], "snap"), (1.46, [-16.0, 0.0, 0.0], "ease_out"), (1.78, [14.0, -12.0, 0.0], "snap"), (2.4, [-4.0, 20.0, 0.0], "smooth")]);
            k(&mut clip, "thigh_l", "rot", &[(0.0, [-14.0, 0.0, 0.0], "smooth"), (0.42, [-38.0, 0.0, -6.0], "snap"), (1.00, [26.0, 0.0, 0.0], "snap"), (1.46, [-42.0, 0.0, 0.0], "ease_out"), (1.78, [-46.0, 0.0, -8.0], "snap"), (2.4, [-14.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "thigh_r", "rot", &[(0.0, [14.0, 0.0, 0.0], "smooth"), (0.42, [28.0, 0.0, 6.0], "snap"), (1.00, [-36.0, 0.0, 0.0], "snap"), (1.46, [18.0, 0.0, 0.0], "ease_out"), (1.78, [34.0, 0.0, 8.0], "snap"), (2.4, [14.0, 0.0, 0.0], "smooth")]);
            clip.add_event(0.36, "spawn_vfx", "slash_1");
            clip.add_event(0.94, "spawn_vfx", "slash_2");
            clip.add_event(1.72, "spawn_vfx", "impact_finisher");
            clip.add_event(1.74, "cam_shake", "0.18,0.40");
            clip.add_hitstop(1.74, 0.08, 0.04);
        }
        "cast" | "cast_spell" => {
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
            clip.add_event(1.28, "mat_pulse", "p_glow,3.0,0.45");
            clip.add_event(1.28, "cam_shake", "0.14,0.35");
        }
        "jump" | "leap" => {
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
            clip.add_event(1.08, "cam_shake", "0.10,0.22");
        }
        "dance" | "emote" => {
            clip.duration = 1.6;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3])]| {
                for &(t, v) in pts { clip.set_key(&b(bone), prop, t, v, "spline"); }
            };
            // Grounded groove: planted foot stays flush on floor (y >= 0), alternating leg step/kick, hop on beat 4
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, 0.0, 0.0]), (0.2, [0.04, 0.02, 0.0]), (0.4, [0.02, 0.06, 0.0]), (0.6, [-0.04, 0.02, 0.0]), (0.8, [-0.02, 0.06, 0.0]), (1.0, [0.04, 0.02, 0.0]), (1.2, [0.0, 0.22, 0.0]), (1.4, [-0.03, 0.02, 0.0]), (1.6, [0.0, 0.0, 0.0])]);
            k(&mut clip, "hips", "rot", &[(0.0, [0.0, -12.0, -5.0]), (0.4, [3.0, 12.0, 6.0]), (0.8, [0.0, -12.0, -6.0]), (1.2, [-6.0, 16.0, 6.0]), (1.6, [0.0, -12.0, -5.0])]);
            k(&mut clip, "head", "rot", &[(0.0, [-6.0, 12.0, 10.0]), (0.4, [8.0, -12.0, -10.0]), (0.8, [-6.0, 12.0, 10.0]), (1.2, [-12.0, -14.0, -8.0]), (1.6, [-6.0, 12.0, 10.0])]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [-135.0, 0.0, -32.0]), (0.4, [-32.0, 0.0, -18.0]), (0.8, [-142.0, 0.0, -38.0]), (1.2, [-158.0, 0.0, -24.0]), (1.6, [-135.0, 0.0, -32.0])]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-32.0, 0.0, 18.0]), (0.4, [-138.0, 0.0, 34.0]), (0.8, [-32.0, 0.0, 18.0]), (1.2, [-158.0, 0.0, 24.0]), (1.6, [-32.0, 0.0, 18.0])]);
            k(&mut clip, "thigh_l", "rot", &[(0.0, [-26.0, 0.0, 8.0]), (0.4, [4.0, 0.0, 3.0]), (0.8, [-30.0, 0.0, 10.0]), (1.2, [-22.0, 0.0, 12.0]), (1.6, [-26.0, 0.0, 8.0])]);
            k(&mut clip, "thigh_r", "rot", &[(0.0, [4.0, 0.0, -3.0]), (0.4, [-28.0, 0.0, -10.0]), (0.8, [4.0, 0.0, -3.0]), (1.2, [-22.0, 0.0, -12.0]), (1.6, [4.0, 0.0, -3.0])]);
            clip.add_event(0.2, "beat", "1");
            clip.add_event(0.6, "beat", "2");
            clip.add_event(1.0, "beat", "3");
            clip.add_event(1.2, "beat", "jump");
        }
        "blade_idle" | "katana_idle" => {
            clip.duration = 2.0;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3])]| {
                for &(t, v) in pts { clip.set_key(&b(bone), prop, t, v, "spline"); }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, -0.04, 0.0]), (1.0, [0.0, -0.07, 0.0]), (2.0, [0.0, -0.04, 0.0])]);
            k(&mut clip, "hips", "rot", &[(0.0, [4.0, -24.0, 0.0]), (1.0, [6.0, -20.0, 0.0]), (2.0, [4.0, -24.0, 0.0])]);
            k(&mut clip, "chest", "rot", &[(0.0, [6.0, -14.0, 0.0]), (1.0, [2.0, -10.0, 0.0]), (2.0, [6.0, -14.0, 0.0])]);
            k(&mut clip, "head", "rot", &[(0.0, [-4.0, 32.0, 0.0]), (1.0, [-2.0, 28.0, 0.0]), (2.0, [-4.0, 32.0, 0.0])]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-42.0, 18.0, 18.0]), (1.0, [-46.0, 20.0, 20.0]), (2.0, [-42.0, 18.0, 18.0])]);
            k(&mut clip, "lower_arm_r", "rot", &[(0.0, [-52.0, 0.0, 0.0]), (1.0, [-56.0, 0.0, 0.0]), (2.0, [-52.0, 0.0, 0.0])]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [-28.0, -24.0, -22.0]), (1.0, [-32.0, -26.0, -24.0]), (2.0, [-28.0, -24.0, -22.0])]);
            k(&mut clip, "thigh_l", "rot", &[(0.0, [-18.0, 0.0, -8.0]), (1.0, [-22.0, 0.0, -8.0]), (2.0, [-18.0, 0.0, -8.0])]);
            k(&mut clip, "thigh_r", "rot", &[(0.0, [16.0, 0.0, 8.0]), (1.0, [18.0, 0.0, 8.0]), (2.0, [16.0, 0.0, 8.0])]);
        }
        "blade_run" | "katana_run" => {
            clip.duration = 0.72;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3])]| {
                for &(t, v) in pts { clip.set_key(&b(bone), prop, t, v, "spline"); }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, -0.10, 0.0]), (0.18, [0.0, 0.02, 0.0]), (0.36, [0.0, -0.10, 0.0]), (0.54, [0.0, 0.02, 0.0]), (0.72, [0.0, -0.10, 0.0])]);
            k(&mut clip, "hips", "rot", &[(0.0, [22.0, -14.0, 0.0]), (0.36, [22.0, 14.0, 0.0]), (0.72, [22.0, -14.0, 0.0])]);
            k(&mut clip, "chest", "rot", &[(0.0, [18.0, 12.0, 0.0]), (0.36, [18.0, -12.0, 0.0]), (0.72, [18.0, 12.0, 0.0])]);
            k(&mut clip, "head", "rot", &[(0.0, [-26.0, 0.0, 0.0]), (0.72, [-26.0, 0.0, 0.0])]);
            // Trailing blade held low & swept back during anime sprint
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [48.0, 10.0, 22.0]), (0.36, [54.0, 12.0, 26.0]), (0.72, [48.0, 10.0, 22.0])]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [-42.0, 0.0, -18.0]), (0.36, [34.0, 0.0, -18.0]), (0.72, [-42.0, 0.0, -18.0])]);
            k(&mut clip, "thigh_l", "rot", &[(0.0, [-52.0, 0.0, -4.0]), (0.36, [44.0, 0.0, -4.0]), (0.72, [-52.0, 0.0, -4.0])]);
            k(&mut clip, "thigh_r", "rot", &[(0.0, [44.0, 0.0, 4.0]), (0.36, [-52.0, 0.0, 4.0]), (0.72, [44.0, 0.0, 4.0])]);
            clip.add_event(0.0, "footstep", "left");
            clip.add_event(0.36, "footstep", "right");
        }
        "blade_combo" | "katana_m1_4hit" => {
            clip.duration = 2.0;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3], &str)]| {
                for &(t, v, e) in pts { clip.set_key(&b(bone), prop, t, v, e); }
            };
            k(&mut clip, "hips", "rot", &[
                (0.0, [6.0, -35.0, 0.0], "smooth"), (0.30, [12.0, 45.0, 0.0], "snap"),
                (0.75, [10.0, -52.0, 0.0], "snap"), (1.20, [14.0, 58.0, 0.0], "snap"),
                (1.65, [22.0, 72.0, 8.0], "snap"), (2.0, [6.0, -35.0, 0.0], "smooth"),
            ]);
            k(&mut clip, "upper_arm_r", "rot", &[
                (0.0, [-120.0, -40.0, 35.0], "ease_in"), (0.28, [35.0, 68.0, -30.0], "snap"),
                (0.55, [28.0, -55.0, 40.0], "ease_in"), (0.75, [-115.0, 48.0, -24.0], "snap"),
                (1.00, [-145.0, -20.0, 28.0], "ease_in"), (1.20, [42.0, 52.0, -18.0], "snap"),
                (1.45, [-155.0, -50.0, 42.0], "ease_in"), (1.66, [55.0, 82.0, -38.0], "snap"),
                (2.0, [-42.0, 18.0, 18.0], "smooth"),
            ]);
            k(&mut clip, "upper_arm_l", "rot", &[
                (0.0, [-40.0, 20.0, -25.0], "smooth"), (0.75, [30.0, -20.0, -35.0], "snap"),
                (1.66, [45.0, -35.0, -42.0], "snap"), (2.0, [-28.0, -24.0, -22.0], "smooth"),
            ]);
            for (t0, t1) in [(0.20, 0.34), (0.66, 0.80), (1.12, 1.26), (1.58, 1.74)] {
                clip.add_event(t0, "trail_on", "WeaponTip");
                clip.add_event(t0 + 0.04, "hit_start", "m1");
                clip.add_event(t1 - 0.02, "hit_end", "m1");
                clip.add_event(t1, "trail_off", "WeaponTip");
            }
            clip.add_event(1.66, "impact_frame", "#ffffff 0.055");
            clip.add_hitstop(1.66, 0.06, 0.04);
        }
        "parry_guard" | "guard" => {
            clip.duration = 0.8;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3], &str)]| {
                for &(t, v, e) in pts { clip.set_key(&b(bone), prop, t, v, e); }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.14, [0.0, -0.10, -0.06], "snap"), (0.8, [0.0, -0.08, -0.04], "smooth")]);
            k(&mut clip, "chest", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.14, [12.0, -32.0, 0.0], "snap"), (0.8, [10.0, -28.0, 0.0], "smooth")]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-40.0, 10.0, 18.0], "smooth"), (0.14, [-92.0, 48.0, -22.0], "snap"), (0.8, [-88.0, 44.0, -20.0], "smooth")]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [-30.0, -10.0, -18.0], "smooth"), (0.14, [-78.0, -38.0, 18.0], "snap"), (0.8, [-74.0, -34.0, 16.0], "smooth")]);
            clip.add_event(0.14, "play_sfx", "parry_clang");
        }
        "dash_step" | "shunpo_dash" => {
            clip.duration = 0.55;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3], &str)]| {
                for &(t, v, e) in pts { clip.set_key(&b(bone), prop, t, v, e); }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, -0.16, 0.0], "ease_in"), (0.18, [0.0, 0.04, 1.4], "snap"), (0.42, [0.0, -0.08, 2.2], "ease_out"), (0.55, [0.0, 0.0, 2.2], "smooth")]);
            k(&mut clip, "hips", "rot", &[(0.0, [34.0, 0.0, 0.0], "ease_in"), (0.20, [42.0, 12.0, 0.0], "snap"), (0.55, [8.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [62.0, 0.0, 28.0], "snap"), (0.55, [-24.0, 0.0, 16.0], "smooth")]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [58.0, 0.0, -28.0], "snap"), (0.55, [-20.0, 0.0, -16.0], "smooth")]);
            clip.add_event(0.08, "play_sfx", "dash_whoosh");
        }
        "meditate" => {
            clip.duration = 2.4;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3])]| {
                for &(t, v) in pts { clip.set_key(&b(bone), prop, t, v, "spline"); }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, -0.45, 0.0]), (1.2, [0.0, -0.42, 0.0]), (2.4, [0.0, -0.45, 0.0])]);
            k(&mut clip, "chest", "rot", &[(0.0, [-2.0, 0.0, 0.0]), (1.2, [-6.0, 0.0, 0.0]), (2.4, [-2.0, 0.0, 0.0])]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [-24.0, -24.0, -18.0]), (2.4, [-24.0, -24.0, -18.0])]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-24.0, 24.0, 18.0]), (2.4, [-24.0, 24.0, 18.0])]);
            k(&mut clip, "thigh_l", "rot", &[(0.0, [-78.0, -38.0, -32.0]), (2.4, [-78.0, -38.0, -32.0])]);
            k(&mut clip, "thigh_r", "rot", &[(0.0, [-78.0, 38.0, 32.0]), (2.4, [-78.0, 38.0, 32.0])]);
        }
        "power_release" | "release_awaken" => {
            clip.duration = 1.8;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3], &str)]| {
                for &(t, v, e) in pts { clip.set_key(&b(bone), prop, t, v, e); }
            };
            k(&mut clip, "hips", "pos", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.55, [0.0, -0.18, 0.0], "ease_in"), (0.85, [0.0, 0.12, 0.0], "snap"), (1.8, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "chest", "rot", &[(0.0, [4.0, 0.0, 0.0], "smooth"), (0.55, [28.0, 0.0, 0.0], "ease_in"), (0.85, [-26.0, 0.0, 0.0], "snap"), (1.8, [-6.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "head", "rot", &[(0.0, [0.0, 0.0, 0.0], "smooth"), (0.55, [24.0, 0.0, 0.0], "ease_in"), (0.85, [-34.0, 0.0, 0.0], "snap"), (1.8, [-4.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [-20.0, 0.0, -14.0], "smooth"), (0.55, [-58.0, -34.0, 22.0], "ease_in"), (0.85, [-118.0, 26.0, -58.0], "snap"), (1.8, [-32.0, 0.0, -24.0], "smooth")]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-20.0, 0.0, 14.0], "smooth"), (0.55, [-58.0, 34.0, -22.0], "ease_in"), (0.85, [-118.0, -26.0, 58.0], "snap"), (1.8, [-32.0, 0.0, 24.0], "smooth")]);
            clip.add_event(0.20, "charge", "aura");
            clip.add_event(0.85, "impact_frame", "#ffffff 0.065");
            clip.add_event(0.85, "play_sfx", "release_boom");
            clip.add_hitstop(0.85, 0.07, 0.04);
        }
        "claw_swipe" | "hollow_claw" => {
            clip.duration = 1.0;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3], &str)]| {
                for &(t, v, e) in pts { clip.set_key(&b(bone), prop, t, v, e); }
            };
            k(&mut clip, "chest", "rot", &[(0.0, [14.0, -38.0, 0.0], "ease_in"), (0.42, [24.0, 54.0, 12.0], "snap"), (1.0, [14.0, -38.0, 0.0], "smooth")]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-135.0, -45.0, 40.0], "ease_in"), (0.42, [48.0, 74.0, -36.0], "snap"), (1.0, [-135.0, -45.0, 40.0], "smooth")]);
            clip.add_event(0.32, "hit_start", "claw");
            clip.add_event(0.50, "hit_end", "claw");
        }
        "boss_roar" => {
            clip.duration = 1.6;
            let k = |clip: &mut AnimClip, bone: &str, prop: &str, pts: &[(f32, [f32; 3], &str)]| {
                for &(t, v, e) in pts { clip.set_key(&b(bone), prop, t, v, e); }
            };
            k(&mut clip, "chest", "rot", &[(0.0, [16.0, 0.0, 0.0], "ease_in"), (0.45, [-28.0, 0.0, 0.0], "snap"), (1.15, [-22.0, 0.0, 0.0], "smooth"), (1.6, [6.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "head", "rot", &[(0.0, [12.0, 0.0, 0.0], "ease_in"), (0.45, [-38.0, 0.0, 0.0], "snap"), (1.6, [0.0, 0.0, 0.0], "smooth")]);
            k(&mut clip, "upper_arm_l", "rot", &[(0.0, [-30.0, 0.0, -18.0], "ease_in"), (0.45, [-138.0, 0.0, -52.0], "snap"), (1.6, [-20.0, 0.0, -16.0], "smooth")]);
            k(&mut clip, "upper_arm_r", "rot", &[(0.0, [-30.0, 0.0, 18.0], "ease_in"), (0.45, [-138.0, 0.0, 52.0], "snap"), (1.6, [-20.0, 0.0, 16.0], "smooth")]);
            clip.add_event(0.45, "cam_shake", "0.22,0.55");
            clip.add_event(0.45, "play_sfx", "monster_screech");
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
    clip.tracks.retain(|tr| !tr.target.is_empty());
    clip
}

/// Apply a high-level named semantic pose to `clip` at time `t` (works across humanoid/r15/mixamo/quadruped/dragon/mech!).
/// Poses: `ready`, `guard`, `crouch`, `coil`, `strike`, `follow_through`, `roar`, `victory`, `hover`, `dive`, `tpose`.
pub fn apply_semantic_pose_key(
    clip: &mut AnimClip,
    rig_id: &str,
    bone_names: &[String],
    pose_name: &str,
    time: f32,
    ease: &str,
) -> Result<usize, String> {
    let entries: &[(&str, &str, [f32; 3])] = match pose_name.to_lowercase().as_str() {
        "tpose" | "neutral" | "reset" => &[
            ("hips", "pos", [0.0, 0.0, 0.0]), ("hips", "rot", [0.0, 0.0, 0.0]),
            ("spine", "rot", [0.0, 0.0, 0.0]), ("chest", "rot", [0.0, 0.0, 0.0]),
            ("head", "rot", [0.0, 0.0, 0.0]), ("jaw", "rot", [0.0, 0.0, 0.0]),
            ("upper_arm_l", "rot", [0.0, 0.0, 0.0]), ("lower_arm_l", "rot", [0.0, 0.0, 0.0]),
            ("upper_arm_r", "rot", [0.0, 0.0, 0.0]), ("lower_arm_r", "rot", [0.0, 0.0, 0.0]),
            ("thigh_l", "rot", [0.0, 0.0, 0.0]), ("shin_l", "rot", [0.0, 0.0, 0.0]),
            ("thigh_r", "rot", [0.0, 0.0, 0.0]), ("shin_r", "rot", [0.0, 0.0, 0.0]),
            ("wing_base_l", "rot", [0.0, 0.0, 0.0]), ("wing_base_r", "rot", [0.0, 0.0, 0.0]),
        ],
        "ready" | "combat" => &[
            ("hips", "pos", [0.0, -0.06, 0.0]), ("hips", "rot", [4.0, -18.0, 0.0]),
            ("chest", "rot", [6.0, -10.0, 0.0]), ("head", "rot", [-4.0, 24.0, 0.0]),
            ("upper_arm_r", "rot", [-34.0, 14.0, 22.0]), ("lower_arm_r", "rot", [-54.0, 0.0, 0.0]),
            ("upper_arm_l", "rot", [-24.0, -12.0, -18.0]), ("lower_arm_l", "rot", [-42.0, 0.0, 0.0]),
            ("thigh_l", "rot", [-18.0, 0.0, -4.0]), ("shin_l", "rot", [26.0, 0.0, 0.0]),
            ("thigh_r", "rot", [12.0, 0.0, 4.0]), ("shin_r", "rot", [20.0, 0.0, 0.0]),
            ("wing_base_l", "rot", [0.0, -10.0, 22.0]), ("wing_base_r", "rot", [0.0, 10.0, -22.0]),
        ],
        "guard" | "block" => &[
            ("hips", "pos", [0.0, -0.10, -0.06]), ("hips", "rot", [8.0, -26.0, 0.0]),
            ("chest", "rot", [10.0, -18.0, 0.0]), ("head", "rot", [-6.0, 34.0, 0.0]),
            ("upper_arm_l", "rot", [-78.0, 38.0, -18.0]), ("lower_arm_l", "rot", [-86.0, 0.0, 0.0]),
            ("upper_arm_r", "rot", [-48.0, -24.0, 30.0]), ("lower_arm_r", "rot", [-64.0, 0.0, 0.0]),
            ("thigh_l", "rot", [-28.0, 0.0, -6.0]), ("shin_l", "rot", [42.0, 0.0, 0.0]),
            ("thigh_r", "rot", [16.0, 0.0, 6.0]), ("shin_r", "rot", [32.0, 0.0, 0.0]),
        ],
        "crouch" | "coil" | "anticipate" => &[
            ("hips", "pos", [0.0, -0.22, -0.12]), ("hips", "rot", [14.0, -52.0, -5.0]),
            ("spine", "rot", [10.0, -22.0, -8.0]), ("chest", "rot", [-10.0, -36.0, -10.0]),
            ("head", "rot", [6.0, 52.0, 6.0]), ("jaw", "rot", [18.0, 0.0, 0.0]),
            ("upper_arm_r", "rot", [-138.0, -38.0, 46.0]), ("lower_arm_r", "rot", [-82.0, 0.0, 0.0]),
            ("upper_arm_l", "rot", [-52.0, 24.0, -24.0]), ("lower_arm_l", "rot", [-68.0, 0.0, 0.0]),
            ("thigh_l", "rot", [-46.0, 0.0, -6.0]), ("shin_l", "rot", [74.0, 0.0, 0.0]),
            ("thigh_r", "rot", [-42.0, 0.0, 6.0]), ("shin_r", "rot", [68.0, 0.0, 0.0]),
            ("wing_base_l", "rot", [14.0, -26.0, -24.0]), ("wing_base_r", "rot", [14.0, 26.0, 24.0]),
        ],
        "strike" | "impact" => &[
            ("hips", "pos", [0.06, -0.12, 0.26]), ("hips", "rot", [16.0, 52.0, 8.0]),
            ("spine", "rot", [18.0, 32.0, 10.0]), ("chest", "rot", [22.0, 56.0, 14.0]),
            ("head", "rot", [-12.0, -44.0, -8.0]), ("jaw", "rot", [46.0, 0.0, 0.0]),
            ("upper_arm_r", "rot", [48.0, 72.0, -44.0]), ("lower_arm_r", "rot", [-8.0, 0.0, 0.0]),
            ("upper_arm_l", "rot", [42.0, -30.0, -52.0]), ("lower_arm_l", "rot", [-22.0, 0.0, 0.0]),
            ("thigh_l", "rot", [-50.0, 0.0, -8.0]), ("shin_l", "rot", [54.0, 0.0, 0.0]),
            ("thigh_r", "rot", [36.0, 0.0, 10.0]), ("shin_r", "rot", [22.0, 0.0, 0.0]),
            ("wing_base_l", "rot", [-18.0, 24.0, 54.0]), ("wing_base_r", "rot", [-18.0, -24.0, -54.0]),
        ],
        "follow_through" | "overshoot" => &[
            ("hips", "pos", [0.04, -0.07, 0.16]), ("hips", "rot", [10.0, 42.0, 4.0]),
            ("chest", "rot", [14.0, 44.0, 8.0]), ("upper_arm_r", "rot", [32.0, 56.0, -26.0]),
            ("lower_arm_r", "rot", [-26.0, 0.0, 0.0]),
            ("wing_base_l", "rot", [-10.0, 12.0, 38.0]), ("wing_base_r", "rot", [-10.0, -12.0, -38.0]),
        ],
        "roar" | "victory" => &[
            ("hips", "pos", [0.0, 0.08, 0.0]), ("chest", "rot", [-22.0, 0.0, 0.0]),
            ("neck", "rot", [-24.0, 0.0, 0.0]), ("head", "rot", [-26.0, 0.0, 0.0]),
            ("jaw", "rot", [52.0, 0.0, 0.0]),
            ("upper_arm_l", "rot", [-145.0, -18.0, -34.0]), ("lower_arm_l", "rot", [-24.0, 0.0, 0.0]),
            ("upper_arm_r", "rot", [-145.0, 18.0, 34.0]), ("lower_arm_r", "rot", [-24.0, 0.0, 0.0]),
            ("wing_base_l", "rot", [-16.0, 20.0, 58.0]), ("wing_base_r", "rot", [-16.0, -20.0, -58.0]),
        ],
        "hover" | "dive" => {
            let dive = pose_name.eq_ignore_ascii_case("dive");
            if dive {
                &[
                    ("hips", "pos", [0.0, 0.35, 0.25]), ("hips", "rot", [34.0, 0.0, 0.0]),
                    ("chest", "rot", [16.0, 0.0, 0.0]), ("head", "rot", [-28.0, 0.0, 0.0]),
                    ("wing_base_l", "rot", [24.0, -44.0, -20.0]), ("wing_base_r", "rot", [24.0, 44.0, 20.0]),
                    ("upper_arm_l", "rot", [42.0, 0.0, -32.0]), ("upper_arm_r", "rot", [42.0, 0.0, 32.0]),
                ]
            } else {
                &[
                    ("hips", "pos", [0.0, 0.45, 0.0]), ("hips", "rot", [-10.0, 0.0, 0.0]),
                    ("chest", "rot", [-6.0, 0.0, 0.0]),
                    ("wing_base_l", "rot", [-12.0, 14.0, 42.0]), ("wing_base_r", "rot", [-12.0, -14.0, -42.0]),
                    ("thigh_l", "rot", [-16.0, 0.0, -8.0]), ("shin_l", "rot", [34.0, 0.0, 0.0]),
                    ("thigh_r", "rot", [10.0, 0.0, 8.0]), ("shin_r", "rot", [20.0, 0.0, 0.0]),
                ]
            }
        }
        other => return Err(format!("unknown semantic pose '{}' (use ready|guard|crouch|coil|strike|follow_through|roar|victory|hover|dive|tpose)", other)),
    };

    let mut applied = 0usize;
    for &(logical, prop, val) in entries {
        if let Some(real_bone) = resolve_semantic_bone(logical, bone_names) {
            let tgt = format!("{}:{}", rig_id, real_bone);
            clip.set_key(&tgt, prop, time, val, ease);
            applied += 1;
        }
    }
    Ok(applied)
}

/// High-level choreography generator (`act <rig> <action> [dur=1.6] [hitstop=0.06]`)
pub fn build_choreo_action(
    rig_id: &str,
    action: &str,
    bone_names: &[String],
    dur_override: Option<f32>,
    hitstop_dur: Option<f32>,
) -> AnimClip {
    let act = action.to_lowercase();
    let mut clip = match act.as_str() {
        "patrol" => {
            let w = build_rig_anim_preset_for(rig_id, "walk", bone_names);
            let i = build_rig_anim_preset_for(rig_id, "idle", bone_names);
            super::sequence_clips("patrol", &[&w, &i], 0.25)
        }
        "duel" | "finisher" => {
            let mut c = AnimClip::new(&act, 1.8);
            let _ = apply_semantic_pose_key(&mut c, rig_id, bone_names, "ready", 0.0, "smooth");
            let _ = apply_semantic_pose_key(&mut c, rig_id, bone_names, "coil", 0.42, "ease_in");
            let _ = apply_semantic_pose_key(&mut c, rig_id, bone_names, "strike", 0.66, "snap");
            let _ = apply_semantic_pose_key(&mut c, rig_id, bone_names, "follow_through", 1.05, "overshoot");
            let _ = apply_semantic_pose_key(&mut c, rig_id, bone_names, "ready", 1.8, "smooth");
            c.add_event(0.64, "spawn_vfx", "slash_fx");
            c.add_event(0.66, "cam_shake", "0.16,0.38");
            c.add_event(0.66, "mat_pulse", "p_glow,3.2,0.40");
            c.add_hitstop(0.66, hitstop_dur.unwrap_or(0.07), 0.04);
            c
        }
        _ => build_rig_anim_preset_for(rig_id, &act, bone_names),
    };
    if let Some(d) = dur_override {
        let target_d = d.clamp(0.2, 30.0);
        let scale = target_d / clip.duration.max(0.1);
        for tr in &mut clip.tracks {
            for k in &mut tr.keys { k.time *= scale; }
        }
        for ev in &mut clip.events { ev.time *= scale; }
        for hs in &mut clip.hitstops { hs.time *= scale; }
        clip.duration = target_d;
    }
    if let Some(hd) = hitstop_dur {
        if clip.hitstops.is_empty() && hd > 0.005 {
            clip.add_hitstop(clip.duration * 0.42, hd, 0.05);
        }
    }
    clip.name = act;
    clip
}
