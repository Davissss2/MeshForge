// Layer-1 Universal Parametric `building` Command & Shared Arch Transform Helper

use crate::mesh::{build_building_parts, BuildingParams};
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

    /// Universal 1-line multi-material parametric building:
    /// `building <id> [@pos] [w=6 h=2.8 d=4.4 floors=1 style=edo|timber|stone|modern|scifi roof=irimoya|pagoda|curved|gable|hip|flat|dome eaves=0.48 veranda=1 r=0,ry,0 s=1,1,1 m_wall=.. m_roof=.. m_trim=.. m_win=.. m_plinth=..]`
    pub(super) fn cmd_building(&mut self, args: &[String]) -> Result<(), String> {
        let id = args
            .first()
            .ok_or("usage: building <id> [@pos] [w=6 h=2.8 d=4.4 floors=1 style=edo|timber|stone|modern|scifi roof=irimoya|pagoda|curved|gable|hip|flat|dome r=0,ry,0]")?
            .clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut bp = BuildingParams::default();
        let (mut m_wall, mut m_roof, mut m_trim, mut m_win, mut m_plinth) =
            (String::new(), String::new(), String::new(), String::new(), String::new());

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
                    "style" => bp.style = v.to_lowercase(),
                    "eaves" | "overhang" => bp.eaves = v.parse().unwrap_or(bp.eaves),
                    "veranda" | "engawa" => bp.veranda = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    "m_wall" | "m" | "mat" => m_wall = v.to_string(),
                    "m_roof" => m_roof = v.to_string(),
                    "m_trim" | "m_wood" => m_trim = v.to_string(),
                    "m_win" | "m_shoji" => m_win = v.to_string(),
                    "m_plinth" => m_plinth = v.to_string(),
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
                          tex: Option<&str>|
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
                m
            });
            mid
        };

        let (w_hex, w_r, w_m, w_tex, tr_hex, tr_r, tr_m, win_hex, win_em, win_ei, win_tex, rf_hex, rf_tex) =
            match bp.style.as_str() {
                "scifi" => (
                    "#cfd7e0", 0.28, 0.80, Some("brushed:#dbe2ea,#9ca8b5,s=4,b=0.16"),
                    "#2b3442", 0.36, 0.72,
                    "#1d4b6b", "#22e8ff", 0.85, None,
                    "#364454", Some("brushed:#425266,#222b36,s=4,b=0.18"),
                ),
                "modern" => (
                    "#d8dce2", 0.72, 0.05, Some("noise:#e2e6ec,#c0c6cf,s=5,b=0.12"),
                    "#3b424d", 0.45, 0.45,
                    "#284664", "#ffe4b5", 0.25, None,
                    "#484f59", Some("noise:#525963,#383e47,s=5,b=0.15"),
                ),
                "stone" => (
                    "#92969c", 0.88, 0.0, Some("ashlar_stone:#9ca0a6,#62666e,s=4,b=0.45"),
                    "#4e535c", 0.86, 0.0,
                    "#ffdba0", "#ffae42", 0.45, Some("lattice_screen:#ffe6b8,#33271e,s=3,b=0.25"),
                    "#373e4a", Some("roof_tiles:#404856,#222730,s=5,b=0.50"),
                ),
                "timber" => (
                    "#e4dac6", 0.86, 0.0, Some("noise:#ebe2cf,#cfc3ab,s=5,b=0.18"),
                    "#593822", 0.82, 0.0,
                    "#ffe4ad", "#ffba5a", 0.40, Some("lattice_screen:#ffefc7,#4a2e1b,s=4,b=0.25"),
                    "#6e3a28", Some("roof_tiles:#7a412e,#482317,s=5,b=0.50"),
                ),
                _ => ( // "edo" default
                    "#edeae2", 0.86, 0.0, Some("noise:#f1eee6,#dcd6c9,s=6,b=0.14"),
                    "#4b3120", 0.82, 0.0,
                    "#ebe3d0", "#ffbe66", 0.35, Some("lattice_screen:#f4edd9,#462e1d,s=4,b=0.28"),
                    "#2a313d", Some("roof_tiles:#343d4c,#1a2029,s=6,b=0.52"),
                ),
            };

        let mat_plinth = ensure_mat(
            self, m_plinth, "plinth", "#6f747d", 0.88, 0.0, "", 0.0,
            Some("ashlar_stone:#7a808a,#4b5058,s=5,b=0.42"),
        );
        let mat_wall = ensure_mat(self, m_wall, "wall", w_hex, w_r, w_m, "", 0.0, w_tex);
        let mat_trim = ensure_mat(self, m_trim, "trim", tr_hex, tr_r, tr_m, "", 0.0, None);
        let mat_win = ensure_mat(self, m_win, "win", win_hex, 0.65, 0.05, win_em, win_ei, win_tex);
        let mat_roof = ensure_mat(self, m_roof, "roof", rf_hex, 0.68, 0.04, "", 0.0, rf_tex);

        let (pl_m, wa_m, tr_m_mesh, wi_m, rf_m) = build_building_parts(&bp);
        let mut spawned: Vec<String> = Vec::with_capacity(5);
        for (suffix, mesh, mid, is_col) in [
            ("plinth", pl_m, mat_plinth, false),
            ("wall", wa_m, mat_wall, true),
            ("trim", tr_m_mesh, mat_trim, false),
            ("win", wi_m, mat_win, false),
            ("roof", rf_m, mat_roof, false),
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
