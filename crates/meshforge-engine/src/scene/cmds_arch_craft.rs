// Layer-1 Universal Parametric Architectural Craft Scene Commands
// Exposes: `balustrade`, `bracket_set` (`corbel`/`dougong`), `lattice_panel` (`shoji_panel`/`door_panel`)

use crate::mesh::{
    build_balustrade_parts, build_bracket_set_parts, build_lattice_panel_parts,
    BalustradeParams, BracketSetParams, LatticePanelParams,
};
use super::cmds_building::parse_vec3_csv;
use super::{MaterialDef, SceneEngine};

fn ensure_craft_mat(
    eng: &mut SceneEngine,
    explicit: &str,
    fallback_id: &str,
    color: &str,
    rough: f32,
    metal: f32,
    tex: Option<&str>,
) -> String {
    if !explicit.is_empty() {
        return explicit.to_string();
    }
    eng.state.materials.entry(fallback_id.to_string()).or_insert_with(|| {
        let mut m = MaterialDef::default_mat(fallback_id);
        m.color = color.into();
        m.roughness = rough;
        m.metallic = metal;
        if let Some(t) = tex {
            m.texture = Some(crate::textures::TextureRecipe::parse(t));
        }
        m
    });
    fallback_id.to_string()
}

impl SceneEngine {
    /// Universal parametric balustrade/railing:
    /// `balustrade <id> [@pos] [len=4 h=0.82 posts=4 rails=3 post_w=0.12 finial=giboshi|sphere|spire|none collar=1 overhang=0.08 r=0,ry,0 s=.. parent=.. m=mat m_accent=gold m_base=dark]`
    pub(super) fn cmd_balustrade(&mut self, args: &[String]) -> Result<(), String> {
        let id = args
            .first()
            .ok_or("usage: balustrade <id> [@pos] [len=4 h=0.82 posts=4 rails=3 post_w=0.12 finial=giboshi|sphere|spire|none collar=1 r=0,ry,0 m=mat m_accent=.. m_base=..]")?
            .clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut p = BalustradeParams::default();
        let (mut mat, mut m_accent, mut m_base) = (String::new(), String::new(), String::new());

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "len" | "w" | "span" => p.len = v.parse().unwrap_or(p.len),
                    "h" | "height" => p.height = v.parse().unwrap_or(p.height),
                    "posts" | "n" => p.posts = v.parse().unwrap_or(p.posts),
                    "rails" => p.rails = v.parse().unwrap_or(p.rails),
                    "post_w" | "pw" | "thick" => p.post_w = v.parse().unwrap_or(p.post_w),
                    "finial" | "cap" => p.finial = v.to_string(),
                    "collar" | "base" => p.collar = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "balusters" | "pickets" => p.balusters = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "overhang" => p.overhang = v.parse().unwrap_or(p.overhang),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    "m" | "mat" => mat = v.to_string(),
                    "m_accent" | "m_gold" | "m_finial" => m_accent = v.to_string(),
                    "m_base" | "m_collar" => m_base = v.to_string(),
                    _ => {}
                }
            }
        }

        let wood_mat = ensure_craft_mat(self, &mat, &format!("{}_wood", id), "#a32218", 0.42, 0.0, Some("wood:#b82a1e,#73150e,s=3,b=0.22"));
        let accent_mat = ensure_craft_mat(self, &m_accent, &format!("{}_accent", id), "#d9a93c", 0.26, 0.88, None);
        let base_mat = ensure_craft_mat(self, &m_base, &format!("{}_base", id), "#2c2f34", 0.48, 0.55, None);

        let (mw, ma, mb) = build_balustrade_parts(&p);
        let mut spawned = Vec::with_capacity(3);
        self.upsert_custom_mesh(id.clone(), mw, pos, wood_mat);
        spawned.push(id.clone());
        if !ma.positions.is_empty() {
            let aid = format!("{}_accent", id);
            self.upsert_custom_mesh(aid.clone(), ma, pos, accent_mat);
            spawned.push(aid);
        }
        if !mb.positions.is_empty() {
            let bid = format!("{}_base", id);
            self.upsert_custom_mesh(bid.clone(), mb, pos, base_mat);
            spawned.push(bid);
        }
        self.apply_arch_xform(&spawned, rot, scale, &parent);
        Ok(())
    }

    /// Universal parametric structural bracket/corbel set:
    /// `bracket_set <id> [@pos] [style=dougong|corbel|cantilever w=0.62 h=0.48 d=0.62 tiers=3 cap=1 r=0,ry,0 s=.. parent=.. m=mat m_accent=gold]`
    pub(super) fn cmd_bracket_set(&mut self, args: &[String]) -> Result<(), String> {
        let id = args
            .first()
            .ok_or("usage: bracket_set <id> [@pos] [style=dougong|corbel|cantilever w=0.62 h=0.48 d=0.62 tiers=3 cap=1 r=0,ry,0 m=mat m_accent=..]")?
            .clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut p = BracketSetParams::default();
        let (mut mat, mut m_accent) = (String::new(), String::new());

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "style" | "type" => p.style = v.to_string(),
                    "w" | "width" => p.w = v.parse().unwrap_or(p.w),
                    "h" | "height" => p.h = v.parse().unwrap_or(p.h),
                    "d" | "depth" => p.d = v.parse().unwrap_or(p.d),
                    "tiers" | "levels" => p.tiers = v.parse().unwrap_or(p.tiers),
                    "cap" | "caps" => p.cap = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    "m" | "mat" => mat = v.to_string(),
                    "m_accent" | "m_gold" => m_accent = v.to_string(),
                    _ => {}
                }
            }
        }

        let wood_mat = ensure_craft_mat(self, &mat, &format!("{}_wood", id), "#961e16", 0.45, 0.0, None);
        let accent_mat = ensure_craft_mat(self, &m_accent, &format!("{}_accent", id), "#d9a93c", 0.26, 0.88, None);

        let (mw, ma) = build_bracket_set_parts(&p);
        let mut spawned = Vec::with_capacity(2);
        self.upsert_custom_mesh(id.clone(), mw, pos, wood_mat);
        spawned.push(id.clone());
        if !ma.positions.is_empty() {
            let aid = format!("{}_accent", id);
            self.upsert_custom_mesh(aid.clone(), ma, pos, accent_mat);
            spawned.push(aid);
        }
        self.apply_arch_xform(&spawned, rot, scale, &parent);
        Ok(())
    }

    /// Universal 3D framed architectural lattice window/screen/door panel:
    /// `lattice_panel <id> [@pos] [w=1.8 h=1.7 d=0.10 panels=2 cols=8 rows=8 frame=0.075 base_h=0.0 style=shoji|door|grid r=0,ry,0 s=.. parent=.. m_frame=.. m_fill=.. m_accent=..]`
    pub(super) fn cmd_lattice_panel(&mut self, args: &[String]) -> Result<(), String> {
        let id = args
            .first()
            .ok_or("usage: lattice_panel <id> [@pos] [w=1.8 h=1.7 d=0.10 panels=2 cols=8 rows=8 frame=0.075 base_h=0 style=shoji|door|grid r=0,ry,0 m_frame=.. m_fill=..]")?
            .clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut p = LatticePanelParams::default();
        let (mut m_frame, mut m_fill, mut m_accent) = (String::new(), String::new(), String::new());

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "w" | "width" => p.w = v.parse().unwrap_or(p.w),
                    "h" | "height" => p.h = v.parse().unwrap_or(p.h),
                    "d" | "depth" | "thick" => p.depth = v.parse().unwrap_or(p.depth),
                    "panels" | "leaves" | "bays" => p.panels = v.parse().unwrap_or(p.panels),
                    "cols" | "nx" => p.cols = v.parse().unwrap_or(p.cols),
                    "rows" | "ny" => p.rows = v.parse().unwrap_or(p.rows),
                    "frame" | "fw" => p.frame = v.parse().unwrap_or(p.frame),
                    "base_h" | "kick" => p.base_h = v.parse().unwrap_or(p.base_h),
                    "style" | "type" => p.style = v.to_string(),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    "m" | "mat" | "m_frame" => m_frame = v.to_string(),
                    "m_fill" | "m_paper" | "m_pane" => m_fill = v.to_string(),
                    "m_accent" | "m_gold" => m_accent = v.to_string(),
                    _ => {}
                }
            }
        }

        let is_door = p.style.eq_ignore_ascii_case("door");
        let frame_mat = ensure_craft_mat(self, &m_frame, &format!("{}_frame", id), "#3e271a", 0.72, 0.0, Some("wood:#4b3020,#26160d,s=4,b=0.25"));
        let fill_mat = ensure_craft_mat(
            self,
            &m_fill,
            &format!("{}_fill", id),
            if is_door { "#2d1c13" } else { "#dcd4c4" },
            if is_door { 0.78 } else { 0.90 },
            0.0,
            None,
        );
        let accent_mat = ensure_craft_mat(self, &m_accent, &format!("{}_accent", id), "#cca03b", 0.28, 0.85, None);

        let (mf, mfi, ma) = build_lattice_panel_parts(&p);
        let mut spawned = Vec::with_capacity(3);
        self.upsert_custom_mesh(id.clone(), mf, pos, frame_mat);
        spawned.push(id.clone());
        if !mfi.positions.is_empty() {
            let fid = format!("{}_fill", id);
            self.upsert_custom_mesh(fid.clone(), mfi, pos, fill_mat);
            spawned.push(fid);
        }
        if !ma.positions.is_empty() {
            let aid = format!("{}_accent", id);
            self.upsert_custom_mesh(aid.clone(), ma, pos, accent_mat);
            spawned.push(aid);
        }
        self.apply_arch_xform(&spawned, rot, scale, &parent);
        Ok(())
    }
}
