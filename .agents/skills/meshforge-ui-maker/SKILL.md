---
name: meshforge-ui-maker
description: >-
  Complete playbook for MeshForge's Figma-style Game UI Maker & 3D Icon Sheet Composer:
  transparent alpha 3D icon rendering, 8 built-in themes, 9 templates (roblox_store, food_store,
  anime_inventory, armory_18, armory_shop_hud, rpg_bag, sci_fi_armory, boss_hud, item_card_hero),
  18 widget layers, 1:1 reference onion-skin recreation, and zero-manual-Luau CLI/HTTP/MCP/Studio workflows.
---

# MeshForge Figma-Style Game UI Maker Playbook

## Capabilities Overview
MeshForge composes complete **Game UI screens, inventory grids, weapon armories, HUD overlays, and hero loot cards** with **live transparent-alpha 3D models** rendered directly by the Rust engine (0 external deps, 0 Blender/Figma required).

- **Pure-Rust Engine (`src/ui_maker/`)**:
  - `types.rs`: `UiGridSpec`, `UiTheme` (8 built-in themes incl. `roblox_sim`, `anime_emerald`), `UiCardSpec`, `UiHeaderSpec`, `UiTabBarSpec`, `UiFooterSpec`, `UiLayer` (`radius_px`, `stroke_px`, `skew_px`, `pattern`=`studs|stripes|rainbow|halftone`, `anim`=`bob|pulse|rainbow|hover`, `sub_text`, `yaw`, `pitch`, `image_b64`, `font_style`).
  - `templates.rs` + `food_store_tpl.rs`: 9 ready-to-render UI templates (`roblox_store`, `food_store`, `anime_inventory`, `armory_18`, `armory_shop_hud`, `rpg_bag`, `sci_fi_armory`, `boss_hud`, `item_card_hero`). All 9 pass `--audit` with 0 issues.
  - `draw.rs` + `img_decode.rs`: Crisp 2D compositor (parallelogram `skew_px`, studs/stripes/halftone/rainbow patterns, Robux coin emblem, 4-point star polygon, radial icon aura, rounded SDF frames, segmented bars, `radial` gauges, custom base64 PNG `image`, `pixel`/`bold` font) + `render_ui_animated_gif()`.
  - `roblox_script.rs` + `roblox_runtime.rs` + `src/roblox_cloud.rs`: Compact 1-Click Figma-to-Roblox Studio compiler (`mkBtn`/`mkTxt`/`mkImg`/`mkBar`/`addWatermark`/`addInnerRim`/`resolveImg` supporting bare numeric IDs, `rbxassetid://`, and `decal:<id>` via `InsertService:LoadAsset`; `Asset_*` attributes for dynamic tab icon swapping; `UIAnimator` with `TweenService`, hover/press/pulse/bob/shine, hotbar & toasts), **Live Auto-Sync Studio Plugin (`docs/MeshForgeUIImporter.luau`)**, animated `.rbxmx`, and **Roblox Open Cloud Assets API v1** auto-uploader (`ROBLOX_API_KEY` + `ROBLOX_CREATOR_ID`, content-hash cached).
  - `engine_export.rs`: Native **Godot 4 (`godot_ui.tscn`)** and **Unity UI Toolkit (`unity_ui.uxml` + `unity_ui.uss`)** exporters + 9-slice metadata in `atlas.json`.
  - `mod.rs`: Parallel multi-threaded icon rendering (`render_icon_rgba_alpha`), LRU icon cache (96 entries, keyed by preset/dsl + yaw/pitch), `render_ui_grid_png()`, `export_ui_pack_zip()`.
- **Interactive Figma-Style Studio (`ui/js/uimaker.js`, `ui/js/uimaker_canvas.js`, `ui/js/uimaker_chrome.js`, `ui/css/uimaker.css`)**:
  - Click **UI Maker** in the top bar of MeshForge Studio (`http://127.0.0.1:3131`).
  - **3-pane Figma workspace**: Left Chrome Editor (`Header`/`Tabs`/`Footer`) + Cards + Layers (with visibility toggle), Center live WYSIWYG artboard (drag with **8px snap** + **magenta smart alignment guides**, resize via corner handle, `Ctrl+Z/Y` undo/redo, arrow-key nudge, `Del`), Right inspector with theme/rarity swatches, `Canvas W/H`, `Radius`, `Yaw/Pitch`, `Font Style`, align (`L/CX/R/T/CY/B`), `HBox`/`VBox` auto-layout, `Z+`/`Z-`, and `+ Image` PNG upload.
  - **1:1 Reference Onion-Skin**: Click **Ref Overlay** to upload any screenshot (JPG/PNG), adjust opacity (`0-100%`), and toggle `Overlay` / `Diff 1:1` mode while dragging layers underneath.

## Built-In Templates & Themes
- **Templates**:
  - `food_store`: 1:1 Roblox Cartoon Food Simulator Store (Top Nav `Sell`/`Base`/`Buy`, cyan `Store` modal with 3D `shop_basket` + `cartoon_coin` + `+`/`X`, 2x2 `Apple`/`Bananas`/`Cookie`/`Blueberries` cards with 3D icons & bottom-left watermarks, interactive `Food`/`Swords`/`Boosts` tabs, 6-slot sword hotbar, bottom XP bar).
  - `roblox_store`: Roblox Simulator Store UI (wooden stud modal over cyan sky, golden `Store` header + 3D red basket + `Seeds`/`Gears`/`Sheckles`/`X` tabs, `Server Luck` 2x2 + animated `Rainbow Server Luck` card with 3D `lucky_clover` & Robux coin buy buttons, `Seeds` dark cards, `Gamepasses` bar).
  - `anime_inventory`: Anime Emerald Slanted Inventory UI (skewed yellow-lime `ANIME` comic ribbon + 4-point star, halftone emerald frame, `$` + lock + slanted `Search` box + crimson `X`, left 3D preview + stats + `Display`, 5x3+peek diagonal-striped 3D weapon grid, `Equip Best` & `Pick Up All`).
  - `armory_18`: Exact 6x3 Pixel Armory Grid (18 live voxel/pixel-art 3D weapons `#33`..`#390`).
  - `armory_shop_hud`: Full Game Shop screen (currency header + category tabs + 6x2 rarity cards + stat bars + `EQUIP`/`UPGRADE`).
  - `rpg_bag`: 4x2 Fantasy RPG Inventory with bronze frame, gold counter, rarity items & footer.
  - `sci_fi_armory`: 4x2 Cyber Loadout HUD with cyan frame & weapon telemetry.
  - `boss_hud`: 1280x720 In-Game Action HUD (HP/Shield/Ult bars, Wave/Score badge, 4 hotbar 3D weapon slots).
  - `item_card_hero`: 520x700 Hero Loot / Inspect Modal with giant 3D Ice Broadsword, `MYTHIC` badge, 3 stat bars & CTA buttons.
- **Themes** (`--theme <name>`):
  `roblox_sim` | `anime_emerald` | `pixel_armory` | `rpg_bronze` | `cyber_hud` | `tactical_dark` | `pastel_arcade` | `clean_pro`

## Zero-Manual-Luau Roblox UI Pipeline (Fix the Exporter, Never Patch by Hand!)
> **MANDATORY RULE (Token Efficiency & Single Source of Truth):**
> - **NEVER** write or hand-patch Roblox UI Luau inside Studio. Building a UI in MeshForge and then manually scripting/patching it in Roblox Studio defeats the entire purpose of MeshForge and wastes tokens.
> - **Always** author, preview (`-o preview.png`), and contrast-check (`--audit` -> `ok: true, issue_count: 0`) inside MeshForge, then run MeshForge's **raw unmodified** `.luau` output in Studio (or pull live with `docs/MeshForgeUIImporter.luau`).
> - **When anything fails in Studio QA/Playtest or feels manual/expensive**: Fix MeshForge's own exporter/runtime/CLI (`src/ui_maker/roblox_script.rs`, `roblox_runtime.rs`, `mod.rs`, `main.rs`, `mcp.rs`), rebuild (`cargo build --release`), re-export raw, and re-verify in Studio. Automate once, save tokens forever.

1. **Design, Render & Audit Locally First**: Author `ui-dsl`, JSON spec, or template (`food_store`, `roblox_store`, `anime_inventory`), render PNG/GIF, verify `--audit` returns 0 issues.
2. **Attach Real 3D Icon Assets Without Hand-Editing**:
   - **CLI (1-command raw output)**:
     ```powershell
     .\meshforge.exe ui-grid food_store --assets "food_apple=121482999237760,cartoon_sword=decal:75448754677463" --roblox docs/food_store_import.luau
     ```
     (`--assets` / `--assets-json` accept `k=id,k2=decal:123` or a JSON file/object; `decal:<id>` auto-resolves to real `Image` `rbxassetid://` via `InsertService:LoadAsset` inside Studio; `--roblox -` prints directly to stdout.)
   - **MCP**: `roblox_ui_export(template="food_store", assets='{"food_apple":"121482999237760"}', out_luau="food_store_import.luau", upload_assets=true)` (uploads icons if `ROBLOX_API_KEY` + `ROBLOX_CREATOR_ID` set, pushes `/api/ui/assets` + `/api/ui/roblox.luau` to `--live` so `MeshForgeUIImporter.luau` Auto-Sync refreshes Studio automatically).
   - **CLI Open Cloud**: `meshforge roblox-push food_store --out food_store_import.luau` (or upload single `.png`/`.glb`/`.fbx` via `meshforge roblox-push icon.png` or MCP `roblox_upload_asset`).
   - **HTTP**: `POST /api/ui/assets` (stores active preset->asset map), `GET/POST /api/ui/roblox.luau`, `GET/POST /api/ui/roblox.rbxmx`, `GET /api/ui/roblox-plugin.luau`, `GET /api/ui/version`, `POST /api/ui/preview.gif`.

## CLI, HTTP & MCP Usage
- **CLI**:
  ```powershell
  .\target\release\meshforge.exe ui-grid armory_18 -o armory.png --zip armory_pack.zip --cell 224
  .\target\release\meshforge.exe ui-grid armory_shop_hud --theme cyber_hud -o shop.png
  .\target\release\meshforge.exe ui-grid my_custom_ui.json -o custom.png --zip custom_pack.zip
  ```
- **HTTP API**:
  - `GET /api/ui/templates` (lists templates + themes + default spec) | `?name=armory_shop_hud`
  - `GET/POST /api/icon.png?preset=armory_263&res=224&yaw=0&pitch=0` (supports `?dsl=...` or POST body DSL; omit for live scene)
  - `GET /api/ui/render.png?template=armory_18&theme=pixel_armory&cols=6&cell=224`
  - `POST /api/ui/render.png` (body: `UiGridSpec` JSON -> PNG)
  - `POST /api/ui/export.zip` (body: `UiGridSpec` JSON -> `.zip` with `ui_sheet.png`, `icons/*.png`, `atlas.json`, `godot_ui.tscn`, `roblox_ui.rbxmx`, `unity_ui.uxml`, `unity_ui.uss`, `ui_spec.json`, `ui_preview.html`)
- **MCP Tool (`scene_ui_grid`)**:
  - Pass `template` (+ optional `theme`, `cols`, `cell`) OR full `spec_json` and `path` (`.png` or `.zip`).

## Freeform Figma Layer Schema (`UiGridSpec.layers`)
Every layer has `{ id, kind, visible, x, y, w, h, text, bg_top, bg_bot, border, fg, accent, cut_px, radius_px, value, font_scale, font_style, preset, dsl, yaw, pitch, image_b64, shadow }`:
- `panel`: Beveled or rounded (`radius_px`) gradient frame with optional chamfer (`cut_px`), drop shadow & top-left title.
- `button`: Glossy 3D CTA button (or rounded pill when `radius_px > 0`) with centered outlined text.
- `bar`: Segmented progress/stat bar (`value: 0.0..1.0`, `accent` fill color, left label).
- `radial`: Circular ring cooldown / HP / radar gauge (`value: 0.0..1.0`, 12 o'clock clockwise, centered text).
- `divider`: Crisp horizontal/vertical beveled separator line.
- `badge`: Compact chamfered or rounded pill with centered outlined text (`MYTHIC #263`).
- `text`: Crisp outlined `pixel` or `bold` (`font_style`) headline/label (`font_scale: 1..5`).
- `icon3d`: Live auto-framed transparent 3D model from `preset` or inline `dsl` with custom `yaw`/`pitch` orbit and drop shadow.
- `image`: Custom embedded PNG (`image_b64: "data:image/png;base64,..."`) decoded cleanly in pure Rust.

## Playbook: Recreating Any Game UI 1:1
1. Pick closest template (`armory_18`, `armory_shop_hud`, `boss_hud`, `item_card_hero`) and theme.
2. In Studio **UI Maker**, click **Ref Overlay** and load the target screenshot at ~45% opacity (`Diff 1:1` to verify exact alignment).
3. Match grid chrome (`Cols`, `Cell px`, `Gap`, `Cut px`, `Frame/Top/Bottom/Border` hex colors) and toggle `Header` / `Tabs` / `Footer`.
4. Add or drag freeform `panel`/`button`/`bar`/`badge`/`icon3d` layers with **Snap 8px** enabled.
5. For custom pixel-art 3D icons, author presets with `env icon`, `shade=unlit`, `bloom=0`, `outline=0.032..0.042`, `tex=px:...`, and consistent diagonal 3/4 camera framing.
6. Click **Save JSON** to persist the spec, **Render PNG** for crisp server-rendered output, or **Export Pack (.zip)** for Godot/Unreal/Roblox/Web atlases.
