//! Scene DSL Commands for Stylized Nature (`tree_stylized`, `bush_cluster`, `stylized_rock`, `flower_patch`)
//! and Modular Stylized Architecture (`building_kit`: `pitched_roof`, `framed_window`, `awning_canopy`,
//! `arched_bridge`, `cobble_curb`, `fence_segment`), with baked vertex/map AO and sane collision defaults.

use crate::mesh::building_kit::{
    build_arched_bridge_kit, build_awning_canopy_kit, build_cobble_curb_kit,
    build_fence_segment_kit, build_framed_window_kit, build_pitched_roof_kit,
    ArchedBridgeKitParams, AwningCanopyKitParams, CobbleCurbKitParams, FenceSegmentKitParams,
    FramedWindowKitParams, PitchedRoofKitParams,
};
use crate::mesh::stylized_nature::{
    build_bush_cluster_parts, build_flower_patch_parts, build_stylized_rock_mesh,
    build_stylized_tree_parts, BushClusterParams, FlowerPatchParams, StylizedRockParams,
    StylizedTreeParams,
};
use crate::mesh::Mesh;
use super::cmds_building::parse_vec3_csv;
use super::{MaterialDef, SceneEngine};

#[inline]
fn parse_bool(v: &str) -> bool {
    v != "0" && !v.eq_ignore_ascii_case("false") && !v.eq_ignore_ascii_case("no")
}

impl SceneEngine {
    fn ensure_kit_mat(
        &mut self,
        explicit: &str,
        id: &str,
        suffix: &str,
        hex: &str,
        rough: f32,
        metal: f32,
        em_hex: &str,
        em_i: f32,
        sss: f32,
    ) -> String {
        if !explicit.is_empty() {
            return explicit.to_string();
        }
        let mid = format!("{}_{}", id, suffix);
        self.state.materials.entry(mid.clone()).or_insert_with(|| {
            let mut m = MaterialDef::default_mat(&mid);
            m.color = hex.into();
            m.roughness = rough;
            m.metallic = metal;
            m.sss = sss;
            if em_i > 0.01 {
                m.emissive = em_hex.into();
                m.emissive_intensity = em_i;
            }
            m
        });
        mid
    }

    fn ensure_alpha_leaf_mat(&mut self, id: &str, c1: &str, c2: &str, seed: u64) -> String {
        let mid = format!("{}_leafcards_mat", id);
        self.state.materials.entry(mid.clone()).or_insert_with(|| {
            let mut m = MaterialDef::default_mat(&mid);
            m.color = "#ffffff".into();
            m.roughness = 0.84;
            m.metallic = 0.0;
            m.sss = 0.45;
            m.blend = "alpha".into();
            m.alpha_cut = [0.35, 0.05];
            m.texture = Some(crate::textures::TextureRecipe::parse(&format!(
                "leaf_card:{},{},leaves=13,aspect=0.68,lobes=1.0,serrate=0.08,layout=spiral,sub_twigs=3,seed={},res=512",
                c1, c2, seed as i32
            )));
            m
        });
        mid
    }

    fn spawn_kit_part(
        &mut self,
        oid: String,
        mesh: Mesh,
        pos: [f32; 3],
        mat_id: String,
        collider: Option<&str>,
        parent_id: Option<&str>,
    ) -> Option<String> {
        if mesh.positions.is_empty() {
            return None;
        }
        let local_pos = if parent_id.is_some() { [0.0, 0.0, 0.0] } else { pos };
        self.upsert_custom_mesh(oid.clone(), mesh, local_pos, mat_id);
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == oid) {
            o.collider = collider.map(|s| s.to_string());
            if let Some(par) = parent_id {
                o.parent = Some(par.to_string());
            }
        }
        Some(oid)
    }

    fn maybe_bake_ao_map(&self, ao_map_path: Option<&str>, mesh: &Mesh) {
        if let Some(path) = ao_map_path.filter(|s| !s.trim().is_empty()) {
            if !mesh.positions.is_empty() && !mesh.uvs.is_empty() {
                let res = 512u32;
                let rgba = crate::mesh::bake_mesh_ao_rgba(mesh, res);
                let png = crate::textures::encode_png(res, res, &rgba);
                if let Some(par) = std::path::Path::new(path).parent().filter(|p| !p.as_os_str().is_empty()) {
                    let _ = std::fs::create_dir_all(par);
                }
                let _ = std::fs::write(path, png);
            }
        }
    }

    // ========================================================================
    // FEATURE 1: STYLIZED NATURE PRIMITIVES
    // ========================================================================

    /// `tree_stylized <id> [@pos] [h=4.6 r=0.28 taper=0.58 levels=2 splits=3 roots=4 flare=0.68 clusters=7 crown_r=1.85 crown_h=1.55 leaf_cards=0|1 cards=42 card_sz=0.88 bark=#8a5a3a bark_bot=#4d2f1d leaf_bot=#256632 leaf_mid=#4db848 leaf_top=#84e35c seed=42 bake_ao=1 m_bark=.. m_leaf=.. r=.. s=.. parent=..]`
    pub(super) fn cmd_tree_stylized(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: tree_stylized <id> [@pos] [h=4.6 r=0.28 clusters=7 leaf_cards=0|1 seed=42]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut p = StylizedTreeParams::default();
        let (mut m_bark, mut m_leaf) = (String::new(), String::new());

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "h" | "height" => p.height = v.parse().unwrap_or(p.height),
                    "r" | "radius" | "r0" => p.radius = v.parse().unwrap_or(p.radius),
                    "taper" => p.taper = v.parse().unwrap_or(p.taper),
                    "levels" => p.levels = v.parse().unwrap_or(p.levels),
                    "splits" | "branches" => p.splits = v.parse().unwrap_or(p.splits),
                    "roots" => p.roots = v.parse().unwrap_or(p.roots),
                    "flare" | "root_flare" => p.flare = v.parse().unwrap_or(p.flare),
                    "clusters" | "lobes" | "puffs" => p.clusters = v.parse().unwrap_or(p.clusters),
                    "crown_r" | "canopy_r" => p.crown_r = v.parse().unwrap_or(p.crown_r),
                    "crown_h" | "canopy_h" => p.crown_h = v.parse().unwrap_or(p.crown_h),
                    "puff_seg" | "segs" => p.puff_seg = v.parse().unwrap_or(p.puff_seg),
                    "leaf_cards" | "cards_mode" => p.leaf_cards = parse_bool(v),
                    "canopy_mode" => {
                        if v.eq_ignore_ascii_case("cards") || v.eq_ignore_ascii_case("leaf_cards") {
                            p.cards_only = true;
                            p.leaf_cards = true;
                        }
                    }
                    "cards" => p.cards = v.parse().unwrap_or(p.cards),
                    "card_sz" | "card_size" => p.card_sz = v.parse().unwrap_or(p.card_sz),
                    "bark" | "bark_top" => p.bark_top = v.to_string(),
                    "bark_bot" | "bark_dark" => p.bark_bot = v.to_string(),
                    "leaf_bot" | "c_bot" | "leaf" => p.leaf_bot = v.to_string(),
                    "leaf_mid" | "c_mid" => p.leaf_mid = Some(v.to_string()),
                    "leaf_top" | "c_top" | "leaf2" => p.leaf_top = v.to_string(),
                    "seed" => p.seed = v.parse().unwrap_or(p.seed),
                    "bake_ao" | "ao" => p.bake_ao = parse_bool(v),
                    "m_bark" => m_bark = v.to_string(),
                    "m_leaf" | "m_canopy" => m_leaf = v.to_string(),
                    "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    _ => {}
                }
            }
        }

        let (trunk_m, canopy_m, cards_opt) = build_stylized_tree_parts(&p);
        let bark_mat = self.ensure_kit_mat(&m_bark, &id, "bark", "#ffffff", 0.86, 0.0, "", 0.0, 0.0);
        let canopy_mat = self.ensure_kit_mat(&m_leaf, &id, "canopy", "#ffffff", 0.82, 0.0, "", 0.0, 0.32);

        let trunk_id = format!("{}_trunk", id);
        self.spawn_kit_part(trunk_id.clone(), trunk_m, pos, bark_mat, Some("hull"), None);
        if !canopy_m.positions.is_empty() {
            self.spawn_kit_part(format!("{}_canopy", id), canopy_m, pos, canopy_mat, Some("none"), Some(&trunk_id));
        }
        if let Some(cm) = cards_opt {
            let cards_mat = self.ensure_alpha_leaf_mat(&id, &p.leaf_bot, &p.leaf_top, p.seed);
            self.spawn_kit_part(format!("{}_leaf_cards", id), cm, pos, cards_mat, Some("none"), Some(&trunk_id));
        }
        self.apply_arch_xform(&[trunk_id], rot, scale, &parent);
        Ok(())
    }

    /// `bush_cluster <id> [@pos] [r=1.05 h=0.88 lobes=6 flowers=0|1 berries=0|1 leaf_cards=0|1 cards=20 c_bot=#215a2d c_mid=.. c_top=#76d956 c_accent=#ff72a6 seed=42 bake_ao=1 m=.. rot=.. s=.. parent=..]`
    pub(super) fn cmd_bush_cluster(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: bush_cluster <id> [@pos] [r=1.05 h=0.88 lobes=6 flowers=0|1 leaf_cards=0|1 seed=42]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut p = BushClusterParams::default();
        let (mut mat, mut m_accent) = (String::new(), String::new());

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "r" | "rad" | "radius" => p.radius = v.parse().unwrap_or(p.radius),
                    "h" | "height" => p.height = v.parse().unwrap_or(p.height),
                    "lobes" | "clusters" | "puffs" => p.lobes = v.parse().unwrap_or(p.lobes),
                    "puff_seg" | "segs" => p.puff_seg = v.parse().unwrap_or(p.puff_seg),
                    "flowers" | "blossoms" => p.flowers = parse_bool(v),
                    "berries" => p.berries = parse_bool(v),
                    "leaf_cards" => p.leaf_cards = parse_bool(v),
                    "cards" => p.cards = v.parse().unwrap_or(p.cards),
                    "c_bot" | "leaf_bot" | "c1" => p.c_bot = v.to_string(),
                    "c_mid" | "leaf_mid" => p.c_mid = Some(v.to_string()),
                    "c_top" | "leaf_top" | "c2" => p.c_top = v.to_string(),
                    "c_accent" | "accent" => p.c_accent = v.to_string(),
                    "seed" => p.seed = v.parse().unwrap_or(p.seed),
                    "bake_ao" | "ao" => p.bake_ao = parse_bool(v),
                    "m" | "mat" => mat = v.to_string(),
                    "m_accent" => m_accent = v.to_string(),
                    "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    _ => {}
                }
            }
        }

        let (bush_m, acc_opt, cards_opt) = build_bush_cluster_parts(&p);
        let bush_mat = self.ensure_kit_mat(&mat, &id, "foliage", "#ffffff", 0.84, 0.0, "", 0.0, 0.30);
        self.spawn_kit_part(id.clone(), bush_m, pos, bush_mat, Some("none"), None);
        if let Some(am) = acc_opt {
            let am_id = self.ensure_kit_mat(&m_accent, &id, "accent", "#ffffff", 0.72, 0.0, "", 0.0, 0.25);
            self.spawn_kit_part(format!("{}_accents", id), am, pos, am_id, Some("none"), Some(&id));
        }
        if let Some(cm) = cards_opt {
            let cards_mat = self.ensure_alpha_leaf_mat(&id, &p.c_bot, &p.c_top, p.seed);
            self.spawn_kit_part(format!("{}_leaf_cards", id), cm, pos, cards_mat, Some("none"), Some(&id));
        }
        self.apply_arch_xform(&[id], rot, scale, &parent);
        Ok(())
    }

    /// `stylized_rock <id> [@pos] [r=1.15 h=0.88 facets=9 bevel=0.34 layers=2 moss=0.0 c_bot=#58606d c_top=#aeb7c4 c_moss=#59bd4b seed=42 bake_ao=1 m=.. rot=.. s=.. parent=..]`
    pub(super) fn cmd_stylized_rock(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: stylized_rock <id> [@pos] [r=1.15 h=0.88 facets=9 bevel=0.34 layers=2 moss=0.0 seed=42]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut p = StylizedRockParams::default();
        let mut mat = String::new();

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "r" | "rad" | "radius" => p.radius = v.parse().unwrap_or(p.radius),
                    "h" | "height" => p.height = v.parse().unwrap_or(p.height),
                    "facets" | "planes" => p.facets = v.parse().unwrap_or(p.facets),
                    "bevel" | "soft" => p.bevel = v.parse().unwrap_or(p.bevel),
                    "layers" | "stones" | "count" => p.layers = v.parse().unwrap_or(p.layers),
                    "moss" => p.moss = v.parse().unwrap_or(p.moss),
                    "c_bot" | "c1" => p.c_bot = v.to_string(),
                    "c_top" | "c2" => p.c_top = v.to_string(),
                    "c_moss" => p.c_moss = v.to_string(),
                    "seed" => p.seed = v.parse().unwrap_or(p.seed),
                    "bake_ao" | "ao" => p.bake_ao = parse_bool(v),
                    "m" | "mat" => mat = v.to_string(),
                    "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    _ => {}
                }
            }
        }

        let mesh = build_stylized_rock_mesh(&p);
        let rock_mat = self.ensure_kit_mat(&mat, &id, "stone", "#ffffff", 0.86, 0.0, "", 0.0, 0.0);
        self.spawn_kit_part(id.clone(), mesh, pos, rock_mat, Some("hull"), None);
        self.apply_arch_xform(&[id], rot, scale, &parent);
        Ok(())
    }

    /// `flower_patch <id> [@pos] [r=1.05 count=9 petals=5 stem_h=0.30 flower_r=0.15 leaf_cards=0|1 c_stem=#62c74c c_stem_bot=#25662d c_petal=#ff7eb6 c_petal2=#ffe066 c_center=#ffbe2e seed=42 bake_ao=1 m_stem=.. m_petal=.. rot=.. s=.. parent=..]`
    pub(super) fn cmd_flower_patch(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: flower_patch <id> [@pos] [r=1.05 count=9 petals=5 stem_h=0.30 flower_r=0.15 seed=42]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut p = FlowerPatchParams::default();
        let (mut m_stem, mut m_petal) = (String::new(), String::new());

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "r" | "rad" | "radius" => p.radius = v.parse().unwrap_or(p.radius),
                    "count" | "n" | "flowers" => p.count = v.parse().unwrap_or(p.count),
                    "petals" => p.petals = v.parse().unwrap_or(p.petals),
                    "stem_h" | "h" => p.stem_h = v.parse().unwrap_or(p.stem_h),
                    "flower_r" | "bloom_r" => p.flower_r = v.parse().unwrap_or(p.flower_r),
                    "leaf_cards" => p.leaf_cards = parse_bool(v),
                    "c_stem" | "c_stem_top" => p.c_stem_top = v.to_string(),
                    "c_stem_bot" => p.c_stem_bot = v.to_string(),
                    "c_petal" | "c1" | "color" => p.c_petal = v.to_string(),
                    "c_petal2" | "c2" => p.c_petal2 = v.to_string(),
                    "c_center" | "c_core" => p.c_center = v.to_string(),
                    "seed" => p.seed = v.parse().unwrap_or(p.seed),
                    "bake_ao" | "ao" => p.bake_ao = parse_bool(v),
                    "m_stem" | "m" => m_stem = v.to_string(),
                    "m_petal" | "m_bloom" => m_petal = v.to_string(),
                    "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    _ => {}
                }
            }
        }

        let (foliage_m, blooms_m, cards_opt) = build_flower_patch_parts(&p);
        let stem_mat = self.ensure_kit_mat(&m_stem, &id, "stems", "#ffffff", 0.84, 0.0, "", 0.0, 0.25);
        let bloom_mat = self.ensure_kit_mat(&m_petal, &id, "blooms", "#ffffff", 0.72, 0.0, "", 0.0, 0.30);

        let root_id = format!("{}_foliage", id);
        self.spawn_kit_part(root_id.clone(), foliage_m, pos, stem_mat, Some("none"), None);
        self.spawn_kit_part(format!("{}_blooms", id), blooms_m, pos, bloom_mat, Some("none"), Some(&root_id));
        if let Some(cm) = cards_opt {
            let cards_mat = self.ensure_alpha_leaf_mat(&id, &p.c_stem_bot, &p.c_stem_top, p.seed);
            self.spawn_kit_part(format!("{}_leaf_cards", id), cm, pos, cards_mat, Some("none"), Some(&root_id));
        }
        self.apply_arch_xform(&[root_id], rot, scale, &parent);
        Ok(())
    }

    // ========================================================================
    // FEATURE 2: MODULAR STYLIZED ARCHITECTURE (`building_kit`)
    // ========================================================================

    /// Umbrella dispatcher: `building_kit <kind> <id> [params...]` OR `building_kit <id> kind=<kind> [params...]`
    pub(super) fn cmd_building_kit(&mut self, args: &[String]) -> Result<(), String> {
        let first = args.first().ok_or(
            "usage: building_kit <pitched_roof|framed_window|awning_canopy|arched_bridge|cobble_curb|fence_segment> <id> [@pos] [bake_ao=true ...]",
        )?;
        let known = |s: &str| matches!(
            s.to_lowercase().as_str(),
            "pitched_roof" | "framed_window" | "awning_canopy" | "arched_bridge" | "cobble_curb" | "fence_segment"
        );
        if known(first) {
            return self.dispatch_building_kit_kind(&first.to_lowercase(), &args[1..]);
        }
        // Alternate form: `building_kit <id> kind=pitched_roof ...`
        let mut kind = String::new();
        let mut rest: Vec<String> = Vec::with_capacity(args.len());
        rest.push(first.clone());
        for tok in &args[1..] {
            if let Some((k, v)) = tok.split_once('=') {
                if k.eq_ignore_ascii_case("kind") || k.eq_ignore_ascii_case("piece") || k.eq_ignore_ascii_case("type") {
                    kind = v.to_lowercase();
                    continue;
                }
            }
            rest.push(tok.clone());
        }
        if !known(&kind) {
            return Err(format!(
                "building_kit: unknown piece '{}'; expected pitched_roof|framed_window|awning_canopy|arched_bridge|cobble_curb|fence_segment",
                if kind.is_empty() { first.as_str() } else { kind.as_str() }
            ));
        }
        self.dispatch_building_kit_kind(&kind, &rest)
    }

    pub(super) fn dispatch_building_kit_kind(&mut self, kind: &str, args: &[String]) -> Result<(), String> {
        match kind {
            "pitched_roof" => self.cmd_pitched_roof(args),
            "framed_window" => self.cmd_framed_window(args),
            "awning_canopy" => self.cmd_awning_canopy(args),
            "arched_bridge" => self.cmd_arched_bridge(args),
            "cobble_curb" => self.cmd_cobble_curb(args),
            "fence_segment" => self.cmd_fence_segment(args),
            _ => Err(format!("unknown building_kit piece '{}'", kind)),
        }
    }

    pub(super) fn cmd_pitched_roof(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: pitched_roof <id> [@pos] [w=5.2 d=4.2 h=2.1 style=gable|hip eaves=0.52 beams=5 bake_ao=1]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut p = PitchedRoofKitParams::default();
        let (mut c_roof, mut c_trim, mut c_gable) = ("#c95c44".to_string(), "#6e462a".to_string(), "#f2e7d3".to_string());
        let (mut m_roof, mut m_trim, mut m_gable) = (String::new(), String::new(), String::new());
        let mut ao_map: Option<String> = None;

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') { pos = self.resolve_pos_expr(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "w" | "width" | "span" => p.w = v.parse().unwrap_or(p.w),
                    "d" | "depth" => p.d = v.parse().unwrap_or(p.d),
                    "h" | "height" => p.h = v.parse().unwrap_or(p.h),
                    "style" => p.style = v.to_lowercase(),
                    "eaves" | "overhang" => p.eaves = v.parse().unwrap_or(p.eaves),
                    "beams" | "rafters" => p.beams = v.parse().unwrap_or(p.beams),
                    "beam_ext" | "protrude" => p.beam_ext = v.parse().unwrap_or(p.beam_ext),
                    "thick" | "thickness" => p.thick = v.parse().unwrap_or(p.thick),
                    "ridge_h" => p.ridge_h = v.parse().unwrap_or(p.ridge_h),
                    "bake_ao" => p.bake_ao = parse_bool(v),
                    "ao" | "ao_strength" => p.ao_strength = v.parse().unwrap_or(p.ao_strength),
                    "bake_ao_map" | "ao_map" => ao_map = Some(v.to_string()),
                    "c_roof" | "c" | "color" => c_roof = v.to_string(),
                    "c_trim" | "c_beam" => c_trim = v.to_string(),
                    "c_gable" | "c_wall" => c_gable = v.to_string(),
                    "m_roof" | "m" | "mat" => m_roof = v.to_string(),
                    "m_trim" | "m_beams" => m_trim = v.to_string(),
                    "m_gable" => m_gable = v.to_string(),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    _ => {}
                }
            }
        }
        let (roof_m, beams_m, gable_m) = build_pitched_roof_kit(&p);
        self.maybe_bake_ao_map(ao_map.as_deref(), &roof_m);
        let rm = self.ensure_kit_mat(&m_roof, &id, "roof", &c_roof, 0.80, 0.0, "", 0.0, 0.0);
        let tm = self.ensure_kit_mat(&m_trim, &id, "trim", &c_trim, 0.84, 0.0, "", 0.0, 0.0);
        let gm = self.ensure_kit_mat(&m_gable, &id, "gable", &c_gable, 0.86, 0.0, "", 0.0, 0.0);

        let root_id = format!("{}_roof", id);
        self.spawn_kit_part(root_id.clone(), roof_m, pos, rm, Some("hull"), None);
        self.spawn_kit_part(format!("{}_beams", id), beams_m, pos, tm, Some("none"), Some(&root_id));
        self.spawn_kit_part(format!("{}_gable", id), gable_m, pos, gm, Some("box"), Some(&root_id));
        self.apply_arch_xform(&[root_id], rot, scale, &parent);
        Ok(())
    }

    pub(super) fn cmd_framed_window(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: framed_window <id> [@pos] [w=1.25 h=1.5 d=0.24 panes_x=2 panes_y=2 sill=0.18 arch=0|1 shutters=0|1 glow=0.45 bake_ao=1]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut p = FramedWindowKitParams::default();
        let (mut c_frame, mut c_sill, mut c_glass, mut c_shutter) = ("#70492e".to_string(), "#dfd5c3".to_string(), "#ffe29a".to_string(), "#4e805d".to_string());
        let (mut m_frame, mut m_sill, mut m_glass, mut m_shutter) = (String::new(), String::new(), String::new(), String::new());
        let mut glow = 0.48f32;
        let mut ao_map: Option<String> = None;

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') { pos = self.resolve_pos_expr(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "w" | "width" => p.w = v.parse().unwrap_or(p.w),
                    "h" | "height" => p.h = v.parse().unwrap_or(p.h),
                    "d" | "depth" => p.d = v.parse().unwrap_or(p.d),
                    "panes_x" | "cols" => p.panes_x = v.parse().unwrap_or(p.panes_x),
                    "panes_y" | "rows" => p.panes_y = v.parse().unwrap_or(p.panes_y),
                    "sill" => p.sill = v.parse().unwrap_or(p.sill),
                    "arch" => p.arch = parse_bool(v),
                    "shutters" => p.shutters = parse_bool(v),
                    "glow" | "ei" => glow = v.parse().unwrap_or(glow),
                    "bake_ao" => p.bake_ao = parse_bool(v),
                    "ao" | "ao_strength" => p.ao_strength = v.parse().unwrap_or(p.ao_strength),
                    "bake_ao_map" | "ao_map" => ao_map = Some(v.to_string()),
                    "c_frame" | "c" => c_frame = v.to_string(),
                    "c_sill" => c_sill = v.to_string(),
                    "c_glass" => c_glass = v.to_string(),
                    "c_shutter" => c_shutter = v.to_string(),
                    "m_frame" | "m" | "mat" => m_frame = v.to_string(),
                    "m_sill" => m_sill = v.to_string(),
                    "m_glass" => m_glass = v.to_string(),
                    "m_shutter" => m_shutter = v.to_string(),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    _ => {}
                }
            }
        }
        let (frame_m, sill_m, glass_m, shutters_opt) = build_framed_window_kit(&p);
        self.maybe_bake_ao_map(ao_map.as_deref(), &frame_m);
        let fm = self.ensure_kit_mat(&m_frame, &id, "frame", &c_frame, 0.82, 0.0, "", 0.0, 0.0);
        let sm = self.ensure_kit_mat(&m_sill, &id, "sill", &c_sill, 0.84, 0.0, "", 0.0, 0.0);
        let gm = self.ensure_kit_mat(&m_glass, &id, "glass", &c_glass, 0.14, 0.05, &c_glass, glow.clamp(0.0, 4.0), 0.0);

        let root_id = format!("{}_frame", id);
        self.spawn_kit_part(root_id.clone(), frame_m, pos, fm, Some("box"), None);
        self.spawn_kit_part(format!("{}_sill", id), sill_m, pos, sm, Some("box"), Some(&root_id));
        self.spawn_kit_part(format!("{}_glass", id), glass_m, pos, gm, Some("none"), Some(&root_id));
        if let Some(shm) = shutters_opt {
            let shm_mat = self.ensure_kit_mat(&m_shutter, &id, "shutter", &c_shutter, 0.82, 0.0, "", 0.0, 0.0);
            self.spawn_kit_part(format!("{}_shutters", id), shm, pos, shm_mat, Some("none"), Some(&root_id));
        }
        self.apply_arch_xform(&[root_id], rot, scale, &parent);
        Ok(())
    }

    pub(super) fn cmd_awning_canopy(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: awning_canopy <id> [@pos] [w=2.8 d=1.35 h=0.78 scallops=7 stripes=1 posts=0 bake_ao=1]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut p = AwningCanopyKitParams::default();
        let (mut c1, mut c2, mut c_frame) = ("#e85a5a".to_string(), "#fff7eb".to_string(), "#5c3d28".to_string());
        let (mut m_c1, mut m_c2, mut m_frame) = (String::new(), String::new(), String::new());
        let mut ao_map: Option<String> = None;

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') { pos = self.resolve_pos_expr(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "w" | "width" => p.w = v.parse().unwrap_or(p.w),
                    "d" | "depth" => p.d = v.parse().unwrap_or(p.d),
                    "h" | "height" => p.h = v.parse().unwrap_or(p.h),
                    "scallops" | "stripes_n" => p.scallops = v.parse().unwrap_or(p.scallops),
                    "stripes" => p.stripes = parse_bool(v),
                    "posts" => p.posts = parse_bool(v),
                    "post_h" => p.post_h = v.parse().unwrap_or(p.post_h),
                    "bake_ao" => p.bake_ao = parse_bool(v),
                    "ao" | "ao_strength" => p.ao_strength = v.parse().unwrap_or(p.ao_strength),
                    "bake_ao_map" | "ao_map" => ao_map = Some(v.to_string()),
                    "c1" | "c" | "color" => c1 = v.to_string(),
                    "c2" | "c_alt" => c2 = v.to_string(),
                    "c_frame" => c_frame = v.to_string(),
                    "m_canopy" | "m" | "mat" => m_c1 = v.to_string(),
                    "m_alt" => m_c2 = v.to_string(),
                    "m_frame" => m_frame = v.to_string(),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    _ => {}
                }
            }
        }
        let (can1, can2, fr_m) = build_awning_canopy_kit(&p);
        self.maybe_bake_ao_map(ao_map.as_deref(), &can1);
        let mc1 = self.ensure_kit_mat(&m_c1, &id, "canopy", &c1, 0.86, 0.0, "", 0.0, 0.15);
        let mc2 = self.ensure_kit_mat(&m_c2, &id, "canopy_alt", &c2, 0.86, 0.0, "", 0.0, 0.15);
        let mf = self.ensure_kit_mat(&m_frame, &id, "frame", &c_frame, 0.80, 0.15, "", 0.0, 0.0);

        let root_id = format!("{}_canopy", id);
        self.spawn_kit_part(root_id.clone(), can1, pos, mc1, Some("none"), None);
        self.spawn_kit_part(format!("{}_stripe", id), can2, pos, mc2, Some("none"), Some(&root_id));
        self.spawn_kit_part(format!("{}_frame", id), fr_m, pos, mf, Some("none"), Some(&root_id));
        self.apply_arch_xform(&[root_id], rot, scale, &parent);
        Ok(())
    }

    pub(super) fn cmd_arched_bridge(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: arched_bridge <id> [@pos] [span=7.5 w=2.8 arch=1.25 rails=1 posts=6 bake_ao=1]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut p = ArchedBridgeKitParams::default();
        let (mut c_deck, mut c_trim, mut c_rail) = ("#a67b51".to_string(), "#9ba1ab".to_string(), "#6f492d".to_string());
        let (mut m_deck, mut m_trim, mut m_rail) = (String::new(), String::new(), String::new());
        let mut ao_map: Option<String> = None;

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') { pos = self.resolve_pos_expr(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "span" | "len" | "l" => p.span = v.parse().unwrap_or(p.span),
                    "w" | "width" => p.w = v.parse().unwrap_or(p.w),
                    "arch" | "h" => p.arch = v.parse().unwrap_or(p.arch),
                    "rails" | "rail" => p.rails = parse_bool(v),
                    "posts" => p.posts = v.parse().unwrap_or(p.posts),
                    "bake_ao" => p.bake_ao = parse_bool(v),
                    "ao" | "ao_strength" => p.ao_strength = v.parse().unwrap_or(p.ao_strength),
                    "bake_ao_map" | "ao_map" => ao_map = Some(v.to_string()),
                    "c_deck" | "c" => c_deck = v.to_string(),
                    "c_trim" | "c_stone" => c_trim = v.to_string(),
                    "c_rail" => c_rail = v.to_string(),
                    "m_deck" | "m" | "mat" => m_deck = v.to_string(),
                    "m_trim" | "m_stone" => m_trim = v.to_string(),
                    "m_rail" => m_rail = v.to_string(),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    _ => {}
                }
            }
        }
        let (deck_m, trim_m, rails_m) = build_arched_bridge_kit(&p);
        self.maybe_bake_ao_map(ao_map.as_deref(), &deck_m);
        let md = self.ensure_kit_mat(&m_deck, &id, "deck", &c_deck, 0.84, 0.0, "", 0.0, 0.0);
        let mt = self.ensure_kit_mat(&m_trim, &id, "trim", &c_trim, 0.86, 0.0, "", 0.0, 0.0);
        let mr = self.ensure_kit_mat(&m_rail, &id, "rail", &c_rail, 0.82, 0.0, "", 0.0, 0.0);

        let root_id = format!("{}_deck", id);
        self.spawn_kit_part(root_id.clone(), deck_m, pos, md, Some("hull"), None);
        self.spawn_kit_part(format!("{}_trim", id), trim_m, pos, mt, Some("hull"), Some(&root_id));
        self.spawn_kit_part(format!("{}_rails", id), rails_m, pos, mr, Some("box"), Some(&root_id));
        self.apply_arch_xform(&[root_id], rot, scale, &parent);
        Ok(())
    }

    pub(super) fn cmd_cobble_curb(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: cobble_curb <id> [@pos] [len=4.0 w=1.6 h=0.22 stones=8 curb_w=0.28 bevel=0.038 seed=42 bake_ao=1]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut p = CobbleCurbKitParams::default();
        let (mut c_curb, mut c_walk) = ("#b8b2a6".to_string(), "#d6d0c4".to_string());
        let (mut m_curb, mut m_walk) = (String::new(), String::new());
        let mut ao_map: Option<String> = None;

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') { pos = self.resolve_pos_expr(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "len" | "l" => p.len = v.parse().unwrap_or(p.len),
                    "w" | "width" => p.w = v.parse().unwrap_or(p.w),
                    "h" | "height" => p.h = v.parse().unwrap_or(p.h),
                    "stones" | "blocks" => p.stones = v.parse().unwrap_or(p.stones),
                    "curb_w" => p.curb_w = v.parse().unwrap_or(p.curb_w),
                    "bevel" => p.bevel = v.parse().unwrap_or(p.bevel),
                    "seed" => p.seed = v.parse().unwrap_or(p.seed),
                    "bake_ao" => p.bake_ao = parse_bool(v),
                    "ao" | "ao_strength" => p.ao_strength = v.parse().unwrap_or(p.ao_strength),
                    "bake_ao_map" | "ao_map" => ao_map = Some(v.to_string()),
                    "c_curb" | "c" => c_curb = v.to_string(),
                    "c_walk" | "c_paver" => c_walk = v.to_string(),
                    "m_curb" | "m" | "mat" => m_curb = v.to_string(),
                    "m_walk" => m_walk = v.to_string(),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    _ => {}
                }
            }
        }
        let (curb_m, walk_m) = build_cobble_curb_kit(&p);
        self.maybe_bake_ao_map(ao_map.as_deref(), &curb_m);
        let mc = self.ensure_kit_mat(&m_curb, &id, "curb", &c_curb, 0.86, 0.0, "", 0.0, 0.0);
        let mw = self.ensure_kit_mat(&m_walk, &id, "walk", &c_walk, 0.84, 0.0, "", 0.0, 0.0);

        let root_id = format!("{}_curb", id);
        self.spawn_kit_part(root_id.clone(), curb_m, pos, mc, Some("box"), None);
        self.spawn_kit_part(format!("{}_walk", id), walk_m, pos, mw, Some("box"), Some(&root_id));
        self.apply_arch_xform(&[root_id], rot, scale, &parent);
        Ok(())
    }

    pub(super) fn cmd_fence_segment(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: fence_segment <id> [@pos] [len=3.2 h=1.08 posts=2 pickets=7 rails=2 style=picket|ranch|stone_wood|iron cap=1 bake_ao=1]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut parent: Option<String> = None;
        let mut p = FenceSegmentKitParams::default();
        let (mut c_wood, mut c_post, mut c_cap) = ("#c49566".to_string(), "#8f623c".to_string(), "#dcd1be".to_string());
        let (mut m_wood, mut m_post, mut m_cap) = (String::new(), String::new(), String::new());
        let mut ao_map: Option<String> = None;

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') { pos = self.resolve_pos_expr(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "len" | "l" | "w" => p.len = v.parse().unwrap_or(p.len),
                    "h" | "height" => p.h = v.parse().unwrap_or(p.h),
                    "posts" => p.posts = v.parse().unwrap_or(p.posts),
                    "pickets" | "bars" => p.pickets = v.parse().unwrap_or(p.pickets),
                    "rails" => p.rails = v.parse().unwrap_or(p.rails),
                    "style" => p.style = v.to_lowercase(),
                    "cap" | "caps" => p.cap = parse_bool(v),
                    "bake_ao" => p.bake_ao = parse_bool(v),
                    "ao" | "ao_strength" => p.ao_strength = v.parse().unwrap_or(p.ao_strength),
                    "bake_ao_map" | "ao_map" => ao_map = Some(v.to_string()),
                    "c_wood" | "c" => c_wood = v.to_string(),
                    "c_post" => c_post = v.to_string(),
                    "c_cap" | "c_stone" => c_cap = v.to_string(),
                    "m_wood" | "m" | "mat" => m_wood = v.to_string(),
                    "m_post" => m_post = v.to_string(),
                    "m_cap" => m_cap = v.to_string(),
                    "r" | "rot" => rot = parse_vec3_csv(v, rot),
                    "s" | "scale" => scale = parse_vec3_csv(v, scale),
                    "parent" => parent = Some(v.to_string()),
                    _ => {}
                }
            }
        }
        let is_iron = p.style == "iron";
        let (posts_m, rails_m, caps_m) = build_fence_segment_kit(&p);
        self.maybe_bake_ao_map(ao_map.as_deref(), &rails_m);
        let mp = self.ensure_kit_mat(&m_post, &id, "post", if is_iron { "#38404a" } else { &c_post }, if is_iron { 0.42 } else { 0.84 }, if is_iron { 0.78 } else { 0.0 }, "", 0.0, 0.0);
        let mw = self.ensure_kit_mat(&m_wood, &id, "rail", if is_iron { "#2e353e" } else { &c_wood }, if is_iron { 0.42 } else { 0.84 }, if is_iron { 0.78 } else { 0.0 }, "", 0.0, 0.0);
        let mc = self.ensure_kit_mat(&m_cap, &id, "cap", &c_cap, 0.86, 0.0, "", 0.0, 0.0);

        let root_id = format!("{}_posts", id);
        self.spawn_kit_part(root_id.clone(), posts_m, pos, mp, Some("box"), None);
        self.spawn_kit_part(format!("{}_rails", id), rails_m, pos, mw, Some("box"), Some(&root_id));
        self.spawn_kit_part(format!("{}_caps", id), caps_m, pos, mc, Some("box"), Some(&root_id));
        self.apply_arch_xform(&[root_id], rot, scale, &parent);
        Ok(())
    }
}
