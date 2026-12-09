---
name: meshforge-rendering-qa
description: >-
  Guide to MeshForge's dual CPU PBR renderers (fast GGX rasterizer and BVH Monte Carlo Path Tracer),
  WebGL2 viewport shaders, and the mandatory visual QA workflow for verifying 3D renders.
  Use when tuning lighting, shading, denoising, bloom, shadows, or validating showcase demos.
---

# MeshForge Rendering Engines & Visual QA Playbook

## Dual Pure-Rust CPU Renderers (0 GPU)

### 1. Fast Studio GGX Rasterizer (`src/render.rs`)
- **Best for**: Rapid iteration (~450 ms per 720p 2x-SSAA frame), hard-surface previews, 4-view contact sheets (`--sheet`).
- **Pipeline**:
  1. 768x768 directional shadow map (`build_shadow_map`) with slope-scaled bias + 5x5 PCF soft filter.
  2. Multithreaded scanline bands (`std::thread::scope`): smooth C1 cyclorama backdrop + reflective shadow-catcher floor (auto-disabled if scene has `plane`/`terrain`/`floor`) + Cook-Torrance GGX direct lights + procedural 3-softbox HDRI IBL + tangent-space normal maps + roughness modulation.
  3. Dedicated `emissive_buf` (ONLY `mat.em_int > 0.01` writes here -> **zero specular fireflies**).
  4. 12-tap depth-buffer SSAO (`apply_ssao`).
  5. Separable 1/4-res Gaussian bloom over `emissive_buf` with bilinear upsample (`apply_emissive_bloom`).
  6. 2x2 SSAA downsample + Narkowicz ACES filmic tone map + subtle vignette + gamma 2.2.
- **4-View Contact Sheet (`render_sheet_png`)**: Auto-computes exact world bounding sphere `(center, radius)` and sets camera distance `(radius / sin(fov/2)) * 1.24` for 4 views (3/4 Persp, Front, Side, Top) with ~20% margin.

### 2. Mini-Cycles BVH Path Tracer (`src/pathtrace.rs`)
- **Best for**: Hero renders (`--pathtrace --samples 36..48`), clearcoat automotive lacquer, organic SDF cartoon trees with `sss`, real inter-object reflections & multi-bounce GI.
- **Pipeline**:
  1. Midpoint/median BVH (`Bvh::build`) over all world-space triangles.
  2. Multithreaded Monte Carlo tracing (4 bounces) with Next-Event Estimation (soft cone area-light shadows), physical dielectric Fresnel (`F0 = 0.04`), metallic GGX, dual-lobe `clearcoat`, and backlit `sss` wrap.
  3. Seamless cyclorama floor fade (stochastic backdrop blend near outer edge -> zero dark horizon crease).
  4. 3-step Joint-Bilateral À-Trous edge-preserving denoiser (`denoise_atrous`) guided by first-hit world normal + depth + color.
  5. Bilinear emissive bloom + ACES filmic tone map + gamma 2.2.

### 3. Live WebGL2 Viewport (`ui/app.js`)
- Uses Cook-Torrance GGX + Studio IBL + ACES Filmic + up to 6 dynamic scene lights (`dir` + `point`).
- Supports click-to-pick ray-AABB selection, Blender modal `G`/`R`/`S` + `X`/`Y`/`Z` transforms, shading modes (`PBR`, `Clay`, `Wire` `[Z]`, `Normals`), and live `anim` playback.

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
