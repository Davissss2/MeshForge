---
name: meshforge-architecture
description: >-
  Complete codebase architecture map and modification runbooks for MeshForge (Rust 3D engine,
  SDF Surface Nets, Catmull-Rom lofting, BSP CSG, procedural PBR textures, caches, and WebGL2 UI).
  Use when adding primitives, modifiers, textures, scene commands, or refactoring Rust modules.
---

# MeshForge Architecture & Modification Guide

## Module Map (`src/` + `ui/`, all files `<= ~525` lines)

| Module / Path | Responsibility | Key Types / Entry Points |
| :--- | :--- | :--- |
| `src/math.rs` | Zero-dep 3D math (column-major OpenGL/glTF) | `Vec2`, `Vec3`, `Mat4` (`from_trs`, `normal_matrix`, `transform_normal_with`) |
| `src/mesh/` (`mod`, `io`, `csg`, `primitives`, `shapes`, `vfx_geo`, `modifiers`) | Procedural geometry, modifiers, BSP CSG, OBJ/GLB import | `Mesh`, `create_primitive`, `apply_modifiers`, `csg_boolean`, `subdivide_smooth_ex`, `Mesh::from_obj` |
| `src/sdf.rs` | Parallel SDF organic sculpting + Surface Nets (AABB pruning, flat cell index) | `SdfShape`, `SdfOp`, `parse_sdf_recipe`, `build_sdf_mesh` |
| `src/textures/` (`mod`, `noise`, `patterns`, `pixel_png`) | 18 tileable PBR textures + `px:` pixel-art + LUT CRC32 + streaming PNG + byte-budgeted LRU | `TextureRecipe`, `TextureMaps`, `generate_texture_maps`, `get_cached_texture_png`, `crc32`, `encode_png` |
| `src/scene/` (`mod`, `types`, `cmds_geo`, `cmds_scene`, `cmds_rig`, `eval`) | Scene graph, Micro-DSL parser/serializer, `MeshLruCache`, skin cache, `snapshot_for_read` | `SceneEngine`, `SceneState`, `SceneObject`, `MaterialDef`, `AI_COMPACT_SPEC` |
| `src/presets/` (`mod`, `classic`, `game`, `showcase`, `armory_a`, `armory_b`, `armory_c`) | 49 parametric 3D presets (including 18 pixel-art armory weapons `#33`..`#390`) | `list_presets`, `get_preset_dsl` |
| `src/rig.rs`, `src/anim.rs`, `src/particles.rs`, `src/lod.rs` | Skeletons/IK/LBS skinning, keyframe clips, particle emitters, budget decimation & ZIP | `RigDef`, `solve_two_bone_ik`, `decimate_to_budget`, `ZipBuilder` |
| `src/vfx/` (`mod`, `noise`, `eval`, `templates`) | Precompiled layered VFX compositor + parallel flipbook atlas | `VfxStack`, `evaluate_vfx_frame`, `render_vfx_flipbook_png` |
| `src/export/` (`mod`, `glb`, `glb_aux`, `viewport`) | Instanced `.glb`, zero-clone `.obj`/`.stl`, WebGL2 binary stream | `export_glb_ex`, `export_obj`, `export_stl`, `pack_viewport_binary` |
| `src/game_export/` (`mod`, `shaders`, `godot_unreal`, `roblox`) | Godot 4 / UE5 / Roblox packs, barycentric terrain bake, GDScript/HLSL VFX shaders | `export_game_zip`, `export_game_dir`, `generate_unreal_vfx_hlsl` |
| `src/render/` (`mod`, `env`, `shadow`, `raster`, `shade`, `post`) | Strip-binned Z+TriID GGX rasterizer, shared 4-view sheet & transparent alpha icon renderer | `render_png_ex`, `render_sheet_png`, `render_icon_rgba_alpha`, `render_icon_png_alpha` |
| `src/pathtrace/` (`mod`, `bvh`, `trace`, `denoise`) | 32B SAH BVH Monte Carlo Path Tracer + in-place albedo-demodulated À-Trous denoiser | `pathtrace_png_ex`, `Bvh`, `denoise_atrous_demod` |
| `src/ui_maker/` (`mod`, `types`, `templates`, `draw`) | Figma-style Game UI composer (6 themes, 6 templates, headers/tabs/footer/freeform layers) | `UiGridSpec`, `UiTheme`, `get_ui_template`, `render_ui_grid_png`, `export_ui_pack_zip` |
| `src/server.rs`, `src/server/ui_routes.rs` | Hardened HTTP/1.1 + dedicated SSE broadcaster + UI Maker & modular asset routes | `run_server`, `try_handle_ui_route` |
| `src/mcp.rs` | MCP stdio JSON-RPC 2.0 server (`handle_rpc_line`) + strict `--live` proxy | `run_mcp_stdio`, `handle_rpc_line` |
| `src/main.rs`, `src/tests.rs` | CLI dispatcher + 19 unit & integration tests | `main`, `export_by_ext` |
| `ui/index.html`, `ui/css/{base,panels,uimaker}.css`, `ui/js/*.js` | Embedded modular WebGL2 Studio + interactive Figma-style UI Maker | `math`, `shaders`, `viewport`, `render`, `interact`, `panels`, `events`, `uimaker_canvas`, `uimaker` |

## Caching & Concurrency Architecture
- **Mesh LRU cache** (`SceneEngine::mesh_cache`): `Arc<Mutex<MeshLruCache>>` (cap 256, evicts oldest 64) keyed by exact `(kind, params, mods)`.
- **Skinning cache** (`SceneEngine::skin_cache`): `Arc<Mutex<HashMap<u64, Arc<SkinWeights>>>>` shared across snapshots & exports.
- **Custom baked meshes** (`SceneEngine::custom_meshes`): Preserved across `clear` for reliable `undo`/`redo`, reclaimed by `gc_custom_meshes()`.
- **Texture, PNG & Icon caches**: Byte-budgeted LRU `TEX_CACHE` (192 MB / 32), `PNG_CACHE` (64 MB / 64) in `src/textures/mod.rs`, and `ICON_CACHE` (96 entries) in `src/ui_maker/mod.rs`.
- **Lock-free heavy HTTP routes** (`src/server.rs`): Heavy render/pathtrace/export/viewport handlers clone a lightweight `snapshot_for_read()` (sharing `Arc` caches) and drop the `RwLock` immediately. SSE fans out via a dedicated `mpsc` thread.

## Checklists for Common Changes

### Add a New 3D Primitive
1. Implement generator returning `Mesh` in `src/mesh.rs` (ensure outward CCW normals + valid UVs; separate flat cap vertices from bevel rings to prevent radial star-pinching).
2. Add match arm in `create_primitive()` (`src/mesh.rs`).
3. Add command keyword in `SceneEngine::exec_one()` (`src/scene.rs`) and update `AI_COMPACT_SPEC`.
4. Add `<option>` in `ui/index.html` (`#addPrimSelect`) and default command in `ui/app.js` if it needs special params.

### Add a New Non-Destructive Modifier
1. Add match arm in `apply_modifiers()` (`src/mesh.rs`). Always recompute normals (`compute_smooth_normals` or `make_flat`) after vertex deformation.
2. Document syntax in `AI_COMPACT_SPEC` (`src/scene.rs`).
3. Add quick-add button `data-mod="..."` in `ui/index.html` (`#tab-mod`).

### Add a New Procedural PBR Texture Pattern
1. Add pattern arm returning `(t, height, rough)` in `generate_texture_maps_uncached()` (`src/textures.rs`). Keep spatial frequencies <= `scale * 4` so 256px textures do not alias into static.
2. Add pattern name to `AI_COMPACT_SPEC` (`src/scene.rs`) and `<select id="texKind">` in `ui/index.html`.

### Important Implementation Details
- **Embedded Modular UI**: `ui/index.html`, `ui/css/*.css`, and `ui/js/*.js` are compiled into the binary via `include_str!` in `src/server.rs` and `src/server/ui_routes.rs`. Rebuilding `cargo build --release` is required after editing `ui/*`.
- **BSP CSG (`src/mesh/csg.rs`)**: Disjoint mesh AABBs short-circuit in O(N); overlapping AABBs run balanced BSP (`BspNode::build`) and crease-aware smoothing.
- **Binary viewport protocol (`/api/meshes.bin`)**: Keep `pack_viewport_binary()` (`src/export/viewport.rs`) and `uploadBinaryMeshes()` (`ui/js/viewport.js`) strictly synchronized.
