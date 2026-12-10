---
trigger: always_on
description: MeshForge project invariants, architecture map, build/test commands, and skill routing
---

# MeshForge Project Rules

## Core Invariants
- **Single standalone Rust binary**: Keep crate deps minimal (`serde`, `serde_json`, `flate2`). Target release binary `< 2 MB`, live server RAM `< 15 MB`, zero Node/Python/Blender/CDN runtime dependencies.
- **License**: Clean-room MIT only. Never copy GPLv3 code from `blender/blender`; implement standard graphics algorithms cleanly in Rust.
- **Token efficiency & Automation-First (Fix the Tool, Never Patch Manually)**: Every new DSL feature must stay compact (single-line shorthand, batchable with `;`), keep `AI_COMPACT_SPEC` under ~350 tokens, and return dense `summarize()` output. NEVER hand-write or patch target engine scripts (e.g., Roblox UI Luau) manually per task. Always author/verify inside MeshForge and import its **raw unmodified output**. If a Studio/engine test fails, looks off, or requires repetitive manual work, fix and automate MeshForge's own exporter/runtime/CLI/MCP once so every future run costs minimal tokens.
- **Zero compiler warnings**: Always verify `cargo build --release` exits 0 with 0 warnings and update root `meshforge.exe` (gitignored) when testing locally.
- **File modularity (`<= ~500` lines)**: Keep source files under ~500 lines (`src/<mod>/*.rs`, `ui/js/*.js`, `ui/css/*.css`). Split growing subsystems into clean submodules instead of creating monolithic files.

## Skill Routing (Load On-Demand)
- Editing Rust modules, adding primitives/modifiers/textures/caches -> read `.agents/skills/meshforge-architecture/SKILL.md`.
- Designing 3D presets, SDF organic sculpting, Catmull-Rom lofting, CSG, pixel-art weapons or materials -> read `.agents/skills/meshforge-dsl-modeling/SKILL.md`.
- Building Figma-style Game UIs, inventory grids, HUDs, 3D icon sheets, or 1:1 UI recreations -> read `.agents/skills/meshforge-ui-maker/SKILL.md`.
- Tuning GGX rasterizer, BVH path tracer, alpha icons, WebGL2 shaders, or running visual QA -> read `.agents/skills/meshforge-rendering-qa/SKILL.md`.
- Changing CLI flags, HTTP/SSE API, MCP JSON-RPC tools, or GLB/OBJ/STL/game exporters -> read `.agents/skills/meshforge-mcp-cli/SKILL.md`.

## Quick Commands
- Build release: `cargo build --release`
- Run unit/integration tests: `cargo test`
- Fast GGX render: `.\target\release\meshforge.exe exec "preset robot" -o test.png --res 720`
- Path-traced render: `.\target\release\meshforge.exe exec "preset tree" -o test.png --res 720 --pathtrace --samples 40`
- 4-view CSG sheet: `.\target\release\meshforge.exe exec "preset csg_vault" -o sheet.png --res 720 --sheet`
- Figma-style Game UI sheet + ZIP: `.\target\release\meshforge.exe ui-grid armory_18 -o armory.png --zip armory_pack.zip`
