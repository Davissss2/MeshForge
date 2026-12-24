// Ghost Reference Rig (`ref_rig roblox_r6 | roblox_r15 | roblox_r15_seated | clear | fit`)
// Spawns non-exportable semi-transparent 1:1 Roblox R6/R15 standing or seated body guide so AI can model
// hair, armor, chairs, bleachers, vehicles, and weapons directly on the avatar and obtain exact Roblox offsetCF!

use serde_json::{json, Value};

use crate::math::Vec3;
use crate::scene::{MaterialDef, SceneEngine, SceneObject};

fn ref_part(id: &str, kind: &str, params: Vec<&str>, pos: [f32; 3], rot: [f32; 3]) -> SceneObject {
    SceneObject {
        id: id.into(),
        kind: kind.into(),
        params: params.into_iter().map(|s| s.to_string()).collect(),
        pos,
        rot,
        scale: [1.0, 1.0, 1.0],
        material: "__ref_ghost".into(),
        parent: None,
        mods: Vec::new(),
        visible: true,
        anim: None,
        rig_attach: None,
        collider: None,
        morphs: Vec::new(),
        is_ref: true,
        face_mats: Vec::new(),
        inverted_hull: false,
    }
}

fn ref_limb_display_name(ref_id: &str) -> &str {
    match ref_id {
        "__ref_Head" => "Head",
        "__ref_Torso" => "Torso",
        "__ref_LeftArm" => "Left Arm",
        "__ref_RightArm" => "Right Arm",
        "__ref_LeftLeg" => "Left Leg",
        "__ref_RightLeg" => "Right Leg",
        "__ref_UpperTorso" => "UpperTorso",
        "__ref_LowerTorso" => "LowerTorso",
        "__ref_LeftUpperArm" => "LeftUpperArm",
        "__ref_RightUpperArm" => "RightUpperArm",
        "__ref_LeftLowerArm" => "LeftLowerArm",
        "__ref_RightLowerArm" => "RightLowerArm",
        "__ref_LeftHand" => "LeftHand",
        "__ref_RightHand" => "RightHand",
        "__ref_LeftUpperLeg" => "LeftUpperLeg",
        "__ref_RightUpperLeg" => "RightUpperLeg",
        "__ref_LeftLowerLeg" => "LeftLowerLeg",
        "__ref_RightLowerLeg" => "RightLowerLeg",
        "__ref_LeftFoot" => "LeftFoot",
        "__ref_RightFoot" => "RightFoot",
        other => other.strip_prefix("__ref_").unwrap_or(other),
    }
}

impl SceneEngine {
    pub(super) fn cmd_ref_rig(&mut self, args: &[String]) -> Result<(), String> {
        let mode = args.first().map(|s| s.to_lowercase()).unwrap_or_else(|| "roblox_r6".into());
        if mode == "clear" || mode == "off" || mode == "rm" || mode == "none" {
            self.state.objects.retain(|o| !o.is_ref);
            self.state.rig_previews.clear();
            return Ok(());
        }
        if mode == "fit" {
            // No-op mutation; report is returned via scene_audit / scene_anchors / ref_fit_json
            return Ok(());
        }

        // Remove any previous ref_rig ghost parts (never touch user objects!)
        self.state.objects.retain(|o| !o.is_ref);

        let mut ghost_mat = MaterialDef::default_mat("__ref_ghost");
        ghost_mat.color = "#7ec8ff".into();
        ghost_mat.roughness = 0.55;
        ghost_mat.metallic = 0.05;
        ghost_mat.opacity = 0.28;
        self.state.materials.insert("__ref_ghost".into(), ghost_mat);

        let mut off = [0.0f32; 3];
        let mut seat_y_override: Option<f32> = None;
        let mut spacing_studs = 5.2f32;
        let mut pair_pose = "seated".to_string();
        for a in args.iter().skip(1) {
            if let Some(rest) = a.strip_prefix('@') {
                let nums: Vec<f32> = rest.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                if nums.len() >= 3 {
                    off = [nums[0], nums[1], nums[2]];
                }
            } else if let Some((k, v)) = a.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "seat_y" | "y" => if let Ok(sy) = v.parse::<f32>() { seat_y_override = Some(sy); },
                    "spacing" | "sep" | "gap" => if let Ok(sp) = v.parse::<f32>() { spacing_studs = sp.clamp(2.5, 32.0); },
                    "pose" => pair_pose = v.to_ascii_lowercase(),
                    _ => {}
                }
            }
        }

        let sc = if self.state.units.eq_ignore_ascii_case("studs") { 5.0 / 1.8 } else { 1.0 };
        let stud_u = 1.0 / self.studs_scale();
        let sp = |v: f32| format!("{:.3}", v * sc);

        let spawn_r15_seated = |objs: &mut Vec<SceneObject>, prefix: &str, base_off: [f32; 3]| {
            // Exact Roblox R15 Seated reference silhouette: 5.20H x 4.00W studs, seated at Y=1.85 studs with resting arms.
            let dy = seat_y_override.map(|sy| sy - 1.85 * stud_u).unwrap_or(0.0);
            let ss = |v: f32| format!("{:.4}", v * stud_u);
            let pt = |x: f32, y: f32, z: f32| [base_off[0] + x * stud_u, base_off[1] + y * stud_u + dy, base_off[2] + z * stud_u];
            // Shins: feet planted at Y=0.0, knees up to Y=1.85
            objs.push(ref_part(&format!("{}LeftLowerLeg", prefix), "rbox", vec![&ss(0.90), &ss(1.85), &ss(0.90), &ss(0.08), "2"], pt(0.55, 0.925, 1.48), [0.0; 3]));
            objs.push(ref_part(&format!("{}RightLowerLeg", prefix), "rbox", vec![&ss(0.90), &ss(1.85), &ss(0.90), &ss(0.08), "2"], pt(-0.55, 0.925, 1.48), [0.0; 3]));
            // Thighs: bottom flush on seat pan Y=1.85, extending forward (+Z)
            objs.push(ref_part(&format!("{}LeftUpperLeg", prefix), "rbox", vec![&ss(0.92), &ss(0.78), &ss(1.78), &ss(0.08), "2"], pt(0.55, 2.24, 0.80), [0.0; 3]));
            objs.push(ref_part(&format!("{}RightUpperLeg", prefix), "rbox", vec![&ss(0.92), &ss(0.78), &ss(1.78), &ss(0.08), "2"], pt(-0.55, 2.24, 0.80), [0.0; 3]));
            // Pelvis & Torso resting cleanly on seat pan (Y=1.85) against backrest
            objs.push(ref_part(&format!("{}LowerTorso", prefix), "rbox", vec![&ss(2.00), &ss(0.62), &ss(1.05), &ss(0.08), "2"], pt(0.0, 2.16, -0.05), [0.0; 3]));
            objs.push(ref_part(&format!("{}UpperTorso", prefix), "rbox", vec![&ss(2.10), &ss(1.48), &ss(1.05), &ss(0.10), "2"], pt(0.0, 3.21, -0.08), [0.0; 3]));
            // Head: exact top at Y = 4.575 + 0.625 = 5.200 studs
            objs.push(ref_part(&format!("{}Head", prefix), "rbox", vec![&ss(1.25), &ss(1.25), &ss(1.25), &ss(0.16), "3"], pt(0.0, 4.575, -0.05), [0.0; 3]));
            // Arms resting forward on armrests/lap: exact outer X span = +/- (1.55 + 0.45) = +/- 2.000 -> 4.000 studs width
            objs.push(ref_part(&format!("{}LeftUpperArm", prefix), "rbox", vec![&ss(0.90), &ss(1.28), &ss(0.90), &ss(0.08), "2"], pt(1.55, 3.30, 0.02), [0.0; 3]));
            objs.push(ref_part(&format!("{}RightUpperArm", prefix), "rbox", vec![&ss(0.90), &ss(1.28), &ss(0.90), &ss(0.08), "2"], pt(-1.55, 3.30, 0.02), [0.0; 3]));
            objs.push(ref_part(&format!("{}LeftLowerArm", prefix), "rbox", vec![&ss(0.82), &ss(0.74), &ss(1.28), &ss(0.08), "2"], pt(1.52, 2.66, 0.66), [0.0; 3]));
            objs.push(ref_part(&format!("{}RightLowerArm", prefix), "rbox", vec![&ss(0.82), &ss(0.74), &ss(1.28), &ss(0.08), "2"], pt(-1.52, 2.66, 0.66), [0.0; 3]));
            objs.push(ref_part(&format!("{}LeftHand", prefix), "rbox", vec![&ss(0.68), &ss(0.56), &ss(0.68), &ss(0.10), "2"], pt(1.52, 2.66, 1.48), [0.0; 3]));
            objs.push(ref_part(&format!("{}RightHand", prefix), "rbox", vec![&ss(0.68), &ss(0.56), &ss(0.68), &ss(0.10), "2"], pt(-1.52, 2.66, 1.48), [0.0; 3]));
        };

        let is_hold_pose = matches!(pair_pose.as_str(), "hold" | "grip" | "tool" | "cast" | "aim");
        let spawn_r15_standing = |objs: &mut Vec<SceneObject>, prefix: &str, base_off: [f32; 3]| {
            let ss = |v: f32| format!("{:.4}", v * stud_u);
            let pt = |x: f32, y: f32, z: f32| [base_off[0] + x * stud_u, base_off[1] + y * stud_u, base_off[2] + z * stud_u];
            // Exact 1:1 Roblox R15 standing mannequin (~5.2 studs tall) with full Left/Right Hand sockets
            objs.push(ref_part(&format!("{}LeftFoot", prefix), "rbox", vec![&ss(0.88), &ss(0.32), &ss(0.96), &ss(0.06), "2"], pt(0.52, 0.16, 0.04), [0.0; 3]));
            objs.push(ref_part(&format!("{}RightFoot", prefix), "rbox", vec![&ss(0.88), &ss(0.32), &ss(0.96), &ss(0.06), "2"], pt(-0.52, 0.16, 0.04), [0.0; 3]));
            objs.push(ref_part(&format!("{}LeftLowerLeg", prefix), "rbox", vec![&ss(0.86), &ss(0.86), &ss(0.86), &ss(0.07), "2"], pt(0.52, 0.75, 0.0), [0.0; 3]));
            objs.push(ref_part(&format!("{}RightLowerLeg", prefix), "rbox", vec![&ss(0.86), &ss(0.86), &ss(0.86), &ss(0.07), "2"], pt(-0.52, 0.75, 0.0), [0.0; 3]));
            objs.push(ref_part(&format!("{}LeftUpperLeg", prefix), "rbox", vec![&ss(0.92), &ss(0.96), &ss(0.92), &ss(0.08), "2"], pt(0.52, 1.66, 0.0), [0.0; 3]));
            objs.push(ref_part(&format!("{}RightUpperLeg", prefix), "rbox", vec![&ss(0.92), &ss(0.96), &ss(0.92), &ss(0.08), "2"], pt(-0.52, 1.66, 0.0), [0.0; 3]));
            objs.push(ref_part(&format!("{}LowerTorso", prefix), "rbox", vec![&ss(1.94), &ss(0.56), &ss(1.02), &ss(0.08), "2"], pt(0.0, 2.42, 0.0), [0.0; 3]));
            objs.push(ref_part(&format!("{}UpperTorso", prefix), "rbox", vec![&ss(2.04), &ss(1.42), &ss(1.04), &ss(0.10), "2"], pt(0.0, 3.41, 0.0), [0.0; 3]));
            objs.push(ref_part(&format!("{}Head", prefix), "rbox", vec![&ss(1.20), &ss(1.20), &ss(1.20), &ss(0.16), "3"], pt(0.0, 4.72, 0.0), [0.0; 3]));
            objs.push(ref_part(&format!("{}LeftUpperArm", prefix), "rbox", vec![&ss(0.88), &ss(0.96), &ss(0.88), &ss(0.08), "2"], pt(1.48, 3.60, 0.0), [0.0; 3]));
            objs.push(ref_part(&format!("{}LeftLowerArm", prefix), "rbox", vec![&ss(0.80), &ss(0.82), &ss(0.80), &ss(0.07), "2"], pt(1.48, 2.72, 0.0), [0.0; 3]));
            objs.push(ref_part(&format!("{}LeftHand", prefix), "rbox", vec![&ss(0.68), &ss(0.46), &ss(0.68), &ss(0.09), "2"], pt(1.48, 2.08, 0.0), [0.0; 3]));
            if is_hold_pose {
                // Standard Roblox Tool-Hold right arm pose (forearm pitched forward +Z in MeshForge = -Z Roblox front)
                objs.push(ref_part(&format!("{}RightUpperArm", prefix), "rbox", vec![&ss(0.88), &ss(0.96), &ss(0.88), &ss(0.08), "2"], pt(-1.48, 3.60, 0.14), [-18.0, 0.0, 0.0]));
                objs.push(ref_part(&format!("{}RightLowerArm", prefix), "rbox", vec![&ss(0.80), &ss(0.82), &ss(0.80), &ss(0.07), "2"], pt(-1.48, 3.04, 0.68), [-72.0, 0.0, 0.0]));
                objs.push(ref_part(&format!("{}RightHand", prefix), "rbox", vec![&ss(0.68), &ss(0.48), &ss(0.68), &ss(0.09), "2"], pt(-1.48, 2.86, 1.32), [-90.0, 0.0, 0.0]));
            } else {
                objs.push(ref_part(&format!("{}RightUpperArm", prefix), "rbox", vec![&ss(0.88), &ss(0.96), &ss(0.88), &ss(0.08), "2"], pt(-1.48, 3.60, 0.0), [0.0; 3]));
                objs.push(ref_part(&format!("{}RightLowerArm", prefix), "rbox", vec![&ss(0.80), &ss(0.82), &ss(0.80), &ss(0.07), "2"], pt(-1.48, 2.72, 0.0), [0.0; 3]));
                objs.push(ref_part(&format!("{}RightHand", prefix), "rbox", vec![&ss(0.68), &ss(0.46), &ss(0.68), &ss(0.09), "2"], pt(-1.48, 2.08, 0.0), [0.0; 3]));
            }
        };

        match mode.as_str() {
            "roblox_r15_seated" | "r15_seated" | "seated" => {
                spawn_r15_seated(&mut self.state.objects, "__ref_", off);
            }
            "roblox_r6_seated" | "r6_seated" => {
                // Exact Roblox R6 blocky seated avatar (5.05H x 4.00W studs, seated at Y=1.85 studs, resting arms)
                let dy = seat_y_override.map(|sy| sy - 1.85 * stud_u).unwrap_or(0.0);
                let ss = |v: f32| format!("{:.4}", v * stud_u);
                let pt = |x: f32, y: f32, z: f32| [off[0] + x * stud_u, off[1] + y * stud_u + dy, off[2] + z * stud_u];
                self.state.objects.push(ref_part("__ref_Torso", "rbox", vec![&ss(2.00), &ss(2.00), &ss(1.00), &ss(0.06), "2"], pt(0.0, 2.85, -0.05), [0.0; 3]));
                self.state.objects.push(ref_part("__ref_Head", "rbox", vec![&ss(1.20), &ss(1.20), &ss(1.20), &ss(0.16), "3"], pt(0.0, 4.45, -0.05), [0.0; 3]));
                // Blocky R6 arms pitched forward resting over armrests/thighs (outer X = +/- 2.00 -> 4.00W)
                self.state.objects.push(ref_part("__ref_LeftArm", "rbox", vec![&ss(1.00), &ss(1.00), &ss(2.00), &ss(0.06), "2"], pt(1.50, 2.95, 0.55), [18.0, 0.0, 0.0]));
                self.state.objects.push(ref_part("__ref_RightArm", "rbox", vec![&ss(1.00), &ss(1.00), &ss(2.00), &ss(0.06), "2"], pt(-1.50, 2.95, 0.55), [18.0, 0.0, 0.0]));
                // Blocky R6 legs bent forward from seat pan Y=1.85 + vertical feet clearance down to Y=0.0
                self.state.objects.push(ref_part("__ref_LeftLeg", "rbox", vec![&ss(1.00), &ss(1.00), &ss(2.00), &ss(0.06), "2"], pt(0.52, 2.35, 0.95), [0.0; 3]));
                self.state.objects.push(ref_part("__ref_RightLeg", "rbox", vec![&ss(1.00), &ss(1.00), &ss(2.00), &ss(0.06), "2"], pt(-0.52, 2.35, 0.95), [0.0; 3]));
                self.state.objects.push(ref_part("__ref_LeftFootDrop", "rbox", vec![&ss(0.94), &ss(1.85), &ss(0.94), &ss(0.06), "2"], pt(0.52, 0.925, 1.50), [0.0; 3]));
                self.state.objects.push(ref_part("__ref_RightFootDrop", "rbox", vec![&ss(0.94), &ss(1.85), &ss(0.94), &ss(0.06), "2"], pt(-0.52, 0.925, 1.50), [0.0; 3]));
            }
            "roblox_r15_pair" | "r15_pair" | "pair" => {
                // Two 1:1 Roblox R15 mannequins separated by 5.2 studs (overrideable via spacing=) to validate chairs/bleachers/aisles
                let half_sep = (spacing_studs * 0.5) * stud_u;
                let left_off = [off[0] - half_sep, off[1], off[2]];
                let right_off = [off[0] + half_sep, off[1], off[2]];
                if pair_pose == "standing" || pair_pose == "stand" {
                    spawn_r15_standing(&mut self.state.objects, "__ref_A_", left_off);
                    spawn_r15_standing(&mut self.state.objects, "__ref_B_", right_off);
                } else {
                    spawn_r15_seated(&mut self.state.objects, "__ref_A_", left_off);
                    spawn_r15_seated(&mut self.state.objects, "__ref_B_", right_off);
                }
            }
            "roblox_r15" | "r15" => {
                spawn_r15_standing(&mut self.state.objects, "__ref_", off);
            }
            "roblox_r6" | "r6" => {
                // Exact 1:1 Roblox R6 blocky 5-stud proportions (matches preset roblox_r6 & roblox_r6_studs)
                self.state.objects.push(ref_part("__ref_Torso", "rbox", vec![&sp(0.72), &sp(0.72), &sp(0.36), &sp(0.025), "2"], [off[0], off[1] + 1.08 * sc, off[2]], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_Head", "rbox", vec![&sp(0.42), &sp(0.38), &sp(0.42), &sp(0.07), "3"], [off[0], off[1] + 1.63 * sc, off[2]], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_LeftArm", "rbox", vec![&sp(0.34), &sp(0.72), &sp(0.34), &sp(0.025), "2"], [off[0] + 0.54 * sc, off[1] + 1.08 * sc, off[2]], [0.0; 3]));
                if is_hold_pose {
                    self.state.objects.push(ref_part("__ref_RightArm", "rbox", vec![&sp(0.34), &sp(0.72), &sp(0.34), &sp(0.025), "2"], [off[0] - 0.54 * sc, off[1] + 1.26 * sc, off[2] + 0.28 * sc], [-90.0, 0.0, 0.0]));
                } else {
                    self.state.objects.push(ref_part("__ref_RightArm", "rbox", vec![&sp(0.34), &sp(0.72), &sp(0.34), &sp(0.025), "2"], [off[0] - 0.54 * sc, off[1] + 1.08 * sc, off[2]], [0.0; 3]));
                }
                self.state.objects.push(ref_part("__ref_LeftLeg", "rbox", vec![&sp(0.34), &sp(0.72), &sp(0.34), &sp(0.025), "2"], [off[0] + 0.18 * sc, off[1] + 0.36 * sc, off[2]], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_RightLeg", "rbox", vec![&sp(0.34), &sp(0.72), &sp(0.34), &sp(0.025), "2"], [off[0] - 0.18 * sc, off[1] + 0.36 * sc, off[2]], [0.0; 3]));
            }
            other => return Err(format!("unknown ref_rig '{}' (use roblox_r6 | roblox_r15 | roblox_r15_seated | roblox_r6_seated | roblox_r15_pair | clear | fit)", other)),
        }
        Ok(())
    }

    /// Compute exact Roblox `offsetCF` (in studs, -Z front) for all non-ref objects (and aggregate accessory bounds)
    /// relative to their nearest ghost `ref_rig` limb (`Head`, `Torso`, `Right Arm`, etc.).
    pub fn compute_ref_fit_json(&self) -> Option<Value> {
        let built = self.build_all_meshes();
        let mut ref_limbs: Vec<(&str, Vec3)> = Vec::new();
        let mut acc_parts: Vec<(&str, Vec3, Vec3)> = Vec::new();
        let mut acc_min = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut acc_max = Vec3::new(f32::MIN, f32::MIN, f32::MIN);

        for (o, m, wm) in &built {
            if m.positions.is_empty() { continue; }
            let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
            let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
            for &p in &m.positions {
                let wp = wm.transform_point(Vec3::from_arr(p));
                mn = mn.min(wp);
                mx = mx.max(wp);
            }
            let c = (mn + mx) * 0.5;
            if o.is_ref {
                ref_limbs.push((ref_limb_display_name(&o.id), c));
            } else {
                let is_env = o.kind == "plane" || o.kind == "floor" || o.kind == "terrain";
                if !is_env {
                    acc_min = acc_min.min(mn);
                    acc_max = acc_max.max(mx);
                    acc_parts.push((&o.id, c, mx - mn));
                }
            }
        }
        if ref_limbs.is_empty() {
            return None;
        }
        let u_scale = self.studs_scale();
        let nearest_limb = |pt: Vec3| -> (&str, [f32; 3], String) {
            let mut best_name = "Head";
            let mut best_c = ref_limbs[0].1;
            let mut best_d2 = f32::MAX;
            for &(lname, lc) in &ref_limbs {
                let d2 = (pt - lc).len_sq();
                if d2 < best_d2 {
                    best_d2 = d2;
                    best_name = lname;
                    best_c = lc;
                }
            }
            // MeshForge (+Z front, +X left) -> Roblox (-Z front, +X right, studs)
            let dx = -(pt.x - best_c.x) * u_scale;
            let dy = (pt.y - best_c.y) * u_scale;
            let dz = -(pt.z - best_c.z) * u_scale;
            let r3 = |v: f32| (v * 1000.0).round() / 1000.0;
            let off = [r3(dx), r3(dy), r3(dz)];
            let cf = format!("CFrame.new({:.3}, {:.3}, {:.3})", off[0], off[1], off[2]);
            (best_name, off, cf)
        };

        let mut map = serde_json::Map::new();
        if !acc_parts.is_empty() {
            let ac = (acc_min + acc_max) * 0.5;
            let (limb, off, cf) = nearest_limb(ac);
            let sz = acc_max - acc_min;
            let r3 = |v: f32| (v * 1000.0).round() / 1000.0;
            map.insert("_combined".into(), json!({
                "attach_limb": limb,
                "offset_studs": off,
                "offset_cf_luau": cf,
                "size_studs": [r3(sz.x * u_scale), r3(sz.y * u_scale), r3(sz.z * u_scale)]
            }));
        }
        let mut limbs_map = serde_json::Map::new();
        for &(lname, lc) in &ref_limbs {
            let r3 = |v: f32| (v * 1000.0).round() / 1000.0;
            limbs_map.insert(lname.into(), json!([r3(lc.x), r3(lc.y), r3(lc.z)]));
        }
        map.insert("_ref_limbs_m".into(), Value::Object(limbs_map));

        let mut parts_map = serde_json::Map::new();
        for &(oid, c, _) in acc_parts.iter().take(24) {
            let (limb, off, cf) = nearest_limb(c);
            parts_map.insert(oid.into(), json!({
                "attach_limb": limb,
                "offset_studs": off,
                "offset_cf_luau": cf
            }));
        }
        if !parts_map.is_empty() {
            map.insert("parts".into(), Value::Object(parts_map));
        }
        if !self.state.rig_previews.is_empty() {
            let previews: Vec<Value> = self.state.rig_previews.iter().map(|rp| json!({
                "target": rp.target,
                "limb": rp.limb,
                "members": rp.members,
                "c0": rp.c0,
                "c1": rp.c1,
                "c0_luau": super::cmds_rig_attach::format_cframe6_luau(rp.c0),
                "c1_luau": super::cmds_rig_attach::format_cframe6_luau(rp.c1),
            })).collect();
            map.insert("rig_previews".into(), Value::Array(previews));
        }
        Some(Value::Object(map))
    }

    /// Attach a visible reference tool/prop (`ref_tool`) to a rig bone (e.g. `RightHand`) for
    /// `scene_filmstrip` preview and `scene_anim_audit` (`tool_tip_up_y` & `clipping_check`).
    /// DSL: `ref_tool <rod|sword|axe|spear|staff|hammer|clear|existing_id> [bone=RightHand | attach=<rig>:<bone>] [len=2.4] [r=0.028] [axis=+y|-z|+z|+x] [offset=x,y,z] [rot=rx,ry,rz]`
    pub(super) fn cmd_ref_tool(&mut self, args: &[String]) -> Result<(), String> {
        let first = args.first().map(|s| s.as_str()).unwrap_or("rod");
        let first_low = first.to_ascii_lowercase();
        if matches!(first_low.as_str(), "clear" | "off" | "rm" | "none") {
            self.state.objects.retain(|o| !o.id.starts_with("__ref_tool_"));
            return Ok(());
        }

        let mut bone_arg: Option<String> = None;
        let mut attach_arg: Option<String> = None;
        let mut len_opt: Option<f32> = None;
        let mut rad_opt: Option<f32> = None;
        let mut axis_str = "+y".to_string();
        let mut offset = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut style = first_low.clone();

        for a in args.iter().skip(1) {
            if let Some((k, v)) = a.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "bone" | "limb" | "hand" => bone_arg = Some(v.to_string()),
                    "attach" | "rig_attach" | "parent" => attach_arg = Some(v.to_string()),
                    "len" | "length" | "l" => if let Ok(x) = v.parse::<f32>() { len_opt = Some(x.clamp(0.15, 16.0)); },
                    "r" | "rad" | "radius" => if let Ok(x) = v.parse::<f32>() { rad_opt = Some(x.clamp(0.005, 0.5)); },
                    "axis" | "dir" => axis_str = v.to_ascii_lowercase(),
                    "style" | "kind" => style = v.to_ascii_lowercase(),
                    "offset" | "pos" | "p" => {
                        let ns: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                        if ns.len() >= 3 { offset = [ns[0], ns[1], ns[2]]; }
                    }
                    "rot" | "angle" => {
                        let ns: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                        if ns.len() >= 3 { rot = [ns[0], ns[1], ns[2]]; }
                    }
                    _ => {}
                }
            }
        }

        // Resolve rig:bone target cleanly across R15, R6, Mixamo & generic rigs
        let resolved_attach = if let Some(att) = attach_arg {
            self.resolve_rig_target(&att)
        } else {
            let want_bone = bone_arg.as_deref().unwrap_or("RightHand");
            let mut found = None;
            if let Some((rid, rig)) = self.state.rigs.iter().next() {
                let candidates: Vec<&str> = match want_bone.to_ascii_lowercase().as_str() {
                    "righthand" | "right_hand" | "rhand" | "hand_r" | "right arm" | "rightarm" => vec![
                        want_bone, "RightHand", "RightLowerArm", "Right Arm", "RightArm", "mixamorig:RightHand", "hand_r", "arm_r", "lower_arm_r",
                    ],
                    "lefthand" | "left_hand" | "lhand" | "hand_l" | "left arm" | "leftarm" => vec![
                        want_bone, "LeftHand", "LeftLowerArm", "Left Arm", "LeftArm", "mixamorig:LeftHand", "hand_l", "arm_l", "lower_arm_l",
                    ],
                    _ => vec![want_bone],
                };
                for cand in candidates {
                    if let Some(bi) = rig.bone_index(cand) {
                        found = Some(format!("{}:{}", rid, rig.bones[bi].name));
                        break;
                    }
                }
                if found.is_none() {
                    if let Some(b) = rig.bones.iter().find(|b| b.name.to_ascii_lowercase().contains("right") && (b.name.to_ascii_lowercase().contains("hand") || b.name.to_ascii_lowercase().contains("arm"))) {
                        found = Some(format!("{}:{}", rid, b.name));
                    } else if let Some(b) = rig.bones.first() {
                        found = Some(format!("{}:{}", rid, b.name));
                    }
                }
            }
            found.ok_or_else(|| "ref_tool requires a rig in the scene (add `rig r r15` or `preset roblox_r6` first)".to_string())?
        };

        // If `first` matches an existing user object in the scene, attach it directly!
        if let Some(obj) = self.state.objects.iter_mut().find(|o| o.id == first && !o.is_ref) {
            obj.rig_attach = Some(resolved_attach);
            if offset != [0.0; 3] { obj.pos = offset; }
            if rot != [0.0; 3] { obj.rot = rot; }
            return Ok(());
        }

        // Otherwise build a clean visible parametric reference tool mesh (excluded from FBX/GLB export via is_ref=true, rendered in filmstrip!)
        let (def_len, def_r, color_hex) = match style.as_str() {
            "rod" | "fishing_rod" | "cana" | "pole" => (2.4f32, 0.026f32, "#f59e0b"),
            "sword" | "katana" | "espada" | "blade" => (1.35f32, 0.042f32, "#38bdf8"),
            "spear" | "lance" | "staff" => (2.20f32, 0.032f32, "#a855f7"),
            "axe" | "hammer" | "club" => (1.15f32, 0.048f32, "#ef4444"),
            _ => (1.50f32, 0.035f32, "#22d3ee"),
        };
        let stud_u = 1.0 / self.studs_scale();
        let unit_k = if self.state.units.eq_ignore_ascii_case("studs") { 1.0 } else { stud_u * 2.7778 };
        let len = len_opt.unwrap_or(def_len * unit_k);
        let r = rad_opt.unwrap_or(def_r * unit_k);

        let mat_id = format!("__ref_tool_mat_{}", style);
        let mut tmat = MaterialDef::default_mat(&mat_id);
        tmat.color = color_hex.into();
        tmat.roughness = 0.35;
        tmat.metallic = 0.25;
        tmat.emissive = color_hex.into();
        tmat.emissive_intensity = 0.32;
        self.state.materials.insert(mat_id.clone(), tmat);

        // Build tapered shaft + grip + tip marker along requested axis (default +Y upward from hand grip)
        let dir = match axis_str.as_str() {
            "-z" | "forward" | "roblox_forward" => Vec3::new(0.0, 0.0, -1.0),
            "+z" | "z" => Vec3::new(0.0, 0.0, 1.0),
            "+x" | "x" => Vec3::new(1.0, 0.0, 0.0),
            "-x" => Vec3::new(-1.0, 0.0, 0.0),
            "-y" => Vec3::new(0.0, -1.0, 0.0),
            _ => Vec3::new(0.0, 1.0, 0.0),
        };
        let p_grip = dir * (-len * 0.08);
        let p_mid = dir * (len * 0.55);
        let p_tip = dir * len;
        let path_spec = format!(
            "{:.4},{:.4},{:.4},{:.4}|{:.4},{:.4},{:.4},{:.4}|{:.4},{:.4},{:.4},{:.4}",
            p_grip.x, p_grip.y, p_grip.z, r * 1.25,
            p_mid.x, p_mid.y, p_mid.z, r * 0.85,
            p_tip.x, p_tip.y, p_tip.z, (r * 0.42).max(0.008)
        );
        let obj_id = format!("__ref_tool_{}", style);
        self.state.objects.retain(|o| o.id != obj_id);
        self.state.objects.push(SceneObject {
            id: obj_id,
            kind: "tube_path".into(),
            params: vec![path_spec, format!("r={:.4}", r), "bend=0.0".into(), "segs=10".into(), "cap=round".into()],
            pos: offset,
            rot,
            scale: [1.0, 1.0, 1.0],
            material: mat_id,
            parent: None,
            mods: Vec::new(),
            visible: true,
            anim: None,
            rig_attach: Some(resolved_attach),
            collider: None,
            morphs: Vec::new(),
            is_ref: true,
            face_mats: Vec::new(),
            inverted_hull: false,
        });
        Ok(())
    }
}
