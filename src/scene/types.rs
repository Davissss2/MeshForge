use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

use crate::anim::{AnimClip, TimelineState};
use crate::particles::EmitterDef;
use crate::rig::RigDef;
use crate::textures::TextureRecipe;
use crate::vfx::VfxStack;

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

