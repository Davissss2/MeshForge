<div align="center">

<img src="docs/banner.jpg" alt="MeshForge — Headless 3D Studio & Procedural PBR Engine for AI Agents" width="100%" />

<br />

<img src="docs/logo.jpg" alt="MeshForge Logo" width="84" />

# MeshForge

**Headless 3D Modeling Studio, CSG Engine, Procedural PBR Texture Generator & MCP Server Built for AI Agents.**

*Blender-grade modeling power in a single ~1.1 MB Rust binary — 99% fewer LLM tokens, ~7 MB RAM, zero runtime dependencies.*

[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)](https://www.rust-lang.org/)
[![Binary Size](https://img.shields.io/badge/Binary-~1.1%20MB-22d3ee)](#benchmarks)
[![RAM](https://img.shields.io/badge/Headless%20RAM-~7%20MB-3ddc84)](#benchmarks)
[![MCP Ready](https://img.shields.io/badge/MCP-JSON--RPC%202.0-e67e22)](#mcp-integration)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

[Quickstart](#quickstart) • [Visual Showcase](#visual-showcase) • [MCP Integration](#mcp-integration) • [Micro-DSL Spec](#micro-dsl-cheatsheet) • [Benchmarks](#benchmarks)

</div>

---

## Why MeshForge?

Traditional 3D tools (Blender, Maya, Three.js scripts) burn thousands of LLM tokens, demand gigabytes of RAM, require GPU drivers in headless CI/servers, and fail silently when AIs miscalculate coordinates.

**MeshForge** flips the stack for AI agents and developers alike:

- **Ultra-Low-Token Micro-DSL**: Build complex textured 3D models in **40–200 tokens** instead of 20,000+ tokens of raw OBJ/glTF or verbose Python scripts (**99%+ token reduction**).
- **Single ~1.1 MB Native Binary**: Zero Python, zero Node.js, zero Electron, zero Blender install, zero CDN. Runs identically on desktop and headless servers.
- **Blender-Grade Modeling + AI Superpowers**:
  - **21 Primitives & Generators**: `box`, `sphere`, `cyl`, `cone`, `pyramid`, `torus`, `knot`, `plane`, `capsule`, `ico`, `dodeca`, `ring`, `lathe`, concave ear-clipped `extrude`, `tube`, `terrain`, `gear`, `arch`, `stairs`, 3D `text`, and `.obj` `import`.
  - **True BSP CSG Booleans**: `bool union | sub | inter` to carve windows, drill holes, and fuse geometry.
  - **15 Non-Destructive Modifiers**: Welded smooth `subdiv`, `solidify`, 3D `wireframe`, `voxelize`, triplanar `uv`, `twist`, `bend`, `taper`, 3D `noise` sculpt, `inflate`, `spherify`, `flatten`, `mirror`, `array`, `flat`/`smooth`.
  - **Zero-Math AI Layout Ops**: `ground` (flush to Y=0), `stack <A> on <B>`, `align`, `fit <w,h,d>`, `join`, and Geometry-Nodes-style `scatter <src> on <surface>`.
- **Procedural PBR Texture Lab (0 External APIs)**: 13 mathematical tileable textures (`brick`, `wood`, `marble`, `noise`, `voronoi`, `grid`, `circuit`, `rust`, `fabric`, `checker`, `stripes`, `gradient`, `solid`) with automatic **Albedo + Sobel Normal + Roughness** maps cached in memory.
- **Pure-Rust Multithreaded Software PBR Renderer**: Cast directional PCF shadows and render **2x2 4-View Contact Sheets** (`Persp`, `Front`, `Side`, `Top`) in one PNG so Vision-LLMs verify all sides in **1 image call** with **0 GPU required**.
- **Embedded Blender-Style Desktop Studio**: Launch `meshforge` with no flags for an instant native app window with WebGL2 PBR viewport, 3D click picking, `G`/`R`/`S` + `X`/`Y`/`Z` Blender shortcuts, dynamic multi-light shading, animation playback, and real-time SSE sync from MCP.
- **Production Exports**: Instanced binary **`.glb` (glTF 2.0)** with embedded PNG PBR textures, **`.obj`**, binary **`.stl`** (3D-printing ready), **`.png`**, and reversible **`.mforge`**.

---

## Visual Showcase

*All images below were rendered directly by MeshForge's pure-Rust headless CPU PBR renderer (zero GPU, zero external textures):*

| Sci-Fi Robot (~199 tokens DSL) | Marble Temple (Procedural Marble PBR) | CSG Boolean + 3D Text + Scatter (4-View Sheet) |
| :---: | :---: | :---: |
| <img src="docs/demo-robot.png" width="280" alt="MeshForge Robot Render" /> | <img src="docs/demo-temple.png" width="280" alt="MeshForge Temple Render" /> | <img src="docs/demo-csg-sheet.png" width="280" alt="MeshForge 4-View Contact Sheet" /> |

---

## Benchmarks

Measured on Windows x64 (`cargo build --release`, 3 minimal crates: `serde`, `serde_json`, `flate2`):

| Metric | MeshForge | Typical Blender / Electron Stack |
| :--- | :--- | :--- |
| **Standalone Binary Size** | **1.13 MB** | 300–800 MB |
| **Live Server RAM** | **~7.2 MB** | 400 MB – 2 GB |
| **Headless Build + CSG + Scatter + GLB + 4-View PNG** | **~750 ms** | 8–25 s |
| **Robot Scene Token Cost** | **~199 tokens** (797 B) | ~18,307 tokens (`.obj`) |
| **Subdiv + Wireframe + Voxel (6,966 verts)** | **~44 tokens** | ~64,250 tokens (**-99.93%**) |

---

## Quickstart

### Build from Source (Rust 1.75+)

```bash
git clone https://github.com/Davissss2/MeshForge.git
cd MeshForge
cargo build --release
```

Binary output: `target/release/meshforge` (or `target/release/meshforge.exe` on Windows).

### 1. Launch Desktop Studio Window

```bash
./target/release/meshforge
# Or custom port / headless server:
./target/release/meshforge ui --port 3131 --no-open
```

### 2. Headless CLI (One-Shot Build & Export)

```bash
# Build a textured 3D model, carve a window via CSG, stack 3D text, scatter rocks, and export GLB + 4-View PNG:
./target/release/meshforge exec \
  'clear; env sunset; mat brick #b3553e r=0.8 tex=brick:#b3553e,#d8cfc2,s=4,b=0.8; box wall 2.6,1.8,0.5 @0,1.2,0 m=brick; box hole 1,0.9,1.2 @0,1.25,0; bool sub wall hole; ground wall; text sign "FORGE" 0.2 0.6 m=#e5b842; stack sign on wall 0.05' \
  -o scene.glb -o preview_sheet.png --res 640 --sheet
```

### 3. Generate Standalone Procedural PBR Textures

```bash
./target/release/meshforge tex "brick:#a64432,#d6cfc2,s=4,b=0.8,res=256" -o brick
# Outputs: brick_albedo.png, brick_normal.png, brick_roughness.png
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
| `scene_exec` | Batch-execute Micro-DSL commands in 1 call; returns ~80-token scene summary |
| `scene_state` | Inspect bounds, vertices, objects, materials, and optional `.mforge` DSL |
| `scene_texture` | Create procedural PBR textures and attach to materials or save PNG maps |
| `scene_preset` | Load or list 14 built-in parametric presets (`robot`, `house`, `sword`, `temple`, `car`, ...) |
| `scene_export` | Export instanced `.glb`, `.obj`, `.stl`, or `.mforge` |
| `scene_render` | Render multithreaded shadow-mapped PNG (`sheet: true` for 2x2 4-view sheet) |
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

Run `meshforge` (opens the WebGL2 desktop studio on `127.0.0.1:3131`), then configure MCP with `--live`:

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

Every AI edit streams live to your viewport over SSE, and every manual viewport edit (`G`/`R`/`S`, modifiers, Texture Lab) is immediately visible to the AI via `scene_state`.

---

## Micro-DSL Cheatsheet

```text
# Primitives:
box wall 3,2,0.4 @0,1,0 m=brick
cyl pillar 0.25,0.3,2.4 @-1.5,1.2,0 m=marble
lathe vase 0,0;0.4,0;0.25,0.5;0.5,1.1;0,1.2 28 @0,0,0
tube pipe -1,0,0;0,0.8,0.3;1,0,0 0.08 14
text logo "MESHFORGE" 0.25 1.0 @0,2,0 m=gold

# CSG Booleans & AI Zero-Math Layout:
bool sub wall window_cut
ground all
stack roof on wall
align pillar wall z
scatter rock on terrain 24 7 0.6,1.4

# Modifiers:
mod mesh subdiv:1,0.35
mod mesh solidify:0.08
mod mesh wireframe:0.03
mod mesh voxelize:0.14
mod mesh noise:0.15,2.2,4
mod mesh array:6,1.2,0,0,0,15,0

# Procedural PBR Materials:
mat brick #b3553e r=0.8 m=0.05 tex=brick:#b3553e,#d8cfc2,s=4,b=0.8
mat visor #00f0ff r=0.1 e=#00e5ff ei=2.4
```

---

## License

MIT License — see [LICENSE](LICENSE).
