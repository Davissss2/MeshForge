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
    pub uv_world_scale: f32, // >0: world-space box/triplanar UV tiling density (tiles per world unit)
    #[serde(default)]
    pub vfx: Option<String>,
    #[serde(default = "default_blend")]
    pub blend: String, // opaque | alpha | add
    #[serde(default = "default_shade")]
    pub shade: String, // pbr | toon | unlit
    #[serde(default)]
    pub outline: f32, // >0 inverted-hull ink outline width
    #[serde(default)]
    pub outline_color: Option<String>, // optional colored outline hex (default pitch black)
    #[serde(default)]
    pub outline_emissive: f32, // >0 emissive intensity for glowing colored rim outlines
    #[serde(default = "default_one")]
    pub bloom: f32, // emissive bloom multiplier (0=crisp no-bleed)
    #[serde(default)]
    pub triplanar: bool, // world-space normal-blended texture projection (0 UV stretching)
    #[serde(default)]
    pub top_color: Option<String>, // layered up-facing surface tint (moss/snow/dust)
    #[serde(default)]
    pub top_amount: f32,
    #[serde(default = "default_one")]
    pub top_sat: f32, // saturation multiplier for top layer (default 1.0, configurable 0..2.5)
    #[serde(default)]
    pub cavity_color: Option<String>, // layered crevice/cavity tint
    #[serde(default)]
    pub cavity_amount: f32,
    #[serde(default)]
    pub edge_color: Option<String>, // curvature-driven convex edge-wear highlight tint
    #[serde(default)]
    pub edge_amount: f32,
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
    #[serde(default)]
    pub fade_u: [f32; 2], // [lo, hi] smooth UV.u tail/head alpha feathering (0..1)
    #[serde(default)]
    pub fade_v: [f32; 2], // [lo, hi] smooth UV.v cross-edge alpha feathering (0..1)
    #[serde(default)]
    pub streaks: [f32; 2], // [freq, amount] anisotropic motion-streak striations along u
    #[serde(default)]
    pub alpha_noise: [f32; 2], // [scale, amount] animated fBm wispy alpha breakup
    #[serde(default)]
    pub erode: [f32; 2], // [amp, freq] anisotropic domain-warped fBm flame/energy edge erosion
    #[serde(default)]
    pub alpha_cut: [f32; 2], // [thresh, soft] crisp stylized cel/sakuga alpha cutoff on uv_mask
    #[serde(default)]
    pub uv_swap: bool,  // transpose (u, v) -> (v, u) for universal shader/streak orientation
    #[serde(default)]
    pub vfx_ramp: Vec<String>, // optional 2-3 stop hex color ramp (#core,#mid,#edge) for translucent/VFX shading
    #[serde(default)]
    pub ramp_mode: String, // center_v (default) | v | u | radial | fresnel
    #[serde(default)]
    pub uv_scroll: [f32; 2], // animated [du, dv] UV scroll speed per second
    #[serde(default)]
    pub fresnel_fade: f32, // >0 multiplies translucent alpha by ndv^fresnel_fade (soft volumetric god-ray shafts!)
    #[serde(default)]
    pub sort_layer: i8, // -8..8 translucent draw-order bias (layer=1 draws over layer=0)
    #[serde(default)]
    pub cutout: [f32; 2], // [scale, thresh] opaque PBR fBm alpha-test cutout (ragged cloth/foliage)
    #[serde(default)]
    pub tear_u: f32, // 0..1 trailing-edge UV.u erosion for tattered capes/banners/flags
    #[serde(default = "default_clip_u")]
    pub clip_u: [f32; 2], // [u0, u1] animatable UV.u reveal/wipe window (0..1 -> whip & dissolve!)
    #[serde(default)]
    pub fade_r: [f32; 2], // [inner, outer] radial feathering on centered planar discs/rings (r=0..1)
    #[serde(default)]
    pub volumetric: f32, // 0..1 lit volumetric smoke/cloud scattering (wrapped N.L + backlit silver lining + core glow)
    #[serde(default)]
    pub dissolve: [f32; 3], // [amount 0..1, noise_freq, edge_band_width] animated fBm dissolve with hot burning edge
    #[serde(default)]
    pub dissolve_color: Option<String>, // burning edge glow color hex (defaults to emissive or #ffaa33)
    #[serde(default)]
    pub dissolve_intensity: f32, // burning edge HDR intensity (default 3.2)
}

fn default_clip_u() -> [f32; 2] {
    [0.0, 1.0]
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
            uv_world_scale: 0.0,
            vfx: None,
            blend: "opaque".into(),
            shade: "pbr".into(),
            outline: 0.0,
            outline_color: None,
            outline_emissive: 0.0,
            bloom: 1.0,
            triplanar: false,
            top_color: None,
            top_amount: 0.0,
            top_sat: 1.0,
            cavity_color: None,
            cavity_amount: 0.0,
            edge_color: None,
            edge_amount: 0.0,
            em_mask: None,
            em_thresh: 0.55,
            soft_fade: 0.38,
            fresnel: 0.0,
            refract: 0.0,
            vfx_disp: 0.0,
            fade_u: [0.0, 0.0],
            fade_v: [0.0, 0.0],
            streaks: [0.0, 0.0],
            alpha_noise: [0.0, 0.0],
            erode: [0.0, 0.0],
            alpha_cut: [0.0, 0.0],
            uv_swap: false,
            vfx_ramp: Vec::new(),
            ramp_mode: String::new(),
            uv_scroll: [0.0, 0.0],
            fresnel_fade: 0.0,
            sort_layer: 0,
            cutout: [0.0, 0.0],
            tear_u: 0.0,
            clip_u: [0.0, 1.0],
            fade_r: [0.0, 0.0],
            volumetric: 0.0,
            dissolve: [0.0, 4.0, 0.09],
            dissolve_color: None,
            dissolve_intensity: 3.2,
        }
    }
}

/// Blender-Compositor-grade HDR post-processing settings (`post streaks=.. star=.. chroma=.. radial_blur=.. vignette=.. sat=.. contrast=..`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PostFxDef {
    #[serde(default)]
    pub glare_streaks: f32, // 0..3 horizontal anamorphic lens flare streaks
    #[serde(default)]
    pub glare_star: f32,    // 0..3 4-point diagonal star glare
    #[serde(default = "default_glare_thresh")]
    pub glare_thresh: f32,  // HDR brightness threshold for glare (default 0.85)
    #[serde(default)]
    pub chroma: f32,        // 0..2 radial chromatic aberration RGB dispersion
    #[serde(default)]
    pub radial_blur: f32,   // 0..1 radial impact zoom-blur strength
    #[serde(default = "default_blur_center")]
    pub blur_center: [f32; 2], // normalized [0..1, 0..1] zoom-blur focal point
    #[serde(default)]
    pub vignette: f32,      // 0..1 cinematic vignette strength
    #[serde(default = "default_one")]
    pub saturation: f32,    // 0..2 color saturation/vibrance multiplier
    #[serde(default = "default_one")]
    pub contrast: f32,      // 0.5..1.8 filmic pivot contrast
    #[serde(default = "default_bloom_clamp")]
    pub bloom_clamp: f32,   // 0.2..8.0 soft-knee HDR ceiling before bloom/glare (prevents whiteout)
    #[serde(default = "default_one")]
    pub streaks_falloff: f32, // 0.25..4.0 exponential falloff exponent for glare streaks
}

fn default_bloom_clamp() -> f32 {
    1.65
}

fn default_glare_thresh() -> f32 {
    0.85
}

fn default_blur_center() -> [f32; 2] {
    [0.5, 0.5]
}

impl Default for PostFxDef {
    fn default() -> Self {
        Self {
            glare_streaks: 0.0,
            glare_star: 0.0,
            glare_thresh: 0.85,
            chroma: 0.0,
            radial_blur: 0.0,
            blur_center: [0.5, 0.5],
            vignette: 0.0,
            saturation: 1.0,
            contrast: 1.0,
            bloom_clamp: 1.65,
            streaks_falloff: 1.0,
        }
    }
}

impl PostFxDef {
    #[inline]
    pub fn is_inactive(&self) -> bool {
        self.glare_streaks <= 0.005
            && self.glare_star <= 0.005
            && self.chroma <= 0.005
            && self.radial_blur <= 0.005
            && self.vignette <= 0.005
            && (self.saturation - 1.0).abs() <= 0.01
            && (self.contrast - 1.0).abs() <= 0.01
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

fn default_joint_kind() -> String {
    "motor6d".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JointDef {
    pub id: String,
    pub part0: String,
    pub part1: String,
    #[serde(default)]
    pub pivot: Option<[f32; 3]>,
    #[serde(default)]
    pub rot: [f32; 3],
    #[serde(default)]
    pub c0: Option<[f32; 6]>,
    #[serde(default)]
    pub c1: Option<[f32; 6]>,
    #[serde(default = "default_joint_kind")]
    pub kind: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RigPreviewAttach {
    pub target: String,
    pub members: Vec<String>,
    pub limb: String,
    pub c0: [f32; 6],
    pub c1: [f32; 6],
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
    #[serde(default)]
    pub inverted_hull: bool, // single-shell inverted-winding cel-outline hull (strict backface cull, CastShadow=false, preserve inward winding on export)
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
    #[serde(default)]
    pub near: f32,
    #[serde(default)]
    pub far: f32,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zenith: Option<String>, // #hex upper sky color
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub horizon: Option<String>, // #hex horizon band color
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<String>, // #hex lower hemisphere color
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounce: Option<String>, // #hex neutral diffuse ground-bounce override (decoupled from terrain/horizon)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sun_dir: Option<[f32; 3]>, // sun/star-flare direction
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sun_color: Option<String>, // #hex sun/flare tint
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sun_intensity: Option<f32>, // 0..6 sun/horizon flare intensity
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stars: Option<f32>, // 0..2 procedural starfield intensity
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nebula: Option<f32>, // 0..2 procedural galactic/aurora nebula intensity
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nebula_c1: Option<String>, // #hex primary nebula band tint
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nebula_c2: Option<String>, // #hex secondary nebula band tint
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clouds: Option<f32>, // 0..2 backlit procedural clouds intensity
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud_height: Option<f32>, // cloud ceiling height (0.04=horizon, 0.35=mid sky)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud_rim: Option<String>, // #hex backlit cloud rim tint
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moon: Option<f32>, // 0..2 procedural moon disc intensity
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moon_dir: Option<[f32; 3]>, // moon direction
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_color: Option<String>, // #hex IBL key light tint override
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rim_color: Option<String>, // #hex IBL rim light tint override
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub void_floor: Option<bool>, // true hides studio floor; false shows it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub softbox: Option<f32>, // 0..2.5 studio softbox IBL tent strength (works even over dark backdrop)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cyclorama: Option<bool>, // true renders seamless vignette backdrop + matte shadow-catcher floor
}

impl EnvDef {
    pub fn clear_sky_overrides(&mut self) {
        self.zenith = None;
        self.horizon = None;
        self.ground = None;
        self.bounce = None;
        self.sun_dir = None;
        self.sun_color = None;
        self.sun_intensity = None;
        self.stars = None;
        self.nebula = None;
        self.nebula_c1 = None;
        self.nebula_c2 = None;
        self.clouds = None;
        self.cloud_height = None;
        self.cloud_rim = None;
        self.moon = None;
        self.moon_dir = None;
        self.key_color = None;
        self.rim_color = None;
        self.void_floor = None;
        self.softbox = None;
        self.cyclorama = None;
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CamPathDef {
    pub points: Vec<[f32; 3]>,
    #[serde(default)]
    pub targets: Vec<[f32; 3]>,
    pub t0: f32,
    pub t1: f32,
    #[serde(default = "default_ease_smooth")]
    pub ease: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fov: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roll: Option<f32>,
}

fn default_ease_smooth() -> String {
    "smooth".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShotDef {
    pub name: String,
    pub t0: f32,
    pub t1: f32,
    pub pos: [f32; 3],
    pub target: [f32; 3],
    #[serde(default = "default_shot_fov")]
    pub fov: f32,
    #[serde(default)]
    pub roll: f32,
    #[serde(default = "default_shot_trans")]
    pub transition: String, // "cut" | "fade" | "flash" | "white_flash" | "crossfade"
    #[serde(default)]
    pub trans_dur: f32,
}

fn default_shot_fov() -> f32 {
    45.0
}

fn default_shot_trans() -> String {
    "cut".into()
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
pub struct InstanceTransform {
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub scale: [f32; 3],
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
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cameras: BTreeMap<String, CameraDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cam_paths: Vec<CamPathDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shots: Vec<ShotDef>,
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
    pub post: PostFxDef,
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
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bind_bone_masks: BTreeMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub space_switches: Vec<SpaceSwitchKey>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drivers: Vec<MorphDriverDef>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sfx_defs: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub instance_arrays: BTreeMap<String, Vec<InstanceTransform>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub resolved_assets: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joints: Vec<JointDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rig_previews: Vec<RigPreviewAttach>,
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
            cameras: BTreeMap::new(),
            cam_paths: Vec::new(),
            shots: Vec::new(),
            version: 1,
            vfx_stacks: BTreeMap::new(),
            rigs: BTreeMap::new(),
            clips: BTreeMap::new(),
            nla_strips: Vec::new(),
            timeline: TimelineState::default(),
            sockets: Vec::new(),
            emitters: Vec::new(),
            fog: None,
            post: PostFxDef::default(),
            groups: BTreeMap::new(),
            units: "meters".into(),
            dsl_vars: BTreeMap::new(),
            dsl_macros: BTreeMap::new(),
            voxel_heat_binds: BTreeMap::new(),
            bind_bone_masks: BTreeMap::new(),
            space_switches: Vec::new(),
            drivers: Vec::new(),
            sfx_defs: BTreeMap::new(),
            instance_arrays: BTreeMap::new(),
            resolved_assets: BTreeMap::new(),
            joints: Vec::new(),
            rig_previews: Vec::new(),
        }
    }
}

