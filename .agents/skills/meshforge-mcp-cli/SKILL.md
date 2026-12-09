---
name: meshforge-mcp-cli
description: >-
  Reference and testing runbook for MeshForge CLI flags, HTTP/SSE API endpoints,
  MCP stdio JSON-RPC 2.0 server (including bidirectional --live sync), and GLB/OBJ/STL exporters.
  Use when modifying CLI/MCP/HTTP interfaces or verifying end-to-end integration.
---

# MeshForge CLI, HTTP/SSE API, MCP & Exporters Guide

## CLI Reference (`src/main.rs`)
- `meshforge` / `meshforge ui [--port 3131] [--no-open] [-i scene.mforge]`: Launches embedded HTTP/SSE server and opens native borderless desktop window (`msedge --app=...` on Windows).
- `meshforge exec "<dsl>" [-i in.mforge] [-o out.glb|obj|stl|png|mforge ...] [--res 512] [--sheet] [--pathtrace] [--samples 32]`: Headless batch execution + multi-format export.
- `meshforge tex "<recipe>" -o prefix`: Writes `<prefix>_albedo.png`, `<prefix>_normal.png`, `<prefix>_roughness.png`.
- `meshforge render [-i in.mforge] -o out.png [--res 512] [--sheet] [--pathtrace] [--samples 32]`: Headless render.
- `meshforge mcp [--live 127.0.0.1:3131]`: Stdio JSON-RPC 2.0 MCP server.
- `meshforge presets` / `meshforge spec`: List presets or print ~290-token LLM spec.

## HTTP / SSE Server (`src/server.rs`)
- `GET /`, `/style.css`, `/app.js`: Embedded WebGL2 Studio UI.
- `GET /api/events`: Server-Sent Events stream pushing `data: {"version": N}` after every `POST /api/exec`.
- `POST /api/exec`: Accepts raw Micro-DSL text OR JSON `{"dsl": "..."}`; returns `ExecReport` JSON.
- `GET /api/state` / `GET /api/summary` / `GET /api/presets`: Full state + DSL + compact summary + spec.
- `GET /api/meshes.bin`: Binary packed geometry buffers for WebGL2.
- `GET /api/tex?r=<recipe>&map=albedo|normal|roughness`: Cached procedural PNG map.
- `GET /api/render.png?res=512` | `/api/render-sheet.png?res=640` | `/api/pathtrace.png?res=512&samples=32`.
- `GET /api/export/glb|obj|stl|mforge`: Direct file downloads.

## MCP Server (`src/mcp.rs`)
- Protocol: `2024-11-05` JSON-RPC 2.0 over line-delimited stdio (`initialize`, `tools/list`, `tools/call`, `ping`).
- 7 Tools: `scene_exec`, `scene_state`, `scene_texture`, `scene_preset`, `scene_export`, `scene_render` (`sheet`, `pathtrace`, `samples`), `scene_spec`.
- **Bidirectional `--live` proxy**: When `--live <host:port>` is passed, `call_tool()` proxies reads, writes, exports, and renders over raw `TcpStream` HTTP to the running Studio server so manual UI edits and AI edits share 100% single state.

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
