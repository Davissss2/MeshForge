// Layer-1 Universal Parametric Architecture, Organic Terrain/Cliff & Vegetation Scene Commands
// Exposes: roof, wall_kit, bridge, cliff, rock, bush, grass_patch, bamboo_cluster, vines, lilypad

use crate::math::Vec3;
use crate::mesh::{
    build_bamboo_cluster_mesh, build_bridge_parts, build_bush_mesh, build_cliff_mesh_styled,
    build_craft_roof_parts, build_grass_patch_mesh, build_lilypad_mesh, build_rock_mesh_ex,
    build_roof_mesh, build_stairs_mesh_ex, build_vines_mesh, build_wall_kit_parts, CraftRoofParams,
    RoofParams,
};
use super::cmds_building::parse_vec3_csv;
use super::{MaterialDef, SceneEngine};

impl SceneEngine {
    /// Universal parametric roof: `roof <id> [@pos] [style=curved|irimoya|mokoshi|karahafu|pagoda|gable|hip|dome span=6 depth=4.5 h=2.0 curve=0.35 eaves=0.45 tiles=14 ridge=0.22 detail=0|1 corner_lift=0.45 gable_h=0.54 cutout=w,d rafters=1 finials=1 r=0,ry,0 s=.. parent=.. m=mat m_trim=.. m_wall=.. m_gold=..]`
    pub(super) fn cmd_roof(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: roof <id> [@pos] [style=curved|irimoya|mokoshi|karahafu|pagoda|gable|hip|dome span=6 depth=4.5 h=2.0 curve=0.35 eaves=0.45 tiles=14 ridge=0.22 detail=0|1 r=0,ry,0 m=mat]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut rp = RoofParams::default();
        let mut detail = false;
        let mut corner_lift = 0.45f32;
        let mut gable_h = 0.54f32;
        let mut cutout = (3.4f32, 2.6f32);
        let mut notch_w = 0.0f32;
        let mut rafters = true;
        let mut finials = true;
        let mut bells = true;
        let mut gold_caps = true;
        let (mut mat, mut m_trim, mut m_wall, mut m_gold) = (String::new(), String::new(), String::new(), String::new());
        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "style" | "type" => rp.style = v.to_string(),
                    "span" | "w" | "width" => rp.span = v.parse().unwrap_or(rp.span),
                    "depth" | "d" => rp.depth = v.parse().unwrap_or(rp.depth),
                    "h" | "height" => rp.height = v.parse().unwrap_or(rp.height),
                    "curve" | "droop" => rp.curve = v.parse().unwrap_or(rp.curve),
                    "eaves" | "overhang" => rp.eaves = v.parse().unwrap_or(rp.eaves),
                    "tiles" | "ribs" => rp.tiles = v.parse().unwrap_or(rp.tiles),
                    "ridge" => rp.ridge = v.parse().unwrap_or(rp.ridge),
                    "detail" | "kawara" | "craft" => detail = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "corner_lift" | "lift" => corner_lift = v.parse().unwrap_or(corner_lift),
                    "gable_h" | "gable" => gable_h = v.parse().unwrap_or(gable_h),
                    "cutout" | "inner" => {
                        if let Some((cw, cd)) = v.split_once(',') {
                            cutout.0 = cw.trim().parse().unwrap_or(cutout.0);
                            cutout.1 = cd.trim().parse().unwrap_or(cutout.1);
                        }
                    }
                    "notch" | "notch_w" | "porch_cut" => notch_w = v.parse().unwrap_or(notch_w),
                    "rafters" => rafters = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "finials" => finials = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "bells" => bells = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "gold_caps" | "caps" => gold_caps = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    "m" | "mat" | "m_tiles" => mat = v.to_string(),
                    "m_trim" | "m_rafter" => m_trim = v.to_string(),
                    "m_wall" | "m_gable" => m_wall = v.to_string(),
                    "m_gold" | "m_accent" => m_gold = v.to_string(),
                    _ => {}
                }
            }
        }
        let mat_id = if !mat.is_empty() {
            mat
        } else {
            let mid = format!("{}_tiles", id);
            self.state.materials.entry(mid.clone()).or_insert_with(|| {
                let mut m = MaterialDef::default_mat(&mid);
                m.color = "#353c48".into();
                m.roughness = 0.72;
                m.metallic = 0.0;
                m.texture = Some(crate::textures::TextureRecipe::parse("roof_tiles:#38404d,#1d222b,s=5,b=0.55"));
                m
            });
            mid
        };
        let st_low = rp.style.to_lowercase();
        let use_craft = detail || matches!(st_low.as_str(), "mokoshi" | "karahafu" | "irimoya_craft");
        if use_craft {
            let cp = CraftRoofParams {
                style: rp.style.clone(),
                span: rp.span,
                depth: rp.depth,
                height: rp.height,
                curve: rp.curve,
                eaves: rp.eaves,
                corner_lift,
                tiles: rp.tiles,
                ridge: rp.ridge,
                gable_h,
                cutout_w: cutout.0,
                cutout_d: cutout.1,
                notch_w,
                rafters,
                finials,
                bells,
                gold_caps,
            };
            let (mt, mtr, mw, mg) = build_craft_roof_parts(&cp);
            let trim_mat = if !m_trim.is_empty() { m_trim } else { mat_id.clone() };
            let wall_mat = if !m_wall.is_empty() { m_wall } else { trim_mat.clone() };
            let gold_mat = if !m_gold.is_empty() { m_gold } else { trim_mat.clone() };
            let mut spawned = Vec::with_capacity(4);
            self.upsert_custom_mesh(id.clone(), mt, pos, mat_id);
            spawned.push(id.clone());
            if !mtr.positions.is_empty() {
                let tid = format!("{}_trim", id);
                self.upsert_custom_mesh(tid.clone(), mtr, pos, trim_mat);
                spawned.push(tid);
            }
            if !mw.positions.is_empty() {
                let wid = format!("{}_gable", id);
                self.upsert_custom_mesh(wid.clone(), mw, pos, wall_mat);
                spawned.push(wid);
            }
            if !mg.positions.is_empty() {
                let gid = format!("{}_gold", id);
                self.upsert_custom_mesh(gid.clone(), mg, pos, gold_mat);
                spawned.push(gid);
            }
            self.apply_arch_xform(&spawned, rot, scale, &parent);
            return Ok(());
        }
        let mesh = build_roof_mesh(&rp);
        self.upsert_custom_mesh(id.clone(), mesh, pos, mat_id);
        self.apply_arch_xform(&[id], rot, scale, &parent);
        Ok(())
    }

    /// Universal parametric stairs with optional handrails: `stairs_kit <id> [@pos] [w=2.4 h=1.8 d=3.2 steps=10 rail=1 style=stone|wood|temple r=0,ry,0 s=.. m=mat]`
    pub(super) fn cmd_stairs_kit(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: stairs_kit <id> [@pos] [w=2.4 h=1.8 d=3.2 steps=10 rail=1 r=0,ry,0 m=mat]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let (mut w, mut h, mut d) = (2.4f32, 1.8f32, 3.2f32);
        let mut steps = 10u32;
        let mut rail = false;
        let mut cheek = false;
        let mut style = "stone".to_string();
        let mut mat = String::new();
        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "w" | "width" => w = v.parse().unwrap_or(w),
                    "h" | "height" => h = v.parse().unwrap_or(h),
                    "d" | "depth" => d = v.parse().unwrap_or(d),
                    "steps" | "n" => steps = v.parse().unwrap_or(steps),
                    "rail" | "rails" => rail = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "cheek" | "cheeks" | "parapet" => cheek = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "style" => style = v.to_lowercase(),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    "m" | "mat" => mat = v.to_string(),
                    _ => {}
                }
            }
        }
        let mat_id = if !mat.is_empty() {
            mat
        } else {
            let mid = format!("{}_mat", id);
            self.state.materials.entry(mid.clone()).or_insert_with(|| {
                let mut m = MaterialDef::default_mat(&mid);
                m.metallic = 0.0;
                if style == "wood" || style == "temple" {
                    m.color = "#6b442a".into();
                    m.roughness = 0.82;
                    m.texture = Some(crate::textures::TextureRecipe::parse("wood:#73492c,#4a2c19,s=3,b=0.35"));
                } else {
                    m.color = "#7f858d".into();
                    m.roughness = 0.88;
                    m.texture = Some(crate::textures::TextureRecipe::parse("ashlar_stone:#8c9199,#585d66,s=4,b=0.45"));
                }
                m
            });
            mid
        };
        let mesh = build_stairs_mesh_ex(w, h, d, steps, rail, cheek);
        self.upsert_custom_mesh(id.clone(), mesh, pos, mat_id);
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == id) {
            o.collider = Some("ramp".into());
        }
        self.apply_arch_xform(&[id], rot, scale, &parent);
        Ok(())
    }

    /// Universal modular wall kit with separate material parts (plinth, wall, pillars, coping).
    /// `wall_kit <id> [@pos] [len=8 h=3.2 thick=0.45 pillars=3 coping=0.28 style=plaster|castle|brick|shoji r=0,ry,0 s=.. m_wall=.. m_plinth=.. m_pillar=.. m_coping=..]`
    pub(super) fn cmd_wall_kit(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: wall_kit <id> [@pos] [len=8 h=3.2 thick=0.45 pillars=3 coping=0.28 style=plaster|castle|brick|shoji r=0,ry,0]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let (mut len, mut h, mut thick) = (8.0f32, 3.2f32, 0.45f32);
        let mut pillars = 3u32;
        let mut coping = 0.28f32;
        let mut style = "plaster".to_string();
        let (mut mw, mut mpl, mut mpi, mut mco) = (String::new(), String::new(), String::new(), String::new());
        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "len" | "l" | "w" => len = v.parse().unwrap_or(len),
                    "h" | "height" => h = v.parse().unwrap_or(h),
                    "thick" | "t" | "d" => thick = v.parse().unwrap_or(thick),
                    "pillars" | "posts" => pillars = v.parse().unwrap_or(pillars),
                    "coping" | "cap" => coping = v.parse().unwrap_or(coping),
                    "style" => style = v.to_lowercase(),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    "m_wall" | "m" | "mat" => mw = v.to_string(),
                    "m_plinth" => mpl = v.to_string(),
                    "m_pillar" => mpi = v.to_string(),
                    "m_coping" => mco = v.to_string(),
                    _ => {}
                }
            }
        }
        let ensure_mat = |eng: &mut SceneEngine, explicit: String, suffix: &str, hex: &str, rough: f32, tex: Option<&str>| -> String {
            if !explicit.is_empty() { return explicit; }
            let mid = format!("{}_{}", id, suffix);
            eng.state.materials.entry(mid.clone()).or_insert_with(|| {
                let mut m = MaterialDef::default_mat(&mid);
                m.color = hex.into();
                m.roughness = rough;
                m.metallic = 0.0;
                if let Some(t) = tex { m.texture = Some(crate::textures::TextureRecipe::parse(t)); }
                m
            });
            mid
        };
        let (w_hex, w_tex) = match style.as_str() {
            "brick" => ("#8e4a38", Some("brick:#99503d,#5c2e22,s=5,b=0.45")),
            "castle" => ("#7c828a", Some("ashlar_stone:#868c94,#50555e,s=4,b=0.50")),
            "shoji" => ("#f2eadc", Some("lattice_screen:#f6f0e2,#4d3320,s=4,b=0.30")),
            _ => ("#e8e2d5", Some("noise:#ede8dc,#d6cfc0,s=5,b=0.18")), // plaster / courtyard wall
        };
        let wall_mat = ensure_mat(self, mw, "wall", w_hex, 0.86, w_tex);
        let plinth_mat = ensure_mat(self, mpl, "plinth", "#6e737b", 0.88, Some("ashlar_stone:#797e86,#484c54,s=4,b=0.45"));
        let pillar_mat = ensure_mat(self, mpi, "pillar", "#4a3322", 0.80, Some("wood:#543a26,#332215,s=3,b=0.35"));
        let coping_mat = ensure_mat(self, mco, "coping", "#343b46", 0.72, Some("roof_tiles:#3c434f,#1f242c,s=5,b=0.50"));

        let (m_wall, m_plinth, m_pillars, m_coping) = build_wall_kit_parts(len, h, thick, pillars, coping);
        let mut spawned = Vec::with_capacity(4);
        let wall_id = format!("{}_wall", id);
        self.upsert_custom_mesh(wall_id.clone(), m_wall, pos, wall_mat);
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == wall_id) { o.collider = Some("box".into()); }
        spawned.push(wall_id);
        let plinth_id = format!("{}_plinth", id);
        self.upsert_custom_mesh(plinth_id.clone(), m_plinth, pos, plinth_mat);
        spawned.push(plinth_id);
        let pil_id = format!("{}_pillars", id);
        self.upsert_custom_mesh(pil_id.clone(), m_pillars, pos, pillar_mat);
        spawned.push(pil_id);
        if !m_coping.positions.is_empty() {
            let cop_id = format!("{}_coping", id);
            self.upsert_custom_mesh(cop_id.clone(), m_coping, pos, coping_mat);
            spawned.push(cop_id);
        }
        self.apply_arch_xform(&spawned, rot, scale, &parent);
        Ok(())
    }

    /// Universal parametric bridge: `bridge <id> [@pos] [span=8 w=2.6 arch=1.2 rails=1 posts=6 style=arched|stone|wood|rope r=0,ry,0 s=.. m_deck=.. m_rail=..]`
    pub(super) fn cmd_bridge(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: bridge <id> [@pos] [span=8 w=2.6 arch=1.2 rails=1 posts=6 style=arched|stone|wood r=0,ry,0]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let (mut span, mut w, mut arch) = (8.0f32, 2.6f32, 1.2f32);
        let mut rails = true;
        let mut posts = 6u32;
        let mut style = "arched".to_string();
        let (mut m_deck, mut m_rail) = (String::new(), String::new());
        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "span" | "len" | "l" => span = v.parse().unwrap_or(span),
                    "w" | "width" => w = v.parse().unwrap_or(w),
                    "arch" | "h" => arch = v.parse().unwrap_or(arch),
                    "rails" | "rail" => rails = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "posts" => posts = v.parse().unwrap_or(posts),
                    "style" => style = v.to_lowercase(),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    "m_deck" | "m" | "mat" => m_deck = v.to_string(),
                    "m_rail" | "m_post" => m_rail = v.to_string(),
                    _ => {}
                }
            }
        }
        let deck_mat = if !m_deck.is_empty() {
            m_deck
        } else {
            let mid = format!("{}_deck", id);
            self.state.materials.entry(mid.clone()).or_insert_with(|| {
                let mut m = MaterialDef::default_mat(&mid);
                m.metallic = 0.0;
                if style == "stone" {
                    m.color = "#80868e".into();
                    m.roughness = 0.88;
                    m.texture = Some(crate::textures::TextureRecipe::parse("ashlar_stone:#8c9199,#585d66,s=4,b=0.45"));
                } else {
                    m.color = "#6e4427".into();
                    m.roughness = 0.82;
                    m.texture = Some(crate::textures::TextureRecipe::parse("wood:#784a2a,#4a2c17,s=4,b=0.38"));
                }
                m
            });
            mid
        };
        let rail_mat = if !m_rail.is_empty() {
            m_rail
        } else {
            let mid = format!("{}_rail", id);
            self.state.materials.entry(mid.clone()).or_insert_with(|| {
                let mut m = MaterialDef::default_mat(&mid);
                m.metallic = 0.0;
                m.roughness = 0.62;
                m.color = if style == "stone" { "#6e737b".into() } else { "#a82420".into() };
                m
            });
            mid
        };

        let (dm, rm, pm) = build_bridge_parts(span, w, arch, rails, posts);
        let mut spawned = Vec::with_capacity(3);
        let deck_id = format!("{}_deck", id);
        self.upsert_custom_mesh(deck_id.clone(), dm, pos, deck_mat);
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == deck_id) { o.collider = Some("box".into()); }
        spawned.push(deck_id);
        if !rm.positions.is_empty() {
            let rid = format!("{}_rails", id);
            self.upsert_custom_mesh(rid.clone(), rm, pos, rail_mat.clone());
            spawned.push(rid);
        }
        if !pm.positions.is_empty() {
            let pid = format!("{}_posts", id);
            self.upsert_custom_mesh(pid.clone(), pm, pos, rail_mat);
            spawned.push(pid);
        }
        self.apply_arch_xform(&spawned, rot, scale, &parent);
        Ok(())
    }

    /// Universal stratified/basalt/mountain cliff: `cliff <id> [@pos] [w=8 h=6 d=6 strata=6 overhang=0.25 moss=0.75 style=strata|basalt|crag|mesa|mountain seed=42 r=0,ry,0 s=.. m=mat]`
    pub(super) fn cmd_cliff(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: cliff <id> [@pos] [w=8 h=6 d=6 strata=6 overhang=0.25 moss=0.75 style=strata|basalt|crag|mesa|mountain seed=42 r=0,ry,0 m=mat]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let (mut w, mut h, mut d) = (8.0f32, 6.0f32, 6.0f32);
        let mut strata = 6u32;
        let mut overhang = 0.25f32;
        let mut moss = 0.70f32;
        let mut style = "strata".to_string();
        let mut seed = 42u64;
        let mut mat = String::new();
        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') { pos = self.resolve_pos_expr(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "w" | "width" => w = v.parse().unwrap_or(w),
                    "h" | "height" => h = v.parse().unwrap_or(h),
                    "d" | "depth" => d = v.parse().unwrap_or(d),
                    "strata" | "layers" => strata = v.parse().unwrap_or(strata),
                    "overhang" => overhang = v.parse().unwrap_or(overhang),
                    "moss" => moss = v.parse().unwrap_or(moss),
                    "style" | "type" => style = v.to_lowercase(),
                    "seed" => seed = v.parse().unwrap_or(seed),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    "m" | "mat" => mat = v.to_string(),
                    _ => {}
                }
            }
        }
        let mat_id = if !mat.is_empty() { mat } else {
            let mid = format!("{}_rock", id);
            self.state.materials.entry(mid.clone()).or_insert_with(|| {
                let mut m = MaterialDef::default_mat(&mid);
                m.color = "#686e75".into();
                m.roughness = 0.90;
                m.metallic = 0.0;
                m.triplanar = true;
                if moss > 0.01 {
                    m.top_color = Some("#245619".into());
                    m.top_amount = moss.clamp(0.0, 1.5);
                    m.top_sat = 1.30;
                }
                m.texture = Some(crate::textures::TextureRecipe::parse("stone:#757b82,#41464d,s=3,b=0.55"));
                m
            });
            mid
        };
        let mesh = build_cliff_mesh_styled(w, h, d, strata, overhang, &style, seed);
        self.upsert_custom_mesh(id.clone(), mesh, pos, mat_id);
        self.apply_arch_xform(&[id], rot, scale, &parent);
        Ok(())
    }

    /// Universal rock primitive: `rock <id> [@pos] [r=1.2 style=boulder|granite|basalt|crystal|pillar seed=42 rot=0,ry,0 s=.. m=mat]`
    pub(super) fn cmd_rock(&mut self, args: &[String]) -> Result<(), String> {
        self.cmd_rock_with_default_style(args, "boulder")
    }

    pub(super) fn cmd_mound(&mut self, args: &[String]) -> Result<(), String> {
        self.cmd_rock_with_default_style(args, "mound")
    }

    fn cmd_rock_with_default_style(&mut self, args: &[String], default_style: &str) -> Result<(), String> {
        let id = args.first().ok_or("usage: rock|mound <id> [@pos] [r=1.2 style=boulder|granite|basalt|crystal|pillar|mound skirt=0 seed=42 m=mat]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut r = if default_style == "mound" { 1.6f32 } else { 1.2f32 };
        let mut style = default_style.to_string();
        let mut skirt: Option<f32> = None;
        let mut seed = 42u64;
        let mut mat = String::new();
        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') { pos = self.resolve_pos_expr(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "r" | "rad" | "radius" => r = v.parse().unwrap_or(r),
                    "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    "style" => style = v.to_lowercase(),
                    "skirt" | "embed" | "ground_skirt" => skirt = v.parse::<f32>().ok().map(|x| x.max(0.0)),
                    "seed" => seed = v.parse().unwrap_or(seed),
                    "m" | "mat" => mat = v.to_string(),
                    _ => {}
                }
            }
        }
        let eff_skirt = skirt.unwrap_or_else(|| {
            if matches!(style.as_str(), "mound" | "berm" | "hillock") {
                (r * 0.30).max(0.25)
            } else {
                0.0
            }
        });
        let mat_id = if !mat.is_empty() { mat } else {
            let mid = format!("{}_mat", id);
            self.state.materials.entry(mid.clone()).or_insert_with(|| {
                let mut m = MaterialDef::default_mat(&mid);
                m.metallic = 0.0;
                if style == "crystal" {
                    m.color = "#4ee2ff".into();
                    m.roughness = 0.12;
                    m.transmission = 0.65;
                    m.emissive = "#38bdf8".into();
                    m.emissive_intensity = 1.4;
                } else if matches!(style.as_str(), "mound" | "berm" | "hillock") {
                    m.color = "#6b543e".into();
                    m.roughness = 0.94;
                    m.triplanar = true;
                    m.texture = Some(crate::textures::TextureRecipe::parse("stone:#7a6148,#49392a,s=4,b=0.45"));
                } else {
                    m.color = "#70767e".into();
                    m.roughness = 0.90;
                    m.triplanar = true;
                    m.texture = Some(crate::textures::TextureRecipe::parse("stone:#7c828a,#464b52,s=4,b=0.50"));
                }
                m
            });
            mid
        };
        let mesh = build_rock_mesh_ex(r, &style, eff_skirt, seed);
        self.upsert_custom_mesh(id.clone(), mesh, pos, mat_id);
        self.apply_arch_xform(&[id], rot, scale, &parent);
        Ok(())
    }

    /// Universal vegetation primitives: `bush`, `grass_patch`, `bamboo_cluster`, `vines`, `lilypad`
    pub(super) fn cmd_veg_extra(&mut self, kind: &str, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or_else(|| format!("usage: {} <id> [@pos] [params...]", kind))?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut mat = String::new();
        let mut seed = 42u64;
        let (mut w, mut h, mut d) = (1.6f32, 0.8f32, 1.6f32);
        let mut r = 0.9f32;
        let mut count = 32u32;
        let mut card_sz = 0.65f32;
        let mut bend = 0.45f32;
        let mut leaf_style = "cross3".to_string();
        let mut lotus = false;
        let mut on_target: Option<String> = None;

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') { pos = self.resolve_pos_expr(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "m" | "mat" => mat = v.to_string(),
                    "seed" => seed = v.parse().unwrap_or(seed),
                    "w" | "width" | "spread" => w = v.parse().unwrap_or(w),
                    "h" | "height" | "len" => h = v.parse().unwrap_or(h),
                    "d" | "depth" => d = v.parse().unwrap_or(d),
                    "r" | "rad" | "radius" => r = v.parse().unwrap_or(r),
                    "n" | "count" | "cards" | "blades" | "stalks" | "strands" => count = v.parse().unwrap_or(count),
                    "card_sz" | "sz" => card_sz = v.parse().unwrap_or(card_sz),
                    "bend" => bend = v.parse().unwrap_or(bend),
                    "leaf_style" | "style" => leaf_style = v.to_lowercase(),
                    "lotus" | "flower" => lotus = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "on" | "target" | "wrap" => on_target = Some(v.to_string()),
                    "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    _ => {}
                }
            }
        }

        let (mesh, def_hex, is_alpha, tex_opt) = match kind {
            "bush" => (
                build_bush_mesh(r, r * 0.72, r, count.min(96), card_sz, &leaf_style, seed),
                "#3b7a38",
                true,
                Some("leaf_card:#347232,#6ab856,leaves=13,res=512"),
            ),
            "grass_patch" | "grass" => (
                build_grass_patch_mesh(w, d, count.max(24), h.min(2.0), bend, seed),
                "#468838",
                false,
                None,
            ),
            "bamboo_cluster" | "bamboo" => (
                build_bamboo_cluster_mesh(count.clamp(1, 20), h.max(2.5), r.clamp(0.03, 0.14), w * 0.5, seed),
                "#5c913b",
                false,
                Some("bark:#689e44,#3f6926,s=3,b=0.25"),
            ),
            "vines" | "vine" => {
                let target_pts = on_target.as_deref().and_then(|tid| {
                    let obj = self.state.objects.iter().find(|o| o.id == tid)?;
                    let tm = self.get_object_mesh(obj);
                    let wm = self.rest_world_matrix(tid);
                    let nm = wm.normal_matrix();
                    let origin = Vec3::from_arr(pos);
                    let pts: Vec<(Vec3, Vec3)> = tm.positions.iter().enumerate().map(|(i, &p)| {
                        let wp = wm.transform_point(Vec3::from_arr(p)) - origin;
                        let wn = crate::math::Mat4::transform_normal_with(&nm, Vec3::from_arr(tm.normals.get(i).copied().unwrap_or([0.0, 0.0, 1.0])));
                        (wp, wn)
                    }).collect();
                    Some(pts)
                });
                (
                    build_vines_mesh(h.max(1.0), count.clamp(1, 16), w, seed, target_pts.as_deref()),
                    "#356e2d",
                    false,
                    None,
                )
            }
            _ => ( // lilypad / lotus
                build_lilypad_mesh(r.clamp(0.15, 2.5), 28.0, lotus || kind == "lotus"),
                if lotus || kind == "lotus" { "#4a8a3e" } else { "#3c7c34" },
                false,
                None,
            ),
        };

        let mat_id = if !mat.is_empty() { mat } else {
            let mid = format!("{}_mat", id);
            self.state.materials.entry(mid.clone()).or_insert_with(|| {
                let mut m = MaterialDef::default_mat(&mid);
                m.color = if is_alpha { "#ffffff".into() } else { def_hex.into() };
                m.roughness = 0.84;
                m.metallic = 0.0;
                m.sss = 0.45;
                if is_alpha {
                    m.blend = "alpha".into();
                    m.alpha_cut = [0.35, 0.05];
                }
                if let Some(t) = tex_opt {
                    m.texture = Some(crate::textures::TextureRecipe::parse(t));
                }
                m
            });
            mid
        };
        self.upsert_custom_mesh(id.clone(), mesh, pos, mat_id);
        self.apply_arch_xform(&[id], rot, scale, &parent);
        Ok(())
    }

    /// Universal 3D curved slash arc with glowing neon core + crisp cel-ink dark outline (`vfx_slash_arc <id> [@pos] [r=1.5 w=0.50 arc=200 thick=0.06 c=#00e5ff ink=#05030a ei=2.8 uv_scroll=2.0 rot=rx,ry,rz]`).
    pub(super) fn cmd_vfx_slash_arc(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: vfx_slash_arc <id> [@pos] [r=1.5 w=0.50 arc=200 thick=0.06 c=#00e5ff ink=#05030a ei=2.8]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut r = 1.5f32;
        let mut w = 0.50f32;
        let mut arc = 200.0f32;
        let mut thick = 0.06f32;
        let mut uv_scroll = 2.0f32;
        let mut color = "#00e5ff".to_string();
        let mut ink = "#05030a".to_string();
        let mut ei = 2.8f32;
        let mut parent: Option<String> = None;
        let mut life_span: Option<(f32, f32)> = None;
        let mut fade_io: (f32, f32) = (0.04, 0.12);
        let mut scale_curve: Option<Vec<f32>> = None;
        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') { pos = self.resolve_pos_expr(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "r" | "rad" => {
                        if v.contains(',') {
                            let ns: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                            if ns.len() >= 3 { rot = [ns[0], ns[1], ns[2]]; }
                        } else {
                            r = v.parse().unwrap_or(r);
                        }
                    }
                    "w" | "width" => w = v.parse().unwrap_or(w),
                    "arc" | "sweep" => arc = v.parse().unwrap_or(arc),
                    "thick" | "t" => thick = v.parse().unwrap_or(thick),
                    "uv_scroll" | "scroll" => uv_scroll = v.parse().unwrap_or(uv_scroll),
                    "c" | "color" => color = v.to_string(),
                    "ink" | "outline_c" => ink = v.to_string(),
                    "ei" | "intensity" => ei = v.parse().unwrap_or(ei),
                    "parent" => parent = Some(v.to_string()),
                    "r_deg" | "rot" => {
                        let ns: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                        if ns.len() >= 3 { rot = [ns[0], ns[1], ns[2]]; }
                    }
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
                        if vals.len() >= 2 { scale_curve = Some(vals); }
                    }
                    _ => {}
                }
            }
        }
        let mat_id = format!("{}_arc_mat", id);
        let mut mat = MaterialDef::default_mat(&mat_id);
        mat.color = color.clone();
        mat.emissive = color.clone();
        mat.emissive_intensity = ei;
        mat.blend = "alpha".into();
        mat.shade = "unlit".into();
        mat.opacity = 0.92;
        mat.outline = 0.022;
        mat.outline_color = Some(ink);
        mat.fade_u = [0.28, 0.08];
        mat.fade_v = [0.18, 0.18];
        mat.vfx_ramp = vec!["#ffffff".into(), color];
        self.state.materials.insert(mat_id.clone(), mat);
        let p_list = vec![
            format!("r={:.3}", r), format!("w={:.3}", w), format!("arc={:.1}", arc),
            format!("thick={:.3}", thick), format!("uv_scroll={:.2}", uv_scroll), "seg=32".into(),
        ];
        let mesh = crate::mesh::make_vfx_mesh_slash(&p_list, 0.0);
        self.upsert_custom_mesh(id.clone(), mesh, pos, mat_id);
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == id) {
            o.rot = rot;
            o.parent = parent;
        }
        self.apply_life_keyframes(&id, [1.0, 1.0, 1.0], life_span, fade_io, scale_curve.as_deref());
        Ok(())
    }

    /// Universal translucent motion afterimages (`vfx_afterimage <id> [target=<rig|obj>] [count=3 step=0.08 c=#38bdf8 o=0.45 ei=1.6]`).
    pub(super) fn cmd_vfx_afterimage(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: vfx_afterimage <id> [target=rig|obj] [count=3 step=0.08 c=#38bdf8 o=0.45 ei=1.6]")?.clone();
        let mut target = String::new();
        let mut count = 3usize;
        let mut step = 0.08f32;
        let mut color = "#38bdf8".to_string();
        let mut opacity = 0.45f32;
        let mut ei = 1.6f32;
        for tok in &args[1..] {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "target" | "src" | "rig" => target = v.to_string(),
                    "count" | "n" => count = v.parse::<usize>().unwrap_or(3).clamp(1, 8),
                    "step" | "dt" => step = v.parse::<f32>().unwrap_or(0.08).clamp(0.01, 0.5),
                    "c" | "color" => color = v.to_string(),
                    "o" | "opacity" => opacity = v.parse::<f32>().unwrap_or(0.45).clamp(0.05, 0.95),
                    "ei" | "intensity" => ei = v.parse::<f32>().unwrap_or(1.6).clamp(0.0, 6.0),
                    _ => {}
                }
            }
        }
        let t_now = self.state.timeline.time;
        for gi in 1..=count {
            let tg = (t_now - gi as f32 * step).max(0.0);
            let frac = 1.0 - (gi as f32 / (count as f32 + 0.5));
            let mat_id = format!("{}_ghost_{}_mat", id, gi);
            let mut mat = MaterialDef::default_mat(&mat_id);
            mat.color = color.clone();
            mat.emissive = color.clone();
            mat.emissive_intensity = ei * frac;
            mat.blend = "add".into();
            mat.shade = "unlit".into();
            mat.opacity = (opacity * frac).clamp(0.06, 0.85);
            mat.fresnel = 1.4;
            self.state.materials.insert(mat_id.clone(), mat);

            let built = self.build_all_meshes_at(tg);
            let mut merged = crate::mesh::Mesh::new();
            for (o, m, wm) in &built {
                if o.is_ref || o.id.starts_with(&id) || o.kind.starts_with("vfx_") { continue; }
                let keep = if target.is_empty() {
                    o.rig_attach.is_some()
                } else {
                    o.id == target || o.rig_attach.as_deref().map(|a| a.starts_with(&format!("{}:", target))).unwrap_or(false)
                };
                if !keep || m.positions.is_empty() { continue; }
                let base = merged.positions.len() as u32;
                let nm = wm.normal_matrix();
                for (vi, &p) in m.positions.iter().enumerate() {
                    let wp = wm.transform_point(Vec3::from_arr(p));
                    let wn = crate::math::Mat4::transform_normal_with(&nm, Vec3::from_arr(m.normals.get(vi).copied().unwrap_or([0.0, 1.0, 0.0])));
                    let uv = m.uvs.get(vi).copied().unwrap_or([0.0, 0.0]);
                    merged.push_vert(wp, wn, crate::math::Vec2::new(uv[0], uv[1]));
                }
                for &idx in &m.indices { merged.indices.push(base + idx); }
            }
            if !merged.positions.is_empty() {
                self.upsert_custom_mesh(format!("{}_{}", id, gi), merged, [0.0; 3], mat_id);
            }
        }
        Ok(())
    }

    /// Curved living-map splines (`road_spline`, `wall_spline`, `fence_spline`) with continuous arc-length UVs
    /// and optional terrain ground-projection (`on=<terrain>`).
    pub(super) fn cmd_env_spline(&mut self, kind: &str, args: &[String]) -> Result<(), String> {
        let id = args
            .first()
            .ok_or_else(|| format!("usage: {} <id> \"x0,y0,z0;x1,y1,z1;...\" [w=4 h=3 segs=32 uv_tile=4 on=<terrain> m=mat]", kind))?
            .clone();
        let mut pts_raw = String::new();
        let mut w = 4.0f32;
        let mut curb = 0.35f32;
        let mut curb_h = 0.16f32;
        let mut crown = 0.04f32;
        let mut h = if kind == "fence_spline" { 1.25 } else { 3.0 };
        let mut thick = 0.45f32;
        let mut cap = 0.10f32;
        let mut pillars = 0usize;
        let mut post_step = 2.0f32;
        let mut rails = 2usize;
        let mut post_r = 0.06f32;
        let mut rail_h = 0.08f32;
        let mut segs = 32usize;
        let mut uv_tile = 4.0f32;
        let mut mat = "default".to_string();
        let mut mat_curb: Option<String> = None;
        let mut on_surf: Option<String> = None;
        let mut pos = [0.0f32; 3];

        for tok in args.get(1..).unwrap_or(&[]) {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = super::eval::parse_vec3(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "pts" | "path" | "points" => pts_raw = v.to_string(),
                    "w" | "width" => w = v.parse().unwrap_or(w),
                    "curb" | "sidewalk" => curb = v.parse().unwrap_or(curb),
                    "curb_h" => curb_h = v.parse().unwrap_or(curb_h),
                    "crown" => crown = v.parse().unwrap_or(crown),
                    "h" | "height" => h = v.parse().unwrap_or(h),
                    "thick" | "t" => thick = v.parse().unwrap_or(thick),
                    "cap" | "coping" => cap = v.parse().unwrap_or(cap),
                    "pillars" | "posts" => pillars = v.parse().unwrap_or(pillars),
                    "post_step" | "step" => post_step = v.parse().unwrap_or(post_step),
                    "rails" => rails = v.parse().unwrap_or(rails),
                    "post_r" => post_r = v.parse().unwrap_or(post_r),
                    "rail_h" => rail_h = v.parse().unwrap_or(rail_h),
                    "segs" | "seg" => segs = v.parse().unwrap_or(segs),
                    "uv_tile" | "studs" | "tile" => uv_tile = v.parse().unwrap_or(uv_tile),
                    "m" | "mat" | "material" => mat = v.to_string(),
                    "m_curb" | "curb_mat" => mat_curb = Some(v.to_string()),
                    "on" | "ground" | "terrain" => on_surf = Some(v.to_string()),
                    _ => {}
                }
            } else if pts_raw.is_empty() && (tok.contains(';') || tok.contains('|')) {
                pts_raw = tok.clone();
            }
        }

        let mut ctrl: Vec<Vec3> = Vec::new();
        for seg in pts_raw.split([';', '|']).map(|s| s.trim()).filter(|s| !s.is_empty()) {
            let nums: Vec<f32> = seg.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if nums.len() >= 3 {
                ctrl.push(Vec3::new(nums[0], nums[1], nums[2]));
            } else if nums.len() == 2 {
                ctrl.push(Vec3::new(nums[0], 0.0, nums[1]));
            }
        }
        if ctrl.len() < 2 {
            return Err(format!("{} requires >= 2 control points (e.g. \"0,0,0;10,0,4;20,0,0\")", kind));
        }

        // Optional surface height sampler via vertical downward raycast onto `on=<terrain>`
        let surf_tris: Option<Vec<(Vec3, Vec3, Vec3)>> = on_surf.as_deref().and_then(|sid| {
            let sobj = self.state.objects.iter().find(|o| o.id == sid)?;
            let mut sm = (*self.get_object_mesh(sobj)).clone();
            sm.transform(self.world_matrix(sid));
            let mut tris = Vec::with_capacity(sm.indices.len() / 3);
            for tri in sm.indices.chunks_exact(3) {
                let (Some(&a), Some(&b), Some(&c)) = (
                    sm.positions.get(tri[0] as usize),
                    sm.positions.get(tri[1] as usize),
                    sm.positions.get(tri[2] as usize),
                ) else { continue; };
                tris.push((Vec3::from_arr(a), Vec3::from_arr(b), Vec3::from_arr(c)));
            }
            Some(tris)
        });

        let height_sampler = |x: f32, z: f32| -> f32 {
            if let Some(ref tris) = surf_tris {
                let mut best_y: Option<f32> = None;
                for &(a, b, c) in tris {
                    let v0x = c.x - a.x; let v0z = c.z - a.z;
                    let v1x = b.x - a.x; let v1z = b.z - a.z;
                    let v2x = x - a.x;   let v2z = z - a.z;
                    let dot00 = v0x * v0x + v0z * v0z;
                    let dot01 = v0x * v1x + v0z * v1z;
                    let dot02 = v0x * v2x + v0z * v2z;
                    let dot11 = v1x * v1x + v1z * v1z;
                    let dot12 = v1x * v2x + v1z * v2z;
                    let denom = dot00 * dot11 - dot01 * dot01;
                    if denom.abs() < 1e-8 { continue; }
                    let inv = 1.0 / denom;
                    let u = (dot11 * dot02 - dot01 * dot12) * inv;
                    let v = (dot00 * dot12 - dot01 * dot02) * inv;
                    if u >= -1e-4 && v >= -1e-4 && u + v <= 1.0001 {
                        let y = a.y + (c.y - a.y) * u + (b.y - a.y) * v;
                        best_y = Some(best_y.map(|by| by.max(y)).unwrap_or(y));
                    }
                }
                if let Some(y) = best_y { return y; }
            }
            0.0
        };
        let hf_opt: Option<&dyn Fn(f32, f32) -> f32> = if surf_tris.is_some() { Some(&height_sampler) } else { None };

        match kind {
            "road_spline" => {
                let (road_m, curbs_opt) = crate::mesh::build_road_spline_meshes(
                    &ctrl, w, curb, curb_h, crown, segs, uv_tile, hf_opt,
                );
                self.upsert_custom_mesh(id.clone(), road_m, pos, mat.clone());
                if let Some(cm) = curbs_opt {
                    let cmat = mat_curb.unwrap_or(mat);
                    self.upsert_custom_mesh(format!("{}_curbs", id), cm, pos, cmat);
                }
            }
            "wall_spline" => {
                let wm = crate::mesh::build_wall_spline_mesh(&ctrl, h, thick, cap, pillars, segs, uv_tile, hf_opt);
                self.upsert_custom_mesh(id, wm, pos, mat);
            }
            "fence_spline" => {
                let fm = crate::mesh::build_fence_spline_mesh(&ctrl, h, post_step, rails, post_r, rail_h, segs, uv_tile, hf_opt);
                self.upsert_custom_mesh(id, fm, pos, mat);
            }
            _ => return Err(format!("unknown spline kind '{}'", kind)),
        }
        Ok(())
    }
}
