---
name: meshforge-rendering-qa
description: >-
  Guide to MeshForge's dual CPU PBR renderers (fast GGX rasterizer and BVH Monte Carlo Path Tracer),
  WebGL2 viewport shaders, and the mandatory visual QA workflow for verifying 3D renders.
  Use when tuning lighting, shading, denoising, bloom, shadows, or validating showcase demos.
---

# MeshForge Rendering Engines & Visual QA Playbook

## Dual Pure-Rust CPU Renderers (0 GPU)

### 1. Fast Studio GGX Rasterizer & Alpha Icon Renderer (`src/render/`)
- **Best for**: Rapid iteration (~200 ms per 720p 2x-SSAA frame), 4-view contact sheets (`--sheet`, ~200 ms with shared `PreparedRenderScene` & shadow map), and transparent UI icons (`render_icon_rgba_alpha`).
- **Pipeline**:
  1. Parallel culled directional shadow map (`src/render/shadow.rs`) with slope-scaled bias + 5x5 PCF.
  2. 16-row strip-binned dynamic work queue (`src/render/raster.rs`, `src/render/shade.rs`): per-strip L2-hot Z+TriID visibility prepass with incremental barycentrics (1x shading/pixel; backdrop & reflective shadow-catcher floor evaluated ONLY on uncovered pixels).
  3. Dedicated `em_buf` (`mat.em_int > 0.01` only -> zero specular fireflies), parallel SSAO, emissive bloom, and 2x2 SSAA + ACES + sRGB LUT resolve (`src/render/post.rs`).
  4. **Transparent Alpha Icons (`render_icon_rgba_alpha`)**: 2x SSAA averaging ONLY covered geometry/outline samples (`(flags & 2) != 0`) -> crisp anti-aliased alpha edges with zero white background halo on cel outlines.

### 2. Mini-Cycles BVH Path Tracer (`src/pathtrace/`)
- **Best for**: Hero renders (`--pathtrace --samples 32..48`), refractive glass, clearcoat lacquer, organic SDF trees with `sss`, real GI.
- **Pipeline**:
  1. Cache-hot `TriGeom` (36B) + cold `TriShade` + 32B `BvhNode` with 8-bin centroid SAH splits (`src/pathtrace/bvh.rs`).
  2. Multithreaded Monte Carlo tracing (`src/pathtrace/trace.rs`) with NEE, GGX, clearcoat, dielectric refraction, and skipped bloom when scene has zero emissives.
  3. In-place ping-pong albedo-demodulated Joint-Bilateral À-Trous denoiser (`src/pathtrace/denoise.rs`).

### 3. Live WebGL2 Viewport (`ui/js/shaders.js`, `ui/js/viewport.js`, `ui/js/render.js`)
- Cached uniform locations, reused dynamic buffers (`uploadDynBuf`), lazy wireframes, VRAM texture eviction, hidden-tab pause, accurate inverse-matrix `pickAt`, and Blender modal `G`/`R`/`S` + `X`/`Y`/`Z` transforms.

## Mandatory Visual QA Workflow
Never trust headless stdout alone when changing shaders, presets, or CSG:
1. Render target PNGs into `docs/` (or temp folder).
2. In long sessions (>150k tokens) or multi-image batches, delegate visual inspection to a read-only `research` subagent returning terse text-only findings (preserves prompt cache).
3. Check this 7-point visual checklist:
   - **Framing**: Full subject + shadow fits with 10-20% margin (no clipped antennas, bases, or crowns).
   - **Bloom**: Only true emissives glow; zero white fireflies on metallic corners; smooth bilinear falloff (no square blocks).
   - **Roughness / Specular**: Foliage, bark, dirt, and stone look matte/velvety (no plastic/latex highlights); clearcoat/metals show crisp softbox ribbons.
   - **Cyclorama**: Seamless studio background transition with zero dark horizontal horizon band.
   - **CSG / Caps**: Zero stray floating shards, blocked bores, or radial star-pinching on circular caps.
   - **Attachments**: Mirrors, limbs, stalks, and cables visibly connect to their parent bodies.
   - **Token Ratio**: Confirm `dsl~Ntok` stays 95-99.9% below raw `.obj`.
