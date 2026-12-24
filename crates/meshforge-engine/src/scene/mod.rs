mod anim_audit;
pub(crate) mod asset_lib;
mod cmds_aaa_geo;
mod cmds_ai;
mod cmds_ai_anim;
mod cmds_anim;
mod cmds_anim_ops;
mod cmds_arch_craft;
mod cmds_audit_pro;
mod cmds_building;
mod cmds_check;
mod cmds_craft;
mod cmds_env_arch;
mod cmds_ergonomics;
mod cmds_forge;
mod cmds_fx;
mod cmds_fx_anime;
mod cmds_geo;
mod cmds_instancing;
mod cmds_kit;
mod cmds_outline;
mod cmds_physics;
mod cmds_query;
mod cmds_ref;
mod cmds_rig;
pub mod cmds_rig_attach;
mod cmds_scene;
mod cmds_stylized_kit;
mod cmds_surface_ops;
mod cmds_utils;
mod cmds_vfx_audit;
mod cmds_vox;
mod dsl_macro;
mod dsl_math;
pub(crate) mod dsl_suggest;
mod eval;
mod eval_meshes;
mod serialize;
mod spec_docs;
pub mod include;
pub mod types;

#[allow(unused_imports)]
pub use cmds_craft::is_local_helper;
#[allow(unused_imports)]
pub use dsl_macro::expand_dsl_checked;
#[allow(unused_imports)]
pub use spec_docs::{compact_spec_topic, AI_COMPACT_SPEC, UI_COMPACT_SPEC};
pub use types::*;

use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

use crate::mesh::{Mesh, VoxelCell, VoxelGrid};
use crate::presets::get_preset_dsl;
use crate::rig::SkinWeights;
use eval::{split_statements, tokenize};

#[derive(Clone, Eq, PartialEq, Hash)]
struct MeshCacheKey {
    kind: String,
    params: Vec<String>,
    mods: Vec<String>,
}

#[derive(Default)]
struct MeshLruCache {
    map: HashMap<MeshCacheKey, (Arc<Mesh>, u64)>,
    tick: u64,
}

impl MeshLruCache {
    fn get(&mut self, key: &MeshCacheKey) -> Option<Arc<Mesh>> {
        self.tick = self.tick.wrapping_add(1);
        let t = self.tick;
        self.map.get_mut(key).map(|(m, last)| {
            *last = t;
            Arc::clone(m)
        })
    }

    fn insert(&mut self, key: MeshCacheKey, mesh: Arc<Mesh>) {
        self.tick = self.tick.wrapping_add(1);
        let t = self.tick;
        if self.map.len() >= 96 && !self.map.contains_key(&key) {
            // Evict oldest 32 entries instead of cliff-clearing the whole cache
            let mut entries: Vec<(u64, MeshCacheKey)> = self
                .map
                .iter()
                .map(|(k, (_, ts))| (*ts, k.clone()))
                .collect();
            entries.sort_unstable_by_key(|(ts, _)| *ts);
            for (_, k) in entries.into_iter().take(32) {
                self.map.remove(&k);
            }
        }
        self.map.insert(key, (mesh, t));
    }
}

pub struct SceneEngine {
    pub state: SceneState,
    undo_stack: VecDeque<SceneState>,
    redo_stack: Vec<SceneState>,
    mesh_cache: Arc<Mutex<MeshLruCache>>,
    skin_cache: Arc<Mutex<HashMap<u64, Arc<SkinWeights>>>>,
    pub custom_skin_weights: HashMap<String, Arc<SkinWeights>>,
    custom_meshes: HashMap<String, Arc<Mesh>>,
    pub(crate) voxel_grids: HashMap<String, Arc<VoxelGrid>>,
    checkpoints: HashMap<String, SceneState>,
    custom_counter: u64,
    pub restrict_fs_import: bool,
    pub base_dir: Option<std::path::PathBuf>,
    cli_vars: BTreeMap<String, String>,
}

impl Default for SceneEngine {
    fn default() -> Self {
        let mut eng = Self::empty();
        let _ = eng.exec(get_preset_dsl("robot").unwrap_or(""));
        eng.undo_stack.clear();
        eng.redo_stack.clear();
        eng
    }
}

#[derive(Serialize)]
pub struct ExecReport {
    pub ok: bool,
    pub executed: usize,
    pub errors: Vec<String>,
    pub version: u64,
    pub summary: String,
}

impl SceneEngine {
    pub fn empty() -> Self {
        Self {
            state: SceneState::default(),
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
            mesh_cache: Arc::new(Mutex::new(MeshLruCache::default())),
            skin_cache: Arc::new(Mutex::new(HashMap::new())),
            custom_skin_weights: HashMap::new(),
            custom_meshes: HashMap::new(),
            voxel_grids: HashMap::new(),
            checkpoints: HashMap::new(),
            custom_counter: 1,
            restrict_fs_import: false,
            base_dir: None,
            cli_vars: BTreeMap::new(),
        }
    }

    /// Pre-seed parametric DSL variables (e.g. from CLI `--var key=val`) before loading a script.
    /// Pinned so top-level `clear` inside scripts does not wipe CLI overrides.
    #[allow(dead_code)]
    pub fn set_cli_vars(&mut self, vars: &[(String, String)]) {
        for (k, v) in vars {
            let clean = k.trim().trim_start_matches('$');
            if !clean.is_empty() {
                self.state.dsl_vars.insert(clean.to_string(), v.clone());
                self.cli_vars.insert(clean.to_string(), v.clone());
            }
        }
    }

    /// Cheap read-only snapshot sharing Arc caches so HTTP renders/exports drop RwLock immediately.
    pub fn snapshot_for_read(&self) -> Self {
        Self {
            state: self.state.clone(),
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
            mesh_cache: Arc::clone(&self.mesh_cache),
            skin_cache: Arc::clone(&self.skin_cache),
            custom_skin_weights: self.custom_skin_weights.clone(),
            custom_meshes: self.custom_meshes.clone(),
            voxel_grids: self.voxel_grids.clone(),
            checkpoints: HashMap::new(),
            custom_counter: self.custom_counter,
            restrict_fs_import: self.restrict_fs_import,
            base_dir: self.base_dir.clone(),
            cli_vars: self.cli_vars.clone(),
        }
    }

    fn snapshot_for_undo(&mut self) {
        self.undo_stack.push_back(self.state.clone());
        if self.undo_stack.len() > 12 {
            self.undo_stack.pop_front();
        }
        self.redo_stack.clear();
    }

    fn gc_custom_meshes(&mut self) {
        let mut live_custom: HashSet<String> = HashSet::new();
        let mut live_objs: HashSet<String> = HashSet::new();
        let mut mark = |st: &SceneState| {
            for o in &st.objects {
                live_objs.insert(o.id.clone());
                if o.kind == "custom" {
                    if let Some(k) = o.params.first() {
                        live_custom.insert(k.clone());
                    }
                }
            }
        };
        mark(&self.state);
        for st in &self.undo_stack {
            mark(st);
        }
        for st in &self.redo_stack {
            mark(st);
        }
        for st in self.checkpoints.values() {
            mark(st);
        }
        if self.custom_meshes.len() > 32 {
            self.custom_meshes.retain(|k, _| live_custom.contains(k));
        }
        if self.voxel_grids.len() > 8 {
            self.voxel_grids.retain(|k, _| live_objs.contains(k));
        }
    }

    /// Scale multiplier converting scene world units to Roblox studs (`1.0` in `units studs`, `3.57` in meters).
    pub fn studs_scale(&self) -> f32 {
        if self.state.units.eq_ignore_ascii_case("studs") { 1.0 } else { 3.57 }
    }

    pub fn save_project_file(&self, path: &str) -> Result<usize, String> {
        let mut saved_meshes = BTreeMap::new();
        for o in &self.state.objects {
            if o.kind == "custom" {
                if let Some(k) = o.params.first() {
                    if let Some(m) = self.custom_meshes.get(k) {
                        saved_meshes.insert(
                            k.clone(),
                            SavedMeshData {
                                positions: m.positions.clone(),
                                normals: m.normals.clone(),
                                uvs: m.uvs.clone(),
                                indices: m.indices.clone(),
                                colors: m.colors.clone(),
                            },
                        );
                    }
                }
            }
        }
        let mut saved_voxels = BTreeMap::new();
        for (k, g) in &self.voxel_grids {
            if self.state.objects.iter().any(|o| o.id == *k) {
                let mut cells: Vec<SavedVoxelCell> = g
                    .cells
                    .iter()
                    .map(|(&(x, y, z), c)| SavedVoxelCell {
                        xyz: [x, y, z],
                        rgb: c.rgb,
                        rough: c.rough,
                        metal: c.metal,
                        is_emissive: c.is_emissive,
                    })
                    .collect();
                cells.sort_unstable_by_key(|c| (c.xyz[0], c.xyz[1], c.xyz[2]));
                saved_voxels.insert(
                    k.clone(),
                    SavedVoxelGrid {
                        cell_size: g.cell_size,
                        cells,
                    },
                );
            }
        }
        let proj = SavedProjectFile {
            state: self.state.clone(),
            custom_meshes: saved_meshes,
            voxel_grids: saved_voxels,
        };
        let json = serde_json::to_string_pretty(&proj)
            .map_err(|e| format!("serialize scene failed: {}", e))?;
        crate::fs_util::write_file_auto(path, &json).map_err(|e| format!("write error: {}", e))?;
        Ok(json.len())
    }

    #[allow(dead_code)]
    pub fn restore_state(&mut self, st: SceneState) -> u64 {
        self.snapshot_for_undo();
        let next_ver = self.state.version + 1;
        self.state = st;
        self.state.version = next_ver;
        if let Ok(mut cache) = self.mesh_cache.lock() {
            cache.map.clear();
        }
        next_ver
    }

    pub fn load_project_file(&mut self, path: &str) -> Result<(), String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read project '{}': {}", path, e))?;
        let proj: SavedProjectFile = serde_json::from_str(&raw)
            .map_err(|e| format!("invalid .mf project '{}': {}", path, e))?;
        self.snapshot_for_undo();
        let next_ver = self.state.version + 1;
        self.state = proj.state;
        self.state.version = next_ver;
        for (k, md) in proj.custom_meshes {
            self.custom_meshes.insert(
                k,
                Arc::new(Mesh {
                    positions: md.positions,
                    normals: md.normals,
                    uvs: md.uvs,
                    indices: md.indices,
                    colors: md.colors,
                }),
            );
            self.custom_counter = self.custom_counter.saturating_add(1);
        }
        for (k, vg) in proj.voxel_grids {
            let mut cells = HashMap::with_capacity(vg.cells.len());
            for c in vg.cells {
                cells.insert(
                    (c.xyz[0], c.xyz[1], c.xyz[2]),
                    VoxelCell {
                        rgb: c.rgb,
                        rough: c.rough,
                        metal: c.metal,
                        is_emissive: c.is_emissive,
                    },
                );
            }
            self.voxel_grids.insert(k, Arc::new(VoxelGrid::from_cells(vg.cell_size, cells)));
        }
        if let Ok(mut cache) = self.mesh_cache.lock() {
            cache.map.clear();
        }
        Ok(())
    }

    /// Load either a `.mf` JSON project file or a `.mforge`/DSL text script from disk (or `-` for stdin).
    pub fn load_input_file(&mut self, path: &str) -> Result<ExecReport, String> {
        let raw = if path == "-" {
            use std::io::Read;
            let mut buf = String::new();
            std::io::stdin()
                .read_to_string(&mut buf)
                .map_err(|e| format!("Failed reading stdin: {}", e))?;
            self.base_dir = std::env::current_dir().ok();
            buf
        } else {
            self.base_dir = std::path::Path::new(path).parent().map(|p| p.to_path_buf());
            std::fs::read_to_string(path)
                .map_err(|e| format!("Failed reading {}: {}", path, e))?
        };
        let trimmed = raw.trim_start_matches('\u{feff}').trim_start();
        if path != "-" && (path.to_lowercase().ends_with(".mf") || trimmed.starts_with('{')) {
            self.load_project_file(path)?;
            Ok(ExecReport {
                ok: true,
                executed: 1,
                errors: Vec::new(),
                version: self.state.version,
                summary: self.summarize(),
            })
        } else {
            Ok(self.exec(&raw))
        }
    }

    pub fn exec(&mut self, script: &str) -> ExecReport {
        self.exec_with_opts(script, false, false, "full")
    }

    /// Transactional execution: rolls back all state changes if any statement fails.
    #[allow(dead_code)]
    pub fn exec_atomic(&mut self, script: &str) -> ExecReport {
        self.exec_with_opts(script, true, false, "full")
    }

    /// Execute DSL with fine-grained control over atomicity, dry-run validation, and summary mode (`"compact"`|`"full"`|`"none"`).
    pub fn exec_with_opts(&mut self, script: &str, atomic: bool, dry_run: bool, summary_mode: &str) -> ExecReport {
        let resolved_script = if script.contains("include") {
            match include::resolve_includes(
                script.trim_start_matches('\u{feff}'),
                self.base_dir.as_deref(),
                self.restrict_fs_import,
            ) {
                Ok(s) => s,
                Err(e) => {
                    return ExecReport {
                        ok: false,
                        executed: 0,
                        errors: vec![e],
                        version: self.state.version,
                        summary: String::new(),
                    };
                }
            }
        } else {
            script.trim_start_matches('\u{feff}').to_string()
        };
        let mut next_vars = self.state.dsl_vars.clone();
        let mut next_macros = self.state.dsl_macros.clone();
        let (expanded, truncated) = dsl_macro::expand_dsl_with_env_pinned(
            &resolved_script,
            &mut next_vars,
            &mut next_macros,
            &self.cli_vars,
        );
        let lines: Vec<String> = expanded
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty() && !s.starts_with('#') && !s.starts_with("//"))
            .collect();

        let prev_fp: HashMap<String, u64> = if summary_mode == "delta" {
            self.state
                .objects
                .iter()
                .filter(|o| o.visible && !o.is_ref && !o.is_local_helper())
                .map(|o| {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    o.mesh_cache_key().hash(&mut h);
                    for f in o.pos.iter().chain(o.rot.iter()).chain(o.scale.iter()) {
                        f.to_bits().hash(&mut h);
                    }
                    o.material.hash(&mut h);
                    o.face_mats.hash(&mut h);
                    (o.id.clone(), h.finish())
                })
                .collect()
        } else {
            HashMap::new()
        };

        let env_changed = next_vars != self.state.dsl_vars || next_macros != self.state.dsl_macros;
        let make_summary = |eng: &SceneEngine| -> String {
            match summary_mode {
                "none" => String::new(),
                "compact" => eng.summarize_compact(Some(script.len())),
                "delta" => eng.summarize_delta(&prev_fp),
                _ => eng.summarize_with_dsl_len(Some(script.len())),
            }
        };

        if lines.is_empty() {
            if env_changed && !dry_run {
                self.snapshot_for_undo();
                self.state.dsl_vars = next_vars;
                self.state.dsl_macros = next_macros;
                self.state.version += 1;
            }
            return ExecReport {
                ok: true,
                executed: if env_changed { 1 } else { 0 },
                errors: Vec::new(),
                version: self.state.version,
                summary: make_summary(self),
            };
        }

        let skip_snapshot = !atomic && !dry_run && lines.len() == 1 && {
            let first = lines[0].split_whitespace().next().unwrap_or("").to_lowercase();
            matches!(first.as_str(), "undo" | "redo" | "time")
        };

        let mut pushed_snapshot = false;
        if !skip_snapshot {
            self.snapshot_for_undo();
            pushed_snapshot = true;
        }

        let mut executed = 0usize;
        let mut errors = Vec::new();
        let mut state_replaced = false;
        if truncated {
            errors.push("DSL expansion exceeded MAX_EXPANDED_LINES (2048); remaining statements were truncated.".into());
        }
        for line in &lines {
            let head = line.split_whitespace().next().unwrap_or("").to_lowercase();
            if matches!(head.as_str(), "undo" | "redo" | "scene_load" | "load" | "rollback" | "rb") {
                state_replaced = true;
            }
            match self.exec_one(line) {
                Ok(()) => executed += 1,
                Err(e) => {
                    let hint = self.error_hint(line, &e);
                    if hint.is_empty() {
                        errors.push(format!("{}: {}", line, e));
                    } else {
                        errors.push(format!("{}: {} ({})", line, e, hint));
                    }
                }
            }
        }

        if dry_run || (atomic && !errors.is_empty()) {
            if pushed_snapshot {
                if let Some(prev) = self.undo_stack.pop_back() {
                    self.state = prev;
                }
            }
            if !dry_run {
                executed = 0;
            }
        } else {
            if !state_replaced {
                self.state.dsl_vars = next_vars;
                self.state.dsl_macros = next_macros;
            }
            if executed == 0 && !env_changed && pushed_snapshot {
                self.undo_stack.pop_back();
            } else if executed > 0 || env_changed {
                self.state.version += 1;
                self.gc_custom_meshes();
            }
        }

        let mut param_hints: Vec<String> = Vec::new();
        for line in &lines {
            let toks = tokenize(line);
            param_hints.extend(dsl_suggest::validate_command_params(&toks));
        }

        let mut summary = make_summary(self);
        if !param_hints.is_empty() && summary_mode != "none" {
            summary.push_str(&format!("\nDSL_HINTS: {}", param_hints.join(" ; ")));
        }

        ExecReport {
            ok: errors.is_empty(),
            executed,
            errors,
            version: self.state.version,
            summary,
        }
    }

    fn validate_pos_tokens(&self, cmd: &str, args: &[String]) -> Result<(), String> {
        match cmd {
            "move" | "pos" | "t" => {
                if let Some(vals) = args.get(1) {
                    self.try_resolve_pos_expr(vals)?;
                }
            }
            "add" | "box" | "cube" | "rbox" | "bbox" | "sphere" | "ball" | "cyl" | "cylinder" | "rcyl" | "bcyl"
            | "cone" | "pyramid" | "torus" | "donut" | "knot" | "plane" | "floor" | "capsule" | "ico" | "dodeca"
            | "ring" | "pipe" | "arc_tube" | "arctube" | "thread" | "screw" | "lathe" | "extrude" | "extrude2d" | "tube" | "tube_path" | "tubepath" | "spline" | "taper_tube" | "sweep" | "profile_sweep" | "spring" | "helix" | "loft" | "loft_hull" | "lofthull" | "hull" | "boat_hull" | "boathull" | "truss_beam" | "truss" | "sdf" | "sculpt" | "meta"
            | "terrain" | "gear" | "arch" | "stairs" | "text" | "text3d" | "vtext" | "quad" | "empty" | "pivot"
            | "plate" | "curved_plate" | "shell_plate" | "drape" | "cloth_panel" | "banner"
            | "hair_lock" | "hair" | "hair_strand" | "hair_crown" | "hair_cluster" | "membrane" | "wing_sheet" | "cape_sheet" | "ribbon_curve" | "chain_links" | "chain_spline"
            | "blade" | "katana_blade" | "sword_blade" | "wing_kit" | "wings" | "garment" | "haori" | "kimono" | "sleeve" | "hakama" | "hand_l" | "hand_r" | "hand"
            | "vfx_quad" | "billboard" | "vfx_arc" | "slash" | "vfx_dome" | "dome" | "vfx_cone" | "beam" | "vfx_ring" | "disc" | "vfx_sigil" | "sigil" | "magic_circle" | "vfx_blossom" | "blossom" | "vfx_petal" | "petal" | "vfx_cloud" | "vfx_smoke_cloud" | "vfx_plume" | "vfx_impact_lines" | "vfx_speedlines" | "impact_lines" | "vfx_sphere" | "vfx_shell" | "orb" | "vfx_ribbon" | "ribbon"
            | "vfx_beam" | "vfx_trail" | "motion_trail" | "vfx_lightning" | "vfx_orb" | "vfx_burst"
            | "vfx_mesh" | "vfx_mesh_slash" | "vfx_crescent" | "vfx_tornado" | "vfx_crater" | "vfx_ground_debris"
            | "vfx_vortex_cone" | "vfx_pillar" | "vfx_debris" | "vfx_ground_crack"
            | "vfx_vox_orb" | "vfx_vox_spiral" | "vfx_vox_plume" | "vfx_vox_debris"
            | "vfx_tendril" | "vfx_ground_veins" | "vfx_black_flash" | "vfx_crimson_pools" | "vfx_flares" | "vfx_spikes" | "vfx_crown" | "anime_head" | "vox_hair" | "vox_pagoda" | "vox_shrine"
            | "lego_leaf" | "brick_leaf" | "lego_floor" | "brick_floor"
            | "set" | "clone" | "dup" | "fx" | "vfx_fx" | "kit" | "kitbash" | "foliage" | "tree_gen" => {
                let start = if cmd == "add" { 2 } else { 1 };
                for tok in args.get(start..).unwrap_or(&[]) {
                    if tok.contains(';') || tok.contains('|') { continue; }
                    if let Some(rest) = tok.strip_prefix('@') {
                        self.try_resolve_pos_expr(rest)?;
                    } else if let Some((k, v)) = tok.split_once('=') {
                        if k.eq_ignore_ascii_case("pos") || k.eq_ignore_ascii_case("p") {
                            self.try_resolve_pos_expr(v)?;
                        }
                    }
                }
            }
            "light" => {
                let mut next_is_target = false;
                for tok in args.get(1..).unwrap_or(&[]) {
                    if tok == "->" { next_is_target = true; }
                    else if next_is_target { self.try_resolve_pos_expr(tok)?; next_is_target = false; }
                    else if let Some(rest) = tok.strip_prefix('@') { self.try_resolve_pos_expr(rest)?; }
                    else if let Some((k, v)) = tok.split_once('=') {
                        if k.eq_ignore_ascii_case("t") || k.eq_ignore_ascii_case("target") {
                            self.try_resolve_pos_expr(v)?;
                        }
                    }
                }
            }
            "ik" | "ik_track" | "ik_chain" => {
                for tok in args.get(2..).unwrap_or(&[]) {
                    if let Some(rest) = tok.strip_prefix('@') {
                        self.try_resolve_pos_expr(rest)?;
                    } else if let Some((k, v)) = tok.split_once('=') {
                        if matches!(k.to_lowercase().as_str(), "pole" | "p" | "target" | "t") {
                            self.try_resolve_pos_expr(v)?;
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn exec_one(&mut self, line: &str) -> Result<(), String> {
        let tokens = tokenize(line);
        if tokens.is_empty() {
            return Ok(());
        }
        let cmd = tokens[0].to_lowercase();
        self.validate_pos_tokens(&cmd, &tokens[1..])?;

        match cmd.as_str() {
            "clear" | "reset" => {
                let ver = self.state.version;
                self.state = SceneState::default();
                self.state.version = ver;
                // Keep custom_meshes alive for undo; gc_custom_meshes cleans unreachable entries
                Ok(())
            }
            "checkpoint" | "cp" => {
                let name = tokens.get(1).ok_or("usage: checkpoint <name>")?;
                if self.checkpoints.len() >= 16 && !self.checkpoints.contains_key(name) {
                    if let Some(oldest) = self.checkpoints.keys().next().cloned() {
                        self.checkpoints.remove(&oldest);
                    }
                }
                self.checkpoints.insert(name.clone(), self.state.clone());
                Ok(())
            }
            "rollback" | "rb" => {
                let name = tokens.get(1).ok_or("usage: rollback <name>")?;
                let saved = self
                    .checkpoints
                    .get(name)
                    .cloned()
                    .ok_or_else(|| format!("unknown checkpoint '{}'", name))?;
                let ver = self.state.version;
                self.state = saved;
                self.state.version = ver;
                if let Ok(mut cache) = self.mesh_cache.lock() {
                    cache.map.clear();
                }
                Ok(())
            }
            "undo" => {
                if let Some(prev) = self.undo_stack.pop_back() {
                    self.redo_stack.push(self.state.clone());
                    self.state = prev;
                }
                Ok(())
            }
            "redo" => {
                if let Some(next) = self.redo_stack.pop() {
                    self.undo_stack.push_back(self.state.clone());
                    if self.undo_stack.len() > 12 {
                        self.undo_stack.pop_front();
                    }
                    self.state = next;
                }
                Ok(())
            }
            "env" => {
                // If a bare env preset name is given, clear stale sky overrides before applying new flags on this line
                let has_preset_tok = tokens[1..].iter().any(|t| !t.contains('='));
                if has_preset_tok {
                    self.state.env_def.clear_sky_overrides();
                }
                for tok in &tokens[1..] {
                    if let Some((k, v)) = tok.split_once('=') {
                        let kl = k.to_lowercase();
                        let vl = v.trim();
                        let opt_hex = |s: &str| {
                            if matches!(s.to_lowercase().as_str(), "none" | "off" | "-") {
                                None
                            } else {
                                Some(s.to_string())
                            }
                        };
                        match kl.as_str() {
                            "tonemap" | "tm" => self.state.env_def.tonemap = vl.to_lowercase(),
                            "hdri" | "hdr" | "ibl" => {
                                self.state.env_def.hdri_path = if matches!(vl.to_lowercase().as_str(), "none" | "off" | "-") {
                                    String::new()
                                } else {
                                    vl.to_string()
                                };
                            }
                            "zenith" | "top" | "high" | "sky" => self.state.env_def.zenith = opt_hex(vl),
                            "horizon" | "mid" | "hor" => self.state.env_def.horizon = opt_hex(vl),
                            "ground" | "low" | "bot" => self.state.env_def.ground = opt_hex(vl),
                            "bounce" | "ground_bounce" | "amb_bounce" => self.state.env_def.bounce = opt_hex(vl),
                            "sun" | "sun_dir" => self.state.env_def.sun_dir = Some(eval::parse_vec3(vl)),
                            "sun_c" | "sun_color" => self.state.env_def.sun_color = opt_hex(vl),
                            "sun_i" | "sun_int" | "sun_intensity" | "flare" => {
                                self.state.env_def.sun_intensity = vl.parse::<f32>().ok().map(|x| x.clamp(0.0, 6.0));
                            }
                            "stars" | "star" => {
                                self.state.env_def.stars = vl.parse::<f32>().ok().map(|x| x.clamp(0.0, 2.5));
                            }
                            "nebula" | "neb" | "aurora" => {
                                self.state.env_def.nebula = vl.parse::<f32>().ok().map(|x| x.clamp(0.0, 2.5));
                            }
                            "neb_c1" | "nebula_c1" | "aurora_c1" => self.state.env_def.nebula_c1 = opt_hex(vl),
                            "neb_c2" | "nebula_c2" | "aurora_c2" => self.state.env_def.nebula_c2 = opt_hex(vl),
                            "clouds" | "cloud" => {
                                self.state.env_def.clouds = vl.parse::<f32>().ok().map(|x| x.clamp(0.0, 2.5));
                            }
                            "cloud_h" | "cloud_height" => {
                                self.state.env_def.cloud_height = vl.parse::<f32>().ok().map(|x| x.clamp(0.01, 0.8));
                            }
                            "cloud_rim" | "cloud_c" => self.state.env_def.cloud_rim = opt_hex(vl),
                            "moon" => {
                                self.state.env_def.moon = vl.parse::<f32>().ok().map(|x| x.clamp(0.0, 2.5));
                            }
                            "moon_dir" => self.state.env_def.moon_dir = Some(eval::parse_vec3(vl)),
                            "key_c" | "key_color" => self.state.env_def.key_color = opt_hex(vl),
                            "rim_c" | "rim_color" => self.state.env_def.rim_color = opt_hex(vl),
                            "void" | "void_floor" | "no_floor" => {
                                let b = !matches!(vl.to_lowercase().as_str(), "0" | "false" | "off" | "no");
                                self.state.env_def.void_floor = Some(b);
                            }
                            "softbox" | "studio_ibl" | "tent" => {
                                self.state.env_def.softbox = vl.parse::<f32>().ok().map(|x| x.clamp(0.0, 2.5));
                            }
                            "cyclorama" | "cyc" => {
                                let b = !matches!(vl.to_lowercase().as_str(), "0" | "false" | "off" | "no");
                                self.state.env_def.cyclorama = Some(b);
                            }
                            "reset" if vl != "0" => self.state.env_def.clear_sky_overrides(),
                            _ => {}
                        }
                    } else {
                        let env_low = tok.to_lowercase();
                        if env_low.starts_with("roblox_future") {
                            self.state.env_def.tonemap = "aces".into();
                            self.state.post.bloom_clamp = 2.15;
                            self.state.post.glare_thresh = 0.90;
                            self.state.post.glare_streaks = self.state.post.glare_streaks.max(0.18);
                            self.state.post.contrast = 1.06;
                            self.state.post.saturation = 1.05;
                        }
                        self.state.env = env_low;
                    }
                }
                Ok(())
            }
            "units" => {
                let u = tokens.get(1).ok_or("usage: units meters|studs")?.to_lowercase();
                if u == "studs" || u == "stud" || u == "roblox" {
                    self.state.units = "studs".into();
                } else {
                    self.state.units = "meters".into();
                }
                Ok(())
            }
            "scene_save" | "save" => {
                let path = tokens.get(1).ok_or("usage: scene_save <path.mf>")?;
                self.save_project_file(path)?;
                Ok(())
            }
            "scene_load" => {
                let path = tokens.get(1).ok_or("usage: scene_load <path.mf>")?;
                self.load_project_file(path)
            }
            "preset" | "load" => {
                let name = tokens.get(1).ok_or("missing preset or project path")?;
                if cmd == "load" && (name.ends_with(".mf") || name.ends_with(".mforge") || name.ends_with(".json") || std::path::Path::new(name).is_file()) {
                    return self.load_project_file(name);
                }
                let dsl = get_preset_dsl(name).ok_or_else(|| format!("unknown preset '{}'", name))?;
                for sub in dsl_macro::expand_dsl(dsl) {
                    let s = sub.trim();
                    if !s.is_empty() && !s.starts_with('#') && !s.starts_with("//") {
                        self.exec_one(s)?;
                    }
                }
                // Optional weapon preset attachment (`preset roblox_r6 weapon=katana|greatsword|spear`)
                for tok in tokens.get(2..).unwrap_or(&[]) {
                    if let Some((k, v)) = tok.split_once('=') {
                        if matches!(k.to_lowercase().as_str(), "weapon" | "wpn") {
                            let is_studs = name.eq_ignore_ascii_case("roblox_r6_studs") || self.state.units == "studs";
                            if let Some(wdsl) = crate::presets::build_r6_weapon_dsl(v, is_studs) {
                                for sub in dsl_macro::expand_dsl(&wdsl) {
                                    let s = sub.trim();
                                    if !s.is_empty() && !s.starts_with('#') && !s.starts_with("//") {
                                        self.exec_one(s)?;
                                    }
                                }
                            }
                        }
                    }
                }
                Ok(())
            }
            "add" => {
                if tokens.len() < 3 {
                    return Err("usage: add <type> <id> [params] [@x,y,z]".into());
                }
                self.cmd_add(&tokens[1], &tokens[2..])
            }
            "box" | "cube" | "rbox" | "bbox" | "sphere" | "ball" | "cyl" | "cylinder" | "rcyl" | "bcyl"
            | "cone" | "pyramid" | "torus" | "donut" | "knot" | "plane" | "floor" | "capsule" | "ico" | "dodeca"
            | "ring" | "pipe" | "arc_tube" | "arctube" | "thread" | "screw" | "lathe" | "extrude" | "extrude2d" | "tube" | "tube_path" | "tubepath" | "spline" | "taper_tube" | "sweep" | "profile_sweep" | "spring" | "helix" | "loft" | "loft_hull" | "lofthull" | "hull" | "boat_hull" | "boathull" | "truss_beam" | "truss" | "sdf" | "sculpt" | "meta"
            | "terrain" | "gear" | "arch" | "stairs" | "text" | "text3d" | "vtext" | "quad" | "empty" | "pivot"
            | "plate" | "curved_plate" | "shell_plate" | "drape" | "cloth_panel" | "banner"
            | "hair_lock" | "hair" | "hair_strand" | "hair_crown" | "hair_cluster" | "membrane" | "wing_sheet" | "cape_sheet" | "ribbon_curve" | "chain_links" | "chain_spline"
            | "blade" | "katana_blade" | "sword_blade" | "wing_kit" | "wings" | "garment" | "haori" | "kimono" | "sleeve" | "hakama" | "hand_l" | "hand_r" | "hand"
            | "vfx_quad" | "billboard" | "vfx_arc" | "slash" | "vfx_dome" | "dome" | "vfx_cone" | "beam" | "vfx_ring" | "disc" | "vfx_sigil" | "sigil" | "magic_circle" | "vfx_blossom" | "blossom" | "vfx_petal" | "petal" | "vfx_cloud" | "vfx_smoke_cloud" | "vfx_plume" | "vfx_impact_lines" | "vfx_speedlines" | "impact_lines" | "vfx_sphere" | "vfx_shell" | "orb" | "vfx_ribbon" | "ribbon"
            | "vfx_beam" | "vfx_trail" | "motion_trail" | "vfx_lightning" | "vfx_orb" | "vfx_burst"
            | "vfx_mesh" | "vfx_mesh_slash" | "vfx_crescent" | "vfx_tornado" | "vfx_crater" | "vfx_ground_debris"
            | "vfx_vortex_cone" | "vfx_pillar" | "vfx_debris" | "vfx_ground_crack"
            | "vfx_vox_orb" | "vfx_vox_spiral" | "vfx_vox_plume" | "vfx_vox_debris"
            | "vfx_tendril" | "vfx_ground_veins" | "vfx_black_flash" | "vfx_crimson_pools" | "vfx_flares" | "vfx_spikes" | "vfx_crown" | "anime_head" | "vox_hair" | "vox_pagoda" | "vox_shrine"
            | "lego_leaf" | "brick_leaf" | "lego_floor" | "brick_floor" => {
                if tokens.len() < 2 {
                    return Err(format!("usage: {} <id> [params] [@x,y,z]", cmd));
                }
                self.cmd_add(&cmd, &tokens[1..])
            }
            "fx_anime" | "vfx_macro" => self.cmd_fx_anime(&tokens[1..]),
            "group" => {
                // `group @name id1 id2...` OR `group name id1 id2...` (selection group for key/ops);
                // falls back to empty pivot if 1 arg or @pos/key=val syntax (`group my_pivot @0,0,0`)
                let is_sel_group = tokens.get(1).map(|s| s.starts_with('@')).unwrap_or(false)
                    || (tokens.len() >= 3
                        && !tokens[2].starts_with('@')
                        && !tokens[2].contains('=')
                        && self.state.objects.iter().any(|o| o.id == tokens[2] || cmds_ai::matches_wildcard(&o.id, &tokens[2])));
                if is_sel_group {
                    self.cmd_group(&tokens[1..])
                } else {
                    if tokens.len() < 2 {
                        return Err("usage: group <@name> <id1> <id2>... | group <pivotId> [@x,y,z]".into());
                    }
                    self.cmd_add("group", &tokens[1..])
                }
            }
            "mat" | "material" => self.cmd_mat(&tokens[1..]),
            "face_mat" | "mat_face" => self.cmd_face_mat(&tokens[1..]),
            "assert" => self.cmd_assert(&tokens[1..]),
            "bevel" | "shell" | "inset" | "face_extrude" | "bisect" => {
                // Ergonomic 1-line modeling shorthand: `bevel box1 vertical 0.15 3` -> `mod box1 bevel:vertical,0.15,3`
                if tokens.len() < 2 {
                    return Err(format!("usage: {} <objId> [args...]", cmd));
                }
                let spec = if tokens.len() > 2 {
                    format!("{}:{}", cmd, tokens[2..].join(","))
                } else {
                    cmd.clone()
                };
                self.cmd_mod(&[tokens[1].clone(), spec])
            }
            "tex" | "texture" => self.cmd_tex(&tokens[1..]),
            "mod" | "modifier" => self.cmd_mod(&tokens[1..]),
            "move" | "pos" | "t" => self.cmd_transform("pos", &tokens[1..]),
            "rot" | "rotate" | "r" => self.cmd_transform("rot", &tokens[1..]),
            "scale" | "s" => self.cmd_transform("scale", &tokens[1..]),
            "set" => self.cmd_set(&tokens[1..]),
            "clone" | "dup" => self.cmd_clone(&tokens[1..]),
            "del" | "rm" | "delete" => {
                let pat = tokens.get(1).ok_or("missing object id")?;
                self.state.objects.retain(|o| !cmds_ai::matches_wildcard(&o.id, pat));
                self.state.instance_arrays.retain(|k, _| !cmds_ai::matches_wildcard(k, pat));
                Ok(())
            }
            "hide" => {
                let pat = tokens.get(1).ok_or("missing object id")?;
                for o in &mut self.state.objects {
                    if cmds_ai::matches_wildcard(&o.id, pat) { o.visible = false; }
                }
                Ok(())
            }
            "show" => {
                let pat = tokens.get(1).ok_or("missing object id")?;
                for o in &mut self.state.objects {
                    if cmds_ai::matches_wildcard(&o.id, pat) { o.visible = true; }
                }
                Ok(())
            }
            "parent" => {
                let child = tokens.get(1).ok_or("usage: parent <child|pattern> <parent|none> [keep]")?;
                let par = tokens.get(2).map(|s| s.as_str()).unwrap_or("none");
                let keep_world = tokens.get(3).map(|s| s.eq_ignore_ascii_case("keep") || s.eq_ignore_ascii_case("world")).unwrap_or(false);
                let par_inv = if keep_world && par != "none" && par != "-" {
                    Some(self.rest_world_matrix(par).inverse())
                } else {
                    None
                };
                let matched_ids: Vec<String> = self
                    .state
                    .objects
                    .iter()
                    .filter(|o| cmds_ai::matches_wildcard(&o.id, child) && o.id != par)
                    .map(|o| o.id.clone())
                    .collect();
                let mut preserved_pos: Vec<(String, [f32; 3])> = Vec::new();
                if let Some(inv_m) = par_inv {
                    for cid in &matched_ids {
                        let cw = self.rest_world_matrix(cid);
                        let wpos = cw.transform_point(crate::math::Vec3::ZERO);
                        let lpos = inv_m.transform_point(wpos);
                        preserved_pos.push((cid.clone(), lpos.to_arr()));
                    }
                } else if keep_world && (par == "none" || par == "-") {
                    for cid in &matched_ids {
                        let cw = self.rest_world_matrix(cid);
                        let wpos = cw.transform_point(crate::math::Vec3::ZERO);
                        preserved_pos.push((cid.clone(), wpos.to_arr()));
                    }
                }
                for o in &mut self.state.objects {
                    if cmds_ai::matches_wildcard(&o.id, child) && o.id != par {
                        if let Some((_, lp)) = preserved_pos.iter().find(|(id, _)| id == &o.id) {
                            o.pos = *lp;
                        }
                        o.parent = if par == "none" || par == "-" { None } else { Some(par.to_string()) };
                    }
                }
                Ok(())
            }
            "rename" => {
                let old_id = tokens.get(1).ok_or("usage: rename <old> <new>")?;
                let new_id = tokens.get(2).ok_or("usage: rename <old> <new>")?;
                for o in &mut self.state.objects {
                    if o.id == *old_id { o.id = new_id.clone(); }
                    if o.parent.as_deref() == Some(old_id.as_str()) { o.parent = Some(new_id.clone()); }
                }
                Ok(())
            }
            "light" => self.cmd_light(&tokens[1..]),
            "light_rig" | "lightrig" => self.cmd_light_rig(&tokens[1..]),
            "fog" => self.cmd_fog(&tokens[1..]),
            "post" | "compositor" => self.cmd_post(&tokens[1..]),
            "cam" | "camera" => self.cmd_cam(&tokens[1..]),
            "cam_path" | "campath" => {
                match crate::video::parse_cam_path_cmd(&tokens[1..])? {
                    None => self.state.cam_paths.clear(),
                    Some(cp) => {
                        if cp.t1 > self.state.timeline.duration {
                            self.state.timeline.duration = cp.t1;
                        }
                        self.state.cam_paths.push(cp);
                    }
                }
                Ok(())
            }
            "cam_def" | "shot" => {
                if tokens.get(1).map(|s| s.eq_ignore_ascii_case("clear")).unwrap_or(false) {
                    self.state.shots.clear();
                    self.state.cameras.clear();
                    return Ok(());
                }
                if let Some(sh) = crate::video::parse_timed_shot_cmd(
                    &tokens[1..],
                    self.state.camera.pos,
                    self.state.camera.target,
                    self.state.camera.fov,
                )? {
                    if sh.t1 > self.state.timeline.duration {
                        self.state.timeline.duration = sh.t1;
                    }
                    let mut c = self.state.camera.clone();
                    c.pos = sh.pos;
                    c.target = sh.target;
                    c.fov = sh.fov;
                    c.roll = sh.roll;
                    self.state.cameras.insert(sh.name.clone(), c);
                    self.state.shots.retain(|ex| ex.name != sh.name);
                    self.state.shots.push(sh);
                    self.state.shots.sort_by(|a, b| a.t0.partial_cmp(&b.t0).unwrap_or(std::cmp::Ordering::Equal));
                    Ok(())
                } else {
                    self.cmd_cam_def(&tokens[1..])
                }
            }
            "anim" => self.cmd_anim(&tokens[1..]),
            // --- AAA VFX, KEYFRAME TIMELINE & CHARACTER RIGGING ---
            "vfx" => self.cmd_vfx(&tokens[1..]),
            "fx" | "vfx_fx" => self.cmd_fx(&tokens[1..]),
            "timeline" => self.cmd_timeline(&tokens[1..]),
            "time" => {
                if let Some(t) = tokens.get(1).and_then(|s| s.parse::<f32>().ok()) {
                    self.state.timeline.time = t.max(0.0);
                }
                Ok(())
            }
            "clip" => self.cmd_clip(&tokens[1..]),
            "clip_blend" | "blend_clips" => self.cmd_clip_blend(&tokens[1..]),
            "nla" => self.cmd_nla(&tokens[1..]),
            "hitstop" | "vfx_hitstop" | "timescale" => self.cmd_hitstop(&tokens[1..]),
            "seq" | "sequence" => self.cmd_seq(&tokens[1..]),
            "pose_key" | "pkey" => self.cmd_pose_key(&tokens[1..]),
            "act" | "choreo" => self.cmd_act(&tokens[1..]),
            "key" => self.cmd_key(&tokens[1..]),
            "kf" => self.cmd_kf_dispatch(&tokens[1..]),
            "pose_block" | "kpose" => self.cmd_kf_pose(&tokens[1..]),
            "anim_edit" | "clip_edit" => self.cmd_anim_edit(&tokens[1..]),
            "anim_overlap" | "overlap" => self.cmd_anim_overlap(&tokens[1..]),
            "anim_retarget" | "retarget" => self.cmd_anim_retarget(&tokens[1..]),
            "bake_anim" | "anim_bake" => self.cmd_bake_anim(&tokens[1..]),
            "anim_phys" | "anim_physics" => self.cmd_anim_phys(&tokens[1..]),
            "anim_preset" | "animclip" => self.cmd_anim_preset(&tokens[1..]),
            "import_poses" | "poses_import" => self.cmd_import_poses(&tokens[1..]),
            "import_bvh" | "bvh_import" => self.cmd_import_bvh(&tokens[1..]),
            "lipsync" | "lip_sync" => self.cmd_lipsync(&tokens[1..]),
            "space_switch" | "parent_switch" => self.cmd_space_switch(&tokens[1..]),
            "driver" | "morph_driver" => self.cmd_driver(&tokens[1..]),
            "rig" | "armature" => self.cmd_rig(&tokens[1..]),
            "rig_mirror" | "mirror_rig" => self.cmd_rig_mirror(&tokens[1..]),
            "origin" | "pivot_to" => self.cmd_origin(&tokens[1..]),
            "add_bone" | "bone" => self.cmd_add_bone(&tokens[1..]),
            "bone_chain" => self.cmd_bone_chain(&tokens[1..]),
            "ref_rig" | "ref" => self.cmd_ref_rig(&tokens[1..]),
            "ref_tool" | "tool_ref" => self.cmd_ref_tool(&tokens[1..]),
            "attach_rig" | "rig_preview" | "grip_attach" => self.cmd_attach_rig(&tokens[1..]),
            "bind" | "skin" => self.cmd_bind(&tokens[1..]),
            "attach" => self.cmd_attach(&tokens[1..]),
            "limb" | "bone_mesh" => self.cmd_limb(&tokens[1..]),
            "pose" => self.cmd_pose(&tokens[1..]),
            "ik" => self.cmd_ik(&tokens[1..]),
            "ik_track" | "ik_chain" => self.cmd_ik_track(&tokens[1..]),
            "ik_foot" => self.cmd_ik_foot(&tokens[1..]),
            "ik_hand" => self.cmd_ik_hand(&tokens[1..]),
            "foot_lock" | "footlock" => self.cmd_foot_lock(&tokens[1..]),
            "foot_plant" | "footplant" => self.cmd_foot_plant(&tokens[1..]),
            "pin_foot" | "foot_pin" => self.cmd_pin_foot(&tokens[1..]),
            "spring_bone" | "jiggle" => self.cmd_spring_bone(&tokens[1..]),
            "look_at" | "aim" => self.cmd_look_at(&tokens[1..]),
            "weight" => self.cmd_weight(&tokens[1..]),
            "follow_path" => self.cmd_follow_path(&tokens[1..]),
            // --- MULTI-ENGINE GAME DEV (GODOT 4 / UNREAL 5 / ROBLOX) ---
            "collider" | "col" => self.cmd_collider(&tokens[1..]),
            "socket" | "marker" => self.cmd_socket(&tokens[1..]),
            "joint" | "motor6d" => self.cmd_joint(&tokens[1..]),
            "morph" | "blendshape" => self.cmd_morph(&tokens[1..]),
            "morph_pack" | "morphpack" => self.cmd_morph_pack(&tokens[1..]),
            "event" | "notify" => self.cmd_event(&tokens[1..]),
            "cam_fov" | "fov_punch" => self.cmd_cam_fov(&tokens[1..]),
            "sfx" | "sound" => self.cmd_sfx(&tokens[1..]),
            "sfx_def" | "sound_def" => self.cmd_sfx_def(&tokens[1..]),
            "emitter" | "particles" => self.cmd_emitter(&tokens[1..]),
            "brush" => self.cmd_brush(&tokens[1..]),
            // --- AI-SUPERPOWER & PRO BLENDER COMMANDS ---
            "bool" | "csg" => self.cmd_bool(&tokens[1..]),
            "ground" | "drop" => self.cmd_ground(&tokens[1..]),
            "stack" => self.cmd_stack(&tokens[1..]),
            "align" => self.cmd_align(&tokens[1..]),
            "fit" => self.cmd_fit(&tokens[1..]),
            "join" | "merge" => self.cmd_join(&tokens[1..]),
            "vox_merge" | "vox_join" => self.cmd_vox_merge(&tokens[1..]),
            "lego_merge" | "brick_merge" => self.cmd_lego_merge(&tokens[1..]),
            "vox_stamp" | "px_stamp" => self.cmd_vox_stamp(&tokens[1..]),
            "vox_grid" | "vox_new" => self.cmd_vox_grid(&tokens[1..]),
            "vox_add" => self.cmd_vox_edit("add", &tokens[1..]),
            "vox_carve" | "vox_sub" => self.cmd_vox_edit("carve", &tokens[1..]),
            "vox_paint" => self.cmd_vox_edit("paint", &tokens[1..]),
            "vox_mirror" => self.cmd_vox_mirror(&tokens[1..]),
            "vox_bevel" => self.cmd_vox_rebuild(&tokens[1..], 0.08),
            "vox_rebuild" => self.cmd_vox_rebuild(&tokens[1..], 0.0),
            "scatter" => self.cmd_scatter(&tokens[1..]),
            "scatter_path" => self.cmd_scatter_path(&tokens[1..]),
            "terrain_stamp" => self.cmd_terrain_stamp(&tokens[1..]),
            "project_curve" => self.cmd_project_curve(&tokens[1..]),
            "seam_groove" => self.cmd_seam_groove(&tokens[1..]),
            "snap" => self.cmd_snap(&tokens[1..]),
            "attach_surface" | "surface_attach" => self.cmd_attach_surface(&tokens[1..]),
            "mirror_obj" | "mclone" => self.cmd_mirror_obj(&tokens[1..]),
            "mirror_group" | "mgroup" => self.cmd_mirror_group(&tokens[1..]),
            "along" | "curve_array" => self.cmd_curve_array(&tokens[1..]),
            "shell_array" => self.cmd_shell_array(&tokens[1..]),
            "aim_at" => self.cmd_aim_at(&tokens[1..]),
            "wrap_handle" | "tsuka_wrap" => self.cmd_wrap_handle(&tokens[1..]),
            "ring_array" | "ring_clone" => self.cmd_ring_array(&tokens[1..]),
            "palette" | "pal" => self.cmd_palette(&tokens[1..]),
            "mat_preset" | "mp" => self.cmd_mat_preset(&tokens[1..]),
            "mat_layer" | "weather" => self.cmd_mat_layer(&tokens[1..]),
            "kit" | "kitbash" => self.cmd_kit(&tokens[1..]),
            "forge" | "gen" => self.cmd_forge(&tokens[1..]),
            "shrinkwrap" | "project_onto" => self.cmd_shrinkwrap(&tokens[1..]),
            "sculpt_stroke" | "stroke" => self.cmd_sculpt_stroke(&tokens[1..]),
            "foliage" | "tree_gen" => self.cmd_foliage(&tokens[1..]),
            "tree" | "branch_tree" => self.cmd_tree(&tokens[1..]),
            "tree_stylized" => self.cmd_tree_stylized(&tokens[1..]),
            "bush_cluster" => self.cmd_bush_cluster(&tokens[1..]),
            "stylized_rock" => self.cmd_stylized_rock(&tokens[1..]),
            "flower_patch" => self.cmd_flower_patch(&tokens[1..]),
            "building_kit" => self.cmd_building_kit(&tokens[1..]),
            "pitched_roof" => self.cmd_pitched_roof(&tokens[1..]),
            "framed_window" => self.cmd_framed_window(&tokens[1..]),
            "awning_canopy" => self.cmd_awning_canopy(&tokens[1..]),
            "arched_bridge" => self.cmd_arched_bridge(&tokens[1..]),
            "cobble_curb" => self.cmd_cobble_curb(&tokens[1..]),
            "fence_segment" => self.cmd_fence_segment(&tokens[1..]),
            "foliage_cluster" | "leaf_cards" => self.cmd_foliage_cluster(&tokens[1..]),
            "roof" => self.cmd_roof(&tokens[1..]),
            "balustrade" | "railing" => self.cmd_balustrade(&tokens[1..]),
            "bracket_set" | "corbel" | "dougong" => self.cmd_bracket_set(&tokens[1..]),
            "lattice_panel" | "shoji_panel" | "door_panel" => self.cmd_lattice_panel(&tokens[1..]),
            "building" | "house" => self.cmd_building(&tokens[1..]),
            "stairs_kit" => self.cmd_stairs_kit(&tokens[1..]),
            "wall_kit" => self.cmd_wall_kit(&tokens[1..]),
            "bridge" => self.cmd_bridge(&tokens[1..]),
            "road_spline" | "wall_spline" | "fence_spline" => self.cmd_env_spline(&cmd, &tokens[1..]),
            "cliff" => self.cmd_cliff(&tokens[1..]),
            "rock" => self.cmd_rock(&tokens[1..]),
            "mound" => self.cmd_mound(&tokens[1..]),
            "bush" | "grass_patch" | "grass" | "bamboo_cluster" | "bamboo" | "vines" | "vine" | "lilypad" | "lotus" => {
                self.cmd_veg_extra(&cmd, &tokens[1..])
            }
            "vfx_slash_arc" => self.cmd_vfx_slash_arc(&tokens[1..]),
            "vfx_afterimage" | "afterimage" => self.cmd_vfx_afterimage(&tokens[1..]),
            "cable" | "chain" | "rope" => self.cmd_cable(&tokens[1..]),
            "armor_shell" | "cloth_shell" => self.cmd_armor_shell(&tokens[1..]),
            "outline_hull" | "cel_outline" => self.cmd_outline_hull(&tokens[1..]),
            "bake" | "bake_maps" => self.cmd_bake(&tokens[1..]),
            "uv" => self.cmd_uv(&tokens[1..]),
            "normals" | "recalc_normals" | "recalc_outside" | "flip_normals" => {
                self.cmd_normals(&cmd, &tokens[1..])
            }
            "decal" => self.cmd_decal(&tokens[1..]),
            "budget" | "budget_check" => self.cmd_budget(&tokens[1..]),
            "import" => self.cmd_import(&tokens[1..]),
            "import_mesh" | "mesh_import" => self.cmd_import_mesh(&tokens[1..]),
            "import_glb" | "glb_import" => self.cmd_import_glb(&tokens[1..]),
            "save_asset" | "asset_save" => self.cmd_save_asset(&tokens[1..]),
            "use_asset" | "asset_use" => self.cmd_use_asset(&tokens[1..]),
            "fracture" | "shatter" => self.cmd_fracture(&tokens[1..]),
            "sim_rigid" | "rigid_sim" => self.cmd_sim_rigid(&tokens[1..]),
            "sim_cloth" | "cloth_sim" => self.cmd_sim_cloth(&tokens[1..]),
            _ => Err(dsl_suggest::suggest_unknown_command(&cmd)),
        }
    }
}
