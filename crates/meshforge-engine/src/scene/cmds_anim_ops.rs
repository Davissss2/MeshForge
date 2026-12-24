// Compact Multi-Bone Pose Keyframing & Procedural AAA Animation Polish Commands
// Commands: kf (pose block), anim_edit, anim_overlap, anim_retarget, bake_anim

use std::collections::HashMap;

use crate::anim::nla::NlaStrip;
use crate::anim::ops::{
    additive_clip, apply_anim_physics, apply_overlap_and_life, bake_rig_clip, exaggerate_clip,
    loop_fix_clip, mirror_clip, retarget_clip, retime_clip, simplify_clip, smooth_clip,
};
use crate::anim::{resolve_semantic_bone, AnimClip};
use crate::math::Vec3;
use super::eval::{parse_scale3, parse_vec3};
use super::SceneEngine;

fn split_kf_prop_suffix(lhs: &str) -> Option<(&str, &'static str)> {
    const SUFFIXES: &[(&str, &str)] = &[
        (".dpos.x", "dpos.x"), (".dpos.y", "dpos.y"), (".dpos.z", "dpos.z"),
        (".dp.x", "dpos.x"), (".dp.y", "dpos.y"), (".dp.z", "dpos.z"),
        (".drot.x", "drot.x"), (".drot.y", "drot.y"), (".drot.z", "drot.z"),
        (".dr.x", "drot.x"), (".dr.y", "drot.y"), (".dr.z", "drot.z"),
        (".dscale.x", "dscale.x"), (".dscale.y", "dscale.y"), (".dscale.z", "dscale.z"),
        (".ds.x", "dscale.x"), (".ds.y", "dscale.y"), (".ds.z", "dscale.z"),
        (".pos.x", "pos.x"), (".pos.y", "pos.y"), (".pos.z", "pos.z"),
        (".p.x", "pos.x"), (".p.y", "pos.y"), (".p.z", "pos.z"),
        (".rot.x", "rot.x"), (".rot.y", "rot.y"), (".rot.z", "rot.z"),
        (".r.x", "rot.x"), (".r.y", "rot.y"), (".r.z", "rot.z"),
        (".scale.x", "scale.x"), (".scale.y", "scale.y"), (".scale.z", "scale.z"),
        (".s.x", "scale.x"), (".s.y", "scale.y"), (".s.z", "scale.z"),
        (".dpos", "dpos"), (".dp", "dpos"),
        (".drot", "drot"), (".dr", "drot"),
        (".dscale", "dscale"), (".ds", "dscale"),
        (".pos", "pos"), (".p", "pos"),
        (".rot", "rot"), (".r", "rot"),
        (".scale", "scale"), (".s", "scale"),
        (".ik", "ik"),
    ];
    for &(suf, prop) in SUFFIXES {
        if let Some(base) = lhs.strip_suffix(suf) {
            if !base.is_empty() {
                return Some((base, prop));
            }
        }
    }
    None
}

pub(super) fn parse_bezier_tangents(v: &str) -> Result<[f32; 4], String> {
    let nums: Vec<f32> = v
        .trim_matches(|c| c == '"' || c == '\'' || c == '(' || c == ')')
        .split(',')
        .filter_map(|s| s.trim().parse::<f32>().ok())
        .collect();
    if nums.len() < 4 {
        return Err(format!("invalid tan='{}' (expected x1,y1,x2,y2)", v));
    }
    Ok([
        nums[0].clamp(0.0, 1.0),
        nums[1],
        nums[2].clamp(0.0, 1.0),
        nums[3],
    ])
}

impl SceneEngine {
    /// Ultra-compact single-line multi-bone keyframe block:
    /// `kf <rig> <t> [ease=smooth] [clip=name] hips=p:0,-0.1,0|r:10,-45,0 chest=-10,-35,0 arm_r=-135,-30,45 forearm_r.r=-75,0,0 head.s=1.08,0.94,1.08 [ev=hit:blade]`
    /// Falls back to standard `cmd_key` if arguments look like `kf <target> <prop> <t> <val>`.
    pub(super) fn cmd_kf_dispatch(&mut self, args: &[String]) -> Result<(), String> {
        let is_pose_block = args.len() >= 3
            && self.state.rigs.contains_key(&args[0])
            && args[1].parse::<f32>().is_ok()
            && args[2..].iter().any(|tok| tok.contains('='));
        if is_pose_block {
            self.cmd_kf_pose(args)
        } else {
            self.cmd_key(args)
        }
    }

    pub(super) fn cmd_kf_pose(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: kf <rig> <t> [ease=smooth] [clip=name] <bone>=rx,ry,rz|<bone>.p=x,y,z|<bone>.s=sx,sy,sz ...")?;
        let t: f32 = args.get(1).ok_or("missing keyframe time")?.parse().map_err(|_| "invalid keyframe time")?;
        let rig = self.state.rigs.get(rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        let bone_names: Vec<String> = rig.bones.iter().map(|b| b.name.clone()).collect();

        let mut ease = "smooth".to_string();
        let mut tangents: Option<[f32; 4]> = None;
        let mut clip_name = self.state.timeline.active_clip.clone();
        let mut assignments: Vec<(String, String, [f32; 3])> = Vec::new();
        let mut ik_requests: Vec<(String, [f32; 3], Option<[f32; 3]>)> = Vec::new();
        let mut events: Vec<(String, String)> = Vec::new();

        for tok in args.get(2..).unwrap_or(&[]) {
            let Some((lhs, rhs)) = tok.split_once('=') else {
                let tl = tok.to_lowercase();
                if matches!(
                    tl.as_str(),
                    "linear" | "smooth" | "spline" | "cubic_in_out" | "step" | "constant" | "snap"
                        | "ease_in" | "ease_out" | "quad_in" | "quad_out" | "quad_in_out"
                        | "expo_in" | "expo_out" | "expo_in_out" | "back_in" | "back_out" | "back_in_out"
                        | "elastic" | "elastic_out" | "overshoot" | "bounce"
                ) {
                    ease = tl;
                }
                continue;
            };
            let kl = lhs.to_lowercase();
            match kl.as_str() {
                "ease" | "e" | "easing" => {
                    ease = rhs.trim_matches(|c| c == '"' || c == '\'').to_lowercase();
                    continue;
                }
                "tan" | "tangent" | "tangents" | "bezier" => {
                    tangents = Some(parse_bezier_tangents(rhs)?);
                    continue;
                }
                "clip" | "c" => {
                    clip_name = rhs.to_string();
                    continue;
                }
                "ev" | "event" | "marker" => {
                    if let Some((ename, earg)) = rhs.split_once(':') {
                        events.push((ename.to_string(), earg.to_string()));
                    } else {
                        events.push((rhs.to_string(), String::new()));
                    }
                    continue;
                }
                _ => {}
            }

            // Support `bone.p=...`, `bone.pos.x|y|z=...`, `bone.dpos=...`, `bone.r=...`, `bone.rot.x|y|z=...`, `bone.drot=...`,
            // `bone.s=...`, `bone.s.x|y|z=...`, `bone.pos+=...`, `bone.rot.y+=...`, `bone.ik=@x,y,z`,
            // OR `bone=@x,y,z[|pole:px,py,pz][|r:rx,ry,rz]`, OR `bone=p:...|r:...|s:...`, OR `bone=rx,ry,rz`
            let (lhs_clean, is_plus_eq) = if let Some(stripped) = lhs.strip_suffix('+') {
                (stripped, true)
            } else {
                (lhs, false)
            };
            let (raw_bone, explicit_prop) = if let Some((b, suffix)) = split_kf_prop_suffix(lhs_clean) {
                let mapped = if is_plus_eq {
                    match suffix {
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
                    suffix
                };
                (b, Some(mapped))
            } else if is_plus_eq {
                (lhs_clean, Some("drot"))
            } else {
                (lhs_clean, None)
            };

            let resolved = resolve_semantic_bone(raw_bone, &bone_names)
                .or_else(|| rig.canonical_bone_name(raw_bone).map(|s| s.to_string()))
                .ok_or_else(|| format!("bone '{}' not found on rig '{}'", raw_bone, rig_id))?;
            let target = format!("{}:{}", rig_id, resolved);

            if explicit_prop == Some("ik") {
                let mut ik_tgt: Option<[f32; 3]> = None;
                let mut pole: Option<[f32; 3]> = None;
                for seg in rhs.split('|') {
                    let s = seg.trim();
                    if let Some(v) = s.strip_prefix("pole:").or_else(|| s.strip_prefix("p:")) {
                        pole = Some(self.resolve_pos_expr(v.trim_start_matches('@')));
                    } else if !s.is_empty() {
                        ik_tgt = Some(self.resolve_pos_expr(s.trim_start_matches("ik:").trim_start_matches('@')));
                    }
                }
                if let Some(pt) = ik_tgt {
                    ik_requests.push((resolved, pt, pole));
                }
            } else if let Some(prop) = explicit_prop {
                let val = if prop == "scale" {
                    parse_scale3(rhs)
                } else if prop.contains('.') {
                    let sv = rhs.trim().parse::<f32>().unwrap_or(0.0);
                    [sv, sv, sv]
                } else {
                    parse_vec3(rhs)
                };
                assignments.push((target, prop.to_string(), val));
            } else if rhs.contains('|')
                || rhs.contains(':')
                || rhs.starts_with('@')
            {
                let mut ik_tgt: Option<[f32; 3]> = None;
                let mut ik_pole: Option<[f32; 3]> = None;
                let mut rot_accum: Option<[f32; 3]> = None;
                let bone_ref = rig.bone_index(&resolved).map(|bi| &rig.bones[bi]);
                // Split by `|`, and also allow comma-separated semantic verbs like `lift:45,fwd:60,twist:15`
                let mut segs: Vec<&str> = Vec::new();
                for pipe_seg in rhs.split('|') {
                    let ps = pipe_seg.trim();
                    let is_multi_verb = ps.contains(',')
                        && ps.split(',').all(|part| {
                            let pl = part.trim();
                            pl.starts_with("bend:")
                                || pl.starts_with("twist:")
                                || pl.starts_with("raise:")
                                || pl.starts_with("lift:")
                                || pl.starts_with("fwd:")
                                || pl.starts_with("spread:")
                                || pl.starts_with("side:")
                                || pl.starts_with("lean:")
                                || pl.starts_with("arch:")
                        });
                    if is_multi_verb {
                        for sub in ps.split(',') {
                            segs.push(sub.trim());
                        }
                    } else {
                        segs.push(ps);
                    }
                }
                for s in segs {
                    if let Some(v) = s.strip_prefix("ik:") {
                        ik_tgt = Some(self.resolve_pos_expr(v.trim_start_matches('@')));
                    } else if let Some(v) = s.strip_prefix('@') {
                        ik_tgt = Some(self.resolve_pos_expr(v));
                    } else if let Some(v) = s.strip_prefix("pole:") {
                        ik_pole = Some(self.resolve_pos_expr(v.trim_start_matches('@')));
                    } else if let Some(v) = s.strip_prefix("p:").or_else(|| s.strip_prefix("pos:")) {
                        assignments.push((target.clone(), "pos".into(), parse_vec3(v)));
                    } else if let Some(v) = s.strip_prefix("r:").or_else(|| s.strip_prefix("rot:")) {
                        let rv = parse_vec3(v);
                        let acc = rot_accum.get_or_insert([0.0; 3]);
                        acc[0] += rv[0]; acc[1] += rv[1]; acc[2] += rv[2];
                    } else if let Some(v) = s.strip_prefix("bend:").or_else(|| s.strip_prefix("fwd:")).or_else(|| s.strip_prefix("lean:")) {
                        let deg = v.parse::<f32>().unwrap_or(0.0);
                        let d = anatomical_bone_euler(bone_ref, &resolved, "bend", deg);
                        let acc = rot_accum.get_or_insert([0.0; 3]);
                        acc[0] += d[0]; acc[1] += d[1]; acc[2] += d[2];
                    } else if let Some(v) = s.strip_prefix("arch:") {
                        let deg = v.parse::<f32>().unwrap_or(0.0);
                        let d = anatomical_bone_euler(bone_ref, &resolved, "bend", -deg);
                        let acc = rot_accum.get_or_insert([0.0; 3]);
                        acc[0] += d[0]; acc[1] += d[1]; acc[2] += d[2];
                    } else if let Some(v) = s.strip_prefix("twist:") {
                        let deg = v.parse::<f32>().unwrap_or(0.0);
                        let d = anatomical_bone_euler(bone_ref, &resolved, "twist", deg);
                        let acc = rot_accum.get_or_insert([0.0; 3]);
                        acc[0] += d[0]; acc[1] += d[1]; acc[2] += d[2];
                    } else if let Some(v) = s.strip_prefix("raise:").or_else(|| s.strip_prefix("lift:")) {
                        let deg = v.parse::<f32>().unwrap_or(0.0);
                        let d = anatomical_bone_euler(bone_ref, &resolved, "raise", deg);
                        let acc = rot_accum.get_or_insert([0.0; 3]);
                        acc[0] += d[0]; acc[1] += d[1]; acc[2] += d[2];
                    } else if let Some(v) = s.strip_prefix("spread:").or_else(|| s.strip_prefix("side:")) {
                        let deg = v.parse::<f32>().unwrap_or(0.0);
                        let d = anatomical_bone_euler(bone_ref, &resolved, "spread", deg);
                        let acc = rot_accum.get_or_insert([0.0; 3]);
                        acc[0] += d[0]; acc[1] += d[1]; acc[2] += d[2];
                    } else if let Some(v) = s.strip_prefix("s:").or_else(|| s.strip_prefix("scale:")) {
                        assignments.push((target.clone(), "scale".into(), parse_scale3(v)));
                    } else if !s.is_empty() {
                        let rv = parse_vec3(s);
                        let acc = rot_accum.get_or_insert([0.0; 3]);
                        acc[0] += rv[0]; acc[1] += rv[1]; acc[2] += rv[2];
                    }
                }
                if let Some(r_final) = rot_accum {
                    assignments.push((target.clone(), "rot".into(), r_final));
                }
                if let Some(pt) = ik_tgt {
                    ik_requests.push((resolved, pt, ik_pole));
                }
            } else {
                assignments.push((target, "rot".into(), parse_vec3(rhs)));
            }
        }

        // Solve any inline world-space 2-bone IK targets (`hand_r=@x,y,z|pole:px,py,pz`) on top of the posed FK torso!
        if !ik_requests.is_empty() {
            let mut temp_rig = self.state.rigs.get(rig_id).unwrap().clone();
            // Seed with existing clip pose at `t` so unspecified parent bones (hips/chest) match this timestamp
            if let Some(existing_clip) = self.state.clips.get(&clip_name) {
                let eval_t = existing_clip.remap_time(t);
                for b in &mut temp_rig.bones {
                    if let Some(tr) = existing_clip.find_bone_track(rig_id, &b.name, "rot") {
                        b.rot = crate::math::quat_to_euler_deg(tr.sample_quat(eval_t));
                    }
                    if let Some(tr) = existing_clip.find_bone_track(rig_id, &b.name, "pos") {
                        b.pos_offset = tr.sample(eval_t);
                    }
                    if let Some(tr) = existing_clip.find_bone_track(rig_id, &b.name, "scale") {
                        b.scale = tr.sample(eval_t);
                    }
                }
            }
            // Apply current kf line's FK overrides first so shoulder/hip world positions are exact
            let prefix = format!("{}:", rig_id);
            for (tgt, prop, val) in &assignments {
                if let Some(bn) = tgt.strip_prefix(&prefix) {
                    if let Some(bi) = temp_rig.bone_index(bn) {
                        match prop.as_str() {
                            "rot" => temp_rig.bones[bi].rot = *val,
                            "pos" => temp_rig.bones[bi].pos_offset = *val,
                            "scale" => temp_rig.bones[bi].scale = *val,
                            _ => {}
                        }
                    }
                }
            }
            for (end_bone, ik_pt, pole_opt) in ik_requests {
                crate::rig::solve_two_bone_ik_pole(&mut temp_rig, &end_bone, ik_pt, pole_opt)?;
                if let Some(end_idx) = temp_rig.bone_index(&end_bone) {
                    if let Some(mid_name) = temp_rig.bones[end_idx].parent.clone() {
                        if let Some(mid_idx) = temp_rig.bone_index(&mid_name) {
                            let mid_rot = temp_rig.bones[mid_idx].rot;
                            if let Some(gp_name) = temp_rig.bones[mid_idx].parent.clone() {
                                if let Some(gp_idx) = temp_rig.bone_index(&gp_name) {
                                    let gp_rot = temp_rig.bones[gp_idx].rot;
                                    assignments.push((format!("{}:{}", rig_id, gp_name), "rot".into(), gp_rot));
                                }
                            }
                            assignments.push((format!("{}:{}", rig_id, mid_name), "rot".into(), mid_rot));
                        }
                    }
                }
            }
        }

        if assignments.is_empty() && events.is_empty() {
            return Err("kf pose block had 0 bone assignments (e.g. `kf hero 0.4 ease=snap hips=0,35,0 arm_r=-110,15,30`)".into());
        }
        let def_dur = self.state.timeline.duration.max(t.max(0.1));
        let clip = self.state.clips.entry(clip_name.clone()).or_insert_with(|| AnimClip::new(&clip_name, def_dur));
        for (tgt, prop, val) in assignments {
            clip.set_key(&tgt, &prop, t, val, &ease);
            if let Some(tan) = tangents {
                let p = prop.to_lowercase();
                if let Some(tr) = clip.tracks.iter_mut().find(|tr| tr.target == tgt && tr.prop == p) {
                    if let Some(k) = tr.keys.iter_mut().find(|k| (k.time - t.max(0.0)).abs() < 1e-4) {
                        k.tangents = Some(tan);
                    }
                }
            }
        }
        for (ename, earg) in events {
            clip.add_event(t, &ename, &earg);
        }
        if clip.duration > self.state.timeline.duration {
            self.state.timeline.duration = clip.duration;
        }
        self.state.timeline.active_clip = clip_name;
        Ok(())
    }

    /// Procedural clip editing operators:
    /// `anim_edit mirror|retime|reverse|loop_fix|smooth|simplify|exaggerate|additive ...`
    pub(super) fn cmd_anim_edit(&mut self, args: &[String]) -> Result<(), String> {
        let op = args
            .first()
            .ok_or("usage: anim_edit <mirror|retime|reverse|loop_fix|smooth|simplify|exaggerate|additive> [clip] [args...]")?
            .to_lowercase();

        if op == "additive" || op == "add_layer" {
            let out_name = args.get(1).ok_or("usage: anim_edit additive <outName> <baseClip> <deltaClip> [mask=all] [w=1.0]")?.clone();
            let base_name = args.get(2).ok_or("missing baseClip")?;
            let delta_name = args.get(3).ok_or("missing deltaClip")?;
            let mut mask = "all".to_string();
            let mut weight = 1.0f32;
            for tok in args.get(4..).unwrap_or(&[]) {
                if let Some((k, v)) = tok.split_once('=') {
                    match k.to_lowercase().as_str() {
                        "mask" | "m" => mask = v.to_lowercase(),
                        "w" | "weight" => weight = v.parse().unwrap_or(1.0),
                        _ => {}
                    }
                } else if let Ok(v) = tok.parse::<f32>() {
                    weight = v;
                }
            }
            let base = self.state.clips.get(base_name).cloned().ok_or_else(|| format!("clip '{}' not found", base_name))?;
            let delta = self.state.clips.get(delta_name).cloned().ok_or_else(|| format!("clip '{}' not found", delta_name))?;
            let res = additive_clip(&out_name, &base, &delta, &mask, weight);
            let dur = res.duration;
            self.state.clips.insert(out_name.clone(), res);
            self.state.timeline.active_clip = out_name;
            self.state.timeline.duration = dur;
            return Ok(());
        }

        // Resolve target clip (optional 2nd arg if it matches an existing clip name; otherwise active clip)
        let (cname, rest_start) = match args.get(1) {
            Some(cand) if self.state.clips.contains_key(cand) => (cand.clone(), 2usize),
            _ => (self.state.timeline.active_clip.clone(), 1usize),
        };
        let rest = args.get(rest_start..).unwrap_or(&[]);
        let mut out_override: Option<String> = None;
        for tok in rest {
            if let Some((k, v)) = tok.split_once('=') {
                if matches!(k.to_lowercase().as_str(), "out" | "as" | "name") {
                    out_override = Some(v.to_string());
                }
            }
        }
        let src = self.state.clips.get(&cname).cloned().ok_or_else(|| format!("clip '{}' not found", cname))?;

        let mut edited = match op.as_str() {
            "mirror" | "flip" => mirror_clip(&src),
            "reverse" | "rev" => retime_clip(&src, 1.0, 0.0, true),
            "retime" | "speed" | "scale_time" => {
                let mut scale = 1.0f32;
                let mut shift = 0.0f32;
                let mut rev = false;
                for tok in rest {
                    if let Some((k, v)) = tok.split_once('=') {
                        match k.to_lowercase().as_str() {
                            "scale" | "s" => scale = v.parse().unwrap_or(1.0),
                            "speed" => {
                                let sp = v.parse::<f32>().unwrap_or(1.0).max(0.05);
                                scale = 1.0 / sp;
                            }
                            "dur" | "duration" => {
                                let td = v.parse::<f32>().unwrap_or(src.duration).max(0.1);
                                scale = td / src.duration.max(0.05);
                            }
                            "shift" | "offset" => shift = v.parse().unwrap_or(0.0),
                            "reverse" | "rev" => rev = v == "1" || v.eq_ignore_ascii_case("true"),
                            _ => {}
                        }
                    } else if let Ok(v) = tok.parse::<f32>() {
                        scale = v;
                    }
                }
                retime_clip(&src, scale, shift, rev)
            }
            "loop_fix" | "loop" | "close_loop" => {
                let mut blend = 0.16f32;
                for tok in rest {
                    if let Some((k, v)) = tok.split_once('=') {
                        if matches!(k.to_lowercase().as_str(), "blend" | "b" | "frac") {
                            blend = v.parse().unwrap_or(0.16);
                        }
                    } else if let Ok(v) = tok.parse::<f32>() {
                        blend = v;
                    }
                }
                loop_fix_clip(&src, blend)
            }
            "smooth" | "filter" => {
                let mut passes = 2usize;
                for tok in rest {
                    if let Some((k, v)) = tok.split_once('=') {
                        if matches!(k.to_lowercase().as_str(), "passes" | "p" | "n") {
                            passes = v.parse().unwrap_or(2);
                        }
                    } else if let Ok(v) = tok.parse::<usize>() {
                        passes = v;
                    }
                }
                smooth_clip(&src, passes)
            }
            "simplify" | "reduce" | "rdp" => {
                let mut tol_deg = 1.2f32;
                let mut tol_pos = 0.005f32;
                for tok in rest {
                    if let Some((k, v)) = tok.split_once('=') {
                        match k.to_lowercase().as_str() {
                            "tol" | "deg" | "rot" => {
                                tol_deg = v.parse().unwrap_or(1.2);
                                tol_pos = (tol_deg * 0.004).max(0.002);
                            }
                            "pos" => tol_pos = v.parse().unwrap_or(0.005),
                            _ => {}
                        }
                    } else if let Ok(v) = tok.parse::<f32>() {
                        tol_deg = v;
                        tol_pos = (v * 0.004).max(0.002);
                    }
                }
                simplify_clip(&src, tol_deg, tol_pos)
            }
            "exaggerate" | "amp" | "scale_amp" => {
                let mut factor = 1.25f32;
                for tok in rest {
                    if let Some((k, v)) = tok.split_once('=') {
                        if matches!(k.to_lowercase().as_str(), "factor" | "f" | "amp" | "scale") {
                            factor = v.parse().unwrap_or(1.25);
                        }
                    } else if let Ok(v) = tok.parse::<f32>() {
                        factor = v;
                    }
                }
                exaggerate_clip(&src, factor)
            }
            other => {
                return Err(format!(
                    "unknown anim_edit op '{}' (use mirror|retime|reverse|loop_fix|smooth|simplify|exaggerate|additive)",
                    other
                ));
            }
        };

        let target_name = out_override.unwrap_or(cname);
        edited.name = target_name.clone();
        let dur = edited.duration;
        self.state.clips.insert(target_name.clone(), edited);
        self.state.timeline.active_clip = target_name;
        self.state.timeline.duration = dur;
        Ok(())
    }

    /// Automatic overlapping action / follow-through & organic idle breathing layer:
    /// `anim_overlap <rig> [chain=all|spine|arms|tail|wings] [delay=0.045] [drag=1.15] [breathe=0.0] [clip=name]`
    pub(super) fn cmd_anim_overlap(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: anim_overlap <rig> [chain=all|spine|arms|tail|wings] [delay=0.045] [drag=1.15] [breathe=0.0]")?;
        let rig = self.state.rigs.get(rig_id).cloned().ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        let mut chain = "all".to_string();
        let mut delay = 0.045f32;
        let mut drag = 1.15f32;
        let mut breathe = 0.0f32;
        let mut cname = self.state.timeline.active_clip.clone();
        let mut out_name: Option<String> = None;

        for tok in args.get(1..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "chain" | "c" | "mask" => chain = v.to_lowercase(),
                    "delay" | "lag" | "d" => delay = v.parse().unwrap_or(0.045),
                    "drag" | "whip" | "amp" => drag = v.parse().unwrap_or(1.15),
                    "breathe" | "life" | "idle" => breathe = v.parse().unwrap_or(0.6),
                    "clip" => cname = v.to_string(),
                    "out" | "as" => out_name = Some(v.to_string()),
                    _ => {}
                }
            }
        }
        let src = self.state.clips.get(&cname).cloned().ok_or_else(|| format!("clip '{}' not found", cname))?;
        let mut res = apply_overlap_and_life(&src, &rig, &chain, delay, drag, breathe);
        let target_name = out_name.unwrap_or(cname);
        res.name = target_name.clone();
        self.state.clips.insert(target_name.clone(), res);
        self.state.timeline.active_clip = target_name;
        Ok(())
    }

    /// Retarget clip across rig topologies (`humanoid <-> r6 <-> r15 <-> mixamo <-> mech`):
    /// `anim_retarget <outClip> <srcClip> <srcRig> <dstRig>`
    pub(super) fn cmd_anim_retarget(&mut self, args: &[String]) -> Result<(), String> {
        let out_name = args.first().ok_or("usage: anim_retarget <outClip> <srcClip> <srcRig> <dstRig>")?.clone();
        let src_clip_name = args.get(1).ok_or("missing srcClip")?;
        let src_rig_id = args.get(2).ok_or("missing srcRig")?;
        let dst_rig_id = args.get(3).ok_or("missing dstRig")?;
        let src_clip = self.state.clips.get(src_clip_name).cloned().ok_or_else(|| format!("clip '{}' not found", src_clip_name))?;
        let src_rig = self.state.rigs.get(src_rig_id).cloned().ok_or_else(|| format!("rig '{}' not found", src_rig_id))?;
        let dst_rig = self.state.rigs.get(dst_rig_id).cloned().ok_or_else(|| format!("rig '{}' not found", dst_rig_id))?;
        let res = retarget_clip(&out_name, &src_clip, &src_rig, &dst_rig);
        let dur = res.duration;
        self.state.clips.insert(out_name.clone(), res);
        self.state.timeline.active_clip = out_name;
        self.state.timeline.duration = dur;
        Ok(())
    }

    /// Bake IK, FABRIK, Foot-Pin, Look-At, Cyclic Springs, and Hitstops into pure bone keyframes:
    /// `bake_anim <rig> [outClip] [fps=30] [simplify=0.8] [clear=0|1]`
    pub(super) fn cmd_bake_anim(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: bake_anim <rig> [outClip] [fps=30] [simplify=0.8] [clear=0|1]")?;
        let rig = self.state.rigs.get(rig_id).cloned().ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        let mut src_name = self.state.timeline.active_clip.clone();
        let mut out_name: Option<String> = None;
        let mut fps = self.state.timeline.fps.clamp(15.0, 60.0);
        let mut simplify_tol = 0.8f32;
        let mut clear_constraints = false;

        for tok in args.get(1..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "clip" | "src" => src_name = v.to_string(),
                    "out" | "as" => out_name = Some(v.to_string()),
                    "fps" => fps = v.parse().unwrap_or(30.0),
                    "simplify" | "tol" => simplify_tol = v.parse().unwrap_or(0.8),
                    "clear" | "clear_constraints" => clear_constraints = v == "1" || v.eq_ignore_ascii_case("true"),
                    _ => {}
                }
            } else if out_name.is_none() {
                out_name = Some(tok.clone());
            }
        }
        let src_clip = self.state.clips.get(&src_name).cloned().ok_or_else(|| format!("clip '{}' not found", src_name))?;
        let mut look_targets: HashMap<String, Vec3> = HashMap::new();
        for la in &rig.look_ats {
            if let Some(rest) = la.target.strip_prefix('@') {
                look_targets.insert(la.target.clone(), Vec3::from_arr(parse_vec3(rest)));
            } else if let Some(wp) = self.resolve_anchor_world_pos_at(&la.target, self.state.timeline.time) {
                look_targets.insert(la.target.clone(), wp);
            }
        }
        let target_name = out_name.unwrap_or_else(|| format!("{}_baked", src_name));
        let baked = bake_rig_clip(&target_name, &rig, &src_clip, fps, simplify_tol, &look_targets);
        let dur = baked.duration;
        self.state.clips.insert(target_name.clone(), baked);
        self.state.timeline.active_clip = target_name;
        self.state.timeline.duration = dur;
        if clear_constraints {
            if let Some(r) = self.state.rigs.get_mut(rig_id) {
                r.ik_chains.clear();
                r.springs.clear();
                r.look_ats.clear();
            }
        }
        Ok(())
    }

    /// Cascadeur-style 1-command animation physics polish:
    /// `anim_phys <rig> [clip=<name>] [bal=1] [ballistic=1] [extract_root=0|1]`
    pub(super) fn cmd_anim_phys(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args
            .first()
            .ok_or("usage: anim_phys <rig> [clip=<name>] [bal=1] [ballistic=1] [extract_root=1]")?;
        let rig = self
            .state
            .rigs
            .get(rig_id)
            .cloned()
            .ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        let mut clip_name = self.state.timeline.active_clip.clone();
        let mut balance_com = true;
        let mut ballistic = true;
        let mut extract_root = false;
        for tok in args.get(1..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                let truthy = v != "0" && !v.eq_ignore_ascii_case("false");
                match k.to_lowercase().as_str() {
                    "clip" | "c" => clip_name = v.to_string(),
                    "bal" | "balance" | "balance_com" | "com" => balance_com = truthy,
                    "ballistic" | "parabola" | "jump" => ballistic = truthy,
                    "extract_root" | "root" | "root_motion" => extract_root = truthy,
                    _ => {}
                }
            } else if self.state.clips.contains_key(tok) {
                clip_name = tok.clone();
            }
        }
        let clip = self
            .state
            .clips
            .get_mut(&clip_name)
            .ok_or_else(|| format!("clip '{}' not found", clip_name))?;
        let _summary = apply_anim_physics(&rig, clip, balance_com, ballistic, extract_root);
        Ok(())
    }

    /// Non-Linear Animation (NLA) strip timeline:
    /// `nla add <name> <clip> t=<start>..<end> [mask=all|upper|lower] [w=1.0] [fade=0.15] [mode=override|add]`
    /// `nla del <name>` | `nla clear`
    pub(super) fn cmd_nla(&mut self, args: &[String]) -> Result<(), String> {
        let sub = args
            .first()
            .ok_or("usage: nla add <name> <clip> t=<start>..<end> [mask=all|upper|lower] [w=1.0] [fade=0.15] [mode=override|add] | nla clear")?
            .to_lowercase();
        match sub.as_str() {
            "clear" | "reset" => {
                self.state.nla_strips.clear();
                Ok(())
            }
            "del" | "rm" | "remove" => {
                let name = args.get(1).ok_or("usage: nla del <name>")?;
                self.state.nla_strips.retain(|s| s.name != *name);
                Ok(())
            }
            "add" | "set" => {
                let name = args
                    .get(1)
                    .ok_or("usage: nla add <name> <clip> t=<start>..<end> [mask=all|upper|lower] [w=1.0] [fade=0.15] [mode=override|add]")?
                    .clone();
                let clip_name = args.get(2).ok_or("missing clip name")?.clone();
                let clip_dur = self
                    .state
                    .clips
                    .get(&clip_name)
                    .ok_or_else(|| format!("clip '{}' not found", clip_name))?
                    .duration;
                let mut start = 0.0f32;
                let mut end = clip_dur.max(0.1);
                let mut scale = 1.0f32;
                let mut weight = 1.0f32;
                let mut fade_in = 0.0f32;
                let mut fade_out = 0.0f32;
                let mut mask = "all".to_string();
                let mut additive = false;
                for tok in args.get(3..).unwrap_or(&[]) {
                    if let Some((k, v)) = tok.split_once('=') {
                        match k.to_lowercase().as_str() {
                            "t" | "time" | "range" => {
                                let sep = if v.contains("..") { ".." } else { "," };
                                if let Some((a, b)) = v.split_once(sep) {
                                    start = a.parse::<f32>().unwrap_or(0.0).max(0.0);
                                    end = b.parse::<f32>().unwrap_or(start + clip_dur).max(start + 0.01);
                                }
                            }
                            "start" | "s" => start = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                            "end" | "e" => end = v.parse::<f32>().unwrap_or(end).max(0.01),
                            "scale" | "speed" => scale = v.parse::<f32>().unwrap_or(1.0).clamp(0.05, 10.0),
                            "w" | "weight" => weight = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 2.0),
                            "fade" | "f" => {
                                let fv = v.parse::<f32>().unwrap_or(0.15).max(0.0);
                                fade_in = fv;
                                fade_out = fv;
                            }
                            "fade_in" | "fi" => fade_in = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                            "fade_out" | "fo" => fade_out = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                            "mask" | "m" => mask = v.to_lowercase(),
                            "mode" | "blend" => {
                                additive = matches!(v.to_lowercase().as_str(), "add" | "additive" | "delta");
                            }
                            "add" | "additive" => {
                                additive = v != "0" && !v.eq_ignore_ascii_case("false");
                            }
                            _ => {}
                        }
                    }
                }
                if end <= start {
                    end = start + clip_dur.max(0.1);
                }
                let strip = NlaStrip {
                    name: name.clone(),
                    clip: clip_name,
                    start,
                    end,
                    scale,
                    weight,
                    fade_in,
                    fade_out,
                    mask,
                    additive,
                };
                if let Some(ex) = self.state.nla_strips.iter_mut().find(|s| s.name == name) {
                    *ex = strip;
                } else {
                    self.state.nla_strips.push(strip);
                }
                if end > self.state.timeline.duration {
                    self.state.timeline.duration = end;
                }
                Ok(())
            }
            other => Err(format!("unknown nla subcommand '{}' (use add|del|clear)", other)),
        }
    }
}

/// Convert normalized anatomical bone rotations (`bend`, `twist`, `raise`, `spread`) into rig-space Euler degrees.
/// Eliminates `-Y` vs `+Y` limb pitch sign flips and mirrors L/R lateral abduction symmetrically.
pub(super) fn anatomical_bone_euler(
    bone: Option<&crate::rig::BoneDef>,
    bone_name: &str,
    channel: &str,
    deg: f32,
) -> [f32; 3] {
    let low = bone_name.to_lowercase();
    let dy = bone.map(|b| b.tail[1] - b.head[1]).unwrap_or(0.0);
    let hx = bone.map(|b| b.head[0]).unwrap_or(0.0);
    let side = if low.ends_with("_l") || low.contains("left") || hx > 0.015 {
        1.0
    } else if low.ends_with("_r") || low.contains("right") || hx < -0.015 {
        -1.0
    } else {
        1.0
    };
    let is_knee = low.contains("shin") || low.contains("lower_leg") || low.contains("lowerleg") || low.contains("calf") || low.contains("knee");
    let is_elbow = low.contains("lower_arm") || low.contains("lowerarm") || low.contains("forearm") || low.contains("elbow");
    let is_foot = low.contains("foot") || low.contains("ankle");
    let points_down = dy < -0.04;

    match channel {
        "bend" => {
            if is_knee {
                [deg, 0.0, 0.0] // knee flexes shin backward (+rx on -Y bone)
            } else if is_elbow || is_foot {
                [-deg, 0.0, 0.0] // elbow flexes forearm forward/up; foot dorsiflexes toe up
            } else if points_down {
                [-deg, 0.0, 0.0] // thigh/upper_arm/cape forward flexion (-rx moves -Y bone toward +Z)
            } else {
                [deg, 0.0, 0.0] // spine/chest/neck/head forward flexion (+rx moves +Y bone toward +Z)
            }
        }
        "raise" => {
            // Raise limb forward/upward toward +Z/+Y regardless of rest axis
            if points_down {
                [-deg, 0.0, 0.0]
            } else {
                [-deg, 0.0, 0.0]
            }
        }
        "spread" => {
            // Abduct outward away from body centerline symmetrically for L (+X) and R (-X)
            if points_down {
                [0.0, 0.0, side * deg]
            } else {
                [0.0, 0.0, -side * deg]
            }
        }
        "twist" => {
            // Axial twist around bone Y, mirrored cleanly across L/R
            [0.0, side * deg, 0.0]
        }
        _ => [0.0; 3],
    }
}
