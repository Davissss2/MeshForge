use crate::textures::TextureRecipe;
use crate::vfx::{vfx_template_stack, VfxLayer, VfxStack};
use super::{AnimDef, LightDef, MaterialDef, SceneEngine, SceneObject};
use super::eval::{parse_scale3, parse_vec3};

impl SceneEngine {

    pub(super) fn cmd_add(&mut self, kind: &str, args: &[String]) -> Result<(), String> {
        let id = args[0].clone();
        let mut params = Vec::new();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut material = "default".to_string();
        let mut parent = None;
        let mut mods = Vec::new();

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = parse_vec3(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "pos" | "p" => pos = parse_vec3(v),
                    "rot" | "r" => rot = parse_vec3(v),
                    "scale" | "s" => scale = parse_scale3(v),
                    "mat" | "m" => material = v.to_string(),
                    "parent" | "par" => parent = Some(v.to_string()),
                    "mod" => mods.push(v.to_string()),
                    _ => {}
                }
            } else if tok.contains(';') || tok.contains('|') || kind.eq_ignore_ascii_case("text") {
                params.push(tok.clone());
            } else if tok.contains(',') {
                for p in tok.split(',') {
                    params.push(p.trim().to_string());
                }
            } else {
                params.push(tok.clone());
            }
        }

        if material.starts_with('#') {
            let mat_id = format!("c_{}", material.trim_start_matches('#'));
            self.state.materials.entry(mat_id.clone()).or_insert_with(|| {
                let mut m = MaterialDef::default_mat(&mat_id);
                m.color = material.clone();
                m
            });
            material = mat_id;
        } else if !self.state.materials.contains_key(&material) {
            self.state.materials.insert(material.clone(), MaterialDef::default_mat(&material));
        }

        let obj = SceneObject {
            id: id.clone(),
            kind: kind.to_lowercase(),
            params,
            pos,
            rot,
            scale,
            material,
            parent,
            mods,
            visible: true,
            anim: None,
            rig_attach: None,
            collider: None,
            morphs: Vec::new(),
        };

        if let Some(existing) = self.state.objects.iter_mut().find(|o| o.id == id) {
            *existing = obj;
        } else {
            self.state.objects.push(obj);
        }
        Ok(())
    }

    pub(super) fn cmd_mat(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: mat <id> [#hex] [r=0.5] [m=0.2] [e=#hex] [ei=1] [tex=recipe]")?.clone();
        let entry = self.state.materials.entry(id.clone()).or_insert_with(|| MaterialDef::default_mat(&id));
        for tok in &args[1..] {
            if tok.starts_with('#') {
                entry.color = tok.clone();
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "c" | "color" => entry.color = v.to_string(),
                    "r" | "rough" | "roughness" => entry.roughness = v.parse::<f32>().unwrap_or(0.5).clamp(0.02, 1.0),
                    "m" | "metal" | "metallic" => entry.metallic = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "e" | "emissive" => entry.emissive = v.to_string(),
                    "ei" => entry.emissive_intensity = v.parse::<f32>().unwrap_or(1.0).max(0.0),
                    "o" | "opacity" => entry.opacity = v.parse::<f32>().unwrap_or(1.0).clamp(0.05, 1.0),
                    "cc" | "clearcoat" => entry.clearcoat = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "sss" => entry.sss = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "tr" | "transmission" | "glass" => entry.transmission = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "ior" => entry.ior = v.parse::<f32>().unwrap_or(1.5).clamp(1.0, 2.6),
                    "tex" | "texture" => {
                        entry.texture = if v == "none" || v == "-" { None } else { Some(TextureRecipe::parse(v)) };
                    }
                    "uv" => {
                        let parts: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                        if parts.len() == 1 { entry.uv_scale = [parts[0], parts[0]]; }
                        else if parts.len() >= 2 { entry.uv_scale = [parts[0], parts[1]]; }
                    }
                    "vfx" => {
                        if v == "none" || v == "-" {
                            entry.vfx = None;
                            entry.blend = "opaque".into();
                        } else {
                            entry.vfx = Some(v.to_string());
                            if entry.blend == "opaque" {
                                entry.blend = "add".into();
                            }
                        }
                    }
                    "blend" => {
                        entry.blend = match v.to_lowercase().as_str() {
                            "add" | "additive" => "add".into(),
                            "alpha" | "blend" => "alpha".into(),
                            _ => "opaque".into(),
                        };
                    }
                    "shade" => {
                        entry.shade = match v.to_lowercase().as_str() {
                            "unlit" | "flat" | "pixel" => "unlit".into(),
                            "toon" | "cel" => "toon".into(),
                            _ => "pbr".into(),
                        };
                    }
                    "unlit" => {
                        if v != "0" && !v.eq_ignore_ascii_case("false") { entry.shade = "unlit".into(); }
                    }
                    "toon" | "cel" => {
                        if v != "0" && !v.eq_ignore_ascii_case("false") { entry.shade = "toon".into(); }
                    }
                    "outline" | "ink" => entry.outline = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 0.25),
                    "bloom" => entry.bloom = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 3.0),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    pub(super) fn cmd_tex(&mut self, args: &[String]) -> Result<(), String> {
        let mat_id = args.first().ok_or("usage: tex <matId> <recipe>")?.clone();
        let recipe_str = args.get(1).ok_or("missing texture recipe")?.as_str();
        let entry = self.state.materials.entry(mat_id.clone()).or_insert_with(|| MaterialDef::default_mat(&mat_id));
        entry.texture = if recipe_str == "none" { None } else { Some(TextureRecipe::parse(recipe_str)) };
        Ok(())
    }

    pub(super) fn cmd_mod(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: mod <objId> <modifier|clear>")?;
        let spec = args.get(1).ok_or("missing modifier spec")?;
        let obj = self.state.objects.iter_mut().find(|o| o.id == *id).ok_or("object not found")?;
        if spec == "clear" { obj.mods.clear(); } else { obj.mods.push(spec.clone()); }
        Ok(())
    }

    pub(super) fn cmd_transform(&mut self, field: &str, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("missing object id")?;
        let vals = args.get(1).ok_or("missing x,y,z")?;
        let obj = self.state.objects.iter_mut().find(|o| o.id == *id).ok_or("object not found")?;
        match field {
            "pos" => obj.pos = parse_vec3(vals.trim_start_matches('@')),
            "rot" => obj.rot = parse_vec3(vals),
            "scale" => obj.scale = parse_scale3(vals),
            _ => {}
        }
        Ok(())
    }

    pub(super) fn cmd_set(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: set <objId> key=val ...")?;
        let obj = self.state.objects.iter_mut().find(|o| o.id == *id).ok_or("object not found")?;
        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                obj.pos = parse_vec3(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "pos" | "p" => obj.pos = parse_vec3(v),
                    "rot" | "r" => obj.rot = parse_vec3(v),
                    "scale" | "s" => obj.scale = parse_scale3(v),
                    "mat" | "m" => obj.material = v.to_string(),
                    "vis" | "visible" => obj.visible = v != "0" && v != "false",
                    "params" => obj.params = v.split(',').map(|x| x.to_string()).collect(),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    pub(super) fn cmd_clone(&mut self, args: &[String]) -> Result<(), String> {
        let src_id = args.first().ok_or("usage: clone <srcId> <newId> [@x,y,z]")?;
        let new_id = args.get(1).ok_or("missing newId")?.clone();
        let mut copy = self.state.objects.iter().find(|o| o.id == *src_id).ok_or("source object not found")?.clone();
        copy.id = new_id.clone();
        for tok in &args[2..] {
            if let Some(rest) = tok.strip_prefix('@') { copy.pos = parse_vec3(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "rot" | "r" => copy.rot = parse_vec3(v),
                    "scale" | "s" => copy.scale = parse_scale3(v),
                    "mat" | "m" => copy.material = v.to_string(),
                    _ => {}
                }
            }
        }
        self.state.objects.retain(|o| o.id != new_id);
        self.state.objects.push(copy);
        Ok(())
    }

    pub(super) fn cmd_light(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: light <id> <dir|point> [@x,y,z] [c=#hex] [i=1.5]")?.clone();
        if id == "clear" { self.state.lights.clear(); return Ok(()); }
        let mut kind = "point".to_string();
        let mut pos = [3.0, 5.0, 3.0];
        let mut color = "#ffffff".to_string();
        let mut intensity = 1.5f32;
        for tok in &args[1..] {
            if *tok == "dir" || *tok == "point" || *tok == "ambient" { kind = tok.clone(); }
            else if let Some(rest) = tok.strip_prefix('@') { pos = parse_vec3(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "c" | "color" => color = v.to_string(),
                    "i" | "intensity" => intensity = v.parse().unwrap_or(1.5),
                    _ => {}
                }
            }
        }
        let light = LightDef { id: id.clone(), kind, pos, color, intensity };
        if let Some(ex) = self.state.lights.iter_mut().find(|l| l.id == id) { *ex = light; }
        else { self.state.lights.push(light); }
        Ok(())
    }

    pub(super) fn cmd_cam(&mut self, args: &[String]) -> Result<(), String> {
        if args.first().map(|s| s.eq_ignore_ascii_case("auto")).unwrap_or(false) {
            return self.cmd_cam_auto(args);
        }
        let mut next_is_target = false;
        for tok in args {
            if tok == "->" { next_is_target = true; }
            else if next_is_target { self.state.camera.target = parse_vec3(tok); next_is_target = false; }
            else if let Some(rest) = tok.strip_prefix('@') { self.state.camera.pos = parse_vec3(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "fov" => self.state.camera.fov = v.parse::<f32>().unwrap_or(45.0).clamp(15.0, 110.0),
                    "target" | "t" => self.state.camera.target = parse_vec3(v),
                    "dof" | "aperture" => self.state.camera.dof = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 0.35),
                    "roll" => self.state.camera.roll = v.parse::<f32>().unwrap_or(0.0).clamp(-180.0, 180.0),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    pub(super) fn cmd_anim(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: anim <objId> [ry=60] [bob=0.2] [speed=1] | clear")?;
        let obj = self.state.objects.iter_mut().find(|o| o.id == *id).ok_or("object not found")?;
        if args.get(1).map(|s| s.as_str()) == Some("clear") { obj.anim = None; return Ok(()); }
        let mut anim = obj.anim.clone().unwrap_or(AnimDef { ry: 0.0, rx: 0.0, rz: 0.0, bob: 0.0, speed: 1.0 });
        for tok in &args[1..] {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "ry" => anim.ry = v.parse().unwrap_or(0.0),
                    "rx" => anim.rx = v.parse().unwrap_or(0.0),
                    "rz" => anim.rz = v.parse().unwrap_or(0.0),
                    "bob" => anim.bob = v.parse().unwrap_or(0.0),
                    "speed" => anim.speed = v.parse().unwrap_or(1.0),
                    _ => {}
                }
            }
        }
        obj.anim = Some(anim);
        Ok(())
    }

    // --- AAA VFX Layered Stack Command ---
    fn apply_vfx_layer_props(layer: &mut VfxLayer, toks: &[String]) {
        for tok in toks {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "pattern" | "pat" | "p" => layer.pattern = v.to_lowercase(),
                    "blend" | "b" => layer.blend = v.to_lowercase(),
                    "c1" => layer.c1 = v.to_string(),
                    "c2" => layer.c2 = v.to_string(),
                    "scale" | "s" => {
                        let parts: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                        if parts.len() == 1 { layer.scale = [parts[0], parts[0]]; }
                        else if parts.len() >= 2 { layer.scale = [parts[0], parts[1]]; }
                    }
                    "pan" | "uv" => {
                        let parts: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                        if parts.len() >= 2 { layer.pan = [parts[0], parts[1]]; }
                        else if parts.len() == 1 { layer.pan = [parts[0], parts[0]]; }
                    }
                    "rot" | "r" => layer.rot = v.parse().unwrap_or(0.0),
                    "polar" => layer.polar = v == "1" || v.eq_ignore_ascii_case("true"),
                    "warp" | "w" => layer.warp = v.parse().unwrap_or(0.0),
                    "start" | "delay" => layer.start = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "dur" | "life" => layer.dur = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "interval" | "int" | "every" => layer.interval = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "fi" | "fade_in" => layer.fade_in = v.parse::<f32>().unwrap_or(0.1).clamp(0.0, 0.5),
                    "fo" | "fade_out" => layer.fade_out = v.parse::<f32>().unwrap_or(0.25).clamp(0.0, 0.5),
                    "erode" | "dissolve" => layer.erode = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "edge" | "edge_glow" => layer.edge_glow = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 3.0),
                    "i" | "int_hdr" | "intensity" => layer.intensity = v.parse::<f32>().unwrap_or(2.0).clamp(0.0, 8.0),
                    "o" | "opacity" => layer.opacity = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 1.0),
                    "seed" => layer.seed = v.parse().unwrap_or(1),
                    "on" | "enabled" => layer.enabled = v != "0" && !v.eq_ignore_ascii_case("false"),
                    _ => {}
                }
            }
        }
    }

    pub(super) fn cmd_vfx(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: vfx <id> template|new|add|set|del|toggle|move|bind|clear ...")?.clone();
        let sub = args.get(1).map(|s| s.to_lowercase()).unwrap_or_else(|| "new".into());
        match sub.as_str() {
            "template" | "tpl" | "preset" => {
                let tpl = args.get(2).map(|s| s.as_str()).unwrap_or("fireball");
                let stack = vfx_template_stack(tpl, &id);
                let dur = stack.duration;
                self.state.vfx_stacks.insert(id.clone(), stack);
                if self.state.timeline.duration < dur {
                    self.state.timeline.duration = dur;
                }
                Ok(())
            }
            "new" | "config" => {
                let entry = self.state.vfx_stacks.entry(id.clone()).or_insert_with(|| VfxStack::new(&id));
                for tok in &args[2..] {
                    if let Some((k, v)) = tok.split_once('=') {
                        match k.to_lowercase().as_str() {
                            "blend" | "b" => entry.blend = if v.eq_ignore_ascii_case("alpha") { "alpha".into() } else { "add".into() },
                            "dur" | "duration" => entry.duration = v.parse::<f32>().unwrap_or(2.4).max(0.2),
                            _ => {}
                        }
                    }
                }
                Ok(())
            }
            "add" | "layer" => {
                let lid = args.get(2).ok_or("usage: vfx <id> add <layerId> <pattern> [opts...]")?.clone();
                let pat = args.get(3).map(|s| s.as_str()).unwrap_or("fbm");
                let entry = self.state.vfx_stacks.entry(id.clone()).or_insert_with(|| VfxStack::new(&id));
                let mut layer = VfxLayer::default_for(&lid, pat);
                if args.len() > 4 {
                    Self::apply_vfx_layer_props(&mut layer, &args[4..]);
                }
                if let Some(ex) = entry.layers.iter_mut().find(|l| l.id == lid) {
                    *ex = layer;
                } else {
                    entry.layers.push(layer);
                }
                Ok(())
            }
            "set" => {
                let lid = args.get(2).ok_or("usage: vfx <id> set <layerId> key=val ...")?;
                let stack = self.state.vfx_stacks.get_mut(&id).ok_or("vfx stack not found")?;
                let layer = stack.layers.iter_mut().find(|l| l.id == *lid).ok_or("vfx layer not found")?;
                if args.len() > 3 {
                    Self::apply_vfx_layer_props(layer, &args[3..]);
                }
                Ok(())
            }
            "del" | "rm" => {
                if let Some(lid) = args.get(2) {
                    if let Some(stack) = self.state.vfx_stacks.get_mut(&id) {
                        stack.layers.retain(|l| l.id != *lid);
                    }
                } else {
                    self.state.vfx_stacks.remove(&id);
                }
                Ok(())
            }
            "toggle" => {
                let lid = args.get(2).ok_or("missing layer id")?;
                if let Some(stack) = self.state.vfx_stacks.get_mut(&id) {
                    if let Some(l) = stack.layers.iter_mut().find(|l| l.id == *lid) {
                        l.enabled = !l.enabled;
                    }
                }
                Ok(())
            }
            "move" => {
                let lid = args.get(2).ok_or("missing layer id")?;
                let dir = args.get(3).map(|s| s.as_str()).unwrap_or("up");
                if let Some(stack) = self.state.vfx_stacks.get_mut(&id) {
                    if let Some(pos) = stack.layers.iter().position(|l| l.id == *lid) {
                        if dir == "up" && pos > 0 {
                            stack.layers.swap(pos, pos - 1);
                        } else if dir == "down" && pos + 1 < stack.layers.len() {
                            stack.layers.swap(pos, pos + 1);
                        }
                    }
                }
                Ok(())
            }
            "bind" | "mat" => {
                let mat_id = args.get(2).ok_or("usage: vfx <id> bind <matId>")?.clone();
                let blend = self.state.vfx_stacks.get(&id).map(|s| s.blend.clone()).unwrap_or_else(|| "add".into());
                let m = self.state.materials.entry(mat_id.clone()).or_insert_with(|| MaterialDef::default_mat(&mat_id));
                m.vfx = Some(id);
                m.blend = blend;
                Ok(())
            }
            "clear" => {
                if let Some(stack) = self.state.vfx_stacks.get_mut(&id) {
                    stack.layers.clear();
                }
                Ok(())
            }
            _ => Err(format!("unknown vfx subcommand '{}'", sub)),
        }
    }

}
