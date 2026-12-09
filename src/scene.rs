use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use crate::anim::{build_rig_anim_preset_for, AnimClip, TimelineState};
use crate::math::{Mat4, Vec3};
use crate::mesh::{apply_modifiers, create_primitive, csg_boolean, Mesh};
use crate::particles::EmitterDef;
use crate::presets::get_preset_dsl;
use crate::rig::{apply_lbs_skinning_world, compute_auto_skin_weights, solve_two_bone_ik, BoneDef, RigDef};
use crate::textures::TextureRecipe;
use crate::vfx::{vfx_template_stack, VfxLayer, VfxStack};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MaterialDef {
    pub id: String,
    pub color: String,
    pub roughness: f32,
    pub metallic: f32,
    pub emissive: String,
    pub emissive_intensity: f32,
    pub opacity: f32,
    #[serde(default)]
    pub clearcoat: f32,
    #[serde(default)]
    pub sss: f32,
    #[serde(default)]
    pub transmission: f32, // 0..1 physical dielectric glass/water refraction
    #[serde(default = "default_ior")]
    pub ior: f32,
    pub texture: Option<TextureRecipe>,
    pub uv_scale: [f32; 2],
    #[serde(default)]
    pub vfx: Option<String>,
    #[serde(default = "default_blend")]
    pub blend: String, // opaque | alpha | add
    #[serde(default = "default_shade")]
    pub shade: String, // pbr | toon | unlit
    #[serde(default)]
    pub outline: f32, // >0 inverted-hull ink outline width
    #[serde(default = "default_one")]
    pub bloom: f32, // emissive bloom multiplier (0=crisp no-bleed)
}

fn default_blend() -> String {
    "opaque".into()
}

fn default_shade() -> String {
    "pbr".into()
}

fn default_one() -> f32 {
    1.0
}

fn default_ior() -> f32 {
    1.5
}

impl MaterialDef {
    pub fn default_mat(id: &str) -> Self {
        Self {
            id: id.to_string(),
            color: "#b8c0cc".into(),
            roughness: 0.55,
            metallic: 0.1,
            emissive: "#000000".into(),
            emissive_intensity: 0.0,
            opacity: 1.0,
            clearcoat: 0.0,
            sss: 0.0,
            transmission: 0.0,
            ior: 1.5,
            texture: None,
            uv_scale: [1.0, 1.0],
            vfx: None,
            blend: "opaque".into(),
            shade: "pbr".into(),
            outline: 0.0,
            bloom: 1.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimDef {
    pub ry: f32,
    pub rx: f32,
    pub rz: f32,
    pub bob: f32,
    pub speed: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MorphDef {
    pub name: String,
    pub kind: String, // inflate|squash|stretch|twist|noise|damage|smile
    pub amount: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SocketDef {
    pub id: String,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub parent: Option<String>, // objId OR "rigId:boneName"
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneObject {
    pub id: String,
    pub kind: String,
    pub params: Vec<String>,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub scale: [f32; 3],
    pub material: String,
    pub parent: Option<String>,
    pub mods: Vec<String>,
    pub visible: bool,
    pub anim: Option<AnimDef>,
    #[serde(default)]
    pub rig_attach: Option<String>, // e.g. "hero:hand_r"
    #[serde(default)]
    pub collider: Option<String>, // box|convex|trimesh|capsule|hitbox|hurtbox|navmesh
    #[serde(default)]
    pub morphs: Vec<MorphDef>,
}

impl SceneObject {
    pub fn mesh_cache_key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.kind.hash(&mut h);
        self.params.hash(&mut h);
        self.mods.hash(&mut h);
        h.finish()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LightDef {
    pub id: String,
    pub kind: String, // dir | point | ambient
    pub pos: [f32; 3],
    pub color: String,
    pub intensity: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CameraDef {
    pub pos: [f32; 3],
    pub target: [f32; 3],
    pub fov: f32,
    #[serde(default)]
    pub dof: f32,
    #[serde(default)]
    pub roll: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneState {
    pub env: String,
    pub objects: Vec<SceneObject>,
    pub materials: BTreeMap<String, MaterialDef>,
    pub lights: Vec<LightDef>,
    pub camera: CameraDef,
    pub version: u64,
    #[serde(default)]
    pub vfx_stacks: BTreeMap<String, VfxStack>,
    #[serde(default)]
    pub rigs: BTreeMap<String, RigDef>,
    #[serde(default)]
    pub clips: BTreeMap<String, AnimClip>,
    #[serde(default)]
    pub timeline: TimelineState,
    #[serde(default)]
    pub sockets: Vec<SocketDef>,
    #[serde(default)]
    pub emitters: Vec<EmitterDef>,
}

impl Default for SceneState {
    fn default() -> Self {
        let mut materials = BTreeMap::new();
        materials.insert("default".into(), MaterialDef::default_mat("default"));
        Self {
            env: "studio".into(),
            objects: Vec::new(),
            materials,
            lights: vec![
                LightDef {
                    id: "key".into(),
                    kind: "dir".into(),
                    pos: [5.0, 9.0, 6.0],
                    color: "#fff8ee".into(),
                    intensity: 1.4,
                },
                LightDef {
                    id: "fill".into(),
                    kind: "dir".into(),
                    pos: [-6.0, 4.0, -4.0],
                    color: "#99bbff".into(),
                    intensity: 0.55,
                },
            ],
            camera: CameraDef {
                pos: [4.2, 3.0, 4.8],
                target: [0.0, 0.8, 0.0],
                fov: 45.0,
                dof: 0.0,
                roll: 0.0,
            },
            version: 1,
            vfx_stacks: BTreeMap::new(),
            rigs: BTreeMap::new(),
            clips: BTreeMap::new(),
            timeline: TimelineState::default(),
            sockets: Vec::new(),
            emitters: Vec::new(),
        }
    }
}

pub struct SceneEngine {
    pub state: SceneState,
    undo_stack: Vec<SceneState>,
    redo_stack: Vec<SceneState>,
    mesh_cache: Mutex<HashMap<u64, Arc<Mesh>>>,
    custom_meshes: HashMap<String, Arc<Mesh>>,
    custom_counter: u64,
}

impl Default for SceneEngine {
    fn default() -> Self {
        let mut eng = Self::empty();
        let _ = eng.exec(get_preset_dsl("robot").unwrap_or(""));
        eng.undo_stack.clear();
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
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            mesh_cache: Mutex::new(HashMap::new()),
            custom_meshes: HashMap::new(),
            custom_counter: 1,
        }
    }

    fn snapshot_for_undo(&mut self) {
        self.undo_stack.push(self.state.clone());
        if self.undo_stack.len() > 40 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn exec(&mut self, script: &str) -> ExecReport {
        self.snapshot_for_undo();
        let mut executed = 0usize;
        let mut errors = Vec::new();
        let stmts = split_statements(script);

        for raw in stmts {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
                continue;
            }
            match self.exec_one(line) {
                Ok(()) => executed += 1,
                Err(e) => errors.push(format!("{}: {}", line, e)),
            }
        }
        self.state.version += 1;
        ExecReport {
            ok: errors.is_empty(),
            executed,
            errors,
            version: self.state.version,
            summary: self.summarize(),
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
                self.custom_meshes.clear();
                if let Ok(mut c) = self.mesh_cache.lock() { c.clear(); }
                Ok(())
            }
            "undo" => {
                if let Some(prev) = self.undo_stack.pop() {
                    let target = self.undo_stack.pop().unwrap_or(prev);
                    self.redo_stack.push(self.state.clone());
                    self.state = target;
                }
                Ok(())
            }
            "redo" => {
                if let Some(next) = self.redo_stack.pop() {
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
            "preset" | "load" => {
                let name = tokens.get(1).ok_or("missing preset name")?;
                let dsl = get_preset_dsl(name).ok_or_else(|| format!("unknown preset '{}'", name))?;
                for sub in split_statements(dsl) {
                    let s = sub.trim();
                    if !s.is_empty() && !s.starts_with('#') {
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
            | "ring" | "lathe" | "extrude" | "tube" | "spring" | "helix" | "loft" | "sdf" | "sculpt" | "meta"
            | "terrain" | "gear" | "arch" | "stairs" | "text" | "quad" | "empty" | "pivot" | "group"
            | "vfx_quad" | "billboard" | "vfx_arc" | "slash" | "vfx_dome" | "dome" | "vfx_cone" | "beam" | "vfx_ring" | "disc" => {
                if tokens.len() < 2 {
                    return Err(format!("usage: {} <id> [params] [@x,y,z]", cmd));
                }
                self.cmd_add(&cmd, &tokens[1..])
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
                let id = tokens.get(1).ok_or("missing object id")?;
                self.state.objects.retain(|o| o.id != *id);
                Ok(())
            }
            "hide" => {
                let id = tokens.get(1).ok_or("missing object id")?;
                if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *id) { o.visible = false; }
                Ok(())
            }
            "show" => {
                let id = tokens.get(1).ok_or("missing object id")?;
                if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *id) { o.visible = true; }
                Ok(())
            }
            "parent" => {
                let child = tokens.get(1).ok_or("usage: parent <child> <parent|none>")?;
                let par = tokens.get(2).map(|s| s.as_str()).unwrap_or("none");
                if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *child) {
                    o.parent = if par == "none" || par == "-" { None } else { Some(par.to_string()) };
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
            "cam" | "camera" => self.cmd_cam(&tokens[1..]),
            "anim" => self.cmd_anim(&tokens[1..]),
            // --- AAA VFX, KEYFRAME TIMELINE & CHARACTER RIGGING ---
            "vfx" => self.cmd_vfx(&tokens[1..]),
            "timeline" => self.cmd_timeline(&tokens[1..]),
            "time" => {
                if let Some(t) = tokens.get(1).and_then(|s| s.parse::<f32>().ok()) {
                    self.state.timeline.time = t.max(0.0);
                }
                Ok(())
            }
            "clip" => self.cmd_clip(&tokens[1..]),
            "key" | "kf" => self.cmd_key(&tokens[1..]),
            "anim_preset" | "animclip" => self.cmd_anim_preset(&tokens[1..]),
            "rig" | "armature" => self.cmd_rig(&tokens[1..]),
            "bind" | "skin" => self.cmd_bind(&tokens[1..]),
            "attach" => self.cmd_attach(&tokens[1..]),
            "pose" => self.cmd_pose(&tokens[1..]),
            "ik" => self.cmd_ik(&tokens[1..]),
            // --- MULTI-ENGINE GAME DEV (GODOT 4 / UNREAL 5 / ROBLOX) ---
            "collider" | "col" => self.cmd_collider(&tokens[1..]),
            "socket" | "marker" => self.cmd_socket(&tokens[1..]),
            "morph" | "blendshape" => self.cmd_morph(&tokens[1..]),
            "event" | "notify" => self.cmd_event(&tokens[1..]),
            "emitter" | "particles" => self.cmd_emitter(&tokens[1..]),
            "brush" => self.cmd_brush(&tokens[1..]),
            // --- AI-SUPERPOWER & PRO BLENDER COMMANDS ---
            "bool" | "csg" => self.cmd_bool(&tokens[1..]),
            "ground" | "drop" => self.cmd_ground(&tokens[1..]),
            "stack" => self.cmd_stack(&tokens[1..]),
            "align" => self.cmd_align(&tokens[1..]),
            "fit" => self.cmd_fit(&tokens[1..]),
            "join" | "merge" => self.cmd_join(&tokens[1..]),
            "scatter" => self.cmd_scatter(&tokens[1..]),
            "import" => self.cmd_import(&tokens[1..]),
            _ => Err(format!("unknown command '{}'", cmd)),
        }
    }

    fn register_custom_mesh(&mut self, mesh: Mesh) -> String {
        let key = format!("custom_{}", self.custom_counter);
        self.custom_counter += 1;
        self.custom_meshes.insert(key.clone(), Arc::new(mesh));
        key
    }

    fn cmd_bool(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 3 {
            return Err("usage: bool <union|sub|inter> <idA> <idB> [outId]".into());
        }
        let op = args[0].to_lowercase();
        let id_a = &args[1];
        let id_b = &args[2];
        let out_id = args.get(3).cloned().unwrap_or_else(|| id_a.clone());

        let obj_a = self.state.objects.iter().find(|o| o.id == *id_a).ok_or("object A not found")?.clone();
        let obj_b = self.state.objects.iter().find(|o| o.id == *id_b).ok_or("object B not found")?.clone();

        let mut ma = (*self.get_object_mesh(&obj_a)).clone();
        ma.transform(self.world_matrix(id_a));
        let mut mb = (*self.get_object_mesh(&obj_b)).clone();
        mb.transform(self.world_matrix(id_b));

        let mut res = csg_boolean(&op, &ma, &mb);
        // Re-center pivot around mesh bounding center so future transforms feel natural
        let (mn, mx) = res.bounds();
        let center = (mn + mx) * 0.5;
        res.transform(Mat4::from_trs([-center.x, -center.y, -center.z], [0.0; 3], [1.0; 3]));
        let ckey = self.register_custom_mesh(res);

        // Remove consumed inputs if outId replaces idA
        if out_id == *id_a {
            self.state.objects.retain(|o| o.id != *id_a && o.id != *id_b);
        } else {
            self.state.objects.retain(|o| o.id != out_id);
        }

        self.state.objects.push(SceneObject {
            id: out_id,
            kind: "custom".into(),
            params: vec![ckey],
            pos: center.to_arr(),
            rot: [0.0; 3],
            scale: [1.0; 3],
            material: obj_a.material,
            parent: None,
            mods: Vec::new(),
            visible: true,
            anim: None,
            rig_attach: None,
            collider: None,
            morphs: Vec::new(),
        });
        Ok(())
    }

    fn world_bounds(&self, obj: &SceneObject) -> (Vec3, Vec3) {
        let m = self.get_object_mesh(obj);
        let wm = self.world_matrix(&obj.id);
        if m.positions.is_empty() {
            return (Vec3::from_arr(obj.pos), Vec3::from_arr(obj.pos));
        }
        let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for &p in &m.positions {
            let wp = wm.transform_point(Vec3::from_arr(p));
            mn = mn.min(wp);
            mx = mx.max(wp);
        }
        (mn, mx)
    }

    fn cmd_ground(&mut self, args: &[String]) -> Result<(), String> {
        let target = args.first().map(|s| s.as_str()).unwrap_or("all");
        let y_floor = args.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
        let ids: Vec<String> = if target == "all" {
            self.state.objects.iter().map(|o| o.id.clone()).collect()
        } else {
            vec![target.to_string()]
        };
        for id in ids {
            if let Some(obj) = self.state.objects.iter().find(|o| o.id == id).cloned() {
                let (mn, _) = self.world_bounds(&obj);
                let dy = y_floor - mn.y;
                if let Some(mut_o) = self.state.objects.iter_mut().find(|o| o.id == id) {
                    mut_o.pos[1] += dy;
                }
            }
        }
        Ok(())
    }

    fn cmd_stack(&mut self, args: &[String]) -> Result<(), String> {
        // stack <topId> on <baseId> [gap]  OR  stack <topId> <baseId> [gap]
        if args.len() < 2 {
            return Err("usage: stack <topId> [on] <baseId> [gap]".into());
        }
        let top_id = &args[0];
        let (base_id, gap_idx) = if args[1].eq_ignore_ascii_case("on") && args.len() >= 3 {
            (&args[2], 3)
        } else {
            (&args[1], 2)
        };
        let gap = args.get(gap_idx).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);

        let top = self.state.objects.iter().find(|o| o.id == *top_id).ok_or("top object not found")?.clone();
        let base = self.state.objects.iter().find(|o| o.id == *base_id).ok_or("base object not found")?.clone();
        let (tmn, tmx) = self.world_bounds(&top);
        let (bmn, bmx) = self.world_bounds(&base);
        let tc = (tmn + tmx) * 0.5;
        let bc = (bmn + bmx) * 0.5;

        let dx = bc.x - tc.x;
        let dy = (bmx.y + gap) - tmn.y;
        let dz = bc.z - tc.z;
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *top_id) {
            o.pos[0] += dx;
            o.pos[1] += dy;
            o.pos[2] += dz;
        }
        Ok(())
    }

    fn cmd_align(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: align <id> <targetId> [x|y|z|xy|xz|center]".into());
        }
        let id = &args[0];
        let tid = &args[1];
        let mode = args.get(2).map(|s| s.to_lowercase()).unwrap_or_else(|| "xz".into());
        let obj = self.state.objects.iter().find(|o| o.id == *id).ok_or("object not found")?.clone();
        let tgt = self.state.objects.iter().find(|o| o.id == *tid).ok_or("target not found")?.clone();
        let (omn, omx) = self.world_bounds(&obj);
        let (tmn, tmx) = self.world_bounds(&tgt);
        let oc = (omn + omx) * 0.5;
        let tc = (tmn + tmx) * 0.5;

        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *id) {
            if mode.contains('x') || mode == "center" { o.pos[0] += tc.x - oc.x; }
            if mode.contains('y') || mode == "center" { o.pos[1] += tc.y - oc.y; }
            if mode.contains('z') || mode == "center" { o.pos[2] += tc.z - oc.z; }
        }
        Ok(())
    }

    fn cmd_fit(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: fit <id> <w,h,d>".into());
        }
        let id = &args[0];
        let dims = parse_scale3(&args[1]);
        let obj = self.state.objects.iter().find(|o| o.id == *id).ok_or("object not found")?.clone();
        let (mn, mx) = self.world_bounds(&obj);
        let cur = mx - mn;
        if let Some(o) = self.state.objects.iter_mut().find(|o| o.id == *id) {
            if cur.x > 1e-4 && dims[0] > 0.0 { o.scale[0] *= dims[0] / cur.x; }
            if cur.y > 1e-4 && dims[1] > 0.0 { o.scale[1] *= dims[1] / cur.y; }
            if cur.z > 1e-4 && dims[2] > 0.0 { o.scale[2] *= dims[2] / cur.z; }
        }
        Ok(())
    }

    fn cmd_join(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: join <newId> <id1,id2,...>".into());
        }
        let new_id = args[0].clone();
        let list: Vec<String> = args[1..].iter().flat_map(|a| a.split(',').map(|s| s.trim().to_string())).filter(|s| !s.is_empty()).collect();
        let mut combined = Mesh::new();
        let mut mat = "default".to_string();
        for (idx, id) in list.iter().enumerate() {
            if let Some(o) = self.state.objects.iter().find(|o| o.id == *id) {
                if idx == 0 { mat = o.material.clone(); }
                let mut m = (*self.get_object_mesh(o)).clone();
                m.transform(self.world_matrix(id));
                combined.merge(&m);
            }
        }
        if combined.positions.is_empty() {
            return Err("no valid objects to join".into());
        }
        let (mn, mx) = combined.bounds();
        let center = (mn + mx) * 0.5;
        combined.transform(Mat4::from_trs([-center.x, -center.y, -center.z], [0.0; 3], [1.0; 3]));
        let ckey = self.register_custom_mesh(combined);
        self.state.objects.retain(|o| !list.contains(&o.id) && o.id != new_id);
        self.state.objects.push(SceneObject {
            id: new_id,
            kind: "custom".into(),
            params: vec![ckey],
            pos: center.to_arr(),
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
        });
        Ok(())
    }

    fn cmd_scatter(&mut self, args: &[String]) -> Result<(), String> {
        // scatter <srcId> [on] <surfId> <count> [seed] [smin,smax]
        if args.len() < 3 {
            return Err("usage: scatter <srcId> on <surfId> <count> [seed] [smin,smax]".into());
        }
        let src_id = &args[0];
        let (surf_id, off) = if args[1].eq_ignore_ascii_case("on") && args.len() >= 4 {
            (&args[2], 3)
        } else {
            (&args[1], 2)
        };
        let count: usize = args.get(off).and_then(|s| s.parse().ok()).unwrap_or(10).clamp(1, 120);
        let seed: u64 = args.get(off + 1).and_then(|s| s.parse().ok()).unwrap_or(42);
        let (smin, smax) = args
            .get(off + 2)
            .map(|s| {
                let p: Vec<f32> = s.split(',').filter_map(|x| x.parse().ok()).collect();
                (p.first().copied().unwrap_or(0.7), p.get(1).copied().unwrap_or(1.3))
            })
            .unwrap_or((0.75, 1.25));

        let src = self.state.objects.iter().find(|o| o.id == *src_id).ok_or("source object not found")?.clone();
        let surf = self.state.objects.iter().find(|o| o.id == *surf_id).ok_or("surface object not found")?.clone();

        let (src_mn, _) = self.world_bounds(&src);
        let src_base_offset = src.pos[1] - src_mn.y;

        let mut sm = (*self.get_object_mesh(&surf)).clone();
        sm.transform(self.world_matrix(surf_id));
        if sm.indices.len() < 3 {
            return Err("surface has no triangles".into());
        }
        let tri_count = sm.indices.len() / 3;
        let mut rng = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut next_f = || -> f32 {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((rng >> 33) as f32) / (u32::MAX as f32 * 0.5)
        };

        for i in 0..count {
            let t_idx = ((next_f() * tri_count as f32) as usize).min(tri_count - 1);
            let p0 = Vec3::from_arr(sm.positions[sm.indices[t_idx * 3] as usize]);
            let p1 = Vec3::from_arr(sm.positions[sm.indices[t_idx * 3 + 1] as usize]);
            let p2 = Vec3::from_arr(sm.positions[sm.indices[t_idx * 3 + 2] as usize]);
            let mut r1 = next_f();
            let mut r2 = next_f();
            if r1 + r2 > 1.0 { r1 = 1.0 - r1; r2 = 1.0 - r2; }
            let pt = p0 + (p1 - p0) * r1 + (p2 - p0) * r2;

            let sc = smin + (smax - smin) * next_f();
            let rot_y = next_f() * 360.0;
            let mut inst = src.clone();
            inst.id = format!("{}_sc{}", src_id, i + 1);
            inst.scale = [src.scale[0] * sc, src.scale[1] * sc, src.scale[2] * sc];
            inst.rot = [src.rot[0], rot_y, src.rot[2]];
            inst.pos = [pt.x, pt.y + src_base_offset * sc, pt.z];
            inst.parent = None;
            self.state.objects.push(inst);
        }
        Ok(())
    }

    fn cmd_import(&mut self, args: &[String]) -> Result<(), String> {
        if args.len() < 2 {
            return Err("usage: import <id> <path.obj|path.glb> [@x,y,z] [m=mat]".into());
        }
        let id = args[0].clone();
        let path = &args[1];
        let mesh = if path.to_lowercase().ends_with(".glb") {
            let bytes = fs::read(path).map_err(|e| format!("read {}: {}", path, e))?;
            Mesh::from_glb(&bytes)?
        } else {
            let content = fs::read_to_string(path).map_err(|e| format!("read {}: {}", path, e))?;
            let m = Mesh::from_obj(&content);
            if m.positions.is_empty() { return Err("OBJ file had 0 vertices".into()); }
            m
        };
        let ckey = self.register_custom_mesh(mesh);
        let mut pos = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut mat = "default".to_string();
        for tok in &args[2..] {
            if let Some(rest) = tok.strip_prefix('@') { pos = parse_vec3(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "s" | "scale" => scale = parse_scale3(v),
                    "m" | "mat" => mat = v.to_string(),
                    _ => {}
                }
            }
        }
        self.state.objects.retain(|o| o.id != id);
        self.state.objects.push(SceneObject {
            id,
            kind: "custom".into(),
            params: vec![ckey],
            pos,
            rot: [0.0; 3],
            scale,
            material: mat,
            parent: None,
            mods: Vec::new(),
            visible: true,
            anim: None,
            rig_attach: None,
            collider: None,
            morphs: Vec::new(),
        });
        Ok(())
    }

    fn cmd_add(&mut self, kind: &str, args: &[String]) -> Result<(), String> {
        let id = args[0].clone();
        let mut params = Vec::new();
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut scale = [1.0f32; 3];
        let mut material = "default".to_string();
        let mut parent = None;
        let mut mods = Vec::new();

        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                pos = parse_vec3(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "pos" | "p" => pos = parse_vec3(v),
                    "rot" | "r" => rot = parse_vec3(v),
                    "scale" | "s" => scale = parse_scale3(v),
                    "mat" | "m" => material = v.to_string(),
                    "parent" | "par" => parent = Some(v.to_string()),
                    "mod" => mods.push(v.to_string()),
                    _ => {}
                }
            } else if tok.contains(';') || tok.contains('|') || kind.eq_ignore_ascii_case("text") {
                params.push(tok.clone());
            } else if tok.contains(',') {
                for p in tok.split(',') {
                    params.push(p.trim().to_string());
                }
            } else {
                params.push(tok.clone());
            }
        }

        if material.starts_with('#') {
            let mat_id = format!("c_{}", material.trim_start_matches('#'));
            self.state.materials.entry(mat_id.clone()).or_insert_with(|| {
                let mut m = MaterialDef::default_mat(&mat_id);
                m.color = material.clone();
                m
            });
            material = mat_id;
        } else if !self.state.materials.contains_key(&material) {
            self.state.materials.insert(material.clone(), MaterialDef::default_mat(&material));
        }

        let obj = SceneObject {
            id: id.clone(),
            kind: kind.to_lowercase(),
            params,
            pos,
            rot,
            scale,
            material,
            parent,
            mods,
            visible: true,
            anim: None,
            rig_attach: None,
            collider: None,
            morphs: Vec::new(),
        };

        if let Some(existing) = self.state.objects.iter_mut().find(|o| o.id == id) {
            *existing = obj;
        } else {
            self.state.objects.push(obj);
        }
        Ok(())
    }

    fn cmd_mat(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: mat <id> [#hex] [r=0.5] [m=0.2] [e=#hex] [ei=1] [tex=recipe]")?.clone();
        let entry = self.state.materials.entry(id.clone()).or_insert_with(|| MaterialDef::default_mat(&id));
        for tok in &args[1..] {
            if tok.starts_with('#') {
                entry.color = tok.clone();
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "c" | "color" => entry.color = v.to_string(),
                    "r" | "rough" | "roughness" => entry.roughness = v.parse::<f32>().unwrap_or(0.5).clamp(0.02, 1.0),
                    "m" | "metal" | "metallic" => entry.metallic = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "e" | "emissive" => entry.emissive = v.to_string(),
                    "ei" => entry.emissive_intensity = v.parse::<f32>().unwrap_or(1.0).max(0.0),
                    "o" | "opacity" => entry.opacity = v.parse::<f32>().unwrap_or(1.0).clamp(0.05, 1.0),
                    "cc" | "clearcoat" => entry.clearcoat = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "sss" => entry.sss = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "tr" | "transmission" | "glass" => entry.transmission = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "ior" => entry.ior = v.parse::<f32>().unwrap_or(1.5).clamp(1.0, 2.6),
                    "tex" | "texture" => {
                        entry.texture = if v == "none" || v == "-" { None } else { Some(TextureRecipe::parse(v)) };
                    }
                    "uv" => {
                        let parts: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                        if parts.len() == 1 { entry.uv_scale = [parts[0], parts[0]]; }
                        else if parts.len() >= 2 { entry.uv_scale = [parts[0], parts[1]]; }
                    }
                    "vfx" => {
                        if v == "none" || v == "-" {
                            entry.vfx = None;
                            entry.blend = "opaque".into();
                        } else {
                            entry.vfx = Some(v.to_string());
                            if entry.blend == "opaque" {
                                entry.blend = "add".into();
                            }
                        }
                    }
                    "blend" => {
                        entry.blend = match v.to_lowercase().as_str() {
                            "add" | "additive" => "add".into(),
                            "alpha" | "blend" => "alpha".into(),
                            _ => "opaque".into(),
                        };
                    }
                    "shade" => {
                        entry.shade = match v.to_lowercase().as_str() {
                            "unlit" | "flat" | "pixel" => "unlit".into(),
                            "toon" | "cel" => "toon".into(),
                            _ => "pbr".into(),
                        };
                    }
                    "unlit" => {
                        if v != "0" && !v.eq_ignore_ascii_case("false") { entry.shade = "unlit".into(); }
                    }
                    "toon" | "cel" => {
                        if v != "0" && !v.eq_ignore_ascii_case("false") { entry.shade = "toon".into(); }
                    }
                    "outline" | "ink" => entry.outline = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 0.25),
                    "bloom" => entry.bloom = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 3.0),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn cmd_tex(&mut self, args: &[String]) -> Result<(), String> {
        let mat_id = args.first().ok_or("usage: tex <matId> <recipe>")?.clone();
        let recipe_str = args.get(1).ok_or("missing texture recipe")?.as_str();
        let entry = self.state.materials.entry(mat_id.clone()).or_insert_with(|| MaterialDef::default_mat(&mat_id));
        entry.texture = if recipe_str == "none" { None } else { Some(TextureRecipe::parse(recipe_str)) };
        Ok(())
    }

    fn cmd_mod(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: mod <objId> <modifier|clear>")?;
        let spec = args.get(1).ok_or("missing modifier spec")?;
        let obj = self.state.objects.iter_mut().find(|o| o.id == *id).ok_or("object not found")?;
        if spec == "clear" { obj.mods.clear(); } else { obj.mods.push(spec.clone()); }
        Ok(())
    }

    fn cmd_transform(&mut self, field: &str, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("missing object id")?;
        let vals = args.get(1).ok_or("missing x,y,z")?;
        let obj = self.state.objects.iter_mut().find(|o| o.id == *id).ok_or("object not found")?;
        match field {
            "pos" => obj.pos = parse_vec3(vals.trim_start_matches('@')),
            "rot" => obj.rot = parse_vec3(vals),
            "scale" => obj.scale = parse_scale3(vals),
            _ => {}
        }
        Ok(())
    }

    fn cmd_set(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: set <objId> key=val ...")?;
        let obj = self.state.objects.iter_mut().find(|o| o.id == *id).ok_or("object not found")?;
        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') {
                obj.pos = parse_vec3(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "pos" | "p" => obj.pos = parse_vec3(v),
                    "rot" | "r" => obj.rot = parse_vec3(v),
                    "scale" | "s" => obj.scale = parse_scale3(v),
                    "mat" | "m" => obj.material = v.to_string(),
                    "vis" | "visible" => obj.visible = v != "0" && v != "false",
                    "params" => obj.params = v.split(',').map(|x| x.to_string()).collect(),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn cmd_clone(&mut self, args: &[String]) -> Result<(), String> {
        let src_id = args.first().ok_or("usage: clone <srcId> <newId> [@x,y,z]")?;
        let new_id = args.get(1).ok_or("missing newId")?.clone();
        let mut copy = self.state.objects.iter().find(|o| o.id == *src_id).ok_or("source object not found")?.clone();
        copy.id = new_id.clone();
        for tok in &args[2..] {
            if let Some(rest) = tok.strip_prefix('@') { copy.pos = parse_vec3(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "rot" | "r" => copy.rot = parse_vec3(v),
                    "scale" | "s" => copy.scale = parse_scale3(v),
                    "mat" | "m" => copy.material = v.to_string(),
                    _ => {}
                }
            }
        }
        self.state.objects.retain(|o| o.id != new_id);
        self.state.objects.push(copy);
        Ok(())
    }

    fn cmd_light(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: light <id> <dir|point> [@x,y,z] [c=#hex] [i=1.5]")?.clone();
        if id == "clear" { self.state.lights.clear(); return Ok(()); }
        let mut kind = "point".to_string();
        let mut pos = [3.0, 5.0, 3.0];
        let mut color = "#ffffff".to_string();
        let mut intensity = 1.5f32;
        for tok in &args[1..] {
            if *tok == "dir" || *tok == "point" || *tok == "ambient" { kind = tok.clone(); }
            else if let Some(rest) = tok.strip_prefix('@') { pos = parse_vec3(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "c" | "color" => color = v.to_string(),
                    "i" | "intensity" => intensity = v.parse().unwrap_or(1.5),
                    _ => {}
                }
            }
        }
        let light = LightDef { id: id.clone(), kind, pos, color, intensity };
        if let Some(ex) = self.state.lights.iter_mut().find(|l| l.id == id) { *ex = light; }
        else { self.state.lights.push(light); }
        Ok(())
    }

    fn cmd_cam(&mut self, args: &[String]) -> Result<(), String> {
        let mut next_is_target = false;
        for tok in args {
            if tok == "->" { next_is_target = true; }
            else if next_is_target { self.state.camera.target = parse_vec3(tok); next_is_target = false; }
            else if let Some(rest) = tok.strip_prefix('@') { self.state.camera.pos = parse_vec3(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "fov" => self.state.camera.fov = v.parse::<f32>().unwrap_or(45.0).clamp(15.0, 110.0),
                    "target" | "t" => self.state.camera.target = parse_vec3(v),
                    "dof" | "aperture" => self.state.camera.dof = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 0.35),
                    "roll" => self.state.camera.roll = v.parse::<f32>().unwrap_or(0.0).clamp(-180.0, 180.0),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn cmd_anim(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: anim <objId> [ry=60] [bob=0.2] [speed=1] | clear")?;
        let obj = self.state.objects.iter_mut().find(|o| o.id == *id).ok_or("object not found")?;
        if args.get(1).map(|s| s.as_str()) == Some("clear") { obj.anim = None; return Ok(()); }
        let mut anim = obj.anim.clone().unwrap_or(AnimDef { ry: 0.0, rx: 0.0, rz: 0.0, bob: 0.0, speed: 1.0 });
        for tok in &args[1..] {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "ry" => anim.ry = v.parse().unwrap_or(0.0),
                    "rx" => anim.rx = v.parse().unwrap_or(0.0),
                    "rz" => anim.rz = v.parse().unwrap_or(0.0),
                    "bob" => anim.bob = v.parse().unwrap_or(0.0),
                    "speed" => anim.speed = v.parse().unwrap_or(1.0),
                    _ => {}
                }
            }
        }
        obj.anim = Some(anim);
        Ok(())
    }

    // --- AAA VFX Layered Stack Command ---
    fn apply_vfx_layer_props(layer: &mut VfxLayer, toks: &[String]) {
        for tok in toks {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "pattern" | "pat" | "p" => layer.pattern = v.to_lowercase(),
                    "blend" | "b" => layer.blend = v.to_lowercase(),
                    "c1" => layer.c1 = v.to_string(),
                    "c2" => layer.c2 = v.to_string(),
                    "scale" | "s" => {
                        let parts: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                        if parts.len() == 1 { layer.scale = [parts[0], parts[0]]; }
                        else if parts.len() >= 2 { layer.scale = [parts[0], parts[1]]; }
                    }
                    "pan" | "uv" => {
                        let parts: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                        if parts.len() >= 2 { layer.pan = [parts[0], parts[1]]; }
                        else if parts.len() == 1 { layer.pan = [parts[0], parts[0]]; }
                    }
                    "rot" | "r" => layer.rot = v.parse().unwrap_or(0.0),
                    "polar" => layer.polar = v == "1" || v.eq_ignore_ascii_case("true"),
                    "warp" | "w" => layer.warp = v.parse().unwrap_or(0.0),
                    "start" | "delay" => layer.start = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "dur" | "life" => layer.dur = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "interval" | "int" | "every" => layer.interval = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "fi" | "fade_in" => layer.fade_in = v.parse::<f32>().unwrap_or(0.1).clamp(0.0, 0.5),
                    "fo" | "fade_out" => layer.fade_out = v.parse::<f32>().unwrap_or(0.25).clamp(0.0, 0.5),
                    "erode" | "dissolve" => layer.erode = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
                    "edge" | "edge_glow" => layer.edge_glow = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 3.0),
                    "i" | "int_hdr" | "intensity" => layer.intensity = v.parse::<f32>().unwrap_or(2.0).clamp(0.0, 8.0),
                    "o" | "opacity" => layer.opacity = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 1.0),
                    "seed" => layer.seed = v.parse().unwrap_or(1),
                    "on" | "enabled" => layer.enabled = v != "0" && !v.eq_ignore_ascii_case("false"),
                    _ => {}
                }
            }
        }
    }

    fn cmd_vfx(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: vfx <id> template|new|add|set|del|toggle|move|bind|clear ...")?.clone();
        let sub = args.get(1).map(|s| s.to_lowercase()).unwrap_or_else(|| "new".into());
        match sub.as_str() {
            "template" | "tpl" | "preset" => {
                let tpl = args.get(2).map(|s| s.as_str()).unwrap_or("fireball");
                let stack = vfx_template_stack(tpl, &id);
                let dur = stack.duration;
                self.state.vfx_stacks.insert(id.clone(), stack);
                if self.state.timeline.duration < dur {
                    self.state.timeline.duration = dur;
                }
                Ok(())
            }
            "new" | "config" => {
                let entry = self.state.vfx_stacks.entry(id.clone()).or_insert_with(|| VfxStack::new(&id));
                for tok in &args[2..] {
                    if let Some((k, v)) = tok.split_once('=') {
                        match k.to_lowercase().as_str() {
                            "blend" | "b" => entry.blend = if v.eq_ignore_ascii_case("alpha") { "alpha".into() } else { "add".into() },
                            "dur" | "duration" => entry.duration = v.parse::<f32>().unwrap_or(2.4).max(0.2),
                            _ => {}
                        }
                    }
                }
                Ok(())
            }
            "add" | "layer" => {
                let lid = args.get(2).ok_or("usage: vfx <id> add <layerId> <pattern> [opts...]")?.clone();
                let pat = args.get(3).map(|s| s.as_str()).unwrap_or("fbm");
                let entry = self.state.vfx_stacks.entry(id.clone()).or_insert_with(|| VfxStack::new(&id));
                let mut layer = VfxLayer::default_for(&lid, pat);
                if args.len() > 4 {
                    Self::apply_vfx_layer_props(&mut layer, &args[4..]);
                }
                if let Some(ex) = entry.layers.iter_mut().find(|l| l.id == lid) {
                    *ex = layer;
                } else {
                    entry.layers.push(layer);
                }
                Ok(())
            }
            "set" => {
                let lid = args.get(2).ok_or("usage: vfx <id> set <layerId> key=val ...")?;
                let stack = self.state.vfx_stacks.get_mut(&id).ok_or("vfx stack not found")?;
                let layer = stack.layers.iter_mut().find(|l| l.id == *lid).ok_or("vfx layer not found")?;
                if args.len() > 3 {
                    Self::apply_vfx_layer_props(layer, &args[3..]);
                }
                Ok(())
            }
            "del" | "rm" => {
                if let Some(lid) = args.get(2) {
                    if let Some(stack) = self.state.vfx_stacks.get_mut(&id) {
                        stack.layers.retain(|l| l.id != *lid);
                    }
                } else {
                    self.state.vfx_stacks.remove(&id);
                }
                Ok(())
            }
            "toggle" => {
                let lid = args.get(2).ok_or("missing layer id")?;
                if let Some(stack) = self.state.vfx_stacks.get_mut(&id) {
                    if let Some(l) = stack.layers.iter_mut().find(|l| l.id == *lid) {
                        l.enabled = !l.enabled;
                    }
                }
                Ok(())
            }
            "move" => {
                let lid = args.get(2).ok_or("missing layer id")?;
                let dir = args.get(3).map(|s| s.as_str()).unwrap_or("up");
                if let Some(stack) = self.state.vfx_stacks.get_mut(&id) {
                    if let Some(pos) = stack.layers.iter().position(|l| l.id == *lid) {
                        if dir == "up" && pos > 0 {
                            stack.layers.swap(pos, pos - 1);
                        } else if dir == "down" && pos + 1 < stack.layers.len() {
                            stack.layers.swap(pos, pos + 1);
                        }
                    }
                }
                Ok(())
            }
            "bind" | "mat" => {
                let mat_id = args.get(2).ok_or("usage: vfx <id> bind <matId>")?.clone();
                let blend = self.state.vfx_stacks.get(&id).map(|s| s.blend.clone()).unwrap_or_else(|| "add".into());
                let m = self.state.materials.entry(mat_id.clone()).or_insert_with(|| MaterialDef::default_mat(&mat_id));
                m.vfx = Some(id);
                m.blend = blend;
                Ok(())
            }
            "clear" => {
                if let Some(stack) = self.state.vfx_stacks.get_mut(&id) {
                    stack.layers.clear();
                }
                Ok(())
            }
            _ => Err(format!("unknown vfx subcommand '{}'", sub)),
        }
    }

    // --- Timeline, Keyframe Animation & Clips ---
    fn cmd_timeline(&mut self, args: &[String]) -> Result<(), String> {
        for tok in args {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "t" | "time" => self.state.timeline.time = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "dur" | "duration" => self.state.timeline.duration = v.parse::<f32>().unwrap_or(2.4).max(0.1),
                    "fps" => self.state.timeline.fps = v.parse::<f32>().unwrap_or(30.0).clamp(5.0, 120.0),
                    "loop" => self.state.timeline.looping = v != "0" && !v.eq_ignore_ascii_case("false"),
                    "clip" => self.state.timeline.active_clip = v.to_string(),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn cmd_clip(&mut self, args: &[String]) -> Result<(), String> {
        let name = args.first().ok_or("usage: clip <name> [dur=2.4] | clip del <name>")?.clone();
        if name == "del" {
            if let Some(target) = args.get(1) {
                self.state.clips.remove(target);
            }
            return Ok(());
        }
        let mut dur = self.state.timeline.duration;
        for tok in &args[1..] {
            if let Some((k, v)) = tok.split_once('=') {
                if k == "dur" || k == "duration" {
                    dur = v.parse::<f32>().unwrap_or(2.4).max(0.1);
                }
            }
        }
        let clip = self.state.clips.entry(name.clone()).or_insert_with(|| AnimClip::new(&name, dur));
        clip.duration = dur;
        self.state.timeline.active_clip = name;
        self.state.timeline.duration = dur;
        Ok(())
    }

    fn cmd_key(&mut self, args: &[String]) -> Result<(), String> {
        let target = args.first().ok_or("usage: key <obj|rig:bone> <pos|rot|scale> <time> <x,y,z> [ease=smooth]")?;
        if args.get(1).map(|s| s.as_str()) == Some("clear") {
            let cname = self.state.timeline.active_clip.clone();
            if let Some(c) = self.state.clips.get_mut(&cname) {
                c.tracks.retain(|tr| tr.target != *target);
            }
            return Ok(());
        }
        let prop = args.get(1).ok_or("missing property pos|rot|scale")?;
        let t: f32 = args.get(2).ok_or("missing time")?.parse().map_err(|_| "invalid time")?;
        let val = parse_vec3(args.get(3).ok_or("missing x,y,z value")?);
        let mut ease = "smooth".to_string();
        for tok in args.get(4..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                if k == "ease" || k == "e" { ease = v.to_lowercase(); }
            }
        }
        let cname = self.state.timeline.active_clip.clone();
        let def_dur = self.state.timeline.duration;
        let clip = self.state.clips.entry(cname).or_insert_with(|| AnimClip::new(&self.state.timeline.active_clip, def_dur));
        clip.set_key(target, prop, t, val, &ease);
        if clip.duration > self.state.timeline.duration {
            self.state.timeline.duration = clip.duration;
        }
        Ok(())
    }

    fn cmd_anim_preset(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: anim_preset <rigId> <idle|walk|run|slash|jump|wave>")?;
        let preset = args.get(1).map(|s| s.as_str()).unwrap_or("walk");
        let bone_names: Vec<String> = self
            .state
            .rigs
            .get(rig_id)
            .ok_or_else(|| format!("rig '{}' not found", rig_id))?
            .bones
            .iter()
            .map(|b| b.name.clone())
            .collect();
        let clip = build_rig_anim_preset_for(rig_id, preset, &bone_names);
        let dur = clip.duration;
        let cname = clip.name.clone();
        self.state.clips.insert(cname.clone(), clip);
        self.state.timeline.active_clip = cname;
        self.state.timeline.duration = dur;
        Ok(())
    }

    // --- Character Rigging, Auto-Skinning & 2-Bone IK ---
    fn cmd_rig(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: rig <id> humanoid|r15|mixamo|quadruped [h=1.8] [@x,y,z] | bone <name> <parent|none> <hx,hy,hz> <tx,ty,tz>")?.clone();
        let sub = args.get(1).map(|s| s.to_lowercase()).unwrap_or_else(|| "humanoid".into());
        match sub.as_str() {
            "humanoid" | "biped" | "r15" | "roblox" | "mixamo" | "quadruped" | "quad" => {
                let mut h = if sub.starts_with("quad") { 1.1f32 } else { 1.8f32 };
                let mut origin = [0.0f32; 3];
                for tok in &args[2..] {
                    if let Some(rest) = tok.strip_prefix('@') { origin = parse_vec3(rest); }
                    else if let Some((k, v)) = tok.split_once('=') {
                        if k == "h" || k == "height" { h = v.parse().unwrap_or(h); }
                    } else if let Ok(v) = tok.parse::<f32>() {
                        h = v;
                    }
                }
                let rig = match sub.as_str() {
                    "r15" | "roblox" => RigDef::r15(&id, h, origin),
                    "mixamo" => RigDef::mixamo(&id, h, origin),
                    s if s.starts_with("quad") => RigDef::quadruped(&id, h, origin),
                    _ => RigDef::humanoid(&id, h, origin),
                };
                self.state.rigs.insert(id, rig);
                Ok(())
            }
            "bone" => {
                let bname = args.get(2).ok_or("missing bone name")?.clone();
                let par_raw = args.get(3).map(|s| s.as_str()).unwrap_or("none");
                let head = parse_vec3(args.get(4).map(|s| s.as_str()).unwrap_or("0,0,0"));
                let tail = parse_vec3(args.get(5).map(|s| s.as_str()).unwrap_or("0,0.4,0"));
                let parent = if par_raw == "none" || par_raw == "-" { None } else { Some(par_raw.to_string()) };
                let rig = self.state.rigs.entry(id.clone()).or_insert_with(|| RigDef::empty(&id, [0.0; 3]));
                let bone = BoneDef { name: bname.clone(), parent, head, tail, rot: [0.0; 3], pos_offset: [0.0; 3] };
                if let Some(ex) = rig.bones.iter_mut().find(|b| b.name == bname) { *ex = bone; }
                else { rig.bones.push(bone); }
                Ok(())
            }
            "del" | "rm" => {
                self.state.rigs.remove(&id);
                Ok(())
            }
            "root_motion" | "root" => {
                let rig = self.state.rigs.get_mut(&id).ok_or_else(|| format!("rig '{}' not found", id))?;
                rig.enable_root_motion();
                Ok(())
            }
            _ => Err(format!("unknown rig command '{}'", sub)),
        }
    }

    fn cmd_bind(&mut self, args: &[String]) -> Result<(), String> {
        let target = args.first().ok_or("usage: bind <objId|all> <rigId> [smooth=2.8]")?;
        let rig_id = args.get(1).ok_or("missing rig id")?;
        let mut smooth = None;
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                if k == "smooth" || k == "s" { smooth = v.parse::<f32>().ok(); }
            }
        }
        let ids: Vec<String> = if target == "all" {
            self.state.objects.iter().filter(|o| o.rig_attach.is_none()).map(|o| o.id.clone()).collect()
        } else {
            if !self.state.objects.iter().any(|o| o.id == *target) {
                return Err(format!("object '{}' not found", target));
            }
            vec![target.clone()]
        };
        let rig = self.state.rigs.get_mut(rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        if let Some(sp) = smooth { rig.smooth_power = sp.clamp(1.2, 8.0); }
        for oid in ids {
            if !rig.bindings.contains(&oid) {
                rig.bindings.push(oid);
            }
        }
        Ok(())
    }

    fn cmd_attach(&mut self, args: &[String]) -> Result<(), String> {
        let obj_id = args.first().ok_or("usage: attach <objId> <rigId:boneName|none>")?;
        let target = args.get(1).map(|s| s.as_str()).unwrap_or("none");
        let obj = self.state.objects.iter_mut().find(|o| o.id == *obj_id).ok_or("object not found")?;
        obj.rig_attach = if target == "none" || target == "-" { None } else { Some(target.to_string()) };
        // Remove from skinned bindings if rigidly attached
        for rig in self.state.rigs.values_mut() {
            rig.bindings.retain(|b| b != obj_id);
        }
        Ok(())
    }

    fn cmd_pose(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: pose <rigId> <boneName> r=rx,ry,rz [p=dx,dy,dz] | pose <rigId> reset")?;
        let bone_name = args.get(1).ok_or("missing bone name or 'reset'")?;
        let rig = self.state.rigs.get_mut(rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        if bone_name == "reset" {
            for b in &mut rig.bones {
                b.rot = [0.0; 3];
                b.pos_offset = [0.0; 3];
            }
            return Ok(());
        }
        let bone = rig.bones.iter_mut().find(|b| b.name == *bone_name).ok_or_else(|| format!("bone '{}' not found", bone_name))?;
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "r" | "rot" => bone.rot = parse_vec3(v),
                    "p" | "pos" => bone.pos_offset = parse_vec3(v),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn cmd_ik(&mut self, args: &[String]) -> Result<(), String> {
        let rig_id = args.first().ok_or("usage: ik <rigId> <endBone> @tx,ty,tz")?;
        let bone_name = args.get(1).ok_or("missing end bone name")?;
        let tgt_str = args.get(2).ok_or("missing @tx,ty,tz target")?.trim_start_matches('@');
        let target = parse_vec3(tgt_str);
        let rig = self.state.rigs.get_mut(rig_id).ok_or_else(|| format!("rig '{}' not found", rig_id))?;
        solve_two_bone_ik(rig, bone_name, target)
    }

    // --- Game Engine Colliders, Sockets, Blendshapes & Anim Events ---
    fn cmd_collider(&mut self, args: &[String]) -> Result<(), String> {
        let target = args.first().ok_or("usage: collider <objId|all> <box|convex|trimesh|capsule|hitbox|hurtbox|navmesh|none>")?;
        let kind = args.get(1).map(|s| s.to_lowercase()).unwrap_or_else(|| "convex".into());
        let val = if kind == "none" || kind == "-" { None } else { Some(kind) };
        if target == "all" {
            for o in &mut self.state.objects { o.collider = val.clone(); }
        } else {
            let obj = self.state.objects.iter_mut().find(|o| o.id == *target).ok_or("object not found")?;
            obj.collider = val;
        }
        Ok(())
    }

    fn cmd_socket(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: socket <id> [@x,y,z] [r=rx,ry,rz] [parent=obj|rig:bone] | socket del <id>")?.clone();
        if id == "del" || id == "rm" {
            if let Some(tid) = args.get(1) {
                self.state.sockets.retain(|s| s.id != *tid);
            }
            return Ok(());
        }
        let mut pos = [0.0f32; 3];
        let mut rot = [0.0f32; 3];
        let mut parent = None;
        for tok in &args[1..] {
            if let Some(rest) = tok.strip_prefix('@') { pos = parse_vec3(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "pos" | "p" => pos = parse_vec3(v),
                    "rot" | "r" => rot = parse_vec3(v),
                    "parent" | "par" | "on" => parent = Some(v.to_string()),
                    _ => {}
                }
            }
        }
        let sock = SocketDef { id: id.clone(), pos, rot, parent };
        if let Some(ex) = self.state.sockets.iter_mut().find(|s| s.id == id) { *ex = sock; }
        else { self.state.sockets.push(sock); }
        Ok(())
    }

    fn cmd_morph(&mut self, args: &[String]) -> Result<(), String> {
        let obj_id = args.first().ok_or("usage: morph <objId> <name> <inflate|squash|stretch|twist|noise|damage|smile> [amt=0.25] | morph <objId> clear")?;
        let obj = self.state.objects.iter_mut().find(|o| o.id == *obj_id).ok_or("object not found")?;
        let name = args.get(1).ok_or("missing morph name")?;
        if name == "clear" {
            obj.morphs.clear();
            return Ok(());
        }
        let kind = args.get(2).map(|s| s.to_lowercase()).unwrap_or_else(|| "inflate".into());
        let mut amt = 0.2f32;
        for tok in args.get(3..).unwrap_or(&[]) {
            if let Some((k, v)) = tok.split_once('=') {
                if k == "amt" || k == "a" || k == "amount" { amt = v.parse().unwrap_or(0.2); }
            } else if let Ok(v) = tok.parse::<f32>() {
                amt = v;
            }
        }
        let md = MorphDef { name: name.clone(), kind, amount: amt };
        if let Some(ex) = obj.morphs.iter_mut().find(|m| m.name == *name) { *ex = md; }
        else { obj.morphs.push(md); }
        Ok(())
    }

    fn cmd_event(&mut self, args: &[String]) -> Result<(), String> {
        let cname = args.first().ok_or("usage: event <clipName> <time> <eventName> [arg]")?.clone();
        let t: f32 = args.get(1).ok_or("missing event time")?.parse().map_err(|_| "invalid time")?;
        let ename = args.get(2).ok_or("missing event name")?;
        let arg = args.get(3).map(|s| s.as_str()).unwrap_or("");
        let def_dur = self.state.timeline.duration;
        let clip = self.state.clips.entry(cname.clone()).or_insert_with(|| AnimClip::new(&cname, def_dur));
        clip.add_event(t, ename, arg);
        Ok(())
    }

    fn cmd_emitter(&mut self, args: &[String]) -> Result<(), String> {
        let id = args.first().ok_or("usage: emitter <id> [sparks|fire|smoke|magic|burst|snow] [@x,y,z] [count=52] [interval=1.2] | emitter del <id>")?.clone();
        if id == "del" || id == "rm" {
            if let Some(tid) = args.get(1) {
                self.state.emitters.retain(|e| e.id != *tid);
            }
            return Ok(());
        }
        let mut tpl = "sparks";
        let mut start_idx = 1usize;
        if let Some(tok1) = args.get(1) {
            if !tok1.starts_with('@') && !tok1.contains('=') {
                tpl = tok1.as_str();
                start_idx = 2;
            }
        }
        let mut em = self
            .state
            .emitters
            .iter()
            .find(|e| e.id == id)
            .cloned()
            .unwrap_or_else(|| EmitterDef::template(&id, tpl, [0.0, 1.0, 0.0]));
        if start_idx == 2 {
            em = EmitterDef::template(&id, tpl, em.pos);
        }
        for tok in &args[start_idx..] {
            if let Some(rest) = tok.strip_prefix('@') {
                em.pos = parse_vec3(rest);
            } else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "shape" => em.shape = v.to_lowercase(),
                    "rad" | "radius" => em.radius = v.parse::<f32>().unwrap_or(0.3).max(0.0),
                    "count" | "n" => em.count = v.parse::<u32>().unwrap_or(48).clamp(1, 256),
                    "interval" | "int" => em.interval = v.parse::<f32>().unwrap_or(0.0).max(0.0),
                    "life" | "lifetime" => em.lifetime = v.parse::<f32>().unwrap_or(1.2).max(0.1),
                    "speed" | "spd" => em.speed = v.parse().unwrap_or(2.0),
                    "spread" => em.spread_deg = v.parse::<f32>().unwrap_or(45.0).clamp(0.0, 180.0),
                    "grav" | "gravity" => em.gravity = v.parse().unwrap_or(-3.0),
                    "size" => {
                        let ps: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                        if ps.len() == 1 { em.size_start = ps[0]; em.size_end = ps[0] * 0.2; }
                        else if ps.len() >= 2 { em.size_start = ps[0]; em.size_end = ps[1]; }
                    }
                    "c1" => em.c1 = v.to_string(),
                    "c2" => em.c2 = v.to_string(),
                    "i" | "intensity" => em.intensity = v.parse::<f32>().unwrap_or(2.5).clamp(0.1, 8.0),
                    "blend" => em.blend = if v.eq_ignore_ascii_case("alpha") { "alpha".into() } else { "add".into() },
                    "seed" => em.seed = v.parse().unwrap_or(1),
                    _ => {}
                }
            }
        }
        if let Some(ex) = self.state.emitters.iter_mut().find(|e| e.id == id) { *ex = em; }
        else { self.state.emitters.push(em); }
        Ok(())
    }

    // Local 3D Sculpt Brush: `brush <objId> <inflate|dent|smooth|grab> @x,y,z [r=0.35] [s=0.08] [dir=dx,dy,dz]`
    fn cmd_brush(&mut self, args: &[String]) -> Result<(), String> {
        let obj_id = args.first().ok_or("usage: brush <objId> <inflate|dent|smooth|grab> @x,y,z [r=0.35] [s=0.08]")?;
        let mode = args.get(1).map(|s| s.as_str()).unwrap_or("inflate");
        let mut world_pt = [0.0f32; 3];
        let mut radius = 0.35f32;
        let mut strength = 0.08f32;
        let mut dir = [0.0f32, 1.0, 0.0];
        for tok in args.get(2..).unwrap_or(&[]) {
            if let Some(rest) = tok.strip_prefix('@') { world_pt = parse_vec3(rest); }
            else if let Some((k, v)) = tok.split_once('=') {
                match k.to_lowercase().as_str() {
                    "r" | "rad" | "radius" => radius = v.parse::<f32>().unwrap_or(0.35).max(0.02),
                    "s" | "str" | "strength" => strength = v.parse::<f32>().unwrap_or(0.08),
                    "dir" | "d" => dir = parse_vec3(v),
                    _ => {}
                }
            }
        }
        let obj_idx = self.state.objects.iter().position(|o| o.id == *obj_id).ok_or("object not found")?;
        let obj_clone = self.state.objects[obj_idx].clone();
        let wm = self.rest_world_matrix(obj_id);
        let inv_wm = wm.inverse();
        let center_local = inv_wm.transform_point(Vec3::from_arr(world_pt));
        let dir_local = inv_wm.transform_normal(Vec3::from_arr(dir));
        let mut m = (*self.get_object_mesh(&obj_clone)).clone();
        crate::mesh::apply_sculpt_brush(&mut m, mode, center_local, radius, strength, dir_local);
        let ckey = self.register_custom_mesh(m);
        let obj = &mut self.state.objects[obj_idx];
        obj.kind = "custom".into();
        obj.params = vec![ckey];
        obj.mods.clear();
        Ok(())
    }

    pub fn active_clip(&self) -> Option<&AnimClip> {
        self.state.clips.get(&self.state.timeline.active_clip)
    }

    pub fn find_rig_for_obj(&self, obj_id: &str) -> Option<&RigDef> {
        self.state.rigs.values().find(|r| r.bindings.iter().any(|b| b == obj_id))
    }

    pub fn world_matrix(&self, obj_id: &str) -> Mat4 {
        self.world_matrix_at(obj_id, self.state.timeline.time)
    }

    pub fn world_matrix_at(&self, obj_id: &str, t: f32) -> Mat4 {
        let clip = self.active_clip();
        let map: HashMap<&str, &SceneObject> = self.state.objects.iter().map(|o| (o.id.as_str(), o)).collect();
        let mut chain = Vec::new();
        let mut curr = Some(obj_id);
        let mut guard = 0;
        while let Some(id) = curr {
            if guard > 16 { break; }
            guard += 1;
            if let Some(o) = map.get(id) {
                chain.push(*o);
                curr = o.parent.as_deref();
            } else {
                break;
            }
        }
        let mut mat = Mat4::identity();
        // If root of chain is rigidly attached to a rig bone ("rigId:boneName"), start from animated bone matrix!
        if let Some(root_obj) = chain.last() {
            if let Some(ref attach) = root_obj.rig_attach {
                if let Some((rid, bname)) = attach.split_once(':') {
                    if let Some(rig) = self.state.rigs.get(rid) {
                        if let Some(bi) = rig.bone_index(bname) {
                            let (world_pose, _, _) = rig.compute_pose_matrices(clip, t);
                            mat = world_pose[bi];
                        }
                    }
                }
            }
        }
        for o in chain.into_iter().rev() {
            let mut pos = clip.and_then(|c| c.sample_target(&o.id, "pos", t)).unwrap_or(o.pos);
            let mut rot = clip.and_then(|c| c.sample_target(&o.id, "rot", t)).unwrap_or(o.rot);
            let scl = clip.and_then(|c| c.sample_target(&o.id, "scale", t)).unwrap_or(o.scale);
            if let Some(ref a) = o.anim {
                let at = t * a.speed;
                pos[1] += (at * 2.5).sin() * a.bob;
                rot[0] += a.rx * at;
                rot[1] += a.ry * at;
                rot[2] += a.rz * at;
            }
            mat = mat.mul(Mat4::from_trs(pos, rot, scl));
        }
        mat
    }

    pub fn rest_world_matrix(&self, obj_id: &str) -> Mat4 {
        let map: HashMap<&str, &SceneObject> = self.state.objects.iter().map(|o| (o.id.as_str(), o)).collect();
        let mut chain = Vec::new();
        let mut curr = Some(obj_id);
        let mut guard = 0;
        while let Some(id) = curr {
            if guard > 16 { break; }
            guard += 1;
            if let Some(o) = map.get(id) {
                chain.push(*o);
                curr = o.parent.as_deref();
            } else {
                break;
            }
        }
        let mut mat = Mat4::identity();
        for o in chain.into_iter().rev() {
            mat = mat.mul(Mat4::from_trs(o.pos, o.rot, o.scale));
        }
        mat
    }

    // Cached mesh lookup: O(1) when moving/rotating/cloning/recoloring objects!
    pub fn get_object_mesh(&self, obj: &SceneObject) -> Arc<Mesh> {
        let key = obj.mesh_cache_key();
        if let Ok(cache) = self.mesh_cache.lock() {
            if let Some(hit) = cache.get(&key) {
                return Arc::clone(hit);
            }
        }
        let mut m = if obj.kind == "custom" {
            obj.params
                .first()
                .and_then(|k| self.custom_meshes.get(k))
                .map(|am| (**am).clone())
                .unwrap_or_default()
        } else {
            create_primitive(&obj.kind, &obj.params)
        };
        apply_modifiers(&mut m, &obj.mods);
        let arc = Arc::new(m);
        if let Ok(mut cache) = self.mesh_cache.lock() {
            if cache.len() > 256 {
                cache.clear();
            }
            cache.insert(key, Arc::clone(&arc));
        }
        arc
    }

    pub fn build_all_meshes(&self) -> Vec<(&SceneObject, Arc<Mesh>, Mat4)> {
        self.build_all_meshes_at(self.state.timeline.time)
    }

    pub fn build_all_meshes_at(&self, t: f32) -> Vec<(&SceneObject, Arc<Mesh>, Mat4)> {
        let clip = self.active_clip();
        let mut rig_skins: HashMap<&str, Vec<Mat4>> = HashMap::new();
        for (rid, rig) in &self.state.rigs {
            let (_, _, skin_mats) = rig.compute_pose_matrices(clip, t);
            rig_skins.insert(rid.as_str(), skin_mats);
        }
        let mut out = Vec::new();
        for obj in &self.state.objects {
            if !obj.visible { continue; }
            let m = self.get_object_mesh(obj);
            if let Some(rig) = self.find_rig_for_obj(&obj.id) {
                let rest_wm = self.rest_world_matrix(&obj.id);
                let sw = compute_auto_skin_weights(&m, rest_wm, rig);
                let skins = &rig_skins[rig.id.as_str()];
                let deformed = apply_lbs_skinning_world(&m, rest_wm, skins, &sw);
                out.push((obj, Arc::new(deformed), Mat4::identity()));
            } else {
                let wm = self.world_matrix_at(&obj.id, t);
                out.push((obj, m, wm));
            }
        }
        out
    }

    pub fn to_dsl(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("clear; env {}", self.state.env));
        for (id, mat) in &self.state.materials {
            if id == "default" && mat.texture.is_none() && mat.color == "#b8c0cc" { continue; }
            let mut s = format!("mat {} {}", id, mat.color);
            if (mat.roughness - 0.55).abs() > 0.01 { s.push_str(&format!(" r={}", fmt_f(mat.roughness))); }
            if (mat.metallic - 0.1).abs() > 0.01 { s.push_str(&format!(" m={}", fmt_f(mat.metallic))); }
            if mat.emissive_intensity > 0.01 { s.push_str(&format!(" e={} ei={}", mat.emissive, fmt_f(mat.emissive_intensity))); }
            if mat.opacity < 0.99 { s.push_str(&format!(" o={}", fmt_f(mat.opacity))); }
            if mat.clearcoat > 0.01 { s.push_str(&format!(" cc={}", fmt_f(mat.clearcoat))); }
            if mat.sss > 0.01 { s.push_str(&format!(" sss={}", fmt_f(mat.sss))); }
            if mat.transmission > 0.01 { s.push_str(&format!(" tr={} ior={}", fmt_f(mat.transmission), fmt_f(mat.ior))); }
            if mat.shade != "pbr" { s.push_str(&format!(" shade={}", mat.shade)); }
            if mat.outline > 0.0005 { s.push_str(&format!(" outline={}", fmt_f(mat.outline))); }
            if (mat.bloom - 1.0).abs() > 0.01 { s.push_str(&format!(" bloom={}", fmt_f(mat.bloom))); }
            if let Some(ref tex) = mat.texture { s.push_str(&format!(" tex={}", tex.format_compact())); }
            if let Some(ref vfx) = mat.vfx { s.push_str(&format!(" vfx={} blend={}", vfx, mat.blend)); }
            lines.push(s);
        }
        for (vid, stack) in &self.state.vfx_stacks {
            lines.push(format!("vfx {} new blend={} dur={}", vid, stack.blend, fmt_f(stack.duration)));
            for l in &stack.layers {
                lines.push(format!(
                    "vfx {} add {} {} blend={} c1={} c2={} scale={},{} pan={},{} rot={} polar={} warp={} start={} dur={} interval={} erode={} edge={} i={} o={} seed={}",
                    vid, l.id, l.pattern, l.blend, l.c1, l.c2, fmt_f(l.scale[0]), fmt_f(l.scale[1]),
                    fmt_f(l.pan[0]), fmt_f(l.pan[1]), fmt_f(l.rot), if l.polar { 1 } else { 0 }, fmt_f(l.warp),
                    fmt_f(l.start), fmt_f(l.dur), fmt_f(l.interval), fmt_f(l.erode), fmt_f(l.edge_glow),
                    fmt_f(l.intensity), fmt_f(l.opacity), l.seed
                ));
            }
        }
        for o in &self.state.objects {
            if o.kind == "custom" {
                lines.push(format!("# custom baked mesh '{}' @{} m={}", o.id, fmt_v3(o.pos), o.material));
                continue;
            }
            let mut s = format!("{} {}", o.kind, o.id);
            if !o.params.is_empty() {
                s.push(' ');
                if o.kind == "text" {
                    s.push_str(&format!("\"{}\"", o.params[0]));
                    for p in &o.params[1..] { s.push(' '); s.push_str(p); }
                } else if o.params.iter().any(|p| p.contains(';')) {
                    s.push_str(&o.params.join(" "));
                } else {
                    s.push_str(&o.params.join(","));
                }
            }
            if o.pos.iter().any(|&v| v.abs() > 1e-4) { s.push_str(&format!(" @{}", fmt_v3(o.pos))); }
            if o.rot.iter().any(|&v| v.abs() > 1e-4) { s.push_str(&format!(" r={}", fmt_v3(o.rot))); }
            if o.scale.iter().any(|&v| (v - 1.0).abs() > 1e-4) { s.push_str(&format!(" s={}", fmt_v3(o.scale))); }
            if o.material != "default" { s.push_str(&format!(" m={}", o.material)); }
            if let Some(ref par) = o.parent { s.push_str(&format!(" parent={}", par)); }
            for m in &o.mods { s.push_str(&format!(" mod={}", m)); }
            lines.push(s);
            if let Some(ref att) = o.rig_attach {
                lines.push(format!("attach {} {}", o.id, att));
            }
            if let Some(ref col) = o.collider {
                lines.push(format!("collider {} {}", o.id, col));
            }
            for mp in &o.morphs {
                lines.push(format!("morph {} {} {} {}", o.id, mp.name, mp.kind, fmt_f(mp.amount)));
            }
        }
        for sk in &self.state.sockets {
            let par = sk.parent.as_deref().map(|p| format!(" parent={}", p)).unwrap_or_default();
            lines.push(format!("socket {} @{} r={}{}", sk.id, fmt_v3(sk.pos), fmt_v3(sk.rot), par));
        }
        for em in &self.state.emitters {
            lines.push(format!(
                "emitter {} @{} shape={} rad={} count={} interval={} life={} speed={} spread={} grav={} size={},{} c1={} c2={} i={} blend={}",
                em.id, fmt_v3(em.pos), em.shape, fmt_f(em.radius), em.count, fmt_f(em.interval),
                fmt_f(em.lifetime), fmt_f(em.speed), fmt_f(em.spread_deg), fmt_f(em.gravity),
                fmt_f(em.size_start), fmt_f(em.size_end), em.c1, em.c2, fmt_f(em.intensity), em.blend
            ));
        }
        for (rid, rig) in &self.state.rigs {
            for b in &rig.bones {
                let par = b.parent.as_deref().unwrap_or("none");
                lines.push(format!("rig {} bone {} {} {} {}", rid, b.name, par, fmt_v3(b.head), fmt_v3(b.tail)));
                if b.rot.iter().any(|&v| v.abs() > 1e-3) || b.pos_offset.iter().any(|&v| v.abs() > 1e-4) {
                    lines.push(format!("pose {} {} r={} p={}", rid, b.name, fmt_v3(b.rot), fmt_v3(b.pos_offset)));
                }
            }
            for bid in &rig.bindings {
                lines.push(format!("bind {} {} smooth={}", bid, rid, fmt_f(rig.smooth_power)));
            }
        }
        for (cname, clip) in &self.state.clips {
            lines.push(format!("clip {} dur={}", cname, fmt_f(clip.duration)));
            for tr in &clip.tracks {
                for k in &tr.keys {
                    lines.push(format!("key {} {} {} {} ease={}", tr.target, tr.prop, fmt_f(k.time), fmt_v3(k.value), k.ease));
                }
            }
            for ev in &clip.events {
                lines.push(format!("event {} {} {} {}", cname, fmt_f(ev.time), ev.name, ev.arg));
            }
        }
        if !self.state.clips.is_empty() || !self.state.vfx_stacks.is_empty() {
            lines.push(format!("timeline dur={} t={} clip={}", fmt_f(self.state.timeline.duration), fmt_f(self.state.timeline.time), self.state.timeline.active_clip));
        }
        let mut cam_line = format!(
            "cam @{} -> {} fov={}",
            fmt_v3(self.state.camera.pos),
            fmt_v3(self.state.camera.target),
            fmt_f(self.state.camera.fov)
        );
        if self.state.camera.dof > 0.001 { cam_line.push_str(&format!(" dof={}", fmt_f(self.state.camera.dof))); }
        if self.state.camera.roll.abs() > 0.01 { cam_line.push_str(&format!(" roll={}", fmt_f(self.state.camera.roll))); }
        lines.push(cam_line);
        lines.join("\n")
    }

    pub fn summarize(&self) -> String {
        let built = self.build_all_meshes();
        let mut verts = 0usize;
        let mut tris = 0usize;
        let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for (_, m, wm) in &built {
            verts += m.positions.len();
            tris += m.indices.len() / 3;
            for &p in &m.positions {
                let wp = wm.transform_point(Vec3::from_arr(p));
                bmin = bmin.min(wp);
                bmax = bmax.max(wp);
            }
        }
        let dsl = self.to_dsl();
        let dsl_tokens = (dsl.len() / 4).max(1);
        let est_obj_tokens = (verts * 28 + tris * 16) / 4;

        let mut out = format!(
            "SCENE v={} env={} objs={} mats={} vfx={} rigs={} clips={} t={:.2}s verts={} tris={} dsl~{}tok (vs OBJ~{}tok)\n",
            self.state.version, self.state.env, self.state.objects.len(), self.state.materials.len(),
            self.state.vfx_stacks.len(), self.state.rigs.len(), self.state.clips.len(), self.state.timeline.time,
            verts, tris, dsl_tokens, est_obj_tokens
        );
        if !built.is_empty() {
            out.push_str(&format!("BOUNDS min=({}) max=({})\n", fmt_v3(bmin.to_arr()), fmt_v3(bmax.to_arr())));
        }
        out.push_str("OBJS:\n");
        for o in &self.state.objects {
            let mods = if o.mods.is_empty() { String::new() } else { format!(" mods=[{}]", o.mods.join(",")) };
            let vis = if o.visible { "" } else { " [hidden]" };
            out.push_str(&format!(
                "- {}[{} {}] @({}) r({}) s({}) m={}{}{}\n",
                o.id, o.kind, o.params.join(","), fmt_v3(o.pos), fmt_v3(o.rot), fmt_v3(o.scale), o.material, mods, vis
            ));
        }
        out.push_str("MATS: ");
        let mlist: Vec<String> = self
            .state
            .materials
            .values()
            .map(|m| {
                let t = m.texture.as_ref().map(|r| format!(" tex={}", r.kind)).unwrap_or_default();
                format!("{}({} r={} m={}{})", m.id, m.color, fmt_f(m.roughness), fmt_f(m.metallic), t)
            })
            .collect();
        out.push_str(&mlist.join(", "));
        out
    }
}

pub const AI_COMPACT_SPEC: &str = r#"# MeshForge Micro-DSL (~340 tokens)
Commands separated by `;` or newline.
Primitives: box|rbox|sphere|cyl|rcyl|cone|pyramid|torus|knot|plane|quad|pivot|capsule|ico|dodeca|ring|lathe|extrude|tube|spring|loft|sdf|terrain|gear|arch|stairs|text|vfx_quad|vfx_arc|vfx_dome|vfx_cone|vfx_ring
Syntax: `<prim> <id> [params] [@x,y,z] [r=rx,ry,rz] [s=sx,sy,sz] [m=mat|#hex] [parent=id] [mod=spec]`
Modifiers (`mod <id> <spec>`): `subdiv:1,0.35|solidify:0.08|wireframe:0.03|voxelize:0.14|decimate:0.5|cloth:1.4,9.8,28|uv:box,1|twist:deg|bend:deg|taper:f|noise:amp,freq,seed|inflate:amt|spherify:amt|flatten:y,0|mirror:x|array:n,dx,dy,dz,rx,ry,rz|flat|smooth|clear`
Sculpt Brush: `brush <id> inflate|dent|smooth|grab @x,y,z [r=0.35 s=0.08]`
Game Ready (Godot/UE5/Roblox): `collider <id|all> box|convex|trimesh|capsule|hitbox|hurtbox|navmesh`, `socket <id> @x,y,z [parent=obj|rig:bone]`, `morph <id> <name> inflate|squash|stretch|twist|damage|smile [amt]`, `event <clip> <t> <name> [arg]`, `emitter <id> sparks|fire|smoke|magic|burst|snow @x,y,z [count=52 interval=1.2]`, `import <id> path.glb|path.obj`, `rig <id> root_motion`
CSG & Layout: `bool union|sub|inter <A> <B> [out]`, `ground <id|all> [y]`, `stack <top> on <base> [gap]`, `align <id> <tgt> [x|y|z|xz]`, `fit <id> w,h,d`, `join <out> a,b`, `scatter <src> on <surf> N [seed]`
Materials: `mat <id> #hex [r=0..1] [m=0..1] [cc=0..1] [sss=0..1] [tr=0..1 ior=1.5] [shade=pbr|toon|unlit] [outline=0.03] [bloom=0..1] [e=#hex ei=2] [o=0..1] [tex=kind:#c1,#c2|px:#pal|rows] [vfx=stackId blend=add|alpha]`
VFX Stack (AAA layered): `vfx <id> template fireball|slash|portal|shockwave|lightning|aura`, `vfx <id> add <lid> <fbm|voronoi|ridged|ring|radial|slash|swirl|flames|sparks|hex> [blend=add|alpha|mul|screen|erode|distort] [c1=#hex c2=#hex pan=u,v rot=deg polar=1 warp=0.2 start=0 dur=1.2 interval=1.8 erode=0.6 edge=1.2 i=2.5]`, `vfx <id> bind <matId>`
Rig & Anim: `rig <id> humanoid|r15|mixamo|quadruped [h=1.8] [@x,y,z]`, `bind <obj|all> <rigId>`, `attach <obj> <rig:bone>`, `pose <rig> <bone> r=rx,ry,rz`, `ik <rig> <bone> @x,y,z`, `anim_preset <rig> idle|walk|run|slash|jump|wave`, `clip <name> dur=2`, `key <obj|rig:bone> pos|rot|scale <t> x,y,z [ease=smooth]`, `time <sec>`
Scene: `move|rot|scale <id> x,y,z`, `clone <src> <new> [@x,y,z]`, `del|hide|show <id>`, `parent <c> <p>`, `light <id> dir|point @x,y,z c=#hex i=1.5`, `cam @x,y,z -> tx,ty,tz fov=45 [dof=0.04 roll=0]`, `env studio|sunset|night|day|clay|neon|white|icon`, `preset <name>`, `clear`, `undo`, `redo`."#;

fn split_statements(script: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut in_comment = false;
    let chars: Vec<char> = script.chars().collect();
    for i in 0..chars.len() {
        let ch = chars[i];
        if in_comment {
            if ch == '\n' {
                in_comment = false;
            }
            continue;
        }
        if !in_quotes && ch == '#' && cur.trim().is_empty() {
            in_comment = true;
            cur.clear();
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
            cur.push(ch);
        } else if !in_quotes && ch == '\n' {
            out.push(std::mem::take(&mut cur));
        } else if !in_quotes && ch == ';' {
            let prev = if i > 0 { chars[i - 1] } else { ' ' };
            let next = if i + 1 < chars.len() { chars[i + 1] } else { ' ' };
            if (prev.is_ascii_digit() || prev == '.') && (next.is_ascii_digit() || next == '-' || next == '.') {
                cur.push(ch);
            } else {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() { out.push(cur); }
    out
}

fn tokenize(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in line.chars() {
        if ch == '"' { in_quotes = !in_quotes; }
        else if ch.is_whitespace() && !in_quotes {
            if !cur.is_empty() { out.push(std::mem::take(&mut cur)); }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() { out.push(cur); }
    out
}

fn parse_vec3(s: &str) -> [f32; 3] {
    let p: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    [p.first().copied().unwrap_or(0.0), p.get(1).copied().unwrap_or(0.0), p.get(2).copied().unwrap_or(0.0)]
}

fn parse_scale3(s: &str) -> [f32; 3] {
    let p: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    if p.len() == 1 { [p[0], p[0], p[0]] }
    else { [p.first().copied().unwrap_or(1.0), p.get(1).copied().unwrap_or(1.0), p.get(2).copied().unwrap_or(1.0)] }
}

fn fmt_f(v: f32) -> String {
    let s = format!("{:.2}", v);
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() { "0".into() } else { trimmed.into() }
}

fn fmt_v3(v: [f32; 3]) -> String {
    format!("{},{},{}", fmt_f(v[0]), fmt_f(v[1]), fmt_f(v[2]))
}
