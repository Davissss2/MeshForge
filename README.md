<div align="center">

<img src="docs/banner.jpg" alt="MeshForge — 3.44 MB Pure-Rust 3D Studio, Anime VFX Director, Game UI Maker & AI-Native Asset Forge" width="100%" />

<br />

<img src="docs/logo.jpg" alt="MeshForge Logo" width="84" />

# MeshForge

### **Pure-Rust 3D Studio, Anime VFX Director, 1:1 Roblox Skill Compiler & Figma-Style Game UI Maker.**

*Author beveled hard-surface props, SDF organic creatures, 2K procedural PBR materials, Sakuga anime VFX timelines, rigged R6/R15 animations, pure-Rust animated GIFs/filmstrips, Binary FBX 7.4 meshes, and full Game UI screens with live transparent 3D icons — exporting directly to **Roblox Studio (Polaris `--!strict` + Open Cloud), Godot 4, Unreal Engine 5 & Unity** from a single **3.44 MB** native binary with **zero external runtime dependencies** and **up to 99.98% fewer LLM tokens**.*

[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)](https://www.rust-lang.org/)
[![Single Binary](https://img.shields.io/badge/Single%20Binary-3.4%20MB-22d3ee)](#benchmarks)
[![Live RAM](https://img.shields.io/badge/Live%20RAM-~8%20MB-3ddc84)](#benchmarks)
[![MCP](https://img.shields.io/badge/MCP-35%20Tools%20(-57%25%20Tokens)-e67e22)](#mcp-integration-35-ai-tools)
[![Presets](https://img.shields.io/badge/Presets-63%20Built--In-a855f7)](#visual-showcase)
[![Tests](https://img.shields.io/badge/Tests-46%2F46%20Passing-22c55e)](#benchmarks)
[![Token Savings](https://img.shields.io/badge/LLM%20Tokens--99.98%25%20vs%20OBJ-f59e0b)](#token-economics--why-ai-agents-love-meshforge)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

[Voxel Sculpting & Gojo Hollow Purple](#1-aaa-voxel-sculpting--volumetric-voxel-vfx-gojo-hollow-purple--lich-warden) · [Anime VFX & Roblox Skills](#2-anime-vfx-director--11-roblox-skill-compiler) · [Game UI Maker](#3-figma-to-roblox-zero-slop-game-ui-maker--3d-icon-sheets) · [Procedural VFX](#4-aaa-layered-vfx-studio--flipbooks) · [Rigging & Kits](#5-character-rigging-binary-fbx-74--game-kits) · [SDF & Path Tracing](#6-pixel-art-refraction-cloth-sdf--bvh-path-tracing) · [Multi-Engine Export](#multi-engine-game-export-roblox--godot-4--unreal-5--unity) · [35 MCP Tools](#mcp-integration-35-ai-tools) · [Quickstart](#quickstart)

</div>

---

## Architecture at a Glance

| Pillar | What MeshForge Replaces | Standalone Output |
| :--- | :--- | :--- |
| **Anime VFX Director & 1:1 Skill Compiler** | Manual Roblox Studio VFX scripting, trial-and-error timing, external GIF/video tools | `<250`-line Polaris `--!strict` `Skill.Play`, dark-bg bloom GIF89a (24-30fps), marker-pinned `dual_view` filmstrips, `scene_vfx_audit`, `prep_vfx` |
| **3D Modeling, SDF, CSG & Binary FBX 7.4** | Blender for Roblox MeshPart exports, manual UV unwrap & normal baking | Autodesk-validated Binary FBX 7.4 (`merge_meshes`, `-Z` front, `16B` footer), `.glb`, `.obj`, `.stl`, 1024px `pbr_from_albedo`, Open Cloud auto-upload |
| **Figma-Style Game UI Maker** | Figma + Blender icon renders + manual Luau UI layout | Scale-only Roblox `ScreenGui` + `UIAnimator` + `AssetIds.luau` merge, Godot `.tscn`, Unity `.uxml/.uss`, `prep_icons` |
| **AI-Native Closed-Loop MCP Server** | Fragile blind code generation without visual or spatial verification | 35 JSON-RPC 2.0 MCP tools, `.mf` project persistence (`scene_save`/`scene_load`), `units studs`, named R6/R15 sockets (`@r6:RightHand`), `scene_audit`, `scene_diff` |

---

## Visual Showcase

> **100% Pure Rust · 0 GPU · 0 Blender · 0 Figma · 0 Python · 0 ffmpeg.** Every boss turnaround, animated GIF, timestamped filmstrip, UI screen, VFX flipbook, rigged character, PBR sphere, and path-traced render below was generated directly by `meshforge.exe`.

### 1. AAA Voxel Sculpting & Volumetric Voxel VFX (`Gojo Hollow Purple` & `Lich Warden`)

Combine unified micro-beveled multi-color voxelization (**`vox_merge ... greedy=0 bevel=0.055`**), 2D emblem stamping (**`vox_stamp`**), parametric **`macro`/`repeat`/`let`** sculpting, **`mirror_group`** symmetry, pitch-black **`env void_purple`** with IGN-dithered 4-level HDR bloom, and 4 single-command procedural **Volumetric Voxel VFX primitives** (**`vfx_vox_orb`**, **`vfx_vox_spiral`** with Catmull-Rom `pts=`, **`vfx_vox_plume`** with `rz=`, **`vfx_vox_debris`** with `z_max=`) + Particle Engine 2.0 (`orient=frame|cube`) to build **1:1 AAA anime voxel dioramas and boss sculpts** in ~1,100 compact DSL tokens (**`-99.97%` vs `4.18M` OBJ tokens**):

| Gojo Satoru — Hollow Purple (`preset gojo_voxel`, 768x768) | Therizinosaurus Lich Warden (`preset lich_warden`) | Multi-Color Voxel Knight (`preset royal_knight`) |
| :---: | :---: | :---: |
| <img src="docs/demo-gojo-voxel.png" width="290" alt="AAA Voxel Gojo Satoru Hollow Purple Diorama rendered headlessly in MeshForge" /> | <img src="docs/demo-lich-warden-hero.png" width="290" alt="Therizinosaurus Lich Warden Hero 3/4 View rendered in MeshForge" /> | <img src="docs/demo-royal-knight.png" width="290" alt="Multi-Color Voxel Royal Knight with Stamped Golden Heraldic Lion Crest" /> |
| *Micro-beveled `vox_merge` + porous `vfx_vox_orb` + spline `vfx_vox_spiral` + `vfx_vox_plume` + `env void_purple`* | *3-ammonite fossil halo + antler crown + crimson eyes + triple scythe claws* | *`vox_merge` 4-corner Voxel AO + `vox_stamp` heraldic lion + auto ColorMap bake* |

**1-Line Volumetric Voxel VFX & Micro-Beveled Sculpting (`preset gojo_voxel`):**
```text
env void_purple
# Unified per-cube micro-bevel + 4-corner Voxel AO + sRGB-linearized dark charcoal uniform & craggy cliff pedestal
vox_merge gojo_hero g_* cell=0.045 ao=0.60 jitter=0.14 solid=1 greedy=0 bevel=0.052 r=0.58 m=0.18
# Porous Hollow Purple voxel lattice core + Catmull-Rom spline ribbons + volumetric back flame + tilted rock slabs
vfx_vox_orb    hollow_orb  r=0.25 vox=0.032 c1=#ffffff c2=#df58ff c3=#6812ff density=0.36 motes=24 @-0.98,3.04,0.44 ei=1.54
vfx_vox_spiral swirl_slash pts="0.54,2.52,-0.42|1.50,2.22,-0.08|1.68,1.76,0.22|0.04,1.46,0.52|-1.68,0.98,0.18" w=0.040 flat=0.32 blend=add o=0.72 ei=0.92
vfx_vox_plume  back_plume  r=1.58 rz=0.34 h=2.32 vox=0.052 c1=#ffffff c2=#e258ff c3=#6214e4 @0.02,0.68,-0.88 ei=1.42
vfx_vox_debris float_rocks count=10 r0=1.28 r1=2.04 h0=0.88 h1=2.88 z_max=0.16 vox=0.054 c1=#423664 c2=#100c1c
emitter vox_frames sparks @-1.68,2.40,-0.35 shape=sphere rad=0.72 count=9 size=0.036,0.018 c1=#ffffff c2=#de60ff c3=#7016ff orient=frame i=3.0
```

```powershell
# Headless 768x768 1:1 Gojo Hollow Purple render + Binary FBX 7.4 / GLB export (zero browser/ports!)
meshforge exec "preset gojo_voxel" -o docs/demo-gojo-voxel.png --res 768 --square
meshforge exec "preset lich_warden" -o lich_hero.png -o lich_warden.fbx -o lich_warden.glb --res 960
```

**Key Micro-DSL Techniques Behind `preset lich_warden` & `preset royal_knight` (Macros + Math + Emblem Stamping):**
```text
# 1) Parametric macro + trig loop builds all 3 segmented spiral ammonites on the floating halo
macro ammonite id,cx,cy,cz,sc {
  pivot ${id} @${cx},${cy},${cz} parent=halo
  repeat 20 k {
    let a = $k * 0.56; let rr = (0.036 + $k * 0.0132) * $sc; let sz = (0.042 + $k * 0.0060) * $sc
    rbox bn_${id}_${k} $sz,$sz*0.84,$sz*1.10,0.010,2 @$rr*cos($a),$rr*sin($a),0 r=0,0,$a*57.3 m=bone parent=${id}
  }
}
call ammonite am_top 0 1.24 0.04 0.90; call ammonite am_l -0.96 0.62 0.04 0.72; call ammonite am_r 0.96 0.62 0.04 0.72

# 2) Mirror entire articulated sub-hierarchies (pauldrons, 3-claw scythes, shredded robes, legs) in 1 line
mirror_group sh_l sh_r x; mirror_group arm_l arm_r x; mirror_group skirt_l skirt_r x; mirror_group leg_l leg_r x

# 3) Multi-color unified voxelization (4-corner Voxel AO + per-face atlas UV) & 2D heraldic emblem stamping
vox_merge royal_shield s_* cell=0.036 ao=0.46 jitter=0.02
vox_stamp royal_shield front "G=#eab01e,C=#4ef4ff" "....GGGGG....|...GG.GGG..G.|..GG..GGGG.GG|.....GGCCGGG.|....GGGCCGG..|...GG..GGGG.." pad=0.11
```

```powershell
# Render 960px 3-view turnaround + export Binary FBX 7.4 & GLB in 1 command each
meshforge exec "preset lich_warden" -o lich_hero.png -o lich_warden.fbx -o lich_warden.glb --res 960
meshforge exec "preset lich_warden; cam @0,2.65,9.2 -> 0,2.50,0 fov=38" -o lich_front.png --res 960
meshforge exec "preset lich_warden; cam @-9.2,2.60,-0.45 -> 0,2.45,-0.35 fov=38" -o lich_side.png --res 960
```

---

### 2. Anime VFX Director & 1:1 Roblox Skill Compiler

Direct complete anime combat abilities (R6/R15 pose clips + Sakuga VFX primitives + `cam_fov` punches + `cam_shake` + `impact_frame` B&W flashes + `hitstop` + `sfx` cues) inside MeshForge, audit timing and alpha cleanliness automatically, preview at 24-30fps GIF89a or `dual_view` filmstrip, and compile **1:1** to a compressed **`<250`-line Polaris `--!strict` Luau module** with live bone `Attachment` parenting and automatic HRP-to-feet ground parity.

| Hollow Purple (`vfx_orb` + `vfx_lightning` + `vfx_beam` + `impact_frame`) | Reversal Red (`vfx_ribbon` + `vfx_ring` + `vfx_burst` + `cam_fov`) |
| :---: | :---: |
| <img src="docs/demo-gojo-hollow-purple.gif" width="430" alt="Gojo Hollow Purple Anime VFX Preview rendered in MeshForge" /> | <img src="docs/demo-gojo-reversal-red.gif" width="430" alt="Gojo Reversal Red Anime VFX Preview rendered in MeshForge" /> |
| *Live R6 pose + orb core/halo + branching arcs + dark VFX bloom + B&W impact flash* | *Orbiting additive/ink ribbons + hollow textured shockwave ring + VelocityParallel sparks* |

| Lapse Blue (`blend=alpha` ink tears + spiral ribbons + `vfx_orb`) | Unlimited Void (`vfx_dome` + horizon rings + domain expansion) |
| :---: | :---: |
| <img src="docs/demo-gojo-lapse-blue.gif" width="430" alt="Gojo Lapse Blue Anime VFX Preview rendered in MeshForge" /> | <img src="docs/demo-gojo-unlimited-void.gif" width="430" alt="Gojo Unlimited Void Domain Expansion VFX Preview rendered in MeshForge" /> |
| *True additive vs dark-ink alpha contrast + bone-socketed vortex + FOV punch* | *Expanding domain dome + glowing ground horizon + synced R6 hand-sign timeline* |

| 4x2 Timestamped AI QA Filmstrip — Hollow Purple | 4x2 Timestamped AI QA Filmstrip — Reversal Red |
| :---: | :---: |
| <img src="docs/demo-gojo-hollow-purple-filmstrip.png" width="430" alt="Hollow Purple 4x2 Timestamped Filmstrip with Marker Burn-In" /> | <img src="docs/demo-gojo-reversal-red-filmstrip.png" width="430" alt="Reversal Red 4x2 Timestamped Filmstrip with Marker Burn-In" /> |
| *Auto-pins `impact_frame` & combat markers into grid with A-Z badge burn-in* | *Supports `dual_view=true`, `camera="hero_3q\|auto_bounds"`, 2-stud grid & `ref_image` cell 0* |

**Example 1 — 8 Built-In 1-Line Anime Skills (`hollow_purple`, `awakening_aura`, `mach_beam`, `black_flash`, `domain_horizon`, `spatial_tear`, `charge_orb`, `slash_combo`):**
```text
# Gojo Hollow Purple (convergence orbs -> purple plasma beam -> shockwave + impact frame + FOV punch + auto baseFov restore)
preset roblox_r6_studs
fx_anime hollow_purple hp c1=#9b4dff c2=#ff2255 scale=1.0 t_start=0.0 t_fire=0.45 parent=@r6:RightHand
scene_save assets/skills/HollowPurple.mf

# Shonen Awakening Aura (matte PBR levitating debris rocks + upward energy ribbons + ground cracks + aura dome)
preset roblox_r6_studs
fx_anime awakening_aura ssj c1=#ffd23f c2=#ff6b00 scale=1.15 t_start=0.0 t_fire=0.35 parent=@r6:Feet
scene_save assets/skills/AwakeningAura.mf
```

**Example 2 — Custom Multi-Phase Skill with Poses, `units studs`, `@r6:RightHand` & Matte PBR Debris:**
```text
preset roblox_r6_studs
import_poses r6_noob ReversalRed '[{"t":0,"bones":{"Torso":[0,-20,0],"RightArm":[-45,0,0]}},{"t":0.42,"bones":{"Torso":[0,25,0],"RightArm":[-115,0,0]},"events":[{"name":"FIRE","value":"1"}]},{"t":0.9,"bones":{"Torso":[0,5,0],"RightArm":[-80,0,0]}}]'
fx_anime mach_beam red c1=#ff1e3c c2=#090810 scale=1.0 t_start=0.0 t_fire=0.42 parent=@r6:RightHand tex_ribbon=rbxassetid://123456 tex_ring=rbxassetid://789012
vfx_debris red_rocks count=10 r=2.0 speed=11.0 size=0.5 color=#34303c
key red_rocks opacity 0 0 step; key red_rocks opacity 0.42 1.0 expo_out
scene_save assets/skills/ReversalRed.mf
```

**Example 3 — 1-Click Sprite Prep, Audit, Filmstrip & Compressed Polaris Skill Export (MCP / JSON-RPC):**
```json
// 1) Clean Nano Banana VFX sprite (luma_alpha or chroma), feather borders, upload to Open Cloud & update AssetIds.luau
{ "name": "prep_vfx", "arguments": { "path": "raw_ring.png", "grid": "1x1", "mode": "luma_alpha", "feather": 2, "upload": true, "polaris_root": "./my-game" } }

// 2) Pre-export audit: checks leaked_at_t0, dangling_key_target, impact_frame_sync, overdraw, pose sync & 1x1/4x4 sprites
{ "name": "scene_vfx_audit", "arguments": { "samples": 12, "workspace_root": "./my-game" } }

// 3) Render 4x2 QA filmstrip with anime reference in cell 0, marker burn-in, dark VFX bloom & 2-stud grid
{ "name": "scene_filmstrip", "arguments": { "path": "preview_red.png", "camera": "hero_3q", "bg": "#0a0b10", "grid": true, "include_markers": true, "ref_image": "refs/gojo_red.png" } }

// 4) Render 24fps GIF synced with cam_fov, cam_shake & impact_frame B&W flash
{ "name": "scene_gif", "arguments": { "path": "preview_red.gif", "width": 360, "height": 270, "frames": 24, "fps": 24, "camera": "hero_3q", "bg": "#0a0b10", "grid": true } }

// 5) Compile 1:1 Polaris --!strict Skill.Play (<250 lines, HRP->feet origin parity, live bone Attachments, VFX FBX meshes)
{ "name": "roblox_skill_export", "arguments": { "name": "ReversalRed", "polaris_root": "./my-game", "fps": 20, "origin_mode": "hrp", "split_data": false, "export_vfx_meshes": true } }
```

**Iterative Editing in 2 Lines (No Re-Sending 60-Line DSL):**
```text
scene_load assets/skills/ReversalRed.mf
key red_beam width 0.42 2.4 back_out; scene_save assets/skills/ReversalRed.mf
```

---

### 3. Figma-to-Roblox Zero-Slop Game UI Maker & 3D Icon Sheets

Compose complete **Roblox Simulator stores, Anime slanted inventories, weapon armories, Boss HUDs, and hero loot modals** with **real transparent-alpha 3D models**, Scale-only vector chrome (`UICorner`, `UIGradient`, `UIStroke` ScaledSize), diagonal-stripe & stud patterns, `skew_px` comic ribbons, **`prep_icons`** (JPEG/WebP/PNG cutout + auto-crop + Open Cloud upload + safe `AssetIds.luau` merge), and **1-Click Export** to **Roblox Studio (`.luau` + `.rbxmx` + Studio Bridge Plugin)**, **Godot 4 (`.tscn`)**, and **Unity (`.uxml`/`.uss`)**.

| Roblox Simulator Store (`ui-grid roblox_store`) | Anime Emerald Inventory (`ui-grid anime_inventory`) |
| :---: | :---: |
| <img src="docs/demo-ui-roblox-store.png" width="440" alt="Roblox Simulator Store UI with 3D Clovers, Studs & Rainbow Card" /> | <img src="docs/demo-ui-anime-inventory.png" width="440" alt="Anime Emerald Slanted Inventory UI with 15 3D Icons" /> |
| *Wooden stud frame + 3D basket & clovers + animated Rainbow card + `TweenService` Luau* | *Skewed `ANIME` ribbon + halftone frame + 5x3 striped 3D slots + live `TextBox` search* |

| 6x3 Pixel Armory Grid (`ui-grid armory_18`) | Complete Armory Shop HUD (`ui-grid armory_shop_hud`) |
| :---: | :---: |
| <img src="docs/demo-ui-armory18.png" width="440" alt="6x3 Pixel Armory 3D Weapon Sheet" /> | <img src="docs/demo-ui-armory.png" width="440" alt="Armory Shop HUD with Currency, Tabs & Stat Bars" /> |
| *18 live voxel/pixel-art 3D weapons (`#33`–`#390`) with chamfered cards & alpha drop shadows* | *Currency pills + category tabs + rarity borders + segmented stat bars + `EQUIP`/`UPGRADE`* |

| In-Game Action HUD (`ui-grid boss_hud`) | Hero Loot Inspect Modal (`ui-grid item_card_hero`) |
| :---: | :---: |
| <img src="docs/demo-ui-boss-hud.png" width="520" alt="1280x720 In-Game Action Boss HUD" /> | <img src="docs/demo-ui-hero-card.png" width="275" alt="Hero Loot Card Modal with 3D Ice Broadsword" /> |
| *1280x720 HUD with HP/Shield/Ult bars, Wave/Score badge & 4 hotbar 3D slots* | *Freeform `panel` + `badge` + giant `icon3d` + stat `bar`s + glossy CTA `button`s* |

```powershell
# Responsive animated Roblox Studio Luau + Unified 4-in-1 Studio Bridge Plugin (.lua)
meshforge ui-grid roblox_store -o store.png --gif store.gif --roblox roblox_import.luau
meshforge roblox-plugin -o "$env:LOCALAPPDATA\Roblox\Plugins\MeshForgeStudioBridge.lua"

# Auto-upload all 3D icons via Roblox Open Cloud Assets API v1 (auto-loads .env + SHA-256 hash cache)
meshforge roblox-push roblox_store --out roblox_import.luau
```

**Custom Anime Combat HUD in 7 Lines (`ui-dsl` -> Scale-Only Roblox `ScreenGui`):**
```text
canvas 1280 720
theme anime_emerald
panel hud 24 20 380 96 title="SORCERER LV.99"
bar hp 42 54 344 18 val=0.86 text="HP 860 / 1000"
bar ce 42 82 344 16 val=0.64 text="CURSED ENERGY 64%"
slot sk1 450 612 88 88 preset=vfx_fireball rarity=legendary label="[Z] RED"
slot sk2 552 612 88 88 preset=vfx_portal   rarity=mythic    label="[X] PURPLE"
```
```powershell
meshforge ui-dsl -f anime_hud.uidsl -o anime_hud.png --roblox AnimeHud.luau
```

---

### 4. AAA Layered VFX Engine 2.0 & Flipbooks

Powered by **isotropic 2D Perlin/curl gradient noise**, **6 built-in `anime_*` flipbook templates** (`anime_ribbon`, `anime_ring`, `anime_bolt`, `anime_slash`, `anime_dome`, `anime_smoke`), **Particle Engine 2.0** (`c3`, `attractor`, `drag`, `stretch`, `orient=vel|star|smoke|shard|ground|cube|frame`, `size_curve=pop|bell|pulse`), vertex-color tip fades, depth-sorted alpha/additive VFX with chroma-preserving 4-level HDR bloom + IGN dithering, and 16/16 guaranteed active frames (`style=anime_sakuga`) exported directly into Polaris `VfxPack.luau` + `AssetIds.luau`.

| Inferno Fireball (`preset vfx_fireball`) | Action-RPG Slash (`preset vfx_slash`) | Arcane Portal (`preset vfx_portal`) |
| :---: | :---: | :---: |
| <img src="docs/demo-vfx-fireball.gif" width="290" alt="AAA Layered Fireball VFX" /> | <img src="docs/demo-vfx-slash.gif" width="290" alt="AAA Sword Slash VFX" /> | <img src="docs/demo-vfx-portal.gif" width="290" alt="AAA Arcane Portal VFX" /> |
| *Flowmap distortion + flames + 1.1s shockwave + 3D flame arcs* | *3D curved `vfx_arc` ribbon + alpha dissolve + HDR edge glow* | *Polar-UV vortex + Voronoi caustics + arcane halo ring* |

| Thunderstrike Storm (`preset vfx_lightning`) | Healing Sanctuary (`preset vfx_heal`) | 4x4 Sakuga Flipbook (`meshforge vfx`) |
| :---: | :---: | :---: |
| <img src="docs/demo-vfx-lightning.gif" width="290" alt="AAA Thunderstrike VFX" /> | <img src="docs/demo-vfx-heal.gif" width="290" alt="AAA Healing Sanctuary VFX" /> | <img src="docs/demo-vfx-flipbook.png" width="290" alt="4x4 VFX Flipbook Atlas" /> |
| *3D branching lightning bolts + clean shockwave + corona* | *Emerald-gold rune dome + light beam + spiral energy ribbons* | *16/16 active neutral-RGBA spritesheet for Roblox / Godot / UE5* |

---

### 5. Character Rigging, Binary FBX 7.4 & Game Kits

- **Autodesk-Validated Binary FBX 7.4**: `merge_meshes=true`, Transform Apply, Roblox `-Z` forward / `+Y` up baking, exact 16-byte aligned footer + `FileId`/`SceneInfo`/`PropertyTemplate`/`Edges`/`Takes` — uploads directly to Roblox Open Cloud v1 with **zero Blender required**.
- **R6/R15 `C0` Rotation Fallback & Batch Export**: `roblox_anim_export` embeds static `R6_C0_ROT` / `R15_C0_ROT` tables for `dest="replicated"` / Polaris modules and supports `clips_batch` to install N clips + markers (`Hit`/`Cast`/`TrailOn`) in 1 execution.
- **Ghost Reference Fitting (`ref_rig`)**: Load semi-transparent non-exportable `ref_rig roblox_r6|roblox_r15` while modeling hair (`hair_lock`), helmets, armor, or weapons to get exact Roblox `offsetCF` relative to `Head`/`Torso`/`Right Arm`.

| Rigged Hero — Slash (`preset hero_rig`) | Rigged Hero — Walk (`anim_preset hero walk`) | Roblox R15 Cyber-Ninja (`preset roblox_r15`) |
| :---: | :---: | :---: |
| <img src="docs/demo-hero-rig.gif" width="290" alt="Rigged Hero Combat Slash" /> | <img src="docs/demo-hero-walk.gif" width="290" alt="Rigged Hero Walk Cycle" /> | <img src="docs/demo-roblox-r15.gif" width="290" alt="Roblox R15 Cyber-Ninja" /> |
| *19-bone humanoid + LBS/DQS skinning + attached blade + slash VFX* | *Catmull-Rom spline walk + glTF baked `skins` & `animations`* | *Exact 15 Roblox R15 bones + `@r15:RightHand` socket + katana* |

| Lava Drake Boss (`preset boss_dragon`) | FPS Plasma Rifle (`preset sci_fi_rifle`) | Modular Dungeon Kit (`preset dungeon_kit`) |
| :---: | :---: | :---: |
| <img src="docs/demo-boss-dragon.gif" width="290" alt="Rigged Lava Drake Boss" /> | <img src="docs/demo-sci-fi-rifle.png" width="290" alt="FPS Plasma Rifle" /> | <img src="docs/demo-dungeon-kit.png" width="290" alt="Modular Fantasy Dungeon Kit" /> |
| *Quadruped SDF rig + native walk/run/attack + embers* | *Beveled chassis + holo-sight + `socket_muzzle` + flash* | *NavMesh floor + twin fire torches + morph loot chest* |

| 1-Line `forge katana` (`forge katana seed=77 style=cyber`) | 1-Line `forge sword` (`forge sword seed=77 style=gold_royal`) | 8-Frame Alpha Spritesheet (`meshforge spritesheet`) |
| :---: | :---: | :---: |
| <img src="docs/demo-forge-katana.png" width="290" alt="Seeded Parametric Cyber Katana 4-View Sheet" /> | <img src="docs/demo-forge-sword.png" width="290" alt="Seeded Parametric Royal Sword" /> | <img src="docs/demo-hero-spritesheet.png" width="290" alt="4x2 Transparent Animated Character Spritesheet" /> |
| *Curved shinogi blade + hamon + tsuba + diamond tsuka -> FBX 7.4* | *`palette gold_royal` + beveled parts + `snap` face-to-face* | *Parallel transparent-alpha animation or `--turntable` 360° sheet* |

**1:1 Roblox R6 Anime Hair / UGC Accessory Fitted via `ref_rig` + Symmetric `mirror_group`:**
```text
units studs; ref_rig roblox_r6
mat hair #121526 r=0.42 m=0.05 cc=0.35
hair_lock bang_l "0.22,4.85,0.42;0.34,4.55,0.58;0.28,4.18,0.54" w=0.22 t=0.12 sec=diamond m=hair
hair_lock spike_l "0.42,4.92,0.05;0.82,5.15,-0.22;1.05,4.88,-0.55" w=0.28 t=0.16 sec=diamond m=hair
mirror_group bang_l bang_r x; mirror_group spike_l spike_r x
```
*(Run `scene_audit` to get exact `offset_studs` relative to `Head`, then export directly to Roblox Binary FBX 7.4.)*

---

### 6. Pixel-Art, Refraction, Cloth, SDF & BVH Path Tracing

| Pixel-Art Plasma Cannon (`preset pixel_cannon`) | Refractive Mana Potion (`preset crystal_potion`) | Verlet Cloth Banner (`preset knight_banner`) |
| :---: | :---: | :---: |
| <img src="docs/demo-pixel-cannon.png" width="290" alt="Pixel-Art Triangular Plasma Cannon" /> | <img src="docs/demo-crystal-potion.png" width="290" alt="Path-Traced Refractive Crystal Mana Potion" /> | <img src="docs/demo-knight-banner.png" width="290" alt="Verlet Cloth Wind-Simulated Knight Banner" /> |
| *`px:` nearest-neighbor bitmaps + watertight cel `outline` + `env icon`* | *Snell dielectric glass (`tr=0.96 ior=1.5`) + thin-lens `dof`* | *Verlet PBD `cloth` wind sim + cobble PBR + 3D embers* |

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
| *Catmull-Rom conduits + colored bounce lights* | *`join d_*` + face-culled `voxelize` + mirror floor* | *Auto-framed 4-View AI Contact Sheet (`~176 tok`, **-99.98%**)* |

---

## Procedural PBR Texture Lab (22 Materials + `pbr_from_albedo`)

Multithreaded procedural PBR texture generator (up to **2048x2048** Albedo, Tangent-Space Sobel Normal, Roughness & packed **ORM** maps) plus **`pbr_from_albedo`** to turn any single seamless AI PNG into Color (with optional baked 3D mesh UV AO) + Normal + Roughness + AO maps in `<0.2s`:

<div align="center">
<img src="docs/demo-textures-sheet.png" width="840" alt="MeshForge 12-Sphere Procedural PBR Material Showcase" />
<br />
<em>22 tileable procedural PBR materials: <code>lava</code>, <code>ice</code>, <code>cobble</code>, <code>hex_armor</code>, <code>marble</code>, <code>brushed</code>, <code>carbon</code>, <code>scales</code>, <code>brick</code>, <code>wood</code>, <code>bark</code>, <code>foliage</code>, <code>circuit</code>, <code>rust</code>, <code>fabric</code>, <code>tiles</code>, <code>plaster</code>, <code>voronoi</code>, <code>grid</code>, <code>checker</code>, <code>stripes</code>, <code>noise</code> + inline <code>px:</code> pixel-art bitmaps.</em>
</div>

---

## Token Economics — Why AI Agents Love MeshForge

Raw 3D formats (`.obj`, `.gltf`, Blender Python scripts) blow up LLM context windows and fail silently with floating parts or broken framing. **MeshForge Micro-DSL** turns entire rigged, CSG-carved, PBR-textured, and VFX-choreographed assets into a **single dense response** — cutting API token costs by **27x to 4,166x**:

| Real Scene (Measured via `meshforge.exe`) | MeshForge DSL | Equivalent Raw `.obj` | Tokens Saved | Compression |
| :--- | :---: | :---: | :---: | :---: |
| **3-Axis CSG Quantum Vault** (`preset csg_vault`) | **~176 tok** | ~733,177 tok | **`-99.98%`** | **4,166x smaller** |
| **Therizinosaurus Lich Warden Boss** (`preset lich_warden`) | **~3,707 tok** *(4-tok preset)* | ~4,743,244 tok *(18.97 MB)* | **`-99.92%`** | **1,280x smaller** |
| **Cartoon Forest Diorama** (`preset forest`) | **~707 tok** | ~539,524 tok | **`-99.87%`** | **763x smaller** |
| **45-Part Vanguard Mech** (`preset robot`) | **~719 tok** | ~358,383 tok | **`-99.80%`** | **498x smaller** |
| **Lofted GT Supercar** (`preset car`) | **~1,064 tok** | ~313,786 tok | **`-99.66%`** | **295x smaller** |
| **Parametric Sword** (`forge sword seed=77`) | **~307 tok** *(9-tok cmd)* | ~48,319 tok | **`-99.36%`** | **157x smaller** |
| **Rigged Lava Drake Boss** (`preset boss_dragon`) | **~1,006 tok** | ~76,183 tok | **`-98.68%`** | **76x smaller** |
| **19-Bone Hero + Slash + VFX** (`preset hero_rig`) | **~1,670 tok** | ~44,529 tok *(no rig/VFX)* | **`-96.25%`** | **27x smaller** |
| **Pixel-Art Ice Broadsword** (`preset armory_263`) | **~299 tok** | ~4,923 tok | **`-93.93%`** | **16x smaller** |

---

## Multi-Engine Game Export (Roblox | Godot 4 | Unreal 5 | Unity)

| Capability | Roblox Studio (`roblox` + Polaris) | Godot 4 (`godot`) | Unreal Engine 5 (`unreal`) | Unity (`ui-grid`) |
| :--- | :--- | :--- | :--- | :--- |
| **3D Mesh + Rig + Anims** | **Binary FBX 7.4** (`merge_meshes`, `-Z` front, Autodesk SDK footer) + `.glb` + R6/R15 `C0` fallback + `clips_batch` | `.glb` (`skins`, baked `animations`, `weights`, `extras.events`) + LOD1/2 | `_LOD0/1/2.glb` (`skins`, Morph Targets, baked curves) | `.glb` standard glTF 2.0 |
| **1:1 Anime Skills & VFX** | **`roblox_skill_export`** (`<250`-line `--!strict` `Skill.Play`, `AnimationClipProvider` cache, live bone `Attachment`, HRP->feet `originMode`, `hitstop`, `cam_fov`, `vfx_debris`, `vfx_ground_crack`, UV-scroll meshes) + `VfxPack.luau` + 16/16 `Grid4x4` flipbooks | Native `shaders/*.gdshader` (HDR Emission) | `Materials/MF_*.hlsl` Custom Expression | `4x4` Flipbook PNG |
| **Game UI Packs** | Scale-only `ScreenGui` `.luau` / `.rbxmx` + `UIAnimator` + `AssetIds.luau` merge | **`godot_ui.tscn`** (`Control`/`Panel`/`TextureRect`/`Button`/`ProgressBar`) | `ui_sheet.png` + `atlas.json` (9-slice) | **`unity_ui.uxml` + `.uss`** (UI Toolkit) |
| **Open Cloud & PBR** | Auto `.env` `ROBLOX_API_KEY`, SHA-256 cache, Decal->ImageId resolution, `SurfaceAppearance` 1024px PBR | Packed `*_orm.png` (`R=AO, G=Rough, B=Metal`) | `T_*_D/N/ORM.png` (sRGB OFF) | Standard PBR PNGs |
| **Collisions & Automation** | `Anchored`/`CanCollide` + `Attachment` hitboxes + Unified Studio Bridge Plugin (`.lua`) | `-col`, `-convcol`, `-navmesh`, `.tscn` + `_controller.gd` | `UBX_`, `UCX_`, `USP_`, `import_ue5.py` | `atlas.json` + `ui_preview.html` |

---

## MCP Integration (35 AI Tools)

MeshForge speaks standard **Model Context Protocol (MCP) JSON-RPC 2.0 over stdio** (100% standalone headless OR live-synced to Desktop Studio via `--live`), with ultra-compact tool schemas (**16.6 KB / ~4.1k tokens for all 35 tools — `-57.1%` lower per-turn context overhead**):

```json
{
  "mcpServers": {
    "meshforge": {
      "command": "/path/to/meshforge.exe",
      "args": ["mcp"]
    }
  }
}
```
*(Add `"--live", "127.0.0.1:3131"` to mirror every AI edit live in the Desktop WebGL2 Studio.)*

| Category | MCP Tools |
| :--- | :--- |
| **Scene & Project Persistence** | `scene_exec`, `scene_state`, `scene_preset` (62 presets), `scene_save` (`.mf`), `scene_load` (`.mf`), `scene_spec`, `scene_anchors`, `scene_rig_info` |
| **Rendering, Filmstrip & Visual QA** | `scene_render` (GGX / 4-view sheet / BVH Path Trace), `scene_filmstrip` (`include_markers`, `dual_view`, `camera`, `bg`, `grid`, `ref_image`), `scene_gif` (24-30fps synced VFX/`cam_fov`/`impact_frame`), `scene_spritesheet`, `scene_audit` (compact summary + `ref_rig` offsetCF), `scene_anim_audit`, `scene_vfx_audit` (`leaked_at_t0`, `dangling_key_target`, `impact_frame_sync`, 1x1 vs 4x4, `workspace_root`), `scene_diff` |
| **Roblox Compilers & Open Cloud** | `roblox_skill_export` (1:1 timeline -> Polaris `--!strict` `<250` lines, `split_data`, `origin_mode`, `export_vfx_meshes`), `roblox_anim_export` (R6/R15 `C0` fallback, `poses_json`, `clips_batch`), `roblox_vfx_export` (single/batch flipbooks + `VfxPack.luau` + `AssetIds.luau`), `roblox_model_export` (Binary FBX 7.4 + `.glb` + PBR + `models_batch`), `roblox_ui_export`, `roblox_upload_asset` (auto `.env` + Decal->ImageId) |
| **VFX, Texture & Icon Prep** | `prep_vfx` (1-click `luma_alpha`/`chroma` clean + feather + Open Cloud + `AssetIds.luau`), `prep_icons` (PNG/JPEG/WebP cutout + crop + Open Cloud), `scene_vfx_flipbook` (`anime_sakuga` 16/16), `scene_vfx_sheet`, `scene_texture` (22 procedural PBR), `pbr_from_albedo` (Color+AO/Normal/Roughness in `<0.2s`) |
| **Game UI Maker & Multi-Engine Export** | `ui_spec`, `ui_exec`, `ui_audit`, `ui_diff`, `scene_ui_grid`, `scene_export` (`.fbx`/`.glb`/`.obj`/`.stl`/`.mforge`), `scene_export_game` (Godot 4 / UE5 / Roblox `.zip`) |

---

## Embedded Zero-Dep WebGL2 Desktop Studio

Double-click `meshforge.exe` (or run `./meshforge`) to launch the native desktop app (`~8 MB` RAM, 0 Electron/Node):

- **Visual Project & Asset Library (`Projects` Hub)**: Browse saved `.mf` projects (with auto-rendered PNG thumbnails), 1-click Quick-Start Creators (Voxel Boss, Hollow Purple on R6, Cyber Katana, UI Maker), and 62 categorized 3D/VFX presets with live search.
- **Real-Time AI Live Monitor (Auto-Live Sync)**: Open `meshforge.exe` while your AI agent runs MCP tools and watch every edit stream live into the 3D viewport with an active status pill, chronological tool feed, `Follow AI` toggle, and 1-click `Save Project` / `Undo`.
- **1-Click Anime VFX Director & Auto-Fix**: Switch to `Anime VFX` mode to spawn any of the 8 templates on Roblox R6 with color pickers, run `scene_vfx_audit`, and repair `leaked_at_t0`, dangling keys, whiteout overdraw & sluggish impact frames in 1 click (`auto_fix=true`).
- **Real-Time 60 FPS WebGL2 Viewport**: 1024x1024 PCF soft directional shadows, `pbr`/`toon`/`unlit` + backface cel-ink `outline`, 32-bone GPU skinning, live 8-layer VFX shader, 3D physics particles & Roblox 20k-tri budget alert.
- **Direct 3D Manipulation**: Interactive RGB axis gizmo, `G`/`R`/`S` + `X`/`Y`/`Z` modal transforms, 3D bone picking, `Alt+Click` 2-bone IK solver, symmetrical X sculpting, and Drag & Drop import (`.glb`, `.obj`, `.mf`/`.mforge`, `.json`).
- **Animation Dope Sheet & Curve Graph**: Clickable keyframes & `AnimEvent` pins, X/Y/Z Curve Graph Editor, 3D Onion Skinning, Pose Mirror `L->R`, Clip Blending, and 1-click GIF/Spritesheet export.
- **Figma-Style UI Maker**: Live WYSIWYG 3-pane workspace with 9 templates, 8 themes, 18 widgets, snap guides, `HBox`/`VBox` auto-layout, `Ctrl+Z/Y`, and 1:1 Reference Onion-Skin.

---

## Benchmarks

Measured on Windows x64 (`cargo build --release`, 3 minimal crates: `serde`, `serde_json`, `flate2`, **0 compiler warnings**, **43/43 unit & integration tests passing**):

| Metric | MeshForge | Typical Blender / Electron / Engine Stack |
| :--- | :---: | :---: |
| **Standalone Native Binary** | **~3.4 MB** | 300 MB – 2+ GB |
| **Live Server RAM** | **~8 MB** | 500 MB – 4 GB |
| **MCP 35-Tool Schema Payload** | **16.6 KB (~4.1k tok)** | 40–120 KB (~10k–30k tok) |
| **720p 2x-SSAA GGX + SSAO + Bloom** | **~450 ms (CPU, 0 GPU)** | 10–45 s |
| **24fps Pure-Rust Animated GIF89a** | **~1.1 s (0 ffmpeg)** | External render queue + ffmpeg |
| **1:1 Roblox Skill Compile (`Skill.Play`)** | **<15 ms (`<250` lines Luau)** | Hours of manual Studio scripting |
| **Binary FBX 7.4 Export + UV Pack** | **<25 ms (0 Blender)** | Headless Blender startup + script |
| **Figma 18-Weapon 3D UI Sheet + ZIP** | **~1.4 s (parallel CPU)** | Manual Blender + Figma compositing |
| **3-Axis CSG Vault LLM Token Cost** | **~176 tokens** | ~733,177 tokens (`.obj`, **-99.98%**) |

---

## Quickstart

### Build from Source (Rust 1.75+)

```bash
git clone https://github.com/Davissss2/MeshForge.git
cd MeshForge
cargo build --release
cargo test
```

### Common CLI Workflows

```bash
# 1) Launch Embedded WebGL2 Desktop Studio (or headless HTTP/SSE server)
./target/release/meshforge
./target/release/meshforge ui --port 3131 --no-open

# 2) Pure-Rust 24fps GIF89a, 4x2 spritesheet & 4x4 Sakuga VFX flipbook
./target/release/meshforge gif --preset hero_rig -o hero_loop.gif --res 360 --frames 24 --fps 24
./target/release/meshforge spritesheet --preset hero_rig -o hero_sheet.png --cols 4 --rows 2 --cell 192
./target/release/meshforge vfx lightning -o bolt_4x4.png --cols 4 --rows 4 --res 128

# 3) Parametric 1-line asset forge + BVH Path Trace + Binary FBX / GLB
./target/release/meshforge exec "forge sword seed=77 style=gold_royal" -o sword.png -o sword.glb --res 720 --pathtrace --samples 40

# 4) Figma-Style Game UI Packs (Roblox Luau/RBXMX + Godot .tscn + Unity .uxml/.uss)
./target/release/meshforge ui-grid armory_shop_hud --theme cyber_hud -o shop.png --zip shop_pack.zip
./target/release/meshforge ui-grid roblox_store -o store.png --roblox roblox_store.luau

# 5) Complete Engine Bundles & Procedural 2K PBR Maps
./target/release/meshforge export-game roblox --preset roblox_r15 -o ninja_roblox.zip
./target/release/meshforge export-game godot  --preset hero_rig   -o hero_godot4.zip
./target/release/meshforge export-game unreal --preset hero_rig   -o hero_ue5.zip
./target/release/meshforge tex "lava:#1a1418,#ff8811,s=3,b=0.85,res=1024" -o magma
```

---

## Micro-DSL Reference

<details>
<summary><b>Click to expand Micro-DSL Cheatsheet (Units, Sockets, Anime VFX, .mf Persistence, Modeling, CSG, PBR & Rigging)</b></summary>

```text
# 1. Roblox 1:1 Studs Mode, Named Sockets & Persistent .mf Projects
preset roblox_r6_studs                 # units studs (5.0-stud R6) + sockets @r6:RightHand|LeftHand|Chest|Head|Feet
units studs                            # switch active scene to 1:1 Roblox studs (no 3.57x conversion)
scene_save assets/skills/GojoRed.mf    # persist full scene/rig/clips/VFX state
scene_load assets/skills/GojoRed.mf    # reload for 2-line iteration

# 2. Composable Anime VFX Blocks (8 Templates) & Native Roblox Primitives
fx_anime hollow_purple hp c1=#9b4dff c2=#ff2255 scale=1 t_fire=0.45 parent=@r6:RightHand
fx_anime awakening_aura aura c1=#ffd23f c2=#ff6b00 scale=1.15 t_fire=0.35 parent=@r6:Feet
fx_anime mach_beam red c1=#ff1e3c c2=#090810 scale=1 t_fire=0.42 parent=@r6:RightHand tex_ribbon=rbxassetid://...
vfx_orb core r=0.8 halo=1.45 color=#ff1e3c parent=@r6:RightHand
vfx_ribbon rib r=2.5 w0=0.45 taper=0.12 orbit_speed=5 color=#ff2244 blend=additive parent=@r6:RightHand
vfx_ring shock expand_from=1.0 expand_to=9.0 tilt=15,0,0 color=#ff3355 texture=rbxassetid://...
vfx_burst sparks count=36 speed=16 spread=55 velocity_parallel=true flipbook=4x4 texture=rbxassetid://...
vfx_mesh_slash arc r=4.5 w=1.4 arc=185 uv_scroll=2.2 color=#38e8ff
vfx_vortex_cone mach r0=0.6 r1=4.2 h=7.0 uv_scroll=3.0 color=#ff2244
vfx_dome domain r=12.0 uv_scroll=0.5 color=#6a2cff blend=alpha
vfx_pillar beam r0=0.8 r1=1.4 h=12.0 color=#9b4dff
vfx_debris rocks count=10 r=2.0 speed=12.0 size=0.5 color=#34303c
vfx_ground_crack crack r=6.5 color=#ff2244
vfx_vox_orb orb r=0.25 vox=0.032 c1=#ffffff c2=#df58ff c3=#6812ff density=0.36 motes=24 @-1,3,0.4 ei=1.5
vfx_vox_spiral arc pts="-1.7,3.1,0.2|0,4.2,-0.7|1.7,3.5,-0.2" w=0.07 flat=0.4 vox=0.038 ei=1.3
vfx_vox_plume flame r=1.58 rz=0.34 h=2.32 vox=0.052 c1=#ffffff c2=#e258ff c3=#6214e4 @0,0.6,-0.9 ei=1.4
vfx_vox_debris slabs count=10 r0=1.28 r1=2.04 h0=0.88 h1=2.88 z_max=0.16 vox=0.054 c1=#423664 c2=#100c1c

# 3. Timeline Superpowers (Groups, Wildcards, Real Easings, Camera FOV, Hitstop, Impact Frame, SFX)
group @discharge shock sparks rocks crack
key @discharge opacity 0 0 step
key @discharge opacity 0.42 1.0 expo_out
key rib scale 0.42 1.6,1.6,1.6 back_out
key core intensity 0.42 4.5 expo_out
cam_fov 0.42 56 0.08 expo_out; cam_fov 0.50 84 0.14 back_out
hitstop 0.42 0.06 scale=0.05
event main 0.42 impact_frame #ffffff,0.065; event main 0.42 cam_shake 0.55
sfx 0.0 red_charge; sfx 0.42 red_fire

# 4. AI Superpowers, Macros, Modeling, CSG, Hair & Ghost Rig Fitting
palette cyber; forge katana seed=77 style=cyber; forge sword seed=77 style=gold_royal
macro ring id,n { repeat $n i { let a = $i * 0.785; rbox ${id}_$i 0.1,0.1,0.1,0.01,1 @cos($a),sin($a),0 } }
ref_rig roblox_r6; hair_lock bang_l "0,1.7,0.2;0.1,1.6,0.28;0.15,1.4,0.25" w=0.14 sec=diamond; mirror_group bang_l bang_r x
snap blade to guard top gap=-0.02; mirror_obj wing_l wing_r x; ring_array pillar 8 r=2.6 @0,1.2,0
rbox armor 1.2,0.9,0.8,0.1,3 @0,1.9,0 m=p_main; join sculpt bn_* m=bone; mod sculpt voxelize:0.052,0; mod sculpt ao:0.74
sdf monster "ell:0,1,0,0.4,0.5,0.3|s+0.1:sph:0,1.6,0,0.25" 42 m=scales
bool sub block bore_z; ground all; mod mesh subdiv:1,0.35; mod mesh uv:smart

# 5. Procedural PBR Materials, Rigging & Clip Blending
mat magma #221618 r=0.55 m=0.1 e=#ff5500 ei=0.6 tex=lava:#1a1418,#ff8811,s=3,b=0.85
rig hero r15 h=1.8 @0,0,0; bind hero_body hero smooth=4.8; attach sword hero:RightHand
import_poses hero SlashClip '[{"t":0,"bones":{"Torso":[0,-15,0],"RightArm":[-60,0,0]}}]'
anim_preset hero walk; clip_blend run_slash walk SlashClip mask=upper_body w=1.0
```

</details>

---

## AI Agent Skills (Built-In Repo Documentation)

Modular progressive-disclosure skills under `.agents/` let AI coding agents operate and extend MeshForge with minimal context tokens:

- [`.agents/rules/meshforge-core.md`](.agents/rules/meshforge-core.md) — Core invariants, strict headless-only CLI policy, 1:1 reference-to-AAA QA mandate & skill routing
- [`.agents/skills/meshforge-architecture/SKILL.md`](.agents/skills/meshforge-architecture/SKILL.md) — Rust module map, caches, binary protocol & extension checklists
- [`.agents/skills/meshforge-dsl-modeling/SKILL.md`](.agents/skills/meshforge-dsl-modeling/SKILL.md) — SDF sculpting, Catmull-Rom lofting, BSDF tuning, AI superpowers & presets
- [`.agents/skills/meshforge-ui-maker/SKILL.md`](.agents/skills/meshforge-ui-maker/SKILL.md) — Figma-style Game UI Maker, 3D icon sheets & Godot/Roblox/Unity export
- [`.agents/skills/meshforge-rendering-qa/SKILL.md`](.agents/skills/meshforge-rendering-qa/SKILL.md) — Dual CPU renderers, WebGL2 PCF shadows & visual QA playbook
- [`.agents/skills/meshforge-mcp-cli/SKILL.md`](.agents/skills/meshforge-mcp-cli/SKILL.md) — CLI flags, HTTP/SSE endpoints, 35 MCP tools & exporters

---

## License

MIT License — see [LICENSE](LICENSE).
