// Ghost Reference Rig (`ref_rig roblox_r6 | roblox_r15 | clear | fit`)
// Spawns non-exportable semi-transparent 1:1 Roblox R6/R15 body guide so AI can model
// hair, armor, helmets, and weapons directly on the avatar and obtain exact Roblox offsetCF!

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
        "__ref_LeftUpperLeg" => "LeftUpperLeg",
        "__ref_RightUpperLeg" => "RightUpperLeg",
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

        let sc = if self.state.units.eq_ignore_ascii_case("studs") { 5.0 / 1.8 } else { 1.0 };
        let sp = |v: f32| format!("{:.3}", v * sc);
        match mode.as_str() {
            "roblox_r15" | "r15" => {
                // Exact 1:1 Roblox R15 5-stud proportions (auto-scales for meters or units studs!)
                self.state.objects.push(ref_part("__ref_LowerTorso", "rbox", vec![&sp(0.44), &sp(0.22), &sp(0.26), &sp(0.03), "2"], [0.0, 0.98 * sc, 0.0], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_UpperTorso", "rbox", vec![&sp(0.48), &sp(0.44), &sp(0.28), &sp(0.04), "2"], [0.0, 1.28 * sc, 0.0], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_Head", "rbox", vec![&sp(0.36), &sp(0.36), &sp(0.36), &sp(0.06), "3"], [0.0, 1.66 * sc, 0.0], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_LeftUpperArm", "rbox", vec![&sp(0.20), &sp(0.56), &sp(0.20), &sp(0.03), "2"], [0.36 * sc, 1.22 * sc, 0.0], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_RightUpperArm", "rbox", vec![&sp(0.20), &sp(0.56), &sp(0.20), &sp(0.03), "2"], [-0.36 * sc, 1.22 * sc, 0.0], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_LeftUpperLeg", "rbox", vec![&sp(0.20), &sp(0.84), &sp(0.22), &sp(0.03), "2"], [0.13 * sc, 0.44 * sc, 0.0], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_RightUpperLeg", "rbox", vec![&sp(0.20), &sp(0.84), &sp(0.22), &sp(0.03), "2"], [-0.13 * sc, 0.44 * sc, 0.0], [0.0; 3]));
            }
            "roblox_r6" | "r6" => {
                // Exact 1:1 Roblox R6 blocky 5-stud proportions (matches preset roblox_r6 & roblox_r6_studs)
                self.state.objects.push(ref_part("__ref_Torso", "rbox", vec![&sp(0.72), &sp(0.72), &sp(0.36), &sp(0.025), "2"], [0.0, 1.08 * sc, 0.0], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_Head", "rbox", vec![&sp(0.42), &sp(0.38), &sp(0.42), &sp(0.07), "3"], [0.0, 1.63 * sc, 0.0], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_LeftArm", "rbox", vec![&sp(0.34), &sp(0.72), &sp(0.34), &sp(0.025), "2"], [0.54 * sc, 1.08 * sc, 0.0], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_RightArm", "rbox", vec![&sp(0.34), &sp(0.72), &sp(0.34), &sp(0.025), "2"], [-0.54 * sc, 1.08 * sc, 0.0], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_LeftLeg", "rbox", vec![&sp(0.34), &sp(0.72), &sp(0.34), &sp(0.025), "2"], [0.18 * sc, 0.36 * sc, 0.0], [0.0; 3]));
                self.state.objects.push(ref_part("__ref_RightLeg", "rbox", vec![&sp(0.34), &sp(0.72), &sp(0.34), &sp(0.025), "2"], [-0.18 * sc, 0.36 * sc, 0.0], [0.0; 3]));
            }
            other => return Err(format!("unknown ref_rig '{}' (use roblox_r6 | roblox_r15 | clear | fit)", other)),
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
