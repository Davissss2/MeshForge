---
name: meshforge-dsl-modeling
description: >-
  Complete Micro-DSL reference and high-craft 3D modeling playbook for MeshForge:
  SDF organic sculpting, Catmull-Rom lofting, beveled hard-surface primitives, BSP CSG,
  Principled BSDF material tuning, and preset authoring. Use when building 3D assets or presets.
---

# Pormpt para mejorar el programa
# revisando el proyecto que herramientas meterias para que te sea mas sencillo crear ui # crear vfx animaciones o modelos 3d que herramientas tienen otras aplicaciones uqe # # nosotros no tenemos y son muy importantes etc busca cuellos de botella de la app busca # muchos has un estudio grande plan y busca que mejoras le podriamos hacer muchas # mejoras y que solucionar y eso para que consuma poco sea sencillo de usar para la ia y # se haga AAA juegos

# MeshForge 3D Modeling & Micro-DSL Playbook

## Choosing the Right Modeling Primitive
Never stack raw sharp `box` primitives for realistic or stylized assets:
- **Hard-surface / Mechanical / Architecture**: Use `rbox w,h,d,bevel,seg` and `rcyl rt,rb,h,bevel,seg`. Chamfered edges catch specular highlights and separate parts visually.
- **Vehicles / Fuselages / Curved Shells**: Use `loft "z0:x0,y0;...|z1:x0,y0;..." subdivZ` with 5–8 cross-section rings.
- **Organic / Cartoon / Characters / Trees / Rocks**: Use `sdf "shape|s+k:shape|..." res` (Surface Nets with smooth-union `s+k` and smooth-subtract `s-k`).
- **Curved Horns / Tails / Digitigrade Limbs / Wing Spars / Tentacles / Organic Branches**: Use `spline "x0,y0,z0,r0|x1,y1,z1,r1|..." [rseg]` (parallel-transport Catmull-Rom variable-radius tapered 3D tube with sealed caps — ZERO elbow seams, ZERO floating flat cone bases!).
- **Cables / Handles / Pipes**: Use `tube "x0,y0,z0;x1,y1,z1;..." r seg` (constant radius).
- **Voxel / Crystal Sculptures & AAA Voxel VFX**: Sculpt characters/props cleanly and unify onto ONE world voxel grid with `vox_merge <out> <pat> cell=0.05 ao=0.56 jitter=0.03 solid=1` (true 4-corner voxel AO + greedy meshing). For AAA voxel anime/magic VFX in 1 line each, use `vfx_vox_orb` (concentric porous HDR voxel sphere + orbiting motes/frames), `vfx_vox_spiral` (3D volumetric voxel energy ribbon swirl), `vfx_vox_plume` (turbulent erupting voxel fire/energy plume), `vfx_vox_debris` (floating fractured multi-voxel rock slabs), plus `emitter ... orient=cube|frame|vel pull=.. drag=.. curve=pop c3=#..` and `env void_purple` (pitch-dark violet void with zero studio floor).
- **Bottleneck-First Rule for Reference Images**: When recreating a reference photo, never brute-force hundreds of manual boxes — audit what primitive/shader/VFX tool is missing, implement it cleanly in Rust first, then iterate with headless side-by-side Visual QA until the result matches the reference at AAA level.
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
- **Emissive glow**: `e=#00e8ff ei=2.8..3.4` + optionally place a matching `light <id> point @x,y,z c=#00e8ff i=1.4` nearby for real colored bounce on surrounding surfaces and studio floor.

## Adding a New Preset (`src/presets/`)
1. Place preset DSL in the fitting submodule (`classic.rs`, `game.rs`, `showcase.rs`, or `armory_{a,b,c}.rs`, keeping every file `<= 500` lines).
2. Add `(name, description)` entry to `list_presets()` in `src/presets/mod.rs` and dispatch in `get_preset_dsl()`.
3. Start scripts with `clear; env <env>` and end with well-margined `cam @x,y,z -> tx,ty,tz fov=38`.
4. **Pixel-Art / Voxel Icon Assets (`env icon`)**: Use `shade=unlit bloom=0 outline=0.032..0.042` + `tex=px:#pal0,#pal1,...|row0/row1...` (prefix `!#hex` for emissive pixels), orient diagonally on a root `pivot`, and verify with `meshforge exec "preset <name>" -o test.png --res 512` or `meshforge ui-grid armory_18 -o armory.png`.

## Animation, Rigging & Sculpting Commands
- **Humanoid, R6, R15 & Quadruped Presets**: `anim_preset <rig> idle|walk|run|slash|combo|cast|jump|wave|dance` (auto-adapts to humanoid, Roblox R6, Roblox R15, Mixamo, and Quadruped skeletons). For Roblox R6 characters (`rig <id> r6`), attach every rigid limb with `attach <part> "<rig>:<bone>" keep` (never soft `bind all` which stretches blocky limbs). Roblox exports (`roblox-anim`) automatically run an **8-corner Ground-Plane Foot-Clamp solver** so feet never sink underground during grooves, squats, or walks while preserving airborne jumps!
- **Clip Blending (Bone Masks)**: `clip_blend <out> <baseClip> <overlayClip> [mask=upper_body|lower_body|left_arm|right_arm|all] [w=1.0]` — merges clips & events (e.g. `walk` legs + `slash` torso).
- **Morph & Camera Keyframes**: `key <obj> morph:<name> <t> <weight>` (exports glTF `weights` channel + live CPU deform) and `key cam pos|target|fov <t> <x,y,z>`.
- **Pose Mirror & Key/Event Delete**: `pose <rig> mirror [l2r|r2l]`, `key del <target> <prop|all> <time>`, `event del <clip> <time> [name]`.
- **Rigid Bone Attachment Without Double-Offset**: Build accessories/heads/wings in world coordinates on a `pivot`, then run `attach <pivot> <rig:bone> keep` (auto-converts world `pos` to bone-local offset!). Always verify with `scene_audit` — it reports `unbound_animated` if any part was forgotten and would detach during rig animation!
- **Mocap Import (`.bvh`)**: `import_bvh <rig> <clip> <path.bvh> [scale=auto|0.01 fps=30 simplify=0.6 new_rig=0|1]` — parses CMU/Mixamo/Rokoko/Move.ai `.bvh` files natively and auto-retargets onto any MeshForge skeleton.
- **Text-to-ARKit15 Lip-Sync**: `lipsync <obj> <clip> "<text>" [t0=0 dur=2.0 amp=0.85 blink=1 brow=0.35]` — auto-installs `arkit15` facial morphs and generates smooth viseme, blink, and brow keyframes in 1 line.
- **Space Switching (Dynamic Parent Keyframing)**: `space_switch <obj> <t> <world|objId|rig:bone> [keep=1|0]` — switch prop/weapon ownership mid-animation (e.g., hip -> hand -> throw) with `keep=1` exact compensating world offset (zero pop!).
- **Bone-Driven Corrective Morphs (Drivers)**: `driver <obj> morph:<name> from <rig:bone> <rx|ry|rz> [min=0 max=90 w0=0 w1=1]` — automatically drives corrective shape keys (bicep bulge, elbow/shoulder pinch-fix) from live animated bone rotation.
- **Symmetrical Sculpting**: `brush <obj> inflate|dent|smooth|grab @x,y,z r=0.4 s=0.08 sym=x`.
- **AI-First Vision & Numeric QA**: See `.agents/skills/meshforge-ai-first/SKILL.md` for `meshforge query` / `meshforge lint` numeric verification and the Blender/Houdini parity roadmap.
