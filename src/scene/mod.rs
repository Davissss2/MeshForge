mod cmds_aaa_geo;
mod cmds_ai;
mod cmds_anim;
mod cmds_anim_ops;
mod cmds_forge;
mod cmds_fx;
mod cmds_fx_anime;
mod cmds_geo;
mod cmds_kit;
mod cmds_ref;
mod cmds_rig;
mod cmds_scene;
mod cmds_vfx_audit;
mod cmds_vox;
mod dsl_macro;
mod eval;
mod types;

#[allow(unused_imports)]
pub use dsl_macro::expand_dsl_checked;
#[allow(unused_imports)]
pub use eval::{compact_spec_topic, AI_COMPACT_SPEC};
pub use types::*;

use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

use crate::mesh::Mesh;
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
        if self.map.len() >= 256 && !self.map.contains_key(&key) {
            // Evict oldest 64 entries instead of cliff-clearing the whole cache
            let mut entries: Vec<(u64, MeshCacheKey)> = self
                .map
                .iter()
                .map(|(k, (_, ts))| (*ts, k.clone()))
                .collect();
            entries.sort_unstable_by_key(|(ts, _)| *ts);
            for (_, k) in entries.into_iter().take(64) {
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
    custom_meshes: HashMap<String, Arc<Mesh>>,
    pub(crate) voxel_grids: HashMap<String, Arc<crate::mesh::VoxelGrid>>,
    custom_counter: u64,
    pub restrict_fs_import: bool,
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
            custom_meshes: HashMap::new(),
            voxel_grids: HashMap::new(),
            custom_counter: 1,
            restrict_fs_import: false,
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
            custom_meshes: self.custom_meshes.clone(),
            voxel_grids: self.voxel_grids.clone(),
            custom_counter: self.custom_counter,
            restrict_fs_import: self.restrict_fs_import,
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
        let json = serde_json::to_string_pretty(&self.state)
            .map_err(|e| format!("serialize scene failed: {}", e))?;
        crate::mcp_roblox::write_file_auto(path, &json).map_err(|e| format!("write error: {}", e))?;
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
        let st: SceneState = serde_json::from_str(&raw)
            .map_err(|e| format!("invalid .mf project '{}': {}", path, e))?;
        self.snapshot_for_undo();
        let next_ver = self.state.version + 1;
        self.state = st;
        self.state.version = next_ver;
        if let Ok(mut cache) = self.mesh_cache.lock() {
            cache.map.clear();
        }
        Ok(())
    }

    pub fn exec(&mut self, script: &str) -> ExecReport {
        self.exec_inner(script, false)
    }

    /// Transactional execution: rolls back all state changes if any statement fails.
    #[allow(dead_code)]
    pub fn exec_atomic(&mut self, script: &str) -> ExecReport {
        self.exec_inner(script, true)
    }

    fn exec_inner(&mut self, script: &str, atomic: bool) -> ExecReport {
        let (expanded, truncated) = dsl_macro::expand_dsl_checked(script.trim_start_matches('\u{feff}'));
        let lines: Vec<String> = expanded
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty() && !s.starts_with('#') && !s.starts_with("//"))
            .collect();

        if lines.is_empty() {
            return ExecReport {
                ok: true,
                executed: 0,
                errors: Vec::new(),
                version: self.state.version,
                summary: self.summarize_with_dsl_len(Some(script.len())),
            };
        }

        let skip_snapshot = !atomic && lines.len() == 1 && {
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
        if truncated {
            errors.push("DSL expansion exceeded MAX_EXPANDED_LINES (2048); remaining statements were truncated.".into());
        }
        for line in &lines {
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

        if atomic && !errors.is_empty() && pushed_snapshot {
            if let Some(prev) = self.undo_stack.pop_back() {
                self.state = prev;
            }
            executed = 0;
        } else if executed == 0 && pushed_snapshot {
            self.undo_stack.pop_back();
        } else if executed > 0 {
            self.state.version += 1;
            self.gc_custom_meshes();
        }

        ExecReport {
            ok: errors.is_empty(),
            executed,
            errors,
            version: self.state.version,
            summary: self.summarize_with_dsl_len(Some(script.len())),
        }
    }

    fn exec_one(&mut self, line: &str) -> Result<(), String> {
        let tokens = tokenize(line);
        if tokens.is_empty() {
            return Ok(());
        }
        let cmd = tokens[0].to_lowercase();

        match cmd.as_str() {
            "clear" | "reset" => {
                let ver = self.state.version;
                self.state = SceneState::default();
                self.state.version = ver;
                // Keep custom_meshes alive for undo; gc_custom_meshes cleans unreachable entries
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
                if let Some(e) = tokens.get(1) {
                    self.state.env = e.to_lowercase();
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
            | "ring" | "lathe" | "extrude" | "tube" | "spline" | "taper_tube" | "sweep" | "profile_sweep" | "spring" | "helix" | "loft" | "sdf" | "sculpt" | "meta"
            | "terrain" | "gear" | "arch" | "stairs" | "text" | "quad" | "empty" | "pivot"
            | "hair_lock" | "hair" | "hair_strand" | "ribbon_curve"
            | "vfx_quad" | "billboard" | "vfx_arc" | "slash" | "vfx_dome" | "dome" | "vfx_cone" | "beam" | "vfx_ring" | "disc" | "vfx_sphere" | "vfx_shell" | "orb" | "vfx_ribbon" | "ribbon"
            | "vfx_beam" | "vfx_trail" | "vfx_lightning" | "vfx_orb" | "vfx_burst"
            | "vfx_mesh" | "vfx_mesh_slash" | "vfx_vortex_cone" | "vfx_pillar" | "vfx_debris" | "vfx_ground_crack"
            | "vfx_vox_orb" | "vfx_vox_spiral" | "vfx_vox_plume" | "vfx_vox_debris" => {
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
                let child = tokens.get(1).ok_or("usage: parent <child|pattern> <parent|none>")?;
                let par = tokens.get(2).map(|s| s.as_str()).unwrap_or("none");
                for o in &mut self.state.objects {
                    if cmds_ai::matches_wildcard(&o.id, child) && o.id != par {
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
            "fog" => self.cmd_fog(&tokens[1..]),
            "cam" | "camera" => self.cmd_cam(&tokens[1..]),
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
            "anim_preset" | "animclip" => self.cmd_anim_preset(&tokens[1..]),
            "import_poses" | "poses_import" => self.cmd_import_poses(&tokens[1..]),
            "rig" | "armature" => self.cmd_rig(&tokens[1..]),
            "ref_rig" | "ref" => self.cmd_ref_rig(&tokens[1..]),
            "bind" | "skin" => self.cmd_bind(&tokens[1..]),
            "attach" => self.cmd_attach(&tokens[1..]),
            "pose" => self.cmd_pose(&tokens[1..]),
            "ik" => self.cmd_ik(&tokens[1..]),
            "ik_track" | "ik_chain" => self.cmd_ik_track(&tokens[1..]),
            "foot_lock" | "footlock" => self.cmd_foot_lock(&tokens[1..]),
            "spring_bone" | "jiggle" => self.cmd_spring_bone(&tokens[1..]),
            "look_at" | "aim" => self.cmd_look_at(&tokens[1..]),
            "weight" => self.cmd_weight(&tokens[1..]),
            "follow_path" => self.cmd_follow_path(&tokens[1..]),
            // --- MULTI-ENGINE GAME DEV (GODOT 4 / UNREAL 5 / ROBLOX) ---
            "collider" | "col" => self.cmd_collider(&tokens[1..]),
            "socket" | "marker" => self.cmd_socket(&tokens[1..]),
            "morph" | "blendshape" => self.cmd_morph(&tokens[1..]),
            "event" | "notify" => self.cmd_event(&tokens[1..]),
            "cam_fov" | "fov_punch" => self.cmd_cam_fov(&tokens[1..]),
            "sfx" | "sound" => self.cmd_sfx(&tokens[1..]),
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
            "vox_stamp" | "px_stamp" => self.cmd_vox_stamp(&tokens[1..]),
            "vox_grid" | "vox_new" => self.cmd_vox_grid(&tokens[1..]),
            "vox_add" => self.cmd_vox_edit("add", &tokens[1..]),
            "vox_carve" | "vox_sub" => self.cmd_vox_edit("carve", &tokens[1..]),
            "vox_paint" => self.cmd_vox_edit("paint", &tokens[1..]),
            "vox_mirror" => self.cmd_vox_mirror(&tokens[1..]),
            "vox_bevel" => self.cmd_vox_rebuild(&tokens[1..], 0.08),
            "vox_rebuild" => self.cmd_vox_rebuild(&tokens[1..], 0.0),
            "scatter" => self.cmd_scatter(&tokens[1..]),
            "snap" => self.cmd_snap(&tokens[1..]),
            "mirror_obj" | "mclone" => self.cmd_mirror_obj(&tokens[1..]),
            "mirror_group" | "mgroup" => self.cmd_mirror_group(&tokens[1..]),
            "along" | "curve_array" => self.cmd_along(&tokens[1..]),
            "ring_array" | "ring_clone" => self.cmd_ring_array(&tokens[1..]),
            "palette" | "pal" => self.cmd_palette(&tokens[1..]),
            "mat_preset" | "mp" => self.cmd_mat_preset(&tokens[1..]),
            "kit" | "kitbash" => self.cmd_kit(&tokens[1..]),
            "forge" | "gen" => self.cmd_forge(&tokens[1..]),
            "shrinkwrap" | "project_onto" => self.cmd_shrinkwrap(&tokens[1..]),
            "sculpt_stroke" | "stroke" => self.cmd_sculpt_stroke(&tokens[1..]),
            "foliage" | "tree_gen" => self.cmd_foliage(&tokens[1..]),
            "cable" | "chain" | "rope" => self.cmd_cable(&tokens[1..]),
            "armor_shell" | "cloth_shell" => self.cmd_armor_shell(&tokens[1..]),
            "bake" | "bake_maps" => self.cmd_bake(&tokens[1..]),
            "import" => self.cmd_import(&tokens[1..]),
            _ => Err(format!("unknown command '{}'", cmd)),
        }
    }
}
