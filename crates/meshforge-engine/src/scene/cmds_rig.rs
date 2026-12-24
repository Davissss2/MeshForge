use crate::anim::{blend_clips, build_rig_anim_preset_for, AnimClip};
use crate::math::Vec3;
use crate::particles::EmitterDef;
use crate::rig::{solve_two_bone_ik_pole, BoneDef, RigDef};
use super::{MorphDef, SceneEngine, SceneObject, SocketDef};
use super::eval::{parse_scale3, parse_vec3};

impl SceneEngine {
    // --- Timeline, Keyframe Animation & Clips ---
    pub(super) fn cmd_timeline(&mut self, args: &[String]) -> Result<(), String> {
        for tok in args {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "t" | "time" => self.state.timeline.time = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "dur" | "duration" => self.state.timeline.duration = v.parse::<f32>().unwrap_or(2.4).max(0.1),
                    "fps" => self.state.timeline.fps = v.parse::<f32>().unwrap_or(30.0).clamp(5.0, 120.0),
                    "loop" => self.state.timeline.looping = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "clip" => self.state.timeline.active_clip = v.to_string(),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    pub(super) fn cmd_clip(&mut self, args: &[String]) -> Result<(), String> {
        let name = args.first().ok_or("usage: clip <name> [dur=2.4] | clip del <name>")?.clone();
        if name == "del" {
            if let Some(target) = args.get(1) {
                self.state.clips.remove(target);
            }
            return Ok(());
        }
        let mut dur = self.state.timeline.duration;
        for tok in &args[1..] {
            if let Some((k, v)) = tok.split_once('=') {
                if k == "dur" || k == "duration" {
                    dur = v.parse::<f32>().unwrap_or(2.4).max(0.1);
                }
            }
        }
        let clip = self.state.clips.entry(name.clone()).or_insert_with(|| AnimClip::new(&name, dur));
        clip.duration = dur;
        self.state.timeline.active_clip = name;
        self.state.timeline.duration = dur;
        Ok(())
    }

    pub(super) fn resolve_rig_target(&self, raw: &str) -> String {
        if let Some((rid, bname)) = raw.split_once(':') {
            if let Some(rig) = self.state.rigs.get(rid) {
                if let Some(canon) = rig.canonical_bone_name(bname) {
                    return format!("{}:{}", rid, canon);
                }
            }
        }
        raw.to_string()
    }

    fn is_key_prop(s: &str) -> bool {
        let low = s.to_lowercase();
        let base = low.trim_end_matches("+=");
        matches!(
            base,
            "pos" | "p" | "rot" | "r" | "scale" | "s"
                | "pos.x" | "pos.y" | "pos.z" | "p.x" | "p.y" | "p.z"
                | "rot.x" | "rot.y" | "rot.z" | "r.x" | "r.y" | "r.z"
                | "scale.x" | "scale.y" | "scale.z" | "s.x" | "s.y" | "s.z"
                | "dpos" | "dp" | "dpos.x" | "dpos.y" | "dpos.z" | "dp.x" | "dp.y" | "dp.z"
                | "drot" | "dr" | "drot.x" | "drot.y" | "drot.z" | "dr.x" | "dr.y" | "dr.z"
                | "dscale" | "ds" | "dscale.x" | "dscale.y" | "dscale.z" | "ds.x" | "ds.y" | "ds.z"
                | "width" | "w" | "target" | "fov" | "roll"
                | "emissive" | "e" | "em" | "opacity" | "o" | "alpha" | "vis" | "visible"
                | "clip_u" | "uclip" | "reveal" | "reveal_u" | "wipe" | "wipe_u"
                | "color" | "c" | "col" | "intensity" | "i" | "ei" | "weight" | "wt" | "clear" | "all"
                | "streaks" | "star" | "thresh" | "chroma" | "radial_blur" | "vignette" | "sat" | "contrast" | "center"
                | "rate" | "speed" | "size" | "turb"
        ) || base.starts_with("morph:")
    }

    fn expand_key_targets(&self, raw_target: &str) -> Result<Vec<String>, String> {
        // 1. Named selection group (`@red_fx`)
        if let Some(gname) = raw_target.strip_prefix('@') {
            let members = self.state.groups.get(gname)
                .ok_or_else(|| format!("group '@{}' not found (define with `group @{} id1 id2...`)", gname, gname))?;
            if members.is_empty() {
                return Err(format!("group '@{}' is empty", gname));
            }
            return Ok(members.clone());
        }
        // 2. Wildcard pattern (`red_ribbon_*`, `mat:glow_*`, `light:*`)
        if raw_target.contains('*') {
            let mut matched = Vec::new();
            if let Some(mpat) = raw_target.strip_prefix("mat:") {
                for mid in self.state.materials.keys() {
                    if super::cmds_ai::matches_wildcard(mid, mpat) {
                        matched.push(format!("mat:{}", mid));
                    }
                }
            } else if let Some(lpat) = raw_target.strip_prefix("light:") {
                for l in &self.state.lights {
                    if super::cmds_ai::matches_wildcard(&l.id, lpat) {
                        matched.push(format!("light:{}", l.id));
                    }
                }
            } else {
                for o in &self.state.objects {
                    if super::cmds_ai::matches_wildcard(&o.id, raw_target) {
                        matched.push(o.id.clone());
                    }
                }
            }
            if matched.is_empty() {
                return Err(format!("key wildcard '{}' matched 0 targets in scene", raw_target));
            }
            return Ok(matched);
        }
        // 3. Direct target with strict existence validation!
        let resolved = self.resolve_rig_target(raw_target);
        if resolved == "cam" || resolved == "post" {
            return Ok(vec![resolved]);
        }
        if let Some(eid) = resolved.strip_prefix("emitter:") {
            if self.state.emitters.iter().any(|e| e.id == eid) {
                return Ok(vec![resolved]);
            }
            return Err(format!("key target emitter 'emitter:{}' not found in scene", eid));
        }
        if let Some(mid) = resolved.strip_prefix("mat:") {
            if self.state.materials.contains_key(mid) {
                return Ok(vec![resolved]);
            }
            return Err(format!("key target material 'mat:{}' not found in scene", mid));
        }
        if let Some(lid) = resolved.strip_prefix("light:") {
            if self.state.lights.iter().any(|l| l.id == lid) {
                return Ok(vec![resolved]);
            }
            return Err(format!("key target light 'light:{}' not found in scene", lid));
        }
        if let Some((rid, rest)) = resolved.split_once(':') {
            if let Some(rig) = self.state.rigs.get(rid) {
                if rest.starts_with("ik:") || rig.bone_index(rest).is_some() {
                    return Ok(vec![resolved]);
                }
                return Err(format!("key target bone '{}:{}' not found on rig '{}'", rid, rest, rid));
            }
            return Err(format!("key target rig '{}' not found in scene", rid));
        }
        if self.state.objects.iter().any(|o| o.id == resolved) {
            return Ok(vec![resolved]);
        }
        if self.state.emitters.iter().any(|e| e.id == resolved) {
            return Ok(vec![resolved]);
        }
        if self.state.lights.iter().any(|l| l.id == resolved) {
            return Ok(vec![format!("light:{}", resolved)]);
        }
        Err(format!("key target '{}' not found in scene (check object/emitter/light ID or wildcard)", raw_target))
    }

    pub(super) fn cmd_group(&mut self, args: &[String]) -> Result<(), String> {
        let raw_name = args.first().ok_or("usage: group <@name> <id1|pat> [id2...]")?;
        let gname = raw_name.trim_start_matches('@').to_string();
        if gname.is_empty() {
            return Err("missing group name".into());
        }
        let mut members: Vec<String> = Vec::new();
        for tok in args.get(1..).unwrap_or(&[]) {
            if tok.contains('*') {
                for o in &self.state.objects {
                    if super::cmds_ai::matches_wildcard(&o.id, tok) && !members.contains(&o.id) {
                        members.push(o.id.clone());
                    }
                }
            } else if !members.contains(tok) {
                members.push(tok.clone());
            }
        }
        if members.is_empty() {
            return Err(format!("group '@{}' matched 0 objects", gname));
        }
        self.state.groups.insert(gname, members);
        Ok(())
    }

    pub(super) fn cmd_cam_fov(&mut self, args: &[String]) -> Result<(), String> {
        // `cam_fov <t> <fov> [dur=0.12] [ease=expo_out]`
        let t: f32 = args.first().ok_or("usage: cam_fov <time> <fov> [dur=0.12] [ease=expo_out]")?.parse().map_err(|_| "invalid time")?;
        let fov: f32 = args.get(1).ok_or("missing fov")?.parse().map_err(|_| "invalid fov")?;
        let mut dur = 0.12f32;
        let mut ease = "expo_out".to_string();
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "dur" | "d" => if let Ok(x) = v.parse::<f32>() { dur = x.clamp(0.02, 2.0); },
                    "ease" | "e" => ease = v.to_lowercase(),
                    _ => {}
                }
            } else if let Ok(x) = tok.parse::<f32>() {
                dur = x.clamp(0.02, 2.0);
            }
        }
        let cname = self.state.timeline.active_clip.clone();
        let def_dur = self.state.timeline.duration;
        let clip = self.state.clips.entry(cname).or_insert_with(|| AnimClip::new(&self.state.timeline.active_clip, def_dur));
        clip.set_key("cam", "fov", t, [fov.clamp(15.0, 120.0), 0.0, 0.0], &ease);
        clip.add_event(t, "cam_fov", &format!("{:.2},{:.3},{}", fov.clamp(15.0, 120.0), dur, ease));
        if t + dur > self.state.timeline.duration {
            self.state.timeline.duration = t + dur;
        }
        Ok(())
    }

    pub(super) fn cmd_sfx(&mut self, args: &[String]) -> Result<(), String> {
        // `sfx <t> <name> [arg]` -> adds `sfx:<name>` marker event to active clip
        let t: f32 = args.first().ok_or("usage: sfx <time> <soundName> [vol=1]")?.parse().map_err(|_| "invalid time")?;
        let name = args.get(1).ok_or("missing sound name")?;
        let arg = args.get(2..).map(|s| s.join(",")).unwrap_or_default();
        let cname = self.state.timeline.active_clip.clone();
        let def_dur = self.state.timeline.duration;
        let clip = self.state.clips.entry(cname).or_insert_with(|| AnimClip::new(&self.state.timeline.active_clip, def_dur));
        clip.add_event(t, &format!("sfx:{}", name), &arg);
        Ok(())
    }

    pub(super) fn cmd_sfx_def(&mut self, args: &[String]) -> Result<(), String> {
        // `sfx_def <name> "<sfx micro-dsl>"` -> registers custom procedural SFX recipe on the scene
        let name = args.first().ok_or("usage: sfx_def <name> \"<sfx micro-dsl>\"")?.trim();
        if name.is_empty() {
            return Err("sfx_def: empty name".into());
        }
        let dsl = args.get(1..).map(|s| s.join(" ")).unwrap_or_default();
        let clean = dsl.trim().trim_matches('"').trim_matches('\'').to_string();
        if clean.is_empty() {
            return Err("sfx_def: missing SFX Micro-DSL body".into());
        }
        // Validate recipe immediately so `meshforge lint` catches syntax mistakes!
        crate::sfx::parse_sfx_dsl(&clean)?;
        self.state.sfx_defs.insert(name.to_string(), clean);
        Ok(())
    }

    pub(super) fn cmd_key(&mut self, args: &[String]) -> Result<(), String> {
        let first = args.first().ok_or("usage: key <obj|pat|@group|rig:bone> <pos|rot|scale|width|opacity|color|intensity> <time> <val> [ease=expo_out]")?;
        if first == "del" || first == "rm" {
            let (raw_target, rest_idx) = if args.len() >= 4
                && args[1].contains(':')
                && !Self::is_key_prop(&args[2])
                && Self::is_key_prop(&args[3])
            {
                (format!("{} {}", args[1], args[2]), 3usize)
            } else {
                (args.get(1).ok_or("missing target")?.clone(), 2usize)
            };
            let targets = self.expand_key_targets(&raw_target).unwrap_or_else(|_| vec![self.resolve_rig_target(&raw_target)]);
            let prop = args.get(rest_idx).map(|s| s.as_str()).unwrap_or("all");
            let t: f32 = args.get(rest_idx + 1).ok_or("missing time")?.parse().map_err(|_| "invalid time")?;
            let cname = self.state.timeline.active_clip.clone();
            if let Some(c) = self.state.clips.get_mut(&cname) {
                for target in targets {
                    c.remove_key(&target, prop, t);
                }
            }
            return Ok(());
        }
        let (raw_target, prop_idx) = if args.len() >= 3
            && first.contains(':')
            && !Self::is_key_prop(&args[1])
            && Self::is_key_prop(&args[2])
        {
            (format!("{} {}", first, args[1]), 2usize)
        } else {
            (first.clone(), 1usize)
        };
        let targets = self.expand_key_targets(&raw_target)?;
        if args.get(prop_idx).map(|s| s.as_str()) == Some("clear") {
            let cname = self.state.timeline.active_clip.clone();
            if let Some(c) = self.state.clips.get_mut(&cname) {
                c.tracks.retain(|tr| !targets.contains(&tr.target));
            }
            return Ok(());
        }
        let raw_prop = args.get(prop_idx).ok_or("missing property pos|pos.x|pos.y|pos.z|dpos|rot|rot.x|rot.y|rot.z|drot|scale|s.x|s.y|s.z|opacity|vis|emissive|intensity|color|width|weight|fov|roll|morph:<name>")?;
        let raw_low = raw_prop.to_lowercase();
        let mut relative_plus = raw_low.ends_with("+=");
        let prop_clean = raw_low.trim_end_matches("+=");
        // Support optional standalone `+=` token (`key obj pos += 0.5 0,-3.8,0`)
        let time_idx = if args.get(prop_idx + 1).map(|s| s.as_str()) == Some("+=") {
            relative_plus = true;
            prop_idx + 2
        } else {
            prop_idx + 1
        };
        let is_vis_alias = matches!(prop_clean, "vis" | "visible");
        let is_reveal_alias = matches!(prop_clean, "reveal" | "reveal_u");
        let is_wipe_alias = matches!(prop_clean, "wipe" | "wipe_u");
        let base_prop = match prop_clean {
            "p" | "pos" => "pos",
            "p.x" | "pos.x" => "pos.x",
            "p.y" | "pos.y" => "pos.y",
            "p.z" | "pos.z" => "pos.z",
            "dp" | "dpos" => "dpos",
            "dp.x" | "dpos.x" => "dpos.x",
            "dp.y" | "dpos.y" => "dpos.y",
            "dp.z" | "dpos.z" => "dpos.z",
            "r" | "rot" => "rot",
            "r.x" | "rot.x" => "rot.x",
            "r.y" | "rot.y" => "rot.y",
            "r.z" | "rot.z" => "rot.z",
            "dr" | "drot" => "drot",
            "dr.x" | "drot.x" => "drot.x",
            "dr.y" | "drot.y" => "drot.y",
            "dr.z" | "drot.z" => "drot.z",
            "s" | "scale" => "scale",
            "s.x" | "scale.x" => "scale.x",
            "s.y" | "scale.y" => "scale.y",
            "s.z" | "scale.z" => "scale.z",
            "ds" | "dscale" => "dscale",
            "ds.x" | "dscale.x" => "dscale.x",
            "ds.y" | "dscale.y" => "dscale.y",
            "ds.z" | "dscale.z" => "dscale.z",
            "w" | "width" => "width",
            "ei" | "i" | "intensity" => "intensity",
            "e" | "em" | "emissive" => "emissive",
            "o" | "alpha" | "opacity" | "vis" | "visible" => "opacity",
            "clip_u" | "uclip" | "reveal" | "reveal_u" | "wipe" | "wipe_u" => "clip_u",
            "c" | "col" | "color" => "color",
            "wt" | "weight" => "weight",
            "target" => "target",
            "fov" => "fov",
            "roll" => "roll",
            "streaks" => "streaks",
            "star" => "star",
            "thresh" => "thresh",
            "chroma" => "chroma",
            "radial_blur" => "radial_blur",
            "vignette" => "vignette",
            "sat" => "sat",
            "contrast" => "contrast",
            "center" => "center",
            "rate" => "rate",
            "speed" => "speed",
            "size" => "size",
            "turb" => "turb",
            _ if prop_clean.starts_with("morph:") => raw_prop.as_str(),
            _ => return Err(format!(
                "unknown key property '{}' (valid: pos/pos.x|y|z/dpos, rot/rot.x|y|z/drot, scale/s.x|y|z/dscale, opacity/o/vis, clip_u/reveal/wipe, emissive/e, intensity/i/ei, color/c, width/w, weight/wt, target, fov, roll, streaks, star, chroma, radial_blur, vignette, sat, contrast, rate, speed, size, turb, morph:<name>)",
                raw_prop
            )),
        };
        let t: f32 = args.get(time_idx).ok_or("missing time")?.parse().map_err(|_| "invalid time")?;
        let raw_val_tok = args.get(time_idx + 1).ok_or("missing value (x,y,z | scalar | #hex)")?;
        let val_tok = if let Some(stripped) = raw_val_tok.strip_prefix("+=") {
            relative_plus = true;
            stripped
        } else {
            raw_val_tok.as_str()
        };
        let prop = if relative_plus {
            match base_prop {
                "pos" => "dpos",
                "pos.x" => "dpos.x",
                "pos.y" => "dpos.y",
                "pos.z" => "dpos.z",
                "rot" => "drot",
                "rot.x" => "drot.x",
                "rot.y" => "drot.y",
                "rot.z" => "drot.z",
                "scale" => "dscale",
                "scale.x" => "dscale.x",
                "scale.y" => "dscale.y",
                "scale.z" => "dscale.z",
                other => other,
            }
        } else {
            base_prop
        };
        let mut val = Self::parse_vec3_or_scalar(val_tok);
        if is_vis_alias {
            let v = if val[0] > 0.5 { 1.0 } else { 0.0 };
            val = [v, v, v];
        } else if is_reveal_alias {
            val = [0.0, val[0].clamp(0.0, 1.0), 0.0];
        } else if is_wipe_alias {
            val = [val[0].clamp(0.0, 1.0), 1.0, 0.0];
        } else if prop == "clip_u" && !val_tok.contains(',') {
            val = [0.0, val[0].clamp(0.0, 1.0), 0.0];
        }
        let mut ease = if is_vis_alias { "step".to_string() } else { "smooth".to_string() };
        let mut tangents: Option<[f32; 4]> = None;
        for tok in args.get(time_idx + 2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                let kl = k.to_lowercase();
                if kl == "ease" || kl == "e" || kl == "easing" {
                    ease = v.trim_matches(|c| c == '"' || c == '\'').to_lowercase();
                } else if matches!(kl.as_str(), "tan" | "tangent" | "tangents" | "bezier") {
                    tangents = Some(super::cmds_anim_ops::parse_bezier_tangents(v)?);
                }
            } else {
                let tl = tok.trim_matches(|c| c == '"' || c == '\'').to_lowercase();
                if matches!(
                    tl.as_str(),
                    "linear" | "smooth" | "spline" | "cubic_in_out" | "step" | "constant"
                        | "snap" | "ease_in" | "ease_out" | "quad_in" | "quad_out" | "quad_in_out"
                        | "expo_in" | "expo_out" | "expo_in_out" | "back_in" | "back_out" | "back_in_out"
                        | "elastic" | "elastic_out" | "bounce"
                ) {
                    ease = tl;
                }
            }
        }
        let cname = self.state.timeline.active_clip.clone();
        let def_dur = self.state.timeline.duration;
        let clip = self.state.clips.entry(cname).or_insert_with(|| AnimClip::new(&self.state.timeline.active_clip, def_dur));
        for target in targets {
            clip.set_key(&target, prop, t, val, &ease);
            if let Some(tan) = tangents {
                let p = prop.to_lowercase();
                if let Some(tr) = clip.tracks.iter_mut().find(|tr| tr.target == target && tr.prop == p) {
                    if let Some(k) = tr.keys.iter_mut().find(|k| (k.time - t.max(0.0)).abs() < 1e-4) {
                        k.tangents = Some(tan);
                    }
                }
            }
        }
        if clip.duration > self.state.timeline.duration {
            self.state.timeline.duration = clip.duration;
        }
        Ok(())
    }

    pub(super) fn cmd_anim_preset(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: anim_preset <rigId> <idle|walk|run|slash|jump|wave>")?;
        let preset = args.get(1).map(|s| s.as_str()).unwrap_or("walk");
        let bone_names: Vec<String> = self
            .state
            .rigs
            .get(rig_id)
            .ok_or_else(|| format!("rig '{}' not found", rig_id))?
            .bones
            .iter()
            .map(|b| b.name.clone())
            .collect();
        let clip = build_rig_anim_preset_for(rig_id, preset, &bone_names);
        let dur = clip.duration;
        let cname = clip.name.clone();
        self.state.clips.insert(cname.clone(), clip);
        self.state.timeline.active_clip = cname;
        self.state.timeline.duration = dur;
        Ok(())
    }

    /// DSL: `import_poses <rigId> <clipName> '<poses_json_or_file_path>'`
    /// Imports keyframe poses from inline JSON or fwjelaa `out/<Name>.json` path directly into active clip,
    /// normalizing spaced limb names (`Right Arm` -> `RightArm`, `Handle` -> `ref_tool`) and importing markers as timeline events.
    pub(super) fn cmd_import_poses(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: import_poses <rigId> <clipName> '<poses_json_or_path>'")?;
        let clip_name = args.get(1).ok_or("missing clipName")?;
        let raw_or_path = args.get(2).ok_or("missing poses_json string or .json file path")?;
        let eff_rig = if self.state.rigs.contains_key(rig_id) {
            rig_id.clone()
        } else if rig_id.eq_ignore_ascii_case("r6") || rig_id.eq_ignore_ascii_case("roblox_r6") {
            let _ = self.exec("preset roblox_r6");
            self.state.rigs.keys().next().cloned().unwrap_or_else(|| "r6_noob".into())
        } else if rig_id.eq_ignore_ascii_case("r15") || rig_id.eq_ignore_ascii_case("roblox_r15") {
            let _ = self.exec("preset roblox_r15");
            self.state.rigs.keys().next().cloned().unwrap_or_else(|| "r15_hero".into())
        } else {
            return Err(format!("rig '{}' not found (load e.g. `preset roblox_r6` first)", rig_id));
        };
        let (clip, meta) = crate::anim::import_poses_from_json_ex(clip_name, &eff_rig, raw_or_path)?;
        let dur = clip.duration;
        self.state.clips.insert(clip_name.clone(), clip);
        self.state.timeline.active_clip = clip_name.clone();
        self.state.timeline.duration = dur;
        self.state.timeline.time = 0.0;
        if let Some(lp) = meta.looping {
            self.state.timeline.looping = lp;
        }
        // Auto-attach a matching `ref_tool` when fwjelaa JSON animates `Handle` or declares `props`
        if (meta.has_ref_tool_track || !meta.props.is_empty())
            && !self.state.objects.iter().any(|o| o.id == "ref_tool" || o.id.starts_with("__ref_tool_"))
        {
            let prop_style = meta.props.first().map(|s| s.to_ascii_lowercase()).unwrap_or_else(|| "sword".into());
            let _ = self.exec(&format!("ref_tool {}", prop_style));
        }
        Ok(())
    }

    pub(super) fn cmd_clip_blend(&mut self, args: &[String]) -> Result<(), String> {
        let out_name = args.first().ok_or("usage: clip_blend <outName> <baseClip> <overlayClip> [mask=upper_body|lower_body|all] [w=1.0]")?.clone();
        let base_name = args.get(1).ok_or("missing baseClip")?;
        let over_name = args.get(2).ok_or("missing overlayClip")?;
        let mut mask = "upper_body".to_string();
        let mut weight = 1.0f32;
        for tok in args.get(3..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "mask" | "m" => mask = v.to_lowercase(),
                    "w" | "weight" => weight = v.parse().unwrap_or(1.0),
                    _ => {}
                }
            }
        }
        let base = self.state.clips.get(base_name).cloned().ok_or_else(|| format!("clip '{}' not found", base_name))?;
        let over = self.state.clips.get(over_name).cloned().ok_or_else(|| format!("clip '{}' not found", over_name))?;
        let blended = blend_clips(&out_name, &base, &over, &mask, weight);
        let dur = blended.duration;
        self.state.clips.insert(out_name.clone(), blended);
        self.state.timeline.active_clip = out_name;
        self.state.timeline.duration = dur;
        Ok(())
    }

    // --- Character Rigging, Auto-Skinning & 2-Bone IK ---
    pub(super) fn cmd_rig(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: rig <id> humanoid|r6|r15|mixamo|quadruped|dragon|winged|serpent|mech|auto_fit|skin|root_motion|bone ...")?.clone();
        let sub = args.get(1).map(|s| s.to_lowercase()).unwrap_or_else(|| "humanoid".into());
        match sub.as_str() {
            "empty" | "custom" | "skinned" => {
                let mut origin = [0.0f32; 3];
                for tok in &args[2..] {
                    if let Some(rest) = tok.strip_prefix('@') { origin = parse_vec3(rest); }
                }
                self.state.rigs.insert(id.clone(), RigDef::empty(&id, origin));
                Ok(())
            }
            "humanoid" | "biped" | "r6" | "roblox_r6" | "r15" | "roblox" | "mixamo" | "quadruped" | "quad"
            | "dragon" | "winged" | "serpent" | "tentacle" | "mech" => {
                let mut h = match sub.as_str() {
                    s if s.starts_with("quad") => 1.1f32,
                    "dragon" | "winged" | "mech" => 2.4f32,
                    "serpent" | "tentacle" => 2.8f32,
                    _ => 1.8f32,
                };
                let mut origin = [0.0f32; 3];
                for tok in &args[2..] {
                    if let Some(rest) = tok.strip_prefix('@') { origin = parse_vec3(rest); }
                    else if let Some((k, v)) = tok.split_once('=') {
                        if k == "h" || k == "height" || k == "len" { h = v.parse().unwrap_or(h); }
                    } else if let Ok(v) = tok.parse::<f32>() {
                        h = v;
                    }
                }
                let rig = match sub.as_str() {
                    "r6" | "roblox_r6" => RigDef::r6(&id, h, origin),
                    "r15" | "roblox" => RigDef::r15(&id, h, origin),
                    "mixamo" => RigDef::mixamo(&id, h, origin),
                    "dragon" | "winged" => RigDef::dragon(&id, h, origin),
                    "serpent" | "tentacle" => RigDef::serpent(&id, h, origin),
                    "mech" => RigDef::mech(&id, h, origin),
                    s if s.starts_with("quad") => RigDef::quadruped(&id, h, origin),
                    _ => RigDef::humanoid(&id, h, origin),
                };
                self.state.rigs.insert(id.clone(), rig);
                // Auto-register named sockets for Roblox R6/R15 rigs (`@r6:RightHand`, `@r6:LeftHand`, `@r6:Chest`, `@r6:Head`, `@r6:Feet`, `@r6:Root`)
                let s = h / 1.8;
                let auto_sockets: Vec<(&str, &str, [f32; 3])> = match sub.as_str() {
                    "r6" | "roblox_r6" => vec![
                        ("@r6:RightHand", "Right Arm", [0.0, -0.34 * s, 0.08 * s]),
                        ("@r6:LeftHand",  "Left Arm",  [0.0, -0.34 * s, 0.08 * s]),
                        ("@r6:Chest",     "Torso",     [0.0,  0.04 * s, 0.20 * s]),
                        ("@r6:Head",      "Head",      [0.0,  0.04 * s, 0.0]),
                        ("@r6:Feet",      "HumanoidRootPart", [0.0, -1.08 * s, 0.0]),
                        ("@r6:Root",      "HumanoidRootPart", [0.0,  0.0,       0.0]),
                    ],
                    "r15" | "roblox" => vec![
                        ("@r15:RightHand", "RightHand",  [0.0, -0.04 * s, 0.06 * s]),
                        ("@r15:LeftHand",  "LeftHand",   [0.0, -0.04 * s, 0.06 * s]),
                        ("@r15:Chest",     "UpperTorso", [0.0,  0.0,      0.18 * s]),
                        ("@r15:Head",      "Head",       [0.0,  0.04 * s, 0.0]),
                        ("@r15:Feet",      "HumanoidRootPart", [0.0, -1.0 * s, 0.0]),
                        ("@r15:Root",      "HumanoidRootPart", [0.0,  0.0,     0.0]),
                    ],
                    _ => Vec::new(),
                };
                for (sname, bname, spos) in auto_sockets {
                    let spar = format!("{}:{}", id, bname);
                    if let Some(ex) = self.state.sockets.iter_mut().find(|sk| sk.id == sname) {
                        ex.pos = spos;
                        ex.parent = Some(spar);
                    } else {
                        self.state.sockets.push(SocketDef {
                            id: sname.to_string(),
                            pos: spos,
                            rot: [0.0; 3],
                            parent: Some(spar),
                        });
                    }
                }
                Ok(())
            }
            "auto_fit" | "autofit" | "fit" => {
                let bound_ids: Vec<String> = self
                    .state
                    .rigs
                    .get(&id)
                    .ok_or_else(|| format!("rig '{}' not found", id))?
                    .bindings
                    .clone();
                let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
                let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
                let mut any = false;
                for o in &self.state.objects {
                    if !o.visible { continue; }
                    if o.kind == "plane" || o.kind == "floor" || o.kind == "terrain" || o.kind.starts_with("vfx_") { continue; }
                    if !bound_ids.is_empty() && !bound_ids.contains(&o.id) { continue; }
                    let m = self.get_object_mesh(o);
                    let wm = self.rest_world_matrix(&o.id);
                    for &p in &m.positions {
                        let wp = wm.transform_point(Vec3::from_arr(p));
                        mn = mn.min(wp);
                        mx = mx.max(wp);
                        any = true;
                    }
                }
                if !any { return Err("no visible target meshes for rig auto_fit".into()); }
                if let Some(rig) = self.state.rigs.get_mut(&id) {
                    rig.auto_fit_to_bounds(mn, mx);
                }
                Ok(())
            }
            "skin" | "skin_mode" => {
                let mode = args.get(2).map(|s| s.to_lowercase()).unwrap_or_else(|| "dqs".into());
                let rig = self.state.rigs.get_mut(&id).ok_or_else(|| format!("rig '{}' not found", id))?;
                rig.skin_mode = if mode == "lbs" { "lbs".into() } else { "dqs".into() };
                Ok(())
            }
            "bone" => {
                let bname = args.get(2).ok_or("missing bone name")?.clone();
                let par_raw = args.get(3).map(|s| s.as_str()).unwrap_or("none");
                let head = parse_vec3(args.get(4).map(|s| s.as_str()).unwrap_or("0,0,0"));
                let tail = parse_vec3(args.get(5).map(|s| s.as_str()).unwrap_or("0,0.4,0"));
                let parent = if par_raw == "none" || par_raw == "-" { None } else { Some(par_raw.to_string()) };
                let rig = self.state.rigs.entry(id.clone()).or_insert_with(|| RigDef::empty(&id, [0.0; 3]));
                let bone = BoneDef { name: bname.clone(), parent, head, tail, rot: [0.0; 3], pos_offset: [0.0; 3], scale: [1.0, 1.0, 1.0] };
                if let Some(ex) = rig.bones.iter_mut().find(|b| b.name == bname) { *ex = bone; }
                else { rig.bones.push(bone); }
                Ok(())
            }
            "del" | "rm" => {
                self.state.rigs.remove(&id);
                Ok(())
            }
            "root_motion" | "root" => {
                let rig = self.state.rigs.get_mut(&id).ok_or_else(|| format!("rig '{}' not found", id))?;
                rig.enable_root_motion();
                Ok(())
            }
            _ => Err(format!("unknown rig command '{}'", sub)),
        }
    }

    /// `add_bone <rig> <name> <parent|none> <dx,dy,dz | hx,hy,hz tx,ty,tz | head=x,y,z tail=x,y,z | @hx,hy,hz -> tx,ty,tz> [from=tail|head]`
    /// Extends any existing rig with custom auxiliary bones (capes, scarves, tails, wings, hair, weapons).
    pub(super) fn cmd_add_bone(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: add_bone <rig> <name> <parent|none> <dx,dy,dz | hx,hy,hz tx,ty,tz | head=x,y,z tail=x,y,z> [from=tail|head]")?;
        let bname = args.get(1).ok_or("missing bone name")?.clone();
        let par_raw = args.get(2).ok_or("missing parent bone (or 'none')")?;
        let mut from_head = false;
        let mut head_ov: Option<[f32; 3]> = None;
        let mut tail_ov: Option<[f32; 3]> = None;
        let mut coords: Vec<[f32; 3]> = Vec::new();
        for tok in args.get(3..).unwrap_or(&[]) {
            if tok == "->" || tok.eq_ignore_ascii_case("to") {
                continue;
            }
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "from" => from_head = v.eq_ignore_ascii_case("head"),
                    "head" | "h" | "start" | "a" => head_ov = Some(parse_vec3(v.trim_start_matches('@'))),
                    "tail" | "t" | "end" | "b" => tail_ov = Some(parse_vec3(v.trim_start_matches('@'))),
                    _ => {}
                }
            } else {
                coords.push(parse_vec3(tok.trim_start_matches('@')));
            }
        }
        let rig = self.state.rigs.get_mut(rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        let parent = if par_raw == "none" || par_raw == "-" { None } else {
            let canon = rig.canonical_bone_name(par_raw)
                .ok_or_else(|| format!("parent bone '{}' not found in rig '{}'", par_raw, rig_id))?
                .to_string();
            Some(canon)
        };
        let parent_base = parent.as_deref()
            .and_then(|pn| rig.bone_index(pn).map(|i| if from_head { rig.bones[i].head } else { rig.bones[i].tail }))
            .unwrap_or(rig.origin);
        let (head, tail) = match (head_ov, tail_ov) {
            (Some(h), Some(t)) => (h, t),
            (Some(h), None) => {
                let t = coords.first().copied().unwrap_or([h[0], h[1] - 0.15, h[2] - 0.15]);
                (h, t)
            }
            (None, Some(t)) => (coords.first().copied().unwrap_or(parent_base), t),
            (None, None) if coords.len() >= 2 => (coords[0], coords[1]),
            (None, None) => {
                let delta = coords.first().copied().unwrap_or([0.0, -0.15, -0.15]);
                (parent_base, [parent_base[0] + delta[0], parent_base[1] + delta[1], parent_base[2] + delta[2]])
            }
        };
        let bone = BoneDef { name: bname.clone(), parent, head, tail, rot: [0.0; 3], pos_offset: [0.0; 3], scale: [1.0, 1.0, 1.0] };
        if let Some(ex) = rig.bones.iter_mut().find(|b| b.name == bname) { *ex = bone; }
        else { rig.bones.push(bone); }
        Ok(())
    }

    /// `bone_chain <rig> <prefix> <parent> <count> <dx,dy,dz> [from=tail|head] [start=@x,y,z] [spring=1]`
    /// Appends `<prefix>_1 .. <prefix>_<count>` onto any rig bone (e.g. cape, scarf, tail, hair, wing chain).
    pub(super) fn cmd_bone_chain(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: bone_chain <rig> <prefix> <parent> <count> <dx,dy,dz> [from=tail|head] [start=@x,y,z] [spring=1]")?;
        let prefix = args.get(1).ok_or("missing bone prefix")?;
        let par_raw = args.get(2).ok_or("missing parent bone")?;
        let count: usize = args.get(3).ok_or("missing bone count")?.parse::<usize>().map_err(|_| "invalid count")?.clamp(1, 24);
        let step = parse_vec3(args.get(4).ok_or("missing step vector dx,dy,dz")?.trim_start_matches('@'));
        let mut from_head = false;
        let mut start_ov: Option<[f32; 3]> = None;
        let mut add_spring = false;
        for tok in args.get(5..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "from" => from_head = v.eq_ignore_ascii_case("head"),
                    "start" | "at" => start_ov = Some(parse_vec3(v.trim_start_matches('@'))),
                    "spring" => add_spring = v != "0" && !v.eq_ignore_ascii_case("false"),
                    _ => {}
                }
            } else if let Some(rest) = tok.strip_prefix('@') {
                start_ov = Some(parse_vec3(rest));
            }
        }
        let rig = self.state.rigs.get_mut(rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        let mut cur_par = rig.canonical_bone_name(par_raw)
            .ok_or_else(|| format!("parent bone '{}' not found in rig '{}'", par_raw, rig_id))?
            .to_string();
        let mut cur_pos = start_ov.unwrap_or_else(|| {
            let pi = rig.bone_index(&cur_par).unwrap();
            if from_head { rig.bones[pi].head } else { rig.bones[pi].tail }
        });
        for i in 1..=count {
            let bname = format!("{}_{}", prefix, i);
            let next_pos = [cur_pos[0] + step[0], cur_pos[1] + step[1], cur_pos[2] + step[2]];
            let bone = BoneDef {
                name: bname.clone(),
                parent: Some(cur_par.clone()),
                head: cur_pos,
                tail: next_pos,
                rot: [0.0; 3],
                pos_offset: [0.0; 3],
                scale: [1.0, 1.0, 1.0],
            };
            if let Some(ex) = rig.bones.iter_mut().find(|b| b.name == bname) { *ex = bone; }
            else { rig.bones.push(bone); }
            if add_spring && !rig.springs.iter().any(|s| s.bone == bname) {
                rig.springs.push(crate::rig::SpringBoneDef {
                    bone: bname.clone(),
                    stiffness: 1.25,
                    damping: 0.45,
                    gravity: 0.30,
                    max_deg: 55.0,
                });
            }
            cur_par = bname;
            cur_pos = next_pos;
        }
        Ok(())
    }

    pub(super) fn cmd_bind(&mut self, args: &[String]) -> Result<(), String> {
        let target = args.first().ok_or("usage: bind <objId|pat|all> <rigId> [smooth=2.8] [method=voxel_heat res=48] [bones=cape_*]")?;
        let rig_id = args.get(1).ok_or("missing rig id")?;
        let mut smooth = None;
        let mut method = String::new();
        let mut vox_res = 48usize;
        let mut bone_mask: Option<Vec<String>> = None;
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "smooth" | "s" => smooth = v.parse::<f32>().ok(),
                    "method" | "m" | "mode" => method = v.to_lowercase(),
                    "res" | "grid" => vox_res = v.parse::<usize>().unwrap_or(48).clamp(16, 96),
                    "bones" | "mask" | "bone_mask" => {
                        let pats: Vec<String> = v
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        if !pats.is_empty() {
                            bone_mask = Some(pats);
                        }
                    }
                    _ => {}
                }
            }
        }
        let use_voxel_heat = matches!(method.as_str(), "voxel_heat" | "voxel" | "heat" | "geodesic");
        let ids: Vec<String> = if target == "all" {
            self.state.objects.iter().filter(|o| o.rig_attach.is_none()).map(|o| o.id.clone()).collect()
        } else if target.contains('*') {
            let matched: Vec<String> = self
                .state
                .objects
                .iter()
                .filter(|o| super::cmds_ai::matches_wildcard(&o.id, target))
                .map(|o| o.id.clone())
                .collect();
            if matched.is_empty() {
                return Err(format!("bind wildcard '{}' matched 0 objects", target));
            }
            matched
        } else {
            if !self.state.objects.iter().any(|o| o.id == *target) {
                return Err(format!("object '{}' not found", target));
            }
            vec![target.clone()]
        };
        let rig = self.state.rigs.get_mut(rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        if let Some(sp) = smooth { rig.smooth_power = sp.clamp(1.2, 8.0); }
        for oid in &ids {
            if !rig.bindings.contains(oid) {
                rig.bindings.push(oid.clone());
            }
        }
        for oid in ids {
            if use_voxel_heat {
                self.state.voxel_heat_binds.insert(oid.clone(), vox_res);
            } else {
                self.state.voxel_heat_binds.remove(&oid);
            }
            if let Some(ref pats) = bone_mask {
                self.state.bind_bone_masks.insert(oid, pats.clone());
            } else {
                self.state.bind_bone_masks.remove(&oid);
            }
        }
        Ok(())
    }

    /// Universal auto-aligned bone-spanning limb primitive:
    /// `limb <id> <rig:bone> w[,d] [shape=rbox|rcyl|capsule] [len=1.0] [bevel=0.02] [m=mat]`
    pub(super) fn cmd_limb(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: limb <id> <rig:bone> w[,d] [shape=rbox|rcyl|capsule] [len=1.0] [bevel=0.02] [m=mat]")?.clone();
        let raw_target = args.get(1).ok_or("limb: missing <rig:bone>")?;
        let target = self.resolve_rig_target(raw_target);
        let (rid, bname) = target.split_once(':').ok_or("limb: expected <rig:bone>")?;
        let (head, tail) = {
            let rig = self.state.rigs.get(rid).ok_or_else(|| format!("limb: rig '{}' not found", rid))?;
            let bi = rig.bone_index(bname).ok_or_else(|| format!("limb: bone '{}' not found in rig '{}'", bname, rid))?;
            (Vec3::from_arr(rig.bones[bi].head), Vec3::from_arr(rig.bones[bi].tail))
        };
        let mut w = 0.20f32;
        let mut d = 0.20f32;
        let mut shape = "rbox".to_string();
        let mut len_scale = 1.0f32;
        let mut bevel = 0.02f32;
        let mut mat = "default".to_string();
        let mut off_t = 0.5f32; // center fraction along bone (0.5 = midpoint)

        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "w" | "width" => if let Ok(x) = v.parse::<f32>() { w = x.max(0.01); d = w; },
                    "d" | "depth" => if let Ok(x) = v.parse::<f32>() { d = x.max(0.01); },
                    "shape" | "kind" => shape = v.to_lowercase(),
                    "len" | "length" | "len_scale" => if let Ok(x) = v.parse::<f32>() { len_scale = x.clamp(0.1, 4.0); },
                    "bev" | "bevel" => if let Ok(x) = v.parse::<f32>() { bevel = x.clamp(0.0, 0.2); },
                    "m" | "mat" => mat = v.to_string(),
                    "t" | "frac" => if let Ok(x) = v.parse::<f32>() { off_t = x.clamp(0.0, 1.0); },
                    _ => {}
                }
            } else if tok.contains(',') {
                let nums: Vec<f32> = tok.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if let Some(&a) = nums.first() { w = a.max(0.01); d = w; }
                if let Some(&b) = nums.get(1) { d = b.max(0.01); }
            } else if let Ok(x) = tok.parse::<f32>() {
                w = x.max(0.01);
                d = w;
            }
        }

        let delta = tail - head;
        let bone_len = delta.len().max(0.05);
        let dir = delta * (1.0 / bone_len);
        let mid = head + delta * off_t;
        let q = crate::math::quat_from_two_vecs(Vec3::new(0.0, 1.0, 0.0), dir);
        let rot = crate::math::quat_to_euler_deg(q);
        let h = (bone_len * len_scale).max(0.04);

        let (prim_kind, prim_params) = match shape.as_str() {
            "rcyl" | "cyl" | "cylinder" => (
                "rcyl",
                vec![format!("{:.4},{:.4},{:.4},{:.4},12", w * 0.5, d * 0.5, h, bevel)],
            ),
            "capsule" => (
                "capsule",
                vec![format!("{:.4},{:.4},14", w * 0.5, h)],
            ),
            _ => (
                "rbox",
                vec![format!("{:.4},{:.4},{:.4},{:.4},2", w, h, d, bevel)],
            ),
        };
        let add_args = vec![
            id.clone(),
            prim_params[0].clone(),
            format!("@{:.4},{:.4},{:.4}", mid.x, mid.y, mid.z),
            format!("r={:.2},{:.2},{:.2}", rot[0], rot[1], rot[2]),
            format!("m={}", mat),
        ];
        self.cmd_add(prim_kind, &add_args)?;
        self.cmd_attach(&[id, target, "keep".into()])
    }

    pub(super) fn cmd_attach(&mut self, args: &[String]) -> Result<(), String> {
        let obj_pat = args.first().ok_or("usage: attach <objId|pattern> <rigId:boneName|none> [keep]")?;
        let raw_target = args.get(1).map(|s| s.as_str()).unwrap_or("none");
        let target = if raw_target == "none" || raw_target == "-" {
            raw_target.to_string()
        } else {
            self.resolve_rig_target(raw_target)
        };
        let keep_world = args.get(2).map(|s| s.eq_ignore_ascii_case("keep") || s.eq_ignore_ascii_case("world")).unwrap_or(false);
        let bone_head = if keep_world && target != "none" && target != "-" {
            target.split_once(':').and_then(|(rid, bname)| {
                self.state.rigs.get(rid).and_then(|r| r.bone_index(bname).map(|i| r.bones[i].head))
            })
        } else {
            None
        };
        let matched_ids: Vec<String> = self
            .state
            .objects
            .iter()
            .filter(|o| super::cmds_ai::matches_wildcard(&o.id, obj_pat))
            .map(|o| o.id.clone())
            .collect();
        if matched_ids.is_empty() {
            return Err(format!("object '{}' not found", obj_pat));
        }
        for oid in &matched_ids {
            if let Some(obj) = self.state.objects.iter_mut().find(|o| o.id == *oid) {
                if let Some(bh) = bone_head {
                    obj.pos = [obj.pos[0] - bh[0], obj.pos[1] - bh[1], obj.pos[2] - bh[2]];
                }
                obj.rig_attach = if target == "none" || target == "-" { None } else { Some(target.clone()) };
            }
            // Remove from skinned bindings if rigidly attached
            for rig in self.state.rigs.values_mut() {
                rig.bindings.retain(|b| b != oid);
            }
        }
        Ok(())
    }

    pub(super) fn cmd_pose(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: pose <rigId> <boneName> r=rx,ry,rz [p=dx,dy,dz] | pose <rigId> reset")?;
        let bone_name = args.get(1).ok_or("missing bone name or 'reset'")?;
        let rig = self.state.rigs.get_mut(rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        if bone_name == "reset" {
            for b in &mut rig.bones {
                b.rot = [0.0; 3];
                b.pos_offset = [0.0; 3];
                b.scale = [1.0, 1.0, 1.0];
            }
            return Ok(());
        }
        if bone_name == "mirror" {
            let dir = args.get(2).map(|s| s.to_lowercase()).unwrap_or_else(|| "l2r".into());
            let mut pairs: Vec<(usize, usize)> = Vec::new();
            for (i, b) in rig.bones.iter().enumerate() {
                let opp = if dir == "r2l" {
                    if let Some(s) = b.name.strip_suffix("_r") { Some(format!("{}_l", s)) }
                    else if b.name.contains("Right") { Some(b.name.replace("Right", "Left")) }
                    else { None }
                } else {
                    if let Some(s) = b.name.strip_suffix("_l") { Some(format!("{}_r", s)) }
                    else if b.name.contains("Left") { Some(b.name.replace("Left", "Right")) }
                    else { None }
                };
                if let Some(oname) = opp {
                    if let Some(j) = rig.bones.iter().position(|x| x.name == oname) {
                        pairs.push((i, j));
                    }
                }
            }
            for (src, dst) in pairs {
                let r = rig.bones[src].rot;
                let p = rig.bones[src].pos_offset;
                rig.bones[dst].rot = [r[0], -r[1], -r[2]];
                rig.bones[dst].pos_offset = [-p[0], p[1], p[2]];
            }
            return Ok(());
        }
        let bi = rig.bone_index(bone_name).ok_or_else(|| format!("bone '{}' not found", bone_name))?;
        let bone = &mut rig.bones[bi];
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "r" | "rot" => bone.rot = parse_vec3(v),
                    "p" | "pos" => bone.pos_offset = parse_vec3(v),
                    "s" | "scale" => bone.scale = parse_scale3(v),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    pub(super) fn cmd_ik(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: ik <rigId> <endBone> @tx,ty,tz [pole=px,py,pz]")?;
        let bone_name = args.get(1).ok_or("missing end bone name")?;
        let tgt_str = args.get(2).ok_or("missing @tx,ty,tz target")?.trim_start_matches('@');
        let target = self.resolve_pos_expr(tgt_str);
        let mut pole = None;
        for tok in args.get(3..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                if k == "pole" || k == "p" { pole = Some(self.resolve_pos_expr(v)); }
            }
        }
        let rig = self.state.rigs.get_mut(rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        solve_two_bone_ik_pole(rig, bone_name, target, pole)
    }

    // --- Game Engine Colliders, Sockets, Blendshapes & Anim Events ---
    pub(super) fn cmd_collider(&mut self, args: &[String]) -> Result<(), String> {
        let target = args.first().ok_or("usage: collider <objId|all> <box|convex|vhacd|trimesh|capsule|hitbox|hurtbox|navmesh|none> [max=8]")?;
        let kind = args.get(1).map(|s| s.to_lowercase()).unwrap_or_else(|| "convex".into());
        if kind == "vhacd" || kind == "decompose" || kind == "hulls" {
            let mut max_hulls = 8usize;
            for tok in args.get(2..).unwrap_or(&[]) {
                if let Some((k, v)) = tok.split_once('=') {
                    if matches!(k.to_lowercase().as_str(), "max" | "hulls" | "n" | "max_hulls") {
                        max_hulls = v.parse::<usize>().unwrap_or(8).clamp(1, 32);
                    }
                } else if let Ok(v) = tok.parse::<usize>() {
                    max_hulls = v.clamp(1, 32);
                }
            }
            let src_objs: Vec<SceneObject> = if target == "all" {
                self.state
                    .objects
                    .iter()
                    .filter(|o| o.visible && !o.is_ref && !o.id.starts_with("UCX_"))
                    .cloned()
                    .collect()
            } else {
                let o = self
                    .state
                    .objects
                    .iter()
                    .find(|o| o.id == *target)
                    .cloned()
                    .ok_or("object not found")?;
                vec![o]
            };
            for src in src_objs {
                let m = self.get_object_mesh(&src);
                let hulls = crate::mesh::decompose_convex_hulls(&m, max_hulls);
                let ucx_prefix = format!("UCX_{}_", src.id);
                self.state.objects.retain(|o| !o.id.starts_with(&ucx_prefix));
                if let Some(orig) = self.state.objects.iter_mut().find(|o| o.id == src.id) {
                    orig.collider = None;
                }
                for (hi, hull) in hulls.into_iter().enumerate() {
                    let ckey = self.register_custom_mesh(hull);
                    self.state.objects.push(SceneObject {
                        id: format!("{}{}", ucx_prefix, hi),
                        kind: "custom".into(),
                        params: vec![ckey],
                        pos: src.pos,
                        rot: src.rot,
                        scale: src.scale,
                        material: src.material.clone(),
                        parent: src.parent.clone(),
                        mods: Vec::new(),
                        visible: true,
                        anim: None,
                        rig_attach: src.rig_attach.clone(),
                        collider: Some("convex".into()),
                        morphs: Vec::new(),
                        is_ref: false,
                        face_mats: Vec::new(),
                        inverted_hull: false,
                    });
                }
            }
            return Ok(());
        }
        let val = if kind == "none" || kind == "-" { None } else { Some(kind) };
        if target == "all" {
            for o in &mut self.state.objects { o.collider = val.clone(); }
        } else {
            let obj = self.state.objects.iter_mut().find(|o| o.id == *target).ok_or("object not found")?;
            obj.collider = val;
        }
        Ok(())
    }

    pub(super) fn cmd_socket(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: socket <id> [@x,y,z] [r=rx,ry,rz] [parent=obj|rig:bone] | socket del <id>")?.clone();
        if id == "del" || id == "rm" {
            if let Some(tid) = args.get(1) {
                self.state.sockets.retain(|s| s.id != *tid);
            }
            return Ok(());
        }
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut parent = None;
        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') { pos = parse_vec3(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "pos" | "p" => pos = parse_vec3(v),
                    "rot" | "r" => rot = parse_vec3(v),
                    "parent" | "par" | "on" => parent = Some(v.to_string()),
                    _ => {}
                }
            }
        }
        let sock = SocketDef { id: id.clone(), pos, rot, parent };
        if let Some(ex) = self.state.sockets.iter_mut().find(|s| s.id == id) { *ex = sock; }
        else { self.state.sockets.push(sock); }
        Ok(())
    }

    pub(super) fn cmd_morph(&mut self, args: &[String]) -> Result<(), String> {
        let obj_id = args.first().ok_or("usage: morph <objId> <name> <inflate|squash|stretch|twist|noise|damage|smile> [amt=0.25] | morph <objId> <name>=<weight> ... | morph <objId> clear")?;
        let obj = self.state.objects.iter_mut().find(|o| o.id == *obj_id).ok_or("object not found")?;
        let name = args.get(1).ok_or("missing morph name")?;
        if name == "clear" {
            obj.morphs.clear();
            return Ok(());
        }
        if name.contains('=') {
            for tok in &args[1..] {
                let Some((mname, wraw)) = tok.split_once('=') else {
                    return Err(format!("expected <morphName>=<weight>, got '{}'", tok));
                };
                let w: f32 = wraw.parse().map_err(|_| format!("invalid morph weight '{}'", wraw))?;
                let mp = obj
                    .morphs
                    .iter_mut()
                    .find(|m| m.name.eq_ignore_ascii_case(mname))
                    .ok_or_else(|| format!("morph target '{}' not found on '{}'", mname, obj_id))?;
                mp.weight = w.clamp(-2.0, 2.0);
            }
            return Ok(());
        }
        let kind = args.get(2).map(|s| s.to_lowercase()).unwrap_or_else(|| "inflate".into());
        let mut amt = 0.2f32;
        for tok in args.get(3..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                if k == "amt" || k == "a" || k == "amount" { amt = v.parse().unwrap_or(0.2); }
            } else if let Ok(v) = tok.parse::<f32>() {
                amt = v;
            }
        }
        let md = MorphDef {
            name: name.clone(),
            kind,
            amount: amt,
            weight: 0.0,
            deltas: None,
        };
        if let Some(ex) = obj.morphs.iter_mut().find(|m| m.name == *name) { *ex = md; }
        else { obj.morphs.push(md); }
        Ok(())
    }

    pub(super) fn cmd_morph_pack(&mut self, args: &[String]) -> Result<(), String> {
        let obj_id = args.first().ok_or("usage: morph_pack <objId> arkit15")?;
        let pack = args.get(1).map(|s| s.to_lowercase()).unwrap_or_else(|| "arkit15".into());
        if !matches!(pack.as_str(), "arkit15" | "arkit" | "face" | "face15") {
            return Err(format!("unknown morph_pack '{}' (use arkit15)", pack));
        }
        let obj_idx = self
            .state
            .objects
            .iter()
            .position(|o| o.id == *obj_id)
            .ok_or("object not found")?;
        let obj_snap = self.state.objects[obj_idx].clone();
        let mesh = self.get_object_mesh(&obj_snap);
        let targets = crate::mesh::morph_pack::generate_arkit15_morphs(&mesh);
        let obj = &mut self.state.objects[obj_idx];
        for (mname, deltas) in targets {
            let md = MorphDef {
                name: mname.clone(),
                kind: "arkit15".into(),
                amount: 1.0,
                weight: 0.0,
                deltas: Some(deltas),
            };
            if let Some(ex) = obj.morphs.iter_mut().find(|m| m.name == mname) {
                *ex = md;
            } else {
                obj.morphs.push(md);
            }
        }
        Ok(())
    }

    pub(super) fn cmd_event(&mut self, args: &[String]) -> Result<(), String> {
        let first = args.first().ok_or("usage: event <clipName> <time> <eventName> [arg] | event del <clipName> <time> [name]")?;
        if first == "del" || first == "rm" {
            let cname = args.get(1).ok_or("missing clip name")?;
            let t: f32 = args.get(2).ok_or("missing time")?.parse().map_err(|_| "invalid time")?;
            let ename = args.get(3).map(|s| s.as_str()).unwrap_or("*");
            if let Some(c) = self.state.clips.get_mut(cname) {
                c.remove_event(t, ename);
            }
            return Ok(());
        }
        let cname = first.clone();
        let t: f32 = args.get(1).ok_or("missing event time")?.parse().map_err(|_| "invalid time")?;
        let ename = args.get(2).ok_or("missing event name")?;
        // Join extra args with `,` so `event slash 0.25 impact_frame #ffffff 0.065` stores `#ffffff,0.065`
        let arg = if args.len() > 4 {
            args[3..].join(",")
        } else {
            args.get(3).cloned().unwrap_or_default()
        };
        let def_dur = self.state.timeline.duration;
        let clip = self.state.clips.entry(cname.clone()).or_insert_with(|| AnimClip::new(&cname, def_dur));
        clip.add_event(t, ename, &arg);
        Ok(())
    }

    pub(super) fn cmd_emitter(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: emitter <id> [sparks|fire|smoke|magic|burst|snow] [@x,y,z] [count=52] [interval=1.2] | emitter del <id>")?.clone();
        if id == "del" || id == "rm" {
            if let Some(tid) = args.get(1) {
                self.state.emitters.retain(|e| e.id != *tid);
            }
            return Ok(());
        }
        let mut tpl = "sparks";
        let mut start_idx = 1usize;
        if let Some(tok1) = args.get(1) {
            if !tok1.starts_with('@') && !tok1.contains('=') {
                tpl = tok1.as_str();
                start_idx = 2;
            }
        }
        let mut em = self
            .state
            .emitters
            .iter()
            .find(|e| e.id == id)
            .cloned()
            .unwrap_or_else(|| EmitterDef::template(&id, tpl, [0.0, 1.0, 0.0]));
        if start_idx == 2 {
            em = EmitterDef::template(&id, tpl, em.pos);
        }
        for tok in &args[start_idx..] {
            if let Some(rest) = tok.strip_prefix('@') {
                em.pos = parse_vec3(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "shape" => em.shape = v.to_lowercase(),
                    "rad" | "radius" => em.radius = v.parse::<f32>().unwrap_or(0.3).max(0.0),
                    "count" | "n" => em.count = v.parse::<u32>().unwrap_or(48).clamp(1, 512),
                    "interval" | "int" => em.interval = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "life" | "lifetime" => em.lifetime = v.parse::<f32>().unwrap_or(1.2).max(0.1),
                    "speed" | "spd" => em.speed = v.parse().unwrap_or(2.0),
                    "spread" => em.spread_deg = v.parse::<f32>().unwrap_or(45.0).clamp(0.0, 180.0),
                    "grav" | "gravity" => em.gravity = v.parse().unwrap_or(-3.0),
                    "size" => {
                        let ps: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                        if ps.len() == 1 { em.size_start = ps[0]; em.size_end = ps[0] * 0.2; }
                        else if ps.len() >= 2 { em.size_start = ps[0]; em.size_end = ps[1]; }
                    }
                    "c1" => em.c1 = v.to_string(),
                    "c2" => em.c2 = v.to_string(),
                    "c3" => em.c3 = if v == "none" || v == "-" { None } else { Some(v.to_string()) },
                    "i" | "intensity" => em.intensity = v.parse::<f32>().unwrap_or(2.5).clamp(0.1, 8.0),
                    "blend" => em.blend = if v.eq_ignore_ascii_case("alpha") { "alpha".into() } else { "add".into() },
                    "seed" => em.seed = v.parse().unwrap_or(1),
                    "turb" | "turbulence" | "curl" => em.turbulence = v.parse::<f32>().unwrap_or(0.35).clamp(0.0, 4.0),
                    "vortex" | "swirl" | "orbit" => em.vortex = v.parse::<f32>().unwrap_or(0.0).clamp(-15.0, 15.0),
                    "bounce" | "restitution" => em.bounce = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 0.95),
                    "floor_y" | "floor" => em.floor_y = v.parse::<f32>().unwrap_or(0.02).clamp(-100.0, 100.0),
                    "radial" | "radial_speed" => em.radial_speed = v.parse::<f32>().unwrap_or(0.0).clamp(-30.0, 30.0),
                    "drag" | "brake" => em.drag = v.parse::<f32>().unwrap_or(0.4).clamp(0.0, 8.0),
                    "stretch" | "elong" => em.stretch = v.parse::<f32>().unwrap_or(2.4).clamp(0.0, 6.0),
                    "orient" | "style" => em.orient = v.to_lowercase(),
                    "curve" | "size_curve" => em.size_curve = v.to_lowercase(),
                    "pull" | "attract_strength" | "suction" => em.attract_strength = v.parse::<f32>().unwrap_or(3.5).clamp(0.0, 12.0),
                    "attract" | "attractor" => {
                        if v == "none" || v == "-" {
                            em.attractor = None;
                            em.attract_strength = 0.0;
                        } else if v.contains(',') {
                            em.attractor = Some(parse_vec3(v.trim_start_matches('@')));
                            if em.attract_strength <= 0.01 { em.attract_strength = 3.5; }
                        } else if let Ok(s) = v.parse::<f32>() {
                            em.attractor = None;
                            em.attract_strength = s.clamp(0.0, 12.0);
                        }
                    }
                    "parent" | "attach" => em.parent = if v == "none" || v == "-" { None } else { Some(self.resolve_rig_target(v)) },
                    "vfx" | "tex" => em.vfx = if v == "none" || v == "-" { None } else { Some(v.to_string()) },
                    "mesh" | "debris" => em.mesh_kind = if v == "none" || v == "-" { None } else { Some(v.to_lowercase()) },
                    "light" | "li" => em.light_intensity = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 8.0),
                    "rot" | "r" => em.rot = parse_vec3(v),
                    "sim" => em.sim = v.to_lowercase(),
                    "ribbon" => em.ribbon = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "t0" | "start" | "start_time" | "delay" => em.start_time = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "t1" | "end" | "end_time" => {
                        em.end_time = if v == "none" || v == "-" { None } else { v.parse::<f32>().ok().map(|x| x.max(0.0)) };
                    }
                    "dur" | "duration" => {
                        if let Ok(d) = v.parse::<f32>() {
                            em.end_time = Some((em.start_time + d.max(0.01)).max(0.01));
                        }
                    }
                    "oneshot" | "one_shot" | "burst" => em.oneshot = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "loop" | "looping" => em.oneshot = v == "0" || v.eq_ignore_ascii_case("false"),
                    "prewarm" => em.prewarm = v != "0" && !v.eq_ignore_ascii_case("false"),
                    _ => {}
                }
            }
        }
        if let Some(ex) = self.state.emitters.iter_mut().find(|e| e.id == id) { *ex = em; }
        else { self.state.emitters.push(em); }
        Ok(())
    }

    // Local 3D Sculpt Brush: `brush <objId> <inflate|dent|smooth|grab> @x,y,z [r=0.35] [s=0.08] [dir=dx,dy,dz]`
    pub(super) fn cmd_brush(&mut self, args: &[String]) -> Result<(), String> {
        let obj_id = args.first().ok_or("usage: brush <objId> <inflate|dent|smooth|grab> @x,y,z [r=0.35] [s=0.08]")?;
        let mode = args.get(1).map(|s| s.as_str()).unwrap_or("inflate");
        let mut world_pt = [0.0f32; 3];
        let mut radius = 0.35f32;
        let mut strength = 0.08f32;
        let mut dir = [0.0f32, 1.0, 0.0];
        let mut sym_x = false;
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some(rest) = tok.strip_prefix('@') { world_pt = parse_vec3(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "r" | "rad" | "radius" => radius = v.parse::<f32>().unwrap_or(0.35).max(0.02),
                    "s" | "str" | "strength" => strength = v.parse::<f32>().unwrap_or(0.08),
                    "dir" | "d" => dir = parse_vec3(v),
                    "sym" | "mirror" => sym_x = v.eq_ignore_ascii_case("x") || v == "1" || v.eq_ignore_ascii_case("true"),
                    _ => {}
                }
            }
        }
        let obj_idx = self.state.objects.iter().position(|o| o.id == *obj_id).ok_or("object not found")?;
        let obj_clone = self.state.objects[obj_idx].clone();
        let wm = self.rest_world_matrix(obj_id);
        let inv_wm = wm.inverse();
        let center_local = inv_wm.transform_point(Vec3::from_arr(world_pt));
        let dir_local = inv_wm.transform_normal(Vec3::from_arr(dir));
        let mut m = (*self.get_object_mesh(&obj_clone)).clone();
        crate::mesh::apply_sculpt_brush(&mut m, mode, center_local, radius, strength, dir_local);
        if sym_x && world_pt[0].abs() > 0.02 {
            let mir_pt = [-world_pt[0], world_pt[1], world_pt[2]];
            let mir_local = inv_wm.transform_point(Vec3::from_arr(mir_pt));
            let mir_dir = inv_wm.transform_normal(Vec3::new(-dir[0], dir[1], dir[2]));
            crate::mesh::apply_sculpt_brush(&mut m, mode, mir_local, radius, strength, mir_dir);
        }
        let ckey = self.register_custom_mesh(m);
        let obj = &mut self.state.objects[obj_idx];
        obj.kind = "custom".into();
        obj.params = vec![ckey];
        obj.mods.clear();
        Ok(())
    }
}
