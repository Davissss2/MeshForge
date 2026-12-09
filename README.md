<div align="center">

<img src="docs/banner.jpg" alt="MeshForge — Headless 3D Studio & Procedural PBR Engine for AI Agents" width="100%" />

<br />

<img src="docs/logo.jpg" alt="MeshForge Logo" width="84" />

# MeshForge

**Headless 3D Modeling Studio, AAA Layered VFX Compositor, Character Rigging & Animation Engine, Balanced-BSP CSG & MCP Server Built for AI Agents.**

*Blender-class SDF sculpting, Catmull-Rom lofting, AAA multi-layer VFX, 19-bone character rigging + glTF 2.0 skinning & BVH path tracing in a single ~1.8 MB Rust binary — 99%+ fewer LLM tokens, ~8 MB RAM, zero runtime dependencies.*

[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)](https://www.rust-lang.org/)
[![Binary Size](https://img.shields.io/badge/Binary-~1.8%20MB-22d3ee)](#benchmarks)
[![RAM](https://img.shields.io/badge/Headless%20RAM-~8%20MB-3ddc84)](#benchmarks)
[![VFX & Rigging](https://img.shields.io/badge/AAA%20VFX%20%2B%20Rigging-glTF%20Skins%20%26%20Flipbooks-ff6600)](#aaa-layered-vfx-character-rigging--animations)
[![Game Engines](https://img.shields.io/badge/Export-Godot%204%20%7C%20Unreal%205%20%7C%20Roblox-3ddc84)](#multi-engine-game-export-godot-4--unreal-5--roblox)
[![Path Tracer](https://img.shields.io/badge/Renderer-GGX%20%2B%20BVH%20Path%20Tracer-f39c12)](#visual-showcase)
[![MCP Ready](https://img.shields.io/badge/MCP-JSON--RPC%202.0-e67e22)](#mcp-integration)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

[Visual Showcase](#visual-showcase) • [Why MeshForge?](#why-meshforge) • [Benchmarks](#benchmarks) • [Quickstart](#quickstart) • [MCP Integration](#mcp-integration) • [Micro-DSL](#micro-dsl-cheatsheet)

</div>

---

## Visual Showcase

*Every render and animated GIF below was generated 100% headlessly by MeshForge in pure Rust (**zero GPU, zero Blender, zero external assets**):*

### AAA Layered VFX, Character Rigging & Animations

| Inferno Fireball VFX (`preset vfx_fireball`) | Sword Slash VFX (`preset vfx_slash`) | Arcane Portal VFX (`preset vfx_portal`) |
| :---: | :---: | :---: |
| <img src="docs/demo-vfx-fireball.gif" width="290" alt="MeshForge AAA Layered Fireball VFX Animation" /> | <img src="docs/demo-vfx-slash.gif" width="290" alt="MeshForge AAA Sword Slash VFX Animation" /> | <img src="docs/demo-vfx-portal.gif" width="290" alt="MeshForge AAA Arcane Portal VFX Animation" /> |
| *Flowmap distortion + flames + Voronoi + 1.1s shockwave interval* | *Curved 3D `vfx_arc` ribbon + alpha dissolve + HDR edge glow* | *Polar-UV vortex + Voronoi caustics + rotating hex sigil* |

| Rigged Hero — Combat Slash (`preset hero_rig`) | Rigged Hero — Walk Cycle (`anim_preset hero walk`) | 4x4 Game-Engine Flipbook Atlas (`meshforge vfx`) |
| :---: | :---: | :---: |
| <img src="docs/demo-hero-rig.gif" width="290" alt="MeshForge Rigged Hero Slash Animation" /> | <img src="docs/demo-hero-walk.gif" width="290" alt="MeshForge Rigged Hero Walk Cycle Animation" /> | <img src="docs/demo-vfx-flipbook.png" width="290" alt="MeshForge 4x4 VFX Spritesheet Flipbook Atlas" /> |
| *19-bone humanoid rig + LBS skinning + attached blade + slash VFX* | *Same rig + smooth locomotion clip + glTF 2.0 `skins` & `animations`* | *16-frame additive spritesheet ready for Unreal / Unity / Godot* |

### Game-Ready Presets (Roblox R15, Bosses, FPS Weapons, Dungeons & Storm/Heal VFX)

| Roblox R15 Cyber-Ninja (`preset roblox_r15`) | Lava Drake Boss (`preset boss_dragon`) | Thunderstrike VFX (`preset vfx_lightning`) |
| :---: | :---: | :---: |
| <img src="docs/demo-roblox-r15.gif" width="290" alt="MeshForge Roblox R15 Cyber-Ninja" /> | <img src="docs/demo-boss-dragon.gif" width="290" alt="MeshForge Lava Drake Boss" /> | <img src="docs/demo-vfx-lightning.gif" width="290" alt="MeshForge Thunderstrike VFX" /> |
| *Exact 15 R15 bones + katana on `RightHand` + walk anim* | *Quadruped SDF rig + molten breath cone + sparks* | *3D jagged branching bolts + shockwave + sparks* |

| Healing Sanctuary (`preset vfx_heal`) | FPS Plasma Rifle (`preset sci_fi_rifle`) | Modular Dungeon Kit (`preset dungeon_kit`) |
| :---: | :---: | :---: |
| <img src="docs/demo-vfx-heal.gif" width="290" alt="MeshForge Healing Sanctuary VFX" /> | <img src="docs/demo-sci-fi-rifle.png" width="290" alt="MeshForge FPS Plasma Rifle" /> | <img src="docs/demo-dungeon-kit.png" width="290" alt="MeshForge Modular Dungeon Kit" /> |
| *Emerald-gold hex dome + fading beam + motes* | *Holo-sight + muzzle socket + burst flash* | *NavMesh floor + twin fire torches + loot chest* |

### BVH Path-Traced Organic SDF & Aerodynamic Lofting (`--pathtrace`)

| Aerodynamic Lofted GT Supercar (`preset car`) | Stylized Cartoon Oak (`preset tree`) | Cartoon Forest Diorama (`preset forest`) |
| :---: | :---: | :---: |
| <img src="docs/demo-car.png" width="290" alt="MeshForge Path-Traced Lofted GT Supercar" /> | <img src="docs/demo-tree.png" width="290" alt="MeshForge Path-Traced Stylized Cartoon Tree" /> | <img src="docs/demo-forest.png" width="290" alt="MeshForge Path-Traced Cartoon Forest Diorama" /> |
| *Single Catmull-Rom loft monocoque + clearcoat lacquer* | *SDF Surface Nets roots/boughs + SSS canopy clouds* | *Oak + Sakura + SDF Pine + mushrooms (~631 tok vs ~190k OBJ)* |

### Hard-Surface PBR, Balanced-BSP CSG & 4-View AI Contact Sheets

| Vanguard Mech (`preset robot`) | Sanctuary Rotunda (`preset temple`) | Recon Drone (`preset drone`) |
| :---: | :---: | :---: |
| <img src="docs/demo-robot.png" width="290" alt="MeshForge Vanguard Robot Render" /> | <img src="docs/demo-temple.png" width="290" alt="MeshForge Marble Temple Render" /> | <img src="docs/demo-drone.png" width="290" alt="MeshForge Recon Drone Render" /> |
| *45 beveled parts (~719 tok vs ~129k OBJ)* | *Pantheon dome + capitals + golden astrolabe* | *Catmull-Rom conduits + colored bounce lights* |

<div align="center">
<img src="docs/demo-csg-sheet.png" width="560" alt="MeshForge 3-Axis CSG Quantum Vault 4-View Contact Sheet" />
<br />
<em>3-Axis Balanced-BSP CSG Quantum Vault (<code>preset csg_vault</code>) — auto-framed 4-View AI Contact Sheet (~176 tok vs ~257k OBJ, -99.93%)</em>
</div>

---

## Why MeshForge?

Traditional 3D tools (Blender, Maya, Three.js scripts) burn tens of thousands of LLM tokens, demand gigabytes of RAM, require GPU drivers in headless CI/servers, and fail silently when AIs miscalculate coordinates.

- **Ultra-Low-Token Micro-DSL**: Build beveled, CSG-carved, PBR-textured 3D models in **100–700 tokens** instead of 100,000+ tokens of raw geometry (**99.4%–99.93% token reduction**).
- **Single ~1.2 MB Native Binary**: Zero Python, zero Node.js, zero Electron, zero Blender install, zero CDN. Runs identically on desktop and headless servers.
- **Blender-Class Modeling + Organic Sculpting + AI Superpowers**:
  - **26 Primitives & Sculpt Generators**: **Implicit SDF Surface Nets Sculpting (`sdf`)** with smooth-union/sub for organic clay & cartoon forms, **Catmull-Rom Multi-Section `loft`** for aerodynamic car/ship bodies, `box`, beveled `rbox`, `sphere`, `cyl`, beveled `rcyl`, `cone`, `pyramid`, `torus`, `knot`, `spring`, `plane`, `capsule`, `ico`, `dodeca`, `ring`, `lathe`, concave ear-clipped `extrude`, smooth Catmull-Rom `tube`, `terrain`, `gear`, `arch`, `stairs`, 3D `text`, and `.obj` `import`.
  - **Balanced-BSP CSG Booleans + Crease-Angle Normals**: `bool union | sub | inter` carves clean multi-axis circular bores and pockets with smooth interior shading and razor-sharp edges.
  - **Principled BSDF Materials**: Metallic/Roughness + **Clearcoat (`cc`)** automotive lacquer + **Subsurface Scattering (`sss`)** backlit foliage/wax glow + **18 Procedural PBR Textures** cached in memory.
  - **Dual Pure-Rust CPU Renderers (0 GPU)**:
    - **Fast GGX Studio Rasterizer** (~480 ms/frame at 720p 2x SSAA + SSAO + Soft Shadows + Emissive Bloom + Auto-Framed 4-View Sheets)
    - **Mini-Cycles BVH Monte Carlo Path Tracer (`--pathtrace`)** with multi-bounce GI, true ray-traced clearcoat/metallic reflections, soft area-light penumbras, and Joint-Bilateral À-Trous Edge-Preserving Denoiser!
- **Embedded Blender-Style Desktop Studio**: Run `meshforge` for an instant native desktop window with GGX/ACES WebGL2 PBR viewport, 3D click picking, Blender `G`/`R`/`S` + `X`/`Y`/`Z` modal shortcuts, 6 dynamic lights, animation playback, and real-time bidirectional SSE sync from MCP.
- **AAA Layered VFX Studio ("Texture-on-Texture" + Intervals)**: Stack up to 12 procedural animated patterns (`fbm`, `flames`, `voronoi`, `ridged`, `ring`, `slash`, `swirl`, `sparks`, `hex`, `radial`, `gradient`, `scanline`) with UV panning, rotation, Polar UV mapping, flowmap distortion (`blend=distort`), interval/lifetime triggers (`start`, `dur`, `interval`), animated alpha dissolve (`erode` + HDR `edge_glow`), real-time 60 FPS WebGL2 VFX shaders, CPU bloom rendering, and **4x4/8x8 PNG Flipbook Atlas export**.
- **Character Rigging, Auto-Skinning, 2-Bone IK & Keyframe Animations**: Auto-generate 19-bone `humanoid` or 15-bone `quadruped` skeletons, smooth L/R-isolated Linear Blend Skinning (`bind`), rigid bone prop attachments (`attach`), 2-bone CCD IK (`ik`), keyframe clips (`clip`, `key`, `timeline`), built-in game locomotion/combat presets (`idle`, `walk`, `run`, `slash`, `jump`, `wave`), 60 FPS GPU vertex skinning + X-Ray bone overlay in Studio, and **real glTF 2.0 `.glb` export (`skins`, `JOINTS_0`, `WEIGHTS_0`, `inverseBindMatrices`, `animations`)**.
- **Multi-Engine 1-Click Game Export (Godot 4, Unreal Engine 5, Roblox Studio)**:
  - **Godot 4**: `.glb` with auto-collision suffixes (`-col`, `-convcol`, `-colonly`, `-navmesh`) + LOD1/LOD2 + glTF `skins`, `animations` & Blendshapes (`targets`) + native **`.gdshader`** VFX + **`.tscn`** + **`.gd`** controller + **ORM** packed textures + 4x4 `GPUParticles3D` flipbook.
  - **Unreal Engine 5**: `.glb` with official `UBX_`/`UCX_`/`USP_` collision proxies + LOD0/1/2 + Morph Targets + **HLSL Custom Material** VFX + **`import_ue5.py`** Editor automation + `T_*_ORM` textures + Niagara SubUV flipbook.
  - **Roblox Studio**: Auto-decimated `<= 18k tris/mesh` `.glb` + `.obj` + drag-and-drop **`.rbxmx`** (`Attachment` sockets + `Grid4x4` `ParticleEmitter` VFX) + **`_Setup.luau`** controller + **`SurfaceAppearance`** PBR maps (`Color`/`Normal`/`Roughness`/`Metalness`).
- **Production Exports**: Instanced binary **`.glb` (glTF 2.0)** with embedded PBR/VFX textures + **skeletons, morph targets & animations**, **`.obj`**, binary **`.stl`** (3D printing), **`.png`** + **VFX flipbook atlases**, engine **`.zip`** packs, and reversible **`.mforge`**.

---

## Benchmarks

Measured on Windows x64 (`cargo build --release`, 3 minimal crates: `serde`, `serde_json`, `flate2`):

| Metric | MeshForge v0.3 | Typical Blender / Electron Stack |
| :--- | :--- | :--- |
| **Standalone Binary Size** | **1.20 MB** | 300–800 MB |
| **Live Server RAM** | **~7.2 MB** | 400 MB – 2 GB |
| **5x Full 720p 2x-SSAA GGX+SSAO+Bloom Renders** | **2.40 s total (~480 ms/frame)** | 15–60 s |
| **3-Axis CSG Quantum Vault Token Cost** | **~176 tokens** | ~257,539 tokens (`.obj`, **-99.93%**) |
| **45-Part Vanguard Mech Token Cost** | **~719 tokens** | ~129,510 tokens (`.obj`, **-99.44%**) |

---

## Quickstart

### Build from Source (Rust 1.75+)

```bash
git clone https://github.com/Davissss2/MeshForge.git
cd MeshForge
cargo build --release
```

### 1. Launch Desktop Studio Window

```bash
./target/release/meshforge
# Or headless API/SSE server:
./target/release/meshforge ui --port 3131 --no-open
```

### 2. Headless CLI (One-Shot Build & Export)

```bash
# Build 3-axis CSG machined quantum vault + export instanced GLB + 4-view contact sheet:
./target/release/meshforge exec "preset csg_vault" -o vault.glb -o vault_sheet.png --res 720 --sheet

# Path-traced stylized cartoon tree (SDF Surface Nets + BVH Path Tracer + À-Trous Denoiser):
./target/release/meshforge exec "preset tree" -o cartoon_tree.png --res 720 --pathtrace --samples 40

# Path-traced aerodynamic lofted GT Supercar with clearcoat reflections:
./target/release/meshforge exec "preset car" -o supercar.png -o supercar.glb --res 720 --pathtrace --samples 40

# Export a 4x4 game-engine-ready AAA VFX Flipbook spritesheet:
./target/release/meshforge vfx fireball -o fireball_flipbook.png --cols 4 --rows 4 --res 128

# Build a 19-bone rigged warrior with slash animation + export glTF 2.0 (.glb with skins + animations):
./target/release/meshforge exec "preset hero_rig" -o hero_rigged.glb -o hero_frame.png --time 0.58 --res 720

### Multi-Engine Game Export (Godot 4 / Unreal 5 / Roblox)

# Export complete ready-to-drop .zip bundles (or pass a folder path instead of .zip!):
./target/release/meshforge export-game godot  --preset hero_rig -o hero_godot4.zip
./target/release/meshforge export-game unreal --preset hero_rig -o hero_ue5.zip
./target/release/meshforge export-game roblox --preset hero_rig -o hero_roblox.zip
```

### 3. Generate Standalone Procedural PBR Textures

```bash
./target/release/meshforge tex "brushed:#d2dce8,#9aa6b4,s=3,b=0.14,res=256" -o brushed_steel
# Outputs: brushed_steel_albedo.png, brushed_steel_normal.png, brushed_steel_roughness.png
```

### 4. Print the ~290-Token LLM System Spec

```bash
./target/release/meshforge spec
```

---

## MCP Integration

MeshForge speaks standard **Model Context Protocol (MCP) JSON-RPC 2.0 over stdio** with 7 token-efficient tools:

| Tool | Purpose |
| :--- | :--- |
| `scene_exec` | Batch-execute Micro-DSL commands in 1 call; returns compact scene summary |
| `scene_state` | Inspect bounds, vertices, objects, materials, and optional `.mforge` DSL |
| `scene_texture` | Generate procedural PBR maps and attach to materials or save PNGs |
| `scene_preset` | Load or list 16 built-in parametric presets (`robot`, `temple`, `drone`, `car`, `csg_vault`, ...) |
| `scene_export` | Export instanced `.glb`, `.obj`, `.stl`, or `.mforge` |
| `scene_render` | Render multithreaded GGX+SSAO+Bloom PNG (`sheet: true` for auto-framed 4-view sheet) |
| `scene_vfx_flipbook` | Export any layered AAA VFX stack or template as a 4x4/8x8 spritesheet atlas PNG |
| `scene_export_game` | Export complete Godot 4, Unreal Engine 5, or Roblox Studio game pack (`.zip` or folder) |
| `scene_spec` | Fetch the complete ~340-token Micro-DSL reference |

### Headless Mode (Antigravity / Claude Desktop / Cursor)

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

### Live Bidirectional Studio Sync

Run `meshforge` (opens the WebGL2 Studio on `127.0.0.1:3131`), then configure MCP with `--live`:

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

---

## Micro-DSL Cheatsheet

```text
# Beveled & Procedural Primitives:
rbox armor 1.2,0.9,0.8,0.1,3 @0,1.9,0 m=steel
rcyl column 0.16,0.2,2.4,0.03,24 @2.1,1.8,0 m=marble
lathe dome 0,4.6;0.6,4.5;1.4,4.2;2.2,3.5;0,3.5 56 @0,0,0 m=marble
tube cable -0.5,1.3,0;-0.9,1.2,0;-1.4,1.4,0 0.04 14 m=gold
spring coil 0.4,0.06,5,1.4 @0,0.8,0 m=steel
text logo "MESHFORGE" 0.25 1.0 @0,2,0 m=gold

# Balanced-BSP CSG Booleans & Zero-Math AI Layout:
bool sub block bore_z
ground all
stack roof on wall
align pillar wall z
scatter rock on terrain 24 7 0.6,1.4

# Modifiers:
mod mesh subdiv:1,0.35
mod mesh solidify:0.08
mod mesh wireframe:0.03
mod mesh voxelize:0.14
mod mesh uv:box,0.4
mod mesh array:6,1.2,0,0,0,15,0

# Procedural PBR Materials:
mat steel #c8d2de r=0.26 m=0.86 tex=brushed:#d2dce8,#9aa6b4,s=3,b=0.14
mat visor #00f2ff r=0.08 e=#00e8ff ei=3.0

# AAA Layered VFX (Texture-on-Texture + Flowmap Distortion + Intervals):
vfx fx template fireball
vfx fx add ring_hit ring blend=add c1=#ff4400 c2=#ffee88 dur=1.0 interval=1.5 i=2.5
vfx fx bind fx_mat
vfx_arc slash_mesh 0.6,1.8,220,30,36 @0,1.2,0 m=fx_mat

# Character Rigging, 2-Bone IK, Colliders, Sockets, Morphs & Events:
rig hero humanoid h=1.8 @0,0,0
rig hero root_motion
bind hero_body hero smooth=4.8
attach sword hero:hand_r
collider hero_body capsule; collider sword hitbox
socket socket_blade_tip @0,-0.9,0 parent=hero:hand_r
morph hero_body power_up inflate 0.06
event slash 0.48 hitbox_on sword
mod hero_body decimate:0.5
ik hero hand_r @-0.3,1.45,0.5
anim_preset hero slash
key hero:head rot 0.5 0,25,0 ease=smooth
```

---

## AI Agent Skills (Built-In Repo Documentation)

This repository ships with modular progressive-disclosure rules and skills under `.agents/` so AI coding agents can modify or extend MeshForge accurately with minimal context tokens:

- **Core Rule**: [`.agents/rules/meshforge-core.md`](.agents/rules/meshforge-core.md) — invariants, build/render commands, and skill routing
- **Architecture & Engine**: [`.agents/skills/meshforge-architecture/SKILL.md`](.agents/skills/meshforge-architecture/SKILL.md) — module map, caches, binary protocol, checklists for adding primitives/modifiers/textures
- **3D Modeling & Micro-DSL**: [`.agents/skills/meshforge-dsl-modeling/SKILL.md`](.agents/skills/meshforge-dsl-modeling/SKILL.md) — SDF Surface Nets sculpting, Catmull-Rom lofting winding rules, Principled BSDF tuning, presets
- **Renderers & Visual QA**: [`.agents/skills/meshforge-rendering-qa/SKILL.md`](.agents/skills/meshforge-rendering-qa/SKILL.md) — GGX rasterizer, BVH Path Tracer + À-Trous denoiser, WebGL2 UI, 7-point visual QA checklist
- **CLI, HTTP/SSE & MCP**: [`.agents/skills/meshforge-mcp-cli/SKILL.md`](.agents/skills/meshforge-mcp-cli/SKILL.md) — endpoints, JSON-RPC 2.0 protocol, bidirectional `--live` proxy, instanced GLB/OBJ/STL smoke tests

---

## License

MIT License — see [LICENSE](LICENSE).
