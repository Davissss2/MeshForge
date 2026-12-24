---
name: meshforge-architecture
description: >-
  [MESHFORGE · Rust Engine Codebase] Complete codebase architecture map and modification runbooks for MeshForge (Rust 3D engine,
  SDF Surface Nets, Catmull-Rom lofting, BSP CSG, procedural PBR textures, caches, and WebGL2 UI).
  Use when adding primitives, modifiers, textures, scene commands, or refactoring Rust modules.
---

# MeshForge Architecture & Modification Guide

## Workspace Crate & Module Map (`crates/` + root `src/`, keep new/edited modules `<= ~500` lines)
> **Fast-Compile Architecture**: MeshForge is split into 5 acyclic Cargo workspace crates (`meshforge-presets` -> `meshforge-engine` -> `meshforge-game-export` -> `meshforge-ui` -> root `meshforge` bin/facade) so incremental edits compile only the touched crate and clean builds parallelize across cores. Load `.agents/skills/meshforge-fast-compile/SKILL.md` before changing `Cargo.toml` or adding cross-crate dependencies!

| Crate / Path | Responsibility | Key Types / Entry Points |
| :--- | :--- | :--- |
| `crates/meshforge-presets/src/` (`lib`, `classic`, `game`, `showcase`, `food_icons`, `armory_*`) | Zero-dep parametric 3D presets (incl. `roblox_r6`, `roblox_r15`, cartoon food icons, armory weapons) | `list_presets`, `get_preset_dsl` |
| `crates/meshforge-engine/src/math.rs`, `pool.rs` | Zero-dep 3D math (column-major OpenGL/glTF) + low-priority OS-headroom thread pool (`--threads`) | `Vec2`, `Vec3`, `Mat4`, `parallel_for_chunks_mut`, `pool_threads` |
| `crates/meshforge-engine/src/mesh/` (`mod`, `outline_hull`, `normals_fix`, `io`, `glb_import`, `fbx_import`, `arch_*`, `fracture`, `retopo`, `cloth_pbd`, `csg_f64`, `primitives`, `shapes`, `cad_prims`, `curved_prims`, `weapon_kit`, `character_kit`, `organic_*`, `vfx_*`, `modifiers`) | Procedural geometry, inverted-hull cel-outlines (`outline_hull`), chamfered `rbox`/beveled `extrude2d`, parametric architecture, `sweep`, modifiers, f64 CSG, fracture, PBD cloth, `.glb`/`.fbx` import | `Mesh`, `create_primitive`, `build_inverted_outline_hull`, `apply_modifiers`, `csg_boolean_f64`, `import_glb_scene`, `import_fbx_scene` |
| `crates/meshforge-engine/src/sdf.rs` | Parallel SDF organic sculpting + Surface Nets (AABB pruning, flat cell index) | `SdfShape`, `SdfOp`, `parse_sdf_recipe`, `build_sdf_mesh` |
| `crates/meshforge-engine/src/textures/` (`mod`, `img_decode`, `jpeg_decode`, `webp_decode`, `graph`, `geo_mask`, `noise`, `patterns`, `nebula`, `pixel_png`, `img_tex`, `anime_face`) | Pure-Rust PNG/JPEG/WebP decoders + composable `tex=graph:` shader graphs + tileable PBR textures + `px:` pixel-art + LUT CRC32 + byte-budgeted LRU | `TextureRecipe`, `TextureMaps`, `decode_image_rgba`, `generate_texture_maps_for_mesh`, `crc32`, `encode_png` |
| `crates/meshforge-engine/src/scene/` (`mod`, `types`, `include`, `dsl_macro`, `dsl_math`, `cmds_*`, `cmds_outline`, `eval`, `serialize`, `spec_docs`) | Scene graph, recursive `include`/`param`/`at_time`/macro preprocessor + math evaluator, Micro-DSL parser/serializer, `outline_hull`, proactive spatial queries (`overlaps`, `grounded`, `framing`, `stats`, `lint`) | `SceneEngine`, `SceneState`, `spatial_query_json`, `lint_dsl_json`, `AI_COMPACT_SPEC`, `UI_COMPACT_SPEC` |
| `crates/meshforge-engine/src/rig/`, `anim/`, `particles.rs`, `lod.rs`, `vfx/`, `sfx/`, `export/`, `render/`, `pathtrace/`, `video/`, `roblox_cloud.rs`, `roblox_assets.rs` | Skeletons/DQS/IK/voxel-heat skinning, BVH/lip-sync, VFX/Fluids, zero-dep SFX DSP, `.glb`/binary FBX 7.4/`.obj`/`.stl`, GGX rasterizer + SAH BVH Path Tracer + SVGF denoiser, AVI/GIF/ffmpeg video, Roblox Open Cloud & `AssetIds.luau` merger | `RigDef`, `VfxStack`, `SfxSpec`, `export_glb_ex`, `export_fbx_binary`, `render_png_ex`, `pathtrace_png_ex`, `merge_and_write_asset_ids_luau` |
| `crates/meshforge-game-export/src/` (`lib`, `shaders`, `godot_unreal`, `unity`, `roblox*`, `blender_bridge`) | Godot 4 / UE5 / Unity / Roblox packs + 1-command Roblox Studio Luau/RBXMX compilers | `export_scene_roblox_anim_luau`, `export_scene_roblox_vfx_luau`, `export_scene_roblox_model_luau`, `build_unified_roblox_plugin_luau` |
| `crates/meshforge-ui/src/` (`lib`, `types`, `templates`, `draw*`, `dsl`, `layout`, `audit`, `ttf`, `prep_icons`, `roblox_*`, `engine_export`, `export_web`) | Game UI Maker (themes, UI Micro-DSL + Flexbox/Grid auto-layout, TTF fonts, WCAG + safe-area autofix, Roblox/Godot/Unity/UE5 UMG exporters) | `UiGridSpec`, `audit_ui_spec`, `autofix_ui_spec`, `render_ui_grid_png`, `export_roblox_luau_with_assets` |
| `src/lib.rs`, `src/main.rs`, `src/cli_dx.rs`, `src/cli_qa.rs`, `src/cli_setup.rs`, `src/cli_sfx.rs`, `src/cli_update.rs`, `src/mcp/`, `src/mcp_*.rs`, `src/server*`, `src/tests*.rs` | Thin facade lib + CLI dispatcher, zero-dep self-updater & 12h background auto-updater (`cli_update`), MCP stdio JSON-RPC 2.0 server, optional `--features web-ui`, integration test suites | `main`, `run_update_cli`, `maybe_trigger_auto_update`, `run_doctor`, `run_mcp_stdio`, `handle_rpc_line` |
| `ui/index.html`, `ui/css/*.css`, `ui/js/*.js` | Optional embedded WebGL2 Studio (compiled ONLY with `--features web-ui`; never used by headless AI workflows) | `math`, `shaders`, `viewport`, `render`, `interact` |

## Caching & Concurrency Architecture
- **Mesh LRU cache** (`SceneEngine::mesh_cache`): `Arc<Mutex<MeshLruCache>>` (cap 256, evicts oldest 64) keyed by exact `(kind, params, mods)`.
- **Skinning cache** (`SceneEngine::skin_cache`): `Arc<Mutex<HashMap<u64, Arc<SkinWeights>>>>` shared across snapshots & exports.
- **Custom baked meshes** (`SceneEngine::custom_meshes`): Preserved across `clear` for reliable `undo`/`redo`, reclaimed by `gc_custom_meshes()`.
- **Texture, PNG & Icon caches**: Byte-budgeted LRU `TEX_CACHE` (192 MB / 32), `PNG_CACHE` (64 MB / 64) in `src/textures/mod.rs`, and `ICON_CACHE` (96 entries) in `src/ui_maker/mod.rs`.
- **Lock-free heavy HTTP routes** (`src/server.rs`): Heavy render/pathtrace/export/viewport handlers clone a lightweight `snapshot_for_read()` (sharing `Arc` caches) and drop the `RwLock` immediately. SSE fans out via a dedicated `mpsc` thread.

## Checklists for Common Changes

> **Mandatory Universal Tool-First & Generality Gate (NEVER Hardcode Pieces)**: Before adding or modifying ANY Rust code, enforce the **Universal Tool-First Mandate** (`.agents/rules/meshforge-core.md`): MeshForge exists to provide universal, composable Layer-1 tools so an AI can build *anything* purely from DSL/MCP. NEVER hardcode asset-specific pieces, props, or single-theme looks in Rust. When hitting a modeling/rendering bottleneck, **improve the general parametric tool** (so it works across 50+ styles) and compose the specific asset in modular DSL!

### Add a New 3D Primitive
1. Implement generator returning `Mesh` in `src/mesh/primitives.rs` or `src/mesh/shapes.rs` (ensure outward CCW normals + valid UVs; separate flat cap vertices from bevel rings to prevent radial star-pinching).
2. Add match arm in `create_primitive()` (`src/mesh/mod.rs`).
3. Add command keyword in `SceneEngine::exec_one()` (`src/scene/mod.rs`) and document syntax in `src/scene/spec_docs.rs` (`compact_spec_topic` & `AI_COMPACT_SPEC`).

### Add a New Non-Destructive Modifier / Surface Coat
1. First check if expressible via unified parametric `coat:` (`src/mesh/organic_coat.rs`). If a new generic deformation is genuinely needed, extend the universal primitive instead of creating a themed `*_coat`.
2. Add match arm in `apply_modifiers()` (`src/mesh/modifiers.rs`). Always recompute normals (`compute_smooth_normals` or `make_flat`) after vertex deformation.
3. Document syntax in `src/scene/spec_docs.rs`.

### Add a New Procedural PBR Texture / Material
1. First compose it in DSL via **`tex=graph:<layer1>|<layer2>|...`** (`src/textures/graph.rs`) or smart layers (`base+overlay@mask:lo..hi`) — zero Rust edits required!
2. Only add a new Rust generator in `src/textures/graph.rs` or `src/textures/patterns.rs` if a reusable mathematical basis is missing. Keep spatial frequencies <= `scale * 4` so 256px textures do not alias into static.
3. Document any new generator/preset in `src/scene/spec_docs.rs`.

### Add a New Sky / Environment Look
1. First compose it in DSL via parametric `env [base] zenith=#.. horizon=#.. ground=#.. sun=dx,dy,dz sun_c=#.. sun_i=.. sun_size=.. stars=.. nebula=.. neb_c1=#.. neb_c2=#.. clouds=.. cloud_h=.. cloud_rim=#.. moon=.. moon_dir=.. key_c=#.. rim_c=#.. void=1` (`src/render/env.rs` + `src/render/sky_cosmos.rs` + `src/pathtrace/mod.rs`).
2. Never hardcode a new theme-specific sky file in Rust; extend the universal parametric sky channels if a real atmospheric/optical layer is missing.

### Mandatory Post-Build Local Binary Sync (NEVER Leave Stale MCP Binary)
After EVERY `cargo build --release` (before finishing or testing via MCP):
1. Stop any running `meshforge` process so file locks release (`Stop-Process -Name meshforge -Force -ErrorAction SilentlyContinue`).
2. Copy `target/release/meshforge.exe` to **BOTH**:
   - Workspace root `.\meshforge.exe`
   - Installed plugin/MCP path `$env:USERPROFILE\.gemini\config\plugins\meshforge\bin\meshforge.exe` (Unix: `$HOME/.gemini/config/plugins/meshforge/bin/meshforge`)
3. Verify identical SHA256 hashes across `target/release/meshforge.exe`, `.\meshforge.exe`, and plugin `bin/meshforge.exe` (and reconnect MCP if a client held the old process).

### Important Implementation Details
- **BSP CSG (`src/mesh/csg_f64.rs` / `src/mesh/csg.rs`)**: Disjoint mesh AABBs short-circuit in O(N); overlapping AABBs run localized f64 BSP and crease-aware smoothing.
- **Optional Web UI (`--features web-ui`)**: Never used in headless AI workflows; only touch `ui/*` or `src/server.rs` if explicitly tasked with human WebGL2 UI work.
