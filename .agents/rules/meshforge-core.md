---
trigger: always_on
description: MeshForge project invariants, architecture map, build/test commands, and skill routing
---

# MeshForge Project Rules

## Product North Star
- **Zero-Blender-Dependency, Better-Than-Blender AI-Native Engine**: MeshForge exists so *anyone* (and any AI agent) can create AAA 3D models, materials, lighting, rigs, animations, VFX, and Game UIs **without depending on Blender at all**, achieving cleaner, faster, higher-craft results than manual Blender workflows through compact composable primitives + numeric QA + deterministic rendering.

## Core Invariants
- **Single standalone Rust binary**: Keep crate deps minimal (`serde`, `serde_json`, `flate2`). Zero Node/Python/Blender/Figma/ffmpeg/CDN runtime dependencies. Anyone in the world must be able to run MeshForge comfortably out of the box (prebuilt GitHub Release binaries or `cargo build --release`).
- **License**: Clean-room MIT only. Never copy GPLv3 code from `blender/blender`; implement standard graphics algorithms cleanly in Rust.
- **Token efficiency & Automation-First (Fix the Tool, Never Patch Manually)**: Every new DSL feature must stay compact (single-line shorthand, batchable with `;`), keep `AI_COMPACT_SPEC` compact, and return dense `summarize()` output. NEVER hand-write or patch target engine scripts (e.g., Roblox UI Luau, Godot `.tscn`, Unity `.uxml`) manually per task. Always author/verify inside MeshForge and import its **raw unmodified output** via MeshForge's own universal importer (`roblox_ui_import` / `meshforge roblox-ui-import`). **HARD RULE FOR ROBLOX UI TESTS**: When the user asks to create a UI in MeshForge and test/import it in Roblox Studio, it is NEVER to write a hardcoded Luau script to build or upload that specific UI in Studio — it is ALWAYS to test and improve MeshForge's universal tools (`roblox_ui_import`, `.rbxmx` exporter, `shapes.rs`, Zero-HTTP Studio plugin) so every future AI using MCP/CLI can import ANY UI 1:1 with zero errors and zero hardcoded UI code. **QA SCOPE FOR IMPORTER TESTS**: The QA critic MUST audit **1:1 importer fidelity (`MeshForge Preview` vs `Roblox Studio Edit + Play`)** — layout, rotation/skew, fonts/italic, `TextTransparency`/`UIStroke`, SVG paths/cutouts, patterns/glows/rims, ultrawide/TopBar `ScreenInsets`, Z-order, and `0` console errors — NOT subjective UI aesthetic beauty.
- **STRICT HEADLESS-ONLY POLICY (NO WEB APP / NO PORTS / NO BROWSER)**: NEVER launch `meshforge ui` / HTTP server, NEVER bind MeshForge to any port (e.g. `3131`), and NEVER open or operate MeshForge through a web browser. Always execute exclusively via headless CLI (`meshforge init|doctor|mcp-config|exec|render|query|lint|batch|filmstrip|gif|video|vfx|ui-dsl|sfx|sfx-audit|sfx-sync|export-game`) or `meshforge mcp` stdio.
- **2-Layer Composable Architecture ("Universal Tool-First Mandate": ZERO Hardcoded Pieces — Primitives in Rust, Assets in DSL)**:
  - **Core Philosophy (PERMANENT RULE — ALWAYS APPLY)**: MeshForge is a **universal AI/MCP creation engine**. Its purpose is to equip AI agents with general, parametric, composable tools so any AI can effortlessly create *anything it imagines* across any genre or style. **NEVER hardcode specific asset pieces, props, shrines, weapons, characters, ornaments, themes, personal asset IDs, or local paths in Rust** (no one-off `shrine_lantern`, `temple_roof_v2`, `env <theme>`, `tex <theme>`, or `mod <theme>` baked into engine generators).
  - **Mandatory Bottleneck Loop (Fix the Tool, NEVER Hardcode the Asset)**: Whenever you run into a modeling, geometry, UV, shading, lighting, rigging, animation, VFX, UI, or rendering limitation — **NEVER hardcode the piece or brute-force a hack**. Ask: *"What universal, general-purpose parametric tool or capability is missing so any AI can build THIS AND 50 completely different things easily?"* Upgrade or add that reusable Layer-1 tool in Rust, expose it via DSL + MCP (`spec_docs.rs`), and compose the specific asset 100% in modular `.mforge` DSL!
  - **Layer 1 — Universal Parametric Tools (Rust)**: Every Rust capability must be a reusable mathematical, geometric, architectural, optical, or procedural building block controllable via DSL parameters (e.g. `roof`, `balustrade`, `bracket_set`, `lattice_panel`, `stairs_kit`, `sweep`, `lathe`, `extrude2d`, `sdf`, `loft`, parametric `env`, composable `tex=graph:` incl. `rosette`/masks, unified `coat:`, physical shader optics `tr`/`ior`/`sss`/`cc`, modular `include`/`param`/`--var`).
  - **Layer 2 — Optional Thin Shortcuts / Recipes (DSL or Parameterized Defaults Only)**: Named shortcuts (`cosmic_horizon`, `moss`, `fur`, `dougong`, `giboshi`, etc.) are allowed ONLY as thin, editable parameter styles/defaults built on top of Layer 1 — never as rigid hardcoded assets that lock the AI into one look.
  - **Generality Test (Mandatory Gate Before EVERY Rust Edit)**: Before writing or editing ANY Rust generator, verify: *"Can an AI use this exact tool with different parameters to build medieval, sci-fi, Japanese, classical, fantasy, and modern assets without touching Rust again?"* If NO -> redesign it into a universal parametric tool first.
- **UNIVERSAL ZERO-LAZINESS & AAA PERFECTION MANDATE (ALL DOMAINS — NEVER STOP EARLY)**:
  - **Applies to EVERY task** (3D models, environments, characters, rigs, animations, sakuga VFX, lighting, Game UIs, SFX) — **with OR without a reference image**.
  - **First render is NEVER final**: Treat Render 1 as blockout and Render 2 as structural correction. NEVER deliver an asset after 1–2 quick tweaks while ANY visible, structural, or artistic weakness remains.
  - **Mandatory Adversarial Multi-Pass QA Gate (`>= 9/10` Required)**:
    1. **Numeric Gate (`<2 ms`)**: Pass `meshforge lint` (`0` errors, `0` warnings) AND domain checks (`query invariants|craft|contacts|clearance|bones|rig_audit|vfx`, UI `--audit --strict`, SFX `sfx-audit --strict`) before final renders.
    2. **Multi-Angle / Multi-Frame Proof**: Never judge a 3D asset from 1 angle or an animation/VFX from 1 frame! Verify **3D models** from hero + back/close-up (`--sheet`); **Environments** from establishing + top-down + close-up landmarks; **Rigs & Animations** with `--aov skeleton` + `--filmstrip` (anticipation, peak, impact, follow-through, arcs, weight, zero foot-skate); **VFX** with `--filmstrip` + `query vfx` (layered silhouette, hot core + saturated rim, zero blurry haze or camera occlusion).
    3. **Harsh Critic Rejection Loop**: Inspect renders adversarially (delegating bulk/multi-angle visual audits to a read-only `research` critic subagent instructed to **REJECT** anything below `9/10` or with ANY defect). Fix **every** defect — major OR minor — and re-render until the critic explicitly signs off **`PASS >= 9/10 — ZERO REMAINING DEFECTS`**.
    4. **Upgrade the Engine When Needed**: If MeshForge lacks a universal Layer-1 primitive, optical/shader feature, or geometry detail needed to hit `>= 9/10` cleanly, apply the **Generality Test**, implement the reusable Layer-1 Rust capability (`0` warnings + tests), and re-render to AAA perfection.
  - **BANNED LAZY AI EXCUSES (STRICTLY FORBIDDEN)**: NEVER rationalize flaws with *"minor clipping"*, *"slightly sparse"*, *"acceptable approximation"*, *"good enough for a first pass"*, or *"optional polish for later"*. If a render shows a flaw, flat/plastic shading, stiff pose, muddy VFX, awkward framing, or missing secondary detail — **FIX IT BEFORE FINISHING**.
- **Fast-Compile Engineering Rules, Zero Warnings & MANDATORY Local Binary Sync (NEVER Leave Stale MCP Binary)**:
  - **Respect workspace crate DAG**: Keep `crates/meshforge-presets` (0 deps), `crates/meshforge-engine` (core 3D/render/SDF/SFX/textures), `crates/meshforge-game-export`, `crates/meshforge-ui`, and root `meshforge` (`src/main.rs`, `src/mcp/`, `src/cli_*`, `src/tests*.rs`) strictly acyclic. NEVER add reverse dependencies from `meshforge-engine` into `meshforge-ui` or `meshforge-game-export`, and NEVER duplicate `mod ...;` in `src/main.rs` (re-export from workspace crates).
  - **Keep `dev` and `test` Cargo profiles aligned**: Both MUST share identical `opt-level`, `debug = 0`, `codegen-units = 256`, and `package.*` overrides so `cargo check`, `cargo build`, and `cargo test` share 100% of `.rlib` caches. Keep `rust-lld.exe` enabled in `.cargo/config.toml`.
  - **NEVER toggle `RUSTFLAGS` mid-session**: Changing `RUSTFLAGS` invalidates 100% of Cargo's fingerprint cache across every crate! Iterate with crate-scoped `cargo check -p <crate>` / `cargo test -p <crate> <filter> --quiet`, then run ONE final gate with `$env:RUSTFLAGS="-D warnings"; cargo build --release; cargo test --workspace -- --test-threads=2 --quiet` (reserve `cargo build --profile dist` for GitHub Releases).
  - **Zero dependency & generic bloat**: Keep third-party crates minimal (`serde`, `serde_json`, `flate2`), avoid heavy proc-macros or unnecessary generic monomorphization on cold paths, and keep files modular (`<= ~500` lines). See `.agents/skills/meshforge-fast-compile/SKILL.md` for profiling & crate-extraction guidelines.
  - **Local Binary Sync**: **ALWAYS** stop any running `meshforge.exe` process and copy `target\release\meshforge.exe` to **BOTH** root `.\meshforge.exe` AND the installed plugin binary `$env:USERPROFILE\.gemini\config\plugins\meshforge\bin\meshforge.exe` (on Unix: `$HOME/.gemini/config/plugins/meshforge/bin/meshforge`), verifying identical SHA256 hashes across all paths so the live Antigravity MCP server NEVER stays on a stale binary!
- **File modularity (`<= ~500` lines)**: Keep new/edited source files under ~500 lines (`src/<mod>/*.rs`). Split growing subsystems into clean submodules instead of creating monolithic files.
- **Zero Personal Data & Secrets in Git (Strict Commit Policy)**: NEVER commit personal information (real names, personal email addresses, local user-home paths), `.env` / `.env.*` files, API keys, tokens, Roblox cookies, private keys, or `.meshforge_roblox_cache.json`. Always verify `git config user.email` uses the GitHub `@users.noreply.github.com` address and audit staged diffs before committing (also enforced by `privacy-guard` in `.github/workflows/ci.yml`).

## Mandatory AI Execution Workflow (NEVER Deviate)
Follow this exact order in every MeshForge session — do NOT improvise ad-hoc workarounds:
1. **Self-Service Discovery First (Zero Guessing)**:
   - Check binary/environment with `meshforge doctor` or `meshforge --version`.
   - Look up exact DSL syntax on-demand with `meshforge spec core|geo|vfx|anim|ui|sfx|export`, `meshforge ui-spec`, or `meshforge sfx-spec` (or MCP `scene_spec` / `ui_spec` / `sfx_spec`). Never guess flags or command names.
   - Generate client MCP configs dynamically via `meshforge mcp-config --client <generic|claude|cursor|vscode|antigravity> --profile <core|sfx|roblox|ui|all>` (never hardcode `/path/to/meshforge.exe`).
2. **Modular & Parametric Authoring (Zero Monoliths, Zero Hardcodes)**:
   - Start new projects with `meshforge init [dir] [--template scene|hud|vfx|sfx|game]`.
   - Split large scenes/UIs into reusable modules with `include "materials.mforge"` / `include? "overrides.mforge"` instead of 500-line monoliths.
   - Declare reusable defaults with `param key = val` / `let?` (`.mforge`) and `token? $key val` (`.uidsl`), and produce variants via CLI `--var key=val` (`-D`) or `meshforge batch <jobs.json>` (`"vars": {...}`).
   - For Game UIs (`ui-dsl`), ALWAYS default to **responsive auto-layout** (`anchor=`, `hstack`/`vstack`/`grid`, `gap`, `pad`, `flex=`, `comp`/`use`) instead of manual pixel `rect=x,y,w,h` soup, and verify with `--audit --strict` (`ok: true, issue_count: 0`).
3. **Numeric Truth Before Vision Tokens (`<2 ms`)**:
   - Dry-run validate with `meshforge lint -i scene.mforge` before heavy renders.
   - Verify geometry/rig/contacts numerically via `meshforge query invariants|craft|contacts|clearance|bones|ray` (or MCP `spatial_query`) before spending multimodal vision renders.
4. **Targeted Visual QA, Image-to-3D Autonomous Upgrade Loop & Clean Export**:
   - Whenever given a reference image, automatically execute the 5-phase **Image-to-3D Reference Recreation & Autonomous Engine-Upgrade Workflow** (`.agents/skills/meshforge-ai-first/SKILL.md` + `.agents/skills/meshforge-rendering-qa/SKILL.md`): dissect reference -> spot missing Layer-1 capabilities or engine bugs -> pass 50-style Generality Test & upgrade Rust (`-D warnings` + regression test + release sync) -> author modular DSL with `param shot = hero` (`hero`/`three_quarter`/`side`/`back`) -> iterate with a persistent read-only `research` Visual QA Critic subagent + `qa-diff` across ALL 4 genuine angles until **`PASS >= 9.0/10 — ZERO REMAINING DEFECTS`** -> export raw unmodified `.glb` + visual comparison carousel artifact.
   - Render with `meshforge render`, `meshforge filmstrip`, `meshforge gif`, `--aov id|skeleton`, `--qa-sheet`, and `meshforge qa-diff render.png ref.png`.
   - Export directly via `meshforge exec -o ...`, `meshforge export-game <roblox|godot|unreal|unity>`, `meshforge ui-dsl --roblox ...`, or `meshforge batch` — strictly raw unmodified output.
5. **Playable Micro-Milestone Session Protocol (Never Build "The Whole Game" in 1 Turn)**:
   - Break game production into 4 playable vertical-slice sessions instead of monolithic rewrites:
     - **Session 1 (Core Feel Slice)**: 1 playable zone + movement + core combat/interaction mechanic + immediate game-feel feedback (layered normalized SFX, camera shake/FOV, hit-stop).
     - **Session 2 (Loop & HUD Slice)**: Enemies/interactables + damage/state loop + minimal responsive HUD (`ui_exec dual_preview=true` verified on 1920x1080 + mobile 844x390 + TopBar).
     - **Session 3 (Art, Living Map & Lighting Slice)**: Concrete visual references + `road_spline`/`wall_spline`/`fence_spline` + smart `scatter avoid=... slope<25 ground_seat` + `save_asset`/`use_asset` library + `env roblox_future`.
     - **Session 4 (Meta & Retention Slice)**: Progression, economy, shop/inventory, quests, and monetization polish last — only after Sessions 1–3 play and feel great.

### Hard Anti-Patterns (Strictly Forbidden for Any AI)
- **NEVER** start `meshforge ui`, bind HTTP port `3131`, or open MeshForge in a browser.
- **NEVER** fall back to Blender, FigCraft, or hand-written/hardcoded Roblox Luau UI upload/build scripts when working on MeshForge tasks — always import through MeshForge's universal tool (`roblox_ui_import` / `meshforge roblox-ui-import`) and fix MeshForge in Rust whenever Studio parity fails.
- **NEVER** hand-patch exported engine files (`.luau`, `.rbxmx`, `.tscn`, `.uxml`) — fix the Rust exporter and re-export.
- **NEVER** hardcode personal `rbxassetid://` IDs, local filesystem paths, or single-theme Rust functions.
- **NEVER** stop early on a mediocre V1/V2 render, rationalize visible defects as "minor", or ship rigs/animations/VFX without multi-frame `--filmstrip` + `--aov skeleton` / multi-angle visual QA sign-off (`>= 9/10`).
- **NEVER** skip `meshforge spec` / `lint` / `query` and blindly burn tokens guessing syntax or coordinates.

## Skill Routing (Tool Ownership Matrix — Load On-Demand)
- **MeshForge Engine (Zero-Blender Standalone Rust CLI/MCP)**:
  - AI-First architecture, numeric spatial QA (`query`/`lint`), parity roadmap, BVH/lipsync/space-switch/drivers -> `.agents/skills/meshforge-ai-first/SKILL.md`
  - Editing Rust modules, adding primitives/modifiers/textures/caches -> `.agents/skills/meshforge-architecture/SKILL.md`
  - Fast Rust compile engineering, workspace crate DAG, Cargo profiles & cache hygiene -> `.agents/skills/meshforge-fast-compile/SKILL.md`
  - Designing 3D models, SDF sculpting, lofting, CSG, anime sakuga VFX (`erode`/`alpha_cut`/`vfx_sigil`), rigs & animations -> `.agents/skills/meshforge-dsl-modeling/SKILL.md`
  - Building Game UIs, HUDs, 3D icon sheets, WCAG `--audit` & multi-engine UI export -> `.agents/skills/meshforge-ui-maker/SKILL.md`
  - Synthesizing procedural game SFX (`.wav`), variations, numeric audio QA & clip timeline sync -> `.agents/skills/meshforge-sfx-audio/SKILL.md`
  - Tuning GGX rasterizer, BVH path tracer, AOVs, `qa-diff` & visual QA -> `.agents/skills/meshforge-rendering-qa/SKILL.md`
  - CLI flags, MCP JSON-RPC tools & GLB/FBX/Roblox/Godot/Unity/UE5 exporters -> `.agents/skills/meshforge-mcp-cli/SKILL.md`
- **External Tools (Use ONLY when explicitly requested outside MeshForge)**:
  - **Blender (`bpy` / Blender MCP)**: `blender`, `make-anim`, `roblox-art-pipeline`, `roblox-map-creation`, `roblox-prompt-to-3d`, `roblox-vfx`
  - **Roblox Studio / Polaris / Open Cloud / FigCraft**: `roblox-game`, `polaris-roblox`, `roblox-cloud-mcp`, `roblox-dev-ecosystem`, `roblox-game-factory`, `figcraft-to-roblox-ui`, `roblox-ui-workflow`, `roblox-icon-hud-ui`

## Quick Commands
- Fast crate-scoped Rust iteration: `cargo check -p meshforge-ui|meshforge-game-export|meshforge-engine` | `cargo test -p <crate> <filter> -- --test-threads=2 --quiet`
- Final release + workspace tests (zero warnings, shared Cargo cache): `$env:RUSTFLAGS="-D warnings"; cargo build --release; cargo test --workspace -- --test-threads=2 --quiet`
- Mandatory local binary sync (root + plugin MCP bin + SHA256 check): `Stop-Process -Name meshforge -Force -EA SilentlyContinue; Copy-Item -Force .\target\release\meshforge.exe .\meshforge.exe; $p = Join-Path $env:USERPROFILE ".gemini\config\plugins\meshforge\bin\meshforge.exe"; if (Test-Path (Split-Path $p)) { Copy-Item -Force .\target\release\meshforge.exe $p }; Get-FileHash .\target\release\meshforge.exe, .\meshforge.exe, $p -Algorithm SHA256`
- Distribution fat-LTO release (GitHub Releases only): `cargo build --profile dist`
- Environment, updates & MCP config: `.\target\release\meshforge.exe doctor` | `.\target\release\meshforge.exe update --check` | `.\target\release\meshforge.exe mcp-config --client generic --profile core`
- Scaffold & batch-build modular project: `.\target\release\meshforge.exe init my_proj` -> `.\target\release\meshforge.exe batch my_proj/meshforge.json`
- Parametric render with CLI overrides: `.\target\release\meshforge.exe render -i my_proj/scene.mforge --var accent=#f97316 -o out.png --res 960`
- Responsive auto-layout UI + WCAG audit: `.\target\release\meshforge.exe ui-dsl -i examples/responsive_hud.uidsl --var accent=#f43f5e -o hud.png --audit --strict`
- Procedural SFX + variations + numeric audio QA: `.\target\release\meshforge.exe sfx slash -o out/slash.wav --variations 3 --autofix --audit --strict`
