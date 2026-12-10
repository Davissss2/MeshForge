// AI Modeling Superpowers: cam auto, snap, mirror_obj, ring_array, palette, forge & spatial scene_audit

use serde_json::{json, Value};

use crate::math::{Mat4, Vec3};
use crate::textures::TextureRecipe;
use super::eval::{fmt_f, parse_vec3};
use super::{MaterialDef, SceneEngine, SceneObject};

fn obj_world_aabb(engine: &SceneEngine, obj_id: &str) -> Option<(Vec3, Vec3)> {
    let obj = engine.state.objects.iter().find(|o| o.id == obj_id)?;
    let mesh = engine.get_object_mesh(obj);
    if mesh.positions.is_empty() { return None; }
    let wm = engine.world_matrix(obj_id);
    let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    for &p in &mesh.positions {
        let wp = wm.transform_point(Vec3::from_arr(p));
        mn = mn.min(wp);
        mx = mx.max(wp);
    }
    Some((mn, mx))
}

fn scene_subject_aabb(engine: &SceneEngine) -> Option<(Vec3, Vec3)> {
    let built = engine.build_all_meshes();
    let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    let mut any = false;
    let mut any_non_ground = false;
    for (o, _, _) in &built {
        if o.kind != "plane" && o.kind != "floor" && o.kind != "terrain" {
            any_non_ground = true;
            break;
        }
    }
    for (o, m, wm) in &built {
        if any_non_ground && (o.kind == "plane" || o.kind == "floor" || o.kind == "terrain") {
            continue;
        }
        for &p in &m.positions {
            let wp = wm.transform_point(Vec3::from_arr(p));
            mn = mn.min(wp);
            mx = mx.max(wp);
            any = true;
        }
    }
    if any { Some((mn, mx)) } else { None }
}

impl SceneEngine {
    // `cam auto [hero|3/4|front|side|top|icon] [pad=1.25] [fov=40]`
    pub(super) fn cmd_cam_auto(&mut self, args: &[String]) -> Result<(), String> {
        let mut angle = "hero".to_string();
        let mut pad = 1.28f32;
        let mut fov_opt: Option<f32> = None;
        for tok in args {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "angle" | "view" => angle = v.to_lowercase(),
                    "pad" | "margin" => pad = v.parse::<f32>().unwrap_or(1.28).clamp(0.8, 3.0),
                    "fov" => fov_opt = v.parse::<f32>().ok().map(|f| f.clamp(18.0, 90.0)),
                    _ => {}
                }
            } else if !tok.eq_ignore_ascii_case("auto") {
                angle = tok.to_lowercase();
            }
        }
        let Some((mn, mx)) = scene_subject_aabb(self) else { return Ok(()); };
        let center = (mn + mx) * 0.5;
        let radius = ((mx - mn).len() * 0.5).max(0.35);
        let fov = fov_opt.unwrap_or(if angle == "icon" { 34.0 } else { 40.0 });
        let dist = (radius / (fov.to_radians() * 0.5).sin()) * pad;
        let dir = match angle.as_str() {
            "front" => Vec3::new(0.0, 0.12, 1.0),
            "back" => Vec3::new(0.0, 0.12, -1.0),
            "side" | "right" => Vec3::new(1.0, 0.12, 0.0),
            "left" => Vec3::new(-1.0, 0.12, 0.0),
            "top" => Vec3::new(0.0, 1.0, 0.08),
            "icon" => Vec3::new(0.58, 0.36, 0.73),
            _ => Vec3::new(0.62, 0.34, 0.72), // hero / 3/4
        }.norm();
        self.state.camera.pos = (center + dir * dist).to_arr();
        self.state.camera.target = center.to_arr();
        self.state.camera.fov = fov;
        Ok(())
    }

    // `snap <objId> [to] <targetId> <top|bottom|left|right|front|back|center> [gap=0]`
    pub(super) fn cmd_snap(&mut self, args: &[String]) -> Result<(), String> {
        let obj_id = args.first().ok_or("usage: snap <objId> [to] <targetId> <top|bottom|left|right|front|back|center> [gap=0]")?;
        let (tgt_id, side_idx) = if args.get(1).map(|s| s.eq_ignore_ascii_case("to")).unwrap_or(false) {
            (args.get(2).ok_or("missing targetId")?, 3usize)
        } else {
            (args.get(1).ok_or("missing targetId")?, 2usize)
        };
        let side = args.get(side_idx).map(|s| s.to_lowercase()).unwrap_or_else(|| "top".into());
        let mut gap = 0.0f32;
        for tok in args.get(side_idx + 1..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                if k == "gap" || k == "g" { gap = v.parse().unwrap_or(0.0); }
            } else if let Ok(v) = tok.parse::<f32>() {
                gap = v;
            }
        }
        let (omn, omx) = obj_world_aabb(self, obj_id).ok_or_else(|| format!("object '{}' not found or empty", obj_id))?;
        let (tmn, tmx) = obj_world_aabb(self, tgt_id).ok_or_else(|| format!("target '{}' not found or empty", tgt_id))?;
        let oc = (omn + omx) * 0.5;
        let tc = (tmn + tmx) * 0.5;
        let delta = match side.as_str() {
            "top" | "+y" => Vec3::new(tc.x - oc.x, tmx.y + gap - omn.y, tc.z - oc.z),
            "bottom" | "bot" | "-y" => Vec3::new(tc.x - oc.x, tmn.y - gap - omx.y, tc.z - oc.z),
            "right" | "+x" => Vec3::new(tmx.x + gap - omn.x, tc.y - oc.y, tc.z - oc.z),
            "left" | "-x" => Vec3::new(tmn.x - gap - omx.x, tc.y - oc.y, tc.z - oc.z),
            "front" | "+z" => Vec3::new(tc.x - oc.x, tc.y - oc.y, tmx.z + gap - omn.z),
            "back" | "-z" => Vec3::new(tc.x - oc.x, tc.y - oc.y, tmn.z - gap - omx.z),
            _ => tc - oc,
        };
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *obj_id) {
            o.pos[0] += delta.x;
            o.pos[1] += delta.y;
            o.pos[2] += delta.z;
        }
        Ok(())
    }

    // `mirror_obj <srcId> <dstId> [x|y|z]`
    pub(super) fn cmd_mirror_obj(&mut self, args: &[String]) -> Result<(), String> {
        let src_id = args.first().ok_or("usage: mirror_obj <srcId> <dstId> [x|y|z]")?;
        let dst_id = args.get(1).ok_or("missing dstId")?.clone();
        let axis = args.get(2).map(|s| s.to_lowercase()).unwrap_or_else(|| "x".into());
        let mut obj = self.state.objects.iter().find(|o| o.id == *src_id).cloned().ok_or("source object not found")?;
        obj.id = dst_id.clone();
        match axis.as_str() {
            "y" => { obj.pos[1] = -obj.pos[1]; obj.rot[0] = -obj.rot[0]; obj.rot[2] = -obj.rot[2]; }
            "z" => { obj.pos[2] = -obj.pos[2]; obj.rot[0] = -obj.rot[0]; obj.rot[1] = -obj.rot[1]; }
            _ => { obj.pos[0] = -obj.pos[0]; obj.rot[1] = -obj.rot[1]; obj.rot[2] = -obj.rot[2]; }
        }
        self.state.objects.retain(|o| o.id != dst_id);
        self.state.objects.push(obj);
        Ok(())
    }

    // `ring_array <srcId> <count> [r=1.5] [@cx,cy,cz]`
    pub(super) fn cmd_ring_array(&mut self, args: &[String]) -> Result<(), String> {
        let src_id = args.first().ok_or("usage: ring_array <srcId> <count> [r=1.5] [@cx,cy,cz]")?;
        let count: usize = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(6).clamp(2, 64);
        let src = self.state.objects.iter().find(|o| o.id == *src_id).cloned().ok_or("source object not found")?;
        let mut center = [0.0f32, src.pos[1], 0.0];
        let mut radius = (src.pos[0].hypot(src.pos[2])).max(1.2);
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some(rest) = tok.strip_prefix('@') { center = parse_vec3(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                if k == "r" || k == "rad" || k == "radius" { radius = v.parse::<f32>().unwrap_or(radius).max(0.05); }
            } else if let Ok(v) = tok.parse::<f32>() {
                radius = v.max(0.05);
            }
        }
        for i in 0..count {
            let ang = (i as f32 / count as f32) * std::f32::consts::TAU;
            let nid = format!("{}_r{}", src_id, i + 1);
            let mut inst: SceneObject = src.clone();
            inst.id = nid.clone();
            inst.pos = [center[0] + ang.sin() * radius, center[1], center[2] + ang.cos() * radius];
            inst.rot = [src.rot[0], src.rot[1] + ang.to_degrees(), src.rot[2]];
            self.state.objects.retain(|o| o.id != nid);
            self.state.objects.push(inst);
        }
        Ok(())
    }

    // `palette <cyber|fantasy|scifi|gold_royal|dark_souls|pastel|pixel_neon>`
    pub(super) fn cmd_palette(&mut self, args: &[String]) -> Result<(), String> {
        let theme = args.first().map(|s| s.to_lowercase()).unwrap_or_else(|| "cyber".into());
        let defs: [(&str, &str, f32, f32, f32, &str, f32, Option<&str>); 6] = match theme.as_str() {
            "fantasy" | "rpg" => [
                ("p_main", "#6d4c32", 0.78, 0.05, 0.0, "#000000", 0.0, Some("wood:#6d4c32,#422b1a,s=3,b=0.35")),
                ("p_sec", "#2d5a3c", 0.85, 0.0, 0.0, "#000000", 0.0, Some("fabric:#2d5a3c,#1d3d28,s=5,b=0.25")),
                ("p_metal", "#c4cdd6", 0.28, 0.88, 0.1, "#000000", 0.0, Some("brushed:#c4cdd6,#8a95a3,s=3,b=0.14")),
                ("p_dark", "#25211e", 0.72, 0.25, 0.0, "#000000", 0.0, None),
                ("p_acc", "#e6b43c", 0.24, 0.92, 0.2, "#000000", 0.0, None),
                ("p_glow", "#38e8ff", 0.20, 0.0, 0.0, "#38e8ff", 3.0, None),
            ],
            "gold_royal" | "royal" => [
                ("p_main", "#1d356b", 0.35, 0.25, 0.6, "#000000", 0.0, None),
                ("p_sec", "#8c1d2e", 0.55, 0.10, 0.2, "#000000", 0.0, Some("fabric:#8c1d2e,#59101c,s=6,b=0.2")),
                ("p_metal", "#f2c14e", 0.18, 0.95, 0.3, "#000000", 0.0, Some("brushed:#f2c14e,#b8861e,s=3,b=0.1")),
                ("p_dark", "#141824", 0.45, 0.50, 0.0, "#000000", 0.0, None),
                ("p_acc", "#f4f6fa", 0.22, 0.10, 0.5, "#000000", 0.0, Some("marble:#f4f6fa,#cbd5e1,s=3,b=0.1")),
                ("p_glow", "#ffd43b", 0.18, 0.0, 0.0, "#ffd43b", 2.8, None),
            ],
            "dark_souls" | "gothic" => [
                ("p_main", "#38363a", 0.68, 0.45, 0.0, "#000000", 0.0, Some("noise:#38363a,#211f24,s=4,b=0.5")),
                ("p_sec", "#5e1c24", 0.80, 0.05, 0.0, "#000000", 0.0, Some("fabric:#5e1c24,#330c12,s=5,b=0.3")),
                ("p_metal", "#7d828c", 0.36, 0.85, 0.0, "#000000", 0.0, Some("rust:#7d828c,#4a3228,s=4,b=0.3")),
                ("p_dark", "#121114", 0.74, 0.35, 0.0, "#000000", 0.0, None),
                ("p_acc", "#a8874c", 0.38, 0.82, 0.0, "#000000", 0.0, None),
                ("p_glow", "#ff5511", 0.22, 0.0, 0.0, "#ff5511", 3.4, None),
            ],
            "pastel" | "arcade" => [
                ("p_main", "#4cc0ff", 0.42, 0.05, 0.4, "#000000", 0.0, None),
                ("p_sec", "#ff7eb6", 0.45, 0.05, 0.3, "#000000", 0.0, None),
                ("p_metal", "#ffd43b", 0.25, 0.85, 0.2, "#000000", 0.0, None),
                ("p_dark", "#242848", 0.55, 0.10, 0.0, "#000000", 0.0, None),
                ("p_acc", "#55f2a8", 0.38, 0.05, 0.2, "#000000", 0.0, None),
                ("p_glow", "#fff066", 0.20, 0.0, 0.0, "#fff066", 2.4, None),
            ],
            "scifi" | "mecha" => [
                ("p_main", "#e2e8f0", 0.26, 0.20, 0.8, "#000000", 0.0, None),
                ("p_sec", "#334155", 0.42, 0.65, 0.0, "#000000", 0.0, Some("hex_armor:#334155,#1e293b,s=5,b=0.25")),
                ("p_metal", "#94a3b8", 0.22, 0.92, 0.1, "#000000", 0.0, Some("brushed:#94a3b8,#64748b,s=3,b=0.14")),
                ("p_dark", "#0f172a", 0.38, 0.55, 0.0, "#000000", 0.0, Some("carbon:#1e293b,#0f172a,s=3,b=0.14")),
                ("p_acc", "#f97316", 0.30, 0.20, 0.6, "#000000", 0.0, None),
                ("p_glow", "#00e5ff", 0.15, 0.0, 0.0, "#00e5ff", 3.2, None),
            ],
            _ => [
                // cyber / neon default
                ("p_main", "#1c2438", 0.34, 0.55, 0.3, "#000000", 0.0, Some("hex_armor:#1c2438,#0f1524,s=4,b=0.2")),
                ("p_sec", "#2b1e48", 0.40, 0.35, 0.2, "#000000", 0.0, None),
                ("p_metal", "#9eb0c8", 0.22, 0.90, 0.2, "#000000", 0.0, Some("brushed:#9eb0c8,#5c6b80,s=3,b=0.14")),
                ("p_dark", "#0b0f1a", 0.46, 0.45, 0.0, "#000000", 0.0, Some("carbon:#182032,#0b0f1a,s=3,b=0.14")),
                ("p_acc", "#ff2a85", 0.28, 0.20, 0.5, "#000000", 0.0, None),
                ("p_glow", "#22f2ff", 0.14, 0.0, 0.0, "#22f2ff", 3.4, None),
            ],
        };
        for (id, col, r, m, cc, em, ei, tex) in defs {
            let mut md = MaterialDef::default_mat(id);
            md.color = col.into();
            md.roughness = r;
            md.metallic = m;
            md.clearcoat = cc;
            md.emissive = em.into();
            md.emissive_intensity = ei;
            if let Some(tr) = tex {
                md.texture = Some(TextureRecipe::parse(tr));
            }
            self.state.materials.insert(id.into(), md);
        }
        Ok(())
    }

    // Seeded parametric asset generator: `forge <sword|gun|shield|tower|tree> [seed=42] [style=cyber|fantasy|gold_royal|dark_souls|scifi|pastel]`
    pub(super) fn cmd_forge(&mut self, args: &[String]) -> Result<(), String> {
        let kind = args.first().map(|s| s.to_lowercase()).unwrap_or_else(|| "sword".into());
        let mut seed: u32 = 42;
        let mut style = "fantasy".to_string();
        for tok in args.get(1..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "seed" | "s" => seed = v.parse().unwrap_or(42),
                    "style" | "pal" | "palette" => style = v.to_lowercase(),
                    _ => {}
                }
            } else if let Ok(v) = tok.parse::<u32>() {
                seed = v;
            }
        }
        let mut rng = seed.wrapping_mul(747796405).wrapping_add(2891336453);
        let mut next_f = |lo: f32, hi: f32| -> f32 {
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            let u = ((rng >> 8) as f32) / 16777215.0;
            lo + (hi - lo) * u
        };

        let script = match kind.as_str() {
            "gun" | "rifle" => {
                let len = next_f(1.25, 1.85);
                let brl = next_f(0.55, 0.95);
                let glow_h = next_f(0.06, 0.11);
                format!(
                    "clear; env studio; palette {style}; \
                    rbox body {len:.2},0.28,0.20,0.03,2 @0,0.65,0 m=p_main; \
                    rcyl barrel 0.05,0.055,{brl:.2},0.01,14 @0,0.70,0 r=0,0,90 m=p_metal; snap barrel to body right gap=-0.04; \
                    rbox grip 0.16,0.34,0.14,0.02,2 @-0.32,0.38,0 r=0,0,-16 m=p_dark; \
                    rbox mag 0.18,0.32,0.12,0.02,2 @0.12,0.36,0 r=0,0,10 m=p_sec; \
                    rbox scope 0.42,0.10,0.10,0.02,2 @0,0.88,0 m=p_dark; snap scope to body top gap=0.01; \
                    rbox core {cl:.2},{glow_h:.2},0.22,0.01,1 @0.10,0.66,0 m=p_glow; \
                    ground all; cam auto hero",
                    style = style, len = len, brl = brl, glow_h = glow_h, cl = len * 0.45
                )
            }
            "shield" => {
                let w = next_f(0.95, 1.35);
                let h = next_f(1.25, 1.65);
                let studs = (next_f(6.0, 12.0).round() as u32).clamp(6, 12);
                format!(
                    "clear; env studio; palette {style}; \
                    rbox plate {w:.2},{h:.2},0.12,0.05,3 @0,0.9,0 m=p_main; \
                    rbox trim {tw:.2},{th:.2},0.08,0.04,2 @0,0.9,0.03 m=p_metal; \
                    sphere boss 0.22,18,12 @0,0.9,0.10 s=1,1,0.5 m=p_acc; \
                    rbox rune 0.14,{rh:.2},0.05,0.01,1 @0,0.9,0.09 m=p_glow; \
                    rcyl stud 0.04,0.04,0.06,0.01,10 @0,0.9,0.09 r=90,0,0 m=p_metal; \
                    ring_array stud {studs} r={sr:.2} @0,0.9,0.09; del stud; \
                    ground all; cam auto hero",
                    style = style, w = w, h = h, tw = w * 0.86, th = h * 0.86, rh = h * 0.58, studs = studs, sr = w * 0.36
                )
            }
            "tower" => {
                let h = next_f(2.6, 4.2);
                let rad = next_f(0.65, 1.05);
                let pillars = (next_f(5.0, 9.0).round() as u32).clamp(5, 9);
                format!(
                    "clear; env sunset; palette {style}; \
                    rcyl base {rb:.2},{rb2:.2},0.35,0.04,20 @0,0.18,0 m=p_dark; \
                    rcyl shaft {rad:.2},{rb:.2},{h:.2},0.04,20 @0,1.5,0 m=p_main; snap shaft to base top; \
                    cone roof {rr:.2},{rh:.2},20 @0,3.5,0 m=p_sec; snap roof to shaft top gap=-0.05; \
                    sphere beacon 0.22,16,12 @0,5,0 m=p_glow; snap beacon to roof top; \
                    rcyl col 0.11,0.12,{ch:.2},0.02,12 @0,{cy:.2},0 m=p_metal; \
                    ring_array col {pillars} r={cr:.2} @0,{cy:.2},0; del col; \
                    ground all; cam auto hero",
                    style = style, rb = rad * 1.15, rb2 = rad * 1.28, rad = rad, h = h,
                    rr = rad * 1.32, rh = h * 0.42, ch = h * 0.9, cy = 0.35 + h * 0.45, pillars = pillars, cr = rad * 1.06
                )
            }
            "tree" => {
                let th = next_f(1.6, 2.5);
                let cr = next_f(0.85, 1.35);
                let ox = next_f(0.35, 0.65);
                format!(
                    "clear; env day; palette fantasy; \
                    sdf trunk \"cap:0,0,0,0,{th:.2},0,0.28,0.14|s+0.15:cap:0,{b1:.2},0,{ox:.2},{b2:.2},0.2,0.13,0.06|s+0.15:cap:0,{b1:.2},0,-{ox:.2},{b2:.2},-0.15,0.12,0.06\" 28 m=p_main; \
                    sdf canopy \"sph:0,{cy:.2},0,{cr:.2}|s+0.25:sph:{ox:.2},{cy2:.2},0.25,{cr2:.2}|s+0.25:sph:-{ox:.2},{cy2:.2},-0.2,{cr2:.2}|s+0.2:sph:0,{cy3:.2},0,{cr3:.2}\" 28 m=p_sec; \
                    ground all; cam auto hero",
                    th = th, b1 = th * 0.65, b2 = th * 1.05, ox = ox,
                    cy = th + cr * 0.55, cr = cr, cy2 = th + cr * 0.35, cr2 = cr * 0.72, cy3 = th + cr * 1.15, cr3 = cr * 0.65
                )
            }
            _ => {
                // Heroic forged Runeblade on pedestal with beveled wings (mirror_obj), diamond bevel blade & rim lighting!
                let bl = next_f(1.55, 2.05);
                let bw = next_f(0.20, 0.28);
                let gw = next_f(0.32, 0.44);
                format!(
                    "clear; env night; palette {style}; \
                    light key dir @5,8,6 c=#fff2e0 i=1.5; light rim dir @-6,5,-4 c=#38c8ff i=1.1; \
                    rcyl ped 0.62,0.72,0.16,0.03,24 @0,0.08,0 m=p_dark; \
                    pivot root @0,1.25,0 r=0,18,-28; \
                    rcyl grip 0.048,0.055,0.48,0.012,16 @0,-0.46,0 m=p_dark parent=root; \
                    torus wrap1 0.058,0.012,14,8 @0,-0.34,0 r=90,0,0 m=p_acc parent=root; \
                    torus wrap2 0.058,0.012,14,8 @0,-0.56,0 r=90,0,0 m=p_acc parent=root; \
                    ico pommel 0.095,1 @0,-0.74,0 m=p_metal parent=root; \
                    sphere pgem 0.055,14,10 @0,-0.74,0.06 m=p_glow parent=root; \
                    rbox guard_c 0.26,0.13,0.15,0.03,2 @0,-0.19,0 m=p_metal parent=root; \
                    rbox wing_l {gw:.2},0.09,0.11,0.025,2 @0.24,-0.15,0 r=0,0,22 m=p_metal parent=root; \
                    mirror_obj wing_l wing_r x; \
                    ico gem 0.075,1 @0,-0.19,0.085 s=0.9,1.2,0.5 m=p_glow parent=root; \
                    rbox blade {bw:.2},{bl:.2},0.055,0.022,2 @0,{by:.2},0 m=p_metal parent=root; mod blade taper:0.62; \
                    rbox fuller {fw:.2},{fl:.2},0.064,0.01,1 @0,{fy:.2},0 m=p_glow parent=root; \
                    cam auto hero pad=1.18",
                    style = style, gw = gw, bw = bw, bl = bl, by = -0.14 + bl * 0.5, fw = bw * 0.24, fl = bl * 0.62, fy = -0.04 + bl * 0.34
                )
            }
        };
        let rep = self.exec(&script);
        if !rep.errors.is_empty() {
            return Err(rep.errors.join(" | "));
        }
        Ok(())
    }

    // Spatial Scene Audit for AI self-correction (floating objects, out-of-frame, Roblox 20k budget, bounds)
    pub fn audit_scene(&self) -> Value {
        let built = self.build_all_meshes();
        let (eye, tgt, fov) = self.resolved_camera_at(self.state.timeline.time);
        let view = Mat4::look_at(eye, tgt, Vec3::new(0.0, 1.0, 0.0));
        let proj = Mat4::perspective(fov, 4.0 / 3.0, 0.05, 250.0);
        let vp = proj.mul(view);

        let mut total_tris = 0usize;
        let mut floating: Vec<String> = Vec::new();
        let mut out_of_view: Vec<String> = Vec::new();
        let mut unbound_animated: Vec<String> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        let mut objects_info: Vec<Value> = Vec::with_capacity(built.len());
        let has_rig_anim = !self.state.rigs.is_empty() && !self.state.clips.is_empty();
        let bound_ids: std::collections::HashSet<&str> = self.state.rigs.values()
            .flat_map(|r| r.bindings.iter().map(|s| s.as_str()))
            .collect();

        for (o, m, wm) in &built {
            let tris = m.indices.len() / 3;
            total_tris += tris;
            if m.positions.is_empty() { continue; }
            let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
            let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
            for &p in &m.positions {
                let wp = wm.transform_point(Vec3::from_arr(p));
                mn = mn.min(wp);
                mx = mx.max(wp);
            }
            let c = (mn + mx) * 0.5;
            let clip_x = vp.m[0]*c.x + vp.m[4]*c.y + vp.m[8]*c.z + vp.m[12];
            let clip_y = vp.m[1]*c.x + vp.m[5]*c.y + vp.m[9]*c.z + vp.m[13];
            let clip_w = vp.m[3]*c.x + vp.m[7]*c.y + vp.m[11]*c.z + vp.m[15];
            let in_view = clip_w > 0.05 && (clip_x / clip_w).abs() <= 1.05 && (clip_y / clip_w).abs() <= 1.05;
            if !in_view && o.kind != "plane" && o.kind != "terrain" {
                out_of_view.push(o.id.clone());
            }
            if mn.y > 0.12 && o.parent.is_none() && o.rig_attach.is_none() && !o.kind.starts_with("vfx_") && o.kind != "plane" {
                floating.push(format!("{} (min_y={})", o.id, fmt_f(mn.y)));
            }
            if has_rig_anim && mn.y > 0.12 && o.parent.is_none() && o.rig_attach.is_none() && !bound_ids.contains(o.id.as_str()) && !o.kind.starts_with("vfx_") && o.kind != "plane" && o.kind != "terrain" {
                unbound_animated.push(o.id.clone());
            }
            objects_info.push(json!({
                "id": o.id, "kind": o.kind, "tris": tris, "in_view": in_view,
                "min": [mn.x, mn.y, mn.z], "max": [mx.x, mx.y, mx.z]
            }));
        }

        if built.is_empty() { warnings.push("Scene has 0 visible meshes.".into()); }
        if !out_of_view.is_empty() {
            warnings.push(format!("Objects out of camera view: {:?} -> fix: `cam auto hero`", out_of_view));
        }
        if !floating.is_empty() {
            warnings.push(format!("Floating objects above Y=0: {:?} -> fix: `ground all` or `snap <A> to <B> top`", floating));
        }
        if !unbound_animated.is_empty() {
            warnings.push(format!("Unbound parts will detach during rig animation: {:?} -> fix: `bind <id> <rig>` or `attach <id> <rig:bone> keep`", unbound_animated));
        }
        if total_tris > 20000 {
            warnings.push(format!("Total tris {} exceeds Roblox 20k budget -> fix: `mod <id> decimate:0.5`", total_tris));
        }

        json!({
            "ok": warnings.is_empty(),
            "total_objects": built.len(),
            "total_tris": total_tris,
            "roblox_budget_ok": total_tris <= 20000,
            "out_of_view": out_of_view,
            "floating": floating,
            "unbound_animated": unbound_animated,
            "warnings": warnings,
            "objects": objects_info
        })
    }
}
