---
name: meshforge-mcp-cli
description: >-
  Reference and testing runbook for MeshForge CLI flags, HTTP/SSE API endpoints,
  MCP stdio JSON-RPC 2.0 server (including bidirectional --live sync), and GLB/OBJ/STL exporters.
  Use when modifying CLI/MCP/HTTP interfaces or verifying end-to-end integration.
---

# MeshForge CLI, MCP & Exporters Guide (Headless-Only Policy)

> **STRICT PROHIBITION — NO WEB APP / NO PORTS / NO BROWSER**: AI agents MUST NEVER start `meshforge ui` / HTTP server, NEVER bind MeshForge onto any port, and NEVER open or use MeshForge in a web browser. All modeling, VFX authoring, visual QA, and exports MUST run purely via headless CLI (`exec`, `render`, `filmstrip`, `vfx`, `gif`, `export-game`) or `meshforge mcp` stdio.

## CLI Reference (`src/main.rs`)
- `meshforge exec "<dsl>" [-i in.mforge] [-o out.glb|obj|stl|png|mforge ...] [--res 512] [--aov wire|normal|depth|uv|clay|id|skeleton] [--sheet] [--qa-sheet] [--pathtrace] [--samples 32]`: Headless batch execution + multi-format export & diagnostic AOVs.
- `meshforge query <ray|clearance|contacts|bones|stats|lint> [args...] [-i in.mforge | --dsl "<dsl>"]`: Programmatic JSON spatial/collision/pose introspection (`<2 ms`, zero vision tokens).
- `meshforge lint "<dsl>" [-i in.mforge]`: Isolated dry-run DSL syntax & stats validator returning JSON without mutating scene state.
- `meshforge filmstrip [--dsl "<dsl>" | -i in.mforge | --preset name] [-o strip.png] [--cols 4] [--rows 2] [--cell 256] [--dual] [--ref img.png]`: Headless timestamped animation/VFX QA filmstrip contact sheet.
- `meshforge tex "<recipe>" [--res 1024] -o prefix`: Writes `<prefix>_albedo.png`, `<prefix>_normal.png`, `<prefix>_roughness.png`.
- `meshforge vfx <template|in.mforge> [-o flipbook.png] [--cols 4] [--rows 4] [--res 128] [--mask radial|linear|none] [--mode neutral_rgba|neutral_black|color_rgba] [--style default|anime_sakuga]`: Headless layered VFX flipbook atlas.
- `meshforge ui-grid [template|spec.json] [-o out.png] [--audit] [--gif anim.gif] [--assets "k=id,k2=decal:123" | --assets-json map.json] [--roblox import.luau|-] [--roblox-rbxmx out.rbxmx] [--roblox-plugin plugin.luau] [--theme roblox_sim|anime_emerald|...] [--zip pack.zip]`: Headless Figma-style Game UI composer, WCAG contrast/overlap auditor, animated GIF89a preview, compact zero-manual-Luau Roblox importer (`--roblox -` writes to stdout; `decal:<id>` auto-resolves inside Studio), and multi-engine ZIP pack.
- `meshforge ui-dsl "<dsl>" [-o out.png] [--audit] [--assets ...] [--roblox out.luau|-] [--roblox-rbxmx out.rbxmx]`: Compact UI Micro-DSL compiler with identical `--audit`, `--assets`, and Roblox export flags.
- `meshforge roblox-push <template|spec.json|file.png|file.glb> [--out import.luau] [--api-key KEY] [--creator-id ID] [--group]`: Direct Roblox Open Cloud Assets API v1 uploader (content-hash deduplicated in `.meshforge_roblox_cache.json`) injecting real `rbxassetid://` URLs into responsive animated `roblox_import.luau`.
- `meshforge roblox-anim [-i in.mforge | --preset roblox_r6 | --dsl "<dsl>"] [--anim dance|combo|slash|walk|run|jump|wave] [--clip name] [--target Noob] [--fps 30] [--loop 1] [-o anim_import.luau|-] [--rbxmx anim.rbxmx] [--filmstrip preview.png] [--gif preview.gif]`: 1-command Roblox Studio R6/R15/Custom animation exporter (auto `Motor6D` `C0.Rotation` retargeting, genuine `AnimSaves` `KeyframeSequence` + `KeyframeMarker`s + `MeshForgeAnimPlayer` runtime Script).
- `meshforge roblox-vfx [aura|fireball|slash|portal|lightning|heal | -i in.mforge] [--target Noob] [--texture rbxassetid://...|decal:123] [--scale 1.0] [--flipbook out.png] [-o vfx_import.luau|-]`: 1-command Roblox Studio multi-layer VFX exporter (`Grid4x4` Flipbook + `VelocityParallel` sparks + `GroundAuraRing` + orbiting `Beam`s + `PointLight` + Client controller).
- `meshforge roblox-model [--preset sword | -i in.mforge | --dsl "<dsl>"] [--name RunicSword] [--target Noob] [--attach "Right Arm"] [--scale 1.0] [--preview out.png] [-o model_import.luau|-]`: 1-command Roblox Studio 3D Model exporter (hybrid native Parts + `EditableMesh`/`CreateMeshPartAsync`, PBR material map, auto-weld & optional NPC hand equip).
- `meshforge roblox-plugin [-o docs/MeshForgeStudioBridge.lua]`: Generates the unified 4-in-1 Roblox Studio Bridge Plugin with custom 3D logo (`rbxassetid://102743370980034`), UI + Anim + VFX + 3D Models + Live Auto-Sync. (Note: MUST use `.lua` extension in `%LOCALAPPDATA%\Roblox\Plugins\` — Roblox Studio ignores `.luau` local plugin files!)
- `meshforge spritesheet [-i in.mforge | --preset hero_rig] [-o sheet.png] [--cols 4] [--rows 2] [--cell 192] [--opaque] [--turntable]`: Parallel animated clip spritesheet or 360 turntable PNG (alpha transparent by default).
- `meshforge gif [-i in.mforge | --preset hero_rig] [-o loop.gif] [--res 360] [--frames 20] [--fps 15] [--turntable]`: Pure-Rust GIF89a LZW animated loop or 360 turntable (0 deps).
- `meshforge export-game <godot|unreal|roblox> [-i in.mforge | --preset hero_rig] -o <pack.zip|dir>`: Complete engine asset bundle.
- `meshforge render [-i in.mforge] -o out.png [--res 512] [--sheet] [--pathtrace] [--samples 32]`: Headless render.
- `meshforge mcp [--live 127.0.0.1:3131]`: Stdio JSON-RPC 2.0 MCP server.
- `meshforge presets` / `meshforge spec`: List 49 presets or print ~340-token LLM spec.

## HTTP / SSE Server (`src/server.rs` + `src/server/ui_routes.rs`)
- Hardened against DoS/CSRF: loopback-only CORS, cross-origin POST `403`, `MAX_CONCURRENT_CONNS = 32` (`503`), header/body caps (`413`/`431`), socket timeouts, `restrict_fs_import = true`, dedicated SSE broadcaster thread.
- `GET /`, `/css/{base,panels,uimaker}.css`, `/js/*.js`: Embedded modular WebGL2 Studio + Figma UI Maker.
- `GET /api/events`: Server-Sent Events stream pushing `data: {"version": N}` after every `POST /api/exec`.
- `POST /api/exec`: Accepts raw Micro-DSL text OR JSON `{"dsl": "..."}`; returns `ExecReport` JSON.
- `GET /api/state` / `GET /api/summary` / `GET /api/presets`: Full state + DSL + compact summary + spec.
- `GET /api/meshes.bin`: Binary packed geometry buffers for WebGL2.
- `GET /api/tex?r=<recipe>&map=albedo|normal|roughness`: Cached procedural PNG map.
- `GET /api/render.png?res=512&h=384` | `/api/render-sheet.png?res=640` | `/api/pathtrace.png?res=512&h=384&samples=32`.
- `GET/POST /api/icon.png?preset=armory_263&res=224&yaw=0&pitch=0`: Cached transparent-alpha 3D icon PNG (supports `?dsl=...` or POST body DSL).
- `GET /api/anim/spritesheet.png?cols=4&rows=2&cell=192&alpha=1&turntable=0` | `GET /api/anim/loop.gif?res=360&frames=20&fps=15&turntable=0` | `GET /api/anim/roblox.luau?preset=roblox_r6&anim=dance&target=Noob` | `GET /api/vfx/roblox.luau?template=aura&target=Noob` | `GET /api/model/roblox.luau?preset=sword&target=Noob&attach=Right%20Arm` | `GET /api/roblox/plugin.luau` | `GET /api/roblox/version`.
- `POST /api/import?name=mesh.glb`: Direct Drag & Drop `.glb`/`.obj` import into live scene.
- `GET /api/audit`: Spatial scene audit JSON (floating objects, out-of-camera objects, Roblox 20k-tri budget + fix hints).
- `GET/POST /api/library` (`?name=...`): Local prefab/UI library in `./library/`.
- `GET /api/ui/templates` (`?name=...`) | `POST /api/ui/assets` (stores active `preset -> rbxassetid://|decal:<id>` map applied automatically by Roblox routes) | `GET/POST /api/ui/render.png` | `POST /api/ui/preview.gif` | `GET/POST /api/ui/roblox.luau` | `GET/POST /api/ui/roblox.rbxmx` | `GET /api/ui/roblox-plugin.luau` | `GET /api/ui/version` | `POST /api/ui/export.zip`: Figma-style Game UI Maker & Roblox Live Auto-Sync endpoints.
- `GET /api/export/glb|obj|stl|mforge|godot|unreal|roblox` & `POST /api/export/sync`: Direct downloads & folder sync.

## MCP Server (`src/mcp.rs`)
- Protocol: `2024-11-05` JSON-RPC 2.0 over line-delimited stdio (`handle_rpc_line` with `-32700` parse / `-32601` unknown method errors, cached `tools_list()`).
- Tools (20+): `scene_exec`, `scene_state`, `spatial_query` (`ray|clearance|contacts|bones|stats|lint`), `scene_texture`, `scene_preset`, `scene_export`, `scene_render` (supports `aov: id|skeleton|...`), `scene_vfx_flipbook`, `scene_export_game`, `scene_ui_grid`, `roblox_ui_export` (accepts `assets` JSON/CSV map + pushes `/api/ui/assets` to `--live`), `roblox_anim_export`, `roblox_vfx_export`, `roblox_model_export`, `roblox_upload_asset`, `scene_spritesheet`, `scene_gif`, `scene_audit`, `scene_diff`, `scene_spec`.
- **Zero-Token Live Studio Bridge (All 4 Asset Types in ONE Plugin)**:
  1. Run `meshforge ui --no-open` (port `3131`) and install ONE plugin: copy `docs/MeshForgeStudioBridge.lua` to `%LOCALAPPDATA%\Roblox\Plugins\MeshForgeStudioBridge.lua` (**MUST be `.lua`**, not `.luau`!) and enable `Game Settings -> Security -> Allow HTTP Requests`.
  2. **UI, Anim, VFX & 3D Models** all pull directly over `127.0.0.1:3131` with 1 click or Live Auto-Sync (`GET /api/roblox/version`) — or from AI via a single ~25-token line:
     `loadstring(game:GetService("HttpService"):GetAsync("http://127.0.0.1:3131/api/<ui|anim|vfx|model>/roblox.luau?..."))()`
  3. **Built-in Roblox Safeguards (already automated in Rust)**:
     - **UI**: `--assets` / `decal:<id>` auto-resolution, `Asset_*` tab icon swapping, WCAG `--audit`.
     - **Anim**: Automatic R6/R15/Custom `Motor6D.C0.Rotation` retargeting (`rc0:Inverse() * charCF * rc0`) + **8-corner Ground-Plane Foot-Clamp** (0.00 studs underground foot clipping) + genuine `AnimSaves` `KeyframeSequence` + `MeshForgeAnimPlayer`.
     - **VFX**: Radial-alpha `Grid4x4` flipbooks (zero square quad borders) + calibrated non-whiteout additive lighting + `VelocityParallel` sparks + orbiting `Beam`s + `PointLight`.
     - **3D Models**: Native Parts (`Block`/`Ball`/`Cylinder`/`Wedge`) + `AssetService:CreateEditableMesh()` / `CreateMeshPartAsync` (`DoubleSided=true`, `_G._MF_EDITABLE_MESHES` keepalive + `MeshForgeMeshHydrator` Client Script so geometry persists in Edit & Play mode).
- **Automation-First / Zero-Manual-Patch Rule**: Never hand-patch exported engine scripts (Roblox Luau, Godot, Unity, Unreal) per task. When testing reveals an export defect or manual bottleneck, fix and automate the Rust exporter/CLI/HTTP/MCP once so future runs take 1 command and minimal tokens.
- **Strict `--live` proxy**: When `--live <host:port>` is passed, returns explicit `isError: true` if Studio is unreachable (no silent local fallback split-brain).

## Exporters (`src/export.rs`)
- **`.glb` (glTF 2.0 binary)**: Uses true **mesh instancing** keyed by `(mesh_cache_key, mat_idx)` + node `matrix` transforms + cached embedded PNG albedo & normal textures. Validated header: `magic="glTF"`, `version=2`, `total_len == file.len()`.
- **`.obj`**: World-baked Wavefront OBJ with `v`, `vt`, `vn`, `f` and `usemtl`.
- **`.stl`**: Standard 80-byte header + triangle count + 50 bytes/triangle binary STL (3D-printing ready).
- **`.mforge`**: Reversible ultra-compact Micro-DSL script.

## Smoke-Test Verification Script (PowerShell)
```powershell
$exe = ".\target\release\meshforge.exe"
& $exe exec "preset csg_vault" -o test.glb -o test.obj -o test.stl -o test.png --res 512 --sheet
$req = '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' + "`n" + '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}'
$req | & $exe mcp
Remove-Item test.glb, test.obj, test.stl, test.png -ErrorAction SilentlyContinue
```
