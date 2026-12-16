<div align="center">

<img src="docs/banner.jpg" alt="MeshForge — Pure-Rust AI-Native 3D Studio, Watertight Solid CSG, Anime VFX Director & Game UI Maker" width="100%" />

<br /><br />

<img src="docs/logo.jpg" alt="MeshForge Emblem" width="88" />

# MeshForge

### **Pure-Rust AI-Native 3D Engine: Watertight Solid CSG · Physics & Cloth · Custom Animations & VFX · Procedural SFX DSP · Complete Game UI Maker · BVH Path Tracing.**

*Build complete **Anime/RPG Game UIs** with live 3D icons, **custom keyframed animations & multi-phase VFX**, **procedural game SFX with numeric Audio QA**, **watertight hard-surface solids (`f64` CSG)**, **Voronoi fracture + rigid/PBD cloth sim**, **organic SDF/voxel sculpts**, **`.glb`/`.bvh` rigged import with lip-sync**, and **geometry-driven 2K procedural PBR materials** — exporting straight to **Roblox Studio, Godot 4, Unreal Engine 5 & Unity** from **one standalone Rust binary** with **zero GPU, zero Blender, zero Figma, zero ffmpeg, zero hardcoded themes, and up to 99.98% fewer LLM tokens**.*

[![Rust](https://img.shields.io/badge/Rust-2021-f97316?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Zero Deps](https://img.shields.io/badge/Runtime-0%20GPU%20%C2%B7%200%20Blender%20%C2%B7%200%20Node-06b6d4?style=flat-square)](#why-meshforge)
[![Composable](https://img.shields.io/badge/Architecture-Zero--Hardcode%20Layer--1%20Primitives-a855f7?style=flat-square)](#why-meshforge)
[![MCP Native](https://img.shields.io/badge/MCP-JSON--RPC%202.0%20Stdio-f59e0b?style=flat-square)](#ai-agent--mcp-integration)
[![Tests](https://img.shields.io/badge/Tests-112%2F112%20Passing-22c55e?style=flat-square)](#quickstart)
[![License: MIT](https://img.shields.io/badge/License-MIT-3b82f6?style=flat-square)](LICENSE)

[Install in 10s](#install--connect-mcp-in-10-seconds) · [MeshForge vs Blender Benchmark](#meshforge-vs-blender-522-lts--anime-head-to-head-benchmark) · [3D Character & Inline IK](#1-zero-hardcode-3d-character-modeling-armorcloth-primitives--inline-ik) · [Anim & Crisp Sakuga VFX](#2-custom-3d-animation--parametric-anime-vfx-zero-hardcodes) · [Complete Game UI Maker](#3-complete-game-ui-maker--live-3d-icons-scale-only-roblox-export) · [Solid CAD & CSG](#4-watertight-solid-modeling-f64-csg--craftsmanship-lint) · [Voxel Dioramas](#5-aaa-voxel-sculpting--anime-dioramas) · [Rigging & Mocap](#6-character-rigging-bvh-mocap-lip-sync--game-kits) · [Path Tracing & PBR](#7-bvh-path-tracing-sdf-3d-furmoss--2k-procedural-pbr) · [MCP & Numeric QA](#ai-agent--mcp-integration) · [Quickstart](#quickstart)

</div>

---

## Everything Below Was Generated 100% Pure-Rust — No GPU, No Blender, No Figma, No ffmpeg

| Arcane Knight Custom IK Slash (Live GIF) | Custom 4-Beat Shadow Cleave (Live GIF) | Dual-Blade Shadow Monarch VFX (Live GIF) | Animated Anime Inventory UI (Live GIF) |
| :---: | :---: | :---: | :---: |
| <img src="docs/demo-arcane-knight-anim.gif" width="215" alt="Arcane Automaton Knight Custom Inline-IK Combat Slash GIF" /> | <img src="docs/demo-shadow-cleave.gif" width="165" alt="Custom 4-Beat Shadow Knight Void Cleave Animation & Parametric VFX GIF" /> | <img src="docs/demo-solo-leveling-anim.gif" width="215" alt="Dual-Blade Shadow Monarch Animated Anime Slash VFX GIF" /> | <img src="docs/demo-ui-anime-inventory.gif" width="215" alt="Animated Anime Inventory Game UI with Live 3D Icons" /> |
| *231 parts · `plate` + `drape` + `kf` inline IK · `open_meshes: 0`* | *23-bone custom rig · `space_switch` · `ribbon_curve` · 0 presets* | *Animated rig + streaked multi-stop crescent + ground runes* | *Live transparent 3D icons · WCAG `--audit` · Scale-only Luau* |

| Kitsune Torii Shrine (360° Live GIF) | 27-Bone Cyber-Samurai Rig (Live GIF) | Crisp Sakuga Slash Vortex (Live GIF) | Anime RPG Armory UI (9 Live 3D Icons) |
| :---: | :---: | :---: | :---: |
| <img src="docs/demo-kitsune-shrine-turntable.gif" width="215" alt="360 Turntable GIF of Anime Kitsune Torii Katana Diorama" /> | <img src="docs/demo-cyber-samurai-anim.gif" width="215" alt="Animated 27-Bone Cyber-Samurai Ronin 4-Pose Action Loop GIF" /> | <img src="docs/demo-sakuga-vortex-v2.gif" width="215" alt="Crisp Sakuga Crimson & Cyan Slash Vortex VFX GIF with erode, alpha_cut & vfx_sigil" /> | <img src="docs/demo-ui-kitsune-armory.png" width="215" alt="1280x720 Anime Action-RPG Armory UI with 9 Live 3D Icons" /> |
| *214-line DSL · SDF Kitsune mask · Torii gate · refractive crystals* | *19 humanoid + 8 `bone_chain` scarf · grounded `query bones` · Roblox `.luau`* | *`erode` + `alpha_cut` + 1-line `vfx_sigil` · 3.4% whiteout · 1.5s render* | *`0.44s` render + WCAG `0 issues` + 24-file Roblox/Godot/Unity/UE5 pack* |

---

## Install & Connect MCP in 10 Seconds

> **Important:** MeshForge is a **headless CLI + MCP server for AI editors** (Antigravity, Cursor, Claude Desktop, Claude Code, Windsurf, VS Code) — not a traditional click-around desktop app. Once installed, your AI editor launches and controls MeshForge automatically.

### Option 1 — 1-Command Auto-Installer (Downloads + Verifies SHA-256 + Wires MCP Automatically)

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/Davissss2/MeshForge/main/install.ps1 | iex
```

**macOS (Apple Silicon) / Linux (x64):**
```bash
curl -fsSL https://raw.githubusercontent.com/Davissss2/MeshForge/main/install.sh | sh
```

The installer verifies `SHA256SUMS.txt`, installs `meshforge` into your user `PATH`, detects installed AI editors (**Antigravity, Cursor, Claude Desktop, Claude Code, Windsurf, VS Code**), backs up existing JSON configs (`.bak`), and safely merges the `"meshforge"` MCP entry without touching your other MCP servers. Restart your AI editor and ask it: *"Use MeshForge to render a stylized crystal sword."*

### Option 2 — Compile Locally from Source (Zero Prebuilt Binary Trust / Zero Antivirus Warnings)

```bash
cargo install --git https://github.com/Davissss2/MeshForge
meshforge setup
```

### Option 3 — Manual Download from Releases

Download the binary from [Releases](https://github.com/Davissss2/MeshForge/releases). On Windows, **double-clicking `meshforge-windows-x64.exe` opens the built-in Interactive Setup Wizard** (installs to `%LOCALAPPDATA%\MeshForge\bin`, updates `PATH`, and connects MCP for your AI editors in 1 press of Enter).

> **Security & VirusTotal Note:** MeshForge is 100% open-source Rust with only 3 crates (`serde`, `serde_json`, `flate2`). Release binaries are compiled exclusively on clean GitHub Actions runners with `SHA256SUMS.txt` and **GitHub SLSA Build Provenance** (`gh attestation verify meshforge-windows-x64.exe -R Davissss2/MeshForge`). Because release binaries are currently unsigned open-source Rust executables, a few heuristic antivirus engines on VirusTotal or Windows SmartScreen may show false positives — if you prefer zero binary trust, use **Option 2 (`cargo install --git ...`)** to compile straight from source in ~30 seconds.

---

## Why MeshForge?

Traditional 3D/UI pipelines (Blender `bpy`, Maya, Figma, After Effects) were designed for human mouse-clicking — they eat gigabytes of RAM, blow up LLM context windows, and fail silently with broken UVs, non-manifold meshes, or misaligned UIs. **MeshForge is built from the ground up in Rust around a strict 2-Layer Composable Architecture:**

- **Layer 1 (Universal Parametric Primitives in Rust)**: Every geometric, optical, animation, VFX, and UI capability is a generic mathematical building block — **never** a single-theme hardcode — so an AI agent can invent *any* style directly from compact DSL.
- **Layer 2 (Composable Recipes & Optional Shortcuts in DSL)**: Reusable `macro` / `comp` / `use` components and thin presets sit cleanly on top of Layer 1 with full parameter control.

| Capability | Typical Stack (Blender + Figma + ffmpeg + Manual Luau) | **MeshForge (Single Standalone Rust Binary)** |
| :--- | :--- | :--- |
| **Custom Animations & VFX** | Hardcoded templates or hours of manual DCC keyframes & shader graphs | **100% parametric Layer-1**: custom `rig bone`, `kf`, lossless `space_switch`, `key ... vis`, `emitter t0/t1`, multi-stop `ramp` + `fade_u/v` + `streaks` + `alpha_noise`, `vfx_lightning solid=1`, pure-Rust GIF89a & portrait/widescreen filmstrips |
| **Complete Game UIs + 3D Icons** | Render icons in Blender → assemble in Figma → rewrite UI in Luau | **1 command**: `comp`/`use` macros, responsive Flexbox/Grid auto-layout, live transparent 3D `icon3d`, WCAG + safe-area `--autofix --audit --strict`, and native export to **Roblox Scale-only `.luau`** / **Godot 4 `.tscn`** / **Unity `.uxml`/`.uss`** / **UE5 UMG** |
| **3D Solid Modeling, Retopo & Physics** | Fragile integer face indices (`faces[14]`), silent holes, manual sim baking | **Semantic selectors** (`vertical`, `top_rim`, `bevel`), **`f64` batch CSG** with T-junction healing, **quad-dominant `retopo`**, **Voronoi `fracture`**, **rigid (`sim_rigid`) & PBD cloth (`sim_cloth`)** physics, and full **`.glb` rigged import (`import_glb`)** |
| **Procedural Game SFX & Audio QA** | External DAWs, stock libraries, manual loudness/clipping checks | **0-dep pure-Rust DSP**: PolyBLEP oscillators, FM, Karplus-Strong, modal resonators, stereo unison & `rev=1` suction, Cytomic ZDF SVF sweeps, 4× oversampled drive, 8-channel modulated Hadamard FDN reverb, 36 presets, deterministic `--variations`, `<5 ms` JSON `sfx-audit --autofix --strict` + spectrogram PNG, and frame-exact clip `sfx-sync` |
| **Spatial & Quality Verification** | Burn vision tokens guessing if feet sink or buttons overlap | **`<2 ms` JSON numeric truth**: exact point-to-triangle `query clearance`, `query bones --time`, `query contacts`, `query rig_audit`, `query vfx`, `query craft`, `query invariants`, `assert` |
| **LLM Token Efficiency** | 50,000–4,000,000 tokens for `.obj` or verbose `bpy` scripts | **176–3,700 Micro-DSL tokens** (`-96%` to `-99.98%`) + delta-first MCP responses |

---

## Recommended AI Workflow: Use Blender + MeshForge Together

> **Important Note:** MeshForge is built as a **high-speed AI companion and production pipeline — not a full replacement for Blender**. For the best results in AI-assisted 3D and game development, **we recommend using Blender and MeshForge together**, letting each tool do what it does best:

- **Use Blender for:** Hero character sculpting, intricate custom buildings/props, complex topology/UVs, custom anime VFX base meshes, and final offline Cycles/OIDN hero stills.
- **Use MeshForge for:** Fast AI-driven assembly, WYSIWYG animation + VFX timelines (`vfx_crescent`, `vfx_tornado`, `vfx_crater`, `vfx_mesh`), `ik_foot`/`ik_hand` combat animation polishing, living maps (`road_spline`/`wall_spline`/`fence_spline` + `scatter avoid=Road,Spawn slope<25 ground_seat`), world-space triplanar UVs (`uv:box_world studs=10`), dual-viewport Game UIs (`1920x1080` + `844x390` mobile + Roblox TopBar), layered normalized SFX (`mix sub_punch + hit_crack + impact_tail`), `<2 ms` numeric QA, reusable local libraries (`save_asset`/`use_asset`), and 1-step native export (`.rbxmx`, `AssetIds.luau`, Roblox/Godot/Unity/UE5).

### Seamless Blender -> MeshForge Bridge (`import_mesh`)

Model your hero assets or custom VFX meshes in Blender, export `.glb` or `.fbx`, and drop them straight into MeshForge's timeline, rig, PBR, QA, and Open Cloud pipeline:

```text
# Import a Blender/Meshy .glb or .fbx, bind to a rig bone, split by material, and preview under Roblox Future lighting:
env roblox_future
rig hero humanoid
import_mesh blade assets/hero_sword.glb attach=hero:hand_r merge_by_material=1
vfx_mesh slash_fx src=assets/custom_slash.fbx uv_scroll=2.0 erode=0.25 @0,1.2,0
```

You get **Blender's 3D artistry ceiling** combined with **MeshForge's AI ergonomics, speed, numeric verification, and 1-click engine publishing**.

---

## MeshForge vs Blender 5.2.2 LTS — Anime Head-to-Head Benchmark

To test MeshForge objectively against an industry DCC across **every game-dev pillar**, two independent AI agents (same model, same CPU-only host, headless CLI only) recreated the **exact same 4 anime reference concepts** (*Kitsune Blade* universe) — one using **MeshForge 0.5 CLI** and the other using **Blender 5.2.2 LTS** (`--background --python`, Cycles CPU + OpenImageDenoise + Compositor Bloom).

### Overall Benchmark Scorecard (4 Anime Domains Combined)

| Metric | **MeshForge 0.5 (Pure-Rust Headless)** | **Blender 5.2.2 LTS (Cycles CPU)** | Advantage |
|---|---:|---:|---|
| **Runtime Footprint** | **5.89 MB** standalone binary (0 deps) | **~1.1 GB** desktop install + Python | **MeshForge (~190× smaller)** |
| **Total Authoring Code (4 domains)** | **666 lines** (~13,150 tokens) | **3,377 lines** (~40,361 tokens) | **MeshForge (5.1× fewer lines, 3.1× fewer tokens)** |
| **Fast Iteration Wall Time (all 4)** | **10.2 s** (GGX + filmstrips + flipbook + UI + exports) | **322.1 s** (~5.4 min) | **MeshForge (31.6× faster)** |
| **Full Hero Wall Time (incl. 32 spp PT)** | **64.9 s** | **322.1 s** | **MeshForge (5.0× faster)** |
| **Built-In Numeric & Visual QA** | `lint`, `query contacts/bones`, `--aov skeleton`, `qa-diff`, UI `--audit` | None native (manual `bpy` + slow visual loops) | **MeshForge** |
| **Game-Engine Ready Exports** | `.glb`, Roblox `.luau`/`.rbxmx` (UI/Anim/VFX), Godot `.tscn`, Unity `.uxml`/`.uss`, Unreal UMG, 4×4 Flipbook | `.blend`, `.glb` (3D/Rig only; 0 UI or VFX engine export) | **MeshForge** |
| **Final Path-Traced Shading / Denoising** | Strong (32 spp BVH PT; slight specular grain) | **Best-in-class** (Cycles 42 spp + OIDN silky GI) | **Blender Cycles** |

### Side-by-Side Visual Proof Across All 4 Anime Domains

#### A. 3D Modeling — *Crimson Spirit Katana & Kitsune Torii Diorama*
| Reference Concept | **MeshForge 0.5 (Path Tracer 32 spp · 214 lines)** | **MeshForge 360° Turntable (Live GIF)** | **Blender 5.2.2 (Cycles 42 spp + OIDN · 1,084 lines)** |
| :---: | :---: | :---: | :---: |
| <img src="docs/bench-ref-01-model.jpg" width="205" alt="3D Modeling Anime Reference" /> | <img src="docs/demo-kitsune-shrine-pt.png" width="205" alt="MeshForge Path-Traced Kitsune Torii Shrine" /> | <img src="docs/demo-kitsune-shrine-turntable.gif" width="205" alt="MeshForge 360 Turntable GIF" /> | <img src="docs/bench-bl-01-model.png" width="205" alt="Blender Cycles Kitsune Torii Shrine" /> |
| *Target concept* | *`54.7s` PT / `6.8s` GGX · **88.4% sim** · **0.554 SSIM** · 3.6× fewer tokens* | *Pure-Rust GIF89a (`10.5s`, 24 frames, 0 ffmpeg)* | *`115.7s` · 87.7% sim · **4.7 Palette ΔE** · silky OIDN GI* |

#### B. Rigging & Animation — *Cyber-Samurai Ronin (4-Pose Action Sequence + X-Ray Rig)*
| Reference Concept | **MeshForge 0.5 (27 Bones · 1.51s Strip · 221 lines)** | **MeshForge Animated Loop + `--aov skeleton`** | **Blender 5.2.2 (31 Bones · 122.6s · 873 lines)** |
| :---: | :---: | :---: | :---: |
| <img src="docs/bench-ref-02-rig.jpg" width="220" alt="Rigging Reference 4 Poses" /> | <img src="docs/demo-cyber-samurai-strip.png" width="250" alt="MeshForge 4-Pose Action Filmstrip" /> | <img src="docs/demo-cyber-samurai-anim.gif" width="135" alt="MeshForge Samurai GIF" /> <img src="docs/demo-cyber-samurai-skeleton.png" width="135" alt="MeshForge Skeleton COM AOV" /> | <img src="docs/bench-bl-02-rig.png" width="250" alt="Blender 4-Pose Strip" /> |
| *Target 4 poses* | ***56× faster**, grounded via `query bones`, toon outline + Roblox `KeyframeSequence` `.luau`* | *Live loop (`4.9s`) + native X-ray bone & COM plumb-line AOV (`0.66s`)* | *Smooth soft-skinned scarf, but feet hover in Frames 1/2/4 & 81× slower* |

#### C. Anime Sakuga VFX — *Crimson & Cyan Crescent Spirit Slash Vortex*
| Reference Concept | **MeshForge 0.5 (`erode` + `alpha_cut` + `vfx_sigil` · 1.5s)** | **MeshForge Animated VFX (Live GIF)** | **Blender 5.2.2 (Cycles + Bloom · 56.5s · 671 lines)** |
| :---: | :---: | :---: | :---: |
| <img src="docs/bench-ref-03-vfx.jpg" width="205" alt="Anime Sakuga VFX Reference" /> | <img src="docs/demo-sakuga-vortex-v2.png" width="205" alt="MeshForge Crisp Sakuga VFX v2" /> | <img src="docs/demo-sakuga-vortex-v2.gif" width="205" alt="MeshForge Sakuga VFX Animated GIF" /> | <img src="docs/bench-bl-03-vfx.png" width="205" alt="Blender Cycles Sakuga VFX" /> |
| *Target VFX* | ***79.7% sim** · **0.378 Edge IoU** · **3.4% whiteout** · 0 fix hints · 118 lines + 4×4 Flipbook & Roblox `.luau`* | *Pure-Rust 24-frame GIF (`3.7s`) + vector-sharp 1-line `vfx_sigil`* | *79.4% sim · 0.277 Edge IoU · 13.9% whiteout · no game flipbook/script* |

#### D. Game UI + Live 3D Icons — *Anime Action-RPG "ARMORY" (1280×720)*
| Reference Concept | **MeshForge 0.5 (`ui-dsl` · 0.44s · 113 lines)** | **Blender 5.2.2 (Ortho 3D Mockup · 27.3s · 749 lines)** |
| :---: | :---: | :---: |
| <img src="docs/bench-ref-04-ui.jpg" width="275" alt="Anime RPG Armory UI Reference" /> | <img src="docs/demo-ui-kitsune-armory.png" width="275" alt="MeshForge Anime Armory UI" /> | <img src="docs/bench-bl-04-ui.png" width="275" alt="Blender Ortho 3D Armory Mockup" /> |
| *Target 16:9 UI* | ***63× faster**, **9 live 3D icons**, WCAG `ok: true (0 issues)`, **24-file pack** (Roblox `.luau`/`.rbxmx`, Godot `.tscn`, Unity `.uxml`, Unreal UMG)* | *Static raster PNG only — 0 auto-layout, 0 WCAG audit, 0 engine UI export* |

---

## Visual Showcase & Runnable Examples

### 1. Zero-Hardcode 3D Character Modeling, Armor/Cloth Primitives & Inline IK

Build full articulated 3D characters, beveled armor sets, draped cloth, runic weapons, and **100% custom keyframed combat animations** from universal Layer-1 primitives — curved beveled shells with flush matching trim (`plate` + `rim_only=1`), pleated draped cloth (`drape` + `rim_only=1`), double-beveled vertical `sweep` blades, symmetric multi-arg `macro`/`call`, wildcard `attach ... keep`, spring cloth chains (`bone_chain ... spring=1`), and **inline world-space 2-bone IK directly inside `kf`** (`hand_r=@x,y,z|pole:px,py,pz`):

#### Arcane Automaton Knight — Full 3D Sculpt, 22-Bone Rig & Custom Combat Slash (0 Presets)

| Hero Render (`--quality ultra`) | 360° Studio Turntable (Live GIF) | Custom Inline-IK Slash (Live GIF) | 22-Bone Skeleton X-Ray (`--aov skeleton`) |
| :---: | :---: | :---: | :---: |
| <img src="docs/demo-arcane-knight-hero.png" width="205" alt="Arcane Automaton Knight Ultra Studio Render" /> | <img src="docs/demo-arcane-knight-turntable.gif" width="220" alt="Arcane Automaton Knight 360 Turntable GIF" /> | <img src="docs/demo-arcane-knight-anim.gif" width="220" alt="Arcane Automaton Knight Custom Inline-IK Combat Slash GIF" /> | <img src="docs/demo-arcane-knight-skel.png" width="205" alt="Arcane Automaton Knight 22-Bone Skeleton X-Ray AOV" /> |
| *231 parts · 114,276 tris · `open_meshes: 0`* | *`--turntable` pure-Rust GIF89a* | *0 anim presets · `kf` inline IK + `hitstop`* | *19 humanoid + 3 spring tabard bones + COM* |

<div align="center">
<img src="docs/demo-arcane-knight-filmstrip.png" width="880" alt="Arcane Automaton Knight 4x2 Animation QA Filmstrip" />
<br />
<em><b>100% Custom 2.0s Combat Slash Filmstrip</b> (<code>meshforge filmstrip -f examples/arcane_automaton_knight.mforge --cols 4 --rows 2 --cell 280 --cam hero_3q</code>): ready stance → wide right wind-up → overhead coil → explosive diagonal cleave (<code>T=0.965 [HIT]</code> + animated cyan core surge + spring cloth tabard) → recovery — full runnable script in <a href="examples/arcane_automaton_knight.mforge"><code>examples/arcane_automaton_knight.mforge</code></a>.</em>
</div>

```text
# Universal Layer-1 Character, Armor, Cloth & Inline-IK Primitives (works for ANY knight, mech, hero, or creature):

# 1) Curved beveled armor shell + exact flush contrasting border trim (`rim_only=1` — zero bulky torus pipes!)
plate chest_front w=0.43 h=0.305 thick=0.028 curve_x=92 curve_y=36 wt=1.12 wb=0.80 ridge=0.024 point=0.05 m=steel
plate chest_rim   w=0.43 h=0.305 thick=0.028 curve_x=92 curve_y=36 wt=1.12 wb=0.80 ridge=0.024 point=0.05 rim_only=1 rim_w=0.019 rim_h=0.009 m=gold

# 2) Pleated crimson waist sash & V-pointed tabard with flush embroidered border & velvety non-bleaching `sheen`
mat crimson #8e2326 r=0.86 m=0.03 sheen=0.52 tex=fabric:#9c262a,#6e161a,s=8,b=0.14
drape sash_main  wt=1.18 wb=1.18 h=0.145 wrap=350 pleats=14 fold=0.008 center=1 m=crimson @0,0.95,0
drape tabard     wt=0.22 wb=0.25 h=0.45  wrap=18  billow=12 pleats=5 fold=0.010 point=0.09 m=crimson @0,0.68,0.17
drape tabard_rim wt=0.22 wb=0.25 h=0.45  wrap=18  billow=12 pleats=5 fold=0.010 point=0.09 rim_only=1 rim_w=0.015 rim_h=0.005 m=gold @0,0.68,0.17

# 3) Double-beveled vertical greatsword blade (width `w` on +X, thickness `h` on +Z) + symmetric multi-arg macros
sweep sword_blade "0,0,0,0.92|0,0.72,0,0.78|0,0.94,0,0.08" profile=blade w=0.148 h=0.024 m=blade_cyan
macro build_pauldron side,sgn { plate sh_$side w=0.34 h=0.26 curve_x=110 curve_y=48 m=steel @$sgn*0.26,1.42,0 }
call build_pauldron l,1; call build_pauldron r,-1

# 4) Rigging with wildcard `attach ... keep`, spring cloth chain, and inline world-space 2-bone IK inside `kf`!
rig k humanoid h=1.80
bone_chain k tabard hips 3 0,-0.15,0.01 start=@0,0.92,0.16 spring=1
attach helm_* k:head keep; foot_lock k y=0.0 pin=1
clip slash dur=2.0
kf k 0.64 ease=cubic_in_out hips=0,-38,0 chest=-16,-24,0 hand_r=@0.22,2.08,0.12|pole:0.65,1.62,-0.25|r:-38,10,15
kf k 0.96 ease=expo_out     hips=14,42,0 chest=16,32,0  hand_r=@-0.46,0.72,0.62|pole:0.35,1.18,-0.20|r:48,-24,-35 ev=hit:slash
hitstop slash 0.96 0.08 scale=0.06; anim_overlap k slash chain=spine,arms delay=0.045
```

```bash
# Lint, inspect numeric watertightness/grounding, and render Hero + 360° Turntable GIF + Filmstrip + Skeleton AOV:
meshforge lint -f examples/arcane_automaton_knight.mforge
meshforge query stats --summary -f examples/arcane_automaton_knight.mforge
meshforge render -f examples/arcane_automaton_knight.mforge -o knight_hero.png --w 600 --h 800 --quality ultra
meshforge render -f examples/arcane_automaton_knight.mforge -o knight_skel.png --aov skeleton --w 600 --h 800
meshforge gif -f examples/arcane_automaton_knight.mforge -o knight_spin.gif --turntable --res 380 --frames 24 --fps 15
meshforge filmstrip -f examples/arcane_automaton_knight.mforge -o knight_strip.png --cols 4 --rows 2 --cell 280 --cam hero_3q
```

---

### 2. Custom 3D Animation & Parametric Anime VFX (Zero Hardcodes)

Compose **original characters, custom skeletons, multi-beat combat animations, weapon hand-to-world transfers (`space_switch`), and painterly multi-layer anime VFX** entirely from Layer-1 primitives — **no `anim_preset`, no `fx_anime` hardcodes, no external video/GIF tools**.

<div align="center">
<img src="docs/demo-shadow-cleave-strip.png" width="880" alt="4-Panel Portrait Animation Filmstrip: Anticipation, Charge & Leap, Void Cleave, Impact" />
<br />
<em><b>100% Parametric 4-Beat "Shadow Void Cleave" Filmstrip</b> (<code>1440×640</code>, 4× <code>360×640</code> portrait panels via <code>meshforge filmstrip --times 0.0,0.35,0.65,1.0 --cell 360 --cell-h 640</code>): 23-bone custom chibi-heroic Shadow Knight built with curved <code>plate</code> + <code>rim_only=1</code> armor, pleated <code>drape</code> cloak, seamless <code>extrude2d</code> Runic Greatsword, <code>space_switch</code> ground plunge, Catmull-Rom <code>ribbon_curve crescent=1</code> energy slashes with <code>ramp/fade_u/fade_v/streaks/alpha_noise</code>, dual-tone <code>vfx_lightning solid=1</code>, timed <code>key vis</code> phases, and beat-locked <code>emitter t0/t1</code> bursts.</em>
</div>

<br />

| Shadow Knight — Void Cleave (0 Presets) | Shadow Monarch — Dual-Blade Slash | Anti-Magic Crimson Cleave | Hollow Purple (R6 + `impact_frame`) |
| :---: | :---: | :---: | :---: |
| <img src="docs/demo-shadow-cleave.gif" width="185" alt="Shadow Knight Void Cleave GIF" /> | <img src="docs/demo-solo-leveling-anim.gif" width="220" alt="Shadow Monarch Dual-Blade Slash GIF" /> | <img src="docs/demo-black-clover-anim.gif" width="220" alt="Anti-Magic Crimson Cleave GIF" /> | <img src="docs/demo-gojo-hollow-purple.gif" width="220" alt="Hollow Purple Anime VFX GIF" /> |
| *Custom 23-bone rig + `space_switch` + feathered crescent & shards* | *Dual blades + orbiting lightning + glowing rune circle* | *Ink-core `outline_ei` crimson bolts + streaked arc + cracks* | *R6 poses + `cam_fov` punch + B&W `impact_frame` + Polaris Luau* |

#### Crisp Anime Sakuga VFX (`erode` + `alpha_cut` + `vfx_sigil`) & Flipbooks (Pure Rust GIF89a)

<div align="center">
<img src="docs/demo-sakuga-vortex-v2-strip.png" width="880" alt="4-Frame Crisp Sakuga Spirit Slash Vortex Filmstrip using erode, alpha_cut & vfx_sigil" />
<br />
<em><b>Zero-Haze Anime Sakuga VFX Pipeline</b> (<code>erode=amp,freq</code> anisotropic domain-warped flame erosion + <code>alpha_cut=thresh,soft</code> cel-sharp silhouette cutoff + 1-line vector-sharp <code>vfx_sigil</code> geometric magic circle — <code>1.5s</code> CPU render, <code>3.4%</code> whiteout, <code>0</code> fix hints).</em>
</div>

<br />

| Sakuga Vortex (Live GIF) | Inferno Fireball | Action-RPG Slash | Dual-Tone Lightning | Arcane Portal | Healing Aura | 4×4 Sakuga Flipbook |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| <img src="docs/demo-sakuga-vortex-v2.gif" width="120" alt="Crisp Sakuga Vortex GIF" /> | <img src="docs/demo-vfx-fireball.gif" width="120" alt="Fireball VFX GIF" /> | <img src="docs/demo-vfx-slash.gif" width="120" alt="Slash VFX GIF" /> | <img src="docs/demo-vfx-lightning.gif" width="120" alt="Lightning VFX GIF" /> | <img src="docs/demo-vfx-portal.gif" width="120" alt="Portal VFX GIF" /> | <img src="docs/demo-vfx-heal.gif" width="120" alt="Healing Aura VFX GIF" /> | <img src="docs/demo-vfx-flipbook.png" width="120" alt="4x4 VFX Flipbook Atlas" /> |

```text
# Pure Layer-1 Crisp Anime Sakuga Slash (`erode` + `alpha_cut` + 3-stop `ramp`) + 1-Line `vfx_sigil` + Dual-Tone Lightning:
mat m_flame #e60c38 shade=unlit e=#ff1040 ei=1.05 bloom=0.38 blend=alpha o=0.98 ramp=#ff6688,#e60b38,#68041c ramp_mode=center_v fade_u=0.08,0.08 fade_v=0.48,0.48 streaks=14,0.55 erode=0.94,15.0 alpha_cut=0.26,0.035 scroll=-1.8,0
mat m_core  #ffffff shade=unlit e=#ffffff ei=3.1  bloom=0.36 blend=add   o=0.96 ramp=#ffffff,#ffe0ea,#ff1c4c ramp_mode=center_v fade_u=0.08,0.08 fade_v=0.36,0.36 erode=0.42,14.0 alpha_cut=0.22,0.04 scroll=-2.2,0
mat m_sigil #ffffff shade=unlit e=#ffffff ei=1.65 bloom=0.32 blend=add

# Smooth Catmull-Rom crescent flame arc + razor white spine + 1-line vector-sharp 8-point magic circle + lightning
ribbon_curve cleave_flame "0.06,1.46,-0.03;-0.64,1.22,-0.01;-1.20,0.64,0.03;-1.38,-0.14,0.07;-0.22,-1.30,0.07;1.48,0.04,-0.04" w=0.86 segs=64 up=0,0,1 crescent=1 m=m_flame
ribbon_curve cleave_core  "-0.02,1.36,0.06;-0.62,1.12,0.08;-1.08,0.56,0.12;-1.20,-0.14,0.16;-0.20,-1.16,0.16;1.36,-0.02,0.04" w=0.22 segs=56 up=0,0,1 crescent=1 m=m_core
vfx_sigil ground_seal r=1.48 points=8 rings=3 ticks=36 spikes=8 w=0.030 c1=#1ce8ff c2=#ff3a78 c3=#dff6ff @0,0.04,0 m=m_sigil
vfx_lightning cleave_bolt a0=0.4,2.2,0.25 a1=1.2,0.4,0.25 w=0.026 jag=0.24 branches=2 seg=14 m=#ff4278
emitter cleave_sparks sparks @0.0,1.62,0.0 count=56 c1=#ffffff c2=#ff3868 c3=#28e8ff drag=1.1 vortex=2.4 orient=vel curve=pop
```

```bash
# Render portrait 4-beat storyboard filmstrip, animated GIF, numeric ground-clearance QA, and Roblox Luau:
meshforge filmstrip -i skill.mforge -o strip.png --cols 4 --rows 1 --cell 360 --cell-h 640 --times 0.0,0.35,0.65,1.0
meshforge gif       -i skill.mforge -o skill.gif --res 360 --h 480 --frames 24 --fps 18
meshforge query clearance boot_l floor_slab --time 1.0 -i skill.mforge
meshforge roblox-anim -i skill.mforge -o ShadowCleave.luau
```

---

### 3. Complete Game UI Maker & Live 3D Icons (Scale-Only Roblox Export)

Author complete **AAA Anime RPG UIs, Simulator stores, inventories, weapon armories, and combat HUDs** from scratch with zero templates using MeshForge's **UI Micro-DSL**: reusable `comp`/`use` macros, design `token`s, SDF outer neon `glow`, seamless `grad=radial_fade` light orbs, arbitrary widget/text rotation (`rot=-45`), 40+ crisp SDF `icon2d` vectors, **live transparent-alpha 3D models (`icon3d`)**, automated WCAG/layout `--audit`, and **zero-manual-Luau export** (`Offset = 0`, `AnchorPoint = (0.5, 0.5)`, `TextScaled + UITextSizeConstraint`, `UIGradient.Rotation`, `GuiObject.Rotation`) to **Roblox Studio, Godot 4 & Unity**.

<div align="center">
<img src="docs/demo-ui-anime-shadow.png" width="880" alt="Complete 1280x720 Anime Shadow Roblox UI built 100% from scratch in MeshForge UI-DSL" />
<br />
<em><b>Complete 1280×720 "Anime Shadow" Roblox UI — Zero Templates, Zero Figma, Zero External Images</b> (<code>153</code> UI-DSL cmds → <code>269</code> Scale-only layers, <code>--audit</code>: <code>ok: true, issue_count: 0</code>): reusable <code>comp ShadowCard</code> with 10 live-rendered 3D armored shadow warrior busts &amp; Igris crimson plume, soft <code>glow=#hex</code> rarity halos, seamless <code>grad=radial_fade</code> gothic torch &amp; portal lighting, <code>rot=-45</code> diagonal <code>EQUIPPED</code> ribbons, segmented stat bars, radial cooldown gauge, and raw 100% Scale-only Roblox <code>.luau</code> output.</em>
</div>

<br />

| Animated Anime Inventory (Live GIF) | Animated Roblox Store (Live GIF) |
| :---: | :---: |
| <img src="docs/demo-ui-anime-inventory.gif" width="420" alt="Animated Anime Emerald Slanted Inventory UI GIF" /> | <img src="docs/demo-ui-roblox-store.gif" width="420" alt="Animated Roblox Simulator Store UI GIF" /> |
| *Slanted comic ribbons + 3D weapons + animated shimmer & hover* | *Studded frame + 3D icons + rainbow animated Gamepass card* |

| 18-Weapon Live 3D Armory Grid | Action Boss HUD | Cartoon Food Store | Anime Combat HUD |
| :---: | :---: | :---: | :---: |
| <img src="docs/demo-ui-armory18.png" width="210" alt="18-Weapon 3D Armory Grid" /> | <img src="docs/demo-ui-boss-hud.png" width="210" alt="In-Game Action Boss HUD" /> | <img src="docs/demo-ui-food-store.png" width="210" alt="Cartoon Food Simulator Store UI" /> | <img src="docs/demo-ui-black-clover-hud.png" width="210" alt="Anime Combat HUD" /> |

```text
# Pure Layer-1 UI Micro-DSL (Zero Templates — tokens, reusable comp/use, neon glow, radial fade, rotation & live 3D busts):
ui 1280x720 mode=hud title="AnimeShadowUI"
token $obs #0e0c1f
token $vio #8b5cf6
token $cyn #22d3ee

# Seamless soft radial dungeon lighting (zero hard box borders, auto-excluded from audit overlap)
panel bg_portal rect=320,40,640,480 bg=$vio,$obs grad=radial_fade stroke=0 op=0.45 role=backdrop

# Reusable Shadow Unit Card component with live inline 3D bust + rarity outer glow + rotated -45° ribbon
comp ShadowCard rarity=#f43f5e label="SECRET" dsl="" yaw=20 {
  panel frame rect=0,0,152,188 bg=#16132b,#0a0818 border=$rarity stroke=2 rad=10 glow=$rarity glow_r=14 glow_op=0.50
  panel spot  rect=8,8,136,120 bg=$rarity,#0a0818 grad=radial_fade stroke=0 op=0.35 role=fx
  icon3d unit rect=10,12,132,126 yaw=$yaw pitch=8 dsl="$dsl"
  path   rib  "M 0,42 L 42,0 L 66,0 L 0,66 Z" rect=0,0,66,66 bg=$cyn,#0284c7 grad=45 stroke=0
  text   eq   "EQUIPPED" rect=-6,14,68,18 fg=#ffffff font=montserrat font_px=10 align=center rot=-45
  badge  tag  "$label" rect=82,8,62,20 bg=#3b0a1a,#1f060e border=$rarity stroke=1 rad=6 font_px=10
  text   lvl  "LV. 80" rect=10,144,64,18 fg=#e2e8f0 font=montserrat font_px=12
  text   st   "[#fbbf24]★★★★★[/]" rect=10,164,132,18 font_px=13 align=center
}

use ShadowCard id=c1 x=250 y=250 rarity=#f43f5e label="SECRET" yaw=18 dsl="env void_purple; mat a #141224 r=0.25 m=0.8; plate chest w=0.8 h=0.8 m=a; sphere eyes 0.1 @0,0.6,0.3 m=#c084fc"
btn btn_arise "ARISE" rect=910,510,118,38 bg=#a855f7,#6d28d9 border=#e9d5ff stroke=2 skew=14 glow=#a855f7 glow_r=14 font=montserrat font_px=15
```

```bash
# Render PNG, run WCAG + layout audit (ok: true), and export raw 100% Scale-only Roblox Luau:
meshforge ui-dsl anime_shadow.uidsl -o anime_shadow.png --audit --roblox AnimeShadowUI.luau
meshforge ui-grid anime_inventory -o inv.png -o inv.gif --roblox AnimeInventory.luau
```

---

### 4. Watertight Solid Modeling, `f64` CSG & Craftsmanship Lint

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

### 5. AAA Voxel Sculpting & Anime Dioramas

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

### 6. Character Rigging, BVH Mocap, Lip-Sync & Game Kits

- **Full Skeleton, Physics & Animation Engine**: Custom arbitrary bones (`rig <id> bone ...`, `add_bone`, `bone_chain`, `rig_mirror`), plus Humanoid, Roblox R6/R15, Mixamo, Quadruped & Dragon rigs · DQS/LBS + Voxel-Heat skinning · 2-bone & FABRIK IK + spring bones · **Full `.glb` rigged asset import (`import_glb`)** · **Native `.bvh` mocap import + `foot_lock=1`** · **Voronoi `fracture`, `sim_rigid` & PBD `sim_cloth`** · **Text-to-ARKit15 lip-sync** · **Lossless Space Switching (`space_switch`)** · **Bone-driven corrective morph drivers (`driver`)**.
- **Direct Engine Export**: Autodesk-validated **Binary FBX 7.4** (`-Z` front, zero Blender), hierarchical instanced **`.glb`** (with `skins`, `animations`, morph `targets` & multi-material primitives), frame-exact **`sfx-sync` WAV timelines**, and one-command packs for **Roblox, Godot 4, Unreal 5 & Unity**.

| 27-Bone Cyber-Samurai (Live GIF) | X-Ray Skeleton & COM AOV | Rigged Hero Slash (`hero_rig`) | Roblox R15 Cyber-Ninja | Lava Drake Boss |
| :---: | :---: | :---: | :---: | :---: |
| <img src="docs/demo-cyber-samurai-anim.gif" width="170" alt="27-Bone Cyber-Samurai Action GIF" /> | <img src="docs/demo-cyber-samurai-skeleton.png" width="170" alt="X-Ray Skeleton & COM Plumb-Line AOV" /> | <img src="docs/demo-hero-rig.gif" width="170" alt="Rigged Hero Slash GIF" /> | <img src="docs/demo-roblox-r15.gif" width="170" alt="Roblox R15 Cyber-Ninja GIF" /> | <img src="docs/demo-boss-dragon.gif" width="170" alt="Rigged Lava Drake Boss GIF" /> |

| FPS Plasma Rifle (`sci_fi_rifle`) | 1-Line `forge katana` | 45-Part Vanguard Mech (`robot`) | Modular Dungeon Kit (`dungeon_kit`) |
| :---: | :---: | :---: | :---: |
| <img src="docs/demo-sci-fi-rifle.png" width="210" alt="FPS Plasma Rifle" /> | <img src="docs/demo-forge-katana.png" width="210" alt="Seeded Parametric Cyber Katana" /> | <img src="docs/demo-robot.png" width="210" alt="45-Part Vanguard Mech" /> | <img src="docs/demo-dungeon-kit.png" width="210" alt="Modular Fantasy Dungeon Kit" /> |

```text
# Retarget external mocap, switch weapon ownership mid-clip, and generate dialogue lip-sync in 3 lines:
import_bvh hero walk_clip assets/cmu_walk.bvh scale=auto fps=30
space_switch sword 0.45 hero:hand_r keep=1
lipsync head_mesh intro "Forged in pure Rust!" t0=0.0 dur=2.0 amp=0.85 blink=1
```

---

### 7. BVH Path Tracing, SDF, 3D Fur/Moss & 2K Procedural PBR

Dual CPU renderers (fast GGX + SSAO + HDR Compositor `post` rasterizer AND **SAH-BVH Monte Carlo Path Tracer** with full shader parity: `post` FX, `erode`/`alpha_cut` sakuga VFX, backlit `vol` smoke, burning `dissolve`, curvature `edge`/`cavity`, refractive `water`, albedo-demodulated À-Trous denoiser, clearcoat, sheen, iridescence & SSS), **organic SDF sculpting + quad-dominant `retopo` + unified parametric surface `coat:`**, **geometry-driven multi-layer texture graphs (`tex=graph:...` with `mesh_curv`/`mesh_cav`/`mesh_ao`/`world_up`/`thickness`)**, **parametric skies**, and **11 diagnostic AOV modes** (`wire`, `normal`, `depth`, `uv`, `clay`, `id`, `skeleton` X-ray):

<div align="center">
<img src="docs/demo-jungle-gorilla.png" width="840" alt="Path-Traced Organic SDF Jungle Titan Gorilla with 3D Fur, Moss & Rainforest Canopy" />
<br />
<em>100% pure-Rust non-voxel organic creature & environment (263,560 triangles, ~3,791 DSL tokens): smooth SDF gorilla body/head/5-finger hands + <code>coat:shape=strand</code> (7,650 curved 3D hair locks) + patchy moss coat + multi-leaf botanical <code>foliage</code> + stepped mossy temple waterfall, rendered with MeshForge's CPU BVH Path Tracer (40 spp, zero GPU / zero Blender).</em>
</div>

<br />

| Refractive Mana Potion | Lofted GT Supercar | SDF Stylized Oak | Verlet Cloth Banner |
| :---: | :---: | :---: | :---: |
| <img src="docs/demo-crystal-potion.png" width="215" alt="Refractive Crystal Mana Potion" /> | <img src="docs/demo-car.png" width="215" alt="Path-Traced GT Supercar" /> | <img src="docs/demo-tree.png" width="215" alt="SDF Stylized Cartoon Oak" /> | <img src="docs/demo-knight-banner.png" width="215" alt="Verlet Cloth Banner" /> |

<div align="center">
<img src="docs/demo-textures-sheet.png" width="840" alt="MeshForge Procedural PBR Texture Lab" />
<br />
<em>23 tileable procedural PBR materials + <code>tex=graph:...</code> composable multi-layer node shader + <code>pbr_from_albedo</code> to turn any single PNG into full PBR maps in &lt;0.2s.</em>
</div>

```text
# Compose arbitrary procedural PBR shaders + parametric cosmic skies directly in DSL (zero Rust edits):
env void zenith=#04081a horizon=#ff6b4a sun=0.35,0.06,-0.93 stars=1.0 nebula=0.9 neb_c1=#8833ff neb_c2=#22ccff clouds=0.6 void=1
mat cosmic #111827 r=0.22 m=0.75 tex=graph:warped,c1=#050814,c2=#7a2cff,s=2.5,warp=0.4|voronoi_edge,c1=#000000,c2=#22d3ee,s=4,blend=add,ch=em,lo=0.65,hi=0.95
sphere orb 1.2 @0,1.2,0 m=cosmic; mod orb coat:shape=crystal,n=180,len=0.22,w=0.06,c1=#3b0764,c2=#22d3ee
```

---

## AI Agent & MCP Integration

MeshForge speaks standard **MCP JSON-RPC 2.0 over stdio** and pairs it with **`<2 ms` numeric introspection** so agents verify contacts, point-to-triangle clearances, watertightness, cross-sections, and bone world poses *before* spending multimodal vision tokens. Auto-configure **Antigravity, Cursor, Claude Desktop, Claude Code, Windsurf, or VS Code** in 1 command (safe JSON merge + `.bak` backup):

```bash
meshforge setup                                        # interactive wizard (or --auto for CI/scripts)
meshforge setup --client cursor,claude,antigravity     # target specific AI editors
meshforge setup --dry-run                              # preview without modifying files
meshforge setup --uninstall                            # cleanly remove MeshForge MCP entries
```

Or print raw JSON for manual pasting:

```bash
meshforge mcp-config --client generic --profile all    # or --client vscode | --profile core
```

```json
{
  "mcpServers": {
    "meshforge": {
      "command": "/path/to/meshforge",
      "args": ["mcp"]
    }
  }
}
```

- **1-Turn Fused Execution**: `scene_exec({ dsl, atomic: true, summary: "delta", critique: true, out: ["preview.png", "asset.glb"] })` builds, checks craftsmanship, renders, and exports in a **single tool call**.
- **Numeric Truth (`spatial_query` / `meshforge query`)**: `ray`, exact surface-distance `clearance`, `contacts`, `bones --time`, `obj`, `stats`, `invariants`, `section`, `craft`, and dry-run `lint`.
- **Diagnostic Visual QA**: `--aov id` (Cryptomatte object masks), `--aov skeleton` (X-ray rig + IK + COM plumb-line), `--qa-sheet` (6-panel turnaround), and `meshforge qa-diff render.png ref.png`.

### Token Economics (Measured on Real Scenes)

| Scene | MeshForge Micro-DSL | Equivalent Raw `.obj` | Tokens Saved |
| :--- | :---: | :---: | :---: |
| **3-Axis CSG Quantum Vault** (`preset csg_vault`) | **~176 tok** | ~733,177 tok | **`-99.98%` (4,166x)** |
| **Lich Warden Boss Sculpt** (`preset lich_warden`) | **~3,707 tok** | ~4,743,244 tok | **`-99.92%` (1,280x)** |
| **Jungle Titan Gorilla Diorama** (`demo-jungle-gorilla.png`) | **~3,791 tok** | ~2,745,468 tok | **`-99.86%` (724x)** |
| **Arcane Automaton Knight + IK Slash** (`arcane_automaton_knight.mforge`) | **~14,364 tok** | ~1,804,723 tok | **`-99.20%` (125x)** |
| **Cartoon Forest Diorama** (`preset forest`) | **~707 tok** | ~539,524 tok | **`-99.87%` (763x)** |
| **45-Part Vanguard Mech** (`preset robot`) | **~719 tok** | ~358,383 tok | **`-99.80%` (498x)** |
| **6-Part Solid CAD Showcase** (`demo-solid-cad.png`) | **~372 tok** | ~81,675 tok | **`-99.54%` (220x)** |

---

## Multi-Engine Game Export

| Engine | Ready-to-Import Output |
| :--- | :--- |
| **Roblox Studio & Polaris** | Binary **FBX 7.4** (`-Z` front), Scale-only (`Offset=0`) `ScreenGui` `.luau` with native `UIListLayout`/`UIGridLayout`, `roblox-anim` `KeyframeSequence` Luau, `<250`-line `--!strict` `Skill.Play`, `VfxPack.luau`, `AssetIds.luau` Open Cloud auto-upload |
| **Godot 4** | `.glb` (skins, baked anims, morphs, multi-material) + `-col`/`-convcol` collisions + packed ORM + `.gdshader` + native auto-layout `godot_ui.tscn` (`HBoxContainer`/`VBoxContainer`/`GridContainer`/`ScrollContainer`) + `.wav` SFX |
| **Unreal Engine 5** | `_LOD0/1/2.glb` + `UBX_`/`UCX_`/`USP_` collision hulls + `T_*_D/N/ORM.png` + `MF_*.hlsl` + `import_ue5.py` + native auto-layout UMG (`ue5_umg.json` + `import_umg_ue5.py`) + `.wav` SFX |
| **Unity** | Standard `.glb` + `4x4` VFX flipbooks + native Flexbox `unity_ui.uxml` / `.uss` UI Toolkit (`ScrollView`) + `.wav` SFX |

---

## Quickstart

### Option A — 1-Command Installer (Recommended, No Rust Required)
- **Windows (PowerShell):** `irm https://raw.githubusercontent.com/Davissss2/MeshForge/main/install.ps1 | iex`
- **macOS / Linux:** `curl -fsSL https://raw.githubusercontent.com/Davissss2/MeshForge/main/install.sh | sh`
- **Manual Download:** grab the standalone binary from [Releases](https://github.com/Davissss2/MeshForge/releases) (published automatically on every `v*` tag with `SHA256SUMS.txt` + SLSA Build Provenance) and run `meshforge setup` (or double-click on Windows).

### Option B — Build from Source (Rust 1.75+ · Only 3 Minimal Crates: `serde`, `serde_json`, `flate2`)

```bash
cargo install --git https://github.com/Davissss2/MeshForge
meshforge setup
```

Or clone and build locally:

```bash
git clone https://github.com/Davissss2/MeshForge.git
cd MeshForge
cargo build --release
cargo test
```

### Start a Modular Project in 10 Seconds (Zero Hardcodes)

```bash
# 1) Auto-configure MCP for your AI editors & verify installation
meshforge setup --auto
meshforge doctor

# 2) Scaffold a clean modular project (`include` + `param` + auto-layout HUD + batch manifest)
meshforge init my_project
meshforge batch my_project/meshforge.json

# 3) Override any color, size, or title live from CLI without editing the script
./target/release/meshforge render -i my_project/scene.mforge --var accent=#f97316 -o my_project/out/orange.png --res 960
./target/release/meshforge ui-dsl -i examples/responsive_hud.uidsl --var accent=#f43f5e --var title="CRIMSON RAID" -o hud.png --audit
```

### 7 Commands to Try Right Now

```bash
# 1) Arcane Automaton Knight: ultra hero render, 360° turntable GIF, 4x2 combat filmstrip & numeric stats (0 presets!)
./target/release/meshforge render -f examples/arcane_automaton_knight.mforge -o knight.png --w 600 --h 800 --quality ultra
./target/release/meshforge gif -f examples/arcane_automaton_knight.mforge -o knight_spin.gif --turntable --res 380 --frames 24 --fps 15
./target/release/meshforge filmstrip -f examples/arcane_automaton_knight.mforge -o knight_strip.png --cols 4 --rows 2 --cell 280 --cam hero_3q

# 2) Complete zero-template Game UI with neon glow, radial light orbs, rotated ribbons, 3D icons & Scale-only Roblox Luau
./target/release/meshforge ui-dsl examples/black_clover_hud.uidsl -o preview.png --audit --roblox GameUI.luau

# 3) Portrait/widescreen animation storyboard filmstrip + GIF + Roblox animation Luau (0 ffmpeg)
./target/release/meshforge filmstrip -i examples/solo_leveling_slash.mforge -o strip.png --cols 4 --rows 2 --cell 320 --aspect 16:9
./target/release/meshforge gif       -i examples/black_clover_antimagic.mforge -o skill.gif --res 480 --aspect 16:9 --frames 20 --fps 15
./target/release/meshforge roblox-anim -i examples/arcane_automaton_knight.mforge -o KnightSlash.luau

# 4) Watertight solid enclosure with selective bevel + hollow shell + multi-material GLB & PNG
./target/release/meshforge exec --strict "mat body #243447 r=0.3 m=0.7; mat gold #e4b64c r=0.2 m=0.95; box enc 2,1,1.4 @0,0.5,0 m=body; bevel enc vertical 0.18 3; shell enc 0.1 open_top; face_mat enc bevel gold; assert watertight enc" -o enc.png -o enc.glb --res 720

# 5) AAA Voxel Gojo Hollow Purple render + Binary FBX 7.4
./target/release/meshforge exec "preset gojo_voxel" -o gojo.png -o gojo.fbx --res 768 --square

# 6) 4x4 Sakuga VFX flipbook atlas (0 GPU)
./target/release/meshforge vfx lightning -o bolt_4x4.png --cols 4 --rows 4 --res 128

# 7) Procedural Game SFX + deterministic variations + numeric Audio QA & spectrogram PNG (0 ffmpeg)
./target/release/meshforge sfx slash -o slash.wav --variations 3 --autofix --audit --strict --spectrogram slash_spec.png

# 8) Complete multi-engine game bundle (roblox | godot | unreal | unity)
./target/release/meshforge export-game godot --preset hero_rig -o hero_godot4.zip
```

---

<details>
<summary><b>Full Micro-DSL Cheatsheet (UI-DSL, Parametric Anim & VFX, Solid CAD, CSG, Voxel, Rigging & Mocap)</b></summary>

```text
# 1. Complete Zero-Template UI Micro-DSL (meshforge ui-spec)
ui 1280x720 mode=hud title="MyGameUI"
token $accent #8b5cf6
comp Card title="UNIT" glow_c=#f43f5e dsl="" {
  panel bg rect=0,0,160,190 bg=#16132b,#0a0818 border=$glow_c rad=10 glow=$glow_c glow_r=14 glow_op=0.55
  panel halo rect=10,10,140,120 bg=$glow_c,#0a0818 grad=radial_fade stroke=0 op=0.35 role=fx
  icon3d bust rect=10,12,140,124 yaw=18 pitch=8 dsl="$dsl"
  text rib "EQUIPPED" rect=-6,14,68,18 fg=#fff font=montserrat font_px=10 rot=-45
}
use Card id=c1 x=240 y=220 title="IGRIS" glow_c=#f43f5e dsl="env void_purple; plate p w=0.8 h=0.8 m=#141224"
icon2d ico_shop shop rect=32,420,28,28 fg=#e2e8f0   # 40+ SDF vector icons: helmet|dice|scroll|shop|book|volume|skull|hand|slash|portal|...

# 2. Curved Armor Plates, Draped Cloth, Inline World-Space IK, Custom Bones & Layered VFX (Zero Hardcodes)
plate chest w=0.42 h=0.30 thick=0.025 curve_x=90 curve_y=36 wt=1.1 wb=0.8 ridge=0.02 [rim_only=1 rim_w=0.02 rim_h=0.01 center=1]
drape tabard wt=0.22 wb=0.26 h=0.44 wrap=24 billow=14 pleats=4 fold=0.01 point=0.08 [rim_only=1 center=1]
sweep blade "0,0,0,0.9|0,0.9,0,0.1" profile=blade w=0.14 h=0.024
rig sk bone hips none 0,0.52,0 0,0.72,0
add_bone sk chest hips 0,0.28,0; bone_chain sk cape chest 3 0,-0.25,-0.08 spring=1
attach helm_* sk:head keep; parent pad_* arm_pivot keep
kf sk 0.00 hips=p:0,0,0|r:10,0,0 chest=12,-20,0
kf sk 0.65 hips=p:0,0.45,0.1|r:-12,35,0 hand_r=@0.9,1.2,0.3|pole:0.6,1.4,-0.25|r:40,-20,-30
space_switch sword 1.00 world keep=1                # Losslessly serialized in .mforge!
key slash_arc vis 0.00 0 ease=step; key slash_arc vis 0.55 1 ease=step; key slash_arc vis 0.85 0 ease=step
mat m_arc #a855f7 e=#c084fc ei=1.2 blend=alpha ramp=#fff,#ff1c4a,#10dcff fade_u=0.08,0.08 fade_v=0.45,0.45 streaks=12,0.55 erode=0.90,14.0 alpha_cut=0.25,0.04 scroll=-2.0,0
ribbon_curve slash_arc "0,2.2,0;1.1,1.6,0.2;1.3,0.6,0.1;0,0.1,0" w=0.78 segs=56 crescent=1 up=0,0,1 m=m_arc
vfx_sigil magic_seal r=1.5 points=8 rings=3 ticks=36 spikes=8 w=0.03 c1=#22e8ff c2=#ff3878 c3=#ffffff @0,0.04,0
vfx_lightning arc_bolt a0=0.4,2.1,0.2 a1=1.2,0.4,0.2 w=0.035 jag=0.26 branches=3 solid=1
emitter impact_sparks sparks @0.4,0.1,0.2 t0=0.95 t1=1.25 oneshot=1 count=48 speed=4.0 c1=#fff c2=#22d3ee c3=#8b5cf6

# 3. Watertight Solid Modeling, Selectors, f64 Batch CSG & Assertions
box plate 4,0.4,2 @0,0.2,0; cyl _hole 0.25,1 @0,0.2,0
bool sub plate _hole at=-1.2,0,-0.5|-1.2,0,0.5|1.2,0,-0.5|1.2,0,0.5 strict=1
bevel box1 vertical|top_rim|bottom_rim|outer_rim|sharp 0.15 3
shell box1 0.10 open_top|front|bottom|none
inset box1 top|front|sides 0.15 -0.08
face_mat box1 top|sides|bevel <mat|#hex>
assert watertight all; assert grounded all 0.0; assert clearance a b >= 0.01

# 4. Composable PBR Materials, Parametric Skies & Surface Coat
env void zenith=#04081a horizon=#ff6b4a stars=1.0 nebula=0.8 neb_c1=#8833ff neb_c2=#22ccff clouds=0.6 void=1
mat nebula_m #111827 tex=graph:warped,c1=#050814,c2=#7a2cff,s=2.5|stars,c1=#ffffff,s=18,blend=add,ch=all
mod rock coat:shape=clump|strand|spike|crystal|scale|leaf,n=500,len=0.14,w=0.04,droop=0.35,c1=#2a1e16,c2=#7c624a

# 5. GLB/BVH Import, Physics (Fracture/Rigid/Cloth), Retopo, Lip-Sync & Procedural SFX
import_glb hero assets/character.glb scale=1 rig=1 anim=1
import_bvh hero walk assets/walk.bvh scale=auto fps=30 foot_lock=1
mod hero_mesh retopo:target=2000,loops=1,crease=38
fracture wall cells=8 seed=7 gap=0.015; sim_rigid wall_* clip=shatter dur=1.5 explode=3.0
sim_cloth cape clip=cloth dur=1.5 frames=12 pin=top rig=hero wind=2,0,0 stiff=0.85
lipsync head_mesh talk "Hello world!" t0=0 dur=2.0 amp=0.85 blink=1
driver bicep morph:bulge from hero:upper_arm_r rx min=0 max=90 w0=0 w1=1
sfx_def slash_hit "sfx hit dur=0.35 | layer noise:pink lp=5000->800 env=0.01,0.1,0,0.2 | layer fm f=320->60 fm=2.4,5,0.1"
sfx 0.45 slash_hit vol=1.0 pan=0.0
```

</details>

---

## Built-In AI Agent Skills (Tool Ownership Matrix)

Modular progressive-disclosure guides under [`.agents/`](.agents/) — explicitly tagged **`[MESHFORGE]`** so AI agents never confuse MeshForge's zero-Blender engine with external Blender, FigCraft, or Roblox Studio pipelines:

| Skill / Rule | Owner / Engine | Scope |
| :--- | :--- | :--- |
| [`meshforge-core.md`](.agents/rules/meshforge-core.md) | **MeshForge Core** | Invariants, 2-Layer Generality Rule, headless-only policy & tool routing matrix |
| [`meshforge-ai-first`](.agents/skills/meshforge-ai-first/SKILL.md) | **MeshForge Engine** | AI-First vision, numeric-before-vision QA (`query`/`lint`) & parity roadmap |
| [`meshforge-architecture`](.agents/skills/meshforge-architecture/SKILL.md) | **MeshForge Rust Codebase** | Module map, caches & modification runbooks |
| [`meshforge-dsl-modeling`](.agents/skills/meshforge-dsl-modeling/SKILL.md) | **MeshForge 3D/Rig/VFX** | Solid CAD, SDF, lofting, CSG, crisp sakuga VFX (`erode`/`alpha_cut`/`vfx_sigil`) & BSDF tuning |
| [`meshforge-ui-maker`](.agents/skills/meshforge-ui-maker/SKILL.md) | **MeshForge Game UI** | Pure-Rust Game UI Maker, 3D icon sheets, WCAG + safe-area `--autofix --audit` & 4-engine auto-layout export |
| [`meshforge-sfx-audio`](.agents/skills/meshforge-sfx-audio/SKILL.md) | **MeshForge Procedural SFX** | Pure-Rust DSP synth, 36 presets, variations, numeric `sfx-audit --autofix` & clip `sfx-sync` |
| [`meshforge-rendering-qa`](.agents/skills/meshforge-rendering-qa/SKILL.md) | **MeshForge Renderers** | CPU GGX rasterizer, BVH Path Tracer (full parity), AOVs (`id`/`skeleton`) & `qa-diff` QA |
| [`meshforge-mcp-cli`](.agents/skills/meshforge-mcp-cli/SKILL.md) | **MeshForge CLI/MCP** | Headless CLI flags, MCP JSON-RPC tools (`core\|sfx\|roblox\|ui\|all`) & GLB/FBX/Roblox/Godot/Unity/UE5 exporters |

---

## Contributing & License

Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) for our 2-Layer Composable Architecture ("Generality Rule"), zero-warning build checks, and PR checklist.

MIT License — see [LICENSE](LICENSE).
