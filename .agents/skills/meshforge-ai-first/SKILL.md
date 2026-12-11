---
name: meshforge-ai-first
description: >-
  AI-First 3D Engine Vision, Blender/Houdini/Cascadeur Parity Roadmap, and Numeric-Before-Vision
  Playbook for MeshForge. Use when designing new engine capabilities for AI agents, deciding
  between pure MeshForge vs Blender Bridge, or verifying 3D scenes/animations numerically before rendering.
---

# MeshForge AI-First Vision & Parity Playbook

## Core Idea (Why MeshForge Exists for AI, Not Humans)
Blender, Maya, Houdini, and Cascadeur were built around human viewports, mouse gizmos, and heavy GUI ecosystems. MeshForge is designed from the ground up as a **single-binary, zero-dep, headless-first 3D/Animation/VFX/UI engine operated natively by AI agents**:
1. **Token-Minimal Semantics over Raw Code**: Express AAA models, rigs, animations, lip-sync, VFX, and Game UIs in 1-line compact Micro-DSL commands (95–99% fewer tokens than `bpy` scripts or raw `.obj`).
2. **Numeric Truth Before Vision Tokens**: Verify raycasts, part clearance, floor/object collisions, bone world positions, Center-of-Mass, and DSL syntax in `<2 ms` via JSON (`meshforge query`, `meshforge lint`, MCP `spatial_query`) BEFORE spending expensive multimodal vision renders.
3. **Automation-First ("Fix the Tool, Never Patch Manually")**: Whenever an AI hits a bottleneck that Blender/Houdini/Cascadeur solves better, build the reusable clean-room Rust primitive/constraint/diagnostic once inside MeshForge so every future AI run inherits it in 1 line.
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

## Mandatory AI Workflow Order (Fastest + Lowest Tokens)
1. **Discover Syntax On-Demand**: Run `meshforge spec core|geo|vfx|anim|ui|export` (or MCP `scene_spec`) instead of guessing DSL flags.
2. **Dry-Run Validate**: Run `meshforge lint "<dsl>"` before heavy renders or exports when authoring large scripts.
3. **Verify Numerically First (`<2 ms`)**:
   - Check contacts & floor sinking: `meshforge query contacts all -i scene.mforge`
   - Check clearance between parts/weapons: `meshforge query clearance hand sword -i scene.mforge`
   - Check surface hit point before placing props: `meshforge query ray 0,2,5 0,0,-1 -i scene.mforge`
   - Check live rig pose, `min_foot_y`, and `center_of_mass`: `meshforge query bones hero t=0.5 -i scene.mforge`
4. **Verify Visually with Targeted Diagnostics**:
   - Use `--aov skeleton` to inspect bone alignment, IK reach, and COM balance over clay.
   - Use `--aov id` to inspect clean part separation / masks.
   - Use `--qa-sheet` (6-panel) and `meshforge qa-diff render.png ref.png` for 1:1 reference matching.

## Prioritized Parity Roadmap (Remaining Open Gaps)
When extending MeshForge toward full AI parity with Blender/Houdini/Cascadeur, prioritize in this order:
- **P1 — Full `.glb` Scene/Rig/Animation Import**: Extend `src/mesh/io.rs` to import glTF skins, skeletons, animation channels, and PBR textures (not only raw meshes) so AI can edit/retarget external rigged assets end-to-end.
- **P2 — Quad-Flow Remesh & Joint Edge-Loops**: Add clean-room quad-dominant remeshing / joint-aligned edge loops for SDF/CSG characters to eliminate joint pinching during extreme skinning deformations.
- **P3 — Multi-Body Rigid Physics & Voronoi Fracture**: Add XPBD rigid-body/ragdoll scene collision solver and procedural Voronoi shattering for physically grounded props, debris, and destruction VFX.
- **P4 — Compact Procedural Material Node Graph & Optional GPU Backend**: Support composable material masks (curvature/ambient-occlusion/triplanar blend layers) and an optional GPU compute/raster feature flag while keeping the default CPU binary `< 2 MB` with zero runtime dependencies.
- **P5 — Pragmatic Blender Bridge Policy**: Keep `src/game_export/blender_bridge.rs` strictly for legacy `.blend`/`.fbx` ingestion or extreme GPU Cycles hero renders; NEVER rely on manual Blender steps for anything repeatable in game production.
