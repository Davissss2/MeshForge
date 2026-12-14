// Universal Layer-1 Utilities:
// - 3D Modeling: `origin <id|pat> center|bottom|top|left|right|front|back` (zero-jump pivot alignment)
// - Rigging: `rig_mirror <rigId> [l2r|r2l]` (symmetric bone & spring mirroring across X=0)
// - Numeric QA: `query rig [rigId|all]` and `query vfx [t=0.5]` (<2ms pre-render diagnostics)

use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Arc;

use crate::math::{Mat4, Vec3};
use crate::particles::evaluate_emitter_at;
use crate::rig::BoneDef;
use super::{cmds_ai, SceneEngine};

/// Flip a bone name between left and right naming conventions (`_l`/`_r`, `_L`/`_R`, `Left`/`Right`, `left_`/`right_`, `_l_`/`_r_`).
pub(super) fn mirror_bone_name(name: &str, l2r: bool) -> Option<String> {
    let pairs: &[(&str, &str)] = if l2r {
        &[
            ("_l", "_r"),
            ("_L", "_R"),
            (".l", ".r"),
            (".L", ".R"),
            ("Left", "Right"),
            ("left_", "right_"),
            ("_l_", "_r_"),
            ("_L_", "_R_"),
        ]
    } else {
        &[
            ("_r", "_l"),
            ("_R", "_L"),
            (".r", ".l"),
            (".R", ".L"),
            ("Right", "Left"),
            ("right_", "left_"),
            ("_r_", "_l_"),
            ("_R_", "_L_"),
        ]
    };
    for &(from, to) in pairs {
        if (from.ends_with('_') || from == "Left" || from == "Right") && name.starts_with(from) {
            return Some(format!("{}{}", to, &name[from.len()..]));
        }
        if (from.starts_with('_') || from.starts_with('.')) && !from.ends_with('_') && name.ends_with(from) {
            return Some(format!("{}{}", &name[..name.len() - from.len()], to));
        }
        if (from == "_l_" || from == "_r_" || from == "_L_" || from == "_R_") && name.contains(from) {
            return Some(name.replacen(from, to, 1));
        }
        if (from == "Left" || from == "Right") && name.contains(from) {
            return Some(name.replacen(from, to, 1));
        }
    }
    None
}

impl SceneEngine {
    /// `origin <id|pat> center|bottom|top|left|right|front|back`
    /// Shifts local mesh vertices so the chosen AABB anchor becomes local `(0,0,0)` and compensates `obj.pos`
    /// so the object stays in the exact same world position with a clean rotation pivot.
    pub(super) fn cmd_origin(&mut self, args: &[String]) -> Result<(), String> {
        let pat = args
            .first()
            .ok_or("usage: origin <id|pat> center|bottom|top|left|right|front|back")?;
        let mode = args.get(1).map(|s| s.to_lowercase()).unwrap_or_else(|| "center".into());
        let ids: Vec<String> = self
            .state
            .objects
            .iter()
            .filter(|o| cmds_ai::matches_wildcard(&o.id, pat))
            .map(|o| o.id.clone())
            .collect();
        if ids.is_empty() {
            return Err(format!("origin: no objects matching '{}'", pat));
        }
        for id in ids {
            let Some(idx) = self.state.objects.iter().position(|o| o.id == id) else {
                continue;
            };
            let mut mesh = (*self.get_object_mesh(&self.state.objects[idx])).clone();
            if mesh.positions.is_empty() {
                continue;
            }
            let (mn, mx) = mesh.bounds();
            let c = (mn + mx) * 0.5;
            let anchor = match mode.as_str() {
                "bottom" | "bot" | "-y" => Vec3::new(c.x, mn.y, c.z),
                "top" | "+y" => Vec3::new(c.x, mx.y, c.z),
                "left" | "-x" => Vec3::new(mn.x, c.y, c.z),
                "right" | "+x" => Vec3::new(mx.x, c.y, c.z),
                "front" | "+z" => Vec3::new(c.x, c.y, mx.z),
                "back" | "-z" => Vec3::new(c.x, c.y, mn.z),
                _ => c,
            };
            for p in &mut mesh.positions {
                p[0] -= anchor.x;
                p[1] -= anchor.y;
                p[2] -= anchor.z;
            }
            // Compensate object local position by `R * S * anchor` so world placement stays identical!
            let obj = &self.state.objects[idx];
            let rs = Mat4::from_trs([0.0, 0.0, 0.0], obj.rot, obj.scale);
            let delta = rs.transform_point(anchor);
            let key = format!("custom_{}", self.custom_counter);
            self.custom_counter += 1;
            self.custom_meshes.insert(key.clone(), Arc::new(mesh));
            let obj = &mut self.state.objects[idx];
            obj.kind = "custom".into();
            obj.params = vec![key];
            obj.mods.clear();
            obj.pos[0] += delta.x;
            obj.pos[1] += delta.y;
            obj.pos[2] += delta.z;
        }
        Ok(())
    }

    /// `rig_mirror <rigId> [l2r|r2l]` — symmetrically mirrors left/right custom bones & spring definitions across X=0.
    pub(super) fn cmd_rig_mirror(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: rig_mirror <rigId> [l2r|r2l]")?;
        let l2r = args
            .get(1)
            .map(|s| !s.eq_ignore_ascii_case("r2l"))
            .unwrap_or(true);
        let rig = self
            .state
            .rigs
            .get_mut(rig_id)
            .ok_or_else(|| format!("rig_mirror: unknown rig '{}'", rig_id))?;

        let src_bones = rig.bones.clone();
        let src_springs = rig.springs.clone();
        let mut mirrored_count = 0usize;

        for b in &src_bones {
            let Some(mname) = mirror_bone_name(&b.name, l2r) else {
                continue;
            };
            let mparent = b.parent.as_deref().map(|p| mirror_bone_name(p, l2r).unwrap_or_else(|| p.to_string()));
            let mbone = BoneDef {
                name: mname.clone(),
                parent: mparent,
                head: [-b.head[0], b.head[1], b.head[2]],
                tail: [-b.tail[0], b.tail[1], b.tail[2]],
                rot: [b.rot[0], -b.rot[1], -b.rot[2]],
                pos_offset: [-b.pos_offset[0], b.pos_offset[1], b.pos_offset[2]],
                scale: b.scale,
            };
            if let Some(ex) = rig.bones.iter_mut().find(|x| x.name == mname) {
                *ex = mbone;
            } else {
                rig.bones.push(mbone);
            }
            mirrored_count += 1;
        }

        for sp in &src_springs {
            let Some(mname) = mirror_bone_name(&sp.bone, l2r) else {
                continue;
            };
            if !rig.springs.iter().any(|x| x.bone == mname) {
                let mut msp = sp.clone();
                msp.bone = mname;
                rig.springs.push(msp);
            }
        }

        if mirrored_count == 0 {
            return Err(format!(
                "rig_mirror: no {} bones found on rig '{}' (expected _l/_r, Left/Right, left_/right_)",
                if l2r { "left" } else { "right" },
                rig_id
            ));
        }
        Ok(())
    }

    /// `<2 ms` numeric rig diagnostic (`meshforge query rig [rigId|all]`).
    pub(super) fn query_rig_json(&self, args: &[String]) -> Result<Value, String> {
        let filter = args.first().map(|s| s.as_str()).unwrap_or("all");
        let rigs: Vec<_> = self
            .state
            .rigs
            .values()
            .filter(|r| filter == "all" || r.id == filter)
            .collect();
        if rigs.is_empty() {
            return Ok(json!({ "ok": true, "rigs": [], "note": "No rigs in scene" }));
        }

        let mut reports = Vec::new();
        let mut all_ok = true;
        for rig in rigs {
            let bone_names: HashSet<&str> = rig.bones.iter().map(|b| b.name.as_str()).collect();
            let mut degen: Vec<String> = Vec::new();
            let mut missing_parents: Vec<String> = Vec::new();
            let mut asym_bones: Vec<String> = Vec::new();
            let mut min_y = f32::INFINITY;
            for b in &rig.bones {
                let len = (Vec3::from_arr(b.tail) - Vec3::from_arr(b.head)).len();
                if len < 1e-4 {
                    degen.push(b.name.clone());
                }
                if let Some(ref p) = b.parent {
                    if !bone_names.contains(p.as_str()) {
                        missing_parents.push(format!("{} -> {}", b.name, p));
                    }
                }
                if let Some(mir) = mirror_bone_name(&b.name, true) {
                    if !bone_names.contains(mir.as_str()) {
                        asym_bones.push(format!("{} (missing {})", b.name, mir));
                    }
                }
                min_y = min_y.min(b.head[1] + rig.origin[1]).min(b.tail[1] + rig.origin[1]);
            }
            let bound: HashSet<&str> = rig.bindings.iter().map(|s| s.as_str()).collect();
            let attached: HashSet<&str> = self
                .state
                .objects
                .iter()
                .filter(|o| {
                    o.rig_attach
                        .as_deref()
                        .and_then(|a| a.split_once(':'))
                        .map(|(rid, _)| rid == rig.id)
                        .unwrap_or(false)
                })
                .map(|o| o.id.as_str())
                .collect();
            let unbound: Vec<String> = self
                .state
                .objects
                .iter()
                .filter(|o| {
                    o.visible
                        && !o.is_ref
                        && !o.is_local_helper()
                        && !o.kind.starts_with("vfx_")
                        && !matches!(o.kind.as_str(), "plane" | "floor" | "terrain" | "pivot" | "empty")
                        && !bound.contains(o.id.as_str())
                        && !attached.contains(o.id.as_str())
                        && o.parent.is_none()
                })
                .map(|o| o.id.clone())
                .collect();

            let mut fix_hints: Vec<String> = Vec::new();
            if !asym_bones.is_empty() {
                fix_hints.push(format!("rig_mirror {} l2r", rig.id));
            }
            if !degen.is_empty() {
                fix_hints.push(format!("Check degenerate zero-length bones: {}", degen.join(", ")));
            }
            let ok = degen.is_empty() && missing_parents.is_empty();
            if !ok {
                all_ok = false;
            }
            reports.push(json!({
                "id": rig.id,
                "ok": ok,
                "bone_count": rig.bones.len(),
                "skin_mode": rig.skin_mode,
                "bound_count": rig.bindings.len(),
                "attached_count": attached.len(),
                "ik_chains": rig.ik_chains.len(),
                "spring_bones": rig.springs.len(),
                "rest_min_y": if min_y.is_finite() { (min_y * 1000.0).round() / 1000.0 } else { 0.0 },
                "degenerate_bones": degen,
                "missing_parents": missing_parents,
                "unmatched_left_bones": asym_bones,
                "unbound_top_objects": unbound,
                "fix_hints": fix_hints
            }));
        }
        Ok(json!({ "ok": all_ok, "rigs": reports }))
    }

    /// `<2 ms` numeric VFX pre-render audit (`meshforge query vfx [t=0.5 | times=0.1,0.3,0.6,0.9]`).
    pub(super) fn query_vfx_json(&self, args: &[String]) -> Result<Value, String> {
        let mut t = self.state.timeline.time;
        let mut multi_times: Vec<f32> = Vec::new();
        for a in args {
            if let Some(v) = a.strip_prefix("times=") {
                for part in v.split(',') {
                    if let Ok(tv) = part.trim().parse::<f32>() {
                        multi_times.push(tv.max(0.0));
                    }
                }
            } else if let Some(v) = a.strip_prefix("t=").or_else(|| a.strip_prefix("time=")) {
                if let Ok(tv) = v.parse::<f32>() {
                    t = tv.max(0.0);
                }
            }
        }
        let dur = self.state.timeline.duration.max(0.01);
        let used_stacks: HashSet<&str> = self
            .state
            .materials
            .values()
            .filter_map(|m| m.vfx.as_deref())
            .chain(self.state.emitters.iter().filter_map(|e| e.vfx.as_deref()))
            .collect();
        let unlinked_stacks: Vec<String> = self
            .state
            .vfx_stacks
            .keys()
            .filter(|k| !used_stacks.contains(k.as_str()))
            .cloned()
            .collect();

        let eval_t = if !multi_times.is_empty() { multi_times[0] } else { t };
        let mut total_active_particles = 0usize;
        let mut out_of_timeline = Vec::new();
        let mut whiteout_risk = Vec::new();
        let mut emitter_rows = Vec::new();
        for em in &self.state.emitters {
            let active = evaluate_emitter_at(em, eval_t, em.pos).len();
            total_active_particles += active;
            if em.start_time > dur + 1e-4 {
                out_of_timeline.push(format!("{} (t0={:.2} > dur={:.2})", em.id, em.start_time, dur));
            }
            if em.blend.eq_ignore_ascii_case("add") && em.intensity * (active as f32).sqrt() > 28.0 {
                whiteout_risk.push(format!("{} (add i={:.1} x {} active)", em.id, em.intensity, active));
            }
            emitter_rows.push(json!({
                "id": em.id,
                "enabled": em.enabled,
                "active_at_t": active,
                "count": em.count,
                "blend": em.blend,
                "t0": em.start_time,
                "t1": em.end_time,
                "floor_y": em.floor_y,
                "radial": em.radial_speed
            }));
        }

        let timeline_samples: Vec<Value> = multi_times
            .iter()
            .map(|&st| {
                let mut part_n = 0usize;
                let mut frame_wo = 0usize;
                for em in &self.state.emitters {
                    let act = evaluate_emitter_at(em, st, em.pos).len();
                    part_n += act;
                    if em.blend.eq_ignore_ascii_case("add") && em.intensity * (act as f32).sqrt() > 28.0 {
                        frame_wo += 1;
                    }
                }
                let vis_vfx = self
                    .state
                    .objects
                    .iter()
                    .filter(|o| {
                        o.visible
                            && (o.kind.starts_with("vfx_") || o.kind == "ribbon_curve" || o.kind == "motion_trail")
                            && !self.is_object_hidden_by_opacity_at(o, st)
                    })
                    .count();
                json!({
                    "t": (st * 1000.0).round() / 1000.0,
                    "active_particles": part_n,
                    "active_vfx_objs": vis_vfx,
                    "whiteout_risk_count": frame_wo
                })
            })
            .collect();

        let vfx_objects = self
            .state
            .objects
            .iter()
            .filter(|o| o.visible && (o.kind.starts_with("vfx_") || o.kind == "ribbon_curve" || o.kind == "motion_trail"))
            .count();

        let burn_occ = crate::render::vfx_qa::compute_vfx_burn_and_occlusion(self, eval_t);
        if burn_occ.occlusion_alert {
            whiteout_risk.push(format!(
                "Hero character occluded {:.1}% (>25%) by additive VFX at t={:.2}s: {:?}",
                burn_occ.char_occlusion_pct, eval_t, burn_occ.culprits
            ));
        }
        if burn_occ.whiteout_alert {
            whiteout_risk.push(format!(
                "HDR #FFFFFF whiteout burn detected (>12%): char={:.1}%, frame={:.1}% at t={:.2}s",
                burn_occ.char_whiteout_pct, burn_occ.frame_whiteout_pct, eval_t
            ));
        }

        let mut fix_hints: Vec<String> = Vec::new();
        if !out_of_timeline.is_empty() {
            fix_hints.push("Adjust emitter t0= or extend timeline dur=".into());
        }
        if burn_occ.occlusion_alert {
            fix_hints.push("Offset additive VFX away from hero silhouette or lower `o=`/`ei=` so character occlusion stays <= 25%.".into());
        }
        if burn_occ.whiteout_alert {
            fix_hints.push("Set `post bloom_clamp=1.15 streaks_falloff=1.6` or reduce overlapping emissive intensities so #FFFFFF burn stays <= 12%.".into());
        } else if !whiteout_risk.is_empty() {
            fix_hints.push("Lower additive emitter i= or switch outer layers to blend=alpha to prevent whiteout".into());
        }
        let ok = out_of_timeline.is_empty() && whiteout_risk.is_empty() && !burn_occ.occlusion_alert && !burn_occ.whiteout_alert;
        Ok(json!({
            "ok": ok,
            "time": eval_t,
            "timeline_dur": dur,
            "vfx_objects": vfx_objects,
            "vfx_stacks": self.state.vfx_stacks.len(),
            "unlinked_stacks": unlinked_stacks,
            "emitters": emitter_rows,
            "total_active_particles_at_t": total_active_particles,
            "timeline_samples": timeline_samples,
            "out_of_timeline_emitters": out_of_timeline,
            "whiteout_risk": whiteout_risk,
            "char_occlusion_pct": burn_occ.char_occlusion_pct,
            "char_whiteout_pct": burn_occ.char_whiteout_pct,
            "frame_whiteout_pct": burn_occ.frame_whiteout_pct,
            "occlusion_alert": burn_occ.occlusion_alert,
            "whiteout_alert": burn_occ.whiteout_alert,
            "fix_hints": fix_hints
        }))
    }

    /// Blender-Compositor-grade Post-FX command:
    /// `post [clear] [streaks=0..3] [star=0..3] [thresh=0.85] [chroma=0..2] [radial_blur=0..1] [center=0.5,0.5] [vignette=0..1] [sat=1.0] [contrast=1.0]`
    pub(super) fn cmd_post(&mut self, args: &[String]) -> Result<(), String> {
        for tok in args {
            let low = tok.to_lowercase();
            if low == "clear" || low == "reset" || low == "off" || low == "none" {
                self.state.post = super::types::PostFxDef::default();
                continue;
            }
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "streaks" | "glare" | "anamorphic" => {
                        self.state.post.glare_streaks = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 3.0);
                    }
                    "star" | "star_glare" => {
                        self.state.post.glare_star = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 3.0);
                    }
                    "thresh" | "threshold" | "glare_thresh" => {
                        self.state.post.glare_thresh = v.parse::<f32>().unwrap_or(0.85).clamp(0.15, 4.0);
                    }
                    "chroma" | "ca" | "aberration" => {
                        self.state.post.chroma = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 2.0);
                    }
                    "radial_blur" | "rblur" | "zoom_blur" => {
                        self.state.post.radial_blur = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0);
                    }
                    "center" | "blur_center" => {
                        let pts: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                        if pts.len() >= 2 {
                            self.state.post.blur_center = [pts[0].clamp(0.0, 1.0), pts[1].clamp(0.0, 1.0)];
                        }
                    }
                    "vignette" | "vig" => {
                        self.state.post.vignette = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0);
                    }
                    "sat" | "saturation" | "vibrance" => {
                        self.state.post.saturation = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 2.0);
                    }
                    "contrast" | "con" => {
                        self.state.post.contrast = v.parse::<f32>().unwrap_or(1.0).clamp(0.5, 1.8);
                    }
                    "bloom_clamp" | "bclamp" | "hdr_clamp" => {
                        self.state.post.bloom_clamp = v.parse::<f32>().unwrap_or(1.65).clamp(0.2, 8.0);
                    }
                    "streaks_falloff" | "streak_falloff" | "falloff" => {
                        self.state.post.streaks_falloff = v.parse::<f32>().unwrap_or(1.0).clamp(0.25, 4.0);
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
}
