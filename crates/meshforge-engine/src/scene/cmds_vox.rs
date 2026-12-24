// Multi-Color Unified Voxelizer (`vox_merge`), Direct Voxel Grid Sculpting
// (`vox_grid`, `vox_add`, `vox_carve`, `vox_paint`, `vox_mirror`, `vox_rebuild`),
// and 2D Pixel-Art Emblem Stamping (`vox_stamp`).

use std::collections::HashMap;
use std::sync::Arc;

use crate::math::{Mat4, Vec3};
use crate::mesh::{
    lego_merge_colored, parse_stud_mask, vox_merge_colored_ex, vox_merge_split_pbr,
    vox_rasterize_cells, vox_stamp_pattern, LegoMergeOpts, Mesh, VoxelCell, VoxelGrid,
    VoxelMergeOpts,
};
use crate::textures::hex_to_rgb_f32;
use super::eval::{parse_scale3, parse_vec3};
use super::{MaterialDef, SceneEngine, SceneObject};

#[allow(dead_code)]
#[allow(dead_code)]
fn rgb_to_hex(rgb: [f32; 3]) -> String {
    let r = (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", r, g, b)
}

impl SceneEngine {
    pub(super) fn cmd_vox_merge(&mut self, args: &[String]) -> Result<(), String> {
        // Usage: vox_merge <newId> <pat1,pat2|*> [cell=0.05] [ao=0.52] [jitter=0.03]
        //        [solid=0|1] [greedy=1|0] [bevel=0..0.2] [split=0|1] [r=0.58] [m=0.10] [seed=7] [mat=<id>]
        if args.len() < 2 {
            return Err("usage: vox_merge <newId> <pat1,pat2|*> [cell=0.05] [ao=0.52] [solid=1] [greedy=1] [bevel=0.08] [split=1]".into());
        }
        let new_id = args[0].clone();
        let mut pats: Vec<String> = Vec::new();
        let mut opts = VoxelMergeOpts::default();
        let mut rough = 0.58f32;
        let mut metal = 0.10f32;
        let mut split_pbr = false;
        let mut mat_override: Option<String> = None;

        for a in &args[1..] {
            if let Some((k, v)) = a.split_once('=') {
                match k.to_lowercase().as_str() {
                    "cell" | "c" | "size" => opts.cell_size = v.parse().unwrap_or(opts.cell_size),
                    "ao" => opts.ao_strength = v.parse().unwrap_or(opts.ao_strength),
                    "jitter" | "jit" | "j" => opts.jitter = v.parse().unwrap_or(opts.jitter),
                    "solid" | "fill" => opts.solid_fill = v == "1" || v.eq_ignore_ascii_case("true"),
                    "greedy" | "g" => opts.greedy = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "bevel" | "bev" => opts.bevel = v.parse().unwrap_or(0.0),
                    "split" | "pbr" | "split_pbr" => split_pbr = v == "1" || v.eq_ignore_ascii_case("true"),
                    "max" | "max_cells" => opts.max_cells = v.parse().unwrap_or(opts.max_cells),
                    "r" | "rough" => rough = v.parse().unwrap_or(rough),
                    "m" | "metal" => metal = v.parse().unwrap_or(metal),
                    "seed" => opts.seed = v.parse().unwrap_or(opts.seed),
                    "mat" => mat_override = Some(v.to_string()),
                    _ => {}
                }
            } else {
                for s in a.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                    pats.push(s.to_string());
                }
            }
        }
        if pats.is_empty() {
            pats.push("*".into());
        }

        let mut matched: Vec<String> = Vec::new();
        let mut sources: Vec<(Mesh, [f32; 3], f32, f32, bool)> = Vec::new();
        let snapshot: Vec<SceneObject> = self.state.objects.clone();
        for o in &snapshot {
            if o.is_ref || !o.visible { continue; }
            let hit = pats.iter().any(|p| {
                if p == "*" || p == "all" {
                    true
                } else if let Some(pref) = p.strip_suffix('*') {
                    o.id.starts_with(pref)
                } else {
                    o.id == *p
                }
            });
            if !hit { continue; }
            let m_arc = self.get_object_mesh(o);
            if m_arc.positions.is_empty() { continue; }
            let mut m = (*m_arc).clone();
            m.transform(self.world_matrix(&o.id));
            let mat_def = self.state.materials.get(&o.material);
            let is_em = mat_def.map(|md| md.emissive_intensity >= 0.8 && md.emissive != "#000000").unwrap_or(false);
            let hex = if is_em {
                mat_def.map(|md| md.emissive.as_str()).unwrap_or("#ffffff")
            } else {
                mat_def.map(|md| md.color.as_str()).unwrap_or("#c8ccd4")
            };
            let mut rgb = hex_to_rgb_f32(hex);
            if is_em {
                rgb = [rgb[0] * 1.45, rgb[1] * 1.45, rgb[2] * 1.45];
            }
            let r_m = mat_def.map(|md| md.roughness).unwrap_or(rough);
            let m_m = mat_def.map(|md| md.metallic).unwrap_or(metal);
            sources.push((m, rgb, r_m, m_m, is_em));
            matched.push(o.id.clone());
        }
        if sources.is_empty() {
            return Err("vox_merge: no visible mesh objects matched".into());
        }

        if split_pbr {
            let (buckets, cells, used_cs) = vox_merge_split_pbr(&sources, opts);
            if buckets.is_empty() {
                return Err("vox_merge produced empty mesh".into());
            }
            // Compute shared world bounding center across all PBR buckets
            let mut gmn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
            let mut gmx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
            for b in &buckets {
                let (mn, mx) = b.mesh.bounds();
                gmn = gmn.min(mn);
                gmx = gmx.max(mx);
            }
            let center = (gmn + gmx) * 0.5;
            self.voxel_grids.insert(new_id.clone(), Arc::new(VoxelGrid::from_cells(used_cs, cells)));
            self.state.objects.retain(|o| !matched.contains(&o.id) && o.id != new_id && !o.id.starts_with(&format!("{}_", new_id)));
            // Parent pivot holding all split PBR voxel buckets!
            self.state.objects.push(SceneObject {
                id: new_id.clone(),
                kind: "pivot".into(),
                params: Vec::new(),
                pos: center.to_arr(),
                rot: [0.0; 3],
                scale: [1.0; 3],
                material: "default".into(),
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
            for mut b in buckets {
                b.mesh.transform(Mat4::from_trs([-center.x, -center.y, -center.z], [0.0; 3], [1.0; 3]));
                let ckey = self.register_custom_mesh(b.mesh);
                let sub_id = format!("{}_{}", new_id, b.suffix);
                let mat_id = format!("vox_{}", sub_id);
                let mut md = MaterialDef::default_mat(&mat_id);
                md.color = "#ffffff".into();
                md.roughness = b.roughness;
                md.metallic = b.metallic;
                if b.is_emissive {
                    md.emissive = "#ffffff".into();
                    md.emissive_intensity = 2.6;
                    md.bloom = 0.65;
                }
                self.state.materials.insert(mat_id.clone(), md);
                self.state.objects.push(SceneObject {
                    id: sub_id,
                    kind: "custom".into(),
                    params: vec![ckey],
                    pos: [0.0; 3],
                    rot: [0.0; 3],
                    scale: [1.0; 3],
                    material: mat_id,
                    parent: Some(new_id.clone()),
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
        } else {
            let (mut merged, cells, used_cs) = vox_merge_colored_ex(&sources, opts);
            if merged.positions.is_empty() {
                return Err("vox_merge produced empty mesh".into());
            }
            let (mn, mx) = merged.bounds();
            let center = (mn + mx) * 0.5;
            merged.transform(Mat4::from_trs([-center.x, -center.y, -center.z], [0.0; 3], [1.0; 3]));
            let ckey = self.register_custom_mesh(merged);
            self.voxel_grids.insert(new_id.clone(), Arc::new(VoxelGrid::from_cells(used_cs, cells)));

            let mat_id = mat_override.unwrap_or_else(|| format!("vox_{}", new_id));
            self.state.materials.entry(mat_id.clone()).or_insert_with(|| {
                let mut md = MaterialDef::default_mat(&mat_id);
                md.color = "#ffffff".into();
                md.roughness = rough.clamp(0.05, 1.0);
                md.metallic = metal.clamp(0.0, 1.0);
                md
            });

            self.state.objects.retain(|o| !matched.contains(&o.id) && o.id != new_id);
            self.state.objects.push(SceneObject {
                id: new_id,
                kind: "custom".into(),
                params: vec![ckey],
                pos: center.to_arr(),
                rot: [0.0; 3],
                scale: [1.0; 3],
                material: mat_id,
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
        if let Ok(mut cache) = self.mesh_cache.lock() {
            cache.map.clear();
        }
        Ok(())
    }

    pub(super) fn cmd_vox_stamp(&mut self, args: &[String]) -> Result<(), String> {
        // Usage: vox_stamp <objId> <front|back|left|right|top|both_z> <G=#f0c038,C=#50f0ff> <row0|row1|...> [pad=0.06]
        if args.len() < 4 {
            return Err("usage: vox_stamp <objId> <front|back|left|right|top|both_z> <palette> <rows> [pad=0.06]".into());
        }
        let obj_id = &args[0];
        let face = &args[1];
        let palette = &args[2];
        let mut pad = 0.06f32;
        let mut rows_owned: Vec<String> = Vec::new();
        for a in &args[3..] {
            if let Some((k, v)) = a.split_once('=') {
                if k == "pad" || k == "margin" {
                    pad = v.parse().unwrap_or(pad);
                    continue;
                }
            }
            if a.contains('|') {
                for r in a.split('|') {
                    if !r.is_empty() { rows_owned.push(r.to_string()); }
                }
            } else {
                rows_owned.push(a.clone());
            }
        }

        // Fast-path: if object has a live VoxelGrid, stamp directly on the voxel cells & rebuild with Greedy Meshing!
        if let Some(grid_arc) = self.voxel_grids.get(obj_id).cloned() {
            let mut pal: HashMap<char, [f32; 3]> = HashMap::new();
            for entry in palette.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                if let Some((k, hex)) = entry.split_once('=') {
                    if let Some(ch) = k.trim().chars().next() {
                        pal.insert(ch, hex_to_rgb_f32(hex.trim()));
                    }
                }
            }
            if !pal.is_empty() {
                let mut grid = (*grid_arc).clone();
                let row_refs: Vec<&str> = rows_owned.iter().map(|s| s.as_str()).collect();
                grid.stamp_cells(face, &pal, &row_refs, pad);
                let mut mesh = grid.to_mesh(VoxelMergeOpts {
                    cell_size: grid.cell_size,
                    ao_strength: 0.48,
                    jitter: 0.02,
                    seed: 7,
                    solid_fill: false,
                    greedy: true,
                    bevel: 0.0,
                    max_cells: 60_000,
                });
                if !mesh.positions.is_empty() {
                    let (mn, mx) = mesh.bounds();
                    let center = (mn + mx) * 0.5;
                    mesh.transform(Mat4::from_trs([-center.x, -center.y, -center.z], [0.0; 3], [1.0; 3]));
                    let ckey = self.register_custom_mesh(mesh);
                    self.voxel_grids.insert(obj_id.clone(), Arc::new(grid));
                    if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *obj_id) {
                        o.kind = "custom".into();
                        o.params = vec![ckey];
                        o.mods.clear();
                    }
                    if let Ok(mut cache) = self.mesh_cache.lock() {
                        cache.map.clear();
                    }
                    return Ok(());
                }
            }
        }

        let obj = self.state.objects.iter().find(|o| o.id == *obj_id)
            .ok_or_else(|| format!("vox_stamp: object '{}' not found", obj_id))?.clone();
        let mut mesh = (*self.get_object_mesh(&obj)).clone();
        if mesh.colors.len() != mesh.positions.len() {
            let hex = self.state.materials.get(&obj.material).map(|m| m.color.as_str()).unwrap_or("#ffffff");
            let rgb = hex_to_rgb_f32(hex);
            mesh.colors = vec![[rgb[0], rgb[1], rgb[2], 1.0]; mesh.positions.len()];
            let mid = format!("vox_{}", obj_id);
            let mut md = self.state.materials.get(&obj.material).cloned().unwrap_or_else(|| MaterialDef::default_mat(&mid));
            md.id = mid.clone();
            md.color = "#ffffff".into();
            self.state.materials.insert(mid.clone(), md);
            if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *obj_id) {
                o.material = mid;
            }
        }
        let row_refs: Vec<&str> = rows_owned.iter().map(|s| s.as_str()).collect();
        let _painted = vox_stamp_pattern(&mut mesh, face, palette, &row_refs, pad)?;
        let ckey = self.register_custom_mesh(mesh);
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *obj_id) {
            o.kind = "custom".into();
            o.params = vec![ckey];
            o.mods.clear();
        }
        if let Ok(mut cache) = self.mesh_cache.lock() {
            cache.map.clear();
        }
        Ok(())
    }

    fn rebuild_voxel_grid_obj(&mut self, id: &str, opts: VoxelMergeOpts) -> Result<(), String> {
        let grid = self.voxel_grids.get(id).cloned().ok_or_else(|| format!("voxel grid '{}' not found", id))?;
        let mut mesh = grid.to_mesh(opts);
        let center = if mesh.positions.is_empty() {
            Vec3::ZERO
        } else {
            let (mn, mx) = mesh.bounds();
            let c = (mn + mx) * 0.5;
            mesh.transform(Mat4::from_trs([-c.x, -c.y, -c.z], [0.0; 3], [1.0; 3]));
            c
        };
        let ckey = self.register_custom_mesh(mesh);
        let mat_id = format!("vox_{}", id);
        self.state.materials.entry(mat_id.clone()).or_insert_with(|| {
            let mut md = MaterialDef::default_mat(&mat_id);
            md.color = "#ffffff".into();
            md.roughness = 0.48;
            md.metallic = 0.15;
            md
        });
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == id) {
            o.kind = "custom".into();
            o.params = vec![ckey];
            o.pos = center.to_arr();
            o.mods.clear();
        } else {
            self.state.objects.push(SceneObject {
                id: id.to_string(),
                kind: "custom".into(),
                params: vec![ckey],
                pos: center.to_arr(),
                rot: [0.0; 3],
                scale: [1.0; 3],
                material: mat_id,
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
        if let Ok(mut cache) = self.mesh_cache.lock() {
            cache.map.clear();
        }
        Ok(())
    }

    /// `vox_grid <id> [cell=0.06] [solid=1]` — create a new editable VoxelGrid or convert existing object `<id>`.
    pub(super) fn cmd_vox_grid(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: vox_grid <id> [cell=0.06] [solid=1]")?.clone();
        let mut cell = 0.06f32;
        let mut solid = true;
        for a in args.get(1..).unwrap_or(&[]) {
            if let Some((k, v)) = a.split_once('=') {
                match k.to_lowercase().as_str() {
                    "cell" | "c" | "size" => cell = v.parse().unwrap_or(cell),
                    "solid" | "fill" => solid = v != "0" && !v.eq_ignore_ascii_case("false"),
                    _ => {}
                }
            } else if let Ok(v) = a.parse::<f32>() {
                cell = v;
            }
        }
        let mut grid = if let Some(obj) = self.state.objects.iter().find(|o| o.id == id).cloned() {
            let mut m = (*self.get_object_mesh(&obj)).clone();
            m.transform(self.world_matrix(&obj.id));
            let md = self.state.materials.get(&obj.material);
            let rgb = hex_to_rgb_f32(md.map(|x| x.color.as_str()).unwrap_or("#c8ccd4"));
            let r = md.map(|x| x.roughness).unwrap_or(0.5);
            let mt = md.map(|x| x.metallic).unwrap_or(0.1);
            let mut opts = VoxelMergeOpts { cell_size: cell, solid_fill: solid, ..Default::default() };
            let cells = vox_rasterize_cells(&[(m, rgb, r, mt, false)], &mut opts);
            VoxelGrid::from_cells(opts.cell_size, cells)
        } else {
            VoxelGrid::new(cell)
        };
        if solid && !grid.cells.is_empty() {
            grid.solid_fill();
        }
        let cs = grid.cell_size;
        self.voxel_grids.insert(id.clone(), Arc::new(grid));
        self.rebuild_voxel_grid_obj(&id, VoxelMergeOpts { cell_size: cs, ..Default::default() })
    }

    /// `vox_add|vox_carve|vox_paint <id> <box|sphere|cyl> <w,h,d|r> [@x,y,z] [c=#hex|m=mat] [r=0.5 m=0.1 e=0]`
    pub(super) fn cmd_vox_edit(&mut self, mode: &str, args: &[String]) -> Result<(), String> {
        if args.len() < 3 {
            return Err(format!("usage: vox_{} <id> <box|sphere|cyl> <w,h,d|r> [@x,y,z] [c=#hex]", mode));
        }
        let id = args[0].clone();
        let shape = args[1].as_str();
        let dims = parse_scale3(&args[2]);
        let mut pos = Vec3::ZERO;
        let mut rgb = [0.78f32, 0.80, 0.84];
        let mut rough = 0.50f32;
        let mut metal = 0.15f32;
        let mut is_em = false;
        let mut bevel = 0.0f32;
        for tok in &args[3..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = Vec3::from_arr(parse_vec3(rest));
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "c" | "color" => rgb = hex_to_rgb_f32(v),
                    "m" | "mat" => {
                        if let Some(md) = self.state.materials.get(v) {
                            rgb = hex_to_rgb_f32(&md.color);
                            rough = md.roughness;
                            metal = md.metallic;
                            is_em = md.emissive_intensity >= 0.8;
                        } else if v.starts_with('#') {
                            rgb = hex_to_rgb_f32(v);
                        } else if let Ok(mv) = v.parse::<f32>() {
                            metal = mv;
                        }
                    }
                    "r" | "rough" => rough = v.parse().unwrap_or(rough),
                    "metal" => metal = v.parse().unwrap_or(metal),
                    "e" | "emissive" => is_em = v == "1" || v.eq_ignore_ascii_case("true"),
                    "bevel" | "bev" => bevel = v.parse().unwrap_or(bevel),
                    _ => {}
                }
            }
        }
        let mut grid = self.voxel_grids.get(&id).map(|g| (**g).clone()).unwrap_or_else(|| VoxelGrid::new(0.06));
        grid.op_shape(shape, pos, dims, mode, VoxelCell { rgb, rough, metal, is_emissive: is_em });
        let cs = grid.cell_size;
        self.voxel_grids.insert(id.clone(), Arc::new(grid));
        self.rebuild_voxel_grid_obj(&id, VoxelMergeOpts { cell_size: cs, bevel, ..Default::default() })
    }

    /// `vox_mirror <id> [x|y|z]`
    pub(super) fn cmd_vox_mirror(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: vox_mirror <id> [x|y|z]")?.clone();
        let axis = args.get(1).map(|s| s.as_str()).unwrap_or("x");
        let mut grid = self.voxel_grids.get(&id).map(|g| (**g).clone())
            .ok_or_else(|| format!("vox_mirror: voxel grid '{}' not found", id))?;
        grid.mirror(axis);
        let cs = grid.cell_size;
        self.voxel_grids.insert(id.clone(), Arc::new(grid));
        self.rebuild_voxel_grid_obj(&id, VoxelMergeOpts { cell_size: cs, ..Default::default() })
    }

    /// `vox_rebuild|vox_bevel <id> [bevel=0.08] [ao=0.52] [jitter=0.02] [greedy=1] [solid=0]`
    pub(super) fn cmd_vox_rebuild(&mut self, args: &[String], default_bevel: f32) -> Result<(), String> {
        let id = args.first().ok_or("usage: vox_rebuild <id> [bevel=0.08] [ao=0.52] [greedy=1] [solid=1]")?.clone();
        let mut grid = self.voxel_grids.get(&id).map(|g| (**g).clone())
            .ok_or_else(|| format!("vox_rebuild: voxel grid '{}' not found", id))?;
        let mut opts = VoxelMergeOpts { cell_size: grid.cell_size, bevel: default_bevel, ..Default::default() };
        for a in args.get(1..).unwrap_or(&[]) {
            if let Some((k, v)) = a.split_once('=') {
                match k.to_lowercase().as_str() {
                    "bevel" | "bev" => opts.bevel = v.parse().unwrap_or(opts.bevel),
                    "ao" => opts.ao_strength = v.parse().unwrap_or(opts.ao_strength),
                    "jitter" | "jit" => opts.jitter = v.parse().unwrap_or(opts.jitter),
                    "greedy" => opts.greedy = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "solid" | "fill" => opts.solid_fill = v == "1" || v.eq_ignore_ascii_case("true"),
                    _ => {}
                }
            } else if let Ok(v) = a.parse::<f32>() {
                opts.bevel = v;
            }
        }
        if opts.solid_fill {
            grid.solid_fill();
            self.voxel_grids.insert(id.clone(), Arc::new(grid));
        }
        self.rebuild_voxel_grid_obj(&id, opts)
    }

    /// `lego_merge <newId> <pat1,pat2|*> [cell=0.12] [plate_y=0.72] [studs=top|snot|front|sides|all|none]
    ///  [stud_r=0.305] [stud_h=0.215] [stud_seg=10] [seam=0.032] [ao=0.48] [jitter=0.032] [solid=1] [joints=1]
    ///  [r=0.22] [cc=0.55] [seed=7] [mat=<id>]`
    pub(super) fn cmd_lego_merge(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: lego_merge <newId> <pat|*> [cell=0.12] [plate_y=0.72] [studs=top|snot|front|all] [seam=0.032] [solid=1]".into());
        }
        let new_id = args[0].clone();
        let mut pats: Vec<String> = Vec::new();
        let mut opts = LegoMergeOpts::default();
        let mut rough = 0.22f32;
        let mut clearcoat = 0.55f32;
        let mut metal = 0.0f32;
        let mut mat_override: Option<String> = None;

        for a in &args[1..] {
            if let Some((k, v)) = a.split_once('=') {
                match k.to_lowercase().as_str() {
                    "cell" | "c" | "pitch" | "size" => opts.cell_x = v.parse().unwrap_or(opts.cell_x),
                    "plate_y" | "py" | "plate" => opts.plate_y = v.parse().unwrap_or(opts.plate_y),
                    "studs" | "snot" | "stud_mask" => opts.stud_mask = parse_stud_mask(v),
                    "stud_r" | "sr" => opts.stud_r = v.parse().unwrap_or(opts.stud_r),
                    "stud_h" | "sh" => opts.stud_h = v.parse().unwrap_or(opts.stud_h),
                    "stud_seg" | "seg" => opts.stud_seg = v.parse().unwrap_or(opts.stud_seg),
                    "seam" | "bevel" | "bev" => opts.seam = v.parse().unwrap_or(opts.seam),
                    "ao" => opts.ao_strength = v.parse().unwrap_or(opts.ao_strength),
                    "jitter" | "jit" | "j" => opts.jitter = v.parse().unwrap_or(opts.jitter),
                    "solid" | "fill" => opts.solid_fill = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "joints" | "brick_joints" => opts.brick_joints = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "max" | "max_cells" => opts.max_cells = v.parse().unwrap_or(opts.max_cells),
                    "r" | "rough" => rough = v.parse().unwrap_or(rough),
                    "cc" | "clearcoat" => clearcoat = v.parse().unwrap_or(clearcoat),
                    "m" | "metal" => metal = v.parse().unwrap_or(metal),
                    "seed" => opts.seed = v.parse().unwrap_or(opts.seed),
                    "mat" => mat_override = Some(v.to_string()),
                    _ => {}
                }
            } else {
                for s in a.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                    pats.push(s.to_string());
                }
            }
        }
        if pats.is_empty() {
            pats.push("*".into());
        }

        let mut matched: Vec<String> = Vec::new();
        let mut sources: Vec<(Mesh, [f32; 3], f32, f32, bool)> = Vec::new();
        let snapshot: Vec<SceneObject> = self.state.objects.clone();
        for o in &snapshot {
            if o.is_ref || !o.visible { continue; }
            let hit = pats.iter().any(|p| {
                if p == "*" || p == "all" {
                    true
                } else if let Some(pref) = p.strip_suffix('*') {
                    o.id.starts_with(pref)
                } else {
                    o.id == *p
                }
            });
            if !hit { continue; }
            let m_arc = self.get_object_mesh(o);
            if m_arc.positions.is_empty() { continue; }
            let mut m = (*m_arc).clone();
            m.transform(self.world_matrix(&o.id));
            let mat_def = self.state.materials.get(&o.material);
            let hex = mat_def.map(|md| md.color.as_str()).unwrap_or("#b87333");
            let rgb = hex_to_rgb_f32(hex);
            let r_m = mat_def.map(|md| md.roughness).unwrap_or(rough);
            let m_m = mat_def.map(|md| md.metallic).unwrap_or(metal);
            sources.push((m, rgb, r_m, m_m, false));
            matched.push(o.id.clone());
        }
        if sources.is_empty() {
            return Err("lego_merge: no visible mesh objects matched".into());
        }

        let (mut merged, _cells) = lego_merge_colored(&sources, opts);
        if merged.positions.is_empty() {
            return Err("lego_merge produced empty mesh".into());
        }
        let (mn, mx) = merged.bounds();
        let center = (mn + mx) * 0.5;
        merged.transform(Mat4::from_trs([-center.x, -center.y, -center.z], [0.0; 3], [1.0; 3]));
        let ckey = self.register_custom_mesh(merged);

        let mat_id = mat_override.unwrap_or_else(|| format!("lego_{}", new_id));
        self.state.materials.entry(mat_id.clone()).or_insert_with(|| {
            let mut md = MaterialDef::default_mat(&mat_id);
            md.color = "#ffffff".into();
            md.roughness = rough.clamp(0.05, 1.0);
            md.metallic = metal.clamp(0.0, 1.0);
            md.clearcoat = clearcoat.clamp(0.0, 1.0);
            md
        });

        self.state.objects.retain(|o| !matched.contains(&o.id) && o.id != new_id);
        self.state.objects.push(SceneObject {
            id: new_id,
            kind: "custom".into(),
            params: vec![ckey],
            pos: center.to_arr(),
            rot: [0.0; 3],
            scale: [1.0; 3],
            material: mat_id,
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
        if let Ok(mut cache) = self.mesh_cache.lock() {
            cache.map.clear();
        }
        Ok(())
    }
}
