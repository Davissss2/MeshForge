<div align="center">

<img src="docs/banner.jpg" alt="MeshForge — AAA 3D Modeling, Layered VFX, Character Rigging & Multi-Engine Game Asset Studio" width="100%" />

<br />

<img src="docs/logo.jpg" alt="MeshForge Logo" width="88" />

# MeshForge

### **All-in-One Procedural 3D Studio, AAA Layered VFX Compositor, Character Rigging Engine & Multi-Engine Exporter for Godot 4, Unreal Engine 5, Roblox Studio & AI Agents.**

*SDF organic sculpting, Catmull-Rom lofting, BSP CSG, 22 procedural 2K PBR textures, multi-layer GPU/CPU VFX, 3D physics particles, R15/Mixamo/Humanoid rigging + glTF 2.0 skinning & BVH path tracing — all inside **one ~2 MB native Rust binary** with **zero runtime dependencies** and **99%+ fewer LLM tokens**.*

[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)](https://www.rust-lang.org/)
[![Binary](https://img.shields.io/badge/Single%20Binary-~2.0%20MB-22d3ee)](#benchmarks)
[![RAM](https://img.shields.io/badge/Headless%20RAM-~8%20MB-3ddc84)](#benchmarks)
[![Engines](https://img.shields.io/badge/Export-Godot%204%20%7C%20Unreal%205%20%7C%20Roblox-ff6600)](#multi-engine-game-export-godot-4--unreal-5--roblox)
[![Presets](https://img.shields.io/badge/Presets-31%20Built--In-f39c12)](#visual-showcase)
[![PBR](https://img.shields.io/badge/PBR%20Textures-22%20Procedural%202K-a855f7)](#procedural-pbr-texture-lab-22-materials)
[![MCP](https://img.shields.io/badge/MCP-JSON--RPC%202.0-e67e22)](#mcp-integration)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

[Live Animated Showcase](#visual-showcase) • [Multi-Engine Export](#multi-engine-game-export-godot-4--unreal-5--roblox) • [PBR Texture Lab](#procedural-pbr-texture-lab-22-materials) • [Benchmarks](#benchmarks) • [Quickstart](#quickstart) • [MCP](#mcp-integration) • [Micro-DSL](#micro-dsl-reference)

</div>

---

## Visual Showcase

> **100% Pure Rust, 0 GPU, 0 Blender, 0 External Assets.** Every animated GIF, VFX flipbook, rigged character, PBR sphere, and path-traced render below was generated headlessly by MeshForge itself.

### 1. AAA Layered VFX Studio *(Texture-on-Texture + Flowmap Distortion + Intervals + 3D Particles)*

| Inferno Fireball (`preset vfx_fireball`) | Action-RPG Slash (`preset vfx_slash`) | Arcane Portal (`preset vfx_portal`) |
| :---: | :---: | :---: |
| <img src="docs/demo-vfx-fireball.gif" width="290" alt="AAA Layered Fireball VFX" /> | <img src="docs/demo-vfx-slash.gif" width="290" alt="AAA Sword Slash VFX" /> | <img src="docs/demo-vfx-portal.gif" width="290" alt="AAA Arcane Portal VFX" /> |
| *Flowmap distortion + flames + 1.1s shockwave + 3D flame arcs* | *3D curved `vfx_arc` ribbon + alpha dissolve + HDR edge glow* | *Polar-UV vortex + Voronoi caustics + arcane halo ring* |

| Thunderstrike Storm (`preset vfx_lightning`) | Healing Sanctuary (`preset vfx_heal`) | 4x4 Engine Flipbook (`meshforge vfx`) |
| :---: | :---: | :---: |
| <img src="docs/demo-vfx-lightning.gif" width="290" alt="AAA Thunderstrike VFX" /> | <img src="docs/demo-vfx-heal.gif" width="290" alt="AAA Healing Sanctuary VFX" /> | <img src="docs/demo-vfx-flipbook.png" width="290" alt="4x4 VFX Flipbook Atlas" /> |
| *3D branching lightning bolts + interval shockwave + corona* | *Emerald-gold rune dome + light beam + spiral energy ribbons* | *16-frame additive spritesheet for Godot / UE5 / Roblox* |

### 2. Character Rigging, Auto-Skinning, 2-Bone IK & Game Kits

| Rigged Hero — Slash (`preset hero_rig`) | Rigged Hero — Walk (`anim_preset hero walk`) | Roblox R15 Cyber-Ninja (`preset roblox_r15`) |
| :---: | :---: | :---: |
| <img src="docs/demo-hero-rig.gif" width="290" alt="Rigged Hero Combat Slash" /> | <img src="docs/demo-hero-walk.gif" width="290" alt="Rigged Hero Walk Cycle" /> | <img src="docs/demo-roblox-r15.gif" width="290" alt="Roblox R15 Cyber-Ninja" /> |
| *19-bone humanoid + LBS skinning + attached blade + slash VFX* | *Same rig + smooth walk cycle + glTF `skins` & `animations`* | *Exact 15 Roblox R15 bones + katana on `RightHand` + aura* |

| Lava Drake Boss (`preset boss_dragon`) | FPS Plasma Rifle (`preset sci_fi_rifle`) | Modular Dungeon Kit (`preset dungeon_kit`) |
| :---: | :---: | :---: |
| <img src="docs/demo-boss-dragon.gif" width="290" alt="Rigged Lava Drake Boss" /> | <img src="docs/demo-sci-fi-rifle.png" width="290" alt="FPS Plasma Rifle" /> | <img src="docs/demo-dungeon-kit.png" width="290" alt="Modular Fantasy Dungeon Kit" /> |
| *Quadruped SDF rig + molten breath VFX + burst embers* | *Beveled chassis + holo-sight + `socket_muzzle` + flash* | *NavMesh floor + twin fire torches + morph loot chest* |

### 3. Pixel-Art `GL_NEAREST` + Cel-Ink Outlines, Physical Glass Refraction & Verlet Cloth Physics

| Pixel-Art Plasma Cannon (`preset pixel_cannon`) | Refractive Mana Potion (`preset crystal_potion`) | Verlet Cloth Banner (`preset knight_banner`) |
| :---: | :---: | :---: |
| <img src="docs/demo-pixel-cannon.png" width="290" alt="Pixel-Art Triangular Plasma Cannon" /> | <img src="docs/demo-crystal-potion.png" width="290" alt="Path-Traced Refractive Crystal Mana Potion" /> | <img src="docs/demo-knight-banner.png" width="290" alt="Verlet Cloth Wind-Simulated Knight Banner" /> |
| *`px:` nearest-neighbor bitmaps + watertight `outline` ink + `env icon`* | *Snell dielectric glass (`tr=0.96 ior=1.5`) + thin-lens `dof` + `KHR_materials_transmission`* | *Verlet PBD `cloth` wind sim + cobble PBR + 3D embers* |

### 4. BVH Path-Traced Organic SDF, Catmull-Rom Lofting & Balanced-BSP CSG

| SEAT Ibiza FR (`preset seat_ibiza`) | Lofted GT Supercar (`preset car`) | Stylized Cartoon Oak (`preset tree`) |
| :---: | :---: | :---: |
| <img src="docs/demo-seat-ibiza.png" width="290" alt="Path-Traced SEAT Ibiza FR 2021" /> | <img src="docs/demo-car.png" width="290" alt="Path-Traced GT Supercar" /> | <img src="docs/demo-tree.png" width="290" alt="Path-Traced Cartoon Oak" /> |
| *Bi-cubic smooth loft + `!` creases + LED DRLs + `2021 IFR` plate* | *Single Catmull-Rom loft monocoque + clearcoat lacquer* | *SDF Surface Nets roots/boughs + SSS canopy clouds* |

| Cartoon Forest Diorama (`preset forest`) | Vanguard Mech (`preset robot`) | Sanctuary Rotunda (`preset temple`) |
| :---: | :---: | :---: |
| <img src="docs/demo-forest.png" width="290" alt="Path-Traced Cartoon Forest" /> | <img src="docs/demo-robot.png" width="290" alt="Vanguard Mech" /> | <img src="docs/demo-temple.png" width="290" alt="Marble Temple" /> |
| *Oak + Sakura + Pine + mushrooms (~631 tok vs ~190k OBJ)* | *45 beveled parts (~719 tok vs ~129k OBJ)* | *Pantheon dome + capitals + golden astrolabe* |

| Recon Drone (`preset drone`) | 3-Axis CSG Quantum Vault (`preset csg_vault`) |
| :---: | :---: |
| <img src="docs/demo-drone.png" width="290" alt="Recon Drone" /> | <img src="docs/demo-csg-sheet.png" width="460" alt="3-Axis Balanced-BSP CSG Quantum Vault 4-View Sheet" /> |
| *Catmull-Rom conduits + colored bounce lights* | *Auto-framed 4-View AI Contact Sheet (~176 tok vs ~257k OBJ, **-99.93%**)* |

---

## Procedural PBR Texture Lab (22 Materials)

Built-in multithreaded procedural PBR texture generator (up to **2048x2048** Albedo, Tangent-Space Sobel Normal, Roughness & packed **ORM** maps) — zero image assets needed:

<div align="center">
<img src="docs/demo-textures-sheet.png" width="840" alt="MeshForge 12-Sphere Procedural PBR Material Showcase" />
<br />
<em>22 tileable procedural PBR materials: <code>lava</code>, <code>ice</code>, <code>cobble</code>, <code>hex_armor</code>, <code>marble</code>, <code>brushed</code>, <code>carbon</code>, <code>scales</code>, <code>brick</code>, <code>wood</code>, <code>bark</code>, <code>foliage</code>, <code>circuit</code>, <code>rust</code>, <code>fabric</code>, <code>tiles</code>, <code>plaster</code>, <code>voronoi</code>, <code>grid</code>, <code>checker</code>, <code>stripes</code>, <code>noise</code>.</em>
</div>

---

## Multi-Engine Game Export (Godot 4 | Unreal 5 | Roblox)

Click **Godot 4**, **UE5**, **Roblox**, or **Sync** in the Desktop Studio — or run `meshforge export-game` — to generate a complete drop-in `.zip` bundle or hot-reload directly into your project folder:

| Capability | Godot 4 (`godot`) | Unreal Engine 5 (`unreal`) | Roblox Studio (`roblox`) |
| :--- | :--- | :--- | :--- |
| **3D Mesh + Rig + Anims** | `.glb` (`skins`, `animations`, `targets`) + `LOD1`/`LOD2` | `_LOD0.glb` + `LOD1`/`LOD2` (`skins`, Morph Targets) | Auto-decimated `<=18k tris` `.glb` + `.obj` + R15 rig |
| **Native Collisions** | `-col`, `-convcol`, `-colonly`, `-navmesh` suffixes | Official `UBX_`, `UCX_`, `USP_` collision proxies | `Anchored` / `CanCollide` + `Attachment` hitboxes |
| **AAA Layered VFX** | Native `shaders/*.gdshader` (`Spatial` + HDR Emission) | `Materials/MF_*.hlsl` Custom Material Expression | `.rbxmx` `ParticleEmitter` (`FlipbookLayout=Grid4x4`) |
| **3D Particles & Flipbooks** | `GPUParticles3D` in `.tscn` + `4x4` Flipbook PNG | Niagara spec in `manifest_ue5.json` + SubUV Flipbook | Native `ParticleEmitter` (`Speed`/`Acceleration`) + Luau |
| **PBR Texture Packing** | Packed `*_orm.png` (`R=AO, G=Rough, B=Metal`) | `T_*_D.png`, `T_*_N.png`, `T_*_ORM.png` (sRGB OFF) | `SurfaceAppearance` (`Color`/`Normal`/`Rough`/`Metal`) |
| **Scene & Automation** | Ready-to-open `.tscn` + `_controller.gd` + `Marker3D` | `import_ue5.py` Editor Python Script + `hism_instances.json` | Drag-and-drop `.rbxmx` Model + `_Setup.luau` |
| **Terrain & Instancing** | `multimesh_instances.json` + Heightmap & Splatmap | `hism_instances.json` + Heightmap & Splatmap | Socket `Attachment`s + Luau event markers |

---

## Core Architecture & Features

- **Ultra-Compact Micro-DSL**: Author beveled, CSG-carved, rigged, animated, VFX-layered assets in **100–900 tokens** instead of 100,000+ raw OBJ tokens (**99%+ token savings**).
- **AAA Layered VFX Compositor**: Stack unlimited procedural layers (`fbm`, `flames`, `voronoi`, `ridged`, `ring`, `slash`, `swirl`, `sparks`, `hex`, `radial`, `gradient`, `scanline`) with `add` / `alpha` / `mul` / `screen` / `erode` / **`distort` (flowmap)** blending, UV pan/rotate/polar mapping, `start`/`dur`/`interval` loop triggers, alpha dissolve + HDR `edge_glow`, 8 built-in templates (`fireball`, `slash`, `portal`, `shockwave`, `lightning`, `aura`, `poison`, `blackhole`), and 4x4/8x8 flipbook export.
- **Character Rigging & Animation**: 1-command `humanoid` (19 bones), **`r15`** (exact 15 Roblox R15 bones), **`mixamo`** (19 `mixamorig:*` bones), and `quadruped` (15 bones) skeletons, `root_motion` bone, L/R-isolated smooth Linear Blend Skinning (`bind`), rigid bone prop attachments (`attach`), 2-bone CCD IK (`ik`), Morph Targets (`morph`), keyframe timeline (`clip`, `key`, `event`), and 6 universal animation presets (`idle`, `walk`, `run`, `slash`, `jump`, `wave`).
- **33 Procedural Primitives + `.glb`/`.obj` Import + 3D Sculpt Brushes & Cloth**: Implicit **SDF Surface Nets** (`sdf`), **Catmull-Rom `loft`**, **Balanced-BSP CSG** (`bool`), VFX meshes, `quad`/`pivot` group nodes, `decimate` Auto-LOD, **Verlet PBD `cloth` physics**, **3D sculpt `brush`** (`inflate`/`dent`/`smooth`/`grab`), and **native `.glb`/`.obj` import**.
- **Stylized Pixel-Art & Cel-Ink Pipeline**: Inline `px:<palette>|<rows>` bitmap textures with per-pixel emissive masks and native **`GL_NEAREST`** sampling (CPU, WebGL2 & glTF 2.0 `samplers`), watertight welded-normal **inverted-hull `outline` ink**, `shade=unlit|toon|pbr`, zero-bleed `bloom=0`, and pure-white soft-shadow `env icon` renders.
- **Dual Pure-Rust CPU Renderers + Live 60 FPS WebGL2 Studio**:
  - **Fast GGX Studio Rasterizer** (2x SSAA + PCF Soft Shadows + SSAO + Inverted-Hull Ink Outlines + Additive VFX + 3D Particles + Gaussian Bloom + 4-View Sheets)
  - **Mini-Cycles BVH Path Tracer (`--pathtrace`)** (6-bounce GI + Physical Snell Glass Refraction `tr`/`ior` + Thin-Lens `dof` + Clearcoat + SSS + Joint-Bilateral À-Trous Denoiser)
  - **Embedded Zero-Dep Desktop Studio (`meshforge`)**: 60 FPS GPU multi-layer VFX shader, 32-bone GPU vertex skinning, 3D physics particles, X-Ray skeleton & hitbox/socket/RGB gizmo overlays, Blender `G`/`R`/`S` + `X`/`Y`/`Z` modal transforms, interactive Timeline scrubber, VFX/Rig tabs, Direct Folder **Sync**, and live bidirectional SSE sync with MCP.

---

## Benchmarks

Measured on Windows x64 (`cargo build --release`, 3 minimal crates: `serde`, `serde_json`, `flate2`, 0 warnings):

| Metric | MeshForge | Typical Blender / Electron / Engine Stack |
| :--- | :---: | :---: |
| **Standalone Native Binary** | **~2.0 MB** | 300 MB – 2+ GB |
| **Live Server RAM** | **~8 MB** | 500 MB – 4 GB |
| **720p 2x-SSAA GGX+SSAO+Bloom Frame** | **~450 ms (CPU, 0 GPU)** | 10–45 s |
| **4x4 AAA VFX Flipbook Atlas (512x512)** | **~330 ms** | Manual shader bake / external tools |
| **3-Axis CSG Vault LLM Token Cost** | **~176 tokens** | ~257,539 tokens (`.obj`, **-99.93%**) |
| **45-Part Mech LLM Token Cost** | **~719 tokens** | ~129,510 tokens (`.obj`, **-99.44%**) |

---

## Quickstart

### Build from Source (Rust 1.75+)

```bash
git clone https://github.com/Davissss2/MeshForge.git
cd MeshForge
cargo build --release
cargo test --release
```

### 1. Launch the Embedded WebGL2 Desktop Studio

```bash
./target/release/meshforge
# Or headless HTTP/SSE server:
./target/release/meshforge ui --port 3131 --no-open
```

### 2. Export Complete Game Asset Packs (Godot 4, Unreal Engine 5, Roblox)

```bash
# Export ready-to-drop .zip packs (or pass a project folder path for instant hot-reload!):
./target/release/meshforge export-game godot  --preset hero_rig   -o hero_godot4.zip
./target/release/meshforge export-game unreal --preset hero_rig   -o hero_ue5.zip
./target/release/meshforge export-game roblox --preset roblox_r15 -o ninja_roblox.zip
```

### 3. Headless Rendering, VFX Flipbooks & Procedural 2K PBR Textures

```bash
# Export a 4x4 AAA VFX spritesheet atlas (fireball|slash|portal|shockwave|lightning|aura|poison|blackhole):
./target/release/meshforge vfx fireball -o fireball_flipbook.png --cols 4 --rows 4 --res 128

# Render any preset at a specific animation timestamp (--time) or BVH Path Trace (--pathtrace):
./target/release/meshforge exec "preset hero_rig" -o hero_slash.png -o hero.glb --time 0.58 --res 720
./target/release/meshforge exec "preset car" -o supercar.png --res 1280 --pathtrace --samples 56

# Generate standalone 1K/2K procedural PBR texture maps (_albedo, _normal, _roughness):
./target/release/meshforge tex "lava:#1a1418,#ff8811,s=3,b=0.85,res=1024" -o magma
```

---

## MCP Integration

MeshForge speaks standard **Model Context Protocol (MCP) JSON-RPC 2.0 over stdio** with **9 token-efficient tools**:

| Tool | Purpose |
| :--- | :--- |
| `scene_exec` | Batch-execute Micro-DSL (geometry, CSG, VFX, particles, rigs, anims) in 1 call |
| `scene_state` | Compact ~80-token scene summary + optional reversible `.mforge` script |
| `scene_texture` | Generate procedural 2K PBR maps and assign to materials or save PNGs |
| `scene_preset` | Load or list all 27 built-in parametric presets |
| `scene_export` | Export `.glb` (skins/morphs/anims), `.obj`, `.stl`, or `.mforge` |
| `scene_export_game` | Export complete **Godot 4**, **Unreal Engine 5**, or **Roblox Studio** pack (`.zip` or folder) |
| `scene_vfx_flipbook` | Export any layered VFX stack or template as a 4x4/8x8 spritesheet PNG |
| `scene_render` | Render GGX+SSAO+Bloom PNG, 4-view sheet (`sheet: true`), or BVH Path Trace |
| `scene_spec` | Fetch the complete compact Micro-DSL spec for LLM context |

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
<summary><b>Click to expand complete Micro-DSL cheatsheet (Modeling, CSG, PBR, AAA VFX, 3D Particles, Rigging & Game Export)</b></summary>

```text
# 1. Primitives, SDF Organic Sculpting, Lofting & GLB/OBJ Import
rbox armor 1.2,0.9,0.8,0.1,3 @0,1.9,0 m=steel
rcyl column 0.16,0.2,2.4,0.03,24 @2.1,1.8,0 m=marble
sdf monster "ell:0,1,0,0.4,0.5,0.3|s+0.1:sph:0,1.6,0,0.25" 42 m=scales
tube bolt 0,2.8,0;-0.2,2,0.1;0.2,1.2,-0.1;0,0.1,0 0.04 10 m=glow
import external_hero path/to/model.glb @0,0,0

# 2. CSG Booleans, Modifiers & Auto-LOD Decimation
bool sub block bore_z
ground all; stack roof on wall; align pillar wall z; scatter rock on terrain 24 7 0.6,1.4
mod mesh subdiv:1,0.35; mod mesh decimate:0.5; mod mesh uv:box,0.4

# 3. Procedural PBR Materials (22 textures)
mat magma #221618 r=0.55 m=0.1 e=#ff5500 ei=0.6 tex=lava:#1a1418,#ff8811,s=3,b=0.85
mat ice_mat #99e8ff r=0.12 cc=1.0 tex=ice:#1b6fa8,#dffaff,s=3,b=0.65

# 4. AAA Layered VFX (Texture-on-Texture + Flowmap Distortion + Intervals) & 3D Particles
vfx fx template fireball
vfx fx add ring_hit ring blend=add c1=#ff4400 c2=#ffee88 dur=1.0 interval=1.5 erode=0.4 edge=1.2 i=2.5
vfx fx bind fx_mat
vfx_arc slash_mesh 0.6,1.8,220,30,36 @0,1.2,0 m=fx_mat
emitter sparks_1 burst @0,1.2,0 count=56 interval=1.2 life=1.0 speed=2.8 grav=-4.0 c1=#ffee88 c2=#ff3300

# 5. Character Rigging (Humanoid / Roblox R15 / Mixamo / Quadruped), 2-Bone IK, Colliders, Sockets & Morphs
rig hero r15 h=1.8 @0,0,0
rig hero root_motion
bind hero_body hero smooth=4.8
attach sword hero:RightHand
collider hero_body capsule; collider sword hitbox
socket socket_blade_tip @0,-0.9,0 parent=hero:RightHand
morph hero_body power_up inflate 0.06
ik hero RightHand @-0.3,1.45,0.5
anim_preset hero slash
event slash 0.48 hitbox_on sword
key hero:Head rot 0.5 0,25,0 ease=smooth
```

</details>

---

## AI Agent Skills (Built-In Repo Documentation)

Modular progressive-disclosure skills under `.agents/` let AI coding agents extend MeshForge accurately with minimal context tokens:

- [`.agents/rules/meshforge-core.md`](.agents/rules/meshforge-core.md) — Core invariants, build/render commands, and skill routing
- [`.agents/skills/meshforge-architecture/SKILL.md`](.agents/skills/meshforge-architecture/SKILL.md) — Rust module map, caches, binary protocol, extension checklists
- [`.agents/skills/meshforge-dsl-modeling/SKILL.md`](.agents/skills/meshforge-dsl-modeling/SKILL.md) — SDF sculpting, Catmull-Rom lofting, BSDF tuning, preset authoring
- [`.agents/skills/meshforge-rendering-qa/SKILL.md`](.agents/skills/meshforge-rendering-qa/SKILL.md) — Dual CPU renderers, WebGL2 shaders, visual QA playbook
- [`.agents/skills/meshforge-mcp-cli/SKILL.md`](.agents/skills/meshforge-mcp-cli/SKILL.md) — CLI flags, HTTP/SSE endpoints, MCP protocol, exporters

---

## License

MIT License — see [LICENSE](LICENSE).
