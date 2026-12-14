// High-Level AAA Animation, Choreography, Constraints & Path-Follow Commands
// Commands: hitstop, seq, pose_key, act, ik_track, foot_lock, spring_bone, look_at, weight, follow_path

use crate::anim::{apply_semantic_pose_key, build_choreo_action, sequence_clips, AnimClip};
use crate::math::Vec3;
use crate::rig::{IkConstraint, LookAtConstraint, SpringBoneDef};
use super::cmds_ai::matches_wildcard;
use super::eval::parse_vec3;
use super::SceneEngine;

fn catmull_v3(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let t2 = t * t;
    let t3 = t2 * t;
    ((p1 * 2.0) + (p2 - p0) * t + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2 + (-p0 + p1 * 3.0 - p2 * 3.0 + p3) * t3) * 0.5
}

impl SceneEngine {
    // `hitstop <clipName> <time> <dur> [scale=0.05]` OR shorthand `hitstop <time> [dur=0.06] [scale=0.05]`
    pub(super) fn cmd_hitstop(&mut self, args: &[String]) -> Result<(), String> {
        let first = args.first().ok_or("usage: hitstop [clip] <time> [dur=0.06] [scale=0.05] | hitstop <clip> clear")?;
        if args.get(1).map(|s| s.eq_ignore_ascii_case("clear")).unwrap_or(false) {
            if let Some(c) = self.state.clips.get_mut(first) {
                c.hitstops.clear();
            }
            return Ok(());
        }
        let (cname, arg_off) = if first.parse::<f32>().is_ok() {
            (self.state.timeline.active_clip.clone(), 0usize)
        } else {
            (first.clone(), 1usize)
        };
        let t: f32 = args.get(arg_off).ok_or("missing time")?.parse().map_err(|_| "invalid hitstop time")?;
        let dur: f32 = args.get(arg_off + 1).and_then(|s| s.parse().ok()).unwrap_or(0.06);
        let mut scale = 0.05f32;
        for tok in args.get(arg_off + 2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                if matches!(k.to_lowercase().as_str(), "scale" | "s" | "speed") { scale = v.parse().unwrap_or(0.05); }
                else if matches!(k.to_lowercase().as_str(), "dur" | "d") { /* already parsed */ }
            } else if let Ok(v) = tok.parse::<f32>() {
                scale = v;
            }
        }
        let def_dur = self.state.timeline.duration;
        let clip = self.state.clips.entry(cname.clone()).or_insert_with(|| AnimClip::new(&cname, def_dur));
        clip.add_hitstop(t, dur, scale);
        Ok(())
    }

    // `seq <outName> <clip1->clip2->clip3> [blend=0.25]`
    pub(super) fn cmd_seq(&mut self, args: &[String]) -> Result<(), String> {
        let out_name = args.first().ok_or("usage: seq <outName> <clip1->clip2->...> [blend=0.25]")?.clone();
        let chain_raw = args.get(1).ok_or("missing clip chain e.g. walk->slash->idle")?;
        let mut blend = 0.25f32;
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                if k == "blend" || k == "b" { blend = v.parse().unwrap_or(0.25); }
            } else if let Ok(v) = tok.parse::<f32>() {
                blend = v;
            }
        }
        let names: Vec<String> = chain_raw
            .split("->")
            .flat_map(|s| s.split(','))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if names.is_empty() {
            return Err("empty clip sequence".into());
        }
        let mut resolved: Vec<AnimClip> = Vec::with_capacity(names.len());
        for nm in &names {
            if let Some(c) = self.state.clips.get(nm) {
                resolved.push(c.clone());
            } else {
                return Err(format!("clip '{}' not found", nm));
            }
        }
        let refs: Vec<&AnimClip> = resolved.iter().collect();
        let seq_clip = sequence_clips(&out_name, &refs, blend);
        let dur = seq_clip.duration;
        self.state.clips.insert(out_name.clone(), seq_clip);
        self.state.timeline.active_clip = out_name;
        self.state.timeline.duration = dur;
        Ok(())
    }

    // `pose_key <rigId> <ready|guard|crouch|coil|strike|follow_through|roar|victory|hover|dive|tpose> <time> [ease=smooth]`
    pub(super) fn cmd_pose_key(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: pose_key <rigId> <poseName> <time> [ease=smooth]")?;
        let pose_name = args.get(1).ok_or("missing pose name")?;
        let t: f32 = args.get(2).ok_or("missing time")?.parse().map_err(|_| "invalid time")?;
        let mut ease = "smooth".to_string();
        for tok in args.get(3..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                if k == "ease" || k == "e" { ease = v.to_lowercase(); }
            }
        }
        let bone_names: Vec<String> = self
            .state
            .rigs
            .get(rig_id)
            .ok_or_else(|| format!("rig '{}' not found", rig_id))?
            .bones
            .iter()
            .map(|b| b.name.clone())
            .collect();
        let cname = self.state.timeline.active_clip.clone();
        let def_dur = self.state.timeline.duration;
        let clip = self.state.clips.entry(cname).or_insert_with(|| AnimClip::new(&self.state.timeline.active_clip, def_dur));
        apply_semantic_pose_key(clip, rig_id, &bone_names, pose_name, t, &ease)?;
        if clip.duration > self.state.timeline.duration {
            self.state.timeline.duration = clip.duration;
        }
        Ok(())
    }

    // `act <rigId> <cleave|combo|cast|leap|roar|breath|fly|hover|stomp|tail_whip|patrol|duel|finisher> [dur=1.6] [hitstop=0.06] [clip=name]`
    pub(super) fn cmd_act(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: act <rigId> <action> [dur=1.6] [hitstop=0.06] [clip=name]")?;
        let action = args.get(1).map(|s| s.as_str()).unwrap_or("cleave");
        let mut dur_opt = None;
        let mut hs_opt = None;
        let mut clip_override = None;
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "dur" | "duration" => dur_opt = v.parse::<f32>().ok(),
                    "hitstop" | "hs" => hs_opt = v.parse::<f32>().ok(),
                    "clip" | "name" => clip_override = Some(v.to_string()),
                    _ => {}
                }
            }
        }
        let bone_names: Vec<String> = self
            .state
            .rigs
            .get(rig_id)
            .ok_or_else(|| format!("rig '{}' not found", rig_id))?
            .bones
            .iter()
            .map(|b| b.name.clone())
            .collect();
        let mut clip = build_choreo_action(rig_id, action, &bone_names, dur_opt, hs_opt);
        if let Some(cn) = clip_override {
            clip.name = cn;
        }
        let cname = clip.name.clone();
        let dur = clip.duration;
        self.state.clips.insert(cname.clone(), clip);
        self.state.timeline.active_clip = cname;
        self.state.timeline.duration = dur;
        Ok(())
    }

    // `ik_track <rigId> <chainId> <endBone> <@x,y,z|objId|rig:bone> [off=dx,dy,dz] [pole=px,py,pz] [chain=2..12] [w=1.0] | ik_track <rigId> del <chainId>`
    pub(super) fn cmd_ik_track(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: ik_track <rigId> <chainId> <endBone> <@x,y,z|objId|rig:bone> [off=dx,dy,dz] [pole=px,py,pz] [w=1]")?;
        let second = args.get(1).ok_or("missing chainId or 'del'")?;
        if second == "del" || second == "rm" || second == "clear" {
            let rig = self.state.rigs.get_mut(rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
            if second == "clear" {
                rig.ik_chains.clear();
            } else if let Some(cid) = args.get(2) {
                rig.ik_chains.retain(|c| c.id != *cid);
            }
            return Ok(());
        }
        let chain_id = second.clone();
        let end_bone = args.get(2).ok_or("missing endBone")?.clone();
        let mut target = [0.0f32; 3];
        let mut target_ref: Option<String> = None;
        let mut target_offset = [0.0f32; 3];
        let mut pole: Option<[f32; 3]> = None;
        let mut weight = 1.0f32;
        let mut chain_len = 2usize;
        for tok in args.get(3..).unwrap_or(&[]) {
            if let Some(rest) = tok.strip_prefix('@') {
                target = self.resolve_pos_expr(rest);
                target_ref = None;
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "pole" | "p" => pole = Some(self.resolve_pos_expr(v)),
                    "w" | "weight" => weight = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 1.0),
                    "off" | "offset" => target_offset = parse_vec3(v),
                    "follow" | "obj" | "socket" => {
                        target_ref = Some(self.resolve_rig_target(v));
                    }
                    "target" | "t" => {
                        if v.starts_with('@') || v.contains(',') {
                            target = self.resolve_pos_expr(v.trim_start_matches('@'));
                            target_ref = None;
                        } else {
                            target_ref = Some(self.resolve_rig_target(v));
                        }
                    }
                    "chain" | "len" | "bones" => chain_len = v.parse::<usize>().unwrap_or(2).clamp(2, 12),
                    _ => {}
                }
            } else {
                // Bare object, socket, or rig:bone target reference (e.g. `ik_track hero offhand hand_l sw_grip_l`)
                target_ref = Some(self.resolve_rig_target(tok));
            }
        }
        let rig = self.state.rigs.get_mut(rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        if rig.bone_index(&end_bone).is_none() {
            return Err(format!("bone '{}' not found in rig '{}'", end_bone, rig_id));
        }
        let ik = IkConstraint {
            id: chain_id.clone(),
            end_bone,
            target,
            pole,
            foot_lock_y: None,
            weight,
            chain_len,
            pin_xz: false,
            target_ref,
            target_offset,
        };
        if let Some(ex) = rig.ik_chains.iter_mut().find(|c| c.id == chain_id) { *ex = ik; }
        else { rig.ik_chains.push(ik); }
        Ok(())
    }

    // `foot_lock <rigId> [y=0.0] [off]`
    pub(super) fn cmd_foot_lock(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: foot_lock <rigId> [y=0.0] [off]")?;
        let rig = self.state.rigs.get_mut(rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        if args.get(1).map(|s| matches!(s.to_lowercase().as_str(), "off" | "clear" | "none" | "0")).unwrap_or(false) {
            rig.ik_chains.retain(|c| c.foot_lock_y.is_none());
            return Ok(());
        }
        let mut floor_y = rig.origin[1];
        let mut pin_xz = true;
        for tok in args.get(1..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "y" | "floor" => floor_y = v.parse().unwrap_or(floor_y),
                    "pin" | "pin_xz" => pin_xz = !matches!(v.to_lowercase().as_str(), "0" | "false" | "off" | "no"),
                    _ => {}
                }
            } else if let Ok(v) = tok.parse::<f32>() {
                floor_y = v;
            }
        }
        let mut foot_bones: Vec<String> = rig
            .bones
            .iter()
            .filter(|b| {
                let low = b.name.to_lowercase();
                low.contains("foot") || low.contains("lower_l") || low.contains("lower_r")
            })
            .map(|b| b.name.clone())
            .collect();
        if foot_bones.is_empty() {
            foot_bones = rig
                .bones
                .iter()
                .filter(|b| {
                    let low = b.name.to_lowercase();
                    low.contains("ankle") || low.contains("toe") || low.contains("shin")
                })
                .map(|b| b.name.clone())
                .collect();
        }
        for fb in foot_bones {
            let cid = format!("flock_{}", fb);
            let ik = IkConstraint {
                id: cid.clone(),
                end_bone: fb,
                target: [0.0; 3],
                pole: None,
                foot_lock_y: Some(floor_y),
                weight: 1.0,
                chain_len: 2,
                pin_xz,
                target_ref: None,
                target_offset: [0.0; 3],
            };
            if let Some(ex) = rig.ik_chains.iter_mut().find(|c| c.id == cid) { *ex = ik; }
            else { rig.ik_chains.push(ik); }
        }
        Ok(())
    }

    /// `ik_foot <rigId> [side=both|l|r] [ground=true|false] [y=0.0] [pin=1] [weight=1.0] [t0=0 t1=1] [fade=0.08] [ease=cubic_in_out] [off]`
    /// High-level foot IK & ground lock with optional smooth timeline weight curve (prevents foot skating without hand-editing Eulers).
    pub(super) fn cmd_ik_foot(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: ik_foot <rigId> [side=both|l|r] [ground=true] [y=0.0] [weight=1.0] [t0=.. t1=..]")?.clone();
        if args.get(1).map(|s| matches!(s.to_lowercase().as_str(), "off" | "clear" | "none" | "0")).unwrap_or(false) {
            if let Some(rig) = self.state.rigs.get_mut(&rig_id) {
                rig.ik_chains.retain(|c| !c.id.starts_with("ik_foot_") && c.foot_lock_y.is_none());
            }
            return Ok(());
        }
        let mut side = "both".to_string();
        let mut ground = true;
        let mut floor_y: Option<f32> = None;
        let mut pin_xz = true;
        let mut weight = 1.0f32;
        let mut t0_opt: Option<f32> = None;
        let mut t1_opt: Option<f32> = None;
        let mut fade = 0.08f32;
        let mut ease = "cubic_in_out".to_string();
        let mut target_pos: Option<[f32; 3]> = None;

        for tok in args.get(1..).unwrap_or(&[]) {
            if let Some(rest) = tok.strip_prefix('@') {
                target_pos = Some(self.resolve_pos_expr(rest));
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "side" | "foot" => side = v.to_lowercase(),
                    "ground" | "lock" | "floor_lock" => ground = !matches!(v.to_lowercase().as_str(), "0" | "false" | "off" | "no"),
                    "y" | "floor" => floor_y = v.parse().ok(),
                    "pin" | "pin_xz" => pin_xz = !matches!(v.to_lowercase().as_str(), "0" | "false" | "off" | "no"),
                    "w" | "weight" => weight = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 1.0),
                    "t0" | "start" => t0_opt = v.parse().ok(),
                    "t1" | "end" => t1_opt = v.parse().ok(),
                    "fade" | "blend" => fade = v.parse::<f32>().unwrap_or(0.08).clamp(0.01, 2.0),
                    "ease" => ease = v.to_lowercase(),
                    "target" => target_pos = Some(self.resolve_pos_expr(v.trim_start_matches('@'))),
                    _ => {}
                }
            }
        }
        let rig = self.state.rigs.get_mut(&rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        let eff_y = floor_y.unwrap_or(rig.origin[1]);
        let matches_side = |bname: &str| -> bool {
            let l = bname.to_lowercase();
            let is_l = l.ends_with("_l") || l.contains("left") || l.ends_with(".l");
            let is_r = l.ends_with("_r") || l.contains("right") || l.ends_with(".r");
            match side.as_str() {
                "l" | "left" => is_l,
                "r" | "right" => is_r,
                _ => true,
            }
        };
        let mut foot_bones: Vec<String> = rig.bones.iter()
            .filter(|b| {
                let l = b.name.to_lowercase();
                (l.contains("foot") || l.contains("ankle") || l.contains("lower_l") || l.contains("lower_r")) && matches_side(&b.name)
            })
            .map(|b| b.name.clone())
            .collect();
        if foot_bones.is_empty() {
            foot_bones = rig.bones.iter()
                .filter(|b| {
                    let l = b.name.to_lowercase();
                    (l.contains("leg") || l.contains("shin")) && matches_side(&b.name)
                })
                .map(|b| b.name.clone())
                .collect();
        }
        if foot_bones.is_empty() {
            return Err(format!("no matching foot bones found in rig '{}' for side='{}'", rig_id, side));
        }
        let mut created_ids = Vec::new();
        for fb in foot_bones {
            let cid = format!("ik_foot_{}", fb);
            let ik = IkConstraint {
                id: cid.clone(),
                end_bone: fb,
                target: target_pos.unwrap_or([0.0, eff_y, 0.0]),
                pole: None,
                foot_lock_y: if ground { Some(eff_y) } else { None },
                weight,
                chain_len: 2,
                pin_xz: ground && pin_xz,
                target_ref: None,
                target_offset: [0.0; 3],
            };
            if let Some(ex) = rig.ik_chains.iter_mut().find(|c| c.id == cid) { *ex = ik; }
            else { rig.ik_chains.push(ik); }
            created_ids.push(cid);
        }
        if let (Some(t0), Some(t1)) = (t0_opt, t1_opt) {
            let cname = self.state.timeline.active_clip.clone();
            let dur = self.state.timeline.duration.max(t1 + fade).max(0.2);
            let clip = self.state.clips.entry(cname.clone()).or_insert_with(|| crate::anim::AnimClip::new(&cname, dur));
            for cid in created_ids {
                let key = format!("{}:ik:{}", rig_id, cid);
                let pre = (t0 - fade).max(0.0);
                let post = (t1 + fade).min(clip.duration.max(t1 + fade));
                clip.set_key(&key, "weight", pre, [0.0, 0.0, 0.0], &ease);
                clip.set_key(&key, "weight", t0, [weight, 0.0, 0.0], &ease);
                clip.set_key(&key, "weight", t1, [weight, 0.0, 0.0], &ease);
                clip.set_key(&key, "weight", post, [0.0, 0.0, 0.0], &ease);
            }
        }
        Ok(())
    }

    /// `ik_hand <rigId> [side=r|l|both] target=<obj|socket|rig:bone|@x,y,z> [pole=x,y,z] [off=dx,dy,dz] [weight=1.0] [t0=.. t1=..] [fade=0.08] [ease=cubic_in_out] [off]`
    /// High-level hand IK with target tracking & smooth timeline weight curves for weapon grips, grabs & impactful strikes.
    pub(super) fn cmd_ik_hand(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: ik_hand <rigId> [side=r|l|both] target=<obj|@x,y,z|rig:bone> [weight=1.0] [t0=.. t1=..]")?.clone();
        if args.get(1).map(|s| matches!(s.to_lowercase().as_str(), "off" | "clear" | "none" | "0")).unwrap_or(false) {
            if let Some(rig) = self.state.rigs.get_mut(&rig_id) {
                rig.ik_chains.retain(|c| !c.id.starts_with("ik_hand_"));
            }
            return Ok(());
        }
        let mut side = "r".to_string();
        let mut target = [0.0f32; 3];
        let mut target_ref: Option<String> = None;
        let mut target_offset = [0.0f32; 3];
        let mut pole: Option<[f32; 3]> = None;
        let mut weight = 1.0f32;
        let mut t0_opt: Option<f32> = None;
        let mut t1_opt: Option<f32> = None;
        let mut fade = 0.08f32;
        let mut ease = "cubic_in_out".to_string();

        for tok in args.get(1..).unwrap_or(&[]) {
            if let Some(rest) = tok.strip_prefix('@') {
                target = self.resolve_pos_expr(rest);
                target_ref = None;
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "side" | "hand" => side = v.to_lowercase(),
                    "target" | "t" | "follow" => {
                        if v.starts_with('@') || v.contains(',') {
                            target = self.resolve_pos_expr(v.trim_start_matches('@'));
                            target_ref = None;
                        } else {
                            target_ref = Some(self.resolve_rig_target(v));
                        }
                    }
                    "pole" | "p" => pole = Some(self.resolve_pos_expr(v)),
                    "off" | "offset" => target_offset = parse_vec3(v),
                    "w" | "weight" => weight = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 1.0),
                    "t0" | "start" => t0_opt = v.parse().ok(),
                    "t1" | "end" => t1_opt = v.parse().ok(),
                    "fade" | "blend" => fade = v.parse::<f32>().unwrap_or(0.08).clamp(0.01, 2.0),
                    "ease" => ease = v.to_lowercase(),
                    _ => {}
                }
            } else if matches!(tok.to_lowercase().as_str(), "l" | "r" | "left" | "right" | "both") {
                side = tok.to_lowercase();
            } else {
                target_ref = Some(self.resolve_rig_target(tok));
            }
        }
        let rig = self.state.rigs.get_mut(&rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        let matches_side = |bname: &str| -> bool {
            let l = bname.to_lowercase();
            let is_l = l.ends_with("_l") || l.contains("left") || l.ends_with(".l");
            let is_r = l.ends_with("_r") || l.contains("right") || l.ends_with(".r");
            match side.as_str() {
                "l" | "left" => is_l,
                "r" | "right" => is_r,
                _ => true,
            }
        };
        let mut hand_bones: Vec<String> = rig.bones.iter()
            .filter(|b| {
                let l = b.name.to_lowercase();
                (l.contains("hand") || l.contains("wrist")) && matches_side(&b.name)
            })
            .map(|b| b.name.clone())
            .collect();
        if hand_bones.is_empty() {
            hand_bones = rig.bones.iter()
                .filter(|b| {
                    let l = b.name.to_lowercase();
                    (l.contains("lower_arm") || l.contains("forearm") || l.contains("arm")) && matches_side(&b.name)
                })
                .map(|b| b.name.clone())
                .collect();
        }
        if hand_bones.is_empty() {
            return Err(format!("no matching hand bones found in rig '{}' for side='{}'", rig_id, side));
        }
        let mut created_ids = Vec::new();
        for hb in hand_bones {
            let cid = format!("ik_hand_{}", hb);
            let ik = IkConstraint {
                id: cid.clone(),
                end_bone: hb,
                target,
                pole,
                foot_lock_y: None,
                weight,
                chain_len: 2,
                pin_xz: false,
                target_ref: target_ref.clone(),
                target_offset,
            };
            if let Some(ex) = rig.ik_chains.iter_mut().find(|c| c.id == cid) { *ex = ik; }
            else { rig.ik_chains.push(ik); }
            created_ids.push(cid);
        }
        if let (Some(t0), Some(t1)) = (t0_opt, t1_opt) {
            let cname = self.state.timeline.active_clip.clone();
            let dur = self.state.timeline.duration.max(t1 + fade).max(0.2);
            let clip = self.state.clips.entry(cname.clone()).or_insert_with(|| crate::anim::AnimClip::new(&cname, dur));
            for cid in created_ids {
                let key = format!("{}:ik:{}", rig_id, cid);
                let pre = (t0 - fade).max(0.0);
                let post = (t1 + fade).min(clip.duration.max(t1 + fade));
                clip.set_key(&key, "weight", pre, [0.0, 0.0, 0.0], &ease);
                clip.set_key(&key, "weight", t0, [weight, 0.0, 0.0], &ease);
                clip.set_key(&key, "weight", t1, [weight, 0.0, 0.0], &ease);
                clip.set_key(&key, "weight", post, [0.0, 0.0, 0.0], &ease);
            }
        }
        Ok(())
    }

    /// `foot_plant <rigId> [floor=0] [sole=0] [clip=name]`
    /// Automatically adjusts `hips.y` at every keyframe so the lowest foot joint touches `floor + sole` (zero floating/sinking).
    pub(super) fn cmd_foot_plant(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: foot_plant <rigId> [floor=0] [sole=0] [clip=name]")?.clone();
        let mut floor_y = 0.0f32;
        let mut sole_off = 0.0f32;
        let mut clip_name = self.state.timeline.active_clip.clone();
        for tok in args.get(1..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_ascii_lowercase().as_str() {
                    "floor" | "y" => if let Ok(y) = v.parse::<f32>() { floor_y = y; },
                    "sole" | "pad" => if let Ok(s) = v.parse::<f32>() { sole_off = s; },
                    "clip" | "c" => clip_name = v.to_string(),
                    _ => {}
                }
            } else if let Ok(y) = tok.parse::<f32>() {
                floor_y = y;
            }
        }
        let target_y = floor_y + sole_off;
        let rig = self
            .state
            .rigs
            .get(&rig_id)
            .cloned()
            .ok_or_else(|| format!("foot_plant: rig '{}' not found", rig_id))?;
        let hips_idx = rig
            .bones
            .iter()
            .position(|b| {
                let l = b.name.to_ascii_lowercase();
                l == "hips" || l == "pelvis" || l == "lowertorso" || l == "humanoidrootpart" || l.ends_with(":hips")
            })
            .or_else(|| rig.bones.iter().position(|b| b.parent.is_none()))
            .ok_or_else(|| format!("foot_plant: rig '{}' has no root/hips bone", rig_id))?;
        let hips_name = rig.bones[hips_idx].name.clone();
        let foot_indices: Vec<usize> = rig
            .bones
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                let l = b.name.to_ascii_lowercase();
                l.contains("foot") || l.contains("toe") || l.contains("ankle") || l.contains("leg")
            })
            .map(|(i, _)| i)
            .collect();
        if foot_indices.is_empty() {
            return Err(format!("foot_plant: rig '{}' has no foot/leg bones", rig_id));
        }

        let rig_prefix = format!("{}:", rig_id);
        let hips_target = format!("{}:{}", rig_id, hips_name);
        let mut times: Vec<f32> = Vec::new();
        if let Some(clip) = self.state.clips.get(&clip_name) {
            for tr in &clip.tracks {
                if tr.target.starts_with(&rig_prefix) {
                    for k in &tr.keys {
                        if !times.iter().any(|&et| (et - k.time).abs() < 1e-4) {
                            times.push(k.time);
                        }
                    }
                }
            }
        }
        times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

        let min_foot_y_of = |world_pose: &[crate::math::Mat4]| -> f32 {
            let mut mfy = f32::INFINITY;
            for &bi in &foot_indices {
                let wm = world_pose[bi];
                let b = &rig.bones[bi];
                let head = wm.transform_point(Vec3::ZERO);
                let tail = wm.transform_point(Vec3::from_arr(b.tail) - Vec3::from_arr(b.head));
                mfy = mfy.min(head.y).min(tail.y);
            }
            mfy
        };

        if times.is_empty() {
            // Static pose: adjust hips rest `pos_offset[1]`
            let (wp, _, _) = rig.compute_pose_matrices(None, 0.0);
            let mfy = min_foot_y_of(&wp);
            if mfy.is_finite() {
                if let Some(rm) = self.state.rigs.get_mut(&rig_id) {
                    rm.bones[hips_idx].pos_offset[1] += target_y - mfy;
                }
            }
            return Ok(());
        }

        // Compute per-keyframe delta without mutating clip during evaluation
        let clip_snap = self.state.clips.get(&clip_name).cloned().unwrap();
        let mut updates: Vec<(f32, [f32; 3], String)> = Vec::with_capacity(times.len());
        for &t in &times {
            let (wp, _, _) = rig.compute_pose_matrices(Some(&clip_snap), t);
            let mfy = min_foot_y_of(&wp);
            if !mfy.is_finite() {
                continue;
            }
            let dy = target_y - mfy;
            let cur_pos = clip_snap.sample_pos_with_base(&hips_target, [0.0; 3], t);
            let ease = clip_snap
                .find_bone_track(&rig_id, &hips_name, "pos")
                .and_then(|tr| tr.keys.iter().find(|k| (k.time - t).abs() < 1e-4))
                .map(|k| k.ease.clone())
                .unwrap_or_else(|| "smooth".to_string());
            updates.push((t, [cur_pos[0], cur_pos[1] + dy, cur_pos[2]], ease));
        }

        if let Some(clip) = self.state.clips.get_mut(&clip_name) {
            // Clear any conflicting scalar/delta pos tracks on hips so planted `pos` is exact
            clip.tracks.retain(|tr| {
                !(tr.target == hips_target
                    && matches!(tr.prop.as_str(), "pos.y" | "dpos" | "dpos.y"))
            });
            for (t, val, ease) in updates {
                clip.set_key(&hips_target, "pos", t, val, &ease);
            }
        }
        Ok(())
    }

    // Time-windowed foot pinning: `pin_foot <rigId> <bone> t=t0..t1 [y=0.0] [blend=0.04]`
    pub(super) fn cmd_pin_foot(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: pin_foot <rigId> <bone> t=t0..t1 [y=0.0] [blend=0.04]")?.clone();
        let raw_bone = args.get(1).ok_or("missing foot bone name")?;
        let rig = self.state.rigs.get(&rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        let bone_names: Vec<String> = rig.bones.iter().map(|b| b.name.clone()).collect();
        let resolved = crate::anim::resolve_semantic_bone(raw_bone, &bone_names)
            .or_else(|| rig.canonical_bone_name(raw_bone).map(|s| s.to_string()))
            .ok_or_else(|| format!("bone '{}' not found on rig '{}'", raw_bone, rig_id))?;
        let mut t0 = 0.0f32;
        let mut t1 = self.state.timeline.duration.max(0.2);
        let mut floor_y = rig.origin[1];
        let mut blend = 0.04f32;
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "t" | "time" | "span" => {
                        if let Some((a, b)) = v.split_once("..") {
                            if let Ok(av) = a.parse::<f32>() { t0 = av.max(0.0); }
                            if let Ok(bv) = b.parse::<f32>() { t1 = bv.max(t0); }
                        }
                    }
                    "t0" | "start" => if let Ok(av) = v.parse::<f32>() { t0 = av.max(0.0); },
                    "t1" | "end" => if let Ok(bv) = v.parse::<f32>() { t1 = bv.max(0.0); },
                    "y" | "floor" => if let Ok(yv) = v.parse::<f32>() { floor_y = yv; },
                    "blend" | "fade" => if let Ok(bv) = v.parse::<f32>() { blend = bv.clamp(0.0, 0.25); },
                    _ => {}
                }
            }
        }
        if t1 < t0 { std::mem::swap(&mut t0, &mut t1); }
        let cid = format!("pin_{}_{}", resolved, (t0 * 100.0).round() as i32);
        let ik = IkConstraint {
            id: cid.clone(),
            end_bone: resolved,
            target: [0.0; 3],
            pole: None,
            foot_lock_y: Some(floor_y),
            weight: 0.0,
            chain_len: 2,
            pin_xz: true,
            target_ref: None,
            target_offset: [0.0; 3],
        };
        if let Some(rig_mut) = self.state.rigs.get_mut(&rig_id) {
            if let Some(ex) = rig_mut.ik_chains.iter_mut().find(|c| c.id == cid) {
                *ex = ik;
            } else {
                rig_mut.ik_chains.push(ik);
            }
        }
        let clip_name = self.state.timeline.active_clip.clone();
        let dur = self.state.timeline.duration.max(t1 + blend);
        let clip = self.state.clips.entry(clip_name.clone()).or_insert_with(|| crate::anim::AnimClip::new(&clip_name, dur));
        if dur > clip.duration { clip.duration = dur; }
        let target = format!("{}:ik:{}", rig_id, cid);
        if t0 > 1e-4 {
            let pre = (t0 - blend).max(0.0);
            clip.set_key(&target, "weight", pre, [0.0, 0.0, 0.0], "smooth");
        }
        clip.set_key(&target, "weight", t0, [1.0, 1.0, 1.0], "smooth");
        clip.set_key(&target, "weight", t1, [1.0, 1.0, 1.0], "smooth");
        if blend > 1e-4 {
            clip.set_key(&target, "weight", t1 + blend, [0.0, 0.0, 0.0], "smooth");
        }
        Ok(())
    }

    // `spring_bone <rigId> <bone|pattern> [stiff=1.2] [damp=0.45] [grav=0.35] [max=45] | spring_bone <rigId> clear`
    pub(super) fn cmd_spring_bone(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: spring_bone <rigId> <bone|pattern> [stiff=1.2] [damp=0.45] [grav=0.35] [max=45]")?;
        let pat = args.get(1).ok_or("missing bone name/pattern or 'clear'")?;
        let rig = self.state.rigs.get_mut(rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        if pat.eq_ignore_ascii_case("clear") || pat.eq_ignore_ascii_case("off") {
            rig.springs.clear();
            return Ok(());
        }
        let mut stiff = 1.2f32;
        let mut damp = 0.45f32;
        let mut grav = 0.30f32;
        let mut max_deg = 45.0f32;
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "stiff" | "stiffness" | "s" => stiff = v.parse::<f32>().unwrap_or(1.2).clamp(0.05, 5.0),
                    "damp" | "damping" | "d" => damp = v.parse::<f32>().unwrap_or(0.45).clamp(0.0, 0.95),
                    "grav" | "gravity" | "g" => grav = v.parse::<f32>().unwrap_or(0.30).clamp(-2.0, 3.0),
                    "max" | "max_deg" => max_deg = v.parse::<f32>().unwrap_or(45.0).clamp(5.0, 120.0),
                    _ => {}
                }
            }
        }
        let matched: Vec<String> = rig
            .bones
            .iter()
            .filter(|b| matches_wildcard(&b.name, pat))
            .map(|b| b.name.clone())
            .collect();
        if matched.is_empty() {
            return Err(format!("bone '{}' not found in rig '{}'", pat, rig_id));
        }
        for bn in matched {
            let sb = SpringBoneDef { bone: bn.clone(), stiffness: stiff, damping: damp, gravity: grav, max_deg };
            if let Some(ex) = rig.springs.iter_mut().find(|s| s.bone == bn) { *ex = sb; }
            else { rig.springs.push(sb); }
        }
        Ok(())
    }

    // `look_at <rigId> <bone> <@x,y,z|objId|rig:bone> [w=0.85] [max=55] | look_at <rigId> clear`
    pub(super) fn cmd_look_at(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: look_at <rigId> <bone> <@x,y,z|objId> [w=0.85] [max=55] | look_at <rigId> clear")?;
        let bone = args.get(1).ok_or("missing bone name or 'clear'")?;
        let rig = self.state.rigs.get_mut(rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        if bone.eq_ignore_ascii_case("clear") || bone.eq_ignore_ascii_case("off") {
            rig.look_ats.clear();
            return Ok(());
        }
        if rig.bone_index(bone).is_none() {
            return Err(format!("bone '{}' not found in rig '{}'", bone, rig_id));
        }
        let target = args.get(2).ok_or("missing target (@x,y,z or objId)")?.clone();
        let mut weight = 0.85f32;
        let mut max_deg = 55.0f32;
        for tok in args.get(3..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "w" | "weight" => weight = v.parse::<f32>().unwrap_or(0.85).clamp(0.0, 1.0),
                    "max" | "max_deg" => max_deg = v.parse::<f32>().unwrap_or(55.0).clamp(5.0, 160.0),
                    _ => {}
                }
            }
        }
        let la = LookAtConstraint { bone: bone.clone(), target, weight, max_deg };
        if let Some(ex) = rig.look_ats.iter_mut().find(|l| l.bone == *bone) { *ex = la; }
        else { rig.look_ats.push(la); }
        Ok(())
    }

    // `weight <objId|pattern> <rigId:boneName|auto>`
    pub(super) fn cmd_weight(&mut self, args: &[String]) -> Result<(), String> {
        let pat = args.first().ok_or("usage: weight <objId|pattern> <rigId:boneName|auto>")?;
        let spec = args.get(1).ok_or("missing rigId:boneName or 'auto'")?;
        let idxs = self.matching_indices(pat);
        if idxs.is_empty() {
            return Err(format!("object '{}' not found", pat));
        }
        let obj_ids: Vec<String> = idxs.iter().map(|&i| self.state.objects[i].id.clone()).collect();
        if spec.eq_ignore_ascii_case("auto") || spec.eq_ignore_ascii_case("clear") {
            for rig in self.state.rigs.values_mut() {
                for oid in &obj_ids {
                    rig.weight_overrides.remove(oid);
                }
            }
            return Ok(());
        }
        let (rid, bname) = spec.split_once(':').ok_or("expected <rigId>:<boneName>")?;
        let rig = self.state.rigs.get_mut(rid).ok_or_else(|| format!("rig '{}' not found", rid))?;
        if rig.bone_index(bname).is_none() {
            return Err(format!("bone '{}' not found in rig '{}'", bname, rid));
        }
        for oid in obj_ids {
            if !rig.bindings.contains(&oid) {
                rig.bindings.push(oid.clone());
            }
            rig.weight_overrides.insert(oid, bname.to_string());
        }
        Ok(())
    }

    // `follow_path <objId|cam> <splineId> [t0=0] [t1=2.4] [bank=24] [steps=12]`
    pub(super) fn cmd_follow_path(&mut self, args: &[String]) -> Result<(), String> {
        let target_id = args.first().ok_or("usage: follow_path <objId|cam> <splineId> [t0=0] [t1=2.4] [bank=24] [steps=12]")?;
        let curve_id = args.get(1).ok_or("missing splineId")?;
        let mut t0 = 0.0f32;
        let mut t1 = self.state.timeline.duration.max(0.5);
        let mut bank_deg = 20.0f32;
        let mut steps = 12usize;
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "t0" | "start" => t0 = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "t1" | "end" | "dur" => t1 = v.parse::<f32>().unwrap_or(t1).max(0.1),
                    "bank" | "roll" => bank_deg = v.parse::<f32>().unwrap_or(20.0).clamp(-75.0, 75.0),
                    "steps" | "n" => steps = v.parse::<usize>().unwrap_or(12).clamp(3, 64),
                    _ => {}
                }
            }
        }
        let curve_obj = self.state.objects.iter().find(|o| o.id == *curve_id).cloned().ok_or_else(|| format!("curve '{}' not found", curve_id))?;
        let spec = curve_obj.params.first().map(|s| s.as_str()).unwrap_or("");
        let sep = if spec.contains('|') { '|' } else { ';' };
        let ctrl_local: Vec<Vec3> = spec.split(sep).filter(|s| !s.trim().is_empty()).filter_map(|part| {
            let nums: Vec<f32> = part.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if nums.len() >= 3 { Some(Vec3::new(nums[0], nums[1], nums[2])) } else { None }
        }).collect();
        if ctrl_local.len() < 2 {
            return Err("curve needs at least 2 control points".into());
        }
        let wm = self.world_matrix(curve_id);
        let ctrl: Vec<Vec3> = ctrl_local.into_iter().map(|p| wm.transform_point(p)).collect();
        let n = ctrl.len();
        let sample = |u: f32| -> Vec3 {
            let sc = u.clamp(0.0, 1.0) * (n - 1) as f32;
            let seg = (sc.floor() as usize).min(n - 2);
            let lt = sc - seg as f32;
            catmull_v3(ctrl[seg.saturating_sub(1)], ctrl[seg], ctrl[(seg + 1).min(n - 1)], ctrl[(seg + 2).min(n - 1)], lt)
        };
        let cname = self.state.timeline.active_clip.clone();
        let def_dur = self.state.timeline.duration.max(t1);
        let clip = self.state.clips.entry(cname).or_insert_with(|| AnimClip::new(&self.state.timeline.active_clip, def_dur));
        let mut prev_yaw: Option<f32> = None;
        for i in 0..=steps {
            let u = i as f32 / steps as f32;
            let t = t0 + (t1 - t0) * u;
            let p = sample(u);
            let pa = sample((u - 0.025).max(0.0));
            let pb = sample((u + 0.025).min(1.0));
            let tang = (pb - pa).norm();
            clip.set_key(target_id, "pos", t, p.to_arr(), "spline");
            if target_id == "cam" {
                let look = p + tang * 2.0;
                clip.set_key("cam", "target", t, look.to_arr(), "spline");
            } else {
                let yaw = tang.x.atan2(tang.z).to_degrees();
                let pitch = (-tang.y.clamp(-1.0, 1.0)).asin().to_degrees();
                let dyaw = prev_yaw.map(|py| {
                    let mut d = yaw - py;
                    while d > 180.0 { d -= 360.0; }
                    while d < -180.0 { d += 360.0; }
                    d
                }).unwrap_or(0.0);
                prev_yaw = Some(yaw);
                let roll = (-dyaw * 0.65).clamp(-bank_deg.abs(), bank_deg.abs());
                clip.set_key(target_id, "rot", t, [pitch, yaw, roll], "spline");
            }
        }
        if clip.duration > self.state.timeline.duration {
            self.state.timeline.duration = clip.duration;
        }
        Ok(())
    }

    pub(super) fn parse_vec3_or_scalar(raw: &str) -> [f32; 3] {
        let s = raw.trim();
        if s.starts_with('#') {
            return crate::textures::hex_to_rgb_f32(s);
        }
        if !s.contains(',') {
            let v = s.parse::<f32>().unwrap_or(0.0);
            return [v, v, v];
        }
        parse_vec3(s)
    }

    /// Fuzzy Levenshtein error hint for AI self-correction on typos in commands, objects, rigs, bones, or clips.
    pub(super) fn error_hint(&self, line: &str, err: &str) -> String {
        let low = err.to_lowercase();
        let toks: Vec<&str> = line.split_whitespace().collect();
        if low.contains("unknown command") {
            let cmd = toks.first().copied().unwrap_or("");
            let known = [
                "box", "rbox", "sphere", "cyl", "rcyl", "cone", "torus", "capsule", "spline", "loft", "sdf",
                "mat", "tex", "mod", "move", "rot", "scale", "set", "clone", "del", "parent", "snap",
                "mirror_obj", "mirror_group", "along", "ring_array", "palette", "forge", "ground", "stack",
                "light", "light_rig", "fog", "cam", "env", "preset", "rig", "add_bone", "bone_chain", "bind", "attach", "pose", "ik", "ik_track",
                "foot_lock", "spring_bone", "look_at", "weight", "follow_path", "motion_trail", "clip", "clip_blend", "nla", "seq",
                "key", "kf", "pose_key", "act", "anim_preset", "anim_edit", "anim_overlap", "anim_retarget",
                "bake_anim", "hitstop", "event", "emitter", "vfx", "fx", "time", "morph", "morph_pack", "collider",
            ];
            if let Some(best) = closest_match(cmd, &known) {
                return format!("did you mean '{}'?", best);
            }
        } else if low.contains("bone") && low.contains("not found") {
            let target = toks.get(2).or_else(|| toks.get(1)).copied().unwrap_or("");
            let mut bones: Vec<&str> = Vec::new();
            for r in self.state.rigs.values() {
                for b in &r.bones { bones.push(&b.name); }
            }
            if let Some(best) = closest_match(target, &bones) {
                return format!("did you mean bone '{}'?", best);
            }
        } else if low.contains("rig") && low.contains("not found") {
            let target = toks.get(1).copied().unwrap_or("");
            let rigs: Vec<&str> = self.state.rigs.keys().map(|s| s.as_str()).collect();
            if let Some(best) = closest_match(target, &rigs) {
                return format!("did you mean rig '{}'?", best);
            }
        } else if low.contains("clip") && low.contains("not found") {
            let target = toks.get(2).or_else(|| toks.get(1)).copied().unwrap_or("");
            let clips: Vec<&str> = self.state.clips.keys().map(|s| s.as_str()).collect();
            if let Some(best) = closest_match(target, &clips) {
                return format!("did you mean clip '{}'?", best);
            }
        } else if low.contains("object") && low.contains("not found") {
            let target = toks.get(1).copied().unwrap_or("");
            let objs: Vec<&str> = self.state.objects.iter().map(|o| o.id.as_str()).collect();
            if let Some(best) = closest_match(target, &objs) {
                return format!("did you mean object '{}'?", best);
            }
        }
        String::new()
    }
}

fn levenshtein(a: &str, b: &str) -> usize {
    let av: Vec<char> = a.chars().collect();
    let bv: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=bv.len()).collect();
    let mut cur = vec![0usize; bv.len() + 1];
    for (i, &ac) in av.iter().enumerate() {
        cur[0] = i + 1;
        for (j, &bc) in bv.iter().enumerate() {
            let cost = if ac == bc { 0 } else { 1 };
            cur[j + 1] = (prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[bv.len()]
}

fn closest_match<'a>(needle: &str, haystack: &[&'a str]) -> Option<&'a str> {
    if needle.is_empty() || haystack.is_empty() { return None; }
    let nlow = needle.to_lowercase();
    let mut best: Option<(&'a str, usize)> = None;
    for &cand in haystack {
        let d = levenshtein(&nlow, &cand.to_lowercase());
        let max_d = (nlow.len().max(cand.len()) / 2).clamp(1, 4);
        if d <= max_d && best.map(|(_, bd)| d < bd).unwrap_or(true) {
            best = Some((cand, d));
        }
    }
    best.map(|(s, _)| s)
}
