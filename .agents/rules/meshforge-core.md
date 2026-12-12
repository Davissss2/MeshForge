---
trigger: always_on
description: MeshForge project invariants, architecture map, build/test commands, and skill routing
---

# MeshForge Project Rules

## Core Invariants
- **Single standalone Rust binary**: Keep crate deps minimal (`serde`, `serde_json`, `flate2`). Target release binary `< 2 MB`, live server RAM `< 15 MB`, zero Node/Python/Blender/CDN runtime dependencies.
- **License**: Clean-room MIT only. Never copy GPLv3 code from `blender/blender`; implement standard graphics algorithms cleanly in Rust.
- **Token efficiency & Automation-First (Fix the Tool, Never Patch Manually)**: Every new DSL feature must stay compact (single-line shorthand, batchable with `;`), keep `AI_COMPACT_SPEC` compact, and return dense `summarize()` output. NEVER hand-write or patch target engine scripts (e.g., Roblox UI Luau) manually per task. Always author/verify inside MeshForge and import its **raw unmodified output**. If a Studio/engine test fails, looks off, or requires repetitive manual work, fix and automate MeshForge's own exporter/runtime/CLI/MCP once so every future run costs minimal tokens.
- **STRICT HEADLESS-ONLY POLICY (NO WEB APP / NO PORTS / NO BROWSER)**: NEVER launch `meshforge ui` / HTTP server, NEVER bind MeshForge to any port, and NEVER open or operate MeshForge through a web browser. Always execute exclusively via headless CLI (`meshforge exec`, `meshforge render`, `meshforge filmstrip`, `meshforge vfx`, `meshforge mcp` stdio).
- **1:1 Reference Image -> AAA Recreation Mandate (Never Stop Early)**: Whenever the user provides a reference image to recreate in MeshForge: (1) audit engine/geometry/VFX/shading bottlenecks first, (2) build reusable, low-token AAA Rust tools/primitives inside MeshForge to eliminate those bottlenecks permanently, (3) render headless PNGs matching the reference aspect ratio and run side-by-side visual QA against the original photo, and (4) **iterate relentlessly until the output matches the original reference image at AAA professional fidelity — NEVER stop on a rough or partial approximation.**
- **Zero compiler warnings**: Always verify `cargo build --release` exits 0 with 0 warnings and update root `meshforge.exe` (gitignored) when testing locally.
- **File modularity (`<= ~500` lines)**: Keep source files under ~500 lines (`src/<mod>/*.rs`, `ui/js/*.js`, `ui/css/*.css`). Split growing subsystems into clean submodules instead of creating monolithic files.
- **Zero Personal Data & Secrets in Git (Strict Commit Policy)**: NEVER commit personal information (real names, personal email addresses, local user-home paths), `.env` / `.env.*` files, API keys, tokens, Roblox cookies, private keys, or `.meshforge_roblox_cache.json`. Always verify `git config user.email` uses the GitHub `@users.noreply.github.com` address and audit staged diffs before committing (also enforced by `privacy-guard` in `.github/workflows/ci.yml`).

## Skill Routing (Load On-Demand)
- AI-First architecture, numeric spatial QA (`query`/`lint`), Blender/Houdini parity roadmap, BVH/lipsync/space-switch/drivers -> read `.agents/skills/meshforge-ai-first/SKILL.md`.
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
