---
name: meshforge-mcp-cli
description: >-
  [MESHFORGE · Headless CLI/MCP/Exporters] Complete reference and runbook for MeshForge headless CLI flags,
  open-source DX commands (`init`, `doctor`, `mcp-config`, `--var`, `include`, `batch`), MCP stdio JSON-RPC 2.0 server,
  and GLB/FBX/OBJ/STL/Roblox/Godot/Unity/UE5 exporters.
---

# MeshForge Headless CLI, MCP & Exporters Guide
> Headless-Only & Automation-First policies live in `.agents/rules/meshforge-core.md`. Never start `meshforge ui` or bind port `3131`.

## Open-Source DX & Self-Discovery Commands (`src/cli_dx.rs`)
- `meshforge --version` (`-V` / `version`): Print binary version, target arch/OS, and enabled features.
- `meshforge doctor [--json]`: Verify binary path, features, CPU threads, preset count, `spec` topics, MCP readiness, and optional cloud env status.
- `meshforge mcp-config [--client generic|claude|cursor|vscode|antigravity] [--profile core|sfx|roblox|ui|all]`: Print ready-to-paste MCP client JSON using the auto-resolved local binary path (zero hardcoded paths).
- `meshforge init [dir] [--template scene|hud|vfx|sfx|game] [--force]`: Scaffold a clean modular zero-hardcode starter project (`materials.mforge` + `scene.mforge` with `include`/`param` + auto-layout `hud.uidsl` + optional `slash.sfx` + `meshforge.json` batch manifest + `.gitignore`).
- **Modular Includes & Parametric Overrides**:
  - Use `include "path.mforge"` / `include? "optional.mforge"` (and same in `.uidsl`) — resolved relative to the current file with cycle/depth guards.
  - Define overridable defaults with `param k = v` / `let?` (`.mforge`) or `token? $k v` (`.uidsl`), and override from CLI with `--var k=v` (`-D`) or in `batch` jobs via `"vars": { "k": "v" }`.
  - Pass `-i -` to `exec`, `render`, `lint`, `query`, or `ui-dsl` to read DSL cleanly from stdin.

## Core Headless CLI Reference (`src/main.rs`)
- Global flag `--threads N` (or `MESHFORGE_THREADS=N`): Override worker thread count (defaults to low-priority pool leaving OS CPU headroom).
- `meshforge exec "<dsl>" [-i in.mforge|-] [--var k=v] [-o out.glb|fbx|obj|stl|vox|png|mforge ...] [--res W|WxH] [--square] [--quality draft|high|ultra] [--aov wire|normal|depth|uv|clay|id|skeleton|weights[:bone]] [--sheet|--qa-sheet] [--pathtrace --samples 32] [--strict] [--critique]`: Headless batch execution + craftsmanship checks + multi-format export.
- `meshforge render [-i in.mforge|-|--dsl "<dsl>"] [--var k=v] -o out.png [--shots all|hero,back,closeup,skeleton --contact qa.png] [--time 0.5] [--res W|WxH] [--square] [--quality draft|high|ultra] [--sheet|--qa-sheet] [--aov mode] [--qa-json] [--pathtrace --samples 32]`: Fast GGX PBR, 1-build multi-shot contact sheet, or BVH path-traced render (both support animated `post`, `impact_frame`, `dissolve`, `vol` smoke, `--aov weights[:bone]`, and `--qa-json` framing/contrast/exposure JSON!).
- `meshforge check [-i in.mforge|- | --dsl "<dsl>"] [--var k=v] [--time 0.5] [--aspect 16:9] [--strict]`: Unified `<5 ms` numeric preflight JSON (DSL lint + craft + contacts + invariants + camera framing projection + rig + VFX audit in 1 call).
- `meshforge qa-pack [-i in.mforge|- | --dsl "<dsl>"] [--var k=v] [-o qa_dir] [--res 512] [--sheet] [--no-skeleton] [--time 0.5] [--strict]`: Fused 1-turn numeric (`craft`/`contacts`/`invariants`/`rig_audit`/`anim_audit`/multi-time `vfx`) + render framing QA JSON + optional `hero.png`/`sheet.png`/`skeleton.png`.
- `meshforge query <ray|clearance|contacts|bones|rig_audit|anim_audit|vfx|obj|stats|invariants|section|craft|framing|audit|lint> [args...] [-i in.mforge|- | --dsl "<dsl>"] [--var k=v]`: Programmatic JSON spatial/collision/pose/framing/rig/anim/multi-time-VFX introspection (`<2 ms`, zero vision tokens; e.g. `query vfx times=0.1,0.3,0.6,0.9`).
- `meshforge lint ["<dsl>"] [-i in.mforge|-] [--var k=v]`: Isolated dry-run DSL syntax & stats validator returning JSON without mutating scene state (also available via MCP `scene_lint`).
- `meshforge qa-diff <render.png> <ref.png> [--heatmap diff.png]`: Structured JSON comparison (SSIM, Delta-E, Silhouette IoU, whiteout %, palette Delta-E & fix hints; also MCP `scene_diff`).
- `meshforge batch <jobs.json>`: Run multi-job 3D, variant (`"vars"`), multi-output (`"out": [...]`), UI (`"ui_dsl"` file or inline), and game-export pipelines in 1 process.
- `meshforge filmstrip [-i in.mforge | --dsl "<dsl>" | --preset name] [-o strip.png] [--cols 4] [--rows 2] [--cell 320] [--aspect 16:9 | --cell-h 180] [--times t0,t1,...] [--dual] [--ref img.png]`: Headless timestamped animation/VFX QA filmstrip contact sheet.
- `meshforge spritesheet [-i in.mforge | --preset hero_rig] [-o sheet.png] [--cols 4] [--rows 2] [--cell 192] [--opaque] [--turntable]`: Parallel animated clip spritesheet or 360 turntable PNG (alpha transparent by default).
- `meshforge gif [-i in.mforge | --preset hero_rig] [-o loop.gif] [--res 480] [--aspect 16:9 | --h 270] [--frames 20] [--fps 15] [--turntable]`: Pure-Rust GIF89a LZW animated loop or 360 turntable (0 external deps).
- `meshforge video (-i in.mforge | --storyboard board.json) -o out.mp4|out.webm|out.avi|out.gif [--fps 24|30|60] [--res 1280x720] [--quality draft|high|ultra] [--pathtrace --samples 16] [--motion-blur 4] [--audio auto|track.wav|none] [--crf 18] [--keep-frames dir/]`: Native zero-dep MJPEG+PCM `.avi`/`.gif` or H.264/VP9/ProRes ffmpeg-pipe cinema video & multi-scene storyboards (also MCP `scene_video` and `batch` `"storyboard"`/`"video"` jobs).
- `meshforge tex "<recipe>" [--res 1024] -o prefix`: Writes `<prefix>_albedo.png`, `<prefix>_normal.png`, `<prefix>_roughness.png`.
- `meshforge vfx <template|in.mforge> [-o flipbook.png] [--stack id] [--cols 4] [--rows 4] [--res 128] [--mask radial|linear|none] [--mode neutral_rgba|neutral_black|color_rgba] [--style default|anime_sakuga]`: Headless layered VFX flipbook atlas.
- `meshforge vfx-fluid <fire|smoke|explosion|plasma> -o <prefix> [--res 64 --cols 4 --rows 4 --cell 128]`: 2D Stable Fluids flipbook maps (`_albedo/_normal/_motion.png`).
- `meshforge ui-dsl <"dsl" | file.uidsl | -> [-i in.json|file.uidsl|-] [--var k=v] [--safe roblox|mobile|tv|all] [--autofix] [--states-sheet states.png] [-o out.png|svg|html|gif|zip|luau|rbxmx] [--roblox out.luau|-] [--assets ...] [--format fmt] [--audit] [--strict]`: Auto-layout UI Micro-DSL compiler with WCAG + platform safe-area autofix, 2x2 Normal/Hover/Pressed/Mobile `--states-sheet`, & Roblox Scale-only audit.
- `meshforge ui-grid [template|spec.json] [-o out.png] [--audit] [--gif anim.gif] [--assets "k=id,k2=decal:123"] [--roblox import.luau|-] [--roblox-rbxmx out.rbxmx] [--theme ...] [--zip pack.zip]`: Optional Layer-2 3D-icon UI sheet composer.
- `meshforge export-game <godot|unreal|unity|roblox> [-i in.mforge|in.mf | --preset hero_rig] -o <pack.zip|dir>`: Complete multi-engine asset bundle.
- `meshforge roblox-push|roblox-anim|roblox-vfx|roblox-model [options...]`: Direct headless Roblox Open Cloud uploader & raw `.luau`/`.rbxmx` exporters.
- `meshforge roblox-plugin [-o MeshForgeStudioBridge.lua|-] [--logo rbxassetid://...] [--url http://127.0.0.1:3131]`: Optional plugin generator for human Roblox Studio users (zero hardcoded personal asset IDs; AI agents must still stay strictly headless and export raw `.luau`/`.rbxmx` files instead of starting `meshforge ui`).
- `meshforge sfx <"dsl"|file.sfx|preset|-> [--var k=v] [-o out.wav] [--variations N] [--bit 16|24] [--autofix] [--audit] [--strict] [--spectrogram spec.png] [--presets]`: Pure-Rust 0-dep procedural SFX synthesizer (oscillators, FM, Karplus-Strong, modal resonators, biquad sweeps, Schroeder reverb, deterministic variations).
- `meshforge sfx-audit <file.wav | --dsl "..." | -i file.sfx> [--autofix -o fixed.wav] [--spectrogram spec.png] [--strict]`: Numeric Audio QA (<5 ms: peak/RMS dBFS, clipping, DC offset, lead/tail silence, spectral centroid & sub/low/mid/high band energy).
- `meshforge sfx-sync -i scene.mforge [-o out_dir] [--clip name] [--sr 48000] [--spectrogram mix.png]`: Renders all scene clip `play_sfx`/`sfx:*` events (honoring `sfx_def` & `hitstop`) into individual `.wav` files + stereo `timeline_mix.wav` + `sfx_manifest.json`.
- `meshforge mcp [--profile core|sfx|roblox|ui|all]`: Standard MCP JSON-RPC 2.0 stdio server (use `--profile core` or `sfx` to minimize agent schema tokens; includes `sfx_spec`, `sfx_exec`, `sfx_audit`, `sfx_sync`).
- `meshforge spec [core|geo|vfx|anim|ui|sfx|export]` | `meshforge ui-spec` | `meshforge sfx-spec` | `meshforge presets`: Compact on-demand LLM references.

## MCP Server (`src/mcp/mod.rs` & `src/mcp/schemas.rs`)
- Protocol: `2024-11-05` JSON-RPC 2.0 over line-delimited stdio (`handle_rpc_line` with `-32700` parse / `-32601` unknown method errors, cached `tools_list()`). All stateful tools accept optional `scene_id` / `ui_id` for isolated parallel `/swarm` workflows.
- Prefer `--profile core` (or `sfx` / `roblox` / `ui`) when registering MeshForge in an MCP client so only relevant tool schemas enter context (`core` omits redundant legacy audit tools in favor of unified `spatial_query` + `scene_check` + `scene_qa_pack`). Key tools: `scene_check`, `scene_qa_pack`, `scene_lint`, `scene_exec` & `ui_exec` (`"vars"` overrides), `scene_render(shots="all")`, `scene_video`, `spatial_query`, `scene_diff`, `pbr_from_albedo`, `roblox_scene_export`, `ui_audit` (`safe_area` + `autofix: true`), `sfx_spec`/`sfx_exec`/`sfx_audit`/`sfx_sync`, and MCP Apps `meshforge_preview` (inline chat visual gallery + interactive 3D WebGL2 orbit for `.mforge`/`.obj`/`.glb`/`.fbx`/`.vox`/`.uidsl`/`.png`) + `meshforge_studio` (side-pane/global full 3D Studio).
- **Mandatory Visual Delivery (Never Raw Text Links Alone)**: When delivering 3D models to the user in Antigravity, NEVER return only raw `.mforge`/`.obj`/`.fbx` file links (Antigravity opens them as text). ALWAYS call `meshforge_preview(title="...", items=[{path, name, badge, subtitle}, ...])` so the user gets an interactive inline visual gallery + 3D Orbit directly in chat (and optionally a Markdown showcase artifact with embedded PNGs).
- **Headless Roblox Delivery (No Port 3131 Required)**:
  1. Export raw unmodified `.luau`, `.rbxmx`, Binary FBX 7.4, `.glb`, or `4x4` flipbooks directly to disk via headless CLI or MCP (`roblox_ui_export`, `roblox_anim_export`, `roblox_vfx_export`, `roblox_model_export`, `roblox_skill_export`, `roblox_upload_asset`).
  2. Sync into Roblox Studio via **file-based import / Polaris / Open Cloud / Roblox Studio MCP** — never spawn `meshforge ui` or bind HTTP ports.
  3. **Built-in Roblox Safeguards (automated in Rust)**:
     - **UI**: Auto-layout (`UIListLayout`/`UIGridLayout`), Scale-only (`Offset=0`), `--assets` / `decal:<id>` resolution, WCAG `--audit --strict`.
     - **Anim**: R6/R15/Custom `Motor6D.C0.Rotation` retargeting + 8-corner Ground-Plane Foot-Clamp + native `KeyframeSequence`.
     - **VFX**: Radial-alpha `Grid4x4` flipbooks + non-whiteout additive lighting + `VelocityParallel` sparks + `Beam`s.
     - **3D Models**: Binary FBX 7.4 (`-Z` front) + native Parts / `EditableMesh` + PBR `SurfaceAppearance`.
- **Automation-First / Zero-Manual-Patch Rule**: Never hand-patch exported engine scripts (Roblox Luau, Godot, Unity, Unreal) per task. When testing reveals an export defect or manual bottleneck, fix and automate the Rust exporter/CLI/MCP once so future runs take 1 command and minimal tokens.

## Exporters (`src/export/`)
- **`.glb` (glTF 2.0 binary)**: True mesh instancing keyed by `(mesh_cache_key, mat_idx)` + node transforms + embedded PNG PBR textures + skins/animations/morphs.
- **`.fbx` (Binary FBX 7.4)**: Autodesk-validated skinned/animated `-Z` front export with zero Blender dependency.
- **`.obj` / `.stl` / `.vox`**: World-baked Wavefront OBJ, 3D-printing binary STL, MagicaVoxel `.vox`.
- **`.mforge`**: Reversible ultra-compact Micro-DSL script.

## Mandatory Local Binary Deploy Sync (After Every Rust Build)
Never leave the live MCP server or PATH running a stale binary after compiling `target/release/meshforge.exe`:
```powershell
Stop-Process -Name meshforge -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300
$src = ".\target\release\meshforge.exe"
$pluginBin = Join-Path $env:USERPROFILE ".gemini\config\plugins\meshforge\bin\meshforge.exe"
Copy-Item -Force $src ".\meshforge.exe"
if (Test-Path (Split-Path $pluginBin)) { Copy-Item -Force $src $pluginBin }
Get-FileHash $src, ".\meshforge.exe", $pluginBin -Algorithm SHA256
```

## Smoke-Test Verification Script (PowerShell)
```powershell
$exe = ".\target\release\meshforge.exe"
& $exe --version
& $exe doctor --json
& $exe mcp-config --client generic --profile core
& $exe init mf_smoke_tmp
& $exe batch mf_smoke_tmp\meshforge.json
& $exe ui-dsl -i examples\responsive_hud.uidsl --var accent=#f43f5e -o mf_smoke_tmp\hud.png --audit --strict
& $exe sfx slash -o mf_smoke_tmp\slash.wav --variations 2 --autofix --audit --strict --spectrogram mf_smoke_tmp\slash.png
& $exe sfx-audit mf_smoke_tmp\slash_01.wav --strict
$req = '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' + "`n" + '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}'
$req | & $exe mcp --profile core
Remove-Item -Recurse -Force mf_smoke_tmp -ErrorAction SilentlyContinue
```
