<div align="center">

<img src="docs/banner.jpg" alt="MeshForge — Pure-Rust AI-Native 3D Studio, Watertight Solid CSG, Anime VFX Director & Game UI Maker" width="100%" />

<br /><br />

<img src="docs/logo.jpg" alt="MeshForge Emblem" width="88" />

# MeshForge

### **Pure-Rust AI-Native 3D Engine: Watertight Solid CSG · Voxel Sculpting · Anime VFX · Rigging & Mocap · Game UI Maker.**

*Build watertight hard-surface solids (`f64` CSG + semantic selectors), AAA voxel dioramas, Sakuga anime VFX timelines, BVH-retargeted rigs with lip-sync, 2K procedural PBR textures, and Figma-style Game UIs with live 3D icons — exporting straight to **Roblox Studio, Godot 4, Unreal Engine 5 & Unity** from **one standalone Rust binary** with **zero GPU, zero Blender, zero Figma, and up to 99.98% fewer LLM tokens**.*

[![Rust](https://img.shields.io/badge/Rust-2021-f97316?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Zero Deps](https://img.shields.io/badge/Runtime-0%20GPU%20%C2%B7%200%20Blender%20%C2%B7%200%20Node-06b6d4?style=flat-square)](#why-meshforge)
[![Solid Kernel](https://img.shields.io/badge/Kernel-f64%20Watertight%20CSG-8b5cf6?style=flat-square)](#1-watertight-solid-modeling-f64-csg--craftsmanship-lint)
[![MCP Native](https://img.shields.io/badge/MCP-JSON--RPC%202.0%20Stdio-f59e0b?style=flat-square)](#ai-agent--mcp-integration)
[![Tests](https://img.shields.io/badge/Tests-51%2F51%20Passing-22c55e?style=flat-square)](#quickstart)
[![License: MIT](https://img.shields.io/badge/License-MIT-3b82f6?style=flat-square)](LICENSE)

[Solid CAD & CSG](#1-watertight-solid-modeling-f64-csg--craftsmanship-lint) · [Voxel Dioramas](#2-aaa-voxel-sculpting--anime-dioramas) · [Anime VFX & Roblox Skills](#3-anime-vfx-director--11-roblox-skill-compiler) · [Game UI Maker](#4-figma-style-game-ui-maker--3d-icon-sheets) · [Rigging, Mocap & Kits](#5-character-rigging-bvh-mocap-lip-sync--game-kits) · [Path Tracing & PBR](#6-bvh-path-tracing-sdf--2k-procedural-pbr) · [MCP & Numeric QA](#ai-agent--mcp-integration) · [Quickstart](#quickstart)

</div>

---

## Everything Below Was Generated 100% Pure-Rust — No GPU, No Blender, No Figma, No ffmpeg

| Watertight `f64` CSG & Solid CAD | AAA Voxel Sculpt & Volumetric VFX | 1:1 Live Anime Skill VFX (GIF89a) | Game UI + Live Transparent 3D Icons |
| :---: | :---: | :---: | :---: |
| <img src="docs/demo-solid-cad.png" width="220" alt="Path-Traced Watertight Solid CAD & f64 Batch CSG Showcase" /> | <img src="docs/demo-gojo-voxel.png" width="220" alt="AAA Voxel Gojo Hollow Purple Diorama" /> | <img src="docs/demo-gojo-hollow-purple.gif" width="220" alt="Hollow Purple Anime VFX GIF" /> | <img src="docs/demo-ui-anime-inventory.png" width="220" alt="Anime Slanted Inventory UI with 3D Icons" /> |
| *`WT=ok NM=0 B=0` · `g=5` flange · `bevel vertical` · `shell` · `inset` · `face_mat`* | *Micro-beveled `vox_merge` + volumetric voxel orbs, splines & plumes* | *R6 poses + `cam_fov` + `impact_frame` + `<250`-line Polaris Luau* | *Scale-only Roblox `ScreenGui` · Godot `.tscn` · Unity `.uxml/.uss`* |

---

## Why MeshForge?

Traditional 3D tools (Blender `bpy`, Maya, Figma) were built for humans clicking a GPU viewport — they eat gigabytes of RAM, blow up LLM context windows, and fail silently with non-manifold geometry or floating parts. **MeshForge is engineered from scratch in Rust for AI agents and indie/Roblox game studios:**

| Capability | Typical Stack (Blender + Figma + ffmpeg + Manual Scripting) | **MeshForge (Single Rust Binary)** |
| :--- | :--- | :--- |
| **3D Solid Modeling & CSG** | Fragile integer vertex indices (`faces[14]`), silent holes | **Semantic selectors** (`vertical`, `top_rim`, `top`, `bevel`), **`f64` localized CSG** with T-junction healing & `--strict` rollback |
| **Spatial & Quality Verification** | Burn multimodal vision tokens guessing if parts collide or float | **`<2 ms` JSON numeric truth**: `query craft`, `query invariants`, `query section`, `query clearance`, `query ray`, `assert` |
| **LLM Token Efficiency** | 50,000–4,000,000 tokens for `.obj` or verbose `bpy` scripts | **176–1,600 Micro-DSL tokens** (`-96%` to `-99.98%`) + delta-first MCP responses |
| **Anime VFX & Roblox Skills** | Hours of Studio trial-and-error + external GIF/ffmpeg pipeline | **8 1-line `fx_anime` templates**, pure-Rust 24fps GIF89a, 4x2 QA filmstrips, **1:1 `<250`-line Polaris `--!strict` Luau** |
| **Game UI + 3D Icons** | Render icons in Blender → assemble in Figma → recode in Luau | **1 command**: live transparent 3D icons + Scale-only Roblox `ScreenGui` / Godot `.tscn` / Unity `.uxml` |
| **Rigging, Mocap & Exports** | Heavy DCC pipeline to convert `.bvh`, skin, bake & export FBX | Native **`.bvh` mocap import**, **ARKit-15 text lip-sync**, **DQS/FABRIK IK**, **Binary FBX 7.4** + multi-material `.glb`/`.obj`/`.stl` |

---

## Visual Showcase & Runnable Examples

### 1. Watertight Solid Modeling, `f64` CSG & Craftsmanship Lint

Author precision hard-surface props, enclosures, weapons, and mechanical assemblies using **semantic edge/face selectors** (`vertical`, `top_rim`, `top`, `sides`, `bevel`), **double-precision (`f64`) batch CSG with automatic T-junction healing**, **multi-material per face (`face_mat`)**, **`_` local helper cutters** (auto-excluded from renders/exports), and **declarative `assert` contracts**:

<div align="center">
<img src="docs/demo-solid-cad.png" width="840" alt="MeshForge Path-Traced Watertight Solid Modeling & f64 Batch CSG Showcase" />
<br />
<em>9/9 watertight solids (<code>WT=ok NM=0 B=0</code>) rendered via MeshForge's built-in CPU BVH Path Tracer: 5-hole batch-cut steel flange (<code>genus=5</code>), vertical-beveled hollow teal enclosure with gold bevel <code>face_mat</code>, recessed glowing cyan console (<code>inset</code>), hollow ceramic mug + <code>arc_tube</code> handle, helical titanium <code>thread</code> bolt, and untwisted square-to-circle copper <code>loft</code> on a gold <code>pipe</code> collar.</em>
</div>

```text
# 1) Brushed-steel 5-hole mounting flange (f64 batch CSG + reusable `_` local cutters -> exact genus=5!)
box flange 2.4,0.28,1.3 @-2.4,0.14,-0.8 m=steel
cyl _center 0.28,0.8 @-2.4,0.14,-0.8; cyl _bolt 0.14,0.8 @-2.4,0.14,-0.8
bool sub flange _center strict=1
bool sub flange _bolt at=-0.85,0,-0.35|-0.85,0,0.35|0.85,0,-0.35|0.85,0,0.35 strict=1
assert watertight flange; assert section_loops flange y 0.14 >= 6

# 2) Selective vertical bevel + watertight open-top hollow shell + per-face gold trim
box enclosure 2.0,0.92,1.38 @0.25,0.46,-0.75 m=teal
bevel enclosure vertical 0.18 3; shell enclosure 0.11 open_top; face_mat enclosure bevel gold

# 3) Recessed glowing sci-fi console + helical threaded bolt + untwisted square-to-circle loft
box console 1.55,0.74,1.02 @0.2,0.37,1.15 m=steel
bevel console vertical 0.12 3; inset console top 0.18 -0.075
face_mat console top screen; face_mat console bevel gold
thread bolt_shank 0.19,0.26,0.12,6,32 @-1.85,0.64,1.15 m=titanium
pipe collar 0.48,0.34,0.22,36 @2.25,0.11,1.15 m=gold
```

```bash
# Build strictly (auto-rollbacks on any broken mesh), run craftsmanship critic, and export PNG + multi-material GLB
meshforge exec --strict --critique -i assembly.mforge -o preview.png -o assembly.glb --res 960 --pathtrace --samples 48
meshforge query craft -i assembly.mforge          # Exact BVH contact graph + thin-wall / non-manifold / floating-shell lint
meshforge query invariants all -i assembly.mforge # WT=ok NM=0 B=0 genus volume surface_area per part (<2 ms)
```

---

### 2. AAA Voxel Sculpting & Anime Dioramas

Combine unified micro-beveled multi-color voxelization (`vox_merge ... bevel=0.052 ao=0.60`), 2D heraldic emblem stamping (`vox_stamp`), parametric `macro`/`repeat`/`rand()` loops, `mirror_group` symmetry, and 1-line **Volumetric Voxel VFX** (`vfx_vox_orb`, `vfx_vox_spiral`, `vfx_vox_plume`, `vfx_vox_debris`):

| Gojo Satoru — Hollow Purple | Yuji Itadori — Black Flash | Therizinosaurus Lich Warden | Cyber-Ice Voxel Dragon |
| :---: | :---: | :---: | :---: |
| <img src="docs/demo-gojo-voxel.png" width="215" alt="Gojo Satoru Hollow Purple Voxel Diorama" /> | <img src="docs/demo-yuji-black-flash.png" width="215" alt="Yuji Itadori Black Flash Voxel Diorama" /> | <img src="docs/demo-lich-warden-hero.png" width="215" alt="Therizinosaurus Lich Warden Boss Sculpt" /> | <img src="docs/demo-voxel-dragon.png" width="215" alt="Path-Traced Cyber-Ice Crystal Voxel Dragon" /> |
| *`preset gojo_voxel` · `env void_purple` + HDR bloom* | *`vox_hair` + `anime_head` + `vfx_black_flash`* | *`preset lich_warden` · 3-ammonite halo + `mirror_group`* | *`preset voxel_dragon` · BVH path-traced crystal* |

```bash
meshforge exec "preset gojo_voxel" -o gojo.png -o gojo.fbx -o gojo.glb --res 768 --square
meshforge exec "preset lich_warden" -o lich.png -o lich.glb --res 960
```

---

### 3. Anime VFX Director & 1:1 Roblox Skill Compiler

Choreograph complete combat abilities — R6/R15 poses, additive & dark-ink Sakuga VFX primitives, `cam_fov` punches, `cam_shake`, B&W `impact_frame` flashes, `hitstop`, and `sfx` cues — verify via 24fps GIF89a or marker-pinned 4x2 filmstrips, and compile **1:1 to a `<250`-line Polaris `--!strict` Luau module**:

| Hollow Purple (`vfx_orb` + `vfx_beam` + `impact_frame`) | Reversal Red (`vfx_ribbon` + `vfx_ring` + `vfx_burst`) |
| :---: | :---: |
| <img src="docs/demo-gojo-hollow-purple.gif" width="420" alt="Gojo Hollow Purple Anime VFX" /> | <img src="docs/demo-gojo-reversal-red.gif" width="420" alt="Gojo Reversal Red Anime VFX" /> |

| Lapse Blue (`blend=alpha` ink tears + vortex) | Unlimited Void (Domain Expansion Dome) |
| :---: | :---: |
| <img src="docs/demo-gojo-lapse-blue.gif" width="420" alt="Gojo Lapse Blue Anime VFX" /> | <img src="docs/demo-gojo-unlimited-void.gif" width="420" alt="Gojo Unlimited Void Domain VFX" /> |

| Inferno Fireball (`vfx_fireball`) | Action-RPG Slash (`vfx_slash`) | Arcane Portal (`vfx_portal`) | 4x4 Sakuga Flipbook (`meshforge vfx`) |
| :---: | :---: | :---: | :---: |
| <img src="docs/demo-vfx-fireball.gif" width="215" alt="Fireball VFX" /> | <img src="docs/demo-vfx-slash.gif" width="215" alt="Slash VFX" /> | <img src="docs/demo-vfx-portal.gif" width="215" alt="Portal VFX" /> | <img src="docs/demo-vfx-flipbook.png" width="215" alt="4x4 VFX Flipbook Atlas" /> |

```text
# Spawn a full multi-phase Hollow Purple skill on Roblox R6 in 2 lines:
preset roblox_r6_studs
fx_anime hollow_purple hp c1=#9b4dff c2=#ff2255 scale=1.0 t_fire=0.45 parent=@r6:RightHand
```

---

### 4. Figma-Style Game UI Maker & 3D Icon Sheets

Compose complete **Roblox Simulator shops, Anime slanted inventories, weapon armories, Boss HUDs, and hero loot cards** with **live transparent-alpha 3D icons**, Scale-only vector styling, and **1-command export** to **Roblox Studio (`.luau` / `.rbxmx` + Open Cloud auto-upload)**, **Godot 4 (`.tscn`)**, and **Unity (`.uxml` / `.uss`)**:

| Roblox Simulator Store (`roblox_store`) | Anime Emerald Inventory (`anime_inventory`) |
| :---: | :---: |
| <img src="docs/demo-ui-roblox-store.png" width="420" alt="Roblox Simulator Store UI" /> | <img src="docs/demo-ui-anime-inventory.png" width="420" alt="Anime Emerald Inventory UI" /> |

| 18-Weapon 3D Armory Grid (`armory_18`) | Action Boss HUD (`boss_hud`) |
| :---: | :---: |
| <img src="docs/demo-ui-armory18.png" width="420" alt="18-Weapon 3D Armory Grid" /> | <img src="docs/demo-ui-boss-hud.png" width="420" alt="In-Game Action Boss HUD" /> |

```bash
meshforge ui-grid anime_inventory -o inv.png --roblox AnimeInventory.luau
meshforge ui-grid armory_shop_hud --theme cyber_hud -o shop.png --zip shop_pack.zip
```

---

### 5. Character Rigging, BVH Mocap, Lip-Sync & Game Kits

- **Full Skeleton & Animation Engine**: Humanoid, Roblox R6/R15, Mixamo, Quadruped & Dragon rigs · DQS/LBS + Voxel-Heat skinning · 2-bone & FABRIK IK + spring bones · **Native `.bvh` mocap import & auto-retargeting** · **Text-to-ARKit15 lip-sync** · **Space Switching (`space_switch`)** · **Bone-driven corrective morph drivers (`driver`)**.
- **Direct Engine Export**: Autodesk-validated **Binary FBX 7.4** (`-Z` front, zero Blender), hierarchical instanced **`.glb`** (with `skins`, `animations`, morph `targets` & multi-material primitives), and one-command packs for **Roblox, Godot 4, Unreal 5 & Unity**.

| Rigged Hero Slash (`hero_rig`) | Roblox R15 Cyber-Ninja (`roblox_r15`) | Lava Drake Boss (`boss_dragon`) |
| :---: | :---: | :---: |
| <img src="docs/demo-hero-rig.gif" width="280" alt="Rigged Hero Slash" /> | <img src="docs/demo-roblox-r15.gif" width="280" alt="Roblox R15 Cyber-Ninja" /> | <img src="docs/demo-boss-dragon.gif" width="280" alt="Rigged Lava Drake Boss" /> |

| FPS Plasma Rifle (`sci_fi_rifle`) | 1-Line `forge katana` | Modular Dungeon Kit (`dungeon_kit`) |
| :---: | :---: | :---: |
| <img src="docs/demo-sci-fi-rifle.png" width="280" alt="FPS Plasma Rifle" /> | <img src="docs/demo-forge-katana.png" width="280" alt="Seeded Parametric Cyber Katana" /> | <img src="docs/demo-dungeon-kit.png" width="280" alt="Modular Fantasy Dungeon Kit" /> |

```text
# Retarget external mocap, attach weapon dynamically mid-clip, and generate dialogue lip-sync in 3 lines:
import_bvh hero walk_clip assets/cmu_walk.bvh scale=auto fps=30
space_switch sword 0.45 hero:hand_r keep=1
lipsync head_mesh intro "Forged in pure Rust!" t0=0.0 dur=2.0 amp=0.85 blink=1
```

---

### 6. BVH Path Tracing, SDF Organic Sculpting, 3D Fur/Moss & 2K Procedural PBR

Dual CPU renderers (fast GGX + SSAO + Bloom rasterizer AND **SAH-BVH Monte Carlo Path Tracer** with albedo-demodulated À-Trous denoiser, dielectric refraction, clearcoat, sheen, iridescence & SSS), **organic SDF sculpting + procedural 3D `fur_coat` / `moss_coat` + multi-leaf botanical `foliage`**, **23 tileable procedural PBR materials** (`tex=fur`, `bark`, `brick`, etc.) up to 2048px, and **11 diagnostic AOV modes** (`wire`, `normal`, `depth`, `uv`, `clay`, `id`, `skeleton` X-ray):

<div align="center">
<img src="docs/demo-jungle-gorilla.png" width="840" alt="Path-Traced Organic SDF Jungle Titan Gorilla with 3D Fur, Moss & Rainforest Canopy" />
<br />
<em>100% pure-Rust non-voxel organic creature & environment (263,560 triangles, ~3,791 DSL tokens): smooth SDF gorilla body/head/5-finger hands + <code>fur_coat</code> (7,650 curved 3D hair locks) + patchy <code>moss_coat</code> + multi-leaf botanical <code>foliage</code> + stepped mossy temple waterfall, rendered with MeshForge's CPU BVH Path Tracer (40 spp, zero GPU / zero Blender).</em>
</div>

<br />

| Refractive Mana Potion | Lofted GT Supercar | SDF Stylized Oak | Verlet Cloth Banner |
| :---: | :---: | :---: | :---: |
| <img src="docs/demo-crystal-potion.png" width="215" alt="Refractive Crystal Mana Potion" /> | <img src="docs/demo-car.png" width="215" alt="Path-Traced GT Supercar" /> | <img src="docs/demo-tree.png" width="215" alt="SDF Stylized Cartoon Oak" /> | <img src="docs/demo-knight-banner.png" width="215" alt="Verlet Cloth Banner" /> |

<div align="center">
<img src="docs/demo-textures-sheet.png" width="840" alt="MeshForge Procedural PBR Texture Lab" />
<br />
<em>22 tileable procedural PBR materials (Albedo + Tangent-Space Normal + Roughness + packed ORM) + <code>pbr_from_albedo</code> to turn any single PNG into full PBR maps in &lt;0.2s.</em>
</div>

---

## AI Agent & MCP Integration

MeshForge speaks standard **MCP JSON-RPC 2.0 over stdio** and pairs it with **`<2 ms` numeric introspection** so agents verify contacts, clearances, watertightness, cross-sections, and bone poses *before* spending multimodal vision tokens:

```json
{
  "mcpServers": {
    "meshforge": {
      "command": "/path/to/meshforge.exe",
      "args": ["mcp", "--profile", "core"]
    }
  }
}
```

- **1-Turn Fused Execution**: `scene_exec({ dsl, atomic: true, summary: "delta", critique: true, out: ["preview.png", "asset.glb"] })` builds, checks craftsmanship, renders, and exports in a **single tool call**.
- **Numeric Truth (`spatial_query` / `meshforge query`)**: `ray`, `clearance`, `contacts`, `bones`, `stats`, `invariants`, `section`, `craft`, and dry-run `lint`.
- **Diagnostic Visual QA**: `--aov id` (Cryptomatte object masks), `--aov skeleton` (X-ray rig + IK + COM plumb-line), `--qa-sheet` (6-panel turnaround), and `meshforge qa-diff render.png ref.png`.

### Token Economics (Measured on Real Scenes)

| Scene | MeshForge Micro-DSL | Equivalent Raw `.obj` | Tokens Saved |
| :--- | :---: | :---: | :---: |
| **3-Axis CSG Quantum Vault** (`preset csg_vault`) | **~176 tok** | ~733,177 tok | **`-99.98%` (4,166x)** |
| **Lich Warden Boss Sculpt** (`preset lich_warden`) | **~3,707 tok** | ~4,743,244 tok | **`-99.92%` (1,280x)** |
| **Jungle Titan Gorilla Diorama** (`demo-jungle-gorilla.png`) | **~3,791 tok** | ~2,745,468 tok | **`-99.86%` (724x)** |
| **Cartoon Forest Diorama** (`preset forest`) | **~707 tok** | ~539,524 tok | **`-99.87%` (763x)** |
| **45-Part Vanguard Mech** (`preset robot`) | **~719 tok** | ~358,383 tok | **`-99.80%` (498x)** |
| **6-Part Solid CAD Showcase** (`demo-solid-cad.png`) | **~372 tok** | ~81,675 tok | **`-99.54%` (220x)** |

---

## Multi-Engine Game Export

| Engine | Ready-to-Import Output |
| :--- | :--- |
| **Roblox Studio & Polaris** | Binary **FBX 7.4** (`-Z` front), `<250`-line `--!strict` `Skill.Play`, `VfxPack.luau`, Scale-only `ScreenGui`, `AssetIds.luau` Open Cloud auto-upload, `MeshForgeStudioBridge.lua` |
| **Godot 4** | `.glb` (skins, baked anims, morphs, multi-material) + `-col`/`-convcol` collisions + packed ORM + `.gdshader` + `godot_ui.tscn` |
| **Unreal Engine 5** | `_LOD0/1/2.glb` + `UBX_`/`UCX_`/`USP_` collision hulls + `T_*_D/N/ORM.png` + `MF_*.hlsl` + `import_ue5.py` |
| **Unity** | Standard `.glb` + `4x4` VFX flipbooks + `unity_ui.uxml` / `.uss` UI Toolkit |

---

## Quickstart

### Build from Source (Rust 1.75+ · Only 3 Minimal Crates: `serde`, `serde_json`, `flate2`)

```bash
git clone https://github.com/Davissss2/MeshForge.git
cd MeshForge
cargo build --release
cargo test
```

### 5 Commands to Try Right Now

```bash
# 1) Watertight solid enclosure with selective bevel + hollow shell + multi-material GLB & PNG
./target/release/meshforge exec --strict "mat body #243447 r=0.3 m=0.7; mat gold #e4b64c r=0.2 m=0.95; box enc 2,1,1.4 @0,0.5,0 m=body; bevel enc vertical 0.18 3; shell enc 0.1 open_top; face_mat enc bevel gold; assert watertight enc" -o enc.png -o enc.glb --res 720

# 2) AAA Voxel Gojo Hollow Purple render + Binary FBX 7.4
./target/release/meshforge exec "preset gojo_voxel" -o gojo.png -o gojo.fbx --res 768 --square

# 3) 24fps pure-Rust animated GIF + 4x4 Sakuga VFX flipbook (0 ffmpeg)
./target/release/meshforge gif --preset hero_rig -o hero.gif --res 360 --frames 24 --fps 24
./target/release/meshforge vfx lightning -o bolt_4x4.png --cols 4 --rows 4 --res 128

# 4) Figma-style Game UI + Roblox Studio Luau importer
./target/release/meshforge ui-grid anime_inventory -o inv.png --roblox AnimeInventory.luau

# 5) Complete multi-engine game bundle (roblox | godot | unreal)
./target/release/meshforge export-game godot --preset hero_rig -o hero_godot4.zip
```

---

<details>
<summary><b>Full Micro-DSL Cheatsheet (Solid Modeling, CSG, Voxel, Anime VFX, Rigging, Mocap & UI)</b></summary>

```text
# 1. Watertight Solid Modeling, Selectors, f64 Batch CSG & Assertions
box plate 4,0.4,2 @0,0.2,0; cyl _hole 0.25,1 @0,0.2,0
bool sub plate _hole at=-1.2,0,-0.5|-1.2,0,0.5|1.2,0,-0.5|1.2,0,0.5 strict=1
bevel box1 vertical|top_rim|bottom_rim|outer_rim|sharp 0.15 3
shell box1 0.10 open_top|front|bottom|none
inset box1 top|front|sides 0.15 -0.08
face_extrude box1 top 0.30
bisect box1 y|0;1;0 0.0 [keep_pos]
face_mat box1 top|sides|bevel <mat|#hex>
pipe p1 0.5,0.35,1.0,32; arc_tube h1 0.3,0.3,-85,85,0.06; thread t1 0.2,0.28,0.14,6
extrude2d e1 "-1,-1;1,-1;1,1;-1,1" 0.3 holes="-0.4,-0.4;0.4,-0.4;0.4,0.4;-0.4,0.4"
text3d lbl "FORGE" 0.5 0.12
assert watertight all; assert grounded all 0.0; assert clearance a b >= 0.01; assert section_loops plate y 0.2 >= 5

# 2. Macros with Defaults, Loops & Deterministic rand(i, seed)
macro peg id,r=0.2,h=0.6 { cyl $id $r,$h @0,$h*0.5,0 }
repeat 12 i { box p_$i 0.2,0.2,0.2 @rand($i,1)*4-2,0.1,rand($i,2)*4-2 }

# 3. Voxel Sculpting & Volumetric Voxel VFX
vox_merge hero g_* cell=0.045 ao=0.60 jitter=0.14 solid=1 greedy=0 bevel=0.052
vox_stamp shield front "G=#eab01e" "..GGG..|.G...G.|..GGG.." pad=0.1
vfx_vox_orb orb r=0.25 vox=0.032 c1=#ffffff c2=#df58ff c3=#6812ff @0,2,0
vfx_vox_spiral arc pts="-1.5,2,0|0,3,-0.5|1.5,2.5,0" w=0.06 flat=0.35

# 4. Anime VFX Timeline & Roblox R6/R15 Compilation
preset roblox_r6_studs
fx_anime hollow_purple hp c1=#9b4dff c2=#ff2255 scale=1 t_fire=0.45 parent=@r6:RightHand
cam_fov 0.42 56 0.08 expo_out; hitstop 0.42 0.06 scale=0.05
event main 0.42 impact_frame #ffffff,0.065; event main 0.42 cam_shake 0.55

# 5. Rigging, BVH Mocap, ARKit-15 Lip-Sync, Space Switching & Drivers
rig hero humanoid|r6|r15|mixamo|quadruped|dragon h=1.8
import_bvh hero walk assets/walk.bvh scale=auto fps=30
lipsync head_mesh talk "Hello world!" t0=0 dur=2.0 amp=0.85 blink=1
space_switch sword 0.4 hero:hand_r keep=1
driver bicep morph:bulge from hero:upper_arm_r rx min=0 max=90 w0=0 w1=1
```

</details>

---

## Built-In AI Agent Skills

Modular progressive-disclosure guides under [`.agents/`](.agents/):

- [`meshforge-core.md`](.agents/rules/meshforge-core.md) — Core invariants, headless-only policy & QA mandate
- [`meshforge-ai-first`](.agents/skills/meshforge-ai-first/SKILL.md) — AI-First vision, numeric-before-vision QA & parity roadmap
- [`meshforge-architecture`](.agents/skills/meshforge-architecture/SKILL.md) — Rust module map, caches & modification checklists
- [`meshforge-dsl-modeling`](.agents/skills/meshforge-dsl-modeling/SKILL.md) — Solid modeling, SDF, lofting, CSG & BSDF tuning
- [`meshforge-ui-maker`](.agents/skills/meshforge-ui-maker/SKILL.md) — Figma-style Game UI Maker & 3D icon sheets
- [`meshforge-rendering-qa`](.agents/skills/meshforge-rendering-qa/SKILL.md) — Dual CPU renderers, AOVs & visual QA workflow
- [`meshforge-mcp-cli`](.agents/skills/meshforge-mcp-cli/SKILL.md) — CLI flags, MCP JSON-RPC tools & game exporters

---

## License

MIT License — see [LICENSE](LICENSE).
