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
| **External Mocap Interop** (CMU, Mixamo, Rokoko, Move.ai) | Clean-room ASCII `.bvh` parser + auto-retarget to any MeshForge rig (`humanoid`/`r6`/`r15`/`mixamo`/`quadruped`) or `new_rig=1` | `import_bvh <rig> <clip> <file.bvh> [scale=auto fps=30 simplify=0.6 new_rig=0]` |
| **Blender `bpy` / `BVHTree` Spatial Queries** | Exact Möller–Trumbore scene raycast, AABB/vertex clearance, floor & pairwise contacts, live bone world poses + COM, mesh stats | `meshforge query <ray\|clearance\|contacts\|bones\|stats\|lint> ...` / MCP `spatial_query` |
| **Zero-Shot DSL Error Risk** | Isolated dry-run validator returning structured JSON errors & tri counts without mutating live scene + Levenshtein hints | `meshforge lint "<dsl>" [-i scene.mforge]` / `meshforge spec <topic>` |
| **Dynamic Prop Grab/Drop (Space Switching)** | Keyframed parent switching (`world`, object, or `rig:bone`) with `keep=1` exact compensating offset (zero pop!) | `space_switch <obj> <t> <world\|objId\|rig:bone> [keep=1]` |
| **Corrective Shape Keys / Bone Drivers** | Live bone-rotation-driven morph weights (`rx\|ry\|rz` range mapped to `w0..w1`) evaluated per frame | `driver <obj> morph:<name> from <rig:bone> <rx\|ry\|rz> [min=0 max=90 w0=0 w1=1]` |
| **Facial Animation & Dialogue Lip-Sync** | Auto-installs `arkit15` facial morphs + converts English/Spanish dialogue into smooth visemes, natural blinks & brow accents in 1 line | `lipsync <obj> <clip> "<text>" [t0=0 dur=2.0 amp=0.85 blink=1 brow=0.35]` |
| **X-Ray Rig & Segmentation QA** | Cryptomatte-style flat per-object ID mask + X-ray skeleton/joints/IK-targets/COM plumb-line overlay | `--aov id` / `--aov skeleton` (CLI `exec`/`render` & MCP `scene_render`) |

## Mandatory AI Workflow Order (Fastest + Lowest Tokens + Zero Drift)
1. **Self-Service Discovery (Zero Guessing)**:
   - Run `meshforge doctor [--json]` to verify capabilities/binary, and `meshforge spec core|geo|vfx|anim|ui|export` or `meshforge ui-spec` (or MCP `scene_spec` / `ui_spec`) instead of guessing DSL flags.
   - Generate client MCP configs via `meshforge mcp-config --client generic|claude|cursor|vscode|antigravity --profile core|roblox|ui|all`.
2. **Author Modularly & Parametrically (Zero Monoliths, Zero Hardcodes)**:
   - Scaffold new workspaces with `meshforge init [dir] [--template scene|hud|vfx|game]`.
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
5. **Verify Visually with Targeted Diagnostics**:
   - Use `--aov skeleton` to inspect bone alignment, IK reach, and COM balance over clay.
   - Use `--aov id` to inspect clean part separation / masks.
   - Use `--qa-sheet` (6-panel), `meshforge filmstrip`, and `meshforge qa-diff render.png ref.png` for 1:1 reference matching.
   - For Game UIs (`ui-dsl`), ALWAYS use responsive auto-layout (`anchor`, `hstack`/`vstack`/`grid`, `token?`) and require `--audit --strict` (`ok: true, issue_count: 0`).

## Prioritized Parity Roadmap (Remaining Open Gaps)
When extending MeshForge toward full AI parity with Blender/Houdini/Cascadeur, prioritize in this order:
- **P1 — Full `.glb` Scene/Rig/Animation Import**: Extend `src/mesh/io.rs` to import glTF skins, skeletons, animation channels, and PBR textures (not only raw meshes) so AI can edit/retarget external rigged assets end-to-end.
- **P2 — Quad-Flow Remesh & Joint Edge-Loops**: Add clean-room quad-dominant remeshing / joint-aligned edge loops for SDF/CSG characters to eliminate joint pinching during extreme skinning deformations.
- **P3 — Multi-Body Rigid Physics & Voronoi Fracture**: Add XPBD rigid-body/ragdoll scene collision solver and procedural Voronoi shattering for physically grounded props, debris, and destruction VFX.
- **P4 — Compact Procedural Material Node Graph & Optional GPU Backend**: Support composable material masks (curvature/ambient-occlusion/triplanar blend layers) and an optional GPU compute/raster feature flag while keeping the default CPU binary `< 2 MB` with zero runtime dependencies.
- **P5 — Pragmatic Blender Bridge Policy**: Keep `src/game_export/blender_bridge.rs` strictly for legacy `.blend`/`.fbx` ingestion or extreme GPU Cycles hero renders; NEVER rely on manual Blender steps for anything repeatable in game production.
