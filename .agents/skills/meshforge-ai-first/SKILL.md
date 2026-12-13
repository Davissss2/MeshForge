---
name: meshforge-ai-first
description: >-
  [MESHFORGE · Zero-Blender Rust Engine] AI-First 3D Engine Vision, Blender/Houdini/Cascadeur Parity Roadmap, and Numeric-Before-Vision
  Playbook for MeshForge. Use when designing new engine capabilities for AI agents, deciding
  between pure MeshForge vs Blender Bridge, or verifying 3D scenes/animations numerically before rendering.
---

# MeshForge AI-First Vision & Parity Playbook

## Core Idea (Why MeshForge Exists for AI, Not Humans)
Blender, Maya, Houdini, and Cascadeur were built around human viewports, mouse gizmos, and heavy GUI ecosystems. MeshForge is designed from the ground up as a **single-binary, zero-dep, headless-first 3D/Animation/VFX/UI engine operated natively by AI agents**:
1. **Token-Minimal Semantics over Raw Code**: Express AAA models, rigs, animations, lip-sync, VFX, and Game UIs in 1-line compact Micro-DSL commands (95–99% fewer tokens than `bpy` scripts or raw `.obj`).
2. **Numeric Truth Before Vision Tokens**: Verify raycasts, part clearance, floor/object collisions, bone world positions, Center-of-Mass, and DSL syntax in `<2 ms` via JSON (`meshforge query`, `meshforge lint`, MCP `spatial_query`) BEFORE spending expensive multimodal vision renders.
3. **Automation-First & 2-Layer Composable Architecture ("Generality Rule")**:
   - **Zero-Blender-Dependency Goal**: Anyone (and any AI agent) must be able to create AAA 3D, materials, lighting, rigging, animation, VFX, and UI in MeshForge with *better* results than Blender and zero dependency on Blender.
   - **Layer 1 (Rust = Universal Primitives)**: Never hardcode single-theme skies, textures, or modifiers in Rust. Always build generic parametric tools so an AI can invent *any* style from DSL without recompiling (`env ... zenith= horizon= stars= nebula= clouds= moon=`, `tex=graph:...`, `mod ... coat:shape=strand|clump|spike|crystal|scale|leaf`, physical PBR optics `tr`/`ior`/`sss`/`cc`).
   - **Layer 2 (DSL / Thin Presets = Fast 1-Token Shortcuts)**: Theme names (`cosmic_horizon`, `nebula`, `fur_coat`, `moss_coat`) live as thin editable defaults over Layer 1 — giving 1-token convenience when standard, and full parametric override/composition when inventing something new.
   - **Generality Test**: Before touching Rust for any new task or reference image, ask: *"What physical/mathematical/geometric primitive is missing so the AI can build this AND 50 other looks on its own?"*
4. **Headless-Only Execution**: Zero browser/ports/GUI required; deterministic CLI (`meshforge exec|query|lint|render|filmstrip|export-game`) and MCP stdio (`meshforge mcp`).

## AI Disadvantages vs Blender/Maya/Cascadeur — Closed Capabilities

| Former AI Gap vs Blender/DCCs | Native MeshForge Solution | Command / Tool |
| :--- | :--- | :--- |
| **External Mocap Interop** (CMU, Mixamo, Rokoko, Move.ai) | Clean-room ASCII `.bvh` parser + auto-retarget to any MeshForge rig + optional 1-flag `foot_lock=1` anti-slide | `import_bvh <rig> <clip> <file.bvh> [scale=auto fps=30 simplify=0.6 new_rig=0 foot_lock=1]` |
| **Full `.glb` Rigged Asset Import** (Mixamo, Meshy, Sketchfab) | Clean-room glTF 2.0 importer parsing meshes, PBR materials, skins (`JOINTS_0`/`WEIGHTS_0` preserved exactly), skeletons & keyframed animations | `import_glb <prefix> <file.glb> [scale=1 rig=1 anim=1 @x,y,z]` |
| **Voronoi Fracture, Rigid & PBD Cloth Physics** | Half-space watertight Voronoi shattering + ballistic/floor/AABB rigid solver + PBD stretch/bend cloth/hair simulator with rig capsule collisions | `fracture <obj> cells=8 ...` / `sim_rigid <pat> dur=1.5 explode=3` / `sim_cloth <obj> rig=<rig> wind=2,0,0` |
| **Quad-Dominant Retopo & Joint Edge-Loops** | Welded QEM budget + curvature/axis-aligned triangle-to-quad pairing + Catmull-Clark quad midpoint loop subdivision + Taubin crease-preserving smooth | `mod <id> retopo:target=2000,loops=1,crease=38` / `mod <id> quad_smooth:4,38` |
| **Geometry-Driven Material Mask Graph** | UV-baked & seam-dilated mesh curvature, cavity, BVH AO, world-up normal & thickness masks directly inside `tex=graph:` across rasterizer, path tracer & GLB | `tex=graph:...|solid,c1=#...,mask=mesh_curv|mesh_cav|mesh_ao|world_up|thickness` |
| **Path Tracer <-> Rasterizer Parity** | Shared per-vertex curvature (`edge`/`cavity`), sakuga VFX (`erode`/`alpha_cut`/`ramp`/`streaks`), procedural `water`, `vol` smoke, `dissolve` & HDR `post` FX | `meshforge render --pathtrace --samples 32` |
| **Multi-Engine Native Auto-Layout UI** | Native responsive layout containers exported across Roblox (`UIListLayout`/`UIGridLayout`), Godot 4 (`HBoxContainer`/`VBoxContainer`/`GridContainer`/`ScrollContainer`), Unity (`display: flex`/`ScrollView`) & UE5 UMG (`HorizontalBox`/`VerticalBox`/`UniformGridPanel`/`ScrollBox`) | `meshforge ui-dsl -i hud.uidsl --roblox ...` / `export_ui_pack_zip` |
| **Blender `bpy` / `BVHTree` Spatial Queries** | Exact Möller–Trumbore scene raycast, AABB/vertex clearance, floor & pairwise contacts, live bone world poses + COM, rig & VFX audits | `meshforge query <ray\|clearance\|contacts\|bones\|rig_audit\|vfx\|stats\|lint> ...` / MCP `spatial_query` |
| **Zero-Shot DSL Error Risk** | Isolated dry-run validator returning structured JSON errors & tri counts without mutating live scene + Levenshtein hints | `meshforge lint "<dsl>" [-i scene.mforge]` / MCP `scene_lint` / `meshforge spec <topic>` |
| **Dynamic Prop Grab/Drop (Space Switching)** | Keyframed parent switching (`world`, object, or `rig:bone`) with `keep=1` exact compensating offset (zero pop!) | `space_switch <obj> <t> <world\|objId\|rig:bone> [keep=1]` |
| **Corrective Shape Keys / Bone Drivers** | Live bone-rotation-driven morph weights (`rx\|ry\|rz` range mapped to `w0..w1`) evaluated per frame | `driver <obj> morph:<name> from <rig:bone> <rx\|ry\|rz> [min=0 max=90 w0=0 w1=1]` |
| **Facial Animation & Dialogue Lip-Sync** | Auto-installs `arkit15` facial morphs + converts English/Spanish dialogue into smooth visemes, natural blinks & brow accents in 1 line | `lipsync <obj> <clip> "<text>" [t0=0 dur=2.0 amp=0.85 blink=1 brow=0.35]` |
| **X-Ray Rig & Segmentation QA** | Cryptomatte-style flat per-object ID mask + X-ray skeleton/joints/IK-targets/COM plumb-line overlay | `--aov id` / `--aov skeleton` (CLI `exec`/`render` & MCP `scene_render`) |
| **Procedural Game SFX & Numeric Audio QA** | 0-dep pure-Rust DSP synthesizer (oscillators, FM, Karplus-Strong, modal resonators, sweeps, reverb, WAV 16/24-bit, variations) + `<5 ms` JSON loudness/clipping/spectral QA + spectrogram PNG + frame-exact clip timeline sync | `meshforge sfx` / `meshforge sfx-audit` / `meshforge sfx-sync` / MCP `sfx_exec` & `sfx_audit` |

## Mandatory AI Workflow Order (Fastest + Lowest Tokens + Zero Drift)
1. **Self-Service Discovery (Zero Guessing)**:
   - Run `meshforge doctor [--json]` to verify capabilities/binary, and `meshforge spec core|geo|vfx|anim|ui|sfx|export`, `meshforge ui-spec`, or `meshforge sfx-spec` (or MCP `scene_spec` / `ui_spec` / `sfx_spec`) instead of guessing DSL flags.
   - Generate client MCP configs via `meshforge mcp-config --client generic|claude|cursor|vscode|antigravity --profile core|sfx|roblox|ui|all`.
2. **Author Modularly & Parametrically (Zero Monoliths, Zero Hardcodes)**:
   - Scaffold new workspaces with `meshforge init [dir] [--template scene|hud|vfx|sfx|game]`.
   - Split reusable materials, rigs, VFX stacks, and UI tokens into separate files imported via `include "file.mforge"` / `include? "optional.mforge"` (relative to the current file, cycle-guarded).
   - Declare overridable defaults with `param key = val` / `let?` (`.mforge`) and `token? $key val` (`.uidsl`), and render/export variants via CLI `--var key=val` (`-D`) or `meshforge batch jobs.json` (`"vars": {...}`).
   - Pipe generated DSL straight into MeshForge via `-i -` (stdin) when orchestrating from scripts.
3. **Dry-Run Validate First**:
   - Run `meshforge lint -i scene.mforge [--var k=v]` (or `meshforge lint "<dsl>"`) before heavy renders or exports.
4. **Verify Numerically First (`<2 ms`, 0 Vision Tokens)**:
   - Check watertightness & solid invariants: `meshforge query invariants all -i scene.mforge`
   - Check craftsmanship lint (floating parts, thin walls, intersections): `meshforge query craft -i scene.mforge`
   - Check contacts & floor sinking: `meshforge query contacts all -i scene.mforge`
   - Check clearance between parts/weapons: `meshforge query clearance hand sword -i scene.mforge`
   - Check surface hit point before placing props: `meshforge query ray 0,2,5 0,0,-1 -i scene.mforge`
   - Check live rig pose, `min_foot_y`, and `center_of_mass`: `meshforge query bones hero t=0.5 -i scene.mforge`
   - Audit rig symmetry/bindings & VFX brightness/clipping numerically: `meshforge query rig_audit -i scene.mforge` | `meshforge query vfx t=0.5 -i scene.mforge`
5. **Verify Visually with Targeted Diagnostics**:
   - Use `--aov skeleton` to inspect bone alignment, IK reach, and COM balance over clay.
   - Use `--aov id` to inspect clean part separation / masks.
   - Use `--qa-sheet` (6-panel), `meshforge filmstrip`, and `meshforge qa-diff render.png ref.png` for 1:1 reference matching.
   - For Game UIs (`ui-dsl`), ALWAYS use responsive auto-layout (`anchor`, `hstack`/`vstack`/`grid`, `token?`) and require `--audit --strict` (with optional `--safe roblox|mobile|tv|all --autofix`).

## Prioritized Parity Roadmap (Remaining Open Gaps)
When extending MeshForge further, prioritize in this order:
- **P1 — Optional GPU Compute/Raster Backend**: Add an opt-in GPU feature flag for ultra-high-SPP path tracing while keeping the default pure-Rust CPU binary `< 2 MB` with zero runtime dependencies.
- **P2 — Codebase Modularity Hygiene (`<= 500` lines/file)**: Core engine modules (`src/mcp/*`, `src/scene/eval*`, `src/render/prepare|sheets`, `src/ui_maker/roblox_layers`) are split into cohesive submodules; continue splitting remaining large legacy files (`tests.rs`, `main.rs`) as touched.
- **P3 — Pragmatic Blender Bridge Policy**: Keep `src/game_export/blender_bridge.rs` strictly for legacy `.blend`/`.fbx` ingestion or extreme GPU Cycles hero renders; NEVER rely on manual Blender steps for anything repeatable in game production.
