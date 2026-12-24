// AI-Native Animation Superpowers: BVH Mocap Import, ARKit15 Lip-Sync, Space Switching, Morph Drivers

use std::fs;

use crate::anim::bvh::{import_bvh_to_clip, parse_bvh, rig_from_bvh};
use crate::anim::lipsync::generate_lipsync_keys;
use crate::anim::AnimClip;
use crate::math::{mat4_to_quat_trans, quat_to_euler_deg, Mat4};
use crate::mesh::morph_pack::generate_arkit15_morphs;
use super::{MorphDef, MorphDriverDef, SceneEngine, SpaceSwitchKey};

impl SceneEngine {
    /// `import_bvh <rig> <clip> <path.bvh> [scale=auto|0.01] [fps=30] [simplify=0.8] [new_rig=0|1]`
    pub(super) fn cmd_import_bvh(&mut self, args: &[String]) -> Result<(), String> {
        if self.restrict_fs_import {
            return Err("import_bvh disabled in restricted mode".into());
        }
        if args.len() < 3 {
            return Err("usage: import_bvh <rig> <clip> <path.bvh> [scale=auto|0.01] [fps=30] [simplify=0.8] [new_rig=0|1]".into());
        }
        let rig_id = &args[0];
        let clip_name = &args[1];
        let path = &args[2];

        let mut pos_scale: Option<f32> = None;
        let mut target_fps: f32 = 30.0;
        let mut simplify_deg: f32 = 0.6;
        let mut new_rig = false;
        let mut foot_lock = false;
        let mut floor_y: Option<f32> = None;
        for tok in &args[3..] {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "scale" | "s" => {
                        if !v.eq_ignore_ascii_case("auto") {
                            if let Ok(sv) = v.parse::<f32>() {
                                pos_scale = Some(sv);
                            }
                        }
                    }
                    "fps" => {
                        if let Ok(fv) = v.parse::<f32>() {
                            target_fps = fv.clamp(5.0, 120.0);
                        }
                    }
                    "simplify" | "tol" => {
                        if let Ok(sv) = v.parse::<f32>() {
                            simplify_deg = sv.max(0.0);
                        }
                    }
                    "new_rig" | "create_rig" => {
                        new_rig = v == "1" || v.eq_ignore_ascii_case("true");
                    }
                    "foot_lock" | "footlock" => {
                        foot_lock = v == "1" || v.eq_ignore_ascii_case("true");
                    }
                    "floor" | "floor_y" => {
                        floor_y = v.parse::<f32>().ok();
                    }
                    _ => {}
                }
            }
        }

        let raw = fs::read_to_string(path)
            .map_err(|e| format!("import_bvh: cannot read '{}': {}", path, e))?;
        let bvh = parse_bvh(&raw)?;

        if new_rig || !self.state.rigs.contains_key(rig_id) {
            let sc = pos_scale.unwrap_or(0.01);
            let built = rig_from_bvh(rig_id, &bvh, sc);
            self.state.rigs.insert(rig_id.clone(), built);
        }
        let rig = self
            .state
            .rigs
            .get(rig_id)
            .ok_or_else(|| format!("rig '{}' not found", rig_id))?
            .clone();

        let (clip, mapped) = import_bvh_to_clip(&bvh, &rig, clip_name, pos_scale, target_fps, simplify_deg);
        if mapped == 0 {
            return Err(format!("import_bvh: 0 BVH joints matched rig '{}'", rig_id));
        }
        let dur = clip.duration;
        self.state.clips.insert(clip_name.clone(), clip);
        self.state.timeline.active_clip = clip_name.clone();
        self.state.timeline.duration = dur;
        if foot_lock {
            let mut fl_args = vec![rig_id.clone()];
            if let Some(fy) = floor_y {
                fl_args.push(format!("y={:.4}", fy));
            }
            let _ = self.cmd_foot_lock(&fl_args);
        }
        Ok(())
    }

    /// `lipsync <obj> <clip> "<text>" [t0=0 dur=2.0 amp=0.85 blink=1 brow=0.35]`
    pub(super) fn cmd_lipsync(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 3 {
            return Err("usage: lipsync <obj> <clip> \"<text>\" [t0=0 dur=2.0 amp=0.85 blink=1 brow=0.35]".into());
        }
        let obj_id = &args[0];
        let clip_name = &args[1];
        let text = &args[2];

        let mut t0 = 0.0f32;
        let mut dur = ((text.chars().filter(|c| c.is_alphanumeric()).count() as f32) * 0.11).clamp(0.6, 12.0);
        let mut amp = 0.85f32;
        let mut auto_blink = true;
        let mut brow = 0.35f32;
        for tok in &args[3..] {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "t0" | "start" => { if let Ok(x) = v.parse::<f32>() { t0 = x.max(0.0); } }
                    "dur" | "duration" => { if let Ok(x) = v.parse::<f32>() { dur = x.max(0.2); } }
                    "amp" | "strength" => { if let Ok(x) = v.parse::<f32>() { amp = x; } }
                    "blink" => { auto_blink = v != "0" && !v.eq_ignore_ascii_case("false"); }
                    "brow" => { if let Ok(x) = v.parse::<f32>() { brow = x.clamp(0.0, 1.0); } }
                    _ => {}
                }
            }
        }

        // Auto-install ARKit15 morph pack on obj if jaw_open is missing
        let oi = self
            .state
            .objects
            .iter()
            .position(|o| o.id == *obj_id)
            .ok_or_else(|| format!("lipsync: object '{}' not found", obj_id))?;
        let has_jaw = self.state.objects[oi].morphs.iter().any(|m| m.name == "jaw_open");
        if !has_jaw {
            let mesh = self.get_object_mesh(&self.state.objects[oi]);
            let pack = generate_arkit15_morphs(&mesh);
            let obj = &mut self.state.objects[oi];
            for (name, deltas) in pack {
                if !obj.morphs.iter().any(|m| m.name == name) {
                    obj.morphs.push(MorphDef {
                        name,
                        kind: "arkit15".into(),
                        amount: 1.0,
                        weight: 0.0,
                        deltas: Some(deltas),
                    });
                }
            }
        }

        let clip = self
            .state
            .clips
            .entry(clip_name.clone())
            .or_insert_with(|| AnimClip::new(clip_name, (t0 + dur).max(self.state.timeline.duration)));
        let beats = generate_lipsync_keys(clip, obj_id, text, t0, dur, amp, auto_blink, brow);
        if beats == 0 {
            return Err("lipsync: empty dialogue text".into());
        }
        self.state.timeline.active_clip = clip_name.clone();
        self.state.timeline.duration = self.state.timeline.duration.max(clip.duration);
        Ok(())
    }

    /// `space_switch <obj> <t> <world|objId|rig:bone> [keep=1|0]` | `space_switch clear <obj|all>`
    pub(super) fn cmd_space_switch(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: space_switch <obj> <t> <world|objId|rig:bone> [keep=1|0] | space_switch clear <obj|all>".into());
        }
        if args[0].eq_ignore_ascii_case("clear") {
            let tgt = &args[1];
            if tgt == "all" || tgt == "*" {
                self.state.space_switches.clear();
            } else {
                self.state.space_switches.retain(|s| s.obj_id != *tgt);
            }
            return Ok(());
        }
        if args.len() < 3 {
            return Err("usage: space_switch <obj> <t> <world|objId|rig:bone> [keep=1|0]".into());
        }
        let obj_id = &args[0];
        if !self.state.objects.iter().any(|o| o.id == *obj_id) {
            return Err(format!("space_switch: object '{}' not found", obj_id));
        }
        let time = args[1]
            .parse::<f32>()
            .map_err(|_| format!("space_switch: invalid time '{}'", args[1]))?
            .max(0.0);
        let parent = args[2].clone();
        let mut keep = true;
        let mut explicit_off: Option<[f32; 3]> = None;
        let mut explicit_rot: Option<[f32; 3]> = None;
        for tok in &args[3..] {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "keep" => keep = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "off" | "pos" | "offset" => explicit_off = Some(super::eval::parse_vec3(v)),
                    "rot" | "r" => explicit_rot = Some(super::eval::parse_vec3(v)),
                    _ => {}
                }
            } else if tok.eq_ignore_ascii_case("snap") {
                keep = false;
            }
        }

        let (offset_pos, offset_rot) = if explicit_off.is_some() || explicit_rot.is_some() {
            (explicit_off.unwrap_or([0.0; 3]), explicit_rot.unwrap_or([0.0; 3]))
        } else if keep {
            let cur_world = self.world_matrix_at(obj_id, time);
            let new_parent_world = if parent == "world" || parent == "none" {
                Mat4::identity()
            } else if let Some((rid, bname)) = parent.split_once(':') {
                let clip = self.active_clip();
                self.state
                    .rigs
                    .get(rid)
                    .and_then(|rig| {
                        rig.bone_index(bname)
                            .map(|bi| rig.compute_pose_matrices(clip, time).0[bi])
                    })
                    .ok_or_else(|| format!("space_switch: rig bone '{}' not found", parent))?
            } else {
                if !self.state.objects.iter().any(|o| o.id == parent) {
                    return Err(format!("space_switch: parent '{}' not found", parent));
                }
                self.world_matrix_at(&parent, time)
            };
            let rel = new_parent_world.inverse().mul(cur_world);
            let (q, p) = mat4_to_quat_trans(rel);
            (p, quat_to_euler_deg(q))
        } else {
            ([0.0, 0.0, 0.0], [0.0, 0.0, 0.0])
        };

        self.state
            .space_switches
            .retain(|s| !(s.obj_id == *obj_id && (s.time - time).abs() < 1e-4));
        self.state.space_switches.push(SpaceSwitchKey {
            obj_id: obj_id.clone(),
            time,
            parent,
            offset_pos,
            offset_rot,
        });
        self.state.space_switches.sort_by(|a, b| {
            a.time
                .partial_cmp(&b.time)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(())
    }

    /// `driver <obj> morph:<name> from <rig:bone> <rx|ry|rz> [min=0 max=90 w0=0 w1=1]` | `driver clear <obj|all>`
    pub(super) fn cmd_driver(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: driver <obj> morph:<name> from <rig:bone> <rx|ry|rz> [min=0 max=90 w0=0 w1=1] | driver clear <obj|all>".into());
        }
        if args[0].eq_ignore_ascii_case("clear") {
            let tgt = &args[1];
            if tgt == "all" || tgt == "*" {
                self.state.drivers.clear();
            } else {
                self.state.drivers.retain(|d| d.obj_id != *tgt);
            }
            return Ok(());
        }
        if args.len() < 5 {
            return Err("usage: driver <obj> morph:<name> from <rig:bone> <rx|ry|rz> [min=0 max=90 w0=0 w1=1]".into());
        }
        let obj_id = &args[0];
        let morph_name = args[1]
            .strip_prefix("morph:")
            .unwrap_or(&args[1])
            .to_string();
        let src_idx = if args[2].eq_ignore_ascii_case("from") { 3 } else { 2 };
        let src_ref = args
            .get(src_idx)
            .ok_or("driver: missing <rig:bone> source")?;
        let (rig_id, bone_raw) = src_ref
            .split_once(':')
            .ok_or("driver: source must be <rig:bone>")?;
        let rig = self
            .state
            .rigs
            .get(rig_id)
            .ok_or_else(|| format!("driver: rig '{}' not found", rig_id))?;
        let bone_name = rig
            .canonical_bone_name(bone_raw)
            .ok_or_else(|| format!("driver: bone '{}' not found in rig '{}'", bone_raw, rig_id))?
            .to_string();

        let axis_tok = args.get(src_idx + 1).map(|s| s.as_str()).unwrap_or("rx");
        let axis: u8 = match axis_tok.to_ascii_lowercase().as_str() {
            "rx" | "x" => 0,
            "ry" | "y" => 1,
            "rz" | "z" => 2,
            _ => return Err(format!("driver: unknown axis '{}' (use rx|ry|rz)", axis_tok)),
        };

        let mut min_deg = 0.0f32;
        let mut max_deg = 90.0f32;
        let mut w0 = 0.0f32;
        let mut w1 = 1.0f32;
        for tok in args.get(src_idx + 2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                if let Ok(val) = v.parse::<f32>() {
                    match k.to_ascii_lowercase().as_str() {
                        "min" | "from" => min_deg = val,
                        "max" | "to" => max_deg = val,
                        "w0" => w0 = val,
                        "w1" | "amp" => w1 = val,
                        _ => {}
                    }
                }
            }
        }

        self.state
            .drivers
            .retain(|d| !(d.obj_id == *obj_id && d.morph_name == morph_name));
        self.state.drivers.push(MorphDriverDef {
            obj_id: obj_id.clone(),
            morph_name,
            rig_id: rig_id.to_string(),
            bone_name,
            axis,
            min_deg,
            max_deg,
            w0,
            w1,
        });
        Ok(())
    }
}
