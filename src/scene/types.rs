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
    pub sheen: f32,
    #[serde(default)]
    pub iridescence: f32,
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
    #[serde(default)]
    pub triplanar: bool, // world-space normal-blended texture projection (0 UV stretching)
    #[serde(default)]
    pub top_color: Option<String>, // layered up-facing surface tint (moss/snow/dust)
    #[serde(default)]
    pub top_amount: f32,
    #[serde(default)]
    pub cavity_color: Option<String>, // layered crevice/cavity tint
    #[serde(default)]
    pub cavity_amount: f32,
    #[serde(default)]
    pub em_mask: Option<String>, // emissive mask mode: high|low|edge
    #[serde(default = "default_em_thresh")]
    pub em_thresh: f32,
    #[serde(default = "default_soft_fade")]
    pub soft_fade: f32, // depth-fade distance in world units for soft VFX/particles
    #[serde(default)]
    pub fresnel: f32,   // Fresnel rim boost for energy shields, beams, orbs
    #[serde(default)]
    pub refract: f32,   // screen-space heat-haze / shockwave distortion strength
    #[serde(default)]
    pub vfx_disp: f32,  // animated vertex displacement amplitude along normals
}

fn default_soft_fade() -> f32 {
    0.38
}

fn default_em_thresh() -> f32 {
    0.55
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
            sheen: 0.0,
            iridescence: 0.0,
            transmission: 0.0,
            ior: 1.5,
            texture: None,
            uv_scale: [1.0, 1.0],
            vfx: None,
            blend: "opaque".into(),
            shade: "pbr".into(),
            outline: 0.0,
            bloom: 1.0,
            triplanar: false,
            top_color: None,
            top_amount: 0.0,
            cavity_color: None,
            cavity_amount: 0.0,
            em_mask: None,
            em_thresh: 0.55,
            soft_fade: 0.38,
            fresnel: 0.0,
            refract: 0.0,
            vfx_disp: 0.0,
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
    pub kind: String, // inflate|squash|stretch|twist|noise|damage|smile|arkit15
    pub amount: f32,
    #[serde(default)]
    pub weight: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deltas: Option<Vec<[f32; 3]>>,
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
    #[serde(default)]
    pub is_ref: bool, // ghost visual guide (e.g. ref_rig roblox_r6) -> rendered but skipped on export/audit
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub face_mats: Vec<(String, String)>, // semantic per-face material overrides: (selector, material_id)
}

impl SceneObject {
    #[inline]
    pub fn is_local_helper(&self) -> bool {
        !self.is_ref && self.id.starts_with('_')
    }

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
    pub kind: String, // dir | point | area | spot | ambient
    pub pos: [f32; 3],
    pub color: String,
    pub intensity: f32,
    #[serde(default)]
    pub target: [f32; 3],
    #[serde(default = "default_light_size")]
    pub size: f32, // area softbox radius
    #[serde(default = "default_spot_angle")]
    pub angle: f32, // spot cone full angle in degrees
}

fn default_light_size() -> f32 { 1.4 }
fn default_spot_angle() -> f32 { 38.0 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FogDef {
    pub color: String,
    pub density: f32,
    pub height: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CameraShakeDef {
    pub amp: f32,
    pub freq: f32,
    pub start: f32,
    pub dur: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EnvDef {
    #[serde(default)]
    pub tonemap: String, // "" / "aces" | "agx" | "neutral"
    #[serde(default)]
    pub hdri_path: String, // optional .hdr (RGBE) equirectangular IBL path
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CameraDef {
    pub pos: [f32; 3],
    pub target: [f32; 3],
    pub fov: f32,
    #[serde(default)]
    pub dof: f32,
    #[serde(default)]
    pub focus_dist: f32,
    #[serde(default)]
    pub roll: f32,
    #[serde(default)]
    pub shake: Option<CameraShakeDef>,
    #[serde(default)]
    pub ortho: bool,
    #[serde(default)]
    pub ortho_height: f32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DslMacroDef {
    pub params: Vec<String>,
    pub body: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedMeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<[f32; 4]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedVoxelCell {
    pub xyz: [i32; 3],
    pub rgb: [f32; 3],
    pub rough: f32,
    pub metal: f32,
    pub is_emissive: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedVoxelGrid {
    pub cell_size: f32,
    pub cells: Vec<SavedVoxelCell>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedProjectFile {
    #[serde(flatten)]
    pub state: SceneState,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub custom_meshes: BTreeMap<String, SavedMeshData>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub voxel_grids: BTreeMap<String, SavedVoxelGrid>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpaceSwitchKey {
    pub obj_id: String,
    pub time: f32,
    pub parent: String, // "world" | obj_id | "rig_id:bone_name"
    pub offset_pos: [f32; 3],
    pub offset_rot: [f32; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MorphDriverDef {
    pub obj_id: String,
    pub morph_name: String,
    pub rig_id: String,
    pub bone_name: String,
    pub axis: u8, // 0=rx, 1=ry, 2=rz
    pub min_deg: f32,
    pub max_deg: f32,
    pub w0: f32,
    pub w1: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneState {
    pub env: String,
    #[serde(default)]
    pub env_def: EnvDef,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nla_strips: Vec<crate::anim::nla::NlaStrip>,
    #[serde(default)]
    pub timeline: TimelineState,
    #[serde(default)]
    pub sockets: Vec<SocketDef>,
    #[serde(default)]
    pub emitters: Vec<EmitterDef>,
    #[serde(default)]
    pub fog: Option<FogDef>,
    #[serde(default)]
    pub groups: BTreeMap<String, Vec<String>>,
    #[serde(default = "default_units")]
    pub units: String, // "meters" (default, x3.57 on Roblox export) | "studs" (1:1 Roblox studs)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dsl_vars: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dsl_macros: BTreeMap<String, DslMacroDef>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub voxel_heat_binds: BTreeMap<String, usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub space_switches: Vec<SpaceSwitchKey>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drivers: Vec<MorphDriverDef>,
}

fn default_units() -> String {
    "meters".into()
}

impl Default for SceneState {
    fn default() -> Self {
        let mut materials = BTreeMap::new();
        materials.insert("default".into(), MaterialDef::default_mat("default"));
        Self {
            env: "studio".into(),
            env_def: EnvDef::default(),
            objects: Vec::new(),
            materials,
            lights: vec![
                LightDef {
                    id: "key".into(),
                    kind: "dir".into(),
                    pos: [5.0, 9.0, 6.0],
                    color: "#fff8ee".into(),
                    intensity: 1.4,
                    target: [0.0, 0.5, 0.0],
                    size: 1.4,
                    angle: 38.0,
                },
                LightDef {
                    id: "fill".into(),
                    kind: "dir".into(),
                    pos: [-6.0, 4.0, -4.0],
                    color: "#99bbff".into(),
                    intensity: 0.55,
                    target: [0.0, 0.5, 0.0],
                    size: 1.4,
                    angle: 38.0,
                },
            ],
            camera: CameraDef {
                pos: [4.2, 3.0, 4.8],
                target: [0.0, 0.8, 0.0],
                fov: 45.0,
                dof: 0.0,
                focus_dist: 0.0,
                roll: 0.0,
                shake: None,
                ortho: false,
                ortho_height: 0.0,
            },
            version: 1,
            vfx_stacks: BTreeMap::new(),
            rigs: BTreeMap::new(),
            clips: BTreeMap::new(),
            nla_strips: Vec::new(),
            timeline: TimelineState::default(),
            sockets: Vec::new(),
            emitters: Vec::new(),
            fog: None,
            groups: BTreeMap::new(),
            units: "meters".into(),
            dsl_vars: BTreeMap::new(),
            dsl_macros: BTreeMap::new(),
            voxel_heat_binds: BTreeMap::new(),
            space_switches: Vec::new(),
            drivers: Vec::new(),
        }
    }
}

