# MeshForge Studio — Antigravity 2.0 MCP App Plugin

Zero-port, zero-browser native Antigravity sidebar & side-pane integration powered directly by `meshforge mcp` over stdio JSON-RPC 2.0 (SEP-1865 MCP Apps).

## Features
- **Live Interactive WebGL2 3D Viewport** (orbit, pan, zoom, grid, wireframe, automatic real-time sync as the AI runs `scene_exec` / `scene_load`).
- **Live CPU PBR & Diagnostic AOV Viewer** (`beauty`, `winding` inside-out check, `normal`, `wire`, `clay`, `skeleton`, `id`).
- **1-Click Production Tools**: `Recalculate Outside (Shift+N)`, `Numeric QA Check`, workspace `.mforge` loader, animation timeline scrubber, and `GLB` / `FBX` / `Roblox Pack` export.
- **Real-Time AI Activity Stream**: displays every MCP tool call, duration, status, and scene version bump alongside the chat.

## Install into Antigravity (Manual)
1. Build release binary: `cargo build --release`
2. Copy `plugins/meshforge/` to `~/.gemini/config/plugins/meshforge/`.
3. Copy `target/release/meshforge.exe` (Windows) or `target/release/meshforge` (macOS/Linux) into `~/.gemini/config/plugins/meshforge/bin/meshforge.exe` (or update `mcp_config.json` command path).
4. Antigravity automatically discovers **MeshForge Studio** in the left sidebar (`global`) and side pane `+` menu (`aux_pane`) without restarting.
