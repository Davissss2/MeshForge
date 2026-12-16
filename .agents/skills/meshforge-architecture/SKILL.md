---
name: meshforge-architecture
description: >-
  [MESHFORGE · Rust Engine Codebase] Complete codebase architecture map and modification runbooks for MeshForge (Rust 3D engine,
  SDF Surface Nets, Catmull-Rom lofting, BSP CSG, procedural PBR textures, caches, and WebGL2 UI).
  Use when adding primitives, modifiers, textures, scene commands, or refactoring Rust modules.
---

# MeshForge Architecture & Modification Guide

## Module Map (`src/` + optional `ui/`, keep new/edited modules `<= ~500` lines)

| Module / Path | Responsibility | Key Types / Entry Points |
| :--- | :--- | :--- |
| `src/math.rs`, `src/pool.rs` | Zero-dep 3D math (column-major OpenGL/glTF) + low-priority OS-headroom thread pool (`--threads`) | `Vec2`, `Vec3`, `Mat4`, `parallel_for_chunks_mut`, `pool_threads` |
| `src/mesh/` (`mod`, `io`, `glb_import`, `arch_env`, `arch_roof_craft`, `arch_roof_ornaments`, `arch_craft_kit`, `arch_building`, `fracture`, `retopo`, `cloth_pbd`, `csg_f64`, `primitives`, `shapes`, `cad_prims`, `curved_prims`, `weapon_kit`, `character_kit`, `organic_sheets`, `organic_coat`, `vfx_geo`, `vfx_cinematic`, `modifiers`) | Procedural geometry, chamfered thin `rbox` & beveled `extrude2d` holes, parametric architectural tools (`roof detail=1`, `balustrade`, `bracket_set`, `lattice_panel`, `stairs_kit cheek=1`, `building`), `sweep` (incl. `rope`), `blade`/`wrap_handle`/`wing_kit`/`garment`/`sleeve`/`hakama`/`hand_l`/`hand_r`, modifiers (`repair`, `quad_smooth`, `retopo`), f64 CSG, Voronoi fracture, PBD cloth sim, organic sheets/coat, VFX 3.0, full `.glb` rig/anim import | `Mesh`, `create_primitive`, `build_craft_roof_parts`, `build_balustrade_parts`, `build_bracket_set_parts`, `build_lattice_panel_parts`, `build_stairs_mesh_ex`, `build_building_parts`, `apply_modifiers`, `csg_boolean_f64`, `import_glb_scene` |
| `src/sdf.rs` | Parallel SDF organic sculpting + Surface Nets (AABB pruning, flat cell index) | `SdfShape`, `SdfOp`, `parse_sdf_recipe`, `build_sdf_mesh` |
| `src/textures/` (`mod`, `graph`, `geo_mask`, `noise`, `patterns`, `nebula`, `pixel_png`, `img_tex`, `anime_face`) | Composable `tex=graph:` shader graphs (incl. mesh-geometry masks `mesh_curv`/`mesh_cav`/`mesh_ao`/`world_up`/`thickness`) + tileable PBR textures + `px:` pixel-art + LUT CRC32 + byte-budgeted LRU | `TextureRecipe`, `TextureMaps`, `generate_texture_maps`, `generate_texture_maps_for_mesh`, `get_cached_texture_png`, `crc32`, `encode_png` |
| `src/scene/` (`mod`, `types`, `include`, `dsl_macro`, `dsl_math`, `cmds_*`, `cmds_instancing`, `cmds_audit_pro`, `cmds_check`, `cmds_surface_ops`, `cmds_utils`, `cmds_physics`, `eval`, `eval_meshes`, `serialize`, `spec_docs`) | Scene graph, recursive `include`/`param`/`at_time`/macro preprocessor + full math evaluator (`acos`/`asin`/`atan`/`atan2`/`pi`/`tau`), Micro-DSL parser/serializer, `aim_at` + geometric instancing (`curve_array`/`shell_array`), `foot_plant`, scalar/delta keyframes (`pos.x|y|z`, `dpos`, `drot`, `+=`), proactive `query overlaps` (SAT OBB) / `grounded` / `framing` (`% cropped`) / `loft` & `lint --strict` | `SceneEngine`, `SceneState`, `InstanceTransform`, `resolve_includes`, `spatial_query_json`, `query_overlaps_json`, `query_grounded_json`, `query_framing_json`, `lint_dsl_json`, `AI_COMPACT_SPEC` |
| `src/presets/` (`mod`, `classic`, `game`, `showcase`, `food_icons`, `armory_a`, `armory_b`, `armory_c`) | Parametric 3D presets (incl. `roblox_r6`, `roblox_r15`, cartoon food icons, pixel-art armory weapons) | `list_presets`, `get_preset_dsl` |
| `src/rig/` (`mod`, `archetypes`, `ik`, `voxel_skin`), `src/anim/` (`mod`, `presets`, `ops`, `nla`, `physics`, `bvh`, `lipsync`), `src/particles.rs`, `src/lod.rs` | Skeletons/DQS/FABRIK/springs/voxel-heat skinning, SLERP/NLA/COM physics, native `.bvh` mocap import, ARKit15 lip-sync, particles (`floor_y`, `radial`), LOD & ZIP | `RigDef`, `solve_two_bone_ik_pole`, `parse_bvh`, `import_bvh_to_clip`, `generate_lipsync_keys`, `decimate_to_budget` |
| `src/vfx/` (`mod`, `noise`, `eval`, `templates`, `fluid`) | Precompiled layered VFX compositor, 2D Stable Fluids sim + parallel radial-alpha flipbook atlas | `VfxStack`, `evaluate_vfx_frame`, `render_vfx_flipbook_maps`, `render_fluid_flipbook_maps` |
| `src/sfx/` (`mod`, `dsp`, `wav`, `dsl`, `presets`, `audit`, `timeline`) | Pure-Rust 0-dep procedural SFX DSP synthesizer (oscillators, FM, Karplus-Strong, modal resonators, biquads, reverb, WAV 16/24-bit, numeric audio QA + spectrogram PNG, scene clip timeline sync) | `SfxSpec`, `render_sfx_spec`, `parse_sfx_dsl_with_base`, `audit_sfx_buffer`, `autofix_sfx_buffer`, `render_spectrogram_png`, `render_scene_sfx_timeline` |
| `src/export/` (`mod`, `glb`, `glb_aux`, `fbx`, `fbx_anim`, `viewport`) | Instanced hierarchical `.glb` + binary FBX 7.4 skinned/animated + `.obj`/`.stl`/`.vox`, WebGL2 binary stream | `export_glb_ex`, `export_fbx`, `export_obj`, `export_stl`, `pack_viewport_binary` |
| `src/game_export/` (`mod`, `shaders`, `godot_unreal`, `unity`, `roblox*`, `blender_bridge`) | Godot 4 / UE5 / Unity / Roblox packs (auto-bundling scene `audio/*.wav` + `sfx_manifest.json`) + 1-command Roblox Studio Luau compilers + legacy Blender bridge | `export_scene_roblox_anim_luau`, `export_scene_roblox_vfx_luau`, `export_scene_roblox_model_luau`, `build_unified_roblox_plugin_luau` |
| `src/render/` (`mod`, `prepare`, `sheets`, `env`, `sky_cosmos`, `water`, `shadow`, `raster`, `shade`, `post`, `post_cinematic`, `gif`, `diag_overlay`, `qa_diff`) | Strip-binned Z+TriID GGX rasterizer, Blender-grade HDR compositor post-FX, AOVs (`wire`/`normal`/`depth`/`uv`/`clay`/`id`/`skeleton`/`weights[:bone]`), 4-view/6-panel QA sheets, GIF89a & alpha icons | `render_png_ex`, `apply_cinematic_post_fx`, `render_aov_png_ex`, `render_qa_sheet_png`, `render_icon_rgba_alpha` |
| `src/pathtrace/` (`mod`, `bvh`, `trace`, `denoise`) | 32B SAH BVH Monte Carlo Path Tracer (with `post` cinematic FX, `dissolve`, `vol` smoke) + SVGF variance-guided 4-pass À-Trous denoiser & firefly clamp | `pathtrace_png_ex`, `Bvh`, `denoise_atrous_demod` |
| `src/ui_maker/` (`mod`, `types`, `templates`, `draw*`, `dsl`, `layout`, `audit`, `ttf`, `img_decode`, `jpeg_decode`, `webp_decode`, `prep_icons`, `roblox_*`, `engine_export`, `export_web`) | Game UI composer (themes, templates, UI Micro-DSL + Flexbox/Grid auto-layout, TTF fonts, PNG/JPEG/WebP decode, WCAG + safe-area autofix, Roblox/Godot/Unity/UE5 UMG exporters) | `UiGridSpec`, `audit_ui_spec`, `autofix_ui_spec`, `render_ui_grid_png`, `export_roblox_luau_with_assets` |
| `src/server.rs`, `src/server/ui_routes.rs` | Optional loopback HTTP/1.1 (`--features web-ui` only; never used in headless AI workflows) | `run_server`, `try_handle_ui_route` |
| `src/mcp/` (`mod`, `schemas`, `handlers_render`, `handlers_roblox`), `src/mcp_ui.rs`, `src/mcp_sfx.rs`, `src/mcp_roblox.rs` | MCP stdio JSON-RPC 2.0 server (`core\|sfx\|roblox\|ui\|all` profiles incl. `scene_check`, `scene_lint`, `scene_diff`, `scene_render(shots)`, `sfx_*`, `vars` overrides, `ui_audit` autofix) | `run_mcp_stdio`, `handle_rpc_line` |
| `src/cli_dx.rs`, `src/cli_qa.rs`, `src/cli_sfx.rs`, `src/main.rs`, `src/tests*.rs` | Open-source DX (`init`, `doctor`, `mcp-config`), fused 1-turn `qa-pack`, SFX CLI (`sfx`, `sfx-audit`, `sfx-sync`), headless CLI dispatcher & test suite | `main`, `run_init`, `run_doctor`, `build_scene_qa_pack`, `run_sfx_cli`, `export_by_ext` |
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
