use crate::anim::{blend_clips, build_rig_anim_preset_for, AnimClip};
use crate::math::Vec3;
use crate::particles::EmitterDef;
use crate::rig::{solve_two_bone_ik_pole, BoneDef, RigDef};
use super::{MorphDef, SceneEngine, SocketDef};
use super::eval::parse_vec3;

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

    pub(super) fn cmd_key(&mut self, args: &[String]) -> Result<(), String> {
        let first = args.first().ok_or("usage: key <obj|rig:bone> <pos|rot|scale> <time> <x,y,z> [ease=smooth] | key del <target> <prop|all> <time>")?;
        if first == "del" || first == "rm" {
            let target = args.get(1).ok_or("missing target")?;
            let prop = args.get(2).map(|s| s.as_str()).unwrap_or("all");
            let t: f32 = args.get(3).ok_or("missing time")?.parse().map_err(|_| "invalid time")?;
            let cname = self.state.timeline.active_clip.clone();
            if let Some(c) = self.state.clips.get_mut(&cname) {
                c.remove_key(target, prop, t);
            }
            return Ok(());
        }
        let target = first;
        if args.get(1).map(|s| s.as_str()) == Some("clear") {
            let cname = self.state.timeline.active_clip.clone();
            if let Some(c) = self.state.clips.get_mut(&cname) {
                c.tracks.retain(|tr| tr.target != *target);
            }
            return Ok(());
        }
        let prop = args.get(1).ok_or("missing property pos|rot|scale|fov|roll|emissive|opacity|color|intensity|morph:<name>")?;
        let t: f32 = args.get(2).ok_or("missing time")?.parse().map_err(|_| "invalid time")?;
        let val = Self::parse_vec3_or_scalar(args.get(3).ok_or("missing value (x,y,z | scalar | #hex)")?);
        let mut ease = "smooth".to_string();
        for tok in args.get(4..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                if k == "ease" || k == "e" { ease = v.to_lowercase(); }
            }
        }
        let cname = self.state.timeline.active_clip.clone();
        let def_dur = self.state.timeline.duration;
        let clip = self.state.clips.entry(cname).or_insert_with(|| AnimClip::new(&self.state.timeline.active_clip, def_dur));
        clip.set_key(target, prop, t, val, &ease);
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
                self.state.rigs.insert(id, rig);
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
                let bone = BoneDef { name: bname.clone(), parent, head, tail, rot: [0.0; 3], pos_offset: [0.0; 3] };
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

    pub(super) fn cmd_bind(&mut self, args: &[String]) -> Result<(), String> {
        let target = args.first().ok_or("usage: bind <objId|all> <rigId> [smooth=2.8]")?;
        let rig_id = args.get(1).ok_or("missing rig id")?;
        let mut smooth = None;
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                if k == "smooth" || k == "s" { smooth = v.parse::<f32>().ok(); }
            }
        }
        let ids: Vec<String> = if target == "all" {
            self.state.objects.iter().filter(|o| o.rig_attach.is_none()).map(|o| o.id.clone()).collect()
        } else {
            if !self.state.objects.iter().any(|o| o.id == *target) {
                return Err(format!("object '{}' not found", target));
            }
            vec![target.clone()]
        };
        let rig = self.state.rigs.get_mut(rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        if let Some(sp) = smooth { rig.smooth_power = sp.clamp(1.2, 8.0); }
        for oid in ids {
            if !rig.bindings.contains(&oid) {
                rig.bindings.push(oid);
            }
        }
        Ok(())
    }

    pub(super) fn cmd_attach(&mut self, args: &[String]) -> Result<(), String> {
        let obj_id = args.first().ok_or("usage: attach <objId> <rigId:boneName|none> [keep]")?;
        let target = args.get(1).map(|s| s.as_str()).unwrap_or("none");
        let keep_world = args.get(2).map(|s| s.eq_ignore_ascii_case("keep") || s.eq_ignore_ascii_case("world")).unwrap_or(false);
        let bone_head = if keep_world && target != "none" && target != "-" {
            target.split_once(':').and_then(|(rid, bname)| {
                self.state.rigs.get(rid).and_then(|r| r.bones.iter().find(|b| b.name == bname).map(|b| b.head))
            })
        } else {
            None
        };
        let obj = self.state.objects.iter_mut().find(|o| o.id == *obj_id).ok_or("object not found")?;
        if let Some(bh) = bone_head {
            obj.pos = [obj.pos[0] - bh[0], obj.pos[1] - bh[1], obj.pos[2] - bh[2]];
        }
        obj.rig_attach = if target == "none" || target == "-" { None } else { Some(target.to_string()) };
        // Remove from skinned bindings if rigidly attached
        for rig in self.state.rigs.values_mut() {
            rig.bindings.retain(|b| b != obj_id);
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
        let bone = rig.bones.iter_mut().find(|b| b.name == *bone_name).ok_or_else(|| format!("bone '{}' not found", bone_name))?;
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "r" | "rot" => bone.rot = parse_vec3(v),
                    "p" | "pos" => bone.pos_offset = parse_vec3(v),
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
        let target = args.first().ok_or("usage: collider <objId|all> <box|convex|trimesh|capsule|hitbox|hurtbox|navmesh|none>")?;
        let kind = args.get(1).map(|s| s.to_lowercase()).unwrap_or_else(|| "convex".into());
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
        let obj_id = args.first().ok_or("usage: morph <objId> <name> <inflate|squash|stretch|twist|noise|damage|smile> [amt=0.25] | morph <objId> clear")?;
        let obj = self.state.objects.iter_mut().find(|o| o.id == *obj_id).ok_or("object not found")?;
        let name = args.get(1).ok_or("missing morph name")?;
        if name == "clear" {
            obj.morphs.clear();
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
        let md = MorphDef { name: name.clone(), kind, amount: amt };
        if let Some(ex) = obj.morphs.iter_mut().find(|m| m.name == *name) { *ex = md; }
        else { obj.morphs.push(md); }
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
        let arg = args.get(3).map(|s| s.as_str()).unwrap_or("");
        let def_dur = self.state.timeline.duration;
        let clip = self.state.clips.entry(cname.clone()).or_insert_with(|| AnimClip::new(&cname, def_dur));
        clip.add_event(t, ename, arg);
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
                    "i" | "intensity" => em.intensity = v.parse::<f32>().unwrap_or(2.5).clamp(0.1, 8.0),
                    "blend" => em.blend = if v.eq_ignore_ascii_case("alpha") { "alpha".into() } else { "add".into() },
                    "seed" => em.seed = v.parse().unwrap_or(1),
                    "turb" | "turbulence" | "curl" => em.turbulence = v.parse::<f32>().unwrap_or(0.35).clamp(0.0, 4.0),
                    "vortex" | "swirl" | "orbit" => em.vortex = v.parse::<f32>().unwrap_or(0.0).clamp(-15.0, 15.0),
                    "bounce" | "restitution" => em.bounce = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 0.95),
                    "parent" | "attach" => em.parent = if v == "none" || v == "-" { None } else { Some(v.to_string()) },
                    "vfx" | "tex" => em.vfx = if v == "none" || v == "-" { None } else { Some(v.to_string()) },
                    "mesh" | "debris" => em.mesh_kind = if v == "none" || v == "-" { None } else { Some(v.to_lowercase()) },
                    "light" | "li" => em.light_intensity = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 8.0),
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
