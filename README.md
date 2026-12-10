<div align="center">

<img src="docs/banner.jpg" alt="MeshForge — 1.7 MB Pure-Rust 3D Studio, Figma-Style Game UI Maker, VFX & AI-Native Engine" width="100%" />

<br />

<img src="docs/logo.jpg" alt="MeshForge Logo" width="84" />

# MeshForge

### **The 1.7 MB Pure-Rust 3D Studio, Figma-Style Game UI Maker, Character Animation Engine & AI-Native Asset Forge.**

*Create beveled hard-surface props, SDF organic creatures, 2K procedural PBR materials, AAA layered VFX, rigged & blended character animations, pure-Rust animated GIFs/spritesheets, and full Game UI screens with live transparent 3D icons — exporting straight to **Godot 4, Unreal Engine 5, Unity & Roblox Studio** with **zero runtime dependencies** and **up to 99.98% fewer LLM tokens**.*

[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)](https://www.rust-lang.org/)
[![Single Binary](https://img.shields.io/badge/Single%20Binary-2.51%20MB-22d3ee)](#benchmarks)
[![RAM](https://img.shields.io/badge/Live%20RAM-~8%20MB-3ddc84)](#benchmarks)
[![Token Savings](https://img.shields.io/badge/LLM%20Tokens--99.98%25%20vs%20OBJ-f59e0b)](#token-economics--why-ai-agents-love-meshforge)
[![Engines](https://img.shields.io/badge/Export-Godot%204%20%7C%20UE5%20%7C%20Unity%20%7C%20Roblox-ff6600)](#multi-engine-game-export-godot-4--unreal-5--unity--roblox)
[![Presets](https://img.shields.io/badge/Presets-52%20Built--In-a855f7)](#visual-showcase)
[![MCP](https://img.shields.io/badge/MCP-25%20Tools%20JSON--RPC%202.0-e67e22)](#mcp-integration-14-ai-tools)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

[Token Savings](#-token-economics--why-ai-agents-love-meshforge) • [Game UI Maker](#1-figma-style-game-ui-maker--live-3d-icon-sheets) • [AI Superpowers](#2-ai-superpowers-pure-rust-gif89a--spritesheets) • [AAA VFX](#3-aaa-layered-vfx-studio) • [Rigging & Anims](#4-character-rigging-clip-blending-2-bone-ik--game-kits) • [Multi-Engine Export](#multi-engine-game-export-godot-4--unreal-5--unity--roblox) • [Quickstart](#quickstart) • [MCP](#mcp-integration-14-ai-tools)

</div>

---

## Token Economics — Why AI Agents Love MeshForge

Raw 3D formats (`.obj`, `.gltf`, Blender scripts) explode LLM context windows and fail silently with floating parts or broken framing. **MeshForge Micro-DSL** turns entire rigged, CSG-carved, PBR-textured, and UI-composed assets into a **single dense response** — cutting API token costs by **27x to 4,166x**:

| Real Scene (Measured via `meshforge.exe`) | MeshForge DSL | Equivalent Raw `.obj` | Tokens Saved | Compression |
| :--- | :---: | :---: | :---: | :---: |
| **3-Axis CSG Quantum Vault** (`preset csg_vault`) | **~176 tok** | ~733,177 tok | **`-99.98%`** `██████████` | **4,166x smaller** |
| **Cartoon Forest Diorama** (`preset forest`) | **~707 tok** | ~539,524 tok | **`-99.87%`** `██████████` | **763x smaller** |
| **45-Part Vanguard Mech** (`preset robot`) | **~719 tok** | ~358,383 tok | **`-99.80%`** `██████████` | **498x smaller** |
| **Lofted GT Supercar** (`preset car`) | **~1,064 tok** | ~313,786 tok | **`-99.66%`** `██████████` | **295x smaller** |
| **Parametric Sword** (`forge sword seed=77`) | **~307 tok** *(9-tok cmd!)* | ~48,319 tok | **`-99.36%`** `█████████▊` | **157x smaller** |
| **Rigged Lava Drake Boss** (`preset boss_dragon`) | **~1,006 tok** | ~76,183 tok | **`-98.68%`** `█████████▌` | **76x smaller** |
| **19-Bone Hero + Slash + VFX** (`preset hero_rig`) | **~1,670 tok** | ~44,529 tok *(no rig/VFX!)* | **`-96.25%`** `█████████▎` | **27x smaller** |
| **Pixel-Art Ice Broadsword** (`preset armory_263`) | **~299 tok** | ~4,923 tok | **`-93.93%`** `█████████ ` | **16x smaller** |

> **Closed-Loop AI Autonomy**: Combine the ~375-token `scene_spec` with `palette`, `snap`, `mirror_obj`, `ring_array`, `cam auto`, **`scene_audit`** (auto-detects floating parts, off-camera framing & Roblox 20k-tri limits), and **`scene_diff`** (quadrant-by-quadrant `TL/TR/BL/BR` visual comparison against any reference PNG) so AI agents self-correct until the render is 1:1.

---

## Visual Showcase

> **100% Pure Rust · 0 GPU · 0 Blender · 0 Figma · 0 External Assets.** Every UI screen, icon sheet, animated GIF, spritesheet, VFX flipbook, rigged character, PBR sphere, and path-traced render below was generated directly by `meshforge.exe`.

### 1. Figma-to-Roblox Zero-Slop Game UI Maker & 3D Icon Sheets

Design complete **Roblox Simulator stores, Anime slanted inventories, weapon armories, HUDs, and hero loot cards** with **real transparent-alpha 3D models**, Lego-stud & diagonal-stripe patterns, live rainbow spectrum animations, `skew_px` comic ribbons, and **1-Click Roblox Studio Import** (Command Bar `.luau` + **Live Auto-Sync Roblox Studio Plugin** + **Roblox Open Cloud Assets API v1** auto-uploader that injects live `rbxassetid://` URLs directly into responsive `ScreenGui` + `TweenService` `UIAnimator`!), plus **Godot 4 (`.tscn`)** and **Unity (`.uxml`/`.uss`)**:

| Roblox Simulator Store (`ui-grid roblox_store`) | Anime Emerald Inventory (`ui-grid anime_inventory`) |
| :---: | :---: |
| <img src="docs/demo-ui-roblox-store.png" width="440" alt="Roblox Simulator Store UI with 3D Clovers, Studs & Rainbow Card" /> | <img src="docs/demo-ui-anime-inventory.png" width="440" alt="Anime Emerald Slanted Inventory UI with 15 3D Icons" /> |
| *Wooden stud frame + 3D basket & clovers + animated Rainbow card + `TweenService` Luau* | *Skewed `ANIME` ribbon + halftone frame + 5x3 striped 3D slots + working `TextBox` search* |

| 6x3 Pixel Armory Grid (`ui-grid armory_18`) | Complete Armory Shop HUD (`ui-grid armory_shop_hud`) |
| :---: | :---: |
| <img src="docs/demo-ui-armory18.png" width="440" alt="6x3 Pixel Armory 3D Weapon Sheet" /> | <img src="docs/demo-ui-armory.png" width="440" alt="Armory Shop HUD with Currency, Tabs & Stat Bars" /> |
| *18 live voxel/pixel-art 3D weapons (`#33`–`#390`) with chamfered cards & alpha drop shadows* | *Currency pills + category tabs + rarity borders + segmented stat bars + `EQUIP`/`UPGRADE`* |

| In-Game Action HUD (`ui-grid boss_hud`) | Hero Loot Inspect Modal (`ui-grid item_card_hero`) |
| :---: | :---: |
| <img src="docs/demo-ui-boss-hud.png" width="520" alt="1280x720 In-Game Action Boss HUD" /> | <img src="docs/demo-ui-hero-card.png" width="275" alt="Hero Loot Card Modal with 3D Ice Broadsword" /> |
| *1280x720 HUD with HP/Shield/Ult bars, Wave/Score badge & 4 hotbar 3D slots* | *Freeform `panel` + `badge` + giant `icon3d` + stat `bar`s + glossy CTA `button`s* |

**1-Click Figma-to-Roblox Workflow (Zero Slop, 100% Responsive):**
```powershell
# 1) Generate responsive animated Roblox Studio Luau + Unified 4-in-1 Studio Bridge Plugin (.lua)
meshforge ui-grid roblox_store -o store.png --gif store.gif --roblox roblox_import.luau
meshforge roblox-plugin -o "$env:LOCALAPPDATA\Roblox\Plugins\MeshForgeStudioBridge.lua"

# 2) Auto-upload all 3D icons to Roblox Open Cloud Assets API v1 -> injects real rbxassetid:// URLs (hash-cached!)
$env:ROBLOX_API_KEY="..."; $env:ROBLOX_CREATOR_ID="12345678"
meshforge roblox-push roblox_store --out roblox_import.luau

# 3) Zero-manual-Luau 1-command compilers for R6/R15 Anim (8-corner ground Foot-Clamp), Layered VFX & EditableMesh 3D Models
meshforge roblox-anim  roblox_r6 dance -o anim.luau --target Noob
meshforge roblox-vfx   aura -o vfx.luau --texture decal:116586280307487
meshforge roblox-model sword -o sword.luau --name RunicSword --scale 0.85
```
- **Paste & Run**: Paste `roblox_import.luau` into **Roblox Studio -> Command Bar** -> spawns responsive `ScreenGui` (`UIAspectRatioConstraint` + `UISizeConstraint` + `UIStroke` + `UICorner` + `UIGradient` + Studs tile overlay) with embedded `LocalScript` `UIAnimator` (`TweenService` pop-in, hover spring, click squish, rainbow shimmer, bobbing icons, live Search filter & `StoreEvents`).
- **Unified 4-in-1 Roblox Studio Bridge Plugin (`MeshForgeStudioBridge.lua`)**: Drop `docs/MeshForgeStudioBridge.lua` (**`.lua` extension required** — Roblox Studio ignores `.luau` in local plugins) into `%LOCALAPPDATA%\Roblox\Plugins\` and restart Studio. Adds the branded **MeshForge** toolbar (`docs/meshforge_logo.png` -> `rbxassetid://102743370980034`) with 4 tabs (**UI**, **Anim**, **VFX**, **3D Model**) and **Live Auto-Sync: ON** polling `http://127.0.0.1:3131/api/roblox/version`!

### 2. AI Superpowers, Pure-Rust GIF89a & Animated Spritesheets

| 1-Line Parametric `forge` (`forge sword seed=77 style=gold_royal`) | 8-Frame Alpha Spritesheet (`meshforge spritesheet --preset hero_rig`) |
| :---: | :---: |
| <img src="docs/demo-forge-sword.png" width="380" alt="Seeded Parametric Royal Sword generated by forge command" /> | <img src="docs/demo-hero-spritesheet.png" width="460" alt="4x2 Transparent Animated Character Spritesheet" /> |
| *`palette gold_royal` + beveled parts + `snap` face-to-face + `cam auto hero` in 1 line* | *Parallel transparent-alpha animation sheet (or `--turntable` 360°) ready for 2D/iso games* |

### 3. AAA Layered VFX Studio *(Flowmap Distortion + Intervals + 3D Particles)*

| Inferno Fireball (`preset vfx_fireball`) | Action-RPG Slash (`preset vfx_slash`) | Arcane Portal (`preset vfx_portal`) |
| :---: | :---: | :---: |
| <img src="docs/demo-vfx-fireball.gif" width="290" alt="AAA Layered Fireball VFX" /> | <img src="docs/demo-vfx-slash.gif" width="290" alt="AAA Sword Slash VFX" /> | <img src="docs/demo-vfx-portal.gif" width="290" alt="AAA Arcane Portal VFX" /> |
| *Flowmap distortion + flames + 1.1s shockwave + 3D flame arcs* | *3D curved `vfx_arc` ribbon + alpha dissolve + HDR edge glow* | *Polar-UV vortex + Voronoi caustics + arcane halo ring* |

| Thunderstrike Storm (`preset vfx_lightning`) | Healing Sanctuary (`preset vfx_heal`) | 4x4 Engine Flipbook (`meshforge vfx`) |
| :---: | :---: | :---: |
| <img src="docs/demo-vfx-lightning.gif" width="290" alt="AAA Thunderstrike VFX" /> | <img src="docs/demo-vfx-heal.gif" width="290" alt="AAA Healing Sanctuary VFX" /> | <img src="docs/demo-vfx-flipbook.png" width="290" alt="4x4 VFX Flipbook Atlas" /> |
| *3D branching lightning bolts + interval shockwave + corona* | *Emerald-gold rune dome + light beam + spiral energy ribbons* | *16-frame additive spritesheet for Godot / UE5 / Roblox* |

### 4. Character Rigging, Clip Blending, 2-Bone IK & Game Kits

| Rigged Hero — Slash (`preset hero_rig`) | Rigged Hero — Walk (`anim_preset hero walk`) | Roblox R15 Cyber-Ninja (`preset roblox_r15`) |
| :---: | :---: | :---: |
| <img src="docs/demo-hero-rig.gif" width="290" alt="Rigged Hero Combat Slash" /> | <img src="docs/demo-hero-walk.gif" width="290" alt="Rigged Hero Walk Cycle" /> | <img src="docs/demo-roblox-r15.gif" width="290" alt="Roblox R15 Cyber-Ninja" /> |
| *19-bone humanoid + LBS skinning + attached blade + slash VFX* | *Catmull-Rom spline walk + glTF baked `skins` & `animations`* | *Exact 15 Roblox R15 bones + katana on `RightHand` + aura* |

| Lava Drake Boss (`preset boss_dragon`) | FPS Plasma Rifle (`preset sci_fi_rifle`) | Modular Dungeon Kit (`preset dungeon_kit`) |
| :---: | :---: | :---: |
| <img src="docs/demo-boss-dragon.gif" width="290" alt="Rigged Lava Drake Boss" /> | <img src="docs/demo-sci-fi-rifle.png" width="290" alt="FPS Plasma Rifle" /> | <img src="docs/demo-dungeon-kit.png" width="290" alt="Modular Fantasy Dungeon Kit" /> |
| *Quadruped SDF rig + native quadruped walk/run/attack + embers* | *Beveled chassis + holo-sight + `socket_muzzle` + flash* | *NavMesh floor + twin fire torches + morph loot chest* |

### 5. Pixel-Art `GL_NEAREST`, Physical Glass Refraction & Verlet Cloth

| Pixel-Art Plasma Cannon (`preset pixel_cannon`) | Refractive Mana Potion (`preset crystal_potion`) | Verlet Cloth Banner (`preset knight_banner`) |
| :---: | :---: | :---: |
| <img src="docs/demo-pixel-cannon.png" width="290" alt="Pixel-Art Triangular Plasma Cannon" /> | <img src="docs/demo-crystal-potion.png" width="290" alt="Path-Traced Refractive Crystal Mana Potion" /> | <img src="docs/demo-knight-banner.png" width="290" alt="Verlet Cloth Wind-Simulated Knight Banner" /> |
| *`px:` nearest-neighbor bitmaps + watertight `outline` ink + `env icon`* | *Snell dielectric glass (`tr=0.96 ior=1.5`) + thin-lens `dof` + glTF transmission* | *Verlet PBD `cloth` wind sim + cobble PBR + 3D embers* |

### 6. BVH Path-Traced Organic SDF, Catmull-Rom Lofting & BSP CSG

| SEAT Ibiza FR (`preset seat_ibiza`) | Lofted GT Supercar (`preset car`) | Stylized Cartoon Oak (`preset tree`) |
| :---: | :---: | :---: |
| <img src="docs/demo-seat-ibiza.png" width="290" alt="Path-Traced SEAT Ibiza FR 2021" /> | <img src="docs/demo-car.png" width="290" alt="Path-Traced GT Supercar" /> | <img src="docs/demo-tree.png" width="290" alt="Path-Traced Cartoon Oak" /> |
| *Bi-cubic smooth loft + `!` creases + LED DRLs + `2021 IFR` plate* | *Single Catmull-Rom loft monocoque + clearcoat lacquer* | *SDF Surface Nets roots/boughs + SSS canopy clouds* |

| Cartoon Forest Diorama (`preset forest`) | Vanguard Mech (`preset robot`) | Sanctuary Rotunda (`preset temple`) |
| :---: | :---: | :---: |
| <img src="docs/demo-forest.png" width="290" alt="Path-Traced Cartoon Forest" /> | <img src="docs/demo-robot.png" width="290" alt="Vanguard Mech" /> | <img src="docs/demo-temple.png" width="290" alt="Marble Temple" /> |
| *Oak + Sakura + Pine + mushrooms (`~707 tok`, **763x smaller**)* | *45 beveled parts (`~719 tok`, **498x smaller**)* | *Pantheon dome + capitals + golden astrolabe* |

| Recon Drone (`preset drone`) | Cyber-Ice Voxel Dragon (`preset voxel_dragon`) | 3-Axis CSG Quantum Vault (`preset csg_vault`) |
| :---: | :---: | :---: |
| <img src="docs/demo-drone.png" width="290" alt="Recon Drone" /> | <img src="docs/demo-voxel-dragon.png" width="290" alt="Path-Traced Cyber-Ice Crystal Voxel Dragon" /> | <img src="docs/demo-csg-sheet.png" width="290" alt="3-Axis Balanced-BSP CSG Quantum Vault 4-View Sheet" /> |
| *Catmull-Rom conduits + colored bounce lights* | *`join d_*` + face-culled `voxelize` + `voxcube` rim glow + mirror floor* | *Auto-framed 4-View AI Contact Sheet (`~176 tok`, **-99.98%**)* |

---

## Procedural PBR Texture Lab (22 Materials)

Built-in multithreaded procedural PBR texture generator (up to **2048x2048** Albedo, Tangent-Space Sobel Normal, Roughness & packed **ORM** maps) — zero external texture files needed:

<div align="center">
<img src="docs/demo-textures-sheet.png" width="840" alt="MeshForge 12-Sphere Procedural PBR Material Showcase" />
<br />
<em>22 tileable procedural PBR materials: <code>lava</code>, <code>ice</code>, <code>cobble</code>, <code>hex_armor</code>, <code>marble</code>, <code>brushed</code>, <code>carbon</code>, <code>scales</code>, <code>brick</code>, <code>wood</code>, <code>bark</code>, <code>foliage</code>, <code>circuit</code>, <code>rust</code>, <code>fabric</code>, <code>tiles</code>, <code>plaster</code>, <code>voronoi</code>, <code>grid</code>, <code>checker</code>, <code>stripes</code>, <code>noise</code> + inline <code>px:</code> pixel-art bitmaps.</em>
</div>

---

## Multi-Engine Game Export (Godot 4 | Unreal 5 | Unity | Roblox)

Export complete drop-in `.zip` bundles or hot-reload directly into your project folder via Studio **Sync** or `meshforge export-game` / `meshforge ui-grid --zip`:

| Capability | Godot 4 (`godot`) | Unreal Engine 5 (`unreal`) | Unity (`ui-grid`) | Roblox Studio (`roblox`) |
| :--- | :--- | :--- | :--- | :--- |
| **3D Mesh + Rig + Anims** | `.glb` (`skins`, baked `animations`, `weights`, `extras.events`) + LOD1/2 | `_LOD0/1/2.glb` (`skins`, Morph Targets, baked curves) | `.glb` standard glTF 2.0 | Auto-decimated `<=18k tris` `.glb` + `.obj` + R15 rig |
| **Native Collisions** | `-col`, `-convcol`, `-colonly`, `-navmesh` | Official `UBX_`, `UCX_`, `USP_` proxies | Convex/Mesh ready | `Anchored`/`CanCollide` + `Attachment` hitboxes |
| **Game UI Packs** | **`godot_ui.tscn`** (`Control`/`Panel`/`TextureRect`/`Button`/`ProgressBar`) | `ui_sheet.png` + `atlas.json` (9-slice) + icons | **`unity_ui.uxml` + `unity_ui.uss`** (UI Toolkit) | **`roblox_ui.rbxmx`** (`ScreenGui` + `Frame`/`TextButton`) |
| **AAA Layered VFX** | Native `shaders/*.gdshader` (HDR Emission) | `Materials/MF_*.hlsl` Custom Expression | `4x4` Flipbook PNG | `.rbxmx` `ParticleEmitter` (`Grid4x4`) + Luau |
| **PBR Texture Packing** | Packed `*_orm.png` (`R=AO, G=Rough, B=Metal`) | `T_*_D/N/ORM.png` (sRGB OFF) | Standard PBR PNGs | `SurfaceAppearance` (`Color`/`Normal`/`Rough`/`Metal`) |
| **Scene & Automation** | `.tscn` + `_controller.gd` + `Marker3D` + MultiMesh | `import_ue5.py` + `hism_instances.json` + Terrain | `atlas.json` + `ui_preview.html` | Drag-and-drop `.rbxmx` + `_Setup.luau` |

---

## Embedded Zero-Dep WebGL2 Desktop Studio

Double-click `meshforge.exe` (or run `./meshforge`) to launch the full-featured native desktop app (`~8 MB` RAM, 0 Electron/Node):

- **Real-Time 60 FPS WebGL2 Viewport**: 1024×1024 PCF soft directional shadows + studio shadow-catcher floor, `pbr`/`toon`/`unlit` + backface cel-ink `outline` shader parity, 32-bone GPU skinning, live 8-layer VFX shader, 3D physics particles & triangle budget indicator (`>20k Roblox` alert).
- **Direct 3D Manipulation**: Interactive draggable RGB axis gizmo, Blender `G`/`R`/`S` + `X`/`Y`/`Z` modal transforms, direct 3D bone picking, `Alt+Click` live 2-bone IK solver, exact Möller-Trumbore triangle-raycast **Symmetrical X Sculpting**, and **Drag & Drop** import (`.glb`, `.obj`, `.mforge`, `.json` UI specs).
- **Animation Dope Sheet & Curve Graph Editor**: Clickable keyframe diamonds & `AnimEvent` pins (right-click to delete), live X/Y/Z Curve Graph Editor, 3D **Onion Skinning** (`t-0.12s` / `t+0.12s`), `0.25x–2x` speed, `Loop`, `Auto-Key`, `Pose Mirror L->R`, **Clip Blending** (`upper_body`/`lower_body` masks), and 1-click **GIF** & **Spritesheet** export.
- **Figma-Style UI Maker**: Live WYSIWYG 3-pane workspace with 8 templates, 8 themes, 18 widgets, smart magenta snap guides, `HBox`/`VBox` auto-layout, Chrome block editor (`Header`/`Tabs`/`Footer`), `+ Radial` / `+ Image` (PNG) / `+ Text` (`pixel`/`bold`), per-card `Yaw`/`Pitch`, `Ctrl+Z/Y`, and 1:1 Reference Onion-Skin (`Overlay` / `Diff 1:1`).
- **Productivity & AI Tools**: Visual 3D Thumbnail Preset Gallery (52 presets + instant search), 1-click **`Forge`** parametric generator, **`Auto`** camera framing, **`AI Prompt`** clipboard copier (spec + live scene summary), local **`library/`** prefab manager, and automatic `localStorage` session recovery.

---

## Benchmarks

Measured on Windows x64 (`cargo build --release`, 3 minimal crates: `serde`, `serde_json`, `flate2`, **0 warnings**, **30/30 unit tests passing**):

| Metric | MeshForge | Typical Blender / Electron / Engine Stack |
| :--- | :---: | :---: |
| **Standalone Native Binary** | **2.51 MB** | 300 MB – 2+ GB |
| **Live Server RAM** | **~8 MB** | 500 MB – 4 GB |
| **720p 2x-SSAA GGX + SSAO + Bloom** | **~450 ms (CPU, 0 GPU)** | 10–45 s |
| **Pure-Rust Animated GIF89a (20f)** | **~1.1 s (0 ffmpeg)** | External ffmpeg / render queue |
| **Figma 18-Weapon 3D UI Sheet + ZIP** | **~1.4 s (parallel CPU)** | Manual Blender + Figma compositing |
| **3-Axis CSG Vault LLM Token Cost** | **~176 tokens** | ~733,177 tokens (`.obj`, **-99.98%**) |
| **45-Part Mech LLM Token Cost** | **~719 tokens** | ~358,383 tokens (`.obj`, **-99.80%**) |

---

## Quickstart

### Build from Source (Rust 1.75+)

```bash
git clone https://github.com/Davissss2/MeshForge.git
cd MeshForge
cargo build --release
cargo test
```

### 1. Launch the Embedded WebGL2 Desktop Studio

```bash
./target/release/meshforge
# Or headless HTTP/SSE server:
./target/release/meshforge ui --port 3131 --no-open
```

### 2. Compose Figma-Style Game UIs & Multi-Engine UI Packs

```bash
# Render 6x3 Armory Grid + full multi-engine UI Pack (.zip with Godot .tscn, Roblox .rbxmx, Unity .uxml/.uss & icons)
./target/release/meshforge ui-grid armory_shop_hud --theme cyber_hud -o shop.png --zip shop_pack.zip
./target/release/meshforge ui-grid boss_hud -o boss_hud.png
./target/release/meshforge ui-grid my_custom_ui.json -o custom.png --zip custom_pack.zip
```

### 3. Pure-Rust Animated GIFs, Spritesheets, Game Packs & Path Tracing

```bash
# Pure-Rust GIF89a animation loop & 360-degree turntable (0 ffmpeg)
./target/release/meshforge gif --preset hero_rig -o hero_loop.gif --res 360 --frames 20 --fps 15
./target/release/meshforge spritesheet --preset hero_rig -o hero_sheet.png --cols 4 --rows 2 --cell 192

# Parametric 1-line asset forge + BVH Path Trace
./target/release/meshforge exec "forge sword seed=77 style=gold_royal" -o sword.png -o sword.glb --res 720 --pathtrace --samples 40

# Complete engine asset packs (.zip or hot-reload folder)
./target/release/meshforge export-game godot  --preset hero_rig   -o hero_godot4.zip
./target/release/meshforge export-game unreal --preset hero_rig   -o hero_ue5.zip
./target/release/meshforge export-game roblox --preset roblox_r15 -o ninja_roblox.zip

# 4x4 AAA VFX flipbook & 2K procedural PBR texture maps
./target/release/meshforge vfx fireball -o fireball_flipbook.png --cols 4 --rows 4 --res 128
./target/release/meshforge tex "lava:#1a1418,#ff8811,s=3,b=0.85,res=1024" -o magma
```

---

## MCP Integration (14 AI Tools)

MeshForge speaks standard **Model Context Protocol (MCP) JSON-RPC 2.0 over stdio** (standalone headless OR live-synced to Desktop Studio with `--live`):

| Tool | Purpose |
| :--- | :--- |
| `scene_exec` | Batch-execute Micro-DSL (`forge`, `palette`, `snap`, `cam auto`, CSG, VFX, rigs, `clip_blend`, morph/cam keys) |
| `scene_state` | Compact ~80-token scene summary + optional reversible `.mforge` script |
| `scene_audit` | **Spatial AI self-check**: detects floating parts, out-of-frame objects, Roblox 20k-tri limits + exact fix commands |
| `scene_diff` | **1:1 Visual Diff**: compares reference PNG vs render (`similarity_pct`, RMSE & `TL/TR/BL/BR` quadrant diff) |
| `scene_ui_grid` | Compose Figma-style Game UI PNG or `.zip` pack (`godot_ui.tscn`, `roblox_ui.rbxmx`, `unity_ui.uxml/.uss`) |
| `scene_gif` | Render pure-Rust animated **GIF89a** loop or 360° turntable |
| `scene_spritesheet` | Render transparent-alpha animated **spritesheet** or 360° turntable PNG |
| `scene_render` | Render GGX + SSAO + Bloom PNG, 4-view contact sheet (`sheet: true`), or BVH Path Trace |
| `scene_vfx_flipbook` | Export any layered VFX stack or template as a 4x4/8x8 spritesheet PNG |
| `scene_texture` | Generate procedural 2K PBR maps and assign to materials or save PNGs |
| `scene_preset` | Load or list all **49 built-in parametric presets** |
| `scene_export` | Export `.glb` (baked curves, skins, morph weights, `extras.events`), `.obj`, `.stl`, or `.mforge` |
| `scene_export_game` | Export complete **Godot 4**, **Unreal Engine 5**, or **Roblox Studio** pack (`.zip` or live folder) |
| `scene_spec` | Fetch the ~375-token Micro-DSL cheatsheet for LLM context |

```json
{
  "mcpServers": {
    "meshforge": {
      "command": "/path/to/meshforge",
      "args": ["mcp", "--live", "127.0.0.1:3131"]
    }
  }
}
```
*(Omit `--live` for 100% standalone headless MCP mode.)*

---

## Micro-DSL Reference

<details>
<summary><b>Click to expand complete Micro-DSL cheatsheet (AI Superpowers, Modeling, CSG, PBR, VFX, Rigging, Clip Blending & Export)</b></summary>

```text
# 1. AI Superpowers (1-Line Palettes, Parametric Forge, Exact Face Snap, Symmetry & Auto-Framing)
palette cyber                          # creates p_main, p_sec, p_metal, p_dark, p_acc, p_glow
forge sword seed=77 style=gold_royal   # parametric sword|gun|shield|tower|tree
snap blade to guard top gap=-0.02      # exact AABB face-to-face attachment
mirror_obj wing_l wing_r x             # mirrors position & rotation across X/Y/Z
ring_array pillar 8 r=2.6 @0,1.2,0     # radial array oriented cleanly around circle
cam auto hero                          # auto-frames camera to scene bounds (hero|front|side|top|icon)

# 2. Primitives, SDF Organic Sculpting, Lofting & GLB/OBJ Import
rbox armor 1.2,0.9,0.8,0.1,3 @0,1.9,0 m=p_main
rcyl column 0.16,0.2,2.4,0.03,24 @2.1,1.8,0 m=p_metal
sdf monster "ell:0,1,0,0.4,0.5,0.3|s+0.1:sph:0,1.6,0,0.25" 42 m=scales
tube bolt 0,2.8,0;-0.2,2,0.1;0.2,1.2,-0.1;0,0.1,0 0.04 10 m=p_glow
import external_hero path/to/model.glb @0,0,0

# 3. CSG Booleans, Modifiers, Auto-LOD & Symmetrical Sculpting
bool sub block bore_z
ground all; stack roof on wall; align pillar wall z; scatter rock on terrain 24 7 0.6,1.4
mod mesh subdiv:1,0.35; mod mesh decimate:0.5; mod mesh uv:box,0.4
brush monster inflate @0.3,1.2,0.2 r=0.35 s=0.08 sym=x

# 4. Procedural PBR Materials (22 textures) & Inline Pixel-Art Bitmaps
mat magma #221618 r=0.55 m=0.1 e=#ff5500 ei=0.6 tex=lava:#1a1418,#ff8811,s=3,b=0.85
mat ice_mat #99e8ff r=0.12 cc=1.0 tex=ice:#1b6fa8,#dffaff,s=3,b=0.65
mat px_blade shade=unlit bloom=0 outline=0.036 tex=px:#07060d,#22f2ff,!#ffffff|0011/0121/1220

# 5. AAA Layered VFX & 3D Physics Particles
vfx fx template fireball
vfx fx add ring_hit ring blend=add c1=#ff4400 c2=#ffee88 dur=1.0 interval=1.5 erode=0.4 edge=1.2 i=2.5
vfx fx bind fx_mat
vfx_arc slash_mesh 0.6,1.8,220,30,36 @0,1.2,0 m=fx_mat
emitter sparks_1 burst @0,1.2,0 count=56 interval=1.2 life=1.0 speed=2.8 grav=-4.0 c1=#ffee88 c2=#ff3300

# 6. Character Rigging, Clip Blending, 2-Bone IK, Morph & Camera Keyframe Tracks
rig hero r15 h=1.8 @0,0,0
rig hero root_motion
bind hero_body hero smooth=4.8
attach sword hero:RightHand
collider hero_body capsule; collider sword hitbox
socket socket_blade_tip @0,-0.9,0 parent=hero:RightHand
morph hero_body power_up inflate 0.06
ik hero RightHand @-0.3,1.45,0.5
anim_preset hero walk; anim_preset hero slash
clip_blend run_slash walk slash mask=upper_body w=1.0
pose hero mirror l2r
event slash 0.48 hitbox_on sword
key hero:Head rot 0.5 0,25,0 ease=spline
key hero_body morph:power_up 0.5 1.0
key cam pos 0 0,1.6,4; key cam pos 1.2 2.2,1.8,3.6
```

</details>

---

## AI Agent Skills (Built-In Repo Documentation)

Modular progressive-disclosure skills under `.agents/` let AI coding agents extend MeshForge accurately with minimal context tokens:

- [`.agents/rules/meshforge-core.md`](.agents/rules/meshforge-core.md) — Core invariants, build/render commands, and skill routing
- [`.agents/skills/meshforge-architecture/SKILL.md`](.agents/skills/meshforge-architecture/SKILL.md) — Rust module map, caches, binary protocol, extension checklists
- [`.agents/skills/meshforge-dsl-modeling/SKILL.md`](.agents/skills/meshforge-dsl-modeling/SKILL.md) — SDF sculpting, Catmull-Rom lofting, BSDF tuning, AI superpowers & preset authoring
- [`.agents/skills/meshforge-ui-maker/SKILL.md`](.agents/skills/meshforge-ui-maker/SKILL.md) — Figma-style Game UI Maker, 3D icon sheets, radial/image layers, Godot/Roblox/Unity export
- [`.agents/skills/meshforge-rendering-qa/SKILL.md`](.agents/skills/meshforge-rendering-qa/SKILL.md) — Dual CPU renderers, WebGL2 PCF shadows, visual QA playbook
- [`.agents/skills/meshforge-mcp-cli/SKILL.md`](.agents/skills/meshforge-mcp-cli/SKILL.md) — CLI flags (`gif`, `spritesheet`, `ui-grid`), HTTP/SSE endpoints, 14 MCP tools & exporters

---

## License

MIT License — see [LICENSE](LICENSE).
