---
name: meshforge-dsl-modeling
description: >-
  [MESHFORGE · 3D/Rig/Anim/VFX DSL] Complete Micro-DSL reference and high-craft 3D modeling & anime VFX playbook for MeshForge:
  SDF organic sculpting, Catmull-Rom lofting, beveled hard-surface primitives, BSP CSG, crisp sakuga VFX (`erode`, `alpha_cut`, `vfx_sigil`),
  Principled BSDF material tuning, and preset authoring. Use when building 3D/VFX assets in MeshForge (NOT Blender).
---

# MeshForge 3D Modeling & Micro-DSL Playbook

## Modular & Parametric Scene Structure (Zero Monoliths, Zero Hardcodes)
- Split non-trivial projects into focused modules (`materials.mforge`, `rig.mforge`, `vfx.mforge`, `scene.mforge`) wired via `include "materials.mforge"` or optional `include? "local_overrides.mforge"` (relative to the current file, cycle-guarded).
- Declare configurable defaults with `param accent = #38bdf8` / `let? scale = 1.0` so any user or AI can render/export variants via CLI `--var accent=#f97316` or `meshforge batch jobs.json` (`"vars": {...}`) without duplicating files.
- Always run `meshforge spec core|geo|vfx|anim|sfx` before guessing flags, and `meshforge lint` + `meshforge query invariants|craft|contacts` before expensive renders.

## Choosing the Right Modeling Primitive
Never stack raw sharp `box` primitives for realistic or stylized assets:
- **Hard-surface / Mechanical / Architecture**: Use `rbox w,h,d,bevel,seg` and `rcyl rt,rb,h,bevel,seg`. Chamfered edges catch specular highlights and separate parts visually.
- **Vehicles / Fuselages / Curved Shells**: Use `loft "z0:x0,y0;...|z1:x0,y0;..." subdivZ` with 5–8 cross-section rings.
- **Organic / Cartoon / Characters / Trees / Rocks**: Use `sdf "shape|s+k:shape|..." res` (Surface Nets with smooth-union `s+k` and smooth-subtract `s-k`).
- **Curved Horns / Tails / Digitigrade Limbs / Wing Spars / Tentacles / Organic Branches**: Use `spline "x0,y0,z0,r0|x1,y1,z1,r1|..." [rseg]` (parallel-transport Catmull-Rom variable-radius tapered 3D tube with sealed caps — ZERO elbow seams, ZERO floating flat cone bases!).
- **Cables / Handles / Pipes**: Use `tube "x0,y0,z0;x1,y1,z1;..." r seg` (constant radius).
- **Voxel / Crystal Sculptures & AAA Voxel VFX**: Sculpt characters/props cleanly and unify onto ONE world voxel grid with `vox_merge <out> <pat> cell=0.05 ao=0.56 jitter=0.03 solid=1` (true 4-corner voxel AO + greedy meshing). For AAA voxel anime/magic VFX in 1 line each, use `vfx_vox_orb` (concentric porous HDR voxel sphere + orbiting motes/frames), `vfx_vox_spiral` (3D volumetric voxel energy ribbon swirl), `vfx_vox_plume` (turbulent erupting voxel fire/energy plume), `vfx_vox_debris` (floating fractured multi-voxel rock slabs), plus `emitter ... orient=cube|frame|vel pull=.. drag=.. curve=pop c3=#..` and `env void_purple` (pitch-dark violet void with zero studio floor).
- **Crisp Anime Sakuga VFX & Procedural Sigils (Layer 1)**: Pair `ribbon_curve ... crescent=1` or `sweep` with `mat ... blend=alpha|add ramp=#core,#mid,#edge ramp_mode=center_v fade_u=.. fade_v=.. erode=0.58,6.5 alpha_cut=0.22,0.045 bloom=0.55` for razor-sharp, domain-warped organic anime flame silhouettes with zero blurry haze! Use `vfx_sigil <id> r=1.5 points=8 rings=3 ticks=32 spikes=8 c1=#22e8ff c2=#ff3878 c3=#ffffff` for vector-sharp procedural magic circles, summoning seals, and sci-fi portals in 1 line.
- **Cinematic VFX 3.0 (Blender Compositor, Lit Volumetric Smoke & Burning Dissolve — Layer 1)**:
  - **Compositor Post-FX (`post`)**: `post streaks=0.85 star=0.45 thresh=0.95 chroma=0.22 radial_blur=0.10 center=0.5,0.48 vignette=0.28 sat=1.12 contrast=1.08` adds anamorphic horizontal lens flares, 4-point star glare, radial impact zoom-blur & RGB chromatic aberration directly in HDR.
  - **Lit Volumetric Smoke/Explosions (`vol=0..1` + `vfx_cloud`)**: `vfx_cloud plume r=1.15 lobes=18 disp=0.42` paired with `mat ... blend=alpha vol=0.95 fresnel_fade=1.2 alpha_noise=4.5,0.35 e=#ff6a14 ei=2.4 dissolve=0.18,4.2,0.09 dissolve_c=#fff4d6 dissolve_i=3.4` renders 3D wrapped-lit billowing smoke with backlit silver-lining, incandescent crevice glow & hot burning dissolve edges.
  - **Chromatic Bilinear Refraction & Impact Lines**: `blend=refract refract=0.45 fresnel=1.8` distorts background HDR with organic 2-octave curl noise + RGB chromatic dispersion; `vfx_impact_lines` generates 3D radiating tapered action streaks around any focal origin. (See `examples/cinematic_vfx_burst.mforge`.)
- **Bottleneck-First & Generality Rule for Reference Images**: When recreating a reference photo, never brute-force hundreds of manual boxes AND never hardcode one-off themed Rust code. Audit what *universal* primitive/shader/sky/texture/scatter tool is missing, build the generic parametric Layer-1 tool in Rust (with optional thin Layer-2 presets), then compose the specific look in DSL and iterate with headless side-by-side Visual QA until AAA fidelity.
- **Composable Procedural Textures (`tex=graph:...`)**: Compose arbitrary multi-layer PBR albedo + roughness + normal + emissive textures in 1 line without Rust edits — works on BOTH opaque PBR meshes AND Pass-2 translucent/additive VFX (`blend=add|alpha`) AND supports **3D geometry-driven masks** (`mask=mesh_curv|mesh_cav|mesh_ao|world_up|thickness`, baked per-mesh in rasterizer, path tracer, and GLB export!): `tex=graph:warped,c1=#050814,c2=#7a2cff,s=2.5,warp=0.4|solid,c1=#d8e4f0,mask=mesh_curv,lo=0.25,hi=0.75|solid,c1=#1e2918,mask=world_up,lo=0.4,hi=0.85` (supports `polar=1`, `ring`, `glyph_ring`, `stars`, `voronoi_edge`, `ridged`, `warped`). Built-in presets (`nebula`, `water`, `wood`, `bark`, etc.) remain thin 1-token shortcuts.
- **Physical Glass & Crystal Optics (`tr` / `ior`)**: `mat ice #44ccff tr=0.78 ior=1.31 r=0.08 edge=#ddf8ff:0.6 e=#0099ff ei=0.35` renders real screen-space Snell refraction with chromatic dispersion, Beer-Lambert crystal tint, full GGX specular, Schlick Fresnel, and clean alpha icon compositing — zero opaque workarounds needed.
- **Composable Particle Emitters & Live Trails**: Use `emitter <id> sparks @pos t0=1.15 oneshot=1 prewarm=0 count=64 orient=vel floor_y=0.02 radial=1.5 parent=weapon_tip` (supports `key <emitterId> vis <t> 0|1`, ground bounce `floor_y=`, outward `radial=` velocity, and live bone-attached `parent=`) and `motion_trail <id> target=weapon window=0.25 base=0,0,0 tip=0,1.6,0 m=slash_mat` (curved crescent taper + noise-warped `streaks` + automatically hidden in `--aov skeleton`). Never rely on hardcoded VFX templates when authoring original spells!
- **Parametric Sky & Lighting (`env ...`)**: Start from any preset OR customize every optical sky channel directly in DSL: `env void zenith=#04081a horizon=#ff6b4a ground=#060812 sun=0.35,0.06,-0.93 sun_c=#ffd28a sun_i=2.2 stars=1.0 nebula=0.9 neb_c1=#8833ff neb_c2=#22ccff clouds=0.7 cloud_h=0.06 moon=0.0 void=1`.
- **Unified Parametric Surface Coat (`mod <id> coat:...`)**: Scatter geometry across any surface with normal/cluster/color control: `mod <id> coat:shape=strand|tuft|clump|spike|scale|crystal,n=600,len=0.14,w=0.04,droop=0.45,curl=0.2,ny=0.1,c1=#2a1e16,c2=#7c624a,cluster=0.35,seed=7`. (`fur_coat` and `moss_coat` are thin preset aliases on top.)
- **Mesh Repair, Quad Retopo, Fracture, Rigid & PBD Cloth Physics**: Clean up CSG/imported geometry with `mod <id> repair[:eps]`, `mod <id> retopo:target=2000,loops=1,crease=38` (quad-dominant pairing + Catmull-Clark joint edge-loop subdivision + Taubin smooth) and `mod <id> quad_smooth[:iters,crease]`; re-center pivots with `origin <id|pat> center|bottom|top|left|right|front|back`; shatter any mesh into watertight Voronoi shards with `fracture <obj> cells=8 seed=7 gap=0.015 explode=0.05`, simulate rigid collisions via `sim_rigid <pat> clip=shatter dur=1.5 fps=30 g=-9.8 bounce=0.35 floor=0 explode=3.0`, and simulate PBD cloth/capes/hair with rig capsule collisions via `sim_cloth <obj> clip=cloth dur=1.5 frames=12 pin=top rig=<rig> wind=2,0,0 stiff=0.85 floor=0`.
- **Precision Cutouts / Bores / Holes**: Use `bool sub <target> <cutter>` on clean `box`/`cyl` meshes, then frame cavities with `torus`/`rcyl` collars.
- **Layout Without Math Errors**: Always use `palette <cyber|fantasy|scifi|gold_royal|dark_souls|pastel>` (6 coordinated PBR materials), `snap <A> to <B> <top|bottom|left|right|front|back|center> [gap=0]`, `mirror_obj <src> <dst> [x]`, `ring_array <src> <N> [r=1.5]`, `ground <id|all>`, `stack <top> on <base> [gap]`, `align <id> <tgt> xz`, `fit <id> w,h,d`, `scatter <src> on <surf> N seed smin,smax`, `forge <sword|gun|shield|tower|tree> [seed=42 style=fantasy]`, and finish with `cam auto [hero|front|side|top|icon]`.

## Critical Geometry Rules

### 1. Catmull-Rom `loft` Winding & Format
- Format: `"z0:x0,y0;x1,y1;...|z1:x0,y0;..."` followed by `subdivZ` (e.g. `4` or `5`).
- Every ring MUST have the **exact same vertex count**.
- Order ring points **counter-clockwise in XY** (`bottom-center -> bottom-right -> side-right -> top-right -> top-center -> top-left -> side-left -> bottom-left`) with **`z` increasing from rear (`-Z`) to front (`+Z`)** so outward normals point cleanly away from the body.

### 2. SDF Sculpting (`sdf`) Recipes
- Shapes: `sph:x,y,z,r` | `ell:x,y,z,rx,ry,rz` | `box:x,y,z,hx,hy,hz,bevel` | `cap:x0,y0,z0,x1,y1,z1,ra,rb` (tapered capsule!) | `tor:x,y,z,R,r`.
- Boolean ops (prefix before shape, separated by `|`):
  - `s+0.2:` smooth union (blend radius `0.2` — liquid clay join for roots/branches/foliage clouds)
  - `s-0.1:` smooth subtract
  - `+:` hard union, `-:` hard subtract, `&:` intersect
- Resolution `res`: `24-32` for small rocks/props, `38-48` for hero trees/trunks/characters (max `72`).

### 3. Principled BSDF Material Tuning (Avoid Amateur Artifacts)
- **Matte organic (cartoon foliage, bark, grass, dirt, stone)**: `r=0.88..0.95 m=0.0`. For stylized backlit foliage add `sss=0.45..0.68`. NEVER use `r < 0.75` on leaves or bark (creates latex/plastic balloon sheen).
- **Automotive clearcoat paint**: deep base color (e.g. `#920b1a`), `r=0.12 m=0.78 cc=1.0`.
- **Tinted car/cockpit glass**: `#080d14 r=0.04 m=0.35 cc=1.0`.
- **Brushed steel / titanium**: `r=0.24..0.28 m=0.86 tex=brushed:#d2dce8,#9aa6b4,s=3,b=0.14`.
- **Satin carbon fiber**: `r=0.34..0.38 m=0.55 tex=carbon:#282f3b,#191e26,s=2,b=0.12` (keep `s <= 3`, `b <= 0.16` to prevent shimmering moire).
- **Marble / stone on cylinders & domes**: apply `mod <id> uv:box,0.4` and rotate repeated columns (`r=0,17,0`, `r=0,73,0`...) so veins never stretch or repeat identically.
- **Emissive glow & Colored/Emissive Anime Outlines**: `e=#00e8ff ei=2.8..3.4` + optionally place a matching `light <id> point @x,y,z c=#00e8ff i=1.4` nearby for real colored bounce. For dual-tone pitch-black-core + glowing-rim anime VFX (Solo Leveling shadow lightning, Black Clover Anti-Magic slashes/auras, dark flames), use `mat bolt #030106 shade=unlit outline=0.016 outline_c=#a855f7 outline_ei=2.8 bloom=1.1` paired with `vfx_lightning ... path="x0,y0,z0;..." solid=1`!
- **Universal Composable Layer-1 VFX (Zero Hardcoded Templates)**: Build any anime/game VFX directly from parametric primitives: `ribbon_curve ... segs=40 up=0,0,1 crescent=1` + `mat ... blend=add ramp=#fff,#c084fc,#581c87 fade_u=0.45,0.08 fade_v=0.3,0.3 streaks=14,0.65 alpha_noise=3.5,0.4 scroll=-2,0`; `vfx <id> new` + `vfx <id> add <layer> rune|flames|wisps|ink|crescent|cracks|smoke`; time-gated `motion_trail ... t0=0.4 t1=0.9 window=0.22`; and `emitter ... size=0.05,0.01 t0=.. t1=.. oneshot=0|1`.
- **Zero-Math Auto-Aligned Rig Limbs**: Use `limb <id> <rig:bone> w[,d] [shape=rbox|rcyl|capsule len=1.0 bevel=0.02 m=mat]` to create & align beveled limbs along any rig bone's `head->tail` axis (including R15/Humanoid A-pose arms) and rigidly attach them in 1 line.

## Adding a New Preset (`src/presets/`)
1. Place preset DSL in the fitting submodule (`classic.rs`, `game.rs`, `showcase.rs`, or `armory_{a,b,c}.rs`, keeping every file `<= 500` lines).
2. Add `(name, description)` entry to `list_presets()` in `src/presets/mod.rs` and dispatch in `get_preset_dsl()`.
3. Start scripts with `clear; env <env>` and end with well-margined `cam @x,y,z -> tx,ty,tz fov=38`.
4. **Pixel-Art / Voxel Icon Assets (`env icon`)**: Use `shade=unlit bloom=0 outline=0.032..0.042` + `tex=px:#pal0,#pal1,...|row0/row1...` (prefix `!#hex` for emissive pixels), orient diagonally on a root `pivot`, and verify with `meshforge exec "preset <name>" -o test.png --res 512` or `meshforge ui-grid armory_18 -o armory.png`.

## Animation, Rigging & Sculpting Commands (Layer-1 Custom First — Zero Hardcoding!)
- **Custom Keyframed Animations (`kf` / `key` / `ik_track`)**: Always author original character actions with composable Layer-1 primitives — never rely on hardcoded `anim_preset`/`act` loops for custom choreography!
  - `rig <id> humanoid|r6|r15|mixamo|quadruped|dragon|serpent|mech [h=1.8]` (note: `-Y` limbs like `thigh`/`upper_arm`/`cape_*` pitch `-Z` on `+rx`, while `+Y` `spine`/`chest` pitch `+Z` on `+rx`).
  - `bone_chain <rig> <prefix> <parent> <N> <dx,dy,dz> [start=@x,y,z spring=1]` (creates 1-indexed `<prefix>_1..<prefix>_N` for capes, tails, scarves, hair).
  - Wildcard rigid armor attachment: `attach helm_* <rig>:head keep` (zero 1-by-1 boilerplate!).
  - Selective cloth skinning: `bind cape_cloth <rig> method=voxel_heat res=48 bones=cape_*` (prevents thigh/arm weight bleed!).
  - Multi-channel 2-handed & floor-plant IK: `ik_track <rig> <id> <endBone> <@pos|objId|rig:bone> [pole=.. w=1]` with animated `key <rig>:ik:<id> weight <t> 0|1`.
  - Custom keyframing, audio & impact feel: `kf <rig> <t> [ease=smooth] hips=p:0,-0.2,0|r:12,0,0 ...`, `hitstop <clip> <t> <dur>`, `sfx_def <name> "<sfx dsl>"`, `sfx <t> <name> [vol=1 pan=0 pitch=1]`, `event <clip> <t> impact_frame|cam_shake|play_sfx <arg>`.
  - (Optional Layer-2 shortcuts `anim_preset` / `act` exist only for rapid blockouts; custom gameplay/reference animations should always be authored with `kf` + `ik_track` + `spring_bone`.)
- **Clip Blending (Bone Masks)**: `clip_blend <out> <baseClip> <overlayClip> [mask=upper_body|lower_body|left_arm|right_arm|all] [w=1.0]` — merges clips & events (e.g. `walk` legs + `slash` torso).
- **Morph & Camera Keyframes**: `key <obj> morph:<name> <t> <weight>` (exports glTF `weights` channel + live CPU deform) and `key cam pos|target|fov <t> <x,y,z>`.
- **Rig Symmetry & Pose Mirror**: `rig_mirror <rig> [l2r|r2l]` (1-line L/R bone + spring symmetry), `pose <rig> mirror [l2r|r2l]`, `key del <target> <prop|all> <time>`, `event del <clip> <time> [name]`.
- **Rigid Bone Attachment Without Double-Offset**: Build accessories/heads/wings in world coordinates on a `pivot`, then run `attach <pivot> <rig:bone> keep` (auto-converts world `pos` to bone-local offset!). Always verify with `scene_audit` or `query rig_audit` — reports unbound parts or asymmetry before rendering!
- **Full `.glb` Rig/Anim Import & `.bvh` Mocap**: `import_glb <prefix> <path.glb> [scale=1 rig=1 anim=1 @x,y,z]` imports external glTF 2.0 meshes, PBR materials, skins (preserving exact `JOINTS_0`/`WEIGHTS_0`), skeletons & animation clips end-to-end; `import_bvh <rig> <clip> <path.bvh> [scale=auto|0.01 fps=30 simplify=0.6 new_rig=0|1 foot_lock=1 floor=0]` parses CMU/Mixamo/Rokoko/Move.ai `.bvh` mocap natively with optional 1-flag anti-slide foot locking.
- **Text-to-ARKit15 Lip-Sync**: `lipsync <obj> <clip> "<text>" [t0=0 dur=2.0 amp=0.85 blink=1 brow=0.35]` — auto-installs `arkit15` facial morphs and generates smooth viseme, blink, and brow keyframes in 1 line.
- **Space Switching (Dynamic Parent Keyframing)**: `space_switch <obj> <t> <world|objId|rig:bone> [keep=1|0]` — switch prop/weapon ownership mid-animation (e.g., hip -> hand -> throw) with `keep=1` exact compensating world offset (zero pop!).
- **Bone-Driven Corrective Morphs (Drivers)**: `driver <obj> morph:<name> from <rig:bone> <rx|ry|rz> [min=0 max=90 w0=0 w1=1]` — automatically drives corrective shape keys (bicep bulge, elbow/shoulder pinch-fix) from live animated bone rotation.
- **Symmetrical Sculpting**: `brush <obj> inflate|dent|smooth|grab @x,y,z r=0.4 s=0.08 sym=x`.
- **AI-First Vision & Numeric QA**: See `.agents/skills/meshforge-ai-first/SKILL.md` for `meshforge query` / `meshforge lint` numeric verification and the Blender/Houdini parity roadmap.
