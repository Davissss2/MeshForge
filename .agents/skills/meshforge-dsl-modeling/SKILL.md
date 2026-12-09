---
name: meshforge-dsl-modeling
description: >-
  Complete Micro-DSL reference and high-craft 3D modeling playbook for MeshForge:
  SDF organic sculpting, Catmull-Rom lofting, beveled hard-surface primitives, BSP CSG,
  Principled BSDF material tuning, and preset authoring. Use when building 3D assets or presets.
---

# MeshForge 3D Modeling & Micro-DSL Playbook

## Choosing the Right Modeling Primitive
Never stack raw sharp `box` primitives for realistic or stylized assets:
- **Hard-surface / Mechanical / Architecture**: Use `rbox w,h,d,bevel,seg` and `rcyl rt,rb,h,bevel,seg`. Chamfered edges catch specular highlights and separate parts visually.
- **Vehicles / Fuselages / Curved Shells**: Use `loft "z0:x0,y0;...|z1:x0,y0;..." subdivZ` with 5–8 cross-section rings.
- **Organic / Cartoon / Characters / Trees / Rocks**: Use `sdf "shape|s+k:shape|..." res` (Surface Nets with smooth-union `s+k` and smooth-subtract `s-k`).
- **Cables / Handles / Pipes**: Use `tube "x0,y0,z0;x1,y1,z1;..." r seg` (auto-smoothed via Catmull-Rom).
- **Precision Cutouts / Bores / Holes**: Use `bool sub <target> <cutter>` on clean `box`/`cyl` meshes, then frame cavities with `torus`/`rcyl` collars.
- **Layout Without Math Errors**: Always use `ground <id|all>`, `stack <top> on <base> [gap]`, `align <id> <tgt> xz`, `fit <id> w,h,d`, and `scatter <src> on <surf> N seed smin,smax`.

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

## Adding a New Preset (`src/presets.rs`)
1. Add `(name, description)` entry to `list_presets()`.
2. Add match arm in `get_preset_dsl()` starting with `clear; env <env>` and ending with a well-margined `cam @x,y,z -> tx,ty,tz fov=38`.
3. Test via `.\target\release\meshforge.exe exec "preset <name>" -o test.png --res 720` (or `--pathtrace --samples 40`).
