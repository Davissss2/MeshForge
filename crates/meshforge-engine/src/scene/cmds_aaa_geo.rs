// AAA 3D Modeling DSL Commands:
// - `shrinkwrap <src> onto <target> [offset=0.01]`
// - `sculpt_stroke <id> <clay|crease|flatten|pinch|inflate|smooth> "x0,y0,z0;x1,y1,z1;..." [r=0.25 s=0.1 sym=x]`
// - `foliage <id> [@pos] [h=3.5 seed=42 depth=3 canopy=1.1 bark=#5a3e28 leaf=#2e7d32 m=mat]`
// - `cable <id> @p0 -> @p1 [sag=0.25 r=0.03 style=pipe|rope|chain segs=16 m=mat]`
// - `armor_shell <id> from <target> [y=0.4..0.8 offset=0.03 thick=0.025 m=mat]`
// - `bake <low> from <high> [maps=normal,ao,curv res=1024 out=prefix]`

use std::sync::Arc;

use crate::math::Vec3;
use crate::mesh::{
    bake_curvature_rgba, bake_high_to_low_ao_rgba, bake_high_to_low_normal_rgba,
    bake_high_to_low_thickness_rgba, build_projected_decal_mesh, create_armor_shell,
    create_cable_catenary, create_foliage_tree, lscm_uv_unwrap, map_uv_trim_strip,
    sculpt_stroke, shrinkwrap_onto, smart_uv_unwrap,
};
use crate::textures::{encode_png, hex_to_rgb_f32};

use super::eval::parse_vec3;
use super::{SceneEngine, SceneObject};

fn parse_pts_list(s: &str) -> Vec<Vec3> {
    s.split(|c| c == ';' || c == '|')
        .map(|seg| seg.trim())
        .filter(|seg| !seg.is_empty())
        .map(|seg| Vec3::from_arr(parse_vec3(seg)))
        .collect()
}

impl SceneEngine {
    pub(super) fn upsert_custom_mesh(&mut self, id: String, mesh: crate::mesh::Mesh, pos: [f32; 3], mat: String) {
        let key = format!("aaa_{}_{}", id, self.custom_counter);
        self.custom_counter += 1;
        self.custom_meshes.insert(key.clone(), Arc::new(mesh));
        self.state.objects.retain(|o| o.id != id);
        self.state.objects.push(SceneObject {
            id,
            kind: "custom".into(),
            params: vec![key],
            pos,
            rot: [0.0; 3],
            scale: [1.0; 3],
            material: mat,
            parent: None,
            mods: Vec::new(),
            visible: true,
            anim: None,
            rig_attach: None,
            collider: None,
            morphs: Vec::new(),
            is_ref: false,
            face_mats: Vec::new(),
            inverted_hull: false,
        });
    }

    // `shrinkwrap <src> [onto] <target> [offset=0.01]`
    pub(super) fn cmd_shrinkwrap(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: shrinkwrap <src> onto <target> [offset=0.01]".into());
        }
        let src_id = &args[0];
        let (tgt_id, off_idx) = if args.get(1).map(|s| s.eq_ignore_ascii_case("onto") || s.eq_ignore_ascii_case("to")).unwrap_or(false) {
            (args.get(2).ok_or("missing target")?, 3usize)
        } else {
            (&args[1], 2usize)
        };
        let mut offset = 0.01f32;
        for tok in args.get(off_idx..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                if matches!(k, "offset" | "off" | "o") {
                    offset = v.parse().unwrap_or(0.01);
                }
            } else if let Ok(v) = tok.parse::<f32>() {
                offset = v;
            }
        }
        let src = self.state.objects.iter().find(|o| o.id == *src_id).cloned().ok_or("source object not found")?;
        let tgt = self.state.objects.iter().find(|o| o.id == *tgt_id).cloned().ok_or("target object not found")?;
        let mut src_m = (*self.get_object_mesh(&src)).clone();
        let tgt_m = self.get_object_mesh(&tgt);
        let src_wm = self.world_matrix(src_id);
        let tgt_wm = self.world_matrix(tgt_id);
        shrinkwrap_onto(&mut src_m, src_wm, &tgt_m, tgt_wm, offset);

        let key = format!("sw_{}_{}", src.id, self.custom_counter);
        self.custom_counter += 1;
        self.custom_meshes.insert(key.clone(), Arc::new(src_m));
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *src_id) {
            o.kind = "custom".into();
            o.params = vec![key];
            o.mods.clear();
        }
        Ok(())
    }

    // `sculpt_stroke <id> <clay|crease|flatten|pinch|inflate|smooth> "x,y,z;..." [r=0.25 s=0.1 sym=x]`
    pub(super) fn cmd_sculpt_stroke(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 3 {
            return Err("usage: sculpt_stroke <id> <clay|crease|flatten|pinch|inflate|smooth> \"x,y,z;...\" [r=0.25 s=0.1 sym=x]".into());
        }
        let id = &args[0];
        let mode = &args[1];
        let pts = parse_pts_list(&args[2]);
        if pts.is_empty() {
            return Err("sculpt_stroke requires at least one 3D point".into());
        }
        let mut radius = 0.25f32;
        let mut strength = 0.08f32;
        let mut sym_x = false;
        for tok in &args[3..] {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "r" | "radius" => radius = v.parse().unwrap_or(0.25),
                    "s" | "str" | "strength" => strength = v.parse().unwrap_or(0.08),
                    "sym" => sym_x = v.contains('x') || v == "1" || v == "true",
                    _ => {}
                }
            }
        }
        let obj = self.state.objects.iter().find(|o| o.id == *id).cloned().ok_or("object not found")?;
        let mut m = (*self.get_object_mesh(&obj)).clone();
        let inv_wm = self.world_matrix(id).inverse();
        let local_pts: Vec<Vec3> = pts.into_iter().map(|p| inv_wm.transform_point(p)).collect();
        sculpt_stroke(&mut m, mode, &local_pts, radius, strength, sym_x);

        let key = format!("sc_{}_{}", obj.id, self.custom_counter);
        self.custom_counter += 1;
        self.custom_meshes.insert(key.clone(), Arc::new(m));
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *id) {
            o.kind = "custom".into();
            o.params = vec![key];
            o.mods.clear();
        }
        Ok(())
    }

    // `foliage <id> [@pos] [h=3.5 seed=42 depth=3 canopy=1.1 bark=#5a3e28 leaf=#2e7d32 m=mat]`
    pub(super) fn cmd_foliage(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: foliage <id> [@pos] [h=3.5 seed=42 depth=3 canopy=1.1]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut height = 3.5f32;
        let mut seed = 42u64;
        let mut depth = 3u32;
        let mut canopy = 1.1f32;
        let mut bark = hex_to_rgb_f32("#5a3e28");
        let mut leaf = hex_to_rgb_f32("#2e7d32");
        let mut mat = "default".to_string();
        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "h" | "height" => height = v.parse().unwrap_or(3.5),
                    "seed" => seed = v.parse().unwrap_or(42),
                    "depth" | "branches" => depth = v.parse().unwrap_or(3),
                    "canopy" | "c" => canopy = v.parse().unwrap_or(1.1),
                    "bark" => bark = hex_to_rgb_f32(v),
                    "leaf" | "leaves" => leaf = hex_to_rgb_f32(v),
                    "m" | "mat" => mat = v.to_string(),
                    _ => {}
                }
            }
        }
        // Create matte foliage material if user left default so vertex colors shine without plastic sheen
        if mat == "default" {
            let mid = format!("{}_mat", id);
            self.state.materials.entry(mid.clone()).or_insert_with(|| {
                let mut m = super::MaterialDef::default_mat(&mid);
                m.color = "#ffffff".into();
                m.roughness = 0.90;
                m.metallic = 0.0;
                m.sss = 0.45;
                m
            });
            mat = mid;
        }
        let mesh = create_foliage_tree(seed, height, depth, canopy, bark, leaf);
        self.upsert_custom_mesh(id, mesh, pos, mat);
        Ok(())
    }

    /// Universal Layer-1 parametric branching tree + outward-normal alpha foliage cards:
    /// `tree <id> [@pos] [h=4.5 r=0.24 taper=0.66 levels=3 splits=3 spread=36 gnarl=0.22 droop=0.12 roots=4 segs=8 seed=42 canopy=1 cards=48 card_sz=0.9 bend=0.18 nblend=0.85 cross=1 m_bark=.. m_leaf=.. bark=#5a3e28 leaf=#4a9040 leaf2=#88cc66 leaves=13 aspect=0.58 lobes=1]`
    pub(super) fn cmd_tree(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: tree <id> [@pos] [h=4.5 r=0.24 levels=3 splits=3 spread=36 cards=48 m_bark=.. m_leaf=..]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut tp = crate::mesh::TreeParams::default();
        let mut fp = crate::mesh::FoliageClusterParams::default();
        let mut want_canopy = true;
        let mut m_bark: Option<String> = None;
        let mut m_leaf: Option<String> = None;
        let mut bark_hex = "#5a3e28".to_string();
        let mut leaf_c1 = "#2e6b34".to_string();
        let mut leaf_c2 = "#549b46".to_string();
        let mut leaf_c3: Option<String> = None;
        let mut stem_hex: Option<String> = None;
        let mut leaf_atlas: Option<String> = None;
        let mut explicit_atlas_grid = false;
        let mut tex_leaves = 13u32;
        let mut tex_aspect = 0.58f32;
        let mut tex_lobes = 1.0f32;
        let mut tex_serrate = 0.15f32;
        let mut tex_layout = "spiral".to_string();
        let mut tex_sub_twigs = 4u32;
        let mut tex_res = 512u32;

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "h" | "height" => tp.height = v.parse().unwrap_or(tp.height),
                    "r" | "radius" | "r0" => tp.radius = v.parse().unwrap_or(tp.radius),
                    "taper" => tp.taper = v.parse().unwrap_or(tp.taper),
                    "levels" | "depth" => tp.levels = v.parse().unwrap_or(tp.levels),
                    "splits" | "branches" => tp.splits = v.parse().unwrap_or(tp.splits),
                    "spread" | "angle" => tp.spread_deg = v.parse().unwrap_or(tp.spread_deg),
                    "gnarl" | "bend_trunk" => tp.gnarl = v.parse().unwrap_or(tp.gnarl),
                    "droop" => tp.droop = v.parse().unwrap_or(tp.droop),
                    "roots" => tp.roots = v.parse().unwrap_or(tp.roots),
                    "segs" | "radial_segs" => tp.radial_segs = v.parse().unwrap_or(tp.radial_segs),
                    "trunk_frac" | "fork_h" => tp.trunk_frac = v.parse().unwrap_or(tp.trunk_frac),
                    "flare" | "root_flare" => tp.flare = v.parse().unwrap_or(tp.flare),
                    "bark_bump" | "flute" => tp.bark_bump = v.parse().unwrap_or(tp.bark_bump),
                    "up_bias" | "photo" => tp.up_bias = v.parse().unwrap_or(tp.up_bias),
                    "crown_aspect" | "aspect_crown" => tp.crown_aspect = v.parse().unwrap_or(tp.crown_aspect),
                    "seed" => {
                        let s: u64 = v.parse().unwrap_or(42);
                        tp.seed = s;
                        fp.seed = s.wrapping_add(1337);
                    }
                    "canopy" => want_canopy = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "cards" => fp.cards = v.parse().unwrap_or(fp.cards),
                    "card_sz" | "card_size" => {
                        if let Some((a, b)) = v.split_once(',') {
                            fp.card_w = a.parse().unwrap_or(fp.card_w);
                            fp.card_h = b.parse().unwrap_or(fp.card_h);
                        } else if let Ok(s) = v.parse::<f32>() {
                            fp.card_w = s;
                            fp.card_h = s;
                        }
                    }
                    "bend" => fp.bend = v.parse().unwrap_or(fp.bend),
                    "nblend" | "normal_blend" => fp.normal_blend = v.parse().unwrap_or(fp.normal_blend),
                    "cross" => fp.cross = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "double_sided" | "ds" => fp.double_sided = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "leaf_style" | "canopy_style" => fp.leaf_style = v.to_lowercase(),
                    "wind_vcol" | "wind" => fp.wind_vcol = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "cluster_spread" | "cspread" => fp.cluster_spread = v.parse().unwrap_or(fp.cluster_spread),
                    "twig_align" | "align" => fp.twig_align = v.parse().unwrap_or(fp.twig_align),
                    "card_droop" | "leaf_droop" => fp.card_droop = v.parse().unwrap_or(fp.card_droop),
                    "canopy_ao" | "ao" => fp.canopy_ao = v.parse().unwrap_or(fp.canopy_ao),
                    "sun_tint" => fp.sun_tint = v.parse().unwrap_or(fp.sun_tint),
                    "leaf_atlas" | "atlas" | "leaf_tex" => {
                        let cleaned = v.trim().trim_matches('"').trim_matches('\'');
                        if !cleaned.is_empty() {
                            leaf_atlas = Some(cleaned.to_string());
                            if !explicit_atlas_grid {
                                fp.atlas_grid = [2, 2];
                            }
                        }
                    }
                    "atlas_grid" => {
                        let parts: Vec<u32> = v
                            .split(|c: char| c == 'x' || c == 'X' || c == ',')
                            .filter_map(|p| p.trim().parse::<u32>().ok())
                            .collect();
                        if parts.len() >= 2 {
                            fp.atlas_grid = [parts[0].clamp(1, 8), parts[1].clamp(1, 8)];
                            explicit_atlas_grid = true;
                        } else if parts.len() == 1 {
                            let n = parts[0].clamp(1, 8);
                            fp.atlas_grid = [n, n];
                            explicit_atlas_grid = true;
                        }
                    }
                    "ellipsoid_normals" | "proxy_normals" => {
                        fp.ellipsoid_normals = v != "0" && !v.eq_ignore_ascii_case("false");
                    }
                    "m_bark" | "bark_mat" | "m" | "mat" => m_bark = Some(v.to_string()),
                    "m_leaf" | "leaf_mat" => m_leaf = Some(v.to_string()),
                    "bark" => bark_hex = v.to_string(),
                    "leaf" | "c1" => leaf_c1 = v.to_string(),
                    "leaf2" | "c2" => leaf_c2 = v.to_string(),
                    "leaf3" | "c3" => leaf_c3 = Some(v.to_string()),
                    "stem" => stem_hex = Some(v.to_string()),
                    "leaves" => tex_leaves = v.parse().unwrap_or(13),
                    "aspect" => tex_aspect = v.parse().unwrap_or(0.58),
                    "lobes" | "petals" => tex_lobes = v.parse().unwrap_or(1.0),
                    "serrate" => tex_serrate = v.parse().unwrap_or(0.15),
                    "layout" | "phyllotaxis" => tex_layout = v.to_lowercase(),
                    "sub_twigs" | "twigs" => tex_sub_twigs = v.parse().unwrap_or(4),
                    "tex_res" | "res" => tex_res = v.parse().unwrap_or(512).clamp(128, 1024),
                    _ => {}
                }
            }
        }

        let bark_mat = m_bark.unwrap_or_else(|| {
            let mid = format!("{}_bark", id);
            self.state.materials.entry(mid.clone()).or_insert_with(|| {
                let mut m = super::MaterialDef::default_mat(&mid);
                m.color = bark_hex.clone();
                m.roughness = 0.92;
                m.metallic = 0.0;
                m.texture = Some(crate::textures::TextureRecipe::parse(&format!(
                    "bark:{},#2a1c12,s=3,b=0.55,seed={}",
                    bark_hex, tp.seed as i32
                )));
                m
            });
            mid
        });

        let (trunk_mesh, tips) = crate::mesh::build_branch_skeleton(&tp);
        if !want_canopy {
            self.upsert_custom_mesh(id, trunk_mesh, pos, bark_mat);
            return Ok(());
        }

        let leaf_mat = m_leaf.unwrap_or_else(|| {
            let mid = format!("{}_canopy", id);
            self.state.materials.entry(mid.clone()).or_insert_with(|| {
                let mut m = super::MaterialDef::default_mat(&mid);
                m.color = "#ffffff".into();
                m.roughness = if leaf_atlas.is_some() { 0.78 } else { 0.88 };
                m.metallic = 0.0;
                m.sss = 0.55;
                m.blend = "alpha".into();
                m.alpha_cut = [0.35, 0.05];
                let tex_spec = if let Some(ref atlas_path) = leaf_atlas {
                    format!("img:{}", atlas_path)
                } else {
                    let ls = fp.leaf_style.to_lowercase();
                    if matches!(ls.as_str(), "blossom" | "sakura" | "flower") {
                        format!(
                            "blossom_cluster:{},{},seed={},res={}",
                            leaf_c1, leaf_c2, fp.seed as i32, tex_res
                        )
                    } else if matches!(ls.as_str(), "pine" | "needle" | "needles" | "conifer") {
                        format!(
                            "pine_needles:{},{},seed={},res={}",
                            leaf_c1, leaf_c2, fp.seed as i32, tex_res
                        )
                    } else {
                        let mut s = format!(
                            "leaf_card:{},{},leaves={},aspect={:.2},lobes={:.1},serrate={:.2},layout={},sub_twigs={},seed={},res={}",
                            leaf_c1, leaf_c2, tex_leaves, tex_aspect, tex_lobes, tex_serrate, tex_layout, tex_sub_twigs, fp.seed as i32, tex_res
                        );
                        if let Some(ref c3) = leaf_c3 {
                            s.push_str(&format!(",c3={}", c3));
                        }
                        if let Some(ref st) = stem_hex {
                            s.push_str(&format!(",stem={}", st));
                        }
                        s
                    }
                };
                m.texture = Some(crate::textures::TextureRecipe::parse(&tex_spec));
                m
            });
            mid
        });

        let canopy_mesh = crate::mesh::build_foliage_cards(&fp, Some(&tips));
        let trunk_id = format!("{}_trunk", id);
        let canopy_id = format!("{}_canopy", id);
        self.upsert_custom_mesh(trunk_id.clone(), trunk_mesh, pos, bark_mat);
        self.upsert_custom_mesh(canopy_id.clone(), canopy_mesh, pos, leaf_mat);
        if let Some(co) = self.state.objects.iter_mut().find(|o| o.id == canopy_id) {
            co.parent = Some(trunk_id);
            co.pos = [0.0, 0.0, 0.0];
        }
        Ok(())
    }

    /// Universal Layer-1 standalone foliage card cluster (`foliage_cluster <id> [@pos] [cards=32 card_sz=0.85 r=1.4,1.0,1.4 bend=0.18 nblend=0.85 cross=1 seed=42 m=mat]`).
    pub(super) fn cmd_foliage_cluster(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: foliage_cluster <id> [@pos] [cards=32 card_sz=0.85 r=1.4,1.0,1.4 m=mat]")?.clone();
        let mut pos = [0.0f32; 3];
        let mut fp = crate::mesh::FoliageClusterParams::default();
        fp.cards = 32;
        let mut mat: Option<String> = None;
        let mut c1 = "#2e6b34".to_string();
        let mut c2 = "#549b46".to_string();
        let mut c3_opt: Option<String> = None;
        let mut leaf_atlas: Option<String> = None;
        let mut explicit_atlas_grid = false;
        let mut tex_leaves = 13u32;
        let mut tex_aspect = 0.58f32;
        let mut tex_lobes = 1.0f32;
        let mut tex_serrate = 0.15f32;
        let mut tex_layout = "spiral".to_string();
        let mut tex_res = 512u32;

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = self.resolve_pos_expr(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "cards" | "n" => fp.cards = v.parse().unwrap_or(fp.cards),
                    "card_sz" | "card_size" | "sz" => {
                        if let Some((a, b)) = v.split_once(',') {
                            fp.card_w = a.parse().unwrap_or(fp.card_w);
                            fp.card_h = b.parse().unwrap_or(fp.card_h);
                        } else if let Ok(s) = v.parse::<f32>() {
                            fp.card_w = s;
                            fp.card_h = s;
                        }
                    }
                    "r" | "spread" => {
                        let vals: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                        if vals.len() == 1 {
                            fp.spread = [vals[0], vals[0] * 0.72, vals[0]];
                        } else if vals.len() >= 3 {
                            fp.spread = [vals[0], vals[1], vals[2]];
                        }
                    }
                    "bend" => fp.bend = v.parse().unwrap_or(fp.bend),
                    "nblend" | "normal_blend" => fp.normal_blend = v.parse().unwrap_or(fp.normal_blend),
                    "cross" => fp.cross = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "double_sided" | "ds" => fp.double_sided = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "leaf_style" | "canopy_style" => fp.leaf_style = v.to_lowercase(),
                    "wind_vcol" | "wind" => fp.wind_vcol = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "canopy_ao" | "ao" => fp.canopy_ao = v.parse().unwrap_or(fp.canopy_ao),
                    "sun_tint" => fp.sun_tint = v.parse().unwrap_or(fp.sun_tint),
                    "leaf_atlas" | "atlas" | "leaf_tex" => {
                        let cleaned = v.trim().trim_matches('"').trim_matches('\'');
                        if !cleaned.is_empty() {
                            leaf_atlas = Some(cleaned.to_string());
                            if !explicit_atlas_grid {
                                fp.atlas_grid = [2, 2];
                            }
                        }
                    }
                    "atlas_grid" => {
                        let parts: Vec<u32> = v
                            .split(|c: char| c == 'x' || c == 'X' || c == ',')
                            .filter_map(|p| p.trim().parse::<u32>().ok())
                            .collect();
                        if parts.len() >= 2 {
                            fp.atlas_grid = [parts[0].clamp(1, 8), parts[1].clamp(1, 8)];
                            explicit_atlas_grid = true;
                        } else if parts.len() == 1 {
                            let n = parts[0].clamp(1, 8);
                            fp.atlas_grid = [n, n];
                            explicit_atlas_grid = true;
                        }
                    }
                    "seed" => fp.seed = v.parse().unwrap_or(42),
                    "m" | "mat" => mat = Some(v.to_string()),
                    "c1" | "leaf" => c1 = v.to_string(),
                    "c2" | "leaf2" => c2 = v.to_string(),
                    "c3" | "leaf3" => c3_opt = Some(v.to_string()),
                    "leaves" => tex_leaves = v.parse().unwrap_or(13),
                    "aspect" => tex_aspect = v.parse().unwrap_or(0.58),
                    "lobes" | "petals" => tex_lobes = v.parse().unwrap_or(1.0),
                    "serrate" => tex_serrate = v.parse().unwrap_or(0.15),
                    "layout" | "phyllotaxis" => tex_layout = v.to_lowercase(),
                    "tex_res" | "res" => tex_res = v.parse().unwrap_or(512).clamp(128, 1024),
                    _ => {}
                }
            }
        }
        let leaf_mat = mat.unwrap_or_else(|| {
            let mid = format!("{}_mat", id);
            self.state.materials.entry(mid.clone()).or_insert_with(|| {
                let mut m = super::MaterialDef::default_mat(&mid);
                m.color = "#ffffff".into();
                m.roughness = if leaf_atlas.is_some() { 0.78 } else { 0.88 };
                m.metallic = 0.0;
                m.sss = 0.55;
                m.blend = "alpha".into();
                m.alpha_cut = [0.35, 0.05];
                let ts = if let Some(ref atlas_path) = leaf_atlas {
                    format!("img:{}", atlas_path)
                } else {
                    let mut s = format!(
                        "leaf_card:{},{},leaves={},aspect={:.2},lobes={:.1},serrate={:.2},layout={},seed={},res={}",
                        c1, c2, tex_leaves, tex_aspect, tex_lobes, tex_serrate, tex_layout, fp.seed as i32, tex_res
                    );
                    if let Some(ref c3) = c3_opt {
                        s.push_str(&format!(",c3={}", c3));
                    }
                    s
                };
                m.texture = Some(crate::textures::TextureRecipe::parse(&ts));
                m
            });
            mid
        });
        let mesh = crate::mesh::build_foliage_cards(&fp, None);
        self.upsert_custom_mesh(id, mesh, pos, leaf_mat);
        Ok(())
    }

    // `cable <id> @p0 -> @p1 [sag=0.25 r=0.03 style=pipe|rope|chain segs=16 m=mat]`
    pub(super) fn cmd_cable(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 3 {
            return Err("usage: cable <id> @p0 -> @p1 [sag=0.25 r=0.03 style=pipe|rope|chain]".into());
        }
        let id = args[0].clone();
        let mut pts: Vec<[f32; 3]> = Vec::new();
        let mut sag = 0.25f32;
        let mut r = 0.03f32;
        let mut style = "pipe".to_string();
        let mut segs = 16u32;
        let mut mat = "default".to_string();
        for tok in &args[1..] {
            if tok == "->" || tok == "to" { continue; }
            if let Some(rest) = tok.strip_prefix('@') {
                pts.push(self.resolve_pos_expr(rest));
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "sag" | "drop" => sag = v.parse().unwrap_or(0.25),
                    "r" | "radius" => r = v.parse().unwrap_or(0.03),
                    "style" | "kind" => style = v.to_lowercase(),
                    "segs" | "seg" => segs = v.parse().unwrap_or(16),
                    "m" | "mat" => mat = v.to_string(),
                    _ => {}
                }
            } else if pts.len() < 2 && tok.contains(',') {
                pts.push(self.resolve_pos_expr(tok));
            }
        }
        if pts.len() < 2 {
            return Err("cable requires two endpoints `@p0 -> @p1`".into());
        }
        let p0 = Vec3::from_arr(pts[0]);
        let p1 = Vec3::from_arr(pts[1]);
        let mesh = create_cable_catenary(p0, p1, sag, r, &style, segs);
        self.upsert_custom_mesh(id, mesh, [0.0; 3], mat);
        Ok(())
    }

    // `armor_shell <id> [from] <target> [y=0.4..0.8 offset=0.03 thick=0.025 m=mat]`
    pub(super) fn cmd_armor_shell(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: armor_shell <id> from <target> [y=0.4..0.8 offset=0.03 thick=0.025 m=mat]".into());
        }
        let id = args[0].clone();
        let (tgt_id, off_idx) = if args.get(1).map(|s| s.eq_ignore_ascii_case("from") || s.eq_ignore_ascii_case("on")).unwrap_or(false) {
            (args.get(2).ok_or("missing target")?, 3usize)
        } else {
            (&args[1], 2usize)
        };
        let mut y_lo = 0.35f32;
        let mut y_hi = 0.85f32;
        let mut offset = 0.025f32;
        let mut thick = 0.02f32;
        let mut mat = "default".to_string();
        for tok in args.get(off_idx..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "y" | "band" => {
                        let sep = if v.contains("..") { ".." } else { "," };
                        if let Some((a, b)) = v.split_once(sep) {
                            y_lo = a.parse().unwrap_or(0.35);
                            y_hi = b.parse().unwrap_or(0.85);
                        }
                    }
                    "offset" | "off" => offset = v.parse().unwrap_or(0.025),
                    "thick" | "t" => thick = v.parse().unwrap_or(0.02),
                    "m" | "mat" => mat = v.to_string(),
                    _ => {}
                }
            }
        }
        let tgt = self.state.objects.iter().find(|o| o.id == *tgt_id).cloned().ok_or("target object not found")?;
        let tgt_m = self.get_object_mesh(&tgt);
        let tgt_wm = self.world_matrix(tgt_id);
        let mesh = create_armor_shell(&tgt_m, tgt_wm, y_lo, y_hi, offset, thick);
        self.upsert_custom_mesh(id, mesh, [0.0; 3], mat);
        Ok(())
    }

    /// Blender-style normal/winding operations:
    /// `normals <obj|pat|all> outside|inside|flip` (aliases: `recalc_outside <pat>`, `flip_normals <pat>`).
    pub(super) fn cmd_normals(&mut self, cmd: &str, args: &[String]) -> Result<(), String> {
        let pat = args
            .first()
            .ok_or("usage: normals <obj|pat|all> [outside|inside|flip]")?;
        let default_mode = match cmd {
            "flip_normals" => "flip",
            _ => "outside",
        };
        let mode = args.get(1).map(|s| s.to_lowercase()).unwrap_or_else(|| default_mode.into());
        let idxs = self.matching_indices(pat);
        if idxs.is_empty() {
            return Err(format!("normals target '{}' not found", pat));
        }
        let mod_spec = match mode.as_str() {
            "in" | "inside" | "recalc_inside" => "recalc_inside",
            "flip" | "invert" | "reverse" => "flip_normals",
            _ => "recalc_outside",
        };
        for oi in idxs {
            let obj = &mut self.state.objects[oi];
            obj.mods.retain(|m| !matches!(m.as_str(), "recalc_outside" | "recalc_inside" | "flip_normals"));
            obj.mods.push(mod_spec.to_string());
        }
        Ok(())
    }

    // `uv <obj|pat> lscm [angle=66]` | `uv <obj|pat> trim <idx>/<count> [horiz=1]`
    pub(super) fn cmd_uv(&mut self, args: &[String]) -> Result<(), String> {
        let pat = args
            .first()
            .ok_or("usage: uv <obj|pat> lscm [angle=66] | uv <obj|pat> trim <idx>/<count> [horiz=1]")?;
        let mode = args
            .get(1)
            .ok_or("missing uv mode: lscm | trim")?
            .to_lowercase();
        let idxs = self.matching_indices(pat);
        if idxs.is_empty() {
            return Err(format!("uv target '{}' not found", pat));
        }
        match mode.as_str() {
            "lscm" | "conformal" | "unwrap" => {
                let mut angle = 66.0f32;
                for tok in args.get(2..).unwrap_or(&[]) {
                    if let Some((k, v)) = tok.split_once('=') {
                        if k.eq_ignore_ascii_case("angle") || k.eq_ignore_ascii_case("a") {
                            angle = v.parse::<f32>().unwrap_or(66.0).clamp(15.0, 120.0);
                        }
                    } else if let Ok(v) = tok.parse::<f32>() {
                        angle = v.clamp(15.0, 120.0);
                    }
                }
                for oi in idxs {
                    let obj_snap = self.state.objects[oi].clone();
                    let mut m = (*self.get_object_mesh(&obj_snap)).clone();
                    if m.positions.is_empty() { continue; }
                    lscm_uv_unwrap(&mut m, angle);
                    let key = format!("uv_{}_{}", obj_snap.id, self.custom_counter);
                    self.custom_counter += 1;
                    self.custom_meshes.insert(key.clone(), Arc::new(m));
                    let obj = &mut self.state.objects[oi];
                    obj.kind = "custom".into();
                    obj.params = vec![key];
                    obj.mods.clear();
                }
                Ok(())
            }
            "trim" | "strip" => {
                let mut strip_idx = 0usize;
                let mut strip_count = 4usize;
                let mut horiz = true;
                for tok in args.get(2..).unwrap_or(&[]) {
                    if let Some((a, b)) = tok.split_once('/') {
                        strip_idx = a.parse::<usize>().unwrap_or(0);
                        strip_count = b.parse::<usize>().unwrap_or(4).max(1);
                    } else if let Some((k, v)) = tok.split_once('=') {
                        match k.to_lowercase().as_str() {
                            "idx" | "strip" | "i" => strip_idx = v.parse::<usize>().unwrap_or(0),
                            "count" | "n" => strip_count = v.parse::<usize>().unwrap_or(4).max(1),
                            "horiz" | "h" | "horizontal" => horiz = v != "0" && !v.eq_ignore_ascii_case("false"),
                            "vert" | "v" | "vertical" => horiz = !(v != "0" && !v.eq_ignore_ascii_case("false")),
                            _ => {}
                        }
                    }
                }
                for oi in idxs {
                    let obj_snap = self.state.objects[oi].clone();
                    let mut m = (*self.get_object_mesh(&obj_snap)).clone();
                    if m.positions.is_empty() { continue; }
                    map_uv_trim_strip(&mut m, strip_idx, strip_count, horiz);
                    let key = format!("trim_{}_{}", obj_snap.id, self.custom_counter);
                    self.custom_counter += 1;
                    self.custom_meshes.insert(key.clone(), Arc::new(m));
                    let obj = &mut self.state.objects[oi];
                    obj.kind = "custom".into();
                    obj.params = vec![key];
                    obj.mods.clear();
                }
                Ok(())
            }
            "box_world" | "triplanar_world" | "world" => {
                let mut studs = 10.0f32;
                for tok in args.get(2..).unwrap_or(&[]) {
                    if let Some((k, v)) = tok.split_once('=') {
                        if matches!(k.to_lowercase().as_str(), "studs" | "tile" | "scale" | "size") {
                            studs = v.parse::<f32>().unwrap_or(10.0).clamp(0.1, 256.0);
                        }
                    } else if let Ok(v) = tok.parse::<f32>() {
                        studs = v.clamp(0.1, 256.0);
                    }
                }
                let u_scale = self.studs_scale();
                for oi in idxs {
                    let obj_snap = self.state.objects[oi].clone();
                    let wm = self.rest_world_matrix(&obj_snap.id);
                    let mut m = (*self.get_object_mesh(&obj_snap)).clone();
                    if m.positions.is_empty() { continue; }
                    m.project_uv_world(studs, Some(&wm), u_scale);
                    let key = format!("uv_world_{}_{}", obj_snap.id, self.custom_counter);
                    self.custom_counter += 1;
                    self.custom_meshes.insert(key.clone(), Arc::new(m));
                    let obj = &mut self.state.objects[oi];
                    obj.kind = "custom".into();
                    obj.params = vec![key];
                    obj.mods.clear();
                }
                Ok(())
            }
            _ => Err(format!("unknown uv mode '{}' (use lscm | trim | box_world)", mode)),
        }
    }

    // `decal <id> on <target> dir=nx,ny,nz [size=0.5 off=0.005 mat=default]`
    pub(super) fn cmd_decal(&mut self, args: &[String]) -> Result<(), String> {
        let id = args
            .first()
            .ok_or("usage: decal <id> on <target> dir=nx,ny,nz [size=0.5 off=0.005 mat=default]")?
            .clone();
        let mut idx = 1usize;
        if args.get(idx).map(|s| s.eq_ignore_ascii_case("on") || s.eq_ignore_ascii_case("onto")).unwrap_or(false) {
            idx += 1;
        }
        let target_id = args
            .get(idx)
            .ok_or("usage: decal <id> on <target> dir=nx,ny,nz [size=0.5 off=0.005 mat=default]")?
            .clone();
        idx += 1;
        let mut dir_out = Vec3::new(0.0, 0.0, 1.0);
        let mut size = 0.5f32;
        let mut offset = 0.005f32;
        let mut mat = "default".to_string();
        let mut explicit_origin: Option<Vec3> = None;
        for tok in args.get(idx..).unwrap_or(&[]) {
            if let Some(rest) = tok.strip_prefix('@') {
                explicit_origin = Some(Vec3::from_arr(self.resolve_pos_expr(rest)));
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "dir" | "d" | "n" | "normal" => dir_out = Vec3::from_arr(parse_vec3(v)),
                    "size" | "s" => size = v.parse::<f32>().unwrap_or(0.5).clamp(0.02, 20.0),
                    "off" | "offset" => offset = v.parse::<f32>().unwrap_or(0.005).clamp(0.0, 0.5),
                    "m" | "mat" => mat = v.to_string(),
                    _ => {}
                }
            }
        }
        if mat.starts_with('#') {
            let mid = format!("decal_mat_{}", id);
            let mut mdef = super::MaterialDef::default_mat(&mid);
            mdef.color = mat;
            self.state.materials.insert(mid.clone(), mdef);
            mat = mid;
        }
        let tgt_obj = self
            .state
            .objects
            .iter()
            .find(|o| o.id == target_id)
            .cloned()
            .ok_or_else(|| format!("decal target '{}' not found", target_id))?;
        let tgt_mesh = self.get_object_mesh(&tgt_obj);
        let tgt_wm = self.world_matrix(&target_id);
        let (mn, mx) = super::cmds_ai::obj_world_aabb(self, &target_id)
            .ok_or_else(|| format!("decal target '{}' has no bounds", target_id))?;
        let center = (mn + mx) * 0.5;
        let radius = ((mx - mn).len() * 0.5).max(0.1);
        let d_norm = if dir_out.len() > 1e-5 { dir_out.norm() } else { Vec3::new(0.0, 0.0, 1.0) };
        let origin = explicit_origin.unwrap_or_else(|| center + d_norm * (radius * 2.5 + 0.5));
        let ray_dir = d_norm * -1.0;
        let decal_mesh = build_projected_decal_mesh(&tgt_mesh, tgt_wm, origin, ray_dir, size, offset);
        if decal_mesh.positions.is_empty() {
            return Err(format!("decal projection missed target '{}'", target_id));
        }
        self.upsert_custom_mesh(id, decal_mesh, [0.0; 3], mat);
        Ok(())
    }

    // `bake <low> [from <high>] [maps=normal,ao,curv,thickness res=512 samples=32 out=baked]`
    pub(super) fn cmd_bake(&mut self, args: &[String]) -> Result<(), String> {
        let low_id = args.first().ok_or("usage: bake <low> [from <high>] [maps=normal,ao,curv,thickness res=512 samples=32 out=prefix]")?;
        let mut high_id: Option<String> = None;
        let mut maps = "normal,ao,curv".to_string();
        let mut res = 512u32;
        let mut samples = 32u32;
        let mut out_prefix = format!("{}_bake", low_id);
        let mut i = 1;
        while i < args.len() {
            if args[i].eq_ignore_ascii_case("from") {
                i += 1;
                if let Some(h) = args.get(i) { high_id = Some(h.clone()); }
            } else if let Some((k, v)) = args[i].split_once('=') {
                match k.to_lowercase().as_str() {
                    "maps" => maps = v.to_lowercase(),
                    "res" | "size" => res = v.parse::<u32>().unwrap_or(512).clamp(128, 2048),
                    "samples" | "spp" => samples = v.parse::<u32>().unwrap_or(32).clamp(4, 256),
                    "out" | "prefix" => out_prefix = v.to_string(),
                    "high" => high_id = Some(v.to_string()),
                    _ => {}
                }
            }
            i += 1;
        }
        let low_obj = self.state.objects.iter().find(|o| o.id == *low_id).cloned().ok_or("low object not found")?;
        let mut low_m = (*self.get_object_mesh(&low_obj)).clone();
        if low_m.uvs.len() != low_m.positions.len() {
            smart_uv_unwrap(&mut low_m, 66.0, 0.008);
        }
        let (high_m, high_wm) = if let Some(ref hid) = high_id {
            let ho = self.state.objects.iter().find(|o| o.id == *hid).cloned().ok_or("high object not found")?;
            ((*self.get_object_mesh(&ho)).clone(), self.world_matrix(hid))
        } else {
            (low_m.clone(), self.world_matrix(low_id))
        };
        let mut low_w = low_m.clone();
        low_w.transform(self.world_matrix(low_id));
        if maps.contains("normal") {
            let mut high_w = high_m.clone();
            high_w.transform(high_wm);
            let rgba = bake_high_to_low_normal_rgba(&low_w, &high_w, res, 0.15);
            let p = format!("{}_normal.png", out_prefix);
            crate::fs_util::ensure_parent_dir(&p);
            std::fs::write(&p, encode_png(res, res, &rgba)).map_err(|e| e.to_string())?;
        }
        if maps.contains("ao") {
            let rgba = bake_high_to_low_ao_rgba(&low_w, &high_m, high_wm, res, samples);
            let p = format!("{}_ao.png", out_prefix);
            crate::fs_util::ensure_parent_dir(&p);
            std::fs::write(&p, encode_png(res, res, &rgba)).map_err(|e| e.to_string())?;
        }
        if maps.contains("thickness") || maps.contains("thick") || maps.contains("sss") {
            let rgba = bake_high_to_low_thickness_rgba(&low_w, &high_m, high_wm, res, samples);
            let p = format!("{}_thickness.png", out_prefix);
            crate::fs_util::ensure_parent_dir(&p);
            std::fs::write(&p, encode_png(res, res, &rgba)).map_err(|e| e.to_string())?;
        }
        if maps.contains("curv") {
            let rgba = bake_curvature_rgba(&low_m, res);
            let p = format!("{}_curv.png", out_prefix);
            crate::fs_util::ensure_parent_dir(&p);
            std::fs::write(&p, encode_png(res, res, &rgba)).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}
