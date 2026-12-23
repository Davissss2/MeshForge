---
name: meshforge-ui-maker
description: >-
  [MESHFORGE · Game UI Maker -> Roblox/Godot/Unity/Web] Complete playbook for MeshForge's pure-Rust Game UI Maker & 3D Icon Sheet Composer:
  transparent alpha 3D icon rendering, modular auto-layout UI Micro-DSL (`include`, `token?`, `comp`/`use`, `anchor`, `hstack`/`vstack`/`grid`), WCAG + safe-area `--autofix --audit --strict`, and zero-manual-Luau multi-engine export (NOT FigCraft).
---

# MeshForge Figma-Style Game UI Maker Playbook

## HARD RULE — NEVER HARDCODE A ROBLOX UPLOAD/UI SCRIPT (FIX & UPGRADE MESHFORGE INSTEAD)
**PERMANENT NON-NEGOTIABLE INVARIANT (NEVER VIOLATE):**
- Whenever the user asks to **create a UI in MeshForge and test/import it in Roblox Studio**, the goal is **NEVER** to build the UI in MeshForge and then write a one-off hardcoded Luau script to recreate, tweak, or upload that specific UI into Roblox Studio.
- **The goal is ALWAYS to prove and upgrade MeshForge's own universal tools** (`roblox_ui_import` MCP / `meshforge roblox-ui-import` CLI / `roblox_rbxmx.rs` / `roblox_studio_stage.rs` / `shapes.rs` / Zero-HTTP `MeshForgeStudioBridge.lua`) so **ANY future AI** using MeshForge MCP or CLI can author ANY UI in `.uidsl` and import it 1:1 into Roblox Studio with **ZERO errors and ZERO hardcoded UI scripts**.
- **If Studio shows ANY visual drift, missing asset, text/icon bug, or import friction:**
  1. **STOP** — do NOT patch instances in Studio and do NOT write a bespoke Luau upload/workaround script for that UI.
  2. **Fix the universal Rust exporter/importer** in MeshForge (`src/ui_maker/roblox_rbxmx.rs`, `shapes.rs`, `roblox_studio_stage.rs`, `roblox_bundle.rs`, `src/game_export/roblox_plugin.rs`), add a regression test in `src/tests_ui_parity.rs`, rebuild `--release` with `-D warnings`, and sync all local binaries.
  3. **Re-import raw unmodified output** using MeshForge's own tool (`roblox_ui_import` / `meshforge roblox-ui-import`) and re-verify in Studio Edit + Play mode until `PASS >= 9.0/10`.
- **QA SCOPE RULE WHEN TESTING THE ROBLOX IMPORTER (CRITICAL)**: When testing or validating MeshForge -> Roblox Studio UI import, the critic / QA agent MUST audit **1:1 IMPORTER PARITY** (`MeshForge Preview PNG` vs `Roblox Studio Edit + Play capture`) — checking that the importer reproduces geometry, layout, rotation/skew (zero rotation leak), fonts/italic, `TextScaled`/`TextTransparency`/`UIStroke`, patterns/gradients/glows/rims, SVG paths/arcs/cutouts, staged PNGs, ultrawide/TopBar `ScreenInsets`, Z-order, and `0` console errors identically. Do **NOT** waste iterations critiquing subjective aesthetic beauty of the test UI or regenerating art sprites when the objective is verifying that MeshForge's universal importer works 1:1 without drift!

## Capabilities Overview
MeshForge composes complete **Game UI screens, inventory grids, weapon armories, HUD overlays, and hero loot cards** with **live transparent-alpha 3D models** rendered directly by the Rust engine (0 external deps, 0 Blender/Figma required).

- **Pure-Rust Engine (`src/ui_maker/`)**:
  - `types.rs`: `UiGridSpec`, `UiTheme` (built-in themes incl. `roblox_sim`, `anime_emerald`), `UiCardSpec`, `UiHeaderSpec`, `UiTabBarSpec`, `UiFooterSpec`, `UiLayer` (`radius_px`, `stroke_px`, `skew_px`, `pattern`=`studs|stripes|rainbow|halftone`, `anim`=`bob|pulse|rainbow|hover`, `sub_text`, `yaw`, `pitch`, `image_b64`, `font_style`).
  - `dsl.rs` + `layout.rs`: UI Micro-DSL compiler with recursive `include`/`include?`, `token`/`token?`/`param` (overridable via CLI `--var key=val`), `comp`/`use`, Flexbox/Grid auto-layout (`anchor`, `hstack`/`vstack`/`grid`, `gap`, `pad`, `flex`, `justify=start|center|end|between|stretch`, `align=start|center|end|stretch`, `aspect=16:9`, percentage sizing `w=50%`/`size=80%,60%`, `scroll=y|x|xy`, `dynamic=true`), 40+ crisp `icon2d` vector icons, full widget set (`panel`, `btn`, `bar`, `radial`, `divider`, `badge`, `text`, `image`, `icon3d`, `icon2d`, `slot`, `input`, `toggle`, `slider`, `tooltip`, `dialogue`, `minimap`, `skill_node`, `path`), `font_px`, `blur`/`sblur`, `role=backdrop|fx|glow|chrome`, `rpath`, rich text (`[#RRGGBB]text[/]` & `[ico:star|heart|...]`), and 9-slice images.
  - `templates.rs` + `food_store_tpl.rs`: 9 optional Layer-2 UI templates (`roblox_store`, `food_store`, `anime_inventory`, `armory_18`, `armory_shop_hud`, `rpg_bag`, `sci_fi_armory`, `boss_hud`, `item_card_hero`). All 9 pass `--audit` with 0 issues.
  - `draw.rs` + `img_decode.rs`: Crisp 2D compositor (parallelogram `skew_px`, studs/stripes/halftone/rainbow patterns, radial icon aura, rounded SDF frames, segmented bars, `radial` gauges, custom base64 PNG `image`, `pixel`/`bold`/`serif`/`nunito`/`montserrat` fonts) + `render_ui_animated_gif()`.
  - `roblox_script.rs` + `roblox_runtime.rs` + `src/roblox_cloud.rs`: Compact 1-Click Roblox Studio Scale-only compiler (`Offset=0`, `AnchorPoint (0.5, 0.5)`, `UIListLayout`/`UIGridLayout`, `resolveImg` supporting bare numeric IDs, `rbxassetid://`, and `decal:<id>` via `InsertService:LoadAsset`; `UIAnimator` with `TweenService`, hover/press/pulse/bob/shine, hotbar & toasts), animated `.rbxmx`, and **Roblox Open Cloud Assets API v1** auto-uploader (`ROBLOX_API_KEY` + `ROBLOX_CREATOR_ID`, content-hash cached).
  - `audit.rs`: WCAG AA contrast audit, overlap/overflow detection, platform safe-area checks (`roblox|mobile|tv|all`), anti-slop `design_warnings` (inconsistent radii, cramped container spacing), and 1-flag `--autofix` (`autofix_ui_spec`) that repairs contrast & safe-area violations automatically.
  - `engine_export.rs` + `export_web.rs`: Native responsive auto-layout exporters for **Godot 4 (`godot_ui.tscn`: `HBoxContainer`/`VBoxContainer`/`GridContainer`/`ScrollContainer`)**, **Unity UI Toolkit (`unity_ui.uxml` + `unity_ui.uss`: CSS Flexbox + `ScrollView`)**, **Unreal Engine 5 UMG (`ue5_umg.json` + `import_umg_ue5.py`: `HorizontalBox`/`VerticalBox`/`UniformGridPanel`/`ScrollBox`)**, and standalone Web SVG/HTML + 9-slice metadata in `atlas.json`.
  - `mod.rs`: Parallel multi-threaded icon rendering (`render_icon_rgba_alpha`), LRU icon cache (96 entries, keyed by preset/dsl + yaw/pitch), `render_ui_grid_png()`, 2x2 Normal/Hover/Pressed/Mobile responsive preview (`--states-sheet` / `render_ui_states_sheet_png`), `export_ui_pack_zip()`.
- **Layer-1 Authoring**: Author custom Game UIs headlessly via **`meshforge ui-dsl`** (`ui WxH`, `include "tokens.uidsl"`, `token?`, `comp`/`use`, auto-layout `anchor=` + `hstack`/`vstack`/`grid` + `gap`/`pad`/`flex=`, `panel`/`btn`/`bar`/`slot`/`badge`/`text`/`path`/`icon3d dsl="..."`, `font=serif|nunito|montserrat`, `glow=#hex glow_r=N`, `stroke=0`, `cut=N`, CLI `--var k=v` / MCP `ui_exec` `"vars"`, `--safe roblox|mobile|tv|all --autofix --audit --strict`). Global headless & zero-manual-Luau policies live in `.agents/rules/meshforge-core.md`.
- **Live Custom 3D `icon3d` Integration**: Pass inline custom 3D Micro-DSL directly inside `icon3d id dsl="..."` (single quotes `'...'` inside `dsl="..."` auto-convert to `"` so `sdf`/`loft`/`spline`/`extrude2d` work inline; omitting `cam` automatically runs `cam auto icon`; emissive bloom halos extend naturally outside the icon silhouette; `tr`/`ior` glass/crystal icons render with full GGX refraction & alpha!).

## Built-In Optional Layer-2 Templates & Themes
- **Templates**: `food_store`, `roblox_store`, `anime_inventory`, `armory_18`, `armory_shop_hud`, `rpg_bag`, `sci_fi_armory`, `boss_hud`, `item_card_hero`.
- **Themes** (`--theme <name>`): `roblox_sim` | `anime_emerald` | `pixel_armory` | `rpg_bronze` | `cyber_hud` | `tactical_dark` | `pastel_arcade` | `clean_pro`

## Zero-Manual-Luau Roblox UI Pipeline (Universal Direct Importer)
Always author, preview (`-o preview.png`), and audit (`--audit --strict` -> `ok: true, issue_count: 0`) inside MeshForge, then import raw unmodified `.rbxmx`/`.luau` output into Studio via MeshForge's universal tool (fix the Rust exporter if anything looks off — NEVER write custom Studio UI scripts).

1. **Design, Render & Audit Locally First**: Author modular auto-layout `ui-dsl` (see `examples/responsive_hud.uidsl` or `projects/arcana_rpg_ui/arcana_hud.uidsl`), render PNG/GIF, and require `--safe roblox --audit --strict` (`ok: true, issue_count: 0`, WCAG contrast + Roblox Scale-only checks all `true`).
2. **Direct 1:1 Import into Roblox Studio (Preferred — Zero-Script, Zero-HTTP `.rbxmx` + Hashed Assets)**:
   - **One-time Studio Plugin Install** (auto-watches `rbxasset://meshforge_import/manifest.rbxmx` with ZERO HTTP / ZERO port `3131`):
     ```powershell
     .\meshforge.exe roblox-plugin --install
     ```
   - **CLI (1-command universal import for ANY `.uidsl`)**:
     ```powershell
     .\meshforge.exe roblox-ui-import projects/my_ui/hud.uidsl --safe roblox --strict --preview out/hud.png
     ```
     (Add `--upload` to publish staged PNGs via Open Cloud to permanent `rbxassetid://` for live Roblox servers; omit `--upload` for instant offline content-hashed `rbxasset://meshforge_import/<slug>/assets/*_<hash8>.png` staging with zero stale cache.)
   - **MCP**: `roblox_ui_import(file=...|dsl=..., views=[...], vars={...}, upload_assets=false|true, install_plugin=true, preview_out="out/preview.png")`.
3. **Optional Luau Module / Asset-ID Export (`roblox_ui_export`)**:
   - **CLI**: `.\meshforge.exe ui-dsl -i examples/responsive_hud.uidsl --assets "slot_icon=<asset_id>,weapon_icon=decal:<decal_id>" --roblox out/hud_import.luau --audit --strict`
   - **MCP**: `roblox_ui_export(dsl=..., assets='{"slot_icon":"<asset_id>"}', out_luau="out/hud_import.luau", upload_assets=true, stage_studio=true)`.
   - **CLI Open Cloud**: `meshforge roblox-push my_ui.json --out out/import.luau` (or upload single `.png`/`.glb`/`.fbx` via `meshforge roblox-push icon.png` or MCP `roblox_upload_asset`).

## Headless CLI & MCP Usage
- **CLI (Auto-Layout `ui-dsl` — Preferred)**:
  ```powershell
  .\target\release\meshforge.exe ui-dsl -i examples/responsive_hud.uidsl -o out/hud.png --states-sheet out/hud_states.png --audit --strict
  .\target\release\meshforge.exe ui-dsl -i examples/responsive_hud.uidsl --var accent=#f43f5e --var "title=CRIMSON RAID" -o out/hud_red.png --roblox out/hud.luau --audit --strict
  ```
- **CLI (Optional Layer-2 `ui-grid` sheets)**:
  ```powershell
  .\target\release\meshforge.exe ui-grid armory_18 -o armory.png --zip armory_pack.zip --cell 224
  .\target\release\meshforge.exe ui-grid my_custom_ui.json -o custom.png --zip custom_pack.zip --audit
  ```
- **MCP Tools (`ui_spec`, `ui_exec`, `ui_audit`, `ui_state`, `ui_diff`, `scene_ui_grid`, `roblox_ui_export`)**:
  - Always follow: `ui_spec` -> `ui_exec` (supports `"vars": {"accent": "#..."}`) -> `ui_audit` (supports `safe_area: "roblox|mobile|tv|all"`, `autofix: true`) -> `roblox_ui_export`.

## Freeform Layer Schema (`UiGridSpec.layers`)
Every layer has `{ id, kind, visible, x, y, w, h, text, bg_top, bg_bot, border, fg, accent, cut_px, radius_px, value, font_scale, font_style, preset, dsl, yaw, pitch, image_b64, shadow }`:
- `panel`: Beveled or rounded (`radius_px`) gradient frame with optional chamfer (`cut_px`), drop shadow & top-left title.
- `button`: Glossy 3D CTA button (or rounded pill when `radius_px > 0`) with centered outlined text.
- `bar`: Segmented progress/stat bar (`value: 0.0..1.0`, `accent` fill color, left label).
- `radial`: Circular ring cooldown / HP / radar gauge (`value: 0.0..1.0`, 12 o'clock clockwise, centered text).
- `divider`: Crisp horizontal/vertical beveled separator line.
- `badge`: Compact chamfered or rounded pill with centered outlined text.
- `text`: Crisp outlined headline/label (`font=nunito|montserrat|serif|black|bold|pixel`).
- `icon3d`: Live auto-framed transparent 3D model from `preset` or inline `dsl` with custom `yaw`/`pitch` orbit and drop shadow.
- `image`: Custom embedded PNG (`image_b64: "data:image/png;base64,..."`) decoded cleanly in pure Rust.

## Playbook: Recreating Any Game UI 1:1 (Headless Layer-1 `ui-dsl`)
1. Start from a clean headless canvas: `ui 1280x720 mode=hud|modal` — NEVER rely on hardcoded templates for original UIs!
2. Put shared design tokens in `tokens.uidsl` (`include "tokens.uidsl"`) and use `token? $accent #...` so any theme variant overrides live via `--var accent=#...`. Define reusable `comp Name ... { ... }` components (e.g. `ItemSlot`, `StatRow`, `TabBtn`).
3. **Auto-layout first**: Compose layout cleanly with `anchor=tl|tr|bc|c` + `hstack`/`vstack`/`grid` + `gap`/`pad`/`flex=` (reserve explicit `rect=` only for rare freeform overlays). Use high-contrast dark badge backgrounds (`bg=#0f172a,#020617 border=$accent fg=#f8fafc`) so any `--var accent` passes WCAG AA/AAA automatically.
4. Render & audit headlessly: `.\target\release\meshforge.exe ui-dsl -i my_ui.uidsl -o preview.png --audit --strict --gif preview.gif`.
5. Compare `preview.png` side-by-side against the reference image via `read_file` and iterate until `issue_count: 0` and AAA visual fidelity.
