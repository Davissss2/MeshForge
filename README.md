<div align="center">

<img src="docs/banner.jpg" alt="MeshForge — Headless 3D Studio & Procedural PBR Engine for AI Agents" width="100%" />

<br />

<img src="docs/logo.jpg" alt="MeshForge Logo" width="84" />

# MeshForge

**Headless 3D Modeling Studio, Balanced-BSP CSG Engine, Procedural PBR Texture Lab & MCP Server Built for AI Agents.**

*Blender-class modeling & GGX PBR rendering in a single ~1.2 MB Rust binary — 99%+ fewer LLM tokens, ~7 MB RAM, zero runtime dependencies.*

[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)](https://www.rust-lang.org/)
[![Binary Size](https://img.shields.io/badge/Binary-~1.2%20MB-22d3ee)](#benchmarks)
[![RAM](https://img.shields.io/badge/Headless%20RAM-~7%20MB-3ddc84)](#benchmarks)
[![MCP Ready](https://img.shields.io/badge/MCP-JSON--RPC%202.0-e67e22)](#mcp-integration)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

[Visual Showcase](#visual-showcase) • [Why MeshForge?](#why-meshforge) • [Benchmarks](#benchmarks) • [Quickstart](#quickstart) • [MCP Integration](#mcp-integration) • [Micro-DSL](#micro-dsl-cheatsheet)

</div>

---

## Visual Showcase

*Every render below was generated 100% headlessly by MeshForge's pure-Rust CPU PBR renderer (Cook-Torrance GGX + Studio Softbox HDRI IBL + 768px 5x5 PCF Soft Shadows + SSAO + Dedicated Emissive Bloom + ACES Filmic + 2x SSAA — **zero GPU, zero Blender, zero external textures**):*

| Vanguard Mech (`preset robot`) | Sanctuary Rotunda (`preset temple`) | Recon Drone (`preset drone`) |
| :---: | :---: | :---: |
| <img src="docs/demo-robot.png" width="290" alt="MeshForge Vanguard Robot Render" /> | <img src="docs/demo-temple.png" width="290" alt="MeshForge Marble Temple Render" /> | <img src="docs/demo-drone.png" width="290" alt="MeshForge Recon Drone Render" /> |
| *~719 tok DSL vs ~129k tok OBJ (-99.4%)* | *~662 tok DSL vs ~118k tok OBJ (-99.4%)* | *Catmull-Rom conduits + colored point bounce* |

| Cyber GT Coupe (`preset car` — CSG Wheel Arches) | 3-Axis CSG Quantum Vault (`preset csg_vault` — 4-View Sheet) |
| :---: | :---: |
| <img src="docs/demo-car.png" width="430" alt="MeshForge Cyber GT Coupe with CSG Wheel Arches" /> | <img src="docs/demo-csg-sheet.png" width="430" alt="MeshForge 3-Axis CSG Quantum Vault 4-View Contact Sheet" /> |
| *4 real CSG-subtracted wheel wells + tapered canopy (~540 tok)* | *3-axis BSP CSG bores + crease-angle normals (~176 tok vs ~257k OBJ, -99.93%)* |

---

## Why MeshForge?

Traditional 3D tools (Blender, Maya, Three.js scripts) burn tens of thousands of LLM tokens, demand gigabytes of RAM, require GPU drivers in headless CI/servers, and fail silently when AIs miscalculate coordinates.

- **Ultra-Low-Token Micro-DSL**: Build beveled, CSG-carved, PBR-textured 3D models in **100–700 tokens** instead of 100,000+ tokens of raw geometry (**99.4%–99.93% token reduction**).
- **Single ~1.2 MB Native Binary**: Zero Python, zero Node.js, zero Electron, zero Blender install, zero CDN. Runs identically on desktop and headless servers.
- **Blender-Class Modeling + AI Superpowers**:
  - **24 Primitives & Generators**: `box`, beveled `rbox`, `sphere`, `cyl`, beveled `rcyl`, `cone`, `pyramid`, `torus`, `knot`, `spring`, `plane`, `capsule`, `ico`, `dodeca`, `ring`, `lathe`, concave ear-clipped `extrude`, smooth Catmull-Rom `tube`, `terrain`, `gear`, `arch`, `stairs`, 3D `text`, and `.obj` `import`.
  - **Balanced-BSP CSG Booleans + Crease-Angle Normals**: `bool union | sub | inter` carves clean multi-axis circular bores, wheel arches, and pockets with smooth interior shading and razor-sharp edges.
  - **15 Non-Destructive Modifiers**: Welded smooth `subdiv`, `solidify`, 3D `wireframe`, `voxelize`, triplanar `uv`, `twist`, `bend`, `taper`, 3D `noise` sculpt, `inflate`, `spherify`, `flatten`, `mirror`, `array`, `flat`/`smooth`.
  - **Zero-Math AI Layout Ops**: `ground` (flush to Y=0), `stack <A> on <B>`, `align`, `fit <w,h,d>`, `join`, and Geometry-Nodes-style `scatter <src> on <surface>`.
- **18 Procedural PBR Textures (0 External APIs)**: `brushed`, `carbon`, `marble`, `brick`, `wood`, `tiles`, `plaster`, `scales`, `noise`, `voronoi`, `grid`, `circuit`, `rust`, `fabric`, `checker`, `stripes`, `gradient`, `solid` — generating cached **Albedo + Tangent-Space Sobel Normal + Roughness** maps in memory.
- **Pure-Rust Multithreaded Studio PBR Renderer**: Cook-Torrance GGX BRDF, procedural HDR studio softbox IBL, seamless cyclorama shadow-catcher floor, 768px 5x5 PCF soft shadows, SSAO, dedicated emissive-only bloom (0 specular fireflies), ACES filmic tone mapping, 2x SSAA, and auto-framed **2x2 4-View Contact Sheets** for Vision-LLMs.
- **Embedded Blender-Style Desktop Studio**: Run `meshforge` for an instant native desktop window with GGX/ACES WebGL2 PBR viewport, 3D click picking, Blender `G`/`R`/`S` + `X`/`Y`/`Z` modal shortcuts, 6 dynamic lights, animation playback, and real-time bidirectional SSE sync from MCP.
- **Production Exports**: Instanced binary **`.glb` (glTF 2.0)** with embedded PNG PBR textures, **`.obj`**, binary **`.stl`** (3D printing), **`.png`**, and reversible **`.mforge`**.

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

# Render any preset at 720p with 2x SSAA + GGX + SSAO + Bloom:
./target/release/meshforge exec "preset robot" -o robot.png --res 720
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
| `scene_spec` | Fetch the complete ~290-token Micro-DSL reference |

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
```

---

## License

MIT License — see [LICENSE](LICENSE).
