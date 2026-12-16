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
        "__ref_LeftUpperLeg" => "LeftUpperLeg",
        "__ref_RightUpperLeg" => "RightUpperLeg",
        "__ref_LeftLowerLeg" => "LeftLowerLeg",
        "__ref_RightLowerLeg" => "RightLowerLeg",
        other => other.strip_prefix("__ref_").unwrap_or(other),
    }
}

impl SceneEngine {
    pub(super) fn cmd_ref_rig(&mut self, args: &[String]) -> Result<(), String> {
        let mode = args.first().map(|s| s.to_lowercase()).unwrap_or_else(|| "roblox_r6".into());
        if mode == "clear" || mode == "off" || mode == "rm" || mode == "none" {
            self.state.objects.retain(|o| !o.is_ref);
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
        for a in args.iter().skip(1) {
            if let Some(rest) = a.strip_prefix('@') {
                let nums: Vec<f32> = rest.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                if nums.len() >= 3 {
                    off = [nums[0], nums[1], nums[2]];
                }
            } else if let Some((k, v)) = a.split_once('=') {
                if matches!(k.to_ascii_lowercase().as_str(), "seat_y" | "y") {
                    if let Ok(sy) = v.parse::<f32>() {
                        seat_y_override = Some(sy);
                    }
                }
            }
        }

        let sc = if self.state.units.eq_ignore_ascii_case("studs") { 5.0 / 1.8 } else { 1.0 };
        let sp = |v: f32| format!("{:.3}", v * sc);
        match mode.as_str() {
            "roblox_r15_seated" | "r15_seated" | "seated" => {
                // Exact Roblox R15 Seated reference silhouette: 5.20 studs tall x 4.00 studs wide (facing +Z in MeshForge -> -Z in Roblox).
                // Seat pan surface rests at Y=1.65 studs (overrideable via seat_y=<val>) for chair/bleacher/vehicle clearance QA.
                let stud_u = 1.0 / self.studs_scale();
                let dy = seat_y_override.map(|sy| sy - 1.65 * stud_u).unwrap_or(0.0);
                let ss = |v: f32| format!("{:.4}", v * stud_u);
                let pt = |x: f32, y: f32, z: f32| [off[0] + x * stud_u, off[1] + y * stud_u + dy, off[2] + z * stud_u];
                // Shins (feet planted at Y=0.0 studs)
                self.state.objects.push(ref_part("__ref_LeftLowerLeg", "rbox", vec![&ss(0.90), &ss(1.80), &ss(0.90), &ss(0.08), "2"], pt(0.55, 0.90, 1.55), [0.0; 3]));
                self.state.objects.push(ref_part("__ref_RightLowerLeg", "rbox", vec![&ss(0.90), &ss(1.80), &ss(0.90), &ss(0.08), "2"], pt(-0.55, 0.90, 1.55), [0.0; 3]));
                // Thighs extending forward (+Z) over seat pan (bottom at Y=1.55..1.65)
                self.state.objects.push(ref_part("__ref_LeftUpperLeg", "rbox", vec![&ss(0.92), &ss(0.90), &ss(1.85), &ss(0.08), "2"], pt(0.55, 2.00, 0.85), [0.0; 3]));
                self.state.objects.push(ref_part("__ref_RightUpperLeg", "rbox", vec![&ss(0.92), &ss(0.90), &ss(1.85), &ss(0.08), "2"], pt(-0.55, 2.00, 0.85), [0.0; 3]));
                // Pelvis & Torso resting on seat pan (Y=1.65) against backrest (Z=-0.60)
                self.state.objects.push(ref_part("__ref_LowerTorso", "rbox", vec![&ss(2.00), &ss(0.70), &ss(1.05), &ss(0.08), "2"], pt(0.0, 2.00, -0.05), [0.0; 3]));
                self.state.objects.push(ref_part("__ref_UpperTorso", "rbox", vec![&ss(2.10), &ss(1.55), &ss(1.05), &ss(0.10), "2"], pt(0.0, 3.125, -0.08), [0.0; 3]));
                // Head: exact top at Y = 4.575 + 0.625 = 5.200 studs
                self.state.objects.push(ref_part("__ref_Head", "rbox", vec![&ss(1.25), &ss(1.25), &ss(1.25), &ss(0.16), "3"], pt(0.0, 4.575, -0.05), [0.0; 3]));
                // Arms: exact outer X span = +/- (1.55 + 0.45) = +/- 2.000 studs -> 4.000 studs total width
                self.state.objects.push(ref_part("__ref_LeftUpperArm", "rbox", vec![&ss(0.90), &ss(1.35), &ss(0.90), &ss(0.08), "2"], pt(1.55, 3.22, 0.02), [0.0; 3]));
                self.state.objects.push(ref_part("__ref_RightUpperArm", "rbox", vec![&ss(0.90), &ss(1.35), &ss(0.90), &ss(0.08), "2"], pt(-1.55, 3.22, 0.02), [0.0; 3]));
                self.state.objects.push(ref_part("__ref_LeftLowerArm", "rbox", vec![&ss(0.82), &ss(0.80), &ss(1.25), &ss(0.08), "2"], pt(1.52, 2.45, 0.62), [0.0; 3]));
                self.state.objects.push(ref_part("__ref_RightLowerArm", "rbox", vec![&ss(0.82), &ss(0.80), &ss(1.25), &ss(0.08), "2"], pt(-1.52, 2.45, 0.62), [0.0; 3]));
            }
            "roblox_r15" | "r15" => {
                // Exact 1:1 Roblox R15 5-stud proportions (auto-scales for meters or units studs!)
                self.state.objects.push(ref_part("__ref_LowerTorso", "rbox", vec![&sp(0.44), &sp(0.22), &sp(0.26), &sp(0.03), "2"], [off[0], off[1] + 0.98 * sc, off[2]], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_UpperTorso", "rbox", vec![&sp(0.48), &sp(0.44), &sp(0.28), &sp(0.04), "2"], [off[0], off[1] + 1.28 * sc, off[2]], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_Head", "rbox", vec![&sp(0.36), &sp(0.36), &sp(0.36), &sp(0.06), "3"], [off[0], off[1] + 1.66 * sc, off[2]], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_LeftUpperArm", "rbox", vec![&sp(0.20), &sp(0.56), &sp(0.20), &sp(0.03), "2"], [off[0] + 0.36 * sc, off[1] + 1.22 * sc, off[2]], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_RightUpperArm", "rbox", vec![&sp(0.20), &sp(0.56), &sp(0.20), &sp(0.03), "2"], [off[0] - 0.36 * sc, off[1] + 1.22 * sc, off[2]], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_LeftUpperLeg", "rbox", vec![&sp(0.20), &sp(0.84), &sp(0.22), &sp(0.03), "2"], [off[0] + 0.13 * sc, off[1] + 0.44 * sc, off[2]], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_RightUpperLeg", "rbox", vec![&sp(0.20), &sp(0.84), &sp(0.22), &sp(0.03), "2"], [off[0] - 0.13 * sc, off[1] + 0.44 * sc, off[2]], [0.0; 3]));
            }
            "roblox_r6" | "r6" => {
                // Exact 1:1 Roblox R6 blocky 5-stud proportions (matches preset roblox_r6 & roblox_r6_studs)
                self.state.objects.push(ref_part("__ref_Torso", "rbox", vec![&sp(0.72), &sp(0.72), &sp(0.36), &sp(0.025), "2"], [off[0], off[1] + 1.08 * sc, off[2]], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_Head", "rbox", vec![&sp(0.42), &sp(0.38), &sp(0.42), &sp(0.07), "3"], [off[0], off[1] + 1.63 * sc, off[2]], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_LeftArm", "rbox", vec![&sp(0.34), &sp(0.72), &sp(0.34), &sp(0.025), "2"], [off[0] + 0.54 * sc, off[1] + 1.08 * sc, off[2]], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_RightArm", "rbox", vec![&sp(0.34), &sp(0.72), &sp(0.34), &sp(0.025), "2"], [off[0] - 0.54 * sc, off[1] + 1.08 * sc, off[2]], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_LeftLeg", "rbox", vec![&sp(0.34), &sp(0.72), &sp(0.34), &sp(0.025), "2"], [off[0] + 0.18 * sc, off[1] + 0.36 * sc, off[2]], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_RightLeg", "rbox", vec![&sp(0.34), &sp(0.72), &sp(0.34), &sp(0.025), "2"], [off[0] - 0.18 * sc, off[1] + 0.36 * sc, off[2]], [0.0; 3]));
            }
            other => return Err(format!("unknown ref_rig '{}' (use roblox_r6 | roblox_r15 | roblox_r15_seated | clear | fit)", other)),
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
        Some(Value::Object(map))
    }
}
