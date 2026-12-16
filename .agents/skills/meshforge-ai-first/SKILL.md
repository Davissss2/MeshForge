---
name: meshforge-ai-first
description: >-
  [MESHFORGE · Zero-Blender Rust Engine] AI-First 3D Engine Vision, Blender/Houdini/Cascadeur Parity Roadmap, and Numeric-Before-Vision
  Playbook for MeshForge. Use when designing new engine capabilities for AI agents, deciding
  between pure MeshForge vs Blender Bridge, or verifying 3D scenes/animations numerically before rendering.
---

# MeshForge AI-First Vision & Parity Playbook
> Global invariants (Headless-Only, 2-Layer Generality Rule, Zero-Laziness >=9/10 Gate) live in `.agents/rules/meshforge-core.md`.

## Core Idea (Why MeshForge Exists for AI, Not Humans)
MeshForge is a single-binary, zero-dep, headless-first 3D/Animation/VFX/UI/SFX engine & MCP built for AI agents:
0. **Universal Tool-First Mandate (NEVER Hardcode Pieces)**: MeshForge gives AI agents clean, reusable, parametric tools so an AI can build *anything it imagines* purely in DSL — NEVER hardcode specific props, asset pieces, or one-off looks in Rust. When you hit ANY visual or geometric limitation, **improve or add the universal Layer-1 tool** (passing the 50-style Generality Test) and then use that tool from DSL/MCP.
1. **Token-Minimal Semantics**: 1-line Micro-DSL commands + `at_time <t0> { ... }` + anatomical `kf` axes (`bend:`/`twist:`/`raise:`/`spread:`) cut token count ~95–99% vs `bpy` scripts.
2. **1-Call Numeric Truth Before Vision (`<5 ms`)**: Run `meshforge check -i scene.mforge` (or MCP `scene_check`) to verify DSL lint, craft, contacts, watertightness, camera framing projection, rig audit, and VFX audit in ONE `<5 ms` JSON call before rendering.
3. **1-Build Multi-Shot QA**: Define `cam_def` / `cam focus <pat>` shots and run `meshforge render -i scene.mforge --shots all --contact qa.png` to inspect hero, back, close-up, top, and skeleton in ONE build and ONE image.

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
| **Blender `bpy` / `BVHTree` Spatial Queries** | Exact Möller–Trumbore scene raycast, AABB/vertex clearance, 15-axis SAT OBB `overlaps`, `grounded` floating/sunk audit, per-object `framing` `% cropped`, live bone world poses + COM, rig & VFX audits | `meshforge query <ray\|clearance\|contacts\|overlaps\|grounded\|framing\|bones\|rig_audit\|vfx\|stats\|lint> ...` / MCP `spatial_query` |
| **Zero-Shot DSL Error Risk** | Isolated dry-run validator (`--strict` mode audits OBB overlaps, floating meshes, frustum cropping, loft jumps/inverted normals, `<2`-point curves & macro arg mismatches) + Levenshtein hints | `meshforge lint "<dsl>" [-i scene.mforge] [--strict]` / MCP `scene_lint` / `meshforge spec <topic>` |
| **Dynamic Prop Grab/Drop (Space Switching)** | Keyframed parent switching (`world`, object, or `rig:bone`) with `keep=1` exact compensating offset (zero pop!) | `space_switch <obj> <t> <world\|objId\|rig:bone> [keep=1]` |
| **Corrective Shape Keys / Bone Drivers** | Live bone-rotation-driven morph weights (`rx\|ry\|rz` range mapped to `w0..w1`) evaluated per frame | `driver <obj> morph:<name> from <rig:bone> <rx\|ry\|rz> [min=0 max=90 w0=0 w1=1]` |
| **Facial Animation & Dialogue Lip-Sync** | Auto-installs `arkit15` facial morphs + converts English/Spanish dialogue into smooth visemes, natural blinks & brow accents in 1 line | `lipsync <obj> <clip> "<text>" [t0=0 dur=2.0 amp=0.85 blink=1 brow=0.35]` |
| **X-Ray Rig & Segmentation QA** | Cryptomatte-style flat per-object ID mask + X-ray skeleton/joints/IK-targets/COM plumb-line overlay | `--aov id` / `--aov skeleton` (CLI `exec`/`render` & MCP `scene_render`) |
| **Procedural Game SFX & Numeric Audio QA** | 0-dep pure-Rust DSP synthesizer (oscillators, FM, Karplus-Strong, modal resonators, sweeps, reverb, WAV 16/24-bit, variations) + `<5 ms` JSON loudness/clipping/spectral QA + spectrogram PNG + frame-exact clip timeline sync | `meshforge sfx` / `meshforge sfx-audit` / `meshforge sfx-sync` / MCP `sfx_exec` & `sfx_audit` |

## Fast AI Workflow Order (Lowest Tokens + Zero Drift)
1. **Self-Service Discovery**: `meshforge doctor [--json]` and `meshforge spec core|geo|vfx|anim|ui|sfx|export` (or MCP `scene_spec`).
2. **Author Modularly**: `meshforge init [dir]`, split with `include`/`param`, wrap reusable timed VFX/anim blocks in `at_time <t0> { ... }`, and pass variants via `--var k=v` or `meshforge batch`.
3. **1-Call Numeric Preflight (`<5 ms`, 0 Vision Tokens)**:
   - Run `meshforge check -i scene.mforge [--var k=v] [--strict]` (or MCP `scene_check`) — combines `lint`, `craft`, `contacts`, `invariants`, `framing` (frustum clipping/fill check), `rig_audit`, and `vfx`.
   - Use targeted `meshforge query ray|clearance|bones|framing|section` only when probing specific coordinates/poses.
4. **1-Build Visual QA**:
   - Use `cam_def` / `cam focus <pat> view=closeup|back|top` + `meshforge render -i scene.mforge --shots all --contact qa.png` (or `--qa-sheet`, `filmstrip`, `qa-diff`).
   - For UIs (`ui-dsl`), require auto-layout + `--safe roblox|mobile|tv|all --autofix --audit --strict`.

## Image-to-3D Reference Recreation & Autonomous Engine-Upgrade Workflow
Whenever the user supplies a reference image (character, creature, prop, building, vehicle, VFX, or scene) to recreate in MeshForge, execute this exact 5-phase autonomous loop — **never hack around engine limits and never hardcode asset pieces in Rust**:

### Phase 1 — Reference Dissection & Bottleneck Audit (Before Authoring)
1. **Deconstruct the Reference Visually & Numerically**:
   - Measure silhouette aspect (`H:W`), framing margins, backdrop (`#FFFFFF` pure white vs dark studio vs sky), primary/secondary/tertiary forms, surface markings/seams, material roughness/palette, lighting direction, and implied 360° side/back anatomy.
   - Check available primitives via `meshforge spec core|geo|mat|light` (never guess flags).
2. **Spot Missing Layer-1 Capabilities Early**:
   - Ask: *"What universal capability is missing or awkward in MeshForge that would force ugly hacks (floating geometry, Z-fighting overlays, raw box soup, broken UVs, grey white-backdrop, or inside-out normals)?"*
   - Examples of universal Layer-1 upgrades already born from this loop: parametric `roof`/`balustrade`/`bracket_set`/`lattice_panel`/`stairs_kit`, `tex=graph:rosette`, `normals <pat> outside|inside|flip`, and 3D world-space surface painting (`grad3d`/`ell3d`/`stroke3d` with `fill=below|above` + normal gates).

### Phase 2 — Universal Layer-1 Engine Upgrade & Root-Cause Bug Fix Loop
1. **Mandatory 50-Style Generality Test (Before ANY Rust Edit)**:
   - Verify the new/upgraded Rust capability can build medieval, sci-fi, Japanese, classical, stylized character, and modern assets purely via DSL parameters — zero asset names, themes, or hardcoded parts in Rust.
2. **Fix Engine Bugs at the Root (Never Work Around in DSL)**:
   - If a render exposes a systemic engine/exporter bug (e.g., V-flipped UV baking in `geo_mask.rs`, wrong GLB UV orientation, `env white` losing pure `#FFFFFF`, or mirrored negative-scale normals), fix it directly in Rust (`<= ~500` lines/file), update `src/scene/spec_docs.rs`, and add a **real regression unit test** asserting exact rendered/baked pixel or geometry truth (not just non-empty output).
3. **Zero-Warning Lean Build Gate**:
   - Iterate fast with `cargo check` and targeted `cargo test <test_name> -- --test-threads=2 --quiet`.
   - Once ready, run `$env:RUSTFLAGS="-D warnings"; cargo build --release; cargo test -- --test-threads=2 --quiet` (same `RUSTFLAGS` avoids Cargo cache invalidation), then **ALWAYS** stop running `meshforge.exe` processes, sync `target/release/meshforge.exe` to **BOTH** root `.\meshforge.exe` AND `$env:USERPROFILE\.gemini\config\plugins\meshforge\bin\meshforge.exe`, and verify matching SHA256 hashes before iterating in DSL/MCP.

### Phase 3 — Modular Parametric DSL Authoring (`projects/<name>/`)
1. **Zero Monoliths**: Split into `projects/<name>/materials.mforge` + `projects/<name>/scene.mforge` (`include "materials.mforge"`).
2. **Genuine 4-Angle Turnaround Parameterization**:
   - Always declare `param shot = hero` + `cam_def hero|three_quarter|side|back` + `cam use $shot` so CLI `--var shot=hero|three_quarter|side|back` renders **4 true distinct angles** (`hero` at exact reference aspect/resolution + `640x640` `3/4`, `90° side`, `180° back`) — never assume `--sheet` includes `back` or let a hardcoded `cam` override turnaround renders!
3. **Clean Unified Geometry + 3D Surface Painting**:
   - Prefer unified `sdf` + `retopo:target=...,loops=0,crease=...,smooth=...` + `uv <id> lscm` + `smooth`/`wnormals` + `tex=graph:` (`grad3d`/`ell3d`/`stroke3d`) over detached shrinkwrapped stickers or protruding sub-meshes.

### Phase 4 — Numeric Gate + Adversarial 360° Visual Critic Loop (`>= 9.0/10`)
1. **Numeric Preflight (`<5 ms`)**: Pass `meshforge lint -i scene.mforge` (`0` errors, `0` warnings) and `meshforge qa-diff hero.png ref.png` (`border_clip_sides: []`, `size_ratio ~ 0.95..1.02`, strong `silhouette_iou` and low `palette_delta_e`).
2. **Persistent Adversarial Critic Subagent**:
   - Spawn ONE read-only `research` Visual QA Critic subagent and **reuse it across V1..Vn via `send_message`** (keeps main context lean and gives the critic full memory of prior defects).
   - Feed Reference + ALL 4 genuine views (`hero`, `three_quarter`, `side`, `back`) every pass; require explicit subscores (`Backdrop`, `Proportions/Silhouette`, `Face/Paint/Detail`, `Hero Focal Feature`, `Limbs/Secondary Craft`, `Lighting/Palette`, `360-Back/Side`) and strict **REJECT** for anything `< 9.0/10` or with ANY major/minor defect.
3. **Relentless Iteration (Upgrade Rust Again If Blocked)**:
   - Fix EVERY reported defect (major and minor) cleanly in DSL — or loop back to Phase 2 whenever a new universal engine bottleneck appears — until the critic explicitly signs off **`PASS (>= 9.0/10 — ZERO REMAINING DEFECTS)`**.

### Phase 5 — Final Export & Visual Proof Artifact
1. Export raw unmodified `.glb` (`meshforge exec -i projects/<name>/scene.mforge -o projects/<name>/<name>.glb`) and verify `cargo test -- --test-threads=2 --quiet` if Rust changed.
2. Copy final `hero`, `3/4`, `side`, `back` PNGs into the conversation artifact dir and create a user-facing `<name>_qa.md` artifact with side-by-side carousel (Final Hero vs Reference + 360° turnaround) plus a summary of universal Layer-1 engine upgrades added.

## Prioritized Parity Roadmap (Remaining Open Gaps & Follow-Ups)
When extending MeshForge further, prioritize in this order:
- **P0 — Short Follow-Ups on Recent Scene/Export Additions**:
  - Bake scalar/relative tracks (`pos.x|y|z`, `rot.x|y|z`, `s.x|y|z`, `dpos`, `drot`) into combined glTF `translation`/`rotation`/`scale` channels in `src/export/glb_aux.rs` (currently evaluated live in scene/render/pathtrace & baked rigs; direct non-rig GLB track loop still filters `pos|rot|scale`).
  - Add DSL roundtrip serialization in `src/scene/serialize.rs` for `instance_arrays` (`curve_array` / `shell_array`) and sync `src/scene/spec_docs.rs` (`AI_COMPACT_SPEC`) with `aim_at`, `curve_array`, `shell_array`, `blade`, `wrap_handle`, `wing_kit`, `garment`/`sleeve`/`hakama`, `hand_l`/`hand_r`, `foot_plant`, `query overlaps`, `query grounded`, and `lint --strict`.
  - Optional `EXT_mesh_gpu_instancing` glTF extension toggle for ultra-large instance arrays (`> 1000` instances; currently exports standard universally-supported glTF 2.0 shared-mesh child nodes with 1 geometry buffer).
- **P1 — Optional GPU Compute/Raster Backend**: Add an opt-in GPU feature flag for ultra-high-SPP path tracing while keeping the default pure-Rust CPU binary `< 2 MB` with zero runtime dependencies.
- **P2 — Codebase Modularity Hygiene (`<= 500` lines/file)**: Core engine modules (`src/mcp/*`, `src/scene/eval*`, `src/render/prepare|sheets`, `src/ui_maker/roblox_layers`) are split into cohesive submodules; continue splitting remaining large legacy files (`tests.rs`, `main.rs`) as touched.
- **P3 — Pragmatic Blender Bridge Policy**: Keep `src/game_export/blender_bridge.rs` strictly for legacy `.blend`/`.fbx` ingestion or extreme GPU Cycles hero renders; NEVER rely on manual Blender steps for anything repeatable in game production.
