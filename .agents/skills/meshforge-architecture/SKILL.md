---
name: meshforge-architecture
description: >-
  Complete codebase architecture map and modification runbooks for MeshForge (Rust 3D engine,
  SDF Surface Nets, Catmull-Rom lofting, BSP CSG, procedural PBR textures, caches, and WebGL2 UI).
  Use when adding primitives, modifiers, textures, scene commands, or refactoring Rust modules.
---

# MeshForge Architecture & Modification Guide

## Module Map (`src/` + `ui/`)

| File | Responsibility | Key Types / Entry Points |
| :--- | :--- | :--- |
| `src/math.rs` | Zero-dep 3D math (column-major OpenGL/glTF) | `Vec2`, `Vec3`, `Mat4` (`from_trs`, `look_at`, `perspective`, `transform_normal`) |
| `src/mesh.rs` | Procedural geometry, modifiers, BSP CSG, OBJ import | `Mesh`, `create_primitive`, `apply_modifiers`, `csg_boolean`, `make_loft`, `Mesh::from_obj` |
| `src/sdf.rs` | Implicit SDF organic sculpting + Surface Nets | `SdfShape`, `SdfOp`, `parse_sdf_recipe`, `build_sdf_mesh` |
| `src/textures.rs` | 18 tileable PBR procedural textures + Sobel normals + PNG + LRU cache | `TextureRecipe`, `TextureMaps`, `generate_texture_maps`, `get_cached_texture_png`, `encode_png` |
| `src/scene.rs` | Scene graph, Micro-DSL parser/serializer, mesh cache, AI layout ops | `SceneEngine`, `SceneState`, `SceneObject`, `MaterialDef`, `AI_COMPACT_SPEC` |
| `src/presets.rs` | 16 parametric showcase presets in Micro-DSL | `list_presets`, `get_preset_dsl` |
| `src/export.rs` | Instanced `.glb`, `.obj`, binary `.stl`, viewport binary stream | `export_glb`, `export_obj`, `export_stl`, `pack_viewport_binary` |
| `src/render.rs` | Fast multithreaded GGX+IBL+SSAO+Bloom+2x SSAA rasterizer + 4-view sheet | `render_png`, `render_sheet_png` |
| `src/pathtrace.rs` | Pure-Rust BVH Monte Carlo Path Tracer + À-Trous denoiser | `pathtrace_png`, `Bvh`, `denoise_atrous` |
| `src/server.rs` | Threaded HTTP/1.1 + SSE live-sync server + embedded UI (`include_str!`) | `run_server`, `handle_client` |
| `src/mcp.rs` | Standard MCP stdio JSON-RPC 2.0 server + bidirectional `--live` HTTP proxy | `run_mcp_stdio`, `tools_list`, `call_tool` |
| `src/main.rs` | CLI dispatcher (`ui`, `exec`, `tex`, `render`, `mcp`, `presets`, `spec`) | `main`, `export_by_ext` |
| `ui/index.html`, `ui/style.css`, `ui/app.js` | Embedded zero-dep Blender-style WebGL2 Studio (embedded at compile time) | GGX/ACES shader, 3D ray-AABB picking, `G`/`R`/`S` modal transforms, SSE |

## Caching & Concurrency Architecture
- **Mesh cache** (`SceneEngine::mesh_cache`): `Mutex<HashMap<u64, Arc<Mesh>>>` keyed by hash of `(kind, params, mods)`. Moving/rotating/cloning/recoloring objects hits cache in O(1).
- **Custom baked meshes** (`SceneEngine::custom_meshes`): Stores results of `bool` CSG, `join`, and `import` (referenced via `kind = "custom"`, `params = [key]`).
- **Texture & PNG caches** (`src/textures.rs`): Global `OnceLock<Mutex<HashMap<...>>>` (`TEX_CACHE` max 48, `PNG_CACHE` max 96) keyed by normalized recipe string.
- **Server concurrency** (`src/server.rs`): `Arc<RwLock<SceneEngine>>` allows concurrent reads (`/api/state`, `/api/meshes.bin`, `/api/render.png`, `/api/export/*`) without blocking on renders/exports.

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
- **Embedded UI**: `ui/index.html`, `ui/style.css`, and `ui/app.js` are compiled into the binary via `include_str!("../ui/...")` in `src/server.rs`. Rebuilding `cargo build --release` is required after editing `ui/*`.
- **BSP CSG (`src/mesh.rs`)**: `BspNode::build` samples up to 8 candidate planes to keep trees balanced up to depth 220; `polys_to_mesh` smooths normals across creases < 36 deg and preserves sharp > 36 deg corners. Prefer clean `box`/`cyl` inputs for CSG rather than ultra-dense high-segment rounded boxes.
- **Binary viewport protocol (`/api/meshes.bin`)**: Header `[u32 version, u32 meshCount]`, then per mesh `[u32 idLen, utf8, u32 matLen, utf8, pad4, 16*f32 worldMat, u32 vCount, u32 iCount, f32*3 pos, f32*3 norm, f32*2 uv, u32 idx]`. Keep `pack_viewport_binary()` (`src/export.rs`) and `uploadBinaryMeshes()` (`ui/app.js`) strictly synchronized.
