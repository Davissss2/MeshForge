// Layer-1 Universal Parametric `building` Command & Shared Arch Transform Helper

use crate::mesh::{build_building_parts_ex, BuildingParams};
use super::{MaterialDef, SceneEngine};

pub(super) fn parse_vec3_csv(v: &str, default: [f32; 3]) -> [f32; 3] {
    let ns: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect();
    match ns.len() {
        0 => default,
        1 => [ns[0], ns[0], ns[0]],
        2 => [ns[0], ns[1], default[2]],
        _ => [ns[0], ns[1], ns[2]],
    }
}

impl SceneEngine {
    /// Apply optional inline `r=`, `s=`, and `parent=` to one or more newly created arch/env objects.
    pub(super) fn apply_arch_xform(
        &mut self,
        ids: &[String],
        rot: [f32; 3],
        scale: [f32; 3],
        parent: &Option<String>,
    ) {
        let has_rot = rot[0].abs() > 1e-4 || rot[1].abs() > 1e-4 || rot[2].abs() > 1e-4;
        let has_scale = (scale[0] - 1.0).abs() > 1e-4
            || (scale[1] - 1.0).abs() > 1e-4
            || (scale[2] - 1.0).abs() > 1e-4;
        if !has_rot && !has_scale && parent.is_none() {
            return;
        }
        for id in ids {
            if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *id) {
                if has_rot {
                    o.rot = rot;
                }
                if has_scale {
                    o.scale = scale;
                }
                if let Some(ref p) = parent {
                    o.parent = Some(p.clone());
                }
            }
        }
    }

    /// Universal 1-line multi-material parametric building (Layer-1 params + Layer-2 thin presets):
    /// `building <id> [@pos] [w=6 h=2.8 d=4.4 floors=1 style=edo|timber|stone|modern|scifi|jp_konbini|jp_apartment|jp_house|jp_warehouse roof=irimoya|pagoda|curved|gable|hip|flat|dome bays=0 recess=0.16 storefront=0|1 awning=0|1 shutters=0|1 balcony=0|1 door=0|1 ac=0|1 roof_detail=0|1 eaves=0.48 veranda=1 r=0,ry,0 s=1,1,1 m_wall=.. m_roof=.. m_trim=.. m_win=.. m_plinth=.. m_accent=..]`
    pub(super) fn cmd_building(&mut self, args: &[String]) -> Result<(), String> {
        let id = args
            .first()
            .ok_or("usage: building <id> [@pos] [w=6 h=2.8 d=4.4 floors=1 style=edo|timber|stone|modern|scifi|jp_konbini|jp_apartment|jp_house|jp_warehouse roof=irimoya|pagoda|curved|gable|hip|flat|dome r=0,ry,0]")?
            .clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut bp = BuildingParams::default();
        let (mut m_wall, mut m_roof, mut m_trim, mut m_win, mut m_plinth, mut m_accent) =
            (String::new(), String::new(), String::new(), String::new(), String::new(), String::new());

        // Pass 1: apply Layer-2 style preset FIRST so every explicit user parameter overrides cleanly
        for tok in &args[1..] {
            if let Some((k, v)) = tok.split_once('=') {
                if k.eq_ignore_ascii_case("style") {
                    bp.apply_style_preset(v);
                }
            }
        }

        // Pass 2: apply explicit Layer-1 overrides
        let parse_bool = |v: &str| v != "0" && !v.eq_ignore_ascii_case("false");
        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "w" | "width" | "span" => bp.w = v.parse().unwrap_or(bp.w),
                    "h" | "height" => bp.h = v.parse().unwrap_or(bp.h),
                    "d" | "depth" => bp.d = v.parse().unwrap_or(bp.d),
                    "floors" | "tiers" | "stories" => bp.floors = v.parse().unwrap_or(bp.floors),
                    "roof" | "roof_style" => bp.roof_style = v.to_lowercase(),
                    "roof_h" => bp.roof_h = v.parse().unwrap_or(bp.roof_h),
                    "style" => {}
                    "eaves" | "overhang" => bp.eaves = v.parse().unwrap_or(bp.eaves),
                    "veranda" | "engawa" => bp.veranda = parse_bool(v),
                    "bays" => bp.bays = v.parse().unwrap_or(bp.bays),
                    "recess" | "win_recess" => bp.win_recess = v.parse().unwrap_or(bp.win_recess),
                    "storefront" | "shopfront" => bp.storefront = parse_bool(v),
                    "awning" | "canopy" => bp.awning = parse_bool(v),
                    "shutters" | "shutter" => bp.shutters = parse_bool(v),
                    "balcony" | "balconies" => bp.balcony = parse_bool(v),
                    "door" | "entrance" => bp.door = parse_bool(v),
                    "ac" | "ac_units" | "hvac" => bp.ac_units = parse_bool(v),
                    "roof_detail" => bp.roof_detail = parse_bool(v),
                    "arcade" | "soportales" | "colonnade" => bp.arcade = parse_bool(v),
                    "gallery" | "galeria" => bp.gallery = parse_bool(v),
                    "balcony_style" | "rail_style" => bp.balcony_style = v.to_lowercase(),
                    "uv_scale" | "uv_world_scale" => bp.uv_scale = v.parse().unwrap_or(bp.uv_scale),
                    "seed" => bp.seed = v.parse().unwrap_or(bp.seed),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    "m_wall" | "m" | "mat" => m_wall = v.to_string(),
                    "m_roof" => m_roof = v.to_string(),
                    "m_trim" | "m_wood" => m_trim = v.to_string(),
                    "m_win" | "m_shoji" => m_win = v.to_string(),
                    "m_plinth" => m_plinth = v.to_string(),
                    "m_accent" | "m_sign" | "m_shutter" => m_accent = v.to_string(),
                    _ => {}
                }
            }
        }

        let ensure_mat = |eng: &mut SceneEngine,
                          explicit: String,
                          suffix: &str,
                          hex: &str,
                          rough: f32,
                          metal: f32,
                          em: &str,
                          ei: f32,
                          tex: Option<&str>,
                          cav: Option<(&str, f32)>,
                          edge: Option<(&str, f32)>|
         -> String {
            if !explicit.is_empty() {
                return explicit;
            }
            let mid = format!("{}_{}", id, suffix);
            eng.state.materials.entry(mid.clone()).or_insert_with(|| {
                let mut m = MaterialDef::default_mat(&mid);
                m.color = hex.into();
                m.roughness = rough;
                m.metallic = metal;
                if ei > 0.01 {
                    m.emissive = em.into();
                    m.emissive_intensity = ei;
                }
                if let Some(t) = tex {
                    m.texture = Some(crate::textures::TextureRecipe::parse(t));
                }
                if let Some((cc, ca)) = cav {
                    m.cavity_color = Some(cc.into());
                    m.cavity_amount = ca;
                }
                if let Some((ec, ea)) = edge {
                    m.edge_color = Some(ec.into());
                    m.edge_amount = ea;
                }
                m
            });
            mid
        };

        let (w_hex, w_r, w_m, w_tex, tr_hex, tr_r, tr_m, win_hex, win_em, win_ei, win_tex, rf_hex, rf_tex, ac_hex, ac_r, ac_m, ac_tex) =
            match bp.style.as_str() {
                "jp_konbini" | "konbini" | "shop" => (
                    "#ebe7de", 0.72, 0.02, Some("brick:#f2efe8,#c2bbb0,s=6,b=0.42"),
                    "#20262e", 0.34, 0.65,
                    "#4c7ca8", "#ffe2a8", 0.55, Some("window:#8ac4f0,#192330,s=2,b=0.14"),
                    "#585e68", Some("noise:#68707a,#3f454e,s=5,b=0.35"),
                    "#148a6b", 0.36, 0.14, Some("brushed:#1ba884,#0f6e55,s=3,b=0.12"),
                ),
                "jp_apartment" | "apartment" | "mansion" | "danchi" => (
                    "#cfc6b8", 0.78, 0.02, Some("brick:#dcd4c7,#9e9587,s=6,b=0.45"),
                    "#232933", 0.36, 0.62,
                    "#467096", "#ffd694", 0.50, Some("window:#82bae8,#17202c,s=2,b=0.14"),
                    "#50565f", Some("noise:#606772,#3b4048,s=5,b=0.35"),
                    "#5f6a77", 0.56, 0.24, Some("brushed:#73808f,#4b545f,s=4,b=0.25"),
                ),
                "jp_house" | "house_jp" | "minka_modern" => (
                    "#e4dac8", 0.82, 0.0, Some("noise:#eee6d6,#bfb49e,s=6,b=0.32"),
                    "#35281f", 0.62, 0.12,
                    "#4a769c", "#ffd898", 0.48, Some("window:#84bce8,#19212c,s=2,b=0.14"),
                    "#242b38", Some("roof_tiles:#323c4e,#131720,s=7,b=0.72"),
                    "#544234", 0.58, 0.25, Some("wood:#6b5442,#3d2e23,s=5,b=0.35"),
                ),
                "jp_warehouse" | "warehouse" | "soko" | "factory" => (
                    "#b6c2cf", 0.44, 0.62, Some("corrugated:#d4dde8,#5c6978,s=4,b=0.68"),
                    "#2e3640", 0.38, 0.74,
                    "#507aa0", "#ffe0a6", 0.38, Some("window:#84b8e2,#1b242e,s=2,b=0.14"),
                    "#566270", Some("corrugated:#707e8f,#3c4654,s=4,b=0.62"),
                    "#7a90a6", 0.36, 0.68, Some("corrugated:#95abc2,#55687a,s=4,b=0.58"),
                ),
                "scifi" => (
                    "#cfd7e0", 0.28, 0.80, Some("brushed:#dbe2ea,#9ca8b5,s=4,b=0.16"),
                    "#2b3442", 0.36, 0.72,
                    "#1d4b6b", "#22e8ff", 0.85, Some("window:#48b8e8,#122436,s=2,b=0.12"),
                    "#364454", Some("brushed:#425266,#222b36,s=4,b=0.18"),
                    "#46586e", 0.38, 0.65, None,
                ),
                "modern" => (
                    "#d8dce2", 0.72, 0.05, Some("noise:#e2e6ec,#c0c6cf,s=5,b=0.18"),
                    "#3b424d", 0.45, 0.45,
                    "#4a78a4", "#ffe4b5", 0.26, Some("window:#82b6e4,#2a2219,s=2,b=0.14"),
                    "#484f59", Some("noise:#525963,#383e47,s=5,b=0.20"),
                    "#626d7a", 0.52, 0.30, None,
                ),
                "stone" => (
                    "#92969c", 0.88, 0.0, Some("ashlar_stone:#9ca0a6,#62666e,s=4,b=0.45"),
                    "#4e535c", 0.86, 0.0,
                    "#ffdba0", "#ffae42", 0.45, Some("lattice_screen:#ffe6b8,#33271e,s=3,b=0.25"),
                    "#373e4a", Some("roof_tiles:#404856,#222730,s=5,b=0.50"),
                    "#5c4635", 0.82, 0.0, None,
                ),
                "coastal_eu" | "harbor" | "port" | "galician" => (
                    "#e8dfce", 0.80, 0.0, Some("noise:#f0e8d8,#cfc4b0,s=6,b=0.28"),
                    "#f3f5f8", 0.42, 0.04,
                    "#3b6588", "#ffdfaa", 0.38, Some("window:#86bce6,#182432,s=2,b=0.14"),
                    "#313946", Some("roof_tiles:#3e4858,#1d222c,s=7,b=0.68"),
                    "#252a32", 0.34, 0.82, Some("brushed:#363e4a,#191d24,s=4,b=0.22"),
                ),
                "mediterranean" => (
                    "#efe2cc", 0.82, 0.0, Some("noise:#f6ebd8,#d4c4a8,s=6,b=0.26"),
                    "#f6f3ee", 0.48, 0.02,
                    "#3f6f92", "#ffe2b2", 0.36, Some("window:#88bee6,#1a2634,s=2,b=0.14"),
                    "#9c4b32", Some("roof_tiles:#b4583c,#6e311f,s=7,b=0.66"),
                    "#262b33", 0.36, 0.80, Some("brushed:#38404c,#1b1f26,s=4,b=0.22"),
                ),
                "timber" => (
                    "#e4dac6", 0.86, 0.0, Some("noise:#ebe2cf,#cfc3ab,s=5,b=0.20"),
                    "#593822", 0.82, 0.0,
                    "#ffe4ad", "#ffba5a", 0.40, Some("lattice_screen:#ffefc7,#4a2e1b,s=4,b=0.25"),
                    "#6e3a28", Some("roof_tiles:#7a412e,#482317,s=5,b=0.50"),
                    "#523420", 0.80, 0.0, None,
                ),
                _ => ( // "edo" default
                    "#edeae2", 0.86, 0.0, Some("noise:#f1eee6,#dcd6c9,s=6,b=0.16"),
                    "#4b3120", 0.82, 0.0,
                    "#ebe3d0", "#ffbe66", 0.35, Some("lattice_screen:#f4edd9,#462e1d,s=4,b=0.28"),
                    "#2a313d", Some("roof_tiles:#343d4c,#1a2029,s=6,b=0.52"),
                    "#5b3a24", 0.80, 0.0, None,
                ),
            };

        let is_industrial = matches!(bp.style.as_str(), "jp_warehouse" | "warehouse" | "soko" | "factory");
        let mat_plinth = ensure_mat(
            self, m_plinth, "plinth",
            if is_industrial { "#7c828c" } else { "#6f747d" }, 0.88, 0.0, "", 0.0,
            Some(if is_industrial { "noise:#8e959f,#626973,s=4,b=0.22" } else { "ashlar_stone:#7a808a,#4b5058,s=5,b=0.42" }),
            Some(("#2d3138", 0.45)), Some(("#9fa6b0", 0.22)),
        );
        let mat_wall = ensure_mat(
            self, m_wall, "wall", w_hex, w_r, w_m, "", 0.0, w_tex,
            Some(if is_industrial { ("#2c3540", 0.30) } else { ("#3c3a36", 0.32) }),
            Some(if is_industrial { ("#e6eef6", 0.22) } else { ("#f2efe9", 0.18) }),
        );
        let mat_trim = ensure_mat(
            self, m_trim, "trim", tr_hex, tr_r, tr_m, "", 0.0, None,
            Some(("#1c1f24", 0.35)), Some(("#9ea8b5", 0.24)),
        );
        let mat_win = ensure_mat(
            self, m_win, "win", win_hex, 0.06, 0.22, win_em, win_ei, win_tex,
            None, None,
        );
        if let Some(wm) = self.state.materials.get_mut(&mat_win) {
            if wm.clearcoat < 0.01 { wm.clearcoat = 0.95; }
            if wm.em_mask.is_none() && win_tex.map(|t| t.starts_with("window:")).unwrap_or(false) {
                wm.em_mask = Some("window".into());
                if let Some(ref mut rec) = wm.texture {
                    rec.seed = bp.seed as i32;
                }
            }
        }
        let mat_roof = ensure_mat(
            self, m_roof, "roof", rf_hex, 0.64, 0.05, "", 0.0, rf_tex,
            Some(("#10141a", 0.32)), None,
        );
        let mat_accent = ensure_mat(
            self, m_accent, "accent", ac_hex, ac_r, ac_m, "", 0.0, ac_tex,
            Some(("#222830", 0.32)), Some(("#d5dde6", 0.22)),
        );

        let (pl_m, wa_m, tr_m_mesh, wi_m, rf_m, ac_m_mesh) = build_building_parts_ex(&bp);
        let mut spawned: Vec<String> = Vec::with_capacity(6);
        for (suffix, mesh, mid, is_col) in [
            ("plinth", pl_m, mat_plinth, false),
            ("wall", wa_m, mat_wall, true),
            ("trim", tr_m_mesh, mat_trim, false),
            ("win", wi_m, mat_win, false),
            ("roof", rf_m, mat_roof, false),
            ("accent", ac_m_mesh, mat_accent, false),
        ] {
            if !mesh.positions.is_empty() {
                let oid = format!("{}_{}", id, suffix);
                self.upsert_custom_mesh(oid.clone(), mesh, pos, mid);
                if is_col {
                    if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == oid) {
                        o.collider = Some("box".into());
                    }
                }
                spawned.push(oid);
            }
        }
        self.apply_arch_xform(&spawned, rot, scale, &parent);
        Ok(())
    }
}
