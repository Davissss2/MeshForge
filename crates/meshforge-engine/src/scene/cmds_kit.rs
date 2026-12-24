// AAA Parametric Kitbash Parts (`kit`) & Studio Material Presets (`mat_preset`)
// Lets AI & artists drop high-craft sculpted sub-assemblies and calibrated PBR shaders in 1 line.

use super::eval::{parse_scale3, parse_vec3};
use super::SceneEngine;

impl SceneEngine {
    /// `mat_preset <id> <gold_worn|steel_damascus|obsidian|skin_sss|velvet|leather|jade|neon_glass|bark_moss|ceramic|energy_core|rust_iron>`
    pub(super) fn cmd_mat_preset(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: mat_preset <matId> <gold_worn|steel_damascus|obsidian|skin_sss|velvet|leather|jade|neon_glass|bark_moss|ceramic|energy_core|rust_iron>".into());
        }
        let id = &args[0];
        let kind = args[1].to_lowercase();
        let line = match kind.as_str() {
            "gold_worn" | "gold" => format!(
                "mat {} #e6b43c r=0.24 m=0.92 cc=0.2 cavity=#3a2408:0.65 tex=brushed:#e8b944,#9e7318,s=3,b=0.14",
                id
            ),
            "steel_damascus" | "steel" => format!(
                "mat {} #bfc9d6 r=0.26 m=0.90 cavity=#161b24:0.55 tex=brushed:#cfd9e6,#7c8796,s=4,b=0.18",
                id
            ),
            "obsidian" => format!(
                "mat {} #111019 r=0.10 m=0.22 cc=1.0 cavity=#050408:0.6 tex=voronoi:#181526,#0a0912,s=4,b=0.22",
                id
            ),
            "skin_sss" | "skin" => format!(
                "mat {} #e5ad8d r=0.58 m=0.0 sss=0.48 cavity=#7c3d2d:0.35",
                id
            ),
            "velvet" | "crimson_cloth" => format!(
                "mat {} #8b1420 r=0.88 m=0.02 cavity=#2a0408:0.55 tex=fabric:#941824,#590c14,s=6,b=0.24",
                id
            ),
            "leather" => format!(
                "mat {} #4a2d1b r=0.66 m=0.04 cavity=#1c0f08:0.60 tex=noise:#52321e,#2e1a0e,s=5,b=0.28",
                id
            ),
            "jade" => format!(
                "mat {} #229968 r=0.18 m=0.05 cc=0.75 sss=0.55 tex=marble:#2fb87e,#146142,s=3,b=0.12",
                id
            ),
            "neon_glass" | "glass" => format!(
                "mat {} #09131f r=0.05 m=0.28 cc=1.0 tr=0.62 ior=1.52 e=#18e8ff ei=0.45",
                id
            ),
            "bark_moss" | "moss_stone" => format!(
                "mat {} #4a3a2b r=0.90 m=0.0 tri=1 top=#3c7a38:0.65 cavity=#18120c:0.70 tex=bark:#544232,#2b2016,s=4,b=0.55",
                id
            ),
            "ceramic" | "porcelain" => format!(
                "mat {} #f1f4f8 r=0.14 m=0.04 cc=0.95 cavity=#9aa5b5:0.25",
                id
            ),
            "energy_core" | "plasma" => format!(
                "mat {} #48f4ff r=0.12 m=0.0 e=#2ceeff ei=3.2 bloom=1.35",
                id
            ),
            "rust_iron" | "rust" => format!(
                "mat {} #5a4840 r=0.62 m=0.72 cavity=#24150e:0.75 tex=rust:#6b5548,#3d2317,s=4,b=0.42",
                id
            ),
            _ => return Err(format!("unknown mat_preset '{}'", kind)),
        };
        self.exec_one(&line)
    }

    /// 1-line PBR weathering layer macro over Layer-1 curvature/cavity/world-up/graph masks:
    /// `mat_layer <matId> <dust|moss|snow|wear|grime|rust|scratches> [amt=0.5] [c=#hex]`
    pub(super) fn cmd_mat_layer(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: mat_layer <matId> <dust|moss|snow|wear|grime|rust|scratches> [amt=0.5] [c=#hex]".into());
        }
        let mat_id = &args[0];
        let layer = args[1].to_lowercase();
        let mut amt = 0.55f32;
        let mut col_ov: Option<String> = None;
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "amt" | "a" | "amount" | "strength" => amt = v.parse::<f32>().unwrap_or(amt).clamp(0.0, 1.0),
                    "c" | "color" => col_ov = Some(v.to_string()),
                    _ => {}
                }
            } else if tok.starts_with('#') {
                col_ov = Some(tok.clone());
            } else if let Ok(v) = tok.parse::<f32>() {
                amt = v.clamp(0.0, 1.0);
            }
        }
        let m = self
            .state
            .materials
            .entry(mat_id.clone())
            .or_insert_with(|| super::MaterialDef::default_mat(mat_id));
        match layer.as_str() {
            "moss" => {
                m.top_color = Some(col_ov.unwrap_or_else(|| "#3c7434".into()));
                m.top_amount = amt;
                m.roughness = (m.roughness + amt * 0.12).min(0.96);
            }
            "snow" | "frost" => {
                m.top_color = Some(col_ov.unwrap_or_else(|| "#eaf1f8".into()));
                m.top_amount = amt;
                m.roughness = (m.roughness * (1.0 - amt * 0.25)).max(0.28);
            }
            "dust" | "sand" => {
                m.top_color = Some(col_ov.unwrap_or_else(|| "#9d8d76".into()));
                m.top_amount = amt;
                m.roughness = (m.roughness + amt * 0.18).min(0.95);
            }
            "wear" | "edge_wear" | "chip" => {
                m.edge_color = Some(col_ov.unwrap_or_else(|| "#d8e2ee".into()));
                m.edge_amount = amt;
            }
            "grime" | "dirt" | "cavity" => {
                m.cavity_color = Some(col_ov.unwrap_or_else(|| "#1a1512".into()));
                m.cavity_amount = amt;
                m.roughness = (m.roughness + amt * 0.10).min(0.96);
            }
            "rust" => {
                let rc = col_ov.unwrap_or_else(|| "#7a3818".into());
                m.cavity_color = Some(rc.clone());
                m.cavity_amount = (amt * 0.9).clamp(0.15, 0.95);
                let base_col = m.color.clone();
                let spec = format!(
                    "graph:solid,c1={}|fbm,c1={},c2=#3d1a0b,s=5,mask=mesh_cav,lo={:.2},hi=0.85,blend=mix",
                    base_col,
                    rc,
                    (0.55 - amt * 0.35).clamp(0.12, 0.65)
                );
                m.texture = Some(crate::textures::TextureRecipe::parse(&spec));
                m.roughness = (m.roughness + amt * 0.22).min(0.92);
            }
            "scratches" | "scratch" => {
                let sc = col_ov.unwrap_or_else(|| "#dbe4ef".into());
                m.edge_color = Some(sc.clone());
                m.edge_amount = (amt * 0.85).clamp(0.15, 0.95);
                let base_col = m.color.clone();
                let spec = format!(
                    "graph:solid,c1={}|ridged,c1={},c2={},s=9,mask=mesh_curv,lo={:.2},hi=0.88,blend=mix",
                    base_col,
                    base_col,
                    sc,
                    (0.58 - amt * 0.32).clamp(0.15, 0.68)
                );
                m.texture = Some(crate::textures::TextureRecipe::parse(&spec));
            }
            _ => return Err(format!("unknown mat_layer '{}' (use dust|moss|snow|wear|grime|rust|scratches)", layer)),
        }
        Ok(())
    }

    /// `kit <id> <pauldron|helm|blade|shield|wheel|thruster|crystal|rock|pillar|panel|wing> [@x,y,z] [r=rx,ry,rz] [s=sx,sy,sz] [m=mat] [acc=mat] [parent=p]`
    pub(super) fn cmd_kit(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: kit <id> <pauldron|helm|blade|shield|wheel|thruster|crystal|rock|pillar|panel|wing> [@pos] [r=..] [s=..] [m=mat] [acc=mat] [parent=p]".into());
        }
        let id = &args[0];
        let kind = args[1].to_lowercase();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scl = [1.0f32; 3];
        let mut mat = "default".to_string();
        let mut acc = "default".to_string();
        let mut glow = "default".to_string();
        let mut parent_arg = String::new();

        for tok in &args[2..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "r" | "rot" => rot = parse_vec3(v),
                    "s" | "scale" => scl = parse_scale3(v),
                    "m" | "mat" => mat = v.to_string(),
                    "acc" | "trim" => acc = v.to_string(),
                    "glow" | "em" => glow = v.to_string(),
                    "parent" | "p" => parent_arg = format!(" parent={}", v),
                    _ => {}
                }
            }
        }
        if acc == "default" { acc = mat.clone(); }
        if glow == "default" { glow = acc.clone(); }

        let p_str = format!("{:.3},{:.3},{:.3}", pos[0], pos[1], pos[2]);
        let r_str = format!("{:.2},{:.2},{:.2}", rot[0], rot[1], rot[2]);
        let s_str = format!("{:.3},{:.3},{:.3}", scl[0], scl[1], scl[2]);
        let root_cmd = format!("pivot {} @{} r={} s={}{}", id, p_str, r_str, s_str, parent_arg);

        let body: Vec<String> = match kind.as_str() {
            "pauldron" | "shoulder" => vec![
                format!("sdf {id}_plate \"ell:0,0.06,0,0.28,0.22,0.26|s-0.04:sph:0,-0.12,0,0.25\" 36 @0,0,0 m={mat} parent={id}"),
                format!("mod {id}_plate wear:0.5,#eef4ff,#141620"),
                format!("sweep {id}_rim \"-0.24,-0.02,0.12,0.85|0,0.24,0.16,1.0|0.24,-0.02,0.12,0.85\" profile=bevel w=0.055 h=0.045 @0,0,0 m={acc} parent={id}"),
                format!("cone {id}_stud 0.032,0.08,8 @0,0.27,0 m={acc} parent={id}"),
            ],
            "helm" | "helmet" => vec![
                format!("sdf {id}_dome \"sym=x|ell:0,0.04,0,0.24,0.27,0.26|s+0.04:box:0,-0.10,0.10,0.18,0.12,0.16,0.04|s-0.02:box:0,0.02,0.24,0.15,0.035,0.08,0.01\" 42 @0,0,0 m={mat} parent={id}"),
                format!("mod {id}_dome wear:0.45,#eef4ff,#12141c"),
                format!("sweep {id}_crest \"0,0.26,0.16,0.7|0,0.34,0,1.0|0,0.24,-0.24,0.75\" profile=blade w=0.055 h=0.11 @0,0,0 m={acc} parent={id}"),
                format!("rbox {id}_visor 0.25,0.055,0.05,0.012,2 @0,0.02,0.22 m={glow} parent={id}"),
            ],
            "blade" | "sword" => vec![
                format!("sweep {id}_blade \"0,0,0,1.0|0,0.55,0,0.92|0,1.15,0.03,0.72|0,1.52,0.08,0.12\" profile=blade w=0.13 h=0.038 @0,0.22,0 m={mat} parent={id}"),
                format!("rbox {id}_guard 0.42,0.065,0.095,0.018,2 @0,0.20,0 m={acc} parent={id}"),
                format!("rcyl {id}_grip 0.036,0.042,0.36,0.01,14 @0,0.0,0 m={acc} parent={id}"),
                format!("ico {id}_pommel 0.058,1 @0,-0.20,0 m={glow} parent={id}"),
            ],
            "shield" => vec![
                format!("rbox {id}_body 0.78,1.04,0.08,0.035,3 @0,0,0 m={mat} parent={id}"),
                format!("mod {id}_body ffd:bulge,0.18,y; mod {id}_body wear:0.45,#eef4ff,#151820"),
                format!("sweep {id}_rim \"-0.38,0.50,0.03,1|0.38,0.50,0.03,1|0.38,-0.20,0.03,1|0,-0.54,0.03,1|-0.38,-0.20,0.03,1\" profile=bevel w=0.06 h=0.06 closed=1 @0,0,0 m={acc} parent={id}"),
                format!("rcyl {id}_boss 0.14,0.18,0.08,0.025,18 @0,0.08,0.07 r=90,0,0 m={glow} parent={id}"),
            ],
            "wheel" => vec![
                format!("torus {id}_tire 0.34,0.13,18,28 @0,0,0 r=0,0,90 m={mat} parent={id}"),
                format!("rcyl {id}_rim 0.25,0.25,0.18,0.025,20 @0,0,0 r=0,0,90 m={acc} parent={id}"),
                format!("rcyl {id}_hub 0.09,0.09,0.22,0.02,14 @0,0,0 r=0,0,90 m={glow} parent={id}"),
            ],
            "thruster" => vec![
                format!("rcyl {id}_collar 0.26,0.22,0.16,0.025,20 @0,0,0.10 r=90,0,0 m={acc} parent={id}"),
                format!("rcyl {id}_nozzle 0.20,0.30,0.34,0.02,20 @0,0,-0.12 r=90,0,0 m={mat} parent={id}"),
                format!("rcyl {id}_core 0.17,0.17,0.08,0.015,16 @0,0,-0.26 r=90,0,0 m={glow} parent={id}"),
            ],
            "crystal" => vec![
                format!("sdf {id}_main \"hex:0,0.45,0,0.20,0.95|s+0.02:cone:0,1.02,0,0.21,0.34|+:hex:0.18,0.26,0.08,0.12,0.58@12,18,-22|+:hex:-0.16,0.22,-0.10,0.11,0.50@-15,35,20\" 44 @0,0,0 m={mat} parent={id}"),
                format!("mod {id}_main autosmooth:25; mod {id}_main wear:0.4,#ffffff,#102038"),
            ],
            "rock" | "boulder" => vec![
                format!("sdf {id}_rock \"ell:0,0.35,0,0.65,0.42,0.55|s+0.12:ell:0.35,0.26,0.20,0.38,0.30,0.35|s+0.10:ell:-0.30,0.22,-0.18,0.35,0.26,0.32|noise:0.06,3.2,11\" 40 @0,0,0 m={mat} parent={id}"),
                format!("mod {id}_rock rtao:0.8,20; mod {id}_rock wear:0.35,#d8d4c8,#161410"),
            ],
            "pillar" | "column" => vec![
                format!("rbox {id}_base 0.72,0.24,0.72,0.03,2 @0,0.12,0 m={acc} parent={id}"),
                format!("rcyl {id}_shaft 0.26,0.29,2.20,0.03,16 @0,1.32,0 m={mat} parent={id}"),
                format!("mod {id}_shaft ao:0.65"),
                format!("rbox {id}_cap 0.74,0.22,0.74,0.03,2 @0,2.52,0 m={acc} parent={id}"),
            ],
            "panel" | "scifi_panel" => vec![
                format!("rbox {id}_base 1.20,0.80,0.08,0.025,2 @0,0,0 m={mat} parent={id}"),
                format!("rbox {id}_inlay 0.92,0.52,0.05,0.015,2 @0,0,0.035 m={acc} parent={id}"),
                format!("rbox {id}_strip 0.68,0.05,0.04,0.008,1 @0,0.20,0.055 m={glow} parent={id}"),
                format!("mod {id}_base wear:0.45,#e8f0ff,#101420"),
            ],
            "wing" => vec![
                format!("sweep {id}_spar \"0,0,0,1.0|0.65,0.58,-0.12,0.78|1.45,0.42,-0.38,0.42|1.95,0.12,-0.55,0.16\" profile=diamond w=0.12 h=0.10 @0,0,0 m={acc} parent={id}"),
                format!("sweep {id}_mem \"0.15,-0.06,-0.04,1.0|0.72,0.34,-0.22,1.15|1.42,0.16,-0.46,0.75|1.88,-0.06,-0.62,0.25\" profile=blade w=0.58 h=0.028 @0,0,0 m={mat} parent={id}"),
            ],
            _ => return Err(format!("unknown kit kind '{}'", kind)),
        };

        self.exec_one(&root_cmd)?;
        for sub in body {
            for stmt in super::eval::split_statements(&sub) {
                let s = stmt.trim();
                if !s.is_empty() {
                    self.exec_one(s)?;
                }
            }
        }
        Ok(())
    }
}
