---
trigger: always_on
description: MeshForge project invariants, architecture map, build/test commands, and skill routing
---

# MeshForge Project Rules

## Core Invariants
- **Single standalone Rust binary**: Keep crate deps minimal (`serde`, `serde_json`, `flate2`). Target release binary `< 2 MB`, live server RAM `< 15 MB`, zero Node/Python/Blender/CDN runtime dependencies.
- **License**: Clean-room MIT only. Never copy GPLv3 code from `blender/blender`; implement standard graphics algorithms cleanly in Rust.
- **Token efficiency**: Every new DSL feature must stay compact (single-line shorthand, batchable with `;`), keep `AI_COMPACT_SPEC` under ~350 tokens, and return dense `summarize()` output.
- **Zero compiler warnings**: Always verify `cargo build --release` exits 0 with 0 warnings and update root `meshforge.exe` (gitignored) when testing locally.

## Skill Routing (Load On-Demand)
- Editing Rust modules, adding primitives/modifiers/textures/caches -> read `.agents/skills/meshforge-architecture/SKILL.md`.
- Designing 3D presets, SDF organic sculpting, Catmull-Rom lofting, CSG or materials -> read `.agents/skills/meshforge-dsl-modeling/SKILL.md`.
- Tuning GGX rasterizer, BVH path tracer, WebGL2 shaders, or running visual QA -> read `.agents/skills/meshforge-rendering-qa/SKILL.md`.
- Changing CLI flags, HTTP/SSE API, MCP JSON-RPC tools, or GLB/OBJ/STL exporters -> read `.agents/skills/meshforge-mcp-cli/SKILL.md`.

## Quick Commands
- Build release: `cargo build --release`
- Fast GGX render: `.\target\release\meshforge.exe exec "preset robot" -o test.png --res 720`
- Path-traced render: `.\target\release\meshforge.exe exec "preset tree" -o test.png --res 720 --pathtrace --samples 40`
- 4-view CSG sheet: `.\target\release\meshforge.exe exec "preset csg_vault" -o sheet.png --res 720 --sheet`
