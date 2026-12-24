use crate::textures::TextureRecipe;
use crate::vfx::{vfx_template_stack, VfxLayer, VfxStack};
use super::{AnimDef, CameraShakeDef, FogDef, LightDef, MaterialDef, SceneEngine, SceneObject};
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

        let kind_l = kind.to_lowercase();
        let is_vfx_prim = matches!(
            kind_l.as_str(),
            "vfx_beam" | "vfx_trail" | "motion_trail" | "vfx_lightning" | "vfx_orb" | "vfx_burst"
                | "vfx_quad" | "vfx_arc" | "vfx_dome" | "vfx_cone" | "vfx_ring" | "vfx_sigil" | "sigil" | "magic_circle" | "vfx_blossom" | "blossom" | "vfx_petal" | "petal" | "vfx_cloud" | "vfx_smoke_cloud" | "vfx_plume" | "vfx_impact_lines" | "vfx_speedlines" | "impact_lines" | "vfx_sphere" | "vfx_ribbon" | "ribbon"
                | "vfx_mesh" | "vfx_mesh_slash" | "vfx_vortex_cone" | "vfx_pillar" | "vfx_debris" | "vfx_ground_crack"
                | "vfx_vox_orb" | "vfx_vox_spiral" | "vfx_vox_plume" | "vfx_vox_debris"
                | "vfx_tendril" | "vfx_ground_veins" | "vfx_black_flash" | "vfx_crimson_pools" | "vfx_flares" | "vfx_spikes" | "vfx_crown"
        );
        let mut explicit_mat = false;
        let mut inline_color: Option<String> = None;
        let mut inline_blend: Option<String> = None;
        let mut inline_tex: Option<String> = None;
        let mut inline_flipbook: Option<String> = None;
        let mut inline_fresnel: Option<f32> = None;
        let mut inline_ei: Option<f32> = None;
        let mut inline_op: Option<f32> = None;
        let mut rig_attach: Option<String> = None;
        let mut life_span: Option<(f32, f32)> = None;
        let mut fade_io: (f32, f32) = (0.04, 0.12);
        let mut scale_curve: Option<Vec<f32>> = None;
        let mut project_ground = false;

        for tok in &args[1..] {
            if let Some(mod_spec) = tok.strip_prefix("mod=").or_else(|| tok.strip_prefix("MOD=")) {
                for ms in mod_spec.split('|').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                    mods.push(ms.to_string());
                }
            } else if tok.contains(';') || tok.contains('|') {
                params.push(tok.clone());
            } else if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                let kl = k.to_lowercase();
                let r_is_radius = kl == "r"
                    && !v.contains(',')
                    && matches!(
                        kind_l.as_str(),
                        "cyl" | "cylinder" | "rcyl" | "bcyl" | "sphere" | "ball" | "cone" | "pyramid" | "capsule" | "ico" | "dodeca"
                            | "gear" | "pipe" | "ring" | "torus" | "arc_tube" | "tube_path" | "tubepath" | "truss_beam" | "truss"
                            | "anime_head" | "vox_hair" | "vox_pagoda" | "vox_shrine" | "hair_crown" | "hair_cluster"
                            | "vfx_orb" | "vfx_trail" | "vfx_ring" | "vfx_sigil" | "sigil" | "magic_circle" | "vfx_blossom" | "blossom" | "vfx_petal" | "petal" | "vfx_flares" | "vfx_spikes" | "vfx_crown" | "vfx_cloud" | "vfx_smoke_cloud" | "vfx_plume" | "vfx_impact_lines" | "vfx_speedlines" | "impact_lines" | "vfx_sphere" | "vfx_dome" | "vfx_ribbon" | "ribbon" | "vfx_arc" | "slash"
                    );
                if r_is_radius {
                    params.push(tok.clone());
                } else {
                    match kl.as_str() {
                        "pos" | "p" => pos = self.resolve_pos_expr(v),
                        "rot" => rot = parse_vec3(v),
                        "r" => {
                            if is_vfx_prim && !v.contains(',') {
                                params.push(tok.clone());
                            } else {
                                rot = parse_vec3(v);
                            }
                        }
                        "scale" | "s" => scale = parse_scale3(v),
                        "mat" | "m" => { material = v.to_string(); explicit_mat = true; }
                        "parent" | "par" | "socket" => {
                            if self.state.sockets.iter().any(|s| s.id == v) {
                                parent = Some(v.to_string());
                            } else if v.contains(':') {
                                rig_attach = Some(self.resolve_rig_target(v));
                            } else {
                                parent = Some(v.to_string());
                            }
                        }
                        "mod" => {
                            for ms in v.split('|').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                                mods.push(ms.to_string());
                            }
                        }
                        "c" | "color" if is_vfx_prim => { inline_color = Some(v.to_string()); params.push(tok.clone()); }
                        "blend" if is_vfx_prim => {
                            let norm_b = if v.eq_ignore_ascii_case("additive") { "add".to_string() } else { v.to_lowercase() };
                            inline_blend = Some(norm_b);
                            params.push(tok.clone());
                        }
                        "tex" if is_vfx_prim => { inline_tex = Some(v.to_string()); params.push(tok.clone()); }
                        "texture_file" | "tex_file" if is_vfx_prim => {
                            let img_spec = if v.starts_with("img:") { v.to_string() } else { format!("img:{}", v) };
                            inline_tex = Some(img_spec);
                            params.push(tok.clone());
                        }
                        "texture" if is_vfx_prim => {
                            // Keep rbxassetid:// in params for roblox_skill_export; if local file path, also preview it!
                            if !v.starts_with("rbxassetid://") && (v.ends_with(".png") || v.ends_with(".jpg") || v.ends_with(".webp") || v.starts_with("img:")) {
                                let img_spec = if v.starts_with("img:") { v.to_string() } else { format!("img:{}", v) };
                                if inline_tex.is_none() { inline_tex = Some(img_spec); }
                            }
                            params.push(tok.clone());
                        }
                        "flipbook" if is_vfx_prim => { inline_flipbook = Some(v.to_lowercase()); params.push(tok.clone()); }
                        "fresnel" if is_vfx_prim => { inline_fresnel = v.parse().ok(); params.push(tok.clone()); }
                        "ei" | "emissive_intensity" | "intensity" if is_vfx_prim => { inline_ei = v.parse().ok(); params.push(tok.clone()); }
                        "o" | "opacity" if is_vfx_prim => { inline_op = v.parse().ok(); params.push(tok.clone()); }
                        "life" => {
                            if let Some((a, b)) = v.split_once("..") {
                                if let (Ok(t0), Ok(t1)) = (a.parse::<f32>(), b.parse::<f32>()) {
                                    life_span = Some((t0.max(0.0), t1.max(t0 + 0.01)));
                                }
                            }
                        }
                        "fade" | "fade_io" => {
                            if let Some((a, b)) = v.split_once(',') {
                                if let Ok(fi) = a.parse::<f32>() { fade_io.0 = fi.max(0.0); }
                                if let Ok(fo) = b.parse::<f32>() { fade_io.1 = fo.max(0.0); }
                            } else if let Ok(f) = v.parse::<f32>() {
                                fade_io = (f.max(0.0), f.max(0.0));
                            }
                        }
                        "scale_curve" | "scurve" => {
                            let vals: Vec<f32> = v.split("->").filter_map(|s| s.trim().parse::<f32>().ok()).collect();
                            if vals.len() >= 2 {
                                scale_curve = Some(vals);
                            }
                        }
                        "project_ground" | "snap_ground" => {
                            project_ground = v != "0" && !v.eq_ignore_ascii_case("false");
                        }
                        _ => params.push(tok.clone()),
                    }
                }
            } else if kind.eq_ignore_ascii_case("text")
                || matches!(
                    kind_l.as_str(),
                    "sdf" | "sculpt" | "meta" | "sweep" | "profile_sweep" | "spline" | "taper_tube"
                        | "tube" | "tube_path" | "tubepath" | "loft_hull" | "lofthull" | "hull" | "boat_hull" | "boathull" | "truss_beam" | "truss" | "ribbon_curve" | "hair_lock" | "hair" | "hair_strand"
                )
                || tok.contains(':')
            {
                params.push(tok.clone());
            } else if tok.contains(',') {
                for p in tok.split(',') {
                    params.push(p.trim().to_string());
                }
            } else {
                params.push(tok.clone());
            }
        }

        if !explicit_mat && matches!(kind_l.as_str(), "vox_hair" | "vox_pagoda" | "vox_shrine" | "lego_leaf" | "brick_leaf" | "lego_floor" | "brick_floor" | "membrane" | "wing_sheet" | "cape_sheet" | "hair_crown" | "hair_cluster") {
            let mat_id = format!("__vox_{}", id);
            let mut m = MaterialDef::default_mat(&mat_id);
            m.color = "#ffffff".into();
            if matches!(kind_l.as_str(), "lego_leaf" | "brick_leaf") {
                m.roughness = 0.28;
                m.metallic = 0.0;
                m.clearcoat = 0.45;
                m.sss = 0.25;
                m.bloom = 0.0;
            } else if matches!(kind_l.as_str(), "lego_floor" | "brick_floor") {
                m.roughness = 0.36;
                m.metallic = 0.0;
                m.clearcoat = 0.28;
                m.bloom = 0.0;
            } else if matches!(kind_l.as_str(), "hair_crown" | "hair_cluster") {
                m.roughness = 0.56;
                m.metallic = 0.04;
                m.bloom = 0.0;
                m.sheen = 0.25;
            } else if matches!(kind_l.as_str(), "membrane" | "wing_sheet" | "cape_sheet") {
                m.roughness = 0.82;
                m.metallic = 0.02;
                m.sheen = 0.35;
                m.bloom = 0.0;
            } else {
                m.roughness = if kind_l == "vox_hair" { 0.60 } else { 0.78 };
                m.metallic = 0.06;
                m.bloom = if kind_l == "vox_hair" { 0.0 } else { 0.72 };
                m.fresnel = if kind_l == "vox_hair" { 0.65 } else { 0.0 };
            }
            self.state.materials.insert(mat_id.clone(), m);
            material = mat_id;
            explicit_mat = true;
        }

        if !explicit_mat && is_vfx_prim && (inline_color.is_some() || inline_blend.is_some() || inline_tex.is_some() || matches!(kind_l.as_str(), "vfx_beam" | "vfx_trail" | "vfx_lightning" | "vfx_orb" | "vfx_burst" | "vfx_ribbon" | "vfx_ring" | "vfx_sigil" | "sigil" | "magic_circle" | "vfx_blossom" | "blossom" | "vfx_petal" | "petal" | "vfx_flares" | "vfx_spikes" | "vfx_crown" | "vfx_mesh" | "vfx_mesh_slash" | "vfx_vortex_cone" | "vfx_pillar" | "vfx_dome" | "vfx_debris" | "vfx_ground_crack" | "vfx_vox_orb" | "vfx_vox_spiral" | "vfx_vox_plume" | "vfx_vox_debris" | "vfx_tendril" | "vfx_ground_veins" | "vfx_black_flash" | "vfx_crimson_pools")) {
            let mat_id = format!("__vfx_{}", id);
            let mut m = MaterialDef::default_mat(&mat_id);
            let col = inline_color.clone().unwrap_or_else(|| match kind_l.as_str() {
                "vfx_lightning" => "#b466ff".into(),
                "vfx_orb" => "#ff1e3c".into(),
                "vfx_trail" | "vfx_ribbon" => "#ff3355".into(),
                "vfx_burst" => "#ffaa33".into(),
                "vfx_debris" => "#3a3542".into(),
                "vfx_sigil" | "sigil" | "magic_circle" | "vfx_blossom" | "blossom" | "vfx_petal" | "petal" | "vfx_flares" | "vfx_spikes" | "vfx_crown" | "vfx_vox_orb" | "vfx_vox_spiral" | "vfx_vox_plume" | "vfx_vox_debris" | "vfx_tendril" | "vfx_ground_veins" | "vfx_black_flash" | "vfx_crimson_pools" => "#ffffff".into(),
                _ => "#22ccff".into(),
            });
            let is_vox_emissive = matches!(kind_l.as_str(), "vfx_vox_orb" | "vfx_vox_spiral" | "vfx_vox_plume" | "vfx_tendril" | "vfx_ground_veins" | "vfx_black_flash" | "vfx_crimson_pools" | "vfx_flares" | "vfx_spikes" | "vfx_crown");
            let blend = inline_blend.clone().unwrap_or_else(|| {
                if kind_l == "vfx_debris" || kind_l == "vfx_vox_debris" || is_vox_emissive { "opaque".into() } else { "add".into() }
            });
            let is_debris = (kind_l == "vfx_debris" || kind_l == "vfx_vox_debris") && blend == "opaque";
            let rgb_col = crate::textures::hex_to_rgb_f32(&col);
            let lum_col = rgb_col[0] * 0.299 + rgb_col[1] * 0.587 + rgb_col[2] * 0.114;
            let is_dark_ink = blend == "alpha" && lum_col < 0.14;
            m.color = col.clone();
            if is_debris {
                m.roughness = 0.88;
                m.metallic = 0.08;
                m.emissive = "#000000".into();
                m.emissive_intensity = inline_ei.unwrap_or(0.0);
                m.blend = "opaque".into();
                m.shade = "pbr".into();
                m.opacity = inline_op.unwrap_or(1.0);
                m.fresnel = inline_fresnel.unwrap_or(0.0);
                m.bloom = 0.0;
            } else if is_vox_emissive {
                // Depth-occluded opaque multi-color HDR voxel VFX (per-voxel heat colors in vertex colors!)
                m.emissive = col;
                m.emissive_intensity = inline_ei.unwrap_or(1.45);
                m.blend = blend;
                m.shade = "unlit".into();
                m.opacity = inline_op.unwrap_or(1.0);
                m.fresnel = inline_fresnel.unwrap_or(0.0);
                m.bloom = 1.15;
            } else {
                m.emissive = if is_dark_ink { "#000000".into() } else { col };
                m.emissive_intensity = inline_ei.unwrap_or_else(|| if is_dark_ink { 0.0 } else if blend == "alpha" { 0.35 } else if kind_l == "vfx_lightning" { 2.8 } else { 2.0 });
                m.blend = blend;
                m.shade = "unlit".into();
                m.opacity = inline_op.unwrap_or(0.92);
                m.fresnel = inline_fresnel.unwrap_or_else(|| if kind_l == "vfx_orb" { 2.6 } else { 0.3 });
                m.bloom = if m.blend == "alpha" { 0.0 } else { 1.45 };
            }
            if let Some(ref tx) = inline_tex {
                if tx.starts_with("img:") {
                    let vfx_spec = if let Some(ref fb) = inline_flipbook {
                        format!("{},fb={}", tx, fb)
                    } else {
                        tx.clone()
                    };
                    m.vfx = Some(vfx_spec);
                    m.texture = Some(TextureRecipe::parse(tx));
                } else if self.state.vfx_stacks.contains_key(tx) {
                    m.vfx = Some(tx.clone());
                } else {
                    m.texture = Some(TextureRecipe::parse(tx));
                }
            }
            self.state.materials.insert(mat_id.clone(), m);
            material = mat_id;
        } else if material.starts_with('#') {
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

        if project_ground {
            if let Some(hy) = self.sample_ground_y_at(pos[0], pos[2], pos[1] + 50.0, Some(&id)) {
                pos[1] = hy + 0.015;
            }
        }

        let base_scale = scale;
        let obj = SceneObject {
            id: id.clone(),
            kind: kind_l,
            params,
            pos,
            rot,
            scale,
            material,
            parent,
            mods,
            visible: true,
            anim: None,
            rig_attach,
            collider: None,
            morphs: Vec::new(),
            is_ref: false,
            face_mats: Vec::new(),
            inverted_hull: false,
        };

        if let Some(existing) = self.state.objects.iter_mut().find(|o| o.id == id) {
            *existing = obj;
        } else {
            self.state.objects.push(obj);
        }

        // Apply inline `life=t0..t1 [fade=in,out] [scale_curve=s0->s1[->s2]]` timeline keyframes cleanly
        self.apply_life_keyframes(&id, base_scale, life_span, fade_io, scale_curve.as_deref());
        Ok(())
    }

    pub(super) fn apply_life_keyframes(
        &mut self,
        id: &str,
        base_scale: [f32; 3],
        life_span: Option<(f32, f32)>,
        fade_io: (f32, f32),
        scale_curve: Option<&[f32]>,
    ) {
        if let Some((t0, t1)) = life_span {
            let span = (t1 - t0).max(0.01);
            let fi = fade_io.0.min(span * 0.45);
            let fo = fade_io.1.min(span * 0.45);
            let clip_name = self.state.timeline.active_clip.clone();
            let dur = self.state.timeline.duration.max(t1);
            let clip = self
                .state
                .clips
                .entry(clip_name.clone())
                .or_insert_with(|| crate::anim::AnimClip::new(&clip_name, dur));
            if dur > clip.duration {
                clip.duration = dur;
            }
            if t0 > 1e-4 {
                clip.set_key(id, "opacity", (t0 - 0.005).max(0.0), [0.0, 0.0, 0.0], "step");
            }
            clip.set_key(id, "opacity", t0, [0.0, 0.0, 0.0], "smooth");
            clip.set_key(id, "opacity", t0 + fi.max(0.005), [1.0, 1.0, 1.0], "smooth");
            if t1 - fo > t0 + fi + 0.005 {
                clip.set_key(id, "opacity", t1 - fo, [1.0, 1.0, 1.0], "smooth");
            }
            clip.set_key(id, "opacity", t1, [0.0, 0.0, 0.0], "smooth");
            if let Some(sc) = scale_curve {
                let n = sc.len();
                for (si, &mult) in sc.iter().enumerate() {
                    let frac = si as f32 / (n - 1).max(1) as f32;
                    let kt = t0 + span * frac;
                    let sv = [base_scale[0] * mult, base_scale[1] * mult, base_scale[2] * mult];
                    clip.set_key(id, "scale", kt, sv, "smooth");
                }
            }
        }
    }

    /// Downward vertical raycast against ground/terrain meshes (falling back to any opaque mesh) to snap props or VFX onto surfaces.
    pub(crate) fn sample_ground_y_at(&self, x: f32, z: f32, start_y: f32, exclude_id: Option<&str>) -> Option<f32> {
        let ro = crate::math::Vec3::new(x, start_y, z);
        let rd = crate::math::Vec3::new(0.0, -1.0, 0.0);
        let mut best_ground: Option<f32> = None;
        let mut best_any: Option<f32> = None;
        for o in &self.state.objects {
            if !o.visible || o.is_ref || o.kind.starts_with("vfx_") || exclude_id == Some(o.id.as_str()) {
                continue;
            }
            let mesh = self.get_object_mesh(o);
            if mesh.indices.len() < 3 {
                continue;
            }
            let idl = o.id.to_ascii_lowercase();
            let is_ground = matches!(o.kind.as_str(), "plane" | "floor" | "terrain" | "cliff")
                || idl.contains("ground")
                || idl.contains("floor")
                || idl.contains("terrain");
            let wm = self.world_matrix(&o.id);
            for tri in mesh.indices.chunks_exact(3) {
                let v0 = wm.transform_point(crate::math::Vec3::from_arr(mesh.positions[tri[0] as usize]));
                let v1 = wm.transform_point(crate::math::Vec3::from_arr(mesh.positions[tri[1] as usize]));
                let v2 = wm.transform_point(crate::math::Vec3::from_arr(mesh.positions[tri[2] as usize]));
                let min_x = v0.x.min(v1.x).min(v2.x);
                let max_x = v0.x.max(v1.x).max(v2.x);
                let min_z = v0.z.min(v1.z).min(v2.z);
                let max_z = v0.z.max(v1.z).max(v2.z);
                if x < min_x - 1e-4 || x > max_x + 1e-4 || z < min_z - 1e-4 || z > max_z + 1e-4 {
                    continue;
                }
                let e1 = v1 - v0;
                let e2 = v2 - v0;
                let h = rd.cross(e2);
                let a = e1.dot(h);
                if a.abs() < 1e-7 {
                    continue;
                }
                let f = 1.0 / a;
                let s = ro - v0;
                let u = f * s.dot(h);
                if u < -1e-5 || u > 1.0 + 1e-5 {
                    continue;
                }
                let q = s.cross(e1);
                let v = f * rd.dot(q);
                if v < -1e-5 || u + v > 1.0 + 1e-5 {
                    continue;
                }
                let t = f * e2.dot(q);
                if t > 0.0 {
                    let hy = start_y - t;
                    if is_ground && best_ground.map(|by| hy > by).unwrap_or(true) {
                        best_ground = Some(hy);
                    }
                    if best_any.map(|by| hy > by).unwrap_or(true) {
                        best_any = Some(hy);
                    }
                }
            }
        }
        best_ground.or(best_any)
    }

    pub(super) fn cmd_mat(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: mat <id> [#hex] [r=0.5] [m=0.2] [e=#hex] [ei=1] [tex=recipe]")?.clone();
        let entry = self.state.materials.entry(id.clone()).or_insert_with(|| MaterialDef::default_mat(&id));
        let mut pending_tex: Option<&str> = None;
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
                    "o" | "opacity" => entry.opacity = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 1.0),
                    "cc" | "clearcoat" => entry.clearcoat = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "sss" => entry.sss = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "sheen" | "sh" | "velvet" => entry.sheen = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "irid" | "iridescence" | "thin_film" => entry.iridescence = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "tr" | "transmission" | "glass" => entry.transmission = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "ior" => entry.ior = v.parse::<f32>().unwrap_or(1.5).clamp(1.0, 2.6),
                    "tex" | "texture" => {
                        pending_tex = Some(v);
                    }
                    "uv" => {
                        let parts: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                        if parts.len() == 1 { entry.uv_scale = [parts[0], parts[0]]; }
                        else if parts.len() >= 2 { entry.uv_scale = [parts[0], parts[1]]; }
                    }
                    "uv_world_scale" | "uv_world" | "world_uv" => {
                        entry.uv_world_scale = if v.eq_ignore_ascii_case("true") {
                            1.0
                        } else {
                            v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 32.0)
                        };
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
                            "water" | "ocean" | "sea" => "water".into(),
                            "refract" | "distort" | "heat" => {
                                if entry.refract <= 0.001 { entry.refract = 0.35; }
                                "refract".into()
                            }
                            _ => "opaque".into(),
                        };
                    }
                    "water" => {
                        if v != "0" && !v.eq_ignore_ascii_case("false") {
                            entry.blend = "water".into();
                            if (entry.roughness - 0.55).abs() < 1e-3 {
                                entry.roughness = 0.06;
                            }
                            if entry.clearcoat < 0.1 {
                                entry.clearcoat = 0.85;
                            }
                            entry.ior = 1.333;
                        }
                    }
                    "soft" | "soft_fade" | "depth_fade" => entry.soft_fade = v.parse::<f32>().unwrap_or(0.38).clamp(0.0, 3.0),
                    "fresnel" | "rim" => entry.fresnel = v.parse::<f32>().unwrap_or(1.2).clamp(0.0, 5.0),
                    "fresnel_fade" | "edge_soft" | "vol_fade" => {
                        entry.fresnel_fade = v.parse::<f32>().unwrap_or(1.6).clamp(0.0, 6.0);
                        if entry.fresnel_fade > 0.0 && entry.blend == "opaque" {
                            entry.blend = "add".into();
                        }
                    }
                    "layer" | "sort" | "z_bias" => {
                        entry.sort_layer = v.parse::<i8>().unwrap_or(0).clamp(-8, 8);
                    }
                    "cutout" | "clip_noise" | "alpha_cutout" => {
                        if v == "none" || v == "0" || v == "-" {
                            entry.cutout = [0.0, 0.0];
                        } else {
                            let pts: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                            if pts.len() == 1 {
                                entry.cutout = [6.0, pts[0].clamp(0.01, 0.98)];
                            } else if pts.len() >= 2 {
                                entry.cutout = [pts[0].clamp(0.5, 48.0), pts[1].clamp(0.01, 0.98)];
                            }
                        }
                    }
                    "tear" | "tear_u" | "tatter" => {
                        entry.tear_u = v.parse::<f32>().unwrap_or(0.45).clamp(0.0, 0.95);
                        if entry.tear_u > 0.0 && entry.cutout[0] <= 0.01 {
                            entry.cutout = [7.0, 0.01];
                        }
                    }
                    "refract" | "heat" => {
                        entry.refract = v.parse::<f32>().unwrap_or(0.35).clamp(0.0, 2.0);
                        if entry.refract > 0.001 && entry.blend == "opaque" {
                            entry.blend = "refract".into();
                        }
                    }
                    "disp" | "vfx_disp" => entry.vfx_disp = v.parse::<f32>().unwrap_or(0.06).clamp(0.0, 1.0),
                    "fade_u" | "ufade" => {
                        let pts: Vec<f32> = v.split(',').filter_map(|x| x.parse::<f32>().ok()).collect();
                        if pts.len() == 1 { entry.fade_u = [pts[0].clamp(0.0, 1.0), 0.0]; }
                        else if pts.len() >= 2 { entry.fade_u = [pts[0].clamp(0.0, 1.0), pts[1].clamp(0.0, 1.0)]; }
                        if (entry.fade_u[0] > 0.0 || entry.fade_u[1] > 0.0) && entry.blend == "opaque" {
                            entry.blend = "alpha".into();
                        }
                    }
                    "fade_v" | "vfade" => {
                        let pts: Vec<f32> = v.split(',').filter_map(|x| x.parse::<f32>().ok()).collect();
                        if pts.len() == 1 { let f = pts[0].clamp(0.0, 0.5); entry.fade_v = [f, f]; }
                        else if pts.len() >= 2 { entry.fade_v = [pts[0].clamp(0.0, 1.0), pts[1].clamp(0.0, 1.0)]; }
                        if (entry.fade_v[0] > 0.0 || entry.fade_v[1] > 0.0) && entry.blend == "opaque" {
                            entry.blend = "alpha".into();
                        }
                    }
                    "fade_r" | "fade_radial" | "rfade" => {
                        let pts: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect();
                        if pts.len() == 1 { entry.fade_r = [0.0, pts[0].clamp(0.0, 1.0)]; }
                        else if pts.len() >= 2 { entry.fade_r = [pts[0].clamp(0.0, 1.0), pts[1].clamp(0.0, 1.0)]; }
                        if (entry.fade_r[0] > 0.0 || entry.fade_r[1] > 0.0) && entry.blend == "opaque" {
                            entry.blend = "alpha".into();
                        }
                    }
                    "clip_u" | "uclip" => {
                        let pts: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect();
                        if pts.len() == 1 { entry.clip_u = [0.0, pts[0].clamp(0.0, 1.0)]; }
                        else if pts.len() >= 2 { entry.clip_u = [pts[0].clamp(0.0, 1.0), pts[1].clamp(0.0, 1.0)]; }
                    }
                    "reveal" | "reveal_u" => {
                        if let Ok(hi) = v.parse::<f32>() {
                            entry.clip_u = [0.0, hi.clamp(0.0, 1.0)];
                        }
                    }
                    "wipe" | "wipe_u" => {
                        if let Ok(lo) = v.parse::<f32>() {
                            entry.clip_u = [lo.clamp(0.0, 1.0), 1.0];
                        }
                    }
                    "streaks" | "streak" => {
                        let pts: Vec<f32> = v.split(',').filter_map(|x| x.parse::<f32>().ok()).collect();
                        if pts.len() == 1 { entry.streaks = [10.0, pts[0].clamp(0.0, 1.0)]; }
                        else if pts.len() >= 2 { entry.streaks = [pts[0].clamp(1.0, 64.0), pts[1].clamp(0.0, 1.0)]; }
                        if entry.streaks[1] > 0.0 && entry.blend == "opaque" {
                            entry.blend = "alpha".into();
                        }
                    }
                    "alpha_noise" | "anoise" | "wisp" => {
                        let pts: Vec<f32> = v.split(',').filter_map(|x| x.parse::<f32>().ok()).collect();
                        if pts.len() == 1 { entry.alpha_noise = [4.0, pts[0].clamp(0.0, 1.0)]; }
                        else if pts.len() >= 2 { entry.alpha_noise = [pts[0].clamp(0.5, 40.0), pts[1].clamp(0.0, 1.0)]; }
                        if entry.alpha_noise[1] > 0.0 && entry.blend == "opaque" {
                            entry.blend = "alpha".into();
                        }
                    }
                    "erode" | "flame_erode" | "edge_erode" => {
                        let pts: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect();
                        if pts.len() == 1 { entry.erode = [pts[0].clamp(0.0, 1.0), 6.0]; }
                        else if pts.len() >= 2 { entry.erode = [pts[0].clamp(0.0, 1.0), pts[1].clamp(0.5, 40.0)]; }
                        if entry.erode[0] > 0.0 && entry.blend == "opaque" {
                            entry.blend = "alpha".into();
                        }
                    }
                    "alpha_cut" | "acut" | "cel_cut" | "sharp_alpha" => {
                        let pts: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect();
                        if pts.len() == 1 { entry.alpha_cut = [pts[0].clamp(0.0, 0.95), 0.045]; }
                        else if pts.len() >= 2 { entry.alpha_cut = [pts[0].clamp(0.0, 0.95), pts[1].clamp(0.005, 0.45)]; }
                        if entry.alpha_cut[0] > 0.0 && entry.blend == "opaque" {
                            entry.blend = "alpha".into();
                        }
                    }
                    "uv_swap" | "swap_uv" => entry.uv_swap = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "ramp" | "grad" | "color_ramp" => {
                        if v == "none" || v == "-" {
                            entry.vfx_ramp.clear();
                        } else {
                            let stops: Vec<String> = v
                                .split(',')
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .take(3)
                                .collect();
                            if stops.len() >= 2 {
                                entry.vfx_ramp = stops;
                                if entry.blend == "opaque" {
                                    entry.blend = "add".into();
                                }
                            }
                        }
                    }
                    "ramp_mode" | "rmode" => entry.ramp_mode = v.to_lowercase(),
                    "scroll" | "uv_scroll" => {
                        let pts: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                        if pts.len() == 1 {
                            entry.uv_scroll = [pts[0], 0.0];
                        } else if pts.len() >= 2 {
                            entry.uv_scroll = [pts[0], pts[1]];
                        }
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
                    "outline_c" | "outline_color" | "ink_c" | "ink_color" => {
                        entry.outline_color = if v == "none" || v == "-" { None } else { Some(v.to_string()) };
                    }
                    "outline_ei" | "outline_e" | "ink_ei" => {
                        entry.outline_emissive = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 20.0);
                    }
                    "bloom" => entry.bloom = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 3.0),
                    "vol" | "volumetric" | "scatter" => {
                        entry.volumetric = v.parse::<f32>().unwrap_or(0.85).clamp(0.0, 1.0);
                    }
                    "dissolve" => {
                        let pts: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                        if !pts.is_empty() {
                            entry.dissolve[0] = pts[0].clamp(0.0, 1.0);
                            if let Some(&fq) = pts.get(1) { entry.dissolve[1] = fq.clamp(0.5, 24.0); }
                            if let Some(&ew) = pts.get(2) { entry.dissolve[2] = ew.clamp(0.015, 0.35); }
                        }
                    }
                    "dissolve_c" | "dissolve_color" | "burn_c" => {
                        entry.dissolve_color = if v == "none" || v == "-" { None } else { Some(v.to_string()) };
                    }
                    "dissolve_i" | "dissolve_ei" | "burn_i" => {
                        entry.dissolve_intensity = v.parse::<f32>().unwrap_or(3.2).clamp(0.0, 15.0);
                    }
                    "tri" | "triplanar" => entry.triplanar = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "top" => {
                        if v == "none" || v == "-" {
                            entry.top_color = None;
                            entry.top_amount = 0.0;
                            entry.top_sat = 1.0;
                        } else {
                            let parts: Vec<&str> = v.split(':').collect();
                            let c_raw = parts[0];
                            let is_moss = c_raw.eq_ignore_ascii_case("moss");
                            let def_amt = if is_moss { 0.80 } else { 0.65 };
                            let amt = parts.get(1)
                                .and_then(|s| s.parse::<f32>().ok())
                                .unwrap_or(def_amt)
                                .clamp(0.0, 1.5);
                            if let Some(sat_s) = parts.get(2) {
                                if let Ok(sat) = sat_s.parse::<f32>() {
                                    entry.top_sat = sat.clamp(0.0, 2.5);
                                }
                            } else if is_moss && (entry.top_sat - 1.0).abs() < 1e-4 {
                                entry.top_sat = 1.25;
                            }
                            entry.top_color = Some(match c_raw.to_lowercase().as_str() {
                                "moss" => "#245619".into(),
                                "snow" => "#e8f2fc".into(),
                                "dust" | "sand" => "#b89c74".into(),
                                "rust" => "#7a3b22".into(),
                                "ash" => "#565a62".into(),
                                _ => c_raw.to_string(),
                            });
                            entry.top_amount = amt;
                        }
                    }
                    "top_sat" | "top_saturation" | "moss_sat" => {
                        entry.top_sat = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 2.5);
                    }
                    "top_str" | "top_strength" | "top_amt" | "moss_strength" | "moss_str" => {
                        entry.top_amount = v.parse::<f32>().unwrap_or(0.80).clamp(0.0, 1.5);
                    }
                    "cavity" | "dirt" => {
                        if v == "none" || v == "-" {
                            entry.cavity_color = None;
                            entry.cavity_amount = 0.0;
                        } else {
                            let (c_raw, amt) = match v.split_once(':') {
                                Some((a, b)) => (a, b.parse::<f32>().unwrap_or(0.55).clamp(0.0, 1.0)),
                                None => (v, 0.55),
                            };
                            entry.cavity_color = Some(c_raw.to_string());
                            entry.cavity_amount = amt;
                        }
                    }
                    "edge" | "edge_wear" | "wear" => {
                        if v == "none" || v == "-" {
                            entry.edge_color = None;
                            entry.edge_amount = 0.0;
                        } else if let Ok(amt) = v.parse::<f32>() {
                            entry.edge_color = Some("#eef4ff".into());
                            entry.edge_amount = amt.clamp(0.0, 1.0);
                        } else {
                            let (c_raw, amt) = match v.split_once(':') {
                                Some((a, b)) => (a, b.parse::<f32>().unwrap_or(0.50).clamp(0.0, 1.0)),
                                None => (v, 0.50),
                            };
                            entry.edge_color = Some(c_raw.to_string());
                            entry.edge_amount = amt;
                        }
                    }
                    "em_mask" | "emmask" => {
                        if v == "none" || v == "-" {
                            entry.em_mask = None;
                        } else {
                            let (mode, thr) = match v.split_once(':') {
                                Some((a, b)) => (a.to_lowercase(), b.parse::<f32>().unwrap_or(0.55).clamp(0.05, 0.98)),
                                None => (v.to_lowercase(), 0.55),
                            };
                            entry.em_mask = Some(mode);
                            entry.em_thresh = thr;
                        }
                    }
                    _ => {}
                }
            }
        }
        if let Some(v) = pending_tex {
            if v == "none" || v == "-" {
                entry.texture = None;
            } else {
                let rec = TextureRecipe::parse_with_base_color(v, &entry.color);
                crate::textures::validate_texture_recipe(&rec)
                    .map_err(|e| format!("mat '{}' invalid tex='{}': {}", id, v, e))?;
                entry.texture = Some(rec);
            }
        }
        Ok(())
    }

    pub(super) fn cmd_tex(&mut self, args: &[String]) -> Result<(), String> {
        let mat_id = args.first().ok_or("usage: tex <matId> <recipe>")?.clone();
        let recipe_str = args.get(1).ok_or("missing texture recipe")?.as_str();
        let entry = self.state.materials.entry(mat_id.clone()).or_insert_with(|| MaterialDef::default_mat(&mat_id));
        if recipe_str == "none" || recipe_str == "-" {
            entry.texture = None;
        } else {
            let rec = TextureRecipe::parse_with_base_color(recipe_str, &entry.color);
            crate::textures::validate_texture_recipe(&rec)
                .map_err(|e| format!("tex '{}' invalid recipe '{}': {}", mat_id, recipe_str, e))?;
            entry.texture = Some(rec);
        }
        Ok(())
    }

    pub(super) fn cmd_mod(&mut self, args: &[String]) -> Result<(), String> {
        let pat = args.first().ok_or("usage: mod <objId|pattern> <modifier|clear>")?;
        let spec = args.get(1).ok_or("missing modifier spec")?;
        let idxs = self.matching_indices(pat);
        if idxs.is_empty() { return Err("object not found".into()); }
        let spec_low = spec.to_lowercase();
        let is_cloth_spec = spec_low == "cloth"
            || spec_low == "drape"
            || spec_low.starts_with("cloth:")
            || spec_low.starts_with("drape:");
        let extra = args.get(2..).unwrap_or(&[]);
        let has_cloth_opts = extra.iter().any(|tok| {
            tok.split_once('=').map(|(k, _)| {
                matches!(
                    k.to_lowercase().as_str(),
                    "pin" | "pins" | "pin_mode" | "collide" | "collider" | "steps" | "grav" | "gravity" | "stiff" | "stiffness"
                )
            }).unwrap_or(false)
        });
        if is_cloth_spec && (has_cloth_opts || !extra.is_empty()) {
            let mut steps = 28usize;
            let mut gravity = 9.8f32;
            let mut stiffness = 0.85f32;
            let mut pin_mode = "top".to_string();
            let mut collide_id: Option<String> = None;
            if let Some((_, raw_args)) = spec.split_once(':') {
                let parts: Vec<f32> = raw_args.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                if let Some(&s0) = parts.first() { stiffness = s0.clamp(0.05, 1.0); }
                if let Some(&g1) = parts.get(1) { gravity = g1; }
                if let Some(&st2) = parts.get(2) { steps = (st2.round() as usize).clamp(4, 120); }
            }
            for tok in extra {
                if let Some((k, v)) = tok.split_once('=') {
                    match k.to_lowercase().as_str() {
                        "pin" | "pins" | "pin_mode" => pin_mode = v.to_lowercase(),
                        "collide" | "collider" => {
                            collide_id = if v == "none" || v == "-" { None } else { Some(v.to_string()) };
                        }
                        "steps" | "iter" | "n" => steps = v.parse::<usize>().unwrap_or(28).clamp(4, 120),
                        "grav" | "gravity" | "g" => gravity = v.parse::<f32>().unwrap_or(9.8),
                        "stiff" | "stiffness" | "k" => stiffness = v.parse::<f32>().unwrap_or(0.85).clamp(0.05, 1.0),
                        _ => {}
                    }
                } else if tok.contains(',') {
                    let parts: Vec<f32> = tok.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                    if let Some(&s0) = parts.first() { stiffness = s0.clamp(0.05, 1.0); }
                    if let Some(&g1) = parts.get(1) { gravity = g1; }
                    if let Some(&st2) = parts.get(2) { steps = (st2.round() as usize).clamp(4, 120); }
                }
            }
            let collider_data = if let Some(ref cid) = collide_id {
                let cobj = self
                    .state
                    .objects
                    .iter()
                    .find(|o| o.id == *cid)
                    .cloned()
                    .ok_or_else(|| format!("cloth collider object '{}' not found", cid))?;
                let cmesh = self.get_object_mesh(&cobj);
                let cwm = self.world_matrix(cid);
                Some((cmesh, cwm))
            } else {
                None
            };
            for idx in idxs {
                let obj_snap = self.state.objects[idx].clone();
                let mut m = (*self.get_object_mesh(&obj_snap)).clone();
                let cloth_wm = self.world_matrix(&obj_snap.id);
                let col_ref = collider_data
                    .as_ref()
                    .map(|(cm, cwm)| (cm.as_ref(), cloth_wm.inverse().mul(*cwm)));
                crate::mesh::simulate_cloth_pbd_with_collider(
                    &mut m, steps, gravity, stiffness, &pin_mode, col_ref,
                );
                let ckey = self.register_custom_mesh(m);
                let obj = &mut self.state.objects[idx];
                obj.kind = "custom".into();
                obj.params = vec![ckey];
                obj.mods.clear();
            }
            return Ok(());
        }
        let full_spec = if spec == "clear" || extra.is_empty() {
            spec.clone()
        } else if spec.contains(':') {
            format!("{},{}", spec, extra.join(","))
        } else {
            format!("{}:{}", spec, extra.join(","))
        };
        for idx in idxs {
            let obj = &mut self.state.objects[idx];
            if full_spec == "clear" { obj.mods.clear(); } else { obj.mods.push(full_spec.clone()); }
        }
        Ok(())
    }

    pub(super) fn cmd_transform(&mut self, field: &str, args: &[String]) -> Result<(), String> {
        let pat = args.first().ok_or("missing object id")?;
        let vals = args.get(1).ok_or("missing x,y,z")?;
        let resolved_pos = if field == "pos" { Some(self.resolve_pos_expr(vals)) } else { None };
        let idxs = self.matching_indices(pat);
        if idxs.is_empty() { return Err("object not found".into()); }
        for idx in idxs {
            let obj = &mut self.state.objects[idx];
            match field {
                "pos" => obj.pos = resolved_pos.unwrap_or_else(|| parse_vec3(vals.trim_start_matches('@'))),
                "rot" => obj.rot = parse_vec3(vals),
                "scale" => obj.scale = parse_scale3(vals),
                _ => {}
            }
        }
        Ok(())
    }

    pub(super) fn cmd_set(&mut self, args: &[String]) -> Result<(), String> {
        let pat = args.first().ok_or("usage: set <objId|pattern> key=val ...")?;
        let idxs = self.matching_indices(pat);
        if idxs.is_empty() { return Err("object not found".into()); }
        let mut resolved_positions: Vec<(usize, [f32; 3])> = Vec::new();
        for (ti, tok) in args[1..].iter().enumerate() {
            if let Some(rest) = tok.strip_prefix('@') {
                resolved_positions.push((ti, self.resolve_pos_expr(rest)));
            } else if let Some((k, v)) = tok.split_once('=') {
                if k.eq_ignore_ascii_case("pos") || k.eq_ignore_ascii_case("p") {
                    resolved_positions.push((ti, self.resolve_pos_expr(v)));
                }
            }
        }
        for idx in idxs {
            let obj = &mut self.state.objects[idx];
            for (ti, tok) in args[1..].iter().enumerate() {
                if tok.starts_with('@') {
                    if let Some((_, p)) = resolved_positions.iter().find(|(i, _)| *i == ti) { obj.pos = *p; }
                } else if let Some((k, v)) = tok.split_once('=') {
                    match k.to_lowercase().as_str() {
                        "pos" | "p" => if let Some((_, p)) = resolved_positions.iter().find(|(i, _)| *i == ti) { obj.pos = *p; },
                        "rot" | "r" => obj.rot = parse_vec3(v),
                        "scale" | "s" => obj.scale = parse_scale3(v),
                        "mat" | "m" => obj.material = v.to_string(),
                        "vis" | "visible" => obj.visible = v != "0" && v != "false",
                        "params" => obj.params = v.split(',').map(|x| x.to_string()).collect(),
                        _ => {}
                    }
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
            if let Some(rest) = tok.strip_prefix('@') { copy.pos = self.resolve_pos_expr(rest); }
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
        let id = args.first().ok_or("usage: light <id> <dir|point|area|spot|ambient> [@x,y,z] [-> tx,ty,tz] [c=#hex] [i=1.5] [size=1.4] [angle=38]")?.clone();
        if id == "clear" { self.state.lights.clear(); return Ok(()); }
        let mut kind = "point".to_string();
        let mut pos = [3.0, 5.0, 3.0];
        let mut target = [0.0, 0.5, 0.0];
        let mut color = "#ffffff".to_string();
        let mut intensity = 1.5f32;
        let mut size = 1.4f32;
        let mut angle = 38.0f32;
        let mut next_is_target = false;
        for tok in &args[1..] {
            if tok == "->" { next_is_target = true; }
            else if next_is_target { target = self.resolve_pos_expr(tok); next_is_target = false; }
            else if matches!(tok.as_str(), "dir" | "point" | "area" | "spot" | "ambient") { kind = tok.clone(); }
            else if let Some(rest) = tok.strip_prefix('@') { pos = self.resolve_pos_expr(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "c" | "color" => color = v.to_string(),
                    "i" | "intensity" => intensity = v.parse().unwrap_or(1.5),
                    "t" | "target" => target = self.resolve_pos_expr(v),
                    "size" | "r" | "radius" => size = v.parse::<f32>().unwrap_or(1.4).clamp(0.1, 12.0),
                    "angle" | "cone" => angle = v.parse::<f32>().unwrap_or(38.0).clamp(5.0, 140.0),
                    _ => {}
                }
            }
        }
        let light = LightDef { id: id.clone(), kind, pos, color, intensity, target, size, angle };
        if let Some(ex) = self.state.lights.iter_mut().find(|l| l.id == id) { *ex = light; }
        else { self.state.lights.push(light); }
        Ok(())
    }

    pub(super) fn cmd_light_rig(&mut self, args: &[String]) -> Result<(), String> {
        let preset = args
            .first()
            .ok_or("usage: light_rig <3point|rembrandt|rim_hero|product_box|split_neon>")?
            .to_lowercase();
        let lights = crate::render::build_light_rig_preset(&preset);
        if lights.is_empty() {
            return Err(format!(
                "unknown light_rig '{}' (use 3point|rembrandt|rim_hero|product_box|split_neon)",
                preset
            ));
        }
        self.state.lights = lights;
        Ok(())
    }

    pub(super) fn cmd_fog(&mut self, args: &[String]) -> Result<(), String> {
        let first = args.first().map(|s| s.to_lowercase()).unwrap_or_else(|| "0.04".into());
        if first == "off" || first == "none" || first == "0" || first == "clear" {
            self.state.fog = None;
            return Ok(());
        }
        let mut density = 0.045f32;
        let mut color = "#7a94b8".to_string();
        let mut height = 3.5f32;
        let mut near = 0.0f32;
        let mut far = 0.0f32;
        let mut bare_nums: Vec<f32> = Vec::new();
        for tok in args {
            if tok.starts_with('#') {
                color = tok.clone();
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "c" | "color" => color = v.to_string(),
                    "d" | "density" => density = v.parse::<f32>().unwrap_or(0.045).clamp(0.0, 1.0),
                    "h" | "height" => height = v.parse::<f32>().unwrap_or(3.5).clamp(0.2, 50.0),
                    "near" | "start" => near = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "far" | "end" => far = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    _ => {}
                }
            } else if let Ok(num) = tok.parse::<f32>() {
                bare_nums.push(num);
            }
        }
        // Support both `fog #hex <near> <far>` (linear when #hex comes first) and `fog <density> [#hex] [height]` (exponential).
        let starts_with_hex = args.first().map(|s| s.starts_with('#')).unwrap_or(false);
        if bare_nums.len() >= 2 && far <= 0.01 {
            if starts_with_hex || bare_nums[0] > 1.0 {
                near = bare_nums[0].max(0.0);
                far = bare_nums[1].max(near + 0.1);
            } else {
                density = bare_nums[0].clamp(0.0, 1.0);
                height = bare_nums[1].clamp(0.2, 100.0);
            }
        } else if bare_nums.len() == 1 && first.parse::<f32>().is_ok() {
            density = bare_nums[0].clamp(0.0, 1.0);
        }
        self.state.fog = Some(FogDef { color, density, height, near, far });
        Ok(())
    }

    pub(super) fn cmd_cam(&mut self, args: &[String]) -> Result<(), String> {
        if args.first().map(|s| s.eq_ignore_ascii_case("auto")).unwrap_or(false) {
            return self.cmd_cam_auto(args);
        }
        if args.first().map(|s| s.eq_ignore_ascii_case("focus")).unwrap_or(false) {
            return self.cmd_cam_focus(args);
        }
        if args.first().map(|s| s.eq_ignore_ascii_case("use")).unwrap_or(false) {
            let name = args.get(1).ok_or("usage: cam use <shotName>")?;
            let c = self.state.cameras.get(name).ok_or_else(|| format!("camera '{}' not found", name))?.clone();
            self.state.camera = c;
            return Ok(());
        }
        if args.first().map(|s| s.eq_ignore_ascii_case("shake")).unwrap_or(false) {
            if args.get(1).map(|s| matches!(s.to_lowercase().as_str(), "off" | "none" | "clear" | "0")).unwrap_or(false) {
                self.state.camera.shake = None;
                return Ok(());
            }
            let mut sh = self.state.camera.shake.clone().unwrap_or(CameraShakeDef {
                amp: 0.14, freq: 26.0, start: 0.0, dur: 0.55,
            });
            for tok in &args[1..] {
                if let Some((k, v)) = tok.split_once('=') {
                    match k.to_lowercase().as_str() {
                        "amp" | "a" | "i" => sh.amp = v.parse::<f32>().unwrap_or(0.14).clamp(0.0, 1.5),
                        "freq" | "f" => sh.freq = v.parse::<f32>().unwrap_or(26.0).clamp(2.0, 90.0),
                        "start" | "t" => sh.start = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                        "dur" | "d" => sh.dur = v.parse::<f32>().unwrap_or(0.55).clamp(0.05, 10.0),
                        _ => {}
                    }
                } else if let Ok(a) = tok.parse::<f32>() {
                    sh.amp = a.clamp(0.0, 1.5);
                }
            }
            self.state.camera.shake = Some(sh);
            return Ok(());
        }
        let mut next_is_target = false;
        let mut expect_ortho_h = false;
        for tok in args {
            if tok == "->" { next_is_target = true; expect_ortho_h = false; }
            else if next_is_target { self.state.camera.target = parse_vec3(tok); next_is_target = false; }
            else if tok.eq_ignore_ascii_case("ortho") || tok.eq_ignore_ascii_case("orthographic") {
                self.state.camera.ortho = true;
                expect_ortho_h = true;
            }
            else if tok.eq_ignore_ascii_case("persp") || tok.eq_ignore_ascii_case("perspective") {
                self.state.camera.ortho = false;
                expect_ortho_h = false;
            }
            else if expect_ortho_h && tok.parse::<f32>().is_ok() {
                self.state.camera.ortho_height = tok.parse::<f32>().unwrap_or(0.0).max(0.0);
                expect_ortho_h = false;
            }
            else if let Some(rest) = tok.strip_prefix('@') { self.state.camera.pos = parse_vec3(rest); expect_ortho_h = false; }
            else if let Some((k, v)) = tok.split_once('=') {
                expect_ortho_h = false;
                match k.to_lowercase().as_str() {
                    "fov" => self.state.camera.fov = v.parse::<f32>().unwrap_or(45.0).clamp(15.0, 110.0),
                    "target" | "t" => self.state.camera.target = parse_vec3(v),
                    "dof" | "aperture" => self.state.camera.dof = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.5),
                    "focus" | "focus_dist" => self.state.camera.focus_dist = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 200.0),
                    "roll" => self.state.camera.roll = v.parse::<f32>().unwrap_or(0.0).clamp(-180.0, 180.0),
                    "ortho" | "orthographic" => self.state.camera.ortho = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "height" | "h" | "ortho_height" => self.state.camera.ortho_height = v.parse::<f32>().unwrap_or(0.0).max(0.0),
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
                    "c3" => layer.c3 = if v == "none" || v == "-" { None } else { Some(v.to_string()) },
                    "blackbody" | "bb" => layer.blackbody = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "tile" | "seamless" => layer.tile = v != "0" && !v.eq_ignore_ascii_case("false"),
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
                    "cel" | "bands" | "sakuga" => layer.cel = v.parse::<u8>().unwrap_or(0).min(8),
                    "contrast" | "con" => layer.contrast = v.parse::<f32>().unwrap_or(1.0).clamp(0.2, 4.0),
                    "rim" | "shade" => layer.rim = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 2.5),
                    "curl" | "flow" => layer.curl = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 2.5),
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
