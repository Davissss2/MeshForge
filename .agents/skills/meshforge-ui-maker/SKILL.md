---
name: meshforge-ui-maker
description: >-
  [MESHFORGE · Game UI Maker -> Roblox/Godot/Unity/Web] Complete playbook for MeshForge's pure-Rust Game UI Maker & 3D Icon Sheet Composer:
  transparent alpha 3D icon rendering, modular auto-layout UI Micro-DSL (`include`, `token?`, `comp`/`use`, `anchor`, `hstack`/`vstack`/`grid`), WCAG + safe-area `--autofix --audit --strict`, and zero-manual-Luau multi-engine export (NOT FigCraft).
---

# MeshForge Figma-Style Game UI Maker Playbook

## Capabilities Overview
MeshForge composes complete **Game UI screens, inventory grids, weapon armories, HUD overlays, and hero loot cards** with **live transparent-alpha 3D models** rendered directly by the Rust engine (0 external deps, 0 Blender/Figma required).

- **Pure-Rust Engine (`src/ui_maker/`)**:
  - `types.rs`: `UiGridSpec`, `UiTheme` (built-in themes incl. `roblox_sim`, `anime_emerald`), `UiCardSpec`, `UiHeaderSpec`, `UiTabBarSpec`, `UiFooterSpec`, `UiLayer` (`radius_px`, `stroke_px`, `skew_px`, `pattern`=`studs|stripes|rainbow|halftone`, `anim`=`bob|pulse|rainbow|hover`, `sub_text`, `yaw`, `pitch`, `image_b64`, `font_style`).
  - `dsl.rs` + `layout.rs`: UI Micro-DSL compiler with recursive `include`/`include?`, `token`/`token?`/`param` (overridable via CLI `--var key=val`), `comp`/`use`, Flexbox/Grid auto-layout (`anchor`, `hstack`, `vstack`, `grid`, `gap`, `pad`, `flex`), vector `path`, rich text, and 9-slice images.
  - `templates.rs` + `food_store_tpl.rs`: 9 optional Layer-2 UI templates (`roblox_store`, `food_store`, `anime_inventory`, `armory_18`, `armory_shop_hud`, `rpg_bag`, `sci_fi_armory`, `boss_hud`, `item_card_hero`). All 9 pass `--audit` with 0 issues.
  - `draw.rs` + `img_decode.rs`: Crisp 2D compositor (parallelogram `skew_px`, studs/stripes/halftone/rainbow patterns, radial icon aura, rounded SDF frames, segmented bars, `radial` gauges, custom base64 PNG `image`, `pixel`/`bold`/`serif`/`nunito`/`montserrat` fonts) + `render_ui_animated_gif()`.
  - `roblox_script.rs` + `roblox_runtime.rs` + `src/roblox_cloud.rs`: Compact 1-Click Roblox Studio Scale-only compiler (`Offset=0`, `AnchorPoint (0.5, 0.5)`, `UIListLayout`/`UIGridLayout`, `resolveImg` supporting bare numeric IDs, `rbxassetid://`, and `decal:<id>` via `InsertService:LoadAsset`; `UIAnimator` with `TweenService`, hover/press/pulse/bob/shine, hotbar & toasts), animated `.rbxmx`, and **Roblox Open Cloud Assets API v1** auto-uploader (`ROBLOX_API_KEY` + `ROBLOX_CREATOR_ID`, content-hash cached).
  - `audit.rs`: WCAG AA contrast audit, overlap/overflow detection, platform safe-area checks (`roblox|mobile|tv|all`), and 1-flag `--autofix` (`autofix_ui_spec`) that repairs contrast & safe-area violations automatically.
  - `engine_export.rs` + `export_web.rs`: Native responsive auto-layout exporters for **Godot 4 (`godot_ui.tscn`: `HBoxContainer`/`VBoxContainer`/`GridContainer`/`ScrollContainer`)**, **Unity UI Toolkit (`unity_ui.uxml` + `unity_ui.uss`: CSS Flexbox + `ScrollView`)**, **Unreal Engine 5 UMG (`ue5_umg.json` + `import_umg_ue5.py`: `HorizontalBox`/`VerticalBox`/`UniformGridPanel`/`ScrollBox`)**, and standalone Web SVG/HTML + 9-slice metadata in `atlas.json`.
  - `mod.rs`: Parallel multi-threaded icon rendering (`render_icon_rgba_alpha`), LRU icon cache (96 entries, keyed by preset/dsl + yaw/pitch), `render_ui_grid_png()`, `export_ui_pack_zip()`.
- **STRICT HEADLESS-ONLY & ZERO-HARDCODING POLICY**: Never launch `meshforge ui`, never bind HTTP ports, and never open a web browser. Always author custom Game UIs from scratch via headless **`meshforge ui-dsl`** using composable Layer-1 primitives (`ui WxH`, `include "tokens.uidsl"`, `token?` / `token`, `comp`/`use`, **auto-layout-first `anchor=` + `hstack`/`vstack`/`grid` + `gap`/`pad`/`flex=`** instead of manual `rect=x,y,w,h` pixel soup, `panel`/`btn`/`bar`/`slot`/`badge`/`text`/`path`/`icon3d dsl="..."`, `font=serif|nunito|montserrat`, `glow=#hex glow_r=N`, `stroke=0`, `cut=N` 4-corner chamfer, `bar ... sub="92"` RPG stat rows, CLI `--var key=val` or MCP `ui_exec` `"vars"` overrides, and `--safe roblox|mobile|tv|all --autofix --audit --strict`). Built-in templates (`food_store`, `roblox_store`, etc.) are strictly optional Layer-2 examples, never required!
- **Live Custom 3D `icon3d` Integration**: Pass inline custom 3D Micro-DSL directly inside `icon3d id dsl="..."` (single quotes `'...'` inside `dsl="..."` auto-convert to `"` so `sdf`/`loft`/`spline`/`extrude2d` work inline; omitting `cam` automatically runs `cam auto icon`; emissive bloom halos extend naturally outside the icon silhouette; `tr`/`ior` glass/crystal icons render with full GGX refraction & alpha!).

## Built-In Optional Layer-2 Templates & Themes
- **Templates**: `food_store`, `roblox_store`, `anime_inventory`, `armory_18`, `armory_shop_hud`, `rpg_bag`, `sci_fi_armory`, `boss_hud`, `item_card_hero`.
- **Themes** (`--theme <name>`): `roblox_sim` | `anime_emerald` | `pixel_armory` | `rpg_bronze` | `cyber_hud` | `tactical_dark` | `pastel_arcade` | `clean_pro`

## Zero-Manual-Luau Roblox UI Pipeline (Fix the Exporter, Never Patch by Hand!)
> **MANDATORY RULE (Token Efficiency & Single Source of Truth):**
> - **NEVER** write or hand-patch Roblox UI Luau inside Studio. Building a UI in MeshForge and then manually scripting/patching it in Roblox Studio defeats the entire purpose of MeshForge and wastes tokens.
> - **Always** author, preview (`-o preview.png`), and contrast-check (`--audit --strict` -> `ok: true, issue_count: 0`) inside MeshForge, then import MeshForge's **raw unmodified** `.luau`/`.rbxmx` output into Studio (via file import / Polaris / Open Cloud / Roblox Studio MCP).
> - **When anything fails in Studio QA/Playtest or feels manual/expensive**: Fix MeshForge's own exporter/runtime/CLI (`src/ui_maker/roblox_script.rs`, `roblox_runtime.rs`, `mod.rs`, `main.rs`, `mcp.rs`), rebuild (`cargo build --release`), re-export raw, and re-verify. Automate once, save tokens forever.

1. **Design, Render & Audit Locally First**: Author modular auto-layout `ui-dsl` (see `examples/responsive_hud.uidsl`), render PNG/GIF, and require `--audit --strict` (`ok: true, issue_count: 0`, WCAG contrast + Roblox Scale-only checks all `true`).
2. **Attach Real 3D Icon Assets Without Hand-Editing**:
   - **CLI (1-command raw output)**:
     ```powershell
     .\target\release\meshforge.exe ui-dsl -i examples/responsive_hud.uidsl --assets "slot_icon=<asset_id>,weapon_icon=decal:<decal_id>" --roblox out/hud_import.luau --audit --strict
     ```
     (`--assets` / `--assets-json` accept `k=id,k2=decal:123` or a JSON file/object; `decal:<id>` auto-resolves to real `Image` `rbxassetid://` via `InsertService:LoadAsset` inside Studio; `--roblox -` prints directly to stdout.)
   - **MCP**: `roblox_ui_export(dsl=..., assets='{"slot_icon":"<asset_id>"}', out_luau="out/hud_import.luau", upload_assets=true)` (uploads icons via Open Cloud if `ROBLOX_API_KEY` + `ROBLOX_CREATOR_ID` are set).
   - **CLI Open Cloud**: `meshforge roblox-push my_ui.json --out out/import.luau` (or upload single `.png`/`.glb`/`.fbx` via `meshforge roblox-push icon.png` or MCP `roblox_upload_asset`).

## Headless CLI & MCP Usage
- **CLI (Auto-Layout `ui-dsl` — Preferred)**:
  ```powershell
  .\target\release\meshforge.exe ui-dsl -i examples/responsive_hud.uidsl -o out/hud.png --audit --strict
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
