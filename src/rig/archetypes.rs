// Standard & Creature Rig Archetypes: humanoid, r15, mixamo, quadruped, dragon/winged, serpent, mech

use std::collections::HashMap;
use super::{BoneDef, RigDef};

fn make_bone(name: &str, parent: Option<&str>, head: [f32; 3], tail: [f32; 3]) -> BoneDef {
    BoneDef {
        name: name.to_string(),
        parent: parent.map(|s| s.to_string()),
        head,
        tail,
        rot: [0.0; 3],
        pos_offset: [0.0; 3],
        scale: [1.0, 1.0, 1.0],
    }
}

fn new_rig(id: &str, origin: [f32; 3], bones: Vec<BoneDef>, smooth_power: f32) -> RigDef {
    RigDef {
        id: id.to_string(),
        origin,
        bones,
        bindings: Vec::new(),
        smooth_power,
        skin_mode: "dqs".into(),
        ik_chains: Vec::new(),
        springs: Vec::new(),
        look_ats: Vec::new(),
        weight_overrides: HashMap::new(),
    }
}

impl RigDef {
    pub fn empty(id: &str, origin: [f32; 3]) -> Self {
        new_rig(id, origin, Vec::new(), 2.8)
    }

    // Standard 19-bone game humanoid rig (scaled cleanly to target `height`, feet at origin.y)
    pub fn humanoid(id: &str, height: f32, origin: [f32; 3]) -> Self {
        let s = (height / 1.8).max(0.2);
        let p = |x: f32, y: f32, z: f32| [origin[0] + x * s, origin[1] + y * s, origin[2] + z * s];
        let bones = vec![
            make_bone("hips", None, p(0.0, 0.94, 0.0), p(0.0, 1.06, 0.0)),
            make_bone("spine", Some("hips"), p(0.0, 1.06, 0.0), p(0.0, 1.24, 0.0)),
            make_bone("chest", Some("spine"), p(0.0, 1.24, 0.0), p(0.0, 1.44, 0.0)),
            make_bone("neck", Some("chest"), p(0.0, 1.44, 0.0), p(0.0, 1.54, 0.0)),
            make_bone("head", Some("neck"), p(0.0, 1.54, 0.0), p(0.0, 1.78, 0.0)),
            make_bone("shoulder_l", Some("chest"), p(0.06, 1.41, 0.0), p(0.20, 1.40, 0.0)),
            make_bone("upper_arm_l", Some("shoulder_l"), p(0.20, 1.40, 0.0), p(0.42, 1.18, 0.0)),
            make_bone("lower_arm_l", Some("upper_arm_l"), p(0.42, 1.18, 0.0), p(0.56, 0.96, 0.04)),
            make_bone("hand_l", Some("lower_arm_l"), p(0.56, 0.96, 0.04), p(0.64, 0.86, 0.06)),
            make_bone("shoulder_r", Some("chest"), p(-0.06, 1.41, 0.0), p(-0.20, 1.40, 0.0)),
            make_bone("upper_arm_r", Some("shoulder_r"), p(-0.20, 1.40, 0.0), p(-0.42, 1.18, 0.0)),
            make_bone("lower_arm_r", Some("upper_arm_r"), p(-0.42, 1.18, 0.0), p(-0.56, 0.96, 0.04)),
            make_bone("hand_r", Some("lower_arm_r"), p(-0.56, 0.96, 0.04), p(-0.64, 0.86, 0.06)),
            make_bone("thigh_l", Some("hips"), p(0.11, 0.92, 0.0), p(0.12, 0.49, 0.02)),
            make_bone("shin_l", Some("thigh_l"), p(0.12, 0.49, 0.02), p(0.12, 0.08, -0.02)),
            make_bone("foot_l", Some("shin_l"), p(0.12, 0.08, -0.02), p(0.12, 0.02, 0.16)),
            make_bone("thigh_r", Some("hips"), p(-0.11, 0.92, 0.0), p(-0.12, 0.49, 0.02)),
            make_bone("shin_r", Some("thigh_r"), p(-0.12, 0.49, 0.02), p(-0.12, 0.08, -0.02)),
            make_bone("foot_r", Some("shin_r"), p(-0.12, 0.08, -0.02), p(-0.12, 0.02, 0.16)),
        ];
        new_rig(id, origin, bones, 2.8)
    }

    // Exact Roblox R6 Avatar Skeleton (HumanoidRootPart -> Torso + 5 limbs, 1:1 5-stud Roblox R6 ratios)
    pub fn r6(id: &str, height: f32, origin: [f32; 3]) -> Self {
        let s = (height / 1.8).max(0.2);
        let p = |x: f32, y: f32, z: f32| [origin[0] + x * s, origin[1] + y * s, origin[2] + z * s];
        let bones = vec![
            make_bone("HumanoidRootPart", None, p(0.0, 1.08, 0.0), p(0.0, 1.14, 0.0)),
            make_bone("Torso", Some("HumanoidRootPart"), p(0.0, 1.08, 0.0), p(0.0, 1.44, 0.0)),
            make_bone("Head", Some("Torso"), p(0.0, 1.44, 0.0), p(0.0, 1.80, 0.0)),
            make_bone("Left Arm", Some("Torso"), p(0.36, 1.26, 0.0), p(0.54, 0.72, 0.0)),
            make_bone("Right Arm", Some("Torso"), p(-0.36, 1.26, 0.0), p(-0.54, 0.72, 0.0)),
            make_bone("Left Leg", Some("Torso"), p(0.18, 0.72, 0.0), p(0.18, 0.02, 0.0)),
            make_bone("Right Leg", Some("Torso"), p(-0.18, 0.72, 0.0), p(-0.18, 0.02, 0.0)),
        ];
        new_rig(id, origin, bones, 6.0)
    }

    // Exact Roblox R15 Avatar Skeleton (HumanoidRootPart -> LowerTorso + 14 limbs)
    pub fn r15(id: &str, height: f32, origin: [f32; 3]) -> Self {
        let s = (height / 1.8).max(0.2);
        let p = |x: f32, y: f32, z: f32| [origin[0] + x * s, origin[1] + y * s, origin[2] + z * s];
        let bones = vec![
            make_bone("HumanoidRootPart", None, p(0.0, 0.94, 0.0), p(0.0, 0.98, 0.0)),
            make_bone("LowerTorso", Some("HumanoidRootPart"), p(0.0, 0.94, 0.0), p(0.0, 1.10, 0.0)),
            make_bone("UpperTorso", Some("LowerTorso"), p(0.0, 1.10, 0.0), p(0.0, 1.46, 0.0)),
            make_bone("Head", Some("UpperTorso"), p(0.0, 1.46, 0.0), p(0.0, 1.78, 0.0)),
            make_bone("LeftUpperArm", Some("UpperTorso"), p(0.22, 1.40, 0.0), p(0.42, 1.16, 0.0)),
            make_bone("LeftLowerArm", Some("LeftUpperArm"), p(0.42, 1.16, 0.0), p(0.54, 0.94, 0.04)),
            make_bone("LeftHand", Some("LeftLowerArm"), p(0.54, 0.94, 0.04), p(0.62, 0.84, 0.06)),
            make_bone("RightUpperArm", Some("UpperTorso"), p(-0.22, 1.40, 0.0), p(-0.42, 1.16, 0.0)),
            make_bone("RightLowerArm", Some("RightUpperArm"), p(-0.42, 1.16, 0.0), p(-0.54, 0.94, 0.04)),
            make_bone("RightHand", Some("RightLowerArm"), p(-0.54, 0.94, 0.04), p(-0.62, 0.84, 0.06)),
            make_bone("LeftUpperLeg", Some("LowerTorso"), p(0.12, 0.92, 0.0), p(0.12, 0.48, 0.02)),
            make_bone("LeftLowerLeg", Some("LeftUpperLeg"), p(0.12, 0.48, 0.02), p(0.12, 0.08, -0.02)),
            make_bone("LeftFoot", Some("LeftLowerLeg"), p(0.12, 0.08, -0.02), p(0.12, 0.02, 0.16)),
            make_bone("RightUpperLeg", Some("LowerTorso"), p(-0.12, 0.92, 0.0), p(-0.12, 0.48, 0.02)),
            make_bone("RightLowerLeg", Some("RightUpperLeg"), p(-0.12, 0.48, 0.02), p(-0.12, 0.08, -0.02)),
            make_bone("RightFoot", Some("RightLowerLeg"), p(-0.12, 0.08, -0.02), p(-0.12, 0.02, 0.16)),
        ];
        new_rig(id, origin, bones, 3.6)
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

    // 14-bone quadruped creature rig
    pub fn quadruped(id: &str, height: f32, origin: [f32; 3]) -> Self {
        let s = (height / 1.1).max(0.2);
        let p = |x: f32, y: f32, z: f32| [origin[0] + x * s, origin[1] + y * s, origin[2] + z * s];
        let bones = vec![
            make_bone("hips", None, p(0.0, 0.68, -0.35), p(0.0, 0.70, 0.0)),
            make_bone("spine", Some("hips"), p(0.0, 0.70, 0.0), p(0.0, 0.74, 0.42)),
            make_bone("neck", Some("spine"), p(0.0, 0.74, 0.42), p(0.0, 0.92, 0.62)),
            make_bone("head", Some("neck"), p(0.0, 0.92, 0.62), p(0.0, 0.90, 0.88)),
            make_bone("tail_1", Some("hips"), p(0.0, 0.68, -0.35), p(0.0, 0.62, -0.66)),
            make_bone("tail_2", Some("tail_1"), p(0.0, 0.62, -0.66), p(0.0, 0.48, -0.94)),
            make_bone("front_upper_l", Some("spine"), p(0.18, 0.66, 0.36), p(0.18, 0.36, 0.34)),
            make_bone("front_lower_l", Some("front_upper_l"), p(0.18, 0.36, 0.34), p(0.18, 0.04, 0.38)),
            make_bone("front_upper_r", Some("spine"), p(-0.18, 0.66, 0.36), p(-0.18, 0.36, 0.34)),
            make_bone("front_lower_r", Some("front_upper_r"), p(-0.18, 0.36, 0.34), p(-0.18, 0.04, 0.38)),
            make_bone("back_upper_l", Some("hips"), p(0.18, 0.64, -0.32), p(0.18, 0.34, -0.38)),
            make_bone("back_lower_l", Some("back_upper_l"), p(0.18, 0.34, -0.38), p(0.18, 0.04, -0.32)),
            make_bone("back_upper_r", Some("hips"), p(-0.18, 0.64, -0.32), p(-0.18, 0.34, -0.38)),
            make_bone("back_lower_r", Some("back_upper_r"), p(-0.18, 0.34, -0.38), p(-0.18, 0.04, -0.32)),
        ];
        new_rig(id, origin, bones, 2.8)
    }

    // 22-bone Winged Boss Dragon Rig (articulated neck, jaw, 3-segment wings L/R, 3-segment tail, 4 legs)
    pub fn dragon(id: &str, height: f32, origin: [f32; 3]) -> Self {
        let s = (height / 2.4).max(0.2);
        let p = |x: f32, y: f32, z: f32| [origin[0] + x * s, origin[1] + y * s, origin[2] + z * s];
        let bones = vec![
            make_bone("hips", None, p(0.0, 1.10, -0.45), p(0.0, 1.22, 0.05)),
            make_bone("chest", Some("hips"), p(0.0, 1.22, 0.05), p(0.0, 1.42, 0.65)),
            make_bone("neck_1", Some("chest"), p(0.0, 1.42, 0.65), p(0.0, 1.85, 1.05)),
            make_bone("neck_2", Some("neck_1"), p(0.0, 1.85, 1.05), p(0.0, 2.18, 1.45)),
            make_bone("head", Some("neck_2"), p(0.0, 2.18, 1.45), p(0.0, 2.18, 1.98)),
            make_bone("jaw", Some("head"), p(0.0, 2.08, 1.52), p(0.0, 2.00, 1.96)),
            // Tail chain
            make_bone("tail_1", Some("hips"), p(0.0, 1.10, -0.45), p(0.0, 1.00, -1.15)),
            make_bone("tail_2", Some("tail_1"), p(0.0, 1.00, -1.15), p(0.0, 0.92, -1.85)),
            make_bone("tail_3", Some("tail_2"), p(0.0, 0.92, -1.85), p(0.0, 1.05, -2.55)),
            // Left Wing (+X)
            make_bone("wing_base_l", Some("chest"), p(0.32, 1.48, 0.25), p(1.05, 2.05, 0.05)),
            make_bone("wing_mid_l", Some("wing_base_l"), p(1.05, 2.05, 0.05), p(1.95, 1.92, -0.25)),
            make_bone("wing_tip_l", Some("wing_mid_l"), p(1.95, 1.92, -0.25), p(2.75, 1.52, -0.55)),
            // Right Wing (-X)
            make_bone("wing_base_r", Some("chest"), p(-0.32, 1.48, 0.25), p(-1.05, 2.05, 0.05)),
            make_bone("wing_mid_r", Some("wing_base_r"), p(-1.05, 2.05, 0.05), p(-1.95, 1.92, -0.25)),
            make_bone("wing_tip_r", Some("wing_mid_r"), p(-1.95, 1.92, -0.25), p(-2.75, 1.52, -0.55)),
            // Legs
            make_bone("front_upper_l", Some("chest"), p(0.38, 1.08, 0.42), p(0.46, 0.56, 0.48)),
            make_bone("front_lower_l", Some("front_upper_l"), p(0.46, 0.56, 0.48), p(0.50, 0.06, 0.54)),
            make_bone("front_upper_r", Some("chest"), p(-0.38, 1.08, 0.42), p(-0.46, 0.56, 0.48)),
            make_bone("front_lower_r", Some("front_upper_r"), p(-0.46, 0.56, 0.48), p(-0.50, 0.06, 0.54)),
            make_bone("back_upper_l", Some("hips"), p(0.40, 1.02, -0.52), p(0.52, 0.54, -0.60)),
            make_bone("back_lower_l", Some("back_upper_l"), p(0.52, 0.54, -0.60), p(0.54, 0.06, -0.52)),
            make_bone("back_upper_r", Some("hips"), p(-0.40, 1.02, -0.52), p(-0.52, 0.54, -0.60)),
            make_bone("back_lower_r", Some("back_upper_r"), p(-0.52, 0.54, -0.60), p(-0.54, 0.06, -0.52)),
        ];
        new_rig(id, origin, bones, 3.0)
    }

    // 8-segment Serpent / Tentacle / Ribbon Chain Rig
    pub fn serpent(id: &str, length: f32, origin: [f32; 3]) -> Self {
        let len = length.max(0.5);
        let seg_len = len / 8.0;
        let mut bones = Vec::with_capacity(8);
        for i in 0..8 {
            let name = format!("seg_{}", i + 1);
            let par = if i == 0 { None } else { Some(format!("seg_{}", i)) };
            let z0 = origin[2] - i as f32 * seg_len;
            let z1 = origin[2] - (i + 1) as f32 * seg_len;
            bones.push(BoneDef {
                name,
                parent: par,
                head: [origin[0], origin[1] + 0.25, z0],
                tail: [origin[0], origin[1] + 0.25, z1],
                rot: [0.0; 3],
                pos_offset: [0.0; 3],
                scale: [1.0, 1.0, 1.0],
            });
        }
        new_rig(id, origin, bones, 2.6)
    }

    // 15-bone Reverse-Joint Heavy Mech Rig (crisp rigid-friendly falloff)
    pub fn mech(id: &str, height: f32, origin: [f32; 3]) -> Self {
        let s = (height / 2.4).max(0.2);
        let p = |x: f32, y: f32, z: f32| [origin[0] + x * s, origin[1] + y * s, origin[2] + z * s];
        let bones = vec![
            make_bone("hips", None, p(0.0, 1.15, 0.0), p(0.0, 1.38, 0.0)),
            make_bone("torso", Some("hips"), p(0.0, 1.38, 0.0), p(0.0, 2.02, 0.0)),
            make_bone("head", Some("torso"), p(0.0, 2.02, 0.05), p(0.0, 2.36, 0.05)),
            make_bone("upper_arm_l", Some("torso"), p(0.52, 1.88, 0.0), p(0.76, 1.44, 0.0)),
            make_bone("lower_arm_l", Some("upper_arm_l"), p(0.76, 1.44, 0.0), p(0.80, 1.18, 0.44)),
            make_bone("upper_arm_r", Some("torso"), p(-0.52, 1.88, 0.0), p(-0.76, 1.44, 0.0)),
            make_bone("lower_arm_r", Some("upper_arm_r"), p(-0.76, 1.44, 0.0), p(-0.80, 1.18, 0.44)),
            make_bone("thigh_l", Some("hips"), p(0.32, 1.10, 0.0), p(0.36, 0.62, 0.20)),
            make_bone("shin_l", Some("thigh_l"), p(0.36, 0.62, 0.20), p(0.36, 0.12, -0.14)),
            make_bone("foot_l", Some("shin_l"), p(0.36, 0.12, -0.14), p(0.36, 0.04, 0.28)),
            make_bone("thigh_r", Some("hips"), p(-0.32, 1.10, 0.0), p(-0.36, 0.62, 0.20)),
            make_bone("shin_r", Some("thigh_r"), p(-0.36, 0.62, 0.20), p(-0.36, 0.12, -0.14)),
            make_bone("foot_r", Some("shin_r"), p(-0.36, 0.12, -0.14), p(-0.36, 0.04, 0.28)),
        ];
        new_rig(id, origin, bones, 5.2)
    }
}
